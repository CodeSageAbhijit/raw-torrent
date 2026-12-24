//! BDP-aware AIMD adaptive pipelining, endgame hedging, peer scoring,
//! and control-frame upload queue prioritization.
//!
//! This replaces the legacy Electron backend's fixed 8-12 block cap
//! (which choked gigabit seeders to ~2 MB/s at 80-100ms RTT).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const BLOCK_SIZE_BYTES: u64 = 16 * 1024;
/// Safety multiplier above raw BDP so jitter never leaves the socket idle.
const BDP_HEADROOM_FACTOR: f64 = 1.25;
const EMA_ALPHA: f64 = 0.25;
const HEDGE_RTT_MULTIPLIER: f64 = 2.5;
const MIN_HEDGE_AGE_MS: u64 = 1_500;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct PipelineConfig {
    pub min_blocks: u32,
    pub initial_blocks: u32,
    pub max_blocks: u32,
    /// Optional peer-advertised BEP-10 `reqq` maximum outstanding requests.
    pub remote_reqq_cap: Option<u32>,
}

impl Default for PipelineConfig {
    fn default() -> Self {
        Self {
            min_blocks: 16,
            initial_blocks: 24,
            max_blocks: 192,
            remote_reqq_cap: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeerPipelineState {
    pub peer_id: String,
    pub ema_bytes_per_sec: f64,
    pub ema_rtt_ms: f64,
    pub p95_rtt_ms: f64,
    pub current_window_blocks: u32,
    pub total_bytes_received: u64,
    pub failed_or_timed_out_blocks: u64,
    pub remote_reqq: Option<u32>,
    pub is_choked: bool,
    pub last_block_at_ms: u64,
}

impl PeerPipelineState {
    pub fn new(peer_id: String, initial_blocks: u32, now_ms: u64) -> Self {
        Self {
            peer_id,
            ema_bytes_per_sec: 0.0,
            ema_rtt_ms: 100.0,
            p95_rtt_ms: 200.0,
            current_window_blocks: initial_blocks,
            total_bytes_received: 0,
            failed_or_timed_out_blocks: 0,
            remote_reqq: None,
            is_choked: true,
            last_block_at_ms: now_ms,
        }
    }

    /// Update rolling delivery rate & RTT on block receipt, then adjust window via BDP + AIMD.
    pub fn on_block_received(
        &mut self,
        block_bytes: u64,
        rtt_ms: u64,
        sample_bps: f64,
        cfg: &PipelineConfig,
        now_ms: u64,
    ) {
        let clamped_rtt = (rtt_ms.max(5) as f64).min(10_000.0);
        if self.total_bytes_received == 0 {
            self.ema_rtt_ms = clamped_rtt;
            self.p95_rtt_ms = clamped_rtt * 1.4;
            self.ema_bytes_per_sec = sample_bps.max(0.0);
        } else {
            self.ema_rtt_ms = self.ema_rtt_ms * (1.0 - EMA_ALPHA) + clamped_rtt * EMA_ALPHA;
            // Track upper tail quickly on spikes, decay slowly.
            if clamped_rtt > self.p95_rtt_ms {
                self.p95_rtt_ms = self.p95_rtt_ms * 0.6 + clamped_rtt * 0.4;
            } else {
                self.p95_rtt_ms = self.p95_rtt_ms * 0.95 + clamped_rtt * 0.05;
            }
            self.ema_bytes_per_sec =
                self.ema_bytes_per_sec * (1.0 - EMA_ALPHA) + sample_bps.max(0.0) * EMA_ALPHA;
        }

        self.total_bytes_received += block_bytes;
        self.last_block_at_ms = now_ms;

        let bdp_target = compute_bdp_pipeline_blocks(
            self.ema_bytes_per_sec,
            self.ema_rtt_ms / 1000.0,
            cfg.min_blocks,
            self.effective_max(cfg),
        );

        // Additive increase toward BDP target (never jump blindly from 16 -> 256 on 1 noisy sample).
        if bdp_target > self.current_window_blocks {
            let step = ((bdp_target - self.current_window_blocks) / 4).max(2);
            self.current_window_blocks = (self.current_window_blocks + step).min(bdp_target);
        } else if bdp_target < self.current_window_blocks {
            // Smooth shrink to avoid oscillation.
            self.current_window_blocks = self
                .current_window_blocks
                .saturating_sub(1)
                .max(bdp_target);
        }
    }

    /// Multiplicative decrease on request timeout or BEP-6 `RejectRequest`.
    pub fn on_timeout_or_reject(&mut self, cfg: &PipelineConfig) {
        self.failed_or_timed_out_blocks += 1;
        let halved = (self.current_window_blocks / 2).max(cfg.min_blocks);
        self.current_window_blocks = halved;
    }

    /// Composite goodput score used to rank peers & evict dead/slow slots.
    pub fn goodput_score(&self) -> f64 {
        let penalty = 1.0 + (self.failed_or_timed_out_blocks as f64) * 0.15;
        let choke_mult = if self.is_choked { 0.2 } else { 1.0 };
        (self.ema_bytes_per_sec / penalty) * choke_mult
    }

    /// Threshold age after which an in-flight block from this peer should be hedged.
    pub fn hedge_threshold_ms(&self) -> u64 {
        ((self.p95_rtt_ms * HEDGE_RTT_MULTIPLIER) as u64).max(MIN_HEDGE_AGE_MS)
    }

    fn effective_max(&self, cfg: &PipelineConfig) -> u32 {
        let mut cap = cfg.max_blocks;
        if let Some(reqq) = self.remote_reqq.or(cfg.remote_reqq_cap) {
            if reqq > 0 {
                cap = cap.min(reqq);
            }
        }
        cap.max(cfg.min_blocks)
    }
}

/// Computes ideal outstanding 16 KiB block requests from Bandwidth-Delay Product.
pub fn compute_bdp_pipeline_blocks(
    bytes_per_sec: f64,
    rtt_sec: f64,
    min_blocks: u32,
    max_blocks: u32,
) -> u32 {
    if bytes_per_sec <= 0.0 || rtt_sec <= 0.0 {
        return min_blocks;
    }
    let raw_bytes_in_flight = bytes_per_sec * rtt_sec * BDP_HEADROOM_FACTOR;
    let blocks = (raw_bytes_in_flight / BLOCK_SIZE_BYTES as f64).ceil() as u32;
    blocks.clamp(min_blocks, max_blocks.max(min_blocks))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeerMetrics {
    pub peer_id: String,
    pub window_blocks: u32,
    pub ema_mbps: f64,
    pub ema_rtt_ms: f64,
    pub score: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HedgedRequest {
    pub piece_index: u32,
    pub offset: u32,
    pub slow_peer_id: String,
    pub age_ms: u64,
}

/// Ensures control frames (`REQUEST`, `CANCEL`, `HAVE`, `INTERESTED`) NEVER starve
/// behind upload payload bytes (eliminating the TCP ACK starvation trap).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct UploadQueueAllocation {
    pub control_budget_bytes: u64,
    pub payload_budget_bytes: u64,
}

pub fn allocate_outbound_budget(
    total_available_bytes: u64,
    pending_control_bytes: u64,
) -> UploadQueueAllocation {
    let control_budget_bytes = pending_control_bytes.min(total_available_bytes);
    let payload_budget_bytes = total_available_bytes.saturating_sub(control_budget_bytes);
    UploadQueueAllocation {
        control_budget_bytes,
        payload_budget_bytes,
    }
}

/// Coordinates adaptive per-peer pipelining, endgame detection, and peer eviction ranking.
#[derive(Debug, Default)]
pub struct AdaptiveScheduler {
    pub config: PipelineConfig,
    peers: HashMap<String, PeerPipelineState>,
}

impl AdaptiveScheduler {
    pub fn new(config: PipelineConfig) -> Self {
        Self {
            config,
            peers: HashMap::new(),
        }
    }

    pub fn update_config(&mut self, config: PipelineConfig) {
        self.config = config;
        for peer in self.peers.values_mut() {
            let cap = peer.effective_max(&self.config);
            peer.current_window_blocks = peer
                .current_window_blocks
                .clamp(self.config.min_blocks, cap);
        }
    }

    pub fn register_peer(&mut self, peer_id: impl Into<String>, now_ms: u64) {
        let id = peer_id.into();
        self.peers
            .entry(id.clone())
            .or_insert_with(|| PeerPipelineState::new(id, self.config.initial_blocks, now_ms));
    }

    pub fn set_peer_reqq(&mut self, peer_id: &str, reqq: u32) {
        if let Some(peer) = self.peers.get_mut(peer_id) {
            peer.remote_reqq = Some(reqq);
            let cap = peer.effective_max(&self.config);
            peer.current_window_blocks = peer.current_window_blocks.min(cap);
        }
    }

    pub fn set_peer_choked(&mut self, peer_id: &str, choked: bool) {
        if let Some(peer) = self.peers.get_mut(peer_id) {
            peer.is_choked = choked;
        }
    }

    pub fn record_block(
        &mut self,
        peer_id: &str,
        block_bytes: u64,
        rtt_ms: u64,
        sample_bps: f64,
        now_ms: u64,
    ) -> u32 {
        let cfg = self.config;
        let peer = self
            .peers
            .entry(peer_id.to_string())
            .or_insert_with(|| PeerPipelineState::new(peer_id.to_string(), cfg.initial_blocks, now_ms));
        peer.on_block_received(block_bytes, rtt_ms, sample_bps, &cfg, now_ms);
        peer.current_window_blocks
    }

    pub fn record_timeout(&mut self, peer_id: &str) -> u32 {
        let cfg = self.config;
        if let Some(peer) = self.peers.get_mut(peer_id) {
            peer.on_timeout_or_reject(&cfg);
            peer.current_window_blocks
        } else {
            cfg.min_blocks
        }
    }

    pub fn remove_peer(&mut self, peer_id: &str) {
        self.peers.remove(peer_id);
    }

    pub fn target_window_for(&self, peer_id: &str) -> u32 {
        self.peers
            .get(peer_id)
            .map(|p| p.current_window_blocks)
            .unwrap_or(self.config.initial_blocks)
    }

    /// True when remaining blocks fit inside aggregate unchoked pipeline capacity.
    /// Enters endgame earlier than naive "99%" checks to eliminate tail latency.
    pub fn should_enter_endgame(&self, remaining_blocks: u64) -> bool {
        if remaining_blocks == 0 {
            return false;
        }
        let aggregate_window: u64 = self
            .peers
            .values()
            .filter(|p| !p.is_choked)
            .map(|p| p.current_window_blocks as u64)
            .sum();
        remaining_blocks <= aggregate_window.max(32)
    }

    /// Rank active peers fastest-first for request scheduling & slow-peer eviction.
    pub fn ranked_peers(&self) -> Vec<PeerMetrics> {
        let mut out: Vec<PeerMetrics> = self
            .peers
            .values()
            .map(|p| PeerMetrics {
                peer_id: p.peer_id.clone(),
                window_blocks: p.current_window_blocks,
                ema_mbps: p.ema_bytes_per_sec / (1024.0 * 1024.0),
                ema_rtt_ms: p.ema_rtt_ms,
                score: p.goodput_score(),
            })
            .collect();
        out.sort_by(|a, b| b.score.total_cmp(&a.score));
        out
    }

    /// Identify the weakest choked peers eligible for eviction to admit fresh swarm peers.
    pub fn eviction_candidates(&self, count: usize, idle_cutoff_ms: u64, now_ms: u64) -> Vec<String> {
        let mut candidates: Vec<&PeerPipelineState> = self
            .peers
            .values()
            .filter(|p| p.is_choked && now_ms.saturating_sub(p.last_block_at_ms) >= idle_cutoff_ms)
            .collect();
        candidates.sort_by(|a, b| a.goodput_score().total_cmp(&b.goodput_score()));
        candidates
            .into_iter()
            .take(count)
            .map(|p| p.peer_id.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bdp_scales_above_legacy_12_block_cap() {
        // 10 MB/s at 80ms RTT => 800 KB BDP => ~62 blocks with 1.25 headroom.
        let blocks = compute_bdp_pipeline_blocks(10.0 * 1024.0 * 1024.0, 0.080, 16, 256);
        assert!(blocks >= 60 && blocks <= 65, "expected ~63 blocks, got {blocks}");
    }

    #[test]
    fn bdp_clamps_to_min_and_max() {
        assert_eq!(compute_bdp_pipeline_blocks(100.0, 0.01, 16, 128), 16);
        assert_eq!(compute_bdp_pipeline_blocks(1_000_000_000.0, 0.5, 16, 192), 192);
    }

    #[test]
    fn aimd_grows_on_fast_blocks_and_halves_on_timeout() {
        let cfg = PipelineConfig {
            min_blocks: 16,
            initial_blocks: 20,
            max_blocks: 128,
            remote_reqq_cap: None,
        };
        let mut sched = AdaptiveScheduler::new(cfg);
        sched.register_peer("fast-seeder", 0);

        let mut window = 20;
        for i in 1..=12 {
            window = sched.record_block("fast-seeder", BLOCK_SIZE_BYTES, 80, 12.0 * 1024.0 * 1024.0, i * 10);
        }
        assert!(window > 40, "expected pipeline growth, got {window}");

        let after_timeout = sched.record_timeout("fast-seeder");
        assert_eq!(after_timeout, (window / 2).max(16));
    }

    #[test]
    fn respects_remote_reqq_limit() {
        let cfg = PipelineConfig {
            min_blocks: 16,
            initial_blocks: 24,
            max_blocks: 256,
            remote_reqq_cap: None,
        };
        let mut sched = AdaptiveScheduler::new(cfg);
        sched.register_peer("p1", 0);
        sched.set_peer_reqq("p1", 40);
        for i in 1..=20 {
            let w = sched.record_block("p1", BLOCK_SIZE_BYTES, 120, 50.0 * 1024.0 * 1024.0, i * 5);
            assert!(w <= 40, "window {w} exceeded remote reqq 40");
        }
    }

    #[test]
    fn control_frames_always_preempt_upload_payload() {
        let alloc = allocate_outbound_budget(64 * 1024, 12 * 1024);
        assert_eq!(alloc.control_budget_bytes, 12 * 1024);
        assert_eq!(alloc.payload_budget_bytes, 52 * 1024);

        let starved = allocate_outbound_budget(4 * 1024, 12 * 1024);
        assert_eq!(starved.control_budget_bytes, 4 * 1024);
        assert_eq!(starved.payload_budget_bytes, 0);
    }

    #[test]
    fn endgame_triggers_when_remaining_fits_in_aggregate_window() {
        let mut sched = AdaptiveScheduler::new(PipelineConfig::default());
        sched.register_peer("a", 0);
        sched.register_peer("b", 0);
        sched.set_peer_choked("a", false);
        sched.set_peer_choked("b", false);
        // 2 unchoked peers * 24 = 48 aggregate window.
        assert!(sched.should_enter_endgame(40));
        assert!(!sched.should_enter_endgame(100));
    }
}

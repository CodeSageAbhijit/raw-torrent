//! High-speed `RawTorrentEngine` wrapping `librqbit` v9 with:
//! - BDP-aware request window sizing (no hidden 4-6 MB/s cap!)
//! - Parallel discovery burst (curated UDP-first trackers + DHT + PEX + LSD + WebSeeds)
//! - SQLite WAL persistence
//! - Android POSIX-first storage policy
//! - Reserved loopback streaming URL hooks for future Stremio-style playback

use crate::config::{EngineConfig, NetworkContext, RuntimeLimits, SpeedProfile};
use crate::persistence::{PersistenceStore, StoredSessionRecord};
use crate::scheduler::{AdaptiveScheduler, PipelineConfig};
use crate::storage::{ExportState, StorageManager};
use crate::streaming::LoopbackStreamEndpoint;
use crate::trackers::{curated_default_trackers, rank_trackers};
use anyhow::{anyhow, Context, Result};
use librqbit::limits::LimitsConfig;
use librqbit::{
    AddTorrent, AddTorrentOptions, ConnectionOptions, DhtSessionConfig, ListenerMode,
    ListenerOptions, ManagedTorrent, PeerConnectionOptions, PeerStatsFilter, PeerStatsFilterState,
    Session, SessionOptions, SessionPersistenceConfig,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::net::SocketAddr;
use std::num::NonZeroU32;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TorrentSource {
    Magnet(String),
    TorrentFileBytes(Vec<u8>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddTorrentParams {
    pub source: TorrentSource,
    pub selected_files: Option<Vec<usize>>,
    pub overwrite: bool,
    pub label: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PeerCounts {
    pub live: u32,
    pub live_tcp: u32,
    pub live_utp: u32,
    pub live_seeders: u32,
    pub connecting: u32,
    pub queued: u32,
    pub seen: u32,
    pub dead: u32,
    pub steals: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionSummary {
    pub id: usize,
    pub info_hash: String,
    pub name: String,
    pub total_bytes: u64,
    pub downloaded_bytes: u64,
    pub uploaded_bytes: u64,
    pub download_mbps: f64,
    pub upload_mbps: f64,
    pub progress_pct: f64,
    pub finished: bool,
    pub export_state: ExportState,
    pub state_label: String,
    pub peers: PeerCounts,
    pub avg_piece_ms: Option<u64>,
    pub elapsed_secs: u64,
    pub eta_secs: Option<u64>,
    #[serde(default)]
    pub last_progress_secs: u64,
    #[serde(default)]
    pub stall_secs: u64,
    #[serde(default)]
    pub stall_status: String,
    #[serde(default)]
    pub error_message: Option<String>,
}

/// Monotonic per-torrent progress & active duration tracker (immune to NTP jumps).
#[derive(Debug, Clone)]
struct TorrentTimerState {
    last_tick: Instant,
    active_ms: u64,
    last_bytes: u64,
    last_progress_at: Instant,
    was_paused: bool,
    frozen: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeerDetail {
    pub addr: String,
    pub client: String,
    pub kind: String,
    pub state: String,
    pub downloaded_bytes: u64,
    pub uploaded_bytes: u64,
    pub verified_pieces: u32,
    pub avg_piece_ms: u64,
    pub steals: u32,
    pub stolen_from: u32,
    pub errors: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BitfieldSnapshot {
    pub total_pieces: u32,
    pub bytes: Vec<u8>,
}

/// Compact piece map snapshot with piece size and live in-flight indices for 120 FPS Canvas UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PieceMapSnapshot {
    pub total_pieces: u32,
    pub piece_length: u32,
    pub bytes: Vec<u8>,
    pub inflight: Vec<u32>,
}

/// Structured entry for a single file inside a multi-file torrent.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TorrentFileEntry {
    pub index: usize,
    pub path: String,
    pub length: u64,
    pub downloaded_bytes: u64,
    pub selected: bool,
}

/// Structured engine/protocol event exposed in the live Protocol / Logs stream (capped ring buffer).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineEvent {
    pub seq: u64,
    pub ts_ms: i64,
    pub level: String,
    pub tag: String,
    pub message: String,
}

const MAX_ENGINE_EVENTS: usize = 250;

/// Low-overhead snapshot streamed to UI shells (Flutter / Compose / GPUI) at 2-4 Hz.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineSnapshot {
    pub timestamp_ms: i64,
    pub profile: SpeedProfile,
    pub total_download_mbps: f64,
    pub total_upload_mbps: f64,
    pub sessions: Vec<SessionSummary>,
}

pub struct RawTorrentEngine {
    session: Arc<Session>,
    pub config: EngineConfig,
    pub store: PersistenceStore,
    pub storage: StorageManager,
    network: Mutex<NetworkContext>,
    limits: Mutex<RuntimeLimits>,
    scheduler: Mutex<AdaptiveScheduler>,
    export_states: Mutex<HashMap<usize, ExportState>>,
    /// Tracks `(last_sync_ms, finished, status_label, name)` per torrent ID so SQLite stays
    /// fresh on completion/state transitions without writing on every 2-4 Hz UI snapshot.
    db_sync_state: Mutex<HashMap<usize, (i64, bool, String, String)>>,
    source_uris: Mutex<HashMap<usize, String>>,
    events: Mutex<(u64, VecDeque<EngineEvent>)>,
    last_steals: Mutex<HashMap<usize, u32>>,
    /// Tracks active transfer duration & stall state monotonically per torrent ID.
    run_timers: Mutex<HashMap<usize, TorrentTimerState>>,
}

impl RawTorrentEngine {
    pub async fn new(config: EngineConfig) -> Result<Self> {
        std::fs::create_dir_all(&config.download_dir).with_context(|| {
            format!(
                "failed to create download dir {}",
                config.download_dir.display()
            )
        })?;

        let store = PersistenceStore::open(&config.db_path)?;
        let storage = StorageManager::new(
            config.download_dir.clone(),
            config.export_dir.clone(),
            config.storage_flavor,
        );
        let network = NetworkContext::default();
        let mut limits = RuntimeLimits::compute(config.profile, config.device_tier, &network);

        // Apply explicit user overrides without silent hard caps.
        if let Some(dl) = config.user_download_limit_bps {
            limits.download_limit_bps = dl;
        }
        if let Some(ul) = config.user_upload_limit_bps {
            limits.upload_limit_bps = ul;
        }
        if let Some(pl) = config.peer_limit_override {
            limits.max_peers_per_torrent = pl;
        }
        if let Some(win) = config.max_request_window_override {
            limits.max_pipeline_blocks = win;
        }
        if config.force_tcp_only {
            limits.transport = crate::config::TransportPreference::TcpOnly;
        }

        let listen_addr: SocketAddr = ([0, 0, 0, 0], config.listen_port).into();

        // Key speed tuning: configure PeerConnectionOptions with generous timeouts
        // and BDP-scaled request window (instead of legacy 8-12 blocks!).
        let peer_opts = PeerConnectionOptions {
            connect_timeout: Some(Duration::from_millis(limits.request_timeout_ms)),
            read_write_timeout: Some(Duration::from_millis(limits.request_timeout_ms)),
            max_request_window: Some(limits.max_pipeline_blocks as usize),
            ..Default::default()
        };

        // Pre-seed global tracker pool with curated UDP-first trackers ranked by SQLite health.
        let tracker_health = store.list_tracker_health().unwrap_or_default();
        let mut tracker_pool = curated_default_trackers();
        tracker_pool.extend(config.extra_trackers.iter().cloned());
        let global_trackers: HashSet<url::Url> = rank_trackers(tracker_pool, &tracker_health)
            .into_iter()
            .filter_map(|u| url::Url::parse(&u).ok())
            .collect();
        let tracker_count = global_trackers.len();

        let listener_mode = match limits.transport {
            crate::config::TransportPreference::TcpOnly => ListenerMode::TcpOnly,
            crate::config::TransportPreference::PreferTcp
            | crate::config::TransportPreference::BalancedTcpAndUtp => ListenerMode::TcpAndUtp,
        };

        let ratelimits = LimitsConfig {
            download_bps: NonZeroU32::new(limits.download_limit_bps.min(u32::MAX as u64) as u32),
            upload_bps: NonZeroU32::new(limits.upload_limit_bps.min(u32::MAX as u64) as u32),
        };

        // Persist session fastresume state beside the SQLite DB so warm restarts skip rehashing.
        let persistence = if config.enable_fastresume {
            let folder = config
                .db_path
                .parent()
                .map(|p| p.join("rqbit_state"))
                .unwrap_or_else(|| config.download_dir.join(".rqbit_state"));
            let _ = std::fs::create_dir_all(&folder);
            Some(SessionPersistenceConfig::Json {
                folder: Some(folder),
            })
        } else {
            None
        };

        let dht_config = if limits.enable_dht {
            let dht_file = config
                .db_path
                .parent()
                .map(|p| p.join("dht.json"))
                .unwrap_or_else(|| config.download_dir.join(".dht.json"));
            Some(DhtSessionConfig {
                bootstrap_addrs: None,
                // Separate DHT UDP port from uTP listener port to prevent bind collisions.
                port: if config.listen_port > 0 {
                    Some(config.listen_port.saturating_add(1))
                } else {
                    None
                },
                persistence: Some(librqbit::dht::DhtPersistenceConfig {
                    config_filename: Some(dht_file),
                    dump_interval: Some(Duration::from_secs(60)),
                }),
            })
        } else {
            None
        };

        let opts = SessionOptions {
            dht: dht_config,
            disable_trackers: false,
            fastresume: config.enable_fastresume,
            persistence,
            listen: Some(ListenerOptions {
                mode: listener_mode,
                listen_addr,
                enable_upnp_port_forwarding: limits.enable_upnp,
                ..Default::default()
            }),
            connect: Some(ConnectionOptions {
                enable_tcp: true,
                peer_opts: Some(peer_opts),
                ..Default::default()
            }),
            ratelimits,
            trackers: global_trackers,
            peer_limit: Some(limits.max_peers_per_torrent),
            disable_local_service_discovery: !limits.enable_lsd,
            client_name_and_version: Some(concat!("RawTorrent/", env!("CARGO_PKG_VERSION")).to_string()),
            ..Default::default()
        };

        let session = match Session::new_with_opts(config.download_dir.clone(), opts).await {
            Ok(s) => s,
            Err(first_err) if config.listen_port != 0 && format!("{first_err:#}").to_lowercase().contains("address already in use") => {
                tracing::warn!(
                    port = config.listen_port,
                    error = %format!("{first_err:#}"),
                    "Preferred listen port busy — retrying on ephemeral port 0"
                );
                let retry_dht = if limits.enable_dht {
                    let dht_file = config
                        .db_path
                        .parent()
                        .map(|p| p.join("dht.json"))
                        .unwrap_or_else(|| config.download_dir.join(".dht.json"));
                    Some(DhtSessionConfig {
                        bootstrap_addrs: None,
                        port: None,
                        persistence: Some(librqbit::dht::DhtPersistenceConfig {
                            config_filename: Some(dht_file),
                            dump_interval: Some(Duration::from_secs(60)),
                        }),
                    })
                } else {
                    None
                };
                let retry_opts = SessionOptions {
                    dht: retry_dht,
                    disable_trackers: false,
                    fastresume: config.enable_fastresume,
                    persistence: if config.enable_fastresume {
                        let folder = config
                            .db_path
                            .parent()
                            .map(|p| p.join("rqbit_state"))
                            .unwrap_or_else(|| config.download_dir.join(".rqbit_state"));
                        let _ = std::fs::create_dir_all(&folder);
                        Some(SessionPersistenceConfig::Json {
                            folder: Some(folder),
                        })
                    } else {
                        None
                    },
                    listen: Some(ListenerOptions {
                        mode: listener_mode,
                        listen_addr: ([0, 0, 0, 0], 0).into(),
                        enable_upnp_port_forwarding: limits.enable_upnp,
                        ..Default::default()
                    }),
                    connect: Some(ConnectionOptions {
                        enable_tcp: true,
                        peer_opts: Some(PeerConnectionOptions {
                            connect_timeout: Some(Duration::from_millis(limits.request_timeout_ms)),
                            read_write_timeout: Some(Duration::from_millis(limits.request_timeout_ms)),
                            max_request_window: Some(limits.max_pipeline_blocks as usize),
                            ..Default::default()
                        }),
                        ..Default::default()
                    }),
                    ratelimits,
                    trackers: rank_trackers(
                        {
                            let mut p = curated_default_trackers();
                            p.extend(config.extra_trackers.iter().cloned());
                            p
                        },
                        &tracker_health,
                    )
                    .into_iter()
                    .filter_map(|u| url::Url::parse(&u).ok())
                    .collect(),
                    peer_limit: Some(limits.max_peers_per_torrent),
                    disable_local_service_discovery: !limits.enable_lsd,
                    client_name_and_version: Some(concat!("RawTorrent/", env!("CARGO_PKG_VERSION")).to_string()),
                    ..Default::default()
                };
                Session::new_with_opts(config.download_dir.clone(), retry_opts)
                    .await
                    .context("failed to initialize librqbit Session on fallback port 0")?
            }
            Err(err) => return Err(err).context("failed to initialize librqbit Session"),
        };

        tracing::info!(
            download_dir = %config.download_dir.display(),
            db_path = %config.db_path.display(),
            profile = ?config.profile,
            listen_port = config.listen_port,
            max_peers = limits.max_peers_per_torrent,
            pipeline_init = limits.initial_pipeline_blocks,
            pipeline_max = limits.max_pipeline_blocks,
            transport = ?limits.transport,
            trackers = tracker_count,
            "RawTorrentEngine initialized"
        );

        let sched = AdaptiveScheduler::new(PipelineConfig {
            min_blocks: limits.min_pipeline_blocks,
            initial_blocks: limits.initial_pipeline_blocks,
            max_blocks: limits.max_pipeline_blocks,
            remote_reqq_cap: None,
        });

        let engine = Self {
            session,
            config,
            store,
            storage,
            network: Mutex::new(network),
            limits: Mutex::new(limits.clone()),
            scheduler: Mutex::new(sched),
            export_states: Mutex::new(HashMap::new()),
            db_sync_state: Mutex::new(HashMap::new()),
            source_uris: Mutex::new(HashMap::new()),
            events: Mutex::new((0, VecDeque::with_capacity(MAX_ENGINE_EVENTS))),
            last_steals: Mutex::new(HashMap::new()),
            run_timers: Mutex::new(HashMap::new()),
        };
        engine.push_event(
            "INFO",
            "ENGINE",
            format!(
                "Initialized {:?} ({:?}) • max_peers={} • pipe={}..{} • trackers={}",
                engine.config.profile,
                engine.config.device_tier,
                limits.max_peers_per_torrent,
                limits.min_pipeline_blocks,
                limits.max_pipeline_blocks,
                tracker_count
            ),
        );
        Ok(engine)
    }

    pub fn effective_limits(&self) -> RuntimeLimits {
        self.limits.lock().expect("limits mutex poisoned").clone()
    }

    /// React cleanly to Android/desktop Wi-Fi <-> 5G handover, CGNAT, or thermal changes.
    pub fn update_network_context(&self, ctx: NetworkContext) -> RuntimeLimits {
        let mut next = RuntimeLimits::compute(self.config.profile, self.config.device_tier, &ctx);
        if let Some(dl) = self.config.user_download_limit_bps {
            next.download_limit_bps = dl;
        }
        if let Some(ul) = self.config.user_upload_limit_bps {
            next.upload_limit_bps = ul;
        }

        self.scheduler.lock().expect("sched mutex").update_config(PipelineConfig {
            min_blocks: next.min_pipeline_blocks,
            initial_blocks: next.initial_pipeline_blocks,
            max_blocks: next.max_pipeline_blocks,
            remote_reqq_cap: None,
        });

        *self.network.lock().expect("net mutex") = ctx.clone();
        *self.limits.lock().expect("limits mutex") = next.clone();
        tracing::info!(
            ?ctx,
            max_peers = next.max_peers_per_torrent,
            pipeline_max = next.max_pipeline_blocks,
            "Network context updated"
        );
        self.push_event(
            "INFO",
            "NETWORK",
            format!(
                "{:?} thermal={:?} cgnat={} → peers={} pipe={}",
                ctx.kind, ctx.thermal, ctx.is_cgnat, next.max_peers_per_torrent, next.max_pipeline_blocks
            ),
        );
        next
    }

    /// Add a torrent with health-ranked trackers merged in for fastest first-peer ramp-up.
    pub async fn add_torrent(&self, params: AddTorrentParams) -> Result<Arc<ManagedTorrent>> {
        let tracker_health = self.store.list_tracker_health().unwrap_or_default();
        let mut pool = curated_default_trackers();
        pool.extend(self.config.extra_trackers.iter().cloned());
        let ranked_trackers = rank_trackers(pool, &tracker_health);

        let (add, source_uri_label) = match params.source {
            TorrentSource::Magnet(uri) => {
                // Properly decode existing tracker URLs before merging the top 10 healthy
                // trackers so magnets from any site never get duplicate trackers or starve
                // during the critical metadata-fetch window.
                let enriched = if uri.starts_with("magnet:?") {
                    let mut existing_tr: std::collections::HashSet<String> =
                        std::collections::HashSet::new();
                    if let Some(qs) = uri.strip_prefix("magnet:?") {
                        for (k, v) in url::form_urlencoded::parse(qs.as_bytes()) {
                            if k == "tr" {
                                existing_tr.insert(v.trim().trim_end_matches('/').to_ascii_lowercase());
                            }
                        }
                    }
                    let mut u = uri.clone();
                    for tr in ranked_trackers.iter().take(10) {
                        let norm = tr.trim().trim_end_matches('/').to_ascii_lowercase();
                        if !existing_tr.contains(&norm) {
                            u.push_str("&tr=");
                            u.push_str(
                                &url::form_urlencoded::byte_serialize(tr.as_bytes())
                                    .collect::<String>(),
                            );
                            existing_tr.insert(norm);
                        }
                    }
                    u
                } else {
                    uri.clone()
                };
                (AddTorrent::from_url(enriched), uri)
            }
            TorrentSource::TorrentFileBytes(bytes) => {
                (AddTorrent::from_bytes(bytes), "torrent-file".to_string())
            }
        };

        let options = AddTorrentOptions {
            only_files: params.selected_files,
            overwrite: params.overwrite,
            ..Default::default()
        };

        let handle = tokio::time::timeout(
            Duration::from_secs(75),
            self.session.add_torrent(add, Some(options)),
        )
        .await
        .map_err(|_| {
            anyhow!(
                "Timed out resolving torrent metadata after 75s (0 responding peers / dead magnet)."
            )
        })?
        .context("failed to add torrent")?
        .into_handle()
        .ok_or_else(|| anyhow!("torrent was added in list-only mode"))?;

        let export_state = self.storage.initial_export_state();
        self.export_states
            .lock()
            .expect("export_states mutex")
            .insert(handle.id(), export_state);
        self.source_uris
            .lock()
            .expect("source_uris mutex")
            .insert(handle.id(), source_uri_label.clone());

        let info_hash = format!("{:?}", handle.info_hash());
        let stats = handle.stats();
        let display_name = handle
            .name()
            .or(params.label)
            .unwrap_or_else(|| info_hash.clone());
        let status_str = session_status_string(stats.finished, &format!("{:?}", stats.state));
        let ts = now_ms();
        let _ = self.store.upsert_session(&StoredSessionRecord {
            id: handle.id().to_string(),
            name: display_name.clone(),
            source_uri: source_uri_label,
            download_dir: self.config.download_dir.to_string_lossy().to_string(),
            export_state,
            selected_files_json: None,
            total_bytes: stats.total_bytes,
            downloaded_bytes: stats.progress_bytes,
            status: status_str.clone(),
            updated_at_ms: ts,
        });
        self.db_sync_state
            .lock()
            .expect("db_sync_state mutex")
            .insert(
                handle.id(),
                (ts, stats.finished, status_str.clone(), display_name.clone()),
            );

        tracing::info!(
            id = handle.id(),
            info_hash = %info_hash,
            name = %display_name,
            total_bytes = stats.total_bytes,
            status = %status_str,
            "Torrent added"
        );
        self.push_event(
            "INFO",
            "TORRENT",
            format!("Added #{}: {} ({} bytes)", handle.id(), display_name, stats.total_bytes),
        );

        Ok(handle)
    }

    pub async fn pause(&self, torrent_id: usize) -> Result<()> {
        let handle = self.get_handle(torrent_id)?;
        self.session.pause(&handle).await?;
        self.sync_handle_to_db(&handle, true);
        tracing::info!(id = torrent_id, "Torrent paused");
        self.push_event("INFO", "PAUSE", format!("Paused torrent #{torrent_id}"));
        Ok(())
    }

    pub async fn unpause(&self, torrent_id: usize) -> Result<()> {
        let handle = self.get_handle(torrent_id)?;
        self.session.unpause(&handle).await?;
        self.sync_handle_to_db(&handle, true);
        tracing::info!(id = torrent_id, "Torrent resumed");
        self.push_event("INFO", "RESUME", format!("Resumed torrent #{torrent_id}"));
        Ok(())
    }

    pub async fn pause_all(&self) -> Result<usize> {
        let ids: Vec<usize> = self
            .session
            .with_torrents(|iter| iter.map(|(id, _)| id).collect());
        let mut count = 0usize;
        for id in ids {
            if self.pause(id).await.is_ok() {
                count += 1;
            }
        }
        Ok(count)
    }

    pub async fn unpause_all(&self) -> Result<usize> {
        let ids: Vec<usize> = self
            .session
            .with_torrents(|iter| iter.map(|(id, _)| id).collect());
        let mut count = 0usize;
        for id in ids {
            if self.unpause(id).await.is_ok() {
                count += 1;
            }
        }
        Ok(count)
    }

    /// Returns all non-padding files inside a torrent with their current selection & progress.
    pub fn list_files(&self, torrent_id: usize) -> Result<Vec<TorrentFileEntry>> {
        let handle = self.get_handle(torrent_id)?;
        let selected_set: Option<std::collections::HashSet<usize>> = handle
            .only_files()
            .map(|v| v.into_iter().collect());
        let file_progress = handle.stats().file_progress;
        let files = handle
            .with_metadata(|m| {
                m.file_infos
                    .iter()
                    .enumerate()
                    .filter(|(_, fi)| !fi.attrs.padding)
                    .map(|(idx, fi)| TorrentFileEntry {
                        index: idx,
                        path: fi.relative_filename.to_string_lossy().to_string(),
                        length: fi.len,
                        downloaded_bytes: file_progress.get(idx).copied().unwrap_or(0),
                        selected: selected_set
                            .as_ref()
                            .map(|s| s.contains(&idx))
                            .unwrap_or(true),
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        Ok(files)
    }

    /// Dynamically updates which sub-files should be downloaded for a torrent.
    /// Rejects empty selections, strips any invalid/padding indices, persists to SQLite,
    /// and resumes the torrent automatically if it was paused waiting for selection.
    pub async fn set_selected_files(&self, torrent_id: usize, selected: Vec<usize>) -> Result<()> {
        let handle = self.get_handle(torrent_id)?;
        let valid_indices: std::collections::HashSet<usize> = handle
            .with_metadata(|m| {
                m.file_infos
                    .iter()
                    .enumerate()
                    .filter(|(_, fi)| !fi.attrs.padding)
                    .map(|(idx, _)| idx)
                    .collect()
            })
            .map_err(|_| anyhow!("Torrent metadata is not ready yet — wait a moment and retry."))?;
        let set: std::collections::HashSet<usize> = selected
            .into_iter()
            .filter(|i| valid_indices.contains(i))
            .collect();
        if set.is_empty() {
            return Err(anyhow!("Select at least 1 file to download."));
        }
        self.session.update_only_files(&handle, &set).await?;
        let state_now = handle.stats().state;
        if matches!(state_now, librqbit::TorrentStatsState::Paused) {
            self.session
                .unpause(&handle)
                .await
                .context("failed to resume torrent after updating selected files")?;
        } else if handle.stats().finished {
            let _ = self.session.pause(&handle).await;
            self.session
                .unpause(&handle)
                .await
                .context("failed to reopen torrent after updating selected files")?;
        }
        if let Ok(mut timers) = self.run_timers.lock() {
            if let Some(t) = timers.get_mut(&torrent_id) {
                t.frozen = false;
                t.last_progress_at = Instant::now();
            }
        }
        let count = set.len();
        self.push_event(
            "INFO",
            "FILES",
            format!("Updated selected files for torrent #{torrent_id}: {count} selected"),
        );
        self.sync_handle_to_db(&handle, true);
        Ok(())
    }

    pub async fn remove(&self, torrent_id: usize, delete_files: bool) -> Result<()> {
        let (info_hash_opt, extra_paths): (Option<String>, Vec<std::path::PathBuf>) = self
            .get_handle(torrent_id)
            .ok()
            .map(|h| {
                let ih = format!("{:?}", h.info_hash());
                let out_dir = h.output_folder().to_path_buf();
                let mut paths = h
                    .with_metadata(|m| {
                        m.file_infos
                            .iter()
                            .filter(|fi| !fi.attrs.padding)
                            .filter(|fi| !fi.relative_filename.components().any(|c| matches!(c, std::path::Component::ParentDir)))
                            .map(|fi| out_dir.join(&fi.relative_filename))
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                if out_dir != self.config.download_dir && out_dir.starts_with(&self.config.download_dir) {
                    paths.push(out_dir);
                }
                (Some(ih), paths)
            })
            .unwrap_or((None, Vec::new()));

        self.session
            .delete(librqbit::api::TorrentIdOrHash::Id(torrent_id), delete_files)
            .await?;

        if delete_files {
            for p in &extra_paths {
                cleanup_disk_path(p, &self.config.download_dir);
            }
        }

        self.export_states
            .lock()
            .expect("export_states mutex")
            .remove(&torrent_id);
        self.db_sync_state
            .lock()
            .expect("db_sync_state mutex")
            .remove(&torrent_id);
        self.source_uris
            .lock()
            .expect("source_uris mutex")
            .remove(&torrent_id);
        self.last_steals
            .lock()
            .expect("last_steals mutex")
            .remove(&torrent_id);
        self.run_timers
            .lock()
            .expect("run_timers mutex")
            .remove(&torrent_id);
        let _ = self.store.delete_session(&torrent_id.to_string());
        if let Some(ref ih) = info_hash_opt {
            let _ = self.store.delete_session(ih);
        }
        tracing::info!(id = torrent_id, delete_files, "Torrent removed (disk verified)");
        self.push_event(
            "WARN",
            "REMOVE",
            format!("Removed torrent #{torrent_id} (delete_files={delete_files})"),
        );
        Ok(())
    }

    /// Live (or all-stage) per-peer breakdown for the Peers tab and concentric Swarm Graph.
    pub fn peers_detail(&self, torrent_id: usize) -> Vec<PeerDetail> {
        self.peers_detail_filtered(torrent_id, false)
    }

    /// Full peer stage breakdown (`Live`, `Connecting`, `Queued`, `Dead`) capped for mobile UI.
    pub fn peers_detail_filtered(&self, torrent_id: usize, include_all: bool) -> Vec<PeerDetail> {
        let Ok(handle) = self.get_handle(torrent_id) else {
            return Vec::new();
        };
        let Some(live) = handle.live() else {
            return Vec::new();
        };
        let filter = PeerStatsFilter {
            state: if include_all {
                PeerStatsFilterState::All
            } else {
                PeerStatsFilterState::Live
            },
        };
        let snap = live.per_peer_stats_snapshot(filter);
        let mut out: Vec<PeerDetail> = snap
            .peers
            .into_iter()
            .map(|(addr, p)| {
                let c = p.counters;
                let avg_ms = if c.downloaded_and_checked_pieces > 0 {
                    c.total_piece_download_ms / c.downloaded_and_checked_pieces as u64
                } else {
                    0
                };
                PeerDetail {
                    addr,
                    client: p.client_name.unwrap_or_else(|| "BitTorrent".into()),
                    kind: p
                        .conn_kind
                        .map(|k| format!("{k:?}").to_ascii_uppercase())
                        .unwrap_or_else(|| "TCP".into()),
                    state: p.state.to_string(),
                    downloaded_bytes: c.fetched_bytes,
                    uploaded_bytes: c.uploaded_bytes,
                    verified_pieces: c.downloaded_and_checked_pieces,
                    avg_piece_ms: avg_ms,
                    steals: c.times_i_stole,
                    stolen_from: c.times_stolen_from_me,
                    errors: c.errors,
                }
            })
            .collect();
        out.sort_by(|a, b| {
            let rank = |s: &str| match s.to_ascii_lowercase().as_str() {
                "live" => 0u8,
                "connecting" => 1,
                "queued" => 2,
                "not_needed" => 3,
                _ => 4,
            };
            rank(&a.state)
                .cmp(&rank(&b.state))
                .then_with(|| b.downloaded_bytes.cmp(&a.downloaded_bytes))
                .then_with(|| b.verified_pieces.cmp(&a.verified_pieces))
        });
        out.truncate(220);
        out
    }

    /// Compact packed piece bitfield (`1 bit per piece`) for 120 FPS Piece Map canvas.
    pub fn piece_bitfield(&self, torrent_id: usize) -> Option<BitfieldSnapshot> {
        let handle = self.get_handle(torrent_id).ok()?;
        let live = handle.live()?;
        let (total_pieces, bytes) = live.copy_have_bitfield_bytes()?;
        Some(BitfieldSnapshot {
            total_pieces,
            bytes,
        })
    }

    /// Extended piece map snapshot including piece length + live in-flight piece indices.
    pub fn piece_map_snapshot(&self, torrent_id: usize) -> Option<PieceMapSnapshot> {
        let handle = self.get_handle(torrent_id).ok()?;
        let live = handle.live()?;
        let (total_pieces, piece_length, bytes, inflight) = live.copy_piece_map_snapshot(512)?;
        Some(PieceMapSnapshot {
            total_pieces,
            piece_length,
            bytes,
            inflight,
        })
    }

    /// Push a structured event into the capped in-memory ring buffer for mobile Protocol Logs.
    pub fn push_event(&self, level: &str, tag: &str, message: impl Into<String>) {
        if let Ok(mut guard) = self.events.lock() {
            guard.0 = guard.0.wrapping_add(1);
            let seq = guard.0;
            if guard.1.len() >= MAX_ENGINE_EVENTS {
                guard.1.pop_front();
            }
            guard.1.push_back(EngineEvent {
                seq,
                ts_ms: now_ms(),
                level: level.to_string(),
                tag: tag.to_string(),
                message: message.into(),
            });
        }
    }

    pub fn recent_events(&self, since_seq: u64) -> Vec<EngineEvent> {
        self.events
            .lock()
            .map(|guard| {
                guard
                    .1
                    .iter()
                    .filter(|e| e.seq > since_seq)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Apply speed profile rate limits live without restarting the engine.
    pub fn set_speed_profile(&self, profile: SpeedProfile) -> RuntimeLimits {
        let ctx = self.network.lock().expect("net mutex").clone();
        let next = RuntimeLimits::compute(profile, self.config.device_tier, &ctx);
        self.session
            .ratelimits
            .set_download_bps(NonZeroU32::new(next.download_limit_bps.min(u32::MAX as u64) as u32));
        self.session
            .ratelimits
            .set_upload_bps(NonZeroU32::new(next.upload_limit_bps.min(u32::MAX as u64) as u32));
        *self.limits.lock().expect("limits mutex") = next.clone();
        tracing::info!(
            ?profile,
            dl_limit_bps = next.download_limit_bps,
            ul_limit_bps = next.upload_limit_bps,
            max_peers = next.max_peers_per_torrent,
            pipeline_max = next.max_pipeline_blocks,
            "Speed profile updated"
        );
        self.push_event(
            "INFO",
            "PROFILE",
            format!(
                "Switched to {:?} • dl={} ul={} peers={} pipe={}",
                profile,
                if next.download_limit_bps == 0 {
                    "∞".to_string()
                } else {
                    format!("{}KB/s", next.download_limit_bps / 1024)
                },
                if next.upload_limit_bps == 0 {
                    "∞".to_string()
                } else {
                    format!("{}KB/s", next.upload_limit_bps / 1024)
                },
                next.max_peers_per_torrent,
                next.max_pipeline_blocks
            ),
        );
        next
    }

    /// Apply explicit user caps/overrides live (0 = unlimited).
    pub fn set_custom_limits(
        &self,
        download_limit_bps: u64,
        upload_limit_bps: u64,
        max_peers: usize,
        max_pipeline_blocks: u32,
    ) -> RuntimeLimits {
        self.session
            .ratelimits
            .set_download_bps(NonZeroU32::new(download_limit_bps.min(u32::MAX as u64) as u32));
        self.session
            .ratelimits
            .set_upload_bps(NonZeroU32::new(upload_limit_bps.min(u32::MAX as u64) as u32));
        let mut limits = self.limits.lock().expect("limits mutex");
        limits.download_limit_bps = download_limit_bps;
        limits.upload_limit_bps = upload_limit_bps;
        if max_peers >= 8 {
            limits.max_peers_per_torrent = max_peers;
        }
        if max_pipeline_blocks >= 8 {
            limits.max_pipeline_blocks = max_pipeline_blocks;
        }
        let next = limits.clone();
        drop(limits);
        self.push_event(
            "INFO",
            "LIMITS",
            format!(
                "Custom limits: dl={}KB/s ul={}KB/s peers={} pipe={}",
                download_limit_bps / 1024,
                upload_limit_bps / 1024,
                next.max_peers_per_torrent,
                next.max_pipeline_blocks
            ),
        );
        next
    }

    /// Reserved hook for future Stremio-like loopback HTTP 206 playback.
    pub fn stream_endpoint(&self, torrent_id: usize, file_index: usize) -> Option<LoopbackStreamEndpoint> {
        let port = self.config.streaming_http_port?;
        Some(LoopbackStreamEndpoint::build(
            port,
            torrent_id,
            file_index,
            torrent_id.to_string(),
        ))
    }

    /// Capture a compact telemetry snapshot safe to push across FFI at 2-4 Hz.
    pub fn snapshot(&self) -> EngineSnapshot {
        let exports = self.export_states.lock().expect("export_states mutex").clone();
        let (sessions, fetched_map, total_dl, total_ul) = self.session.with_torrents(|iter| {
            let mut sessions = Vec::new();
            let mut fetched_map: HashMap<usize, u64> = HashMap::new();
            let mut total_dl = 0.0;
            let mut total_ul = 0.0;

            for (id, handle) in iter {
                let stats = handle.stats();
                let (dl_mbps, ul_mbps, peers, avg_piece_ms, fetched_bytes) = stats
                    .live
                    .as_ref()
                    .map(|l| {
                        let ps = &l.snapshot.peer_stats;
                        let counts = PeerCounts {
                            live: ps.live,
                            live_tcp: ps.live_tcp,
                            live_utp: ps.live_utp,
                            live_seeders: ps.live_seeders,
                            connecting: ps.connecting,
                            queued: ps.queued,
                            seen: ps.seen,
                            dead: ps.dead,
                            steals: ps.steals,
                        };
                        let avg_ms = l
                            .snapshot
                            .average_piece_download_time()
                            .map(|d| d.as_millis() as u64);
                        (
                            l.download_speed.mbps,
                            l.upload_speed.mbps,
                            counts,
                            avg_ms,
                            l.snapshot.fetched_bytes,
                        )
                    })
                    .unwrap_or_else(|| (0.0, 0.0, PeerCounts::default(), None, 0));
                fetched_map.insert(id, fetched_bytes);
                total_dl += dl_mbps;
                total_ul += ul_mbps;

                let is_paused = matches!(
                    stats.state,
                    librqbit::TorrentStatsState::Paused
                        | librqbit::TorrentStatsState::Initializing { paused: true }
                );
                let is_error = matches!(stats.state, librqbit::TorrentStatsState::Error);
                let is_initializing = matches!(
                    stats.state,
                    librqbit::TorrentStatsState::Initializing { paused: false }
                );
                // Never treat 0-byte / unresolved metadata as complete!
                let truly_finished = stats.finished && stats.total_bytes > 0;

                let progress_pct = if stats.total_bytes > 0 {
                    (stats.progress_bytes as f64 / stats.total_bytes as f64) * 100.0
                } else {
                    0.0
                };

                let state_label = if is_paused {
                    "Paused".to_string()
                } else if is_error {
                    "Error".to_string()
                } else if is_initializing {
                    "Initializing".to_string()
                } else if truly_finished {
                    "Finished".to_string()
                } else {
                    "Live".to_string()
                };
                let error_message = if is_error { stats.error.clone() } else { None };
                let eta_secs = if !truly_finished
                    && !is_paused
                    && !is_error
                    && dl_mbps > 0.05
                    && stats.total_bytes > stats.progress_bytes
                {
                    let rem_mb = (stats.total_bytes - stats.progress_bytes) as f64 / (1024.0 * 1024.0);
                    Some((rem_mb / dl_mbps).ceil() as u64)
                } else {
                    None
                };

                sessions.push(SessionSummary {
                    id,
                    info_hash: format!("{:?}", handle.info_hash()),
                    name: handle.name().unwrap_or_else(|| format!("torrent-{id}")),
                    total_bytes: stats.total_bytes,
                    downloaded_bytes: stats.progress_bytes,
                    uploaded_bytes: stats.uploaded_bytes,
                    download_mbps: dl_mbps,
                    upload_mbps: ul_mbps,
                    progress_pct,
                    finished: truly_finished,
                    export_state: exports.get(&id).copied().unwrap_or(ExportState::NotNeeded),
                    state_label,
                    peers,
                    avg_piece_ms,
                    elapsed_secs: 0,
                    eta_secs,
                    last_progress_secs: 0,
                    stall_secs: 0,
                    stall_status: "starting".to_string(),
                    error_message,
                });
            }

            (sessions, fetched_map, total_dl, total_ul)
        });

        let ts = now_ms();
        let now = Instant::now();
        let mut sessions = sessions;
        if let Ok(mut timers) = self.run_timers.lock() {
            for s in &mut sessions {
                if self.session.get(librqbit::api::TorrentIdOrHash::Id(s.id)).is_none() {
                    continue;
                }
                let is_paused = s.state_label == "Paused";
                let is_error = s.state_label == "Error";
                let combined_bytes = s
                    .downloaded_bytes
                    .saturating_add(fetched_map.get(&s.id).copied().unwrap_or(0));
                let entry = timers.entry(s.id).or_insert(TorrentTimerState {
                    last_tick: now,
                    active_ms: 0,
                    last_bytes: combined_bytes,
                    last_progress_at: now,
                    was_paused: is_paused,
                    frozen: s.finished,
                });
                if entry.was_paused && !is_paused {
                    entry.last_progress_at = now;
                }
                if combined_bytes > entry.last_bytes || s.download_mbps >= 0.01 {
                    entry.last_bytes = entry.last_bytes.max(combined_bytes);
                    entry.last_progress_at = now;
                }
                if !entry.frozen && !is_paused && !is_error && !s.finished {
                    let delta = now
                        .saturating_duration_since(entry.last_tick)
                        .as_millis()
                        .min(10_000) as u64;
                    entry.active_ms = entry.active_ms.saturating_add(delta);
                }
                entry.last_tick = now;
                entry.was_paused = is_paused;
                if s.finished || is_error {
                    entry.frozen = true;
                }
                let active_secs = entry.active_ms / 1_000;
                let idle_secs = now.saturating_duration_since(entry.last_progress_at).as_secs();
                s.elapsed_secs = active_secs;
                s.last_progress_secs = if is_paused || s.finished { 0 } else { idle_secs };
                let (status, stall_secs) = classify_stall_status(
                    &s.state_label,
                    s.finished,
                    s.total_bytes,
                    active_secs,
                    idle_secs,
                    s.download_mbps,
                    s.peers.live,
                    s.peers.live_seeders,
                );
                s.stall_status = status.to_string();
                s.stall_secs = stall_secs;
            }
        }
        for s in &sessions {
            let delta = if let Ok(mut map) = self.last_steals.lock() {
                let prev = map.insert(s.id, s.peers.steals).unwrap_or(0);
                s.peers.steals.saturating_sub(prev)
            } else {
                0
            };
            if delta >= 5 {
                self.push_event(
                    "INFO",
                    "STEAL",
                    format!(
                        "#{}: +{delta} piece recoveries (total {}, live {} peers)",
                        s.id, s.peers.steals, s.peers.live
                    ),
                );
            }
        }
        let alive: Vec<SessionSummary> = sessions
            .iter()
            .filter(|s| self.session.get(librqbit::api::TorrentIdOrHash::Id(s.id)).is_some())
            .cloned()
            .collect();
        self.sync_snapshots_to_db(&alive, &exports, ts);

        EngineSnapshot {
            timestamp_ms: ts,
            profile: self.config.profile,
            total_download_mbps: total_dl,
            total_upload_mbps: total_ul,
            sessions,
        }
    }

    fn sync_handle_to_db(&self, handle: &ManagedTorrent, force: bool) {
        let id = handle.id();
        let stats = handle.stats();
        let status_str = session_status_string(stats.finished, &format!("{:?}", stats.state));
        let name = handle
            .name()
            .unwrap_or_else(|| format!("{:?}", handle.info_hash()));
        let export_state = self
            .export_states
            .lock()
            .expect("export_states mutex")
            .get(&id)
            .copied()
            .unwrap_or_else(|| self.storage.initial_export_state());
        let ts = now_ms();
        self.maybe_upsert_session(
            id,
            &name,
            &format!("{:?}", handle.info_hash()),
            export_state,
            stats.total_bytes,
            stats.progress_bytes,
            stats.finished,
            &status_str,
            ts,
            force,
        );
    }

    fn sync_snapshots_to_db(
        &self,
        sessions: &[SessionSummary],
        exports: &HashMap<usize, ExportState>,
        ts: i64,
    ) {
        for s in sessions {
            let status_str = session_status_string(s.finished, &s.state_label);
            let export_state = exports
                .get(&s.id)
                .copied()
                .unwrap_or_else(|| self.storage.initial_export_state());
            self.maybe_upsert_session(
                s.id,
                &s.name,
                &s.info_hash,
                export_state,
                s.total_bytes,
                s.downloaded_bytes,
                s.finished,
                &status_str,
                ts,
                false,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn maybe_upsert_session(
        &self,
        id: usize,
        name: &str,
        fallback_source: &str,
        export_state: ExportState,
        total_bytes: u64,
        downloaded_bytes: u64,
        finished: bool,
        status: &str,
        ts: i64,
        force: bool,
    ) {
        let should_write = {
            let state_map = self.db_sync_state.lock().expect("db_sync_state mutex");
            match state_map.get(&id) {
                None => true,
                Some((last_ts, prev_finished, prev_status, prev_name)) => {
                    force
                        || *prev_finished != finished
                        || prev_status != status
                        || prev_name != name
                        || (ts - *last_ts >= 3_000 && !finished && status == "running")
                }
            }
        };
        if !should_write {
            return;
        }
        let source_uri = self
            .source_uris
            .lock()
            .expect("source_uris mutex")
            .get(&id)
            .cloned()
            .unwrap_or_else(|| fallback_source.to_string());
        if let Err(err) = self.store.upsert_session(&StoredSessionRecord {
            id: id.to_string(),
            name: name.to_string(),
            source_uri,
            download_dir: self.config.download_dir.to_string_lossy().to_string(),
            export_state,
            selected_files_json: None,
            total_bytes,
            downloaded_bytes,
            status: status.to_string(),
            updated_at_ms: ts,
        }) {
            tracing::warn!(id, error = %err, "Failed to sync session row to SQLite");
            return;
        }
        let mut state_map = self.db_sync_state.lock().expect("db_sync_state mutex");
        let prev_finished = state_map.get(&id).map(|v| v.1).unwrap_or(false);
        state_map.insert(id, (ts, finished, status.to_string(), name.to_string()));
        if finished && !prev_finished {
            tracing::info!(id, name, total_bytes, "Torrent completed & verified");
            self.push_event(
                "VERIFY",
                "COMPLETE",
                format!("#{id} {name} 100% verified ({total_bytes} bytes)"),
            );
        }
    }

    fn get_handle(&self, torrent_id: usize) -> Result<Arc<ManagedTorrent>> {
        self.session
            .get(librqbit::api::TorrentIdOrHash::Id(torrent_id))
            .ok_or_else(|| anyhow!("torrent {torrent_id} not found"))
    }
}

fn classify_stall_status(
    state_label: &str,
    finished: bool,
    total_bytes: u64,
    active_secs: u64,
    idle_secs: u64,
    dl_mbps: f64,
    live_peers: u32,
    live_seeders: u32,
) -> (&'static str, u64) {
    if state_label == "Paused" {
        return ("paused", 0);
    }
    if state_label == "Error" {
        return ("error", 0);
    }
    if finished && total_bytes > 0 {
        return ("complete", 0);
    }
    if total_bytes == 0 || active_secs < 12 {
        return ("starting", 0);
    }
    if idle_secs < 10 || dl_mbps >= 0.01 {
        return if live_seeders == 1 {
            ("low_seeders", 0)
        } else {
            ("healthy", 0)
        };
    }
    if live_peers == 0 && idle_secs >= 15 {
        return ("no_peers", idle_secs);
    }
    if live_seeders == 0 && idle_secs >= 15 {
        return ("no_seeders", idle_secs);
    }
    if idle_secs >= 20 {
        return ("stalled", idle_secs);
    }
    if live_seeders <= 1 {
        ("low_seeders", 0)
    } else {
        ("starting", 0)
    }
}

fn session_status_string(finished: bool, state_label: &str) -> String {
    match state_label {
        "Paused" => "paused".into(),
        "Error" => "error".into(),
        _ if finished => "completed".into(),
        _ => "running".into(),
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Defensively deletes leftover torrent files & empty parent folders strictly inside `root`.
fn cleanup_disk_path(path: &std::path::Path, root: &std::path::Path) {
    if !path.starts_with(root) || path == root {
        return;
    }
    if path.is_file() || path.is_symlink() {
        let _ = std::fs::remove_file(path);
    } else if path.is_dir() {
        let _ = std::fs::remove_dir_all(path);
    }
    // Remove now-empty intermediate parent folders strictly below `root`.
    let mut cur = path.parent();
    while let Some(dir) = cur {
        if dir == root || !dir.starts_with(root) {
            break;
        }
        if std::fs::remove_dir(dir).is_err() {
            break;
        }
        cur = dir.parent();
    }
}

#[cfg(test)]
mod delete_tests {
    use super::cleanup_disk_path;
    use std::fs;

    #[test]
    fn deletes_single_file_and_nested_folder_strictly_inside_root() {
        let base = std::env::temp_dir().join(format!("rawtorrent_del_test_{}", std::process::id()));
        let root = base.join("downloads");
        let nested = root.join("album").join("disc1");
        fs::create_dir_all(&nested).unwrap();
        let f1 = nested.join("movie.bin");
        let f2 = root.join("single.iso");
        fs::write(&f1, b"hello").unwrap();
        fs::write(&f2, b"world").unwrap();

        cleanup_disk_path(&f1, &root);
        cleanup_disk_path(&f2, &root);

        assert!(!f1.exists());
        assert!(!f2.exists());
        assert!(!nested.exists());
        assert!(!root.join("album").exists());
        assert!(root.exists()); // Root download dir itself must stay!

        // Never delete root itself.
        cleanup_disk_path(&root, &root);
        assert!(root.exists());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn stall_classifier_handles_grace_low_and_dead_seeders() {
        use super::classify_stall_status;
        assert_eq!(
            classify_stall_status("Initializing", false, 0, 3, 3, 0.0, 0, 0),
            ("starting", 0)
        );
        assert_eq!(
            classify_stall_status("Live", true, 0, 30, 30, 0.0, 0, 0),
            ("starting", 0)
        );
        assert_eq!(
            classify_stall_status("Live", false, 1000, 40, 20, 0.0, 0, 0),
            ("no_peers", 20)
        );
        assert_eq!(
            classify_stall_status("Live", false, 1000, 40, 18, 0.0, 3, 0),
            ("no_seeders", 18)
        );
        assert_eq!(
            classify_stall_status("Live", false, 1000, 40, 25, 0.0, 2, 1),
            ("stalled", 25)
        );
        assert_eq!(
            classify_stall_status("Live", false, 1000, 40, 2, 0.2, 1, 1),
            ("low_seeders", 0)
        );
        assert_eq!(
            classify_stall_status("Live", true, 1000, 40, 0, 0.0, 2, 2),
            ("complete", 0)
        );
        assert_eq!(
            classify_stall_status("Paused", false, 1000, 40, 30, 0.0, 0, 0),
            ("paused", 0)
        );
    }
}

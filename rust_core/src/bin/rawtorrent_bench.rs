//! Headless CLI speed benchmark runner for `rawtorrent_core`.
//!
//! Measures the exact KPIs needed to prove RawTorrent beats uTorrent,
//! BitTorrent App, and LibreTorrent:
//! - Time-to-First-Byte (TTFB)
//! - Time to 80% of peak speed (ramp-up)
//! - Peak & average MB/s (and MiB/s)
//! - Tail completion time (95% -> 100%)
//! - Total elapsed time

use anyhow::Result;
use clap::Parser;
use rawtorrent_core::{
    AddTorrentParams, DeviceTier, EngineConfig, RawTorrentEngine, SpeedProfile, TorrentSource,
};
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Debug, Parser)]
#[command(name = "rawtorrent-bench", about = "Benchmark RawTorrent native Rust engine")]
struct Args {
    /// Magnet URI or path to a local `.torrent` file.
    source: String,

    /// Destination folder (use app-specific POSIX path when benchmarking on Android!).
    #[arg(short, long, default_value = "./rawtorrent_bench_downloads")]
    output: PathBuf,

    /// Data directory for SQLite WAL DB and DHT cache.
    #[arg(long, default_value = "./rawtorrent_bench_data")]
    data_dir: PathBuf,

    /// Listening port.
    #[arg(short, long, default_value_t = 6881)]
    port: u16,

    /// Optional speed profile: eco, balanced, high, turbo
    #[arg(long, default_value = "turbo")]
    profile: String,

    /// Optional max duration in seconds (0 = wait until 100%).
    #[arg(long, default_value_t = 0)]
    timeout_secs: u64,

    /// Optional fresh run (skip loading prior fastresume state).
    #[arg(long, default_value_t = false)]
    fresh: bool,

    /// Override max peers per torrent (e.g. 64, 128, 256).
    #[arg(long)]
    max_peers: Option<usize>,

    /// Override max outstanding block requests per peer (e.g. 64, 128, 256).
    #[arg(long)]
    window: Option<u32>,

    /// Force TCP-only listener mode (disable uTP).
    #[arg(long, default_value_t = false)]
    tcp_only: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let args = Args::parse();
    let profile = match args.profile.as_str() {
        "eco" => SpeedProfile::Eco,
        "balanced" => SpeedProfile::Balanced,
        "high" => SpeedProfile::HighSpeed,
        _ => SpeedProfile::MaxTurbo,
    };

    let mut cfg = EngineConfig::desktop_default(args.output, args.data_dir);
    cfg.listen_port = args.port;
    cfg.profile = profile;
    cfg.device_tier = DeviceTier::Desktop;
    cfg.enable_fastresume = !args.fresh;
    cfg.peer_limit_override = args.max_peers;
    cfg.max_request_window_override = args.window;
    cfg.force_tcp_only = args.tcp_only;

    let engine = RawTorrentEngine::new(cfg).await?;
    let source = if args.source.starts_with("magnet:?") {
        TorrentSource::Magnet(args.source)
    } else {
        TorrentSource::TorrentFileBytes(std::fs::read(&args.source)?)
    };

    let started = Instant::now();
    let handle = engine
        .add_torrent(AddTorrentParams {
            source,
            selected_files: None,
            overwrite: true,
            label: None,
        })
        .await?;

    let mut ttfb: Option<Duration> = None;
    let mut reached_95_at: Option<Duration> = None;
    let mut peak_mbps: f64 = 0.0;
    let mut speed_samples: Vec<(Duration, f64)> = Vec::new();
    let mut prev_bytes: u64 = 0;
    let mut prev_at = started;

    println!(
        "Benchmark started (profile={profile:?}, max_peers={:?}, window={:?}, tcp_only={}, id={})...",
        args.max_peers,
        args.window,
        args.tcp_only,
        handle.id()
    );

    loop {
        tokio::time::sleep(Duration::from_millis(500)).await;
        let now = Instant::now();
        let elapsed = started.elapsed();
        let dt = now.duration_since(prev_at).as_secs_f64().max(0.001);
        prev_at = now;
        let snap = engine.snapshot();

        if let Some(s) = snap.sessions.iter().find(|s| s.id == handle.id()) {
            let wall_mbps = (s.downloaded_bytes.saturating_sub(prev_bytes) as f64 / (1024.0 * 1024.0)) / dt;
            prev_bytes = s.downloaded_bytes;
            if ttfb.is_none() && s.downloaded_bytes > 0 {
                ttfb = Some(elapsed);
            }
            if reached_95_at.is_none() && s.progress_pct >= 95.0 {
                reached_95_at = Some(elapsed);
            }
            if s.download_mbps > peak_mbps {
                peak_mbps = s.download_mbps;
            }
            speed_samples.push((elapsed, s.download_mbps));

            println!(
                "[{:>6.1}s] {:>5.1}% | ↓ {:>6.2} (wall {:>5.2}) pk {:>5.2} | peers {:>3} (T:{} U:{} S:{}) st:{} | {}ms/pc",
                elapsed.as_secs_f64(),
                s.progress_pct,
                s.download_mbps,
                wall_mbps,
                peak_mbps,
                s.peers.live,
                s.peers.live_tcp,
                s.peers.live_utp,
                s.peers.live_seeders,
                s.peers.steals,
                s.avg_piece_ms.map(|v| v.to_string()).unwrap_or_else(|| "-".into()),
            );

            if s.finished {
                let avg_mbps = if elapsed.as_secs_f64() > 0.0 {
                    (s.total_bytes as f64 / (1024.0 * 1024.0)) / elapsed.as_secs_f64()
                } else {
                    0.0
                };
                let time_to_80 = speed_samples
                    .iter()
                    .find(|(_, v)| *v >= peak_mbps * 0.8)
                    .map(|(t, _)| t.as_secs_f64())
                    .unwrap_or(-1.0);
                let tail = reached_95_at
                    .map(|t| elapsed.saturating_sub(t).as_secs_f64())
                    .unwrap_or(-1.0);

                println!("\n=== BENCHMARK COMPLETE ===");
                println!("Total time      : {:.2}s", elapsed.as_secs_f64());
                println!("TTFB            : {:.2}s", ttfb.map(|d| d.as_secs_f64()).unwrap_or(-1.0));
                println!("Time to 80% peak: {:.2}s", time_to_80);
                println!("Average speed   : {:.2} MiB/s", avg_mbps);
                println!("Peak speed      : {:.2} MB/s", peak_mbps);
                println!("Tail (95%->100%): {:.2}s", tail);
                break;
            }
        }

        if args.timeout_secs > 0 && elapsed.as_secs() >= args.timeout_secs {
            println!("Timeout reached at {:.1}s", elapsed.as_secs_f64());
            break;
        }
    }

    Ok(())
}

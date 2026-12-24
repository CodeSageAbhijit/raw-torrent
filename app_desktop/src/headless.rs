//! Real `UI Off Mode` runner.
//!
//! Invoked when the user switches to `UI Off` (or launches with `--ui-off`).
//! Never initializes GPUI, AppKit/Win32 windows, Metal/DirectX contexts, or font atlases!
//! Runs `rawtorrent_core` directly at unrestricted max speed until all active downloads
//! finish (resuming from `rqbit_state`), plays `sfx_complete.wav`, and posts desktop notices.
//! Supports seamless handoff back to Informative Mode via `~/.rawtorrent/reopen_ui`.

use crate::logging::{app_dirs, init_logging};
use crate::sounds::{self, SoundKind};
use rawtorrent_core::{DeviceTier, EngineConfig, RawTorrentEngine, SpeedProfile};
use std::collections::HashSet;
use std::time::Duration;

fn fmt_elapsed(secs: u64) -> String {
    if secs < 3600 {
        format!("{:02}:{:02}", secs / 60, secs % 60)
    } else {
        format!("{}h {:02}m", secs / 3600, (secs % 3600) / 60)
    }
}

fn fmt_eta(eta: Option<u64>) -> String {
    match eta {
        Some(s) if s > 0 && s < 60 => format!("{s}s"),
        Some(s) if s >= 60 && s < 3600 => format!("{}m {:02}s", s / 60, s % 60),
        Some(s) if s >= 3600 => format!("{}h {:02}m", s / 3600, (s % 3600) / 60),
        _ => "--".to_string(),
    }
}

pub fn run_ui_off_mode(sound_enabled: bool, optional_magnet: Option<String>) {
    let (download_dir, data_dir, log_path) = app_dirs();
    let _logs = init_logging(log_path.clone(), "UI-OFF");
    let status_file = data_dir.join("ui_off.status");
    let status_cleanup = status_file.clone();
    let reopen_signal = data_dir.join("reopen_ui");
    let _ = std::fs::remove_file(&reopen_signal);

    tracing::info!(
        download_dir = %download_dir.display(),
        data_dir = %data_dir.display(),
        sound_enabled,
        "UI Off Mode active — zero GPUI, zero GPU context, zero font memory"
    );
    sounds::notify_complete(
        "RawTorrent UI Off Mode Active",
        "Downloading headlessly at max speed (zero GPU/UI RAM). Relaunch RawTorrent anytime to restore UI.",
    );
    println!("RawTorrent UI Off Mode active (log: {})", log_path.display());

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .worker_threads(4)
        .build()
        .expect("tokio runtime");

    rt.block_on(async move {
        // Brief pause if handed off by UI process so port 6881 & SQLite WAL release cleanly.
        tokio::time::sleep(Duration::from_millis(450)).await;

        let mut cfg = EngineConfig::desktop_default(download_dir.clone(), data_dir.clone());
        cfg.profile = SpeedProfile::MaxTurbo;
        cfg.device_tier = DeviceTier::Desktop;
        let engine = match RawTorrentEngine::new(cfg).await {
            Ok(e) => e,
            Err(err) => {
                tracing::error!(error = %format!("{err:#}"), "UI Off Mode engine init failed");
                sounds::play(SoundKind::Error, sound_enabled);
                let _ = std::fs::remove_file(&status_file);
                return;
            }
        };

        if let Some(m) = optional_magnet {
            if let Err(err) = engine
                .add_torrent(rawtorrent_core::AddTorrentParams {
                    source: rawtorrent_core::TorrentSource::Magnet(m),
                    selected_files: None,
                    overwrite: true,
                    label: None,
                })
                .await
            {
                tracing::error!(error = %format!("{err:#}"), "Failed to add magnet in UI Off Mode");
                sounds::play(SoundKind::Error, sound_enabled);
            } else {
                sounds::play(SoundKind::Add, sound_enabled);
            }
        }

        let mut announced_done = HashSet::new();
        let mut idle_ticks = 0u32;

        loop {
            tokio::time::sleep(Duration::from_millis(800)).await;

            // Check if the user reopened Informative Mode — yield port 6881 cleanly!
            if reopen_signal.exists() {
                let _ = std::fs::remove_file(&reopen_signal);
                tracing::info!("Handing downloads back to Informative Mode UI");
                break;
            }

            let snap = engine.snapshot();
            let active = snap.sessions.iter().filter(|s| !s.finished).count();

            for s in &snap.sessions {
                if s.finished && announced_done.insert(s.id) {
                    let msg = format!("{} finished in {}", s.name, fmt_elapsed(s.elapsed_secs));
                    tracing::info!(id = s.id, elapsed_s = s.elapsed_secs, "DOWNLOAD_COMPLETE {}", s.name);
                    println!("[DONE] {msg}");
                    sounds::play(SoundKind::Complete, sound_enabled);
                    sounds::notify_complete("RawTorrent Complete", &msg);
                }
            }

            if let Some(primary) = snap.sessions.iter().find(|s| !s.finished) {
                idle_ticks = 0;
                let line = format!(
                    "pid={} pct={:.1} mbps={:.2} peers={} elapsed={} eta={} name={}",
                    std::process::id(),
                    primary.progress_pct,
                    snap.total_download_mbps,
                    primary.peers.live,
                    fmt_elapsed(primary.elapsed_secs),
                    fmt_eta(primary.eta_secs),
                    primary.name
                );
                let _ = std::fs::write(&status_file, line);
                tracing::info!(
                    pct = format!("{:.1}", primary.progress_pct),
                    dl_mbps = format!("{:.2}", snap.total_download_mbps),
                    peers = primary.peers.live,
                    elapsed = %fmt_elapsed(primary.elapsed_secs),
                    eta = %fmt_eta(primary.eta_secs),
                    steals = primary.peers.steals,
                    "UI_OFF_TICK {}",
                    primary.name
                );
                println!(
                    "[UI-OFF] {:5.1}% | ↓ {:5.1} MB/s | {} peers | elapsed {} | ETA {}",
                    primary.progress_pct,
                    snap.total_download_mbps,
                    primary.peers.live,
                    fmt_elapsed(primary.elapsed_secs),
                    fmt_eta(primary.eta_secs)
                );
            } else if snap.sessions.is_empty() {
                idle_ticks += 1;
                if idle_ticks >= 3 {
                    println!("No active downloads found. Exiting UI Off Mode.");
                    break;
                }
            } else if active == 0 {
                tokio::time::sleep(Duration::from_millis(650)).await;
                println!("All downloads finished. Exiting UI Off Mode.");
                break;
            }
        }
    });

    let _ = std::fs::remove_file(&status_cleanup);
}

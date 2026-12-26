#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Apple Music–styled multipage GPUI Desktop App (macOS & Windows).
//! Shares the exact same UI-agnostic `rawtorrent_core` engine as Android Flutter.
//!
//! Strictly two modes only:
//! - Normal / Informative Mode: Multipage Apple Music UI (Home, Queue, Live, Learn, Settings)
//!   with one focused viewer at a time (zero clutter!).
//! - UI Off Mode: Pure `#000000` in-app minimal screen showing ONLY ongoing downloads,
//!   time remaining (ETA), Cancel/Pause, and Back to Normal Mode — drops all canvas drawing,
//!   gradients, animations, and heavy polling to save GPU/CPU/battery without closing the app.

mod discover;
mod headless;
mod logging;
mod protocol_movie;
mod sounds;
mod theme;
mod updater;

use gpui::{
    Animation, AnimationExt as _, App, Bounds, Context, ElementId, FocusHandle, Image, ImageFormat,
    KeyBinding, KeyDownEvent, Menu, MenuItem, SharedString, TitlebarOptions, Window,
    WindowAppearance, WindowBounds, WindowOptions, actions, canvas, div, ease_out_quint, fill,
    img, linear_color_stop, linear_gradient, point, prelude::*, px, rgb, rgba, size,
};

actions!(rawtorrent, [Quit]);
use gpui_platform::application;
use logging::{SharedLogBuffer, app_dirs, init_logging};
use rawtorrent_core::{
    AddTorrentParams, DeviceTier, EngineConfig, EngineEvent, EngineSnapshot, PeerDetail,
    PieceMapSnapshot, RawTorrentEngine, RuntimeLimits, SpeedProfile, TorrentFileEntry,
    TorrentSource,
};
use sounds::SoundKind;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use theme::{
    APP_FONT, MusicPalette, artwork_gradient, fmt_elapsed, fmt_eta, fmt_eta_with_stall,
    fmt_session_timing, fmt_size, load_embedded_fonts, stall_warning_info,
};
use tokio::runtime::Runtime;

const LOGO_PNG: &[u8] = include_bytes!("../assets/logo.png");

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Home,
    Discover,
    Queue,
    Live,
    Learn,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LivePanel {
    Pipeline,
    Parts,
    People,
    Files,
    SpeedAndLogs,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum QueueFilter {
    All,
    Active,
    Paused,
    Done,
}

struct DesktopApp {
    rt: Arc<Runtime>,
    engine: Arc<Mutex<Option<Arc<RawTorrentEngine>>>>,
    logs: SharedLogBuffer,
    download_dir: PathBuf,
    logo_image: Arc<Image>,
    logo_pulse_seq: usize,
    snapshot: EngineSnapshot,
    limits: Option<RuntimeLimits>,
    speed_history: Vec<f32>,
    peak_mbps: f64,
    selected_id: Option<usize>,
    piece_map: Option<PieceMapSnapshot>,
    peers: Vec<PeerDetail>,
    events: Vec<EngineEvent>,
    last_event_seq: u64,
    page: Page,
    live_panel: LivePanel,
    queue_filter: QueueFilter,
    ui_off: bool,
    show_add_modal: bool,
    magnet_input: String,
    magnet_focus: FocusHandle,
    toast: Option<(String, bool, Instant)>,
    dark_override: Option<bool>,
    sound_enabled: bool,
    announced_done: HashSet<usize>,
    last_detail_poll: Instant,
    last_log_tick: Instant,
    engine_status: Arc<Mutex<String>>,
    phase: f32,
    movie_chapter: usize,
    movie_playing: bool,
    movie_voice_on: bool,
    movie_chapter_started: Instant,
    movie_paused_elapsed: f32,
    movie_anim_t: f32,
    last_snap_poll: Instant,
    smooth_speed_history: Vec<f32>,
    remove_confirm: Option<(usize, String, bool)>, // (id, name, delete_files)
    discover_query: String,
    discover_cursor: usize,
    discover_focus: FocusHandle,
    discover_category: &'static str,
    discover_sort: discover::SortMode,
    discover_hide_dead: bool,
    discover_safe_search: bool,
    discover_hindi: bool,
    discover_expanded_id: Option<String>,
    discover_results: Arc<Mutex<Option<(u64, Result<discover::SearchBatch, String>)>>>,
    discover_more_results: Arc<Mutex<Option<(u64, Result<(Vec<discover::DiscoverItem>, usize, usize), String>)>>>,
    discover_search_seq: u64,
    discover_loading_more: bool,
    discover_shown: Vec<discover::DiscoverItem>,
    discover_academic_matches: usize,
    discover_archive_total: usize,
    discover_archive_loaded: usize,
    discover_filtered_adult: usize,
    discover_detected_intent: discover::QueryIntent,
    discover_confirm_item: Option<discover::DiscoverItem>,
    discover_searching: bool,
    discover_error: Option<String>,
    discover_downloading: Arc<Mutex<HashSet<String>>>,
    discover_pending_toast: Arc<Mutex<VecDeque<(String, bool)>>>,
    stall_snoozed_until: HashMap<usize, Instant>,
    uoff_confirm_cancel: Option<usize>,
    pending_file_pick: Arc<Mutex<VecDeque<usize>>>,
    pending_add_results: Arc<Mutex<VecDeque<Result<usize, String>>>>,
    resolving_magnets: usize,
    file_picker_modal: Option<(usize, String, Vec<TorrentFileEntry>, HashSet<usize>)>,
    files_list: Vec<TorrentFileEntry>,
    files_draft: HashSet<usize>,
    files_loaded_for: Option<usize>,
    available_update: Arc<Mutex<Option<updater::UpdateInfo>>>,
    update_checking: Arc<Mutex<bool>>,
    update_check_msg: Arc<Mutex<Option<String>>>,
    update_downloading: bool,
    update_modal_open: bool,
    update_progress: Arc<Mutex<updater::UpdateProgress>>,
    update_error: Option<String>,
    update_result: Arc<Mutex<Option<Result<String, String>>>>,
}

impl DesktopApp {
    fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        logs: SharedLogBuffer,
        download_dir: PathBuf,
        data_dir: PathBuf,
    ) -> Self {
        let rt = Arc::new(
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .worker_threads(4)
                .build()
                .expect("tokio runtime"),
        );

        let engine: Arc<Mutex<Option<Arc<RawTorrentEngine>>>> = Arc::new(Mutex::new(None));
        let engine_status = Arc::new(Mutex::new("Starting engine…".to_string()));

        let eng_c = engine.clone();
        let st_c = engine_status.clone();
        let dl_c = download_dir.clone();
        let data_c = data_dir.clone();
        rt.spawn(async move {
            let mut cfg = EngineConfig::desktop_default(dl_c, data_c);
            cfg.profile = SpeedProfile::MaxTurbo;
            cfg.device_tier = DeviceTier::Desktop;
            match RawTorrentEngine::new(cfg).await {
                Ok(e) => {
                    tracing::info!("RawTorrent GPUI engine ready (unrestricted max speed)");
                    *eng_c.lock().unwrap() = Some(Arc::new(e));
                    *st_c.lock().unwrap() = "Ready · Unrestricted Max Speed".to_string();
                }
                Err(err) => {
                    tracing::error!(error = %format!("{err:#}"), "Engine init failed");
                    *st_c.lock().unwrap() = "Unable to start downloads right now. Please reopen the app.".to_string();
                }
            }
        });

        let magnet_focus = cx.focus_handle();
        let discover_focus = cx.focus_handle();
        let available_update: Arc<Mutex<Option<updater::UpdateInfo>>> = Arc::new(Mutex::new(None));
        {
            let slot = available_update.clone();
            rt.spawn(async move {
                if let Some(info) = updater::check_for_update().await {
                    if let Ok(mut g) = slot.lock() {
                        *g = Some(info);
                    }
                }
            });
        }
        let _ = window.appearance();
        let logo_image = Arc::new(Image::from_bytes(ImageFormat::Png, LOGO_PNG.to_vec()));

        // Adaptive frame timer:
        // - ~40 FPS (25ms) on Live (silky smooth radar & waveform interpolation!)
        // - 50ms on Learn (smooth synced subtitles & architecture step highlights!)
        // - 500ms on Home/Queue/Settings (ultra light)
        // - 1000ms in UI Off Mode (minimal rendering)
        cx.spawn(async move |this, cx| {
            loop {
                let (is_ui_off, page, movie_playing, upd_open) = this
                    .read_with(cx, |v, _| (v.ui_off, v.page, v.movie_playing, v.update_modal_open))
                    .unwrap_or((false, Page::Home, false, false));
                let sleep_ms = if is_ui_off {
                    1000
                } else if upd_open {
                    60
                } else if page == Page::Live {
                    25
                } else if page == Page::Learn && movie_playing {
                    16
                } else {
                    500
                };
                cx.background_executor()
                    .timer(Duration::from_millis(sleep_ms))
                    .await;
                let ok = this
                    .update(cx, |view, cx| {
                        if !view.ui_off && view.page == Page::Live {
                            view.tick_live_animation();
                        } else if !view.ui_off && view.page == Page::Learn && view.movie_playing {
                            view.tick_movie();
                        } else {
                            view.poll_engine();
                        }
                        cx.notify();
                    })
                    .is_ok();
                if !ok {
                    break;
                }
            }
        })
        .detach();

        Self {
            rt,
            engine,
            logs,
            download_dir,
            logo_image,
            logo_pulse_seq: 0,
            snapshot: EngineSnapshot {
                timestamp_ms: 0,
                profile: SpeedProfile::MaxTurbo,
                total_download_mbps: 0.0,
                total_upload_mbps: 0.0,
                sessions: Vec::new(),
            },
            limits: None,
            speed_history: vec![0.0; 56],
            peak_mbps: 0.0,
            selected_id: None,
            piece_map: None,
            peers: Vec::new(),
            events: Vec::new(),
            last_event_seq: 0,
            page: Page::Home,
            live_panel: LivePanel::Pipeline,
            queue_filter: QueueFilter::All,
            ui_off: false,
            show_add_modal: false,
            magnet_input: String::new(),
            magnet_focus,
            toast: None,
            dark_override: None,
            sound_enabled: true,
            announced_done: HashSet::new(),
            last_detail_poll: Instant::now() - Duration::from_secs(5),
            last_log_tick: Instant::now(),
            engine_status,
            phase: 0.0,
            movie_chapter: 0,
            movie_playing: true,
            movie_voice_on: true,
            movie_chapter_started: Instant::now(),
            movie_paused_elapsed: 0.0,
            movie_anim_t: 0.0,
            last_snap_poll: Instant::now() - Duration::from_secs(2),
            smooth_speed_history: vec![0.0; 56],
            remove_confirm: None,
            discover_query: String::new(),
            discover_cursor: 0,
            discover_focus,
            discover_category: "All",
            discover_sort: discover::SortMode::BestMatch,
            discover_hide_dead: false,
            discover_safe_search: true,
            discover_hindi: false,
            discover_expanded_id: None,
            discover_results: Arc::new(Mutex::new(None)),
            discover_more_results: Arc::new(Mutex::new(None)),
            discover_search_seq: 0,
            discover_loading_more: false,
            discover_shown: Vec::new(),
            discover_academic_matches: 0,
            discover_archive_total: 0,
            discover_archive_loaded: 0,
            discover_filtered_adult: 0,
            discover_detected_intent: discover::QueryIntent::General,
            discover_confirm_item: None,
            discover_searching: false,
            discover_error: None,
            discover_downloading: Arc::new(Mutex::new(HashSet::new())),
            discover_pending_toast: Arc::new(Mutex::new(VecDeque::new())),
            stall_snoozed_until: HashMap::new(),
            uoff_confirm_cancel: None,
            pending_file_pick: Arc::new(Mutex::new(VecDeque::new())),
            pending_add_results: Arc::new(Mutex::new(VecDeque::new())),
            resolving_magnets: 0,
            file_picker_modal: None,
            files_list: Vec::new(),
            files_draft: HashSet::new(),
            files_loaded_for: None,
            available_update,
            update_checking: Arc::new(Mutex::new(false)),
            update_check_msg: Arc::new(Mutex::new(None)),
            update_downloading: false,
            update_modal_open: false,
            update_progress: Arc::new(Mutex::new(updater::UpdateProgress::default())),
            update_error: None,
            update_result: Arc::new(Mutex::new(None)),
        }
    }

    fn current_movie_elapsed(&self) -> f32 {
        if self.movie_playing {
            self.movie_paused_elapsed + self.movie_chapter_started.elapsed().as_secs_f32()
        } else {
            self.movie_paused_elapsed
        }
    }

    fn start_movie_chapter(&mut self, idx: usize) {
        self.movie_chapter = idx.min(protocol_movie::CHAPTERS.len() - 1);
        self.movie_paused_elapsed = 0.0;
        self.movie_chapter_started = Instant::now();
        if self.movie_playing && self.movie_voice_on && self.sound_enabled {
            sounds::play_narration(self.movie_chapter, true);
        } else {
            sounds::stop_narration();
        }
    }

    fn tick_live_animation(&mut self) {
        // Effortless continuous ~40 FPS orbital rotation & bar interpolation
        self.phase = (self.phase + 0.025) % (std::f32::consts::TAU * 100.0);
        for (s, &target) in self
            .smooth_speed_history
            .iter_mut()
            .zip(self.speed_history.iter())
        {
            *s += (target - *s) * 0.16;
        }
        // Only query the Rust torrent engine every 500ms (zero overhead!)
        if self.last_snap_poll.elapsed() >= Duration::from_millis(500) {
            self.last_snap_poll = Instant::now();
            self.poll_engine();
        }
    }

    fn tick_movie(&mut self) {
        self.movie_anim_t += 0.016;
        let ch_dur = protocol_movie::CHAPTERS[self.movie_chapter.min(protocol_movie::CHAPTERS.len() - 1)].duration_secs + 0.6;
        if self.current_movie_elapsed() >= ch_dur {
            let next = (self.movie_chapter + 1) % protocol_movie::CHAPTERS.len();
            self.start_movie_chapter(next);
        }
        if self.last_snap_poll.elapsed() >= Duration::from_secs(1) {
            self.last_snap_poll = Instant::now();
            self.poll_engine();
        }
    }

    fn palette(&self, window: &Window) -> MusicPalette {
        let is_dark = self.dark_override.unwrap_or_else(|| {
            matches!(
                window.appearance(),
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            )
        });
        if is_dark {
            MusicPalette::dark()
        } else {
            MusicPalette::light()
        }
    }

    fn show_toast(&mut self, msg: impl Into<String>, is_err: bool) {
        let text = msg.into();
        if is_err {
            sounds::play(SoundKind::Error, self.sound_enabled);
        }
        self.toast = Some((text, is_err, Instant::now() + Duration::from_secs(3)));
    }

    fn current_engine(&self) -> Option<Arc<RawTorrentEngine>> {
        self.engine.lock().ok().and_then(|g| g.clone())
    }

    fn poll_engine(&mut self) {
        if !self.ui_off {
            self.phase = (self.phase + 0.07) % (std::f32::consts::TAU * 100.0);
        }

        if let Some((_, _, expires)) = &self.toast {
            if Instant::now() > *expires {
                self.toast = None;
            }
        }

        // Drain background Discover, update, and async action states even when off Discover page!
        self.sync_discover_state();

        let Some(eng) = self.current_engine() else {
            return;
        };

        let snap = eng.snapshot();
        let active_ids: HashSet<usize> = snap.sessions.iter().map(|s| s.id).collect();
        self.announced_done.retain(|id| active_ids.contains(id));
        self.stall_snoozed_until
            .retain(|id, until| active_ids.contains(id) && *until > Instant::now());
        if self
            .uoff_confirm_cancel
            .is_some_and(|id| !active_ids.contains(&id))
        {
            self.uoff_confirm_cancel = None;
        }

        for s in &snap.sessions {
            if s.finished && self.announced_done.insert(s.id) {
                sounds::play(SoundKind::Complete, self.sound_enabled);
                let msg = format!("Finished {} in {}", s.name, fmt_elapsed(s.elapsed_secs));
                tracing::info!(id = s.id, elapsed_s = s.elapsed_secs, "DOWNLOAD_COMPLETE {}", s.name);
                sounds::notify_complete("RawTorrent Complete", &msg);
                self.toast = Some((msg, false, Instant::now() + Duration::from_secs(4)));
            }
        }

        let prev_selected = self.selected_id;
        if self.selected_id.is_none()
            || !snap.sessions.iter().any(|s| Some(s.id) == self.selected_id)
        {
            self.selected_id = snap
                .sessions
                .iter()
                .find(|s| !s.finished)
                .or_else(|| snap.sessions.first())
                .map(|s| s.id);
        }
        if self.selected_id != prev_selected {
            self.piece_map = None;
            self.peers.clear();
            self.files_list.clear();
            self.files_draft.clear();
            self.files_loaded_for = None;
            self.events.clear();
            self.last_event_seq = 0;
            self.last_detail_poll = Instant::now() - Duration::from_secs(5);
        }

        if self.last_log_tick.elapsed() >= Duration::from_secs(1) {
            self.last_log_tick = Instant::now();
            if let Some(primary) = snap.sessions.iter().find(|s| !s.finished) {
                tracing::info!(
                    pct = format!("{:.1}", primary.progress_pct),
                    dl_mbps = format!("{:.2}", snap.total_download_mbps),
                    peers = primary.peers.live,
                    elapsed = %fmt_elapsed(primary.elapsed_secs),
                    eta = %fmt_eta(primary.eta_secs, primary.finished, primary.state_label.to_lowercase().contains("paused")),
                    ui_off = self.ui_off,
                    "TICK {}",
                    primary.name
                );
            }
        }

        // Drain non-blocking add_magnet / URL results completed on the tokio pool!
        loop {
            let next_add = self
                .pending_add_results
                .lock()
                .ok()
                .and_then(|mut g| g.pop_front());
            let Some(res) = next_add else {
                break;
            };
            self.resolving_magnets = self.resolving_magnets.saturating_sub(1);
            match res {
                Ok(id) => {
                    self.selected_id = Some(id);
                    if let Ok(mut g) = self.pending_file_pick.lock() {
                        g.push_back(id);
                    }
                    sounds::play(SoundKind::Add, self.sound_enabled);
                    self.show_toast("Added to Downloads", false);
                    self.last_detail_poll = Instant::now() - Duration::from_secs(5);
                }
                Err(msg) => {
                    sounds::play(SoundKind::Error, self.sound_enabled);
                    self.show_toast(msg, true);
                }
            }
        }

        // Auto-open File Selector modal when a newly added multi-file torrent gets metadata!
        if self.file_picker_modal.is_none() {
            let next_pid = self.pending_file_pick.lock().ok().and_then(|mut g| g.pop_front());
            if let Some(pid) = next_pid {
                match eng.list_files(pid) {
                    Ok(files) if !files.is_empty() => {
                        if files.len() > 1 {
                            let tname = snap
                                .sessions
                                .iter()
                                .find(|s| s.id == pid)
                                .map(|s| s.name.clone())
                                .unwrap_or_else(|| "Multi-file Download".to_string());
                            let sel: HashSet<usize> = files.iter().map(|f| f.index).collect();
                            self.file_picker_modal = Some((pid, tname, files, sel));
                        }
                    }
                    _ => {
                        // Metadata not ready yet — put it back at the tail so we check next tick.
                        if let Ok(mut g) = self.pending_file_pick.lock() {
                            g.push_back(pid);
                        }
                    }
                }
            }
        }

        // In UI Off Mode: skip heavy limits, speed history, piece map, peer list, and event polling!
        if !self.ui_off {
            self.limits = Some(eng.effective_limits());
            if snap.total_download_mbps > self.peak_mbps {
                self.peak_mbps = snap.total_download_mbps;
            }
            self.speed_history.push(snap.total_download_mbps as f32);
            if self.speed_history.len() > 56 {
                self.speed_history.remove(0);
            }

            if self.page == Page::Live && self.last_detail_poll.elapsed() >= Duration::from_millis(700)
            {
                self.last_detail_poll = Instant::now();
                if let Some(id) = self.selected_id {
                    match self.live_panel {
                        LivePanel::Parts => self.piece_map = eng.piece_map_snapshot(id),
                        LivePanel::Files => {
                            if let Ok(list) = eng.list_files(id) {
                                if self.files_loaded_for != Some(id) {
                                    self.files_draft = list
                                        .iter()
                                        .filter(|f| f.selected)
                                        .map(|f| f.index)
                                        .collect();
                                    self.files_loaded_for = Some(id);
                                }
                                self.files_list = list;
                            }
                        }
                        LivePanel::People => {
                            let mut peers = eng.peers_detail_filtered(id, true);
                            peers.sort_by(|a, b| {
                                b.downloaded_bytes
                                    .cmp(&a.downloaded_bytes)
                                    .then_with(|| b.verified_pieces.cmp(&a.verified_pieces))
                            });
                            self.peers = peers;
                        }
                        LivePanel::SpeedAndLogs => {
                            let fresh = eng.recent_events(self.last_event_seq);
                            for ev in fresh {
                                if ev.seq > self.last_event_seq {
                                    self.last_event_seq = ev.seq;
                                }
                                self.events.insert(0, ev);
                            }
                            if self.events.len() > 120 {
                                self.events.truncate(120);
                            }
                        }
                        LivePanel::Pipeline => {}
                    }
                }
            }
        }

        self.snapshot = snap;
    }

    fn on_logo_click(&mut self) {
        self.logo_pulse_seq = self.logo_pulse_seq.wrapping_add(1);
        sounds::play(SoundKind::Logo, self.sound_enabled);
        self.toast = Some((
            format!(
                "RawTorrent v{} · Peak {:.1} MB/s",
                env!("CARGO_PKG_VERSION"),
                self.peak_mbps
            ),
            false,
            Instant::now() + Duration::from_secs(3),
        ));
    }

    fn open_add_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        sounds::play(SoundKind::Click, self.sound_enabled);
        self.show_add_modal = true;
        // Pre-fill magnet link if clipboard already has one!
        if self.magnet_input.is_empty() {
            if let Some(clip) = cx.read_from_clipboard().and_then(|c| c.text()) {
                let c = clip.trim();
                if c.starts_with("magnet:?") {
                    self.magnet_input = c.to_string();
                }
            }
        }
        self.magnet_focus.focus(window, cx);
    }

    fn add_magnet(&mut self, raw: String) {
        let trimmed = raw.trim().to_string();
        if !trimmed.starts_with("magnet:?") && !trimmed.starts_with("http://") && !trimmed.starts_with("https://") {
            self.show_toast("Paste a valid magnet:? or .torrent URL", true);
            return;
        }
        let Some(eng) = self.current_engine() else {
            self.show_toast("Engine is still starting…", true);
            return;
        };
        let eng_clone = eng.clone();
        let results_slot = self.pending_add_results.clone();
        self.magnet_input.clear();
        self.show_add_modal = false;
        self.resolving_magnets += 1;
        sounds::play(SoundKind::Click, self.sound_enabled);
        self.show_toast("Resolving torrent metadata in background…", false);
        self.rt.spawn(async move {
            let res = eng_clone
                .add_torrent(AddTorrentParams {
                    source: TorrentSource::Magnet(trimmed),
                    selected_files: None,
                    overwrite: true,
                    label: None,
                })
                .await
                .map(|h| h.id())
                .map_err(|_| "Could not add this download. Please check the link or file.".to_string());
            if let Ok(mut g) = results_slot.lock() {
                g.push_back(res);
            }
        });
    }

    fn open_torrent_file(&mut self, cx: &mut Context<Self>) {
        sounds::play(SoundKind::Click, self.sound_enabled);
        let Some(eng) = self.current_engine() else {
            self.show_toast("Engine is still starting…", true);
            return;
        };
        let rt = self.rt.clone();
        let sound_enabled = self.sound_enabled;
        cx.spawn(async move |this, cx| {
            let picked: Option<PathBuf> = cx
                .background_executor()
                .spawn(async move {
                    #[cfg(target_os = "macos")]
                    {
                        let out = std::process::Command::new("/usr/bin/osascript")
                            .args([
                                "-e",
                                "POSIX path of (choose file with prompt \"Choose a .torrent file\" of type {\"torrent\"})",
                            ])
                            .output()
                            .ok()?;
                        if !out.status.success() {
                            return None;
                        }
                        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                        if s.is_empty() {
                            None
                        } else {
                            Some(PathBuf::from(s))
                        }
                    }
                    #[cfg(not(target_os = "macos"))]
                    {
                        rfd::FileDialog::new()
                            .add_filter("BitTorrent", &["torrent"])
                            .pick_file()
                    }
                })
                .await;

            let Some(path) = picked else {
                return;
            };
            let outcome: Result<usize, String> = cx
                .background_executor()
                .spawn(async move {
                    let bytes =
                        std::fs::read(&path).map_err(|e| format!("Could not read file: {e}"))?;
                    let handle = rt
                        .block_on(eng.add_torrent(AddTorrentParams {
                            source: TorrentSource::TorrentFileBytes(bytes),
                            selected_files: None,
                            overwrite: true,
                            label: None,
                        }))
                        .map_err(|_| "Could not add this download. Please check the link or file.".to_string())?;
                    Ok(handle.id())
                })
                .await;

            let _ = this.update(cx, |view, cx| {
                match outcome {
                    Ok(id) => {
                        view.show_add_modal = false;
                        view.selected_id = Some(id);
                        if let Ok(mut g) = view.pending_file_pick.lock() {
                            g.push_back(id);
                        }
                        sounds::play(SoundKind::Add, sound_enabled);
                        view.show_toast("Added .torrent to Downloads", false);
                        view.last_detail_poll = Instant::now() - Duration::from_secs(5);
                        view.poll_engine();
                    }
                    Err(msg) => view.show_toast(msg, true),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn toggle_pause(&mut self, id: usize, paused: bool) {
        sounds::play(SoundKind::Toggle, self.sound_enabled);
        let Some(eng) = self.current_engine() else {
            return;
        };
        let toast_slot = self.discover_pending_toast.clone();
        self.rt.spawn(async move {
            let res = if paused {
                eng.unpause(id).await
            } else {
                eng.pause(id).await
            };
            if let Err(err) = res {
                if let Ok(mut q) = toast_slot.lock() {
                    q.push_back(("That action couldn't be completed. Please try again.".to_string(), true));
                }
            }
        });
    }

    fn cancel_torrent(&mut self, id: usize, delete_files: bool) {
        sounds::play(SoundKind::Toggle, self.sound_enabled);
        let Some(eng) = self.current_engine() else {
            return;
        };
        self.uoff_confirm_cancel = None;
        self.stall_snoozed_until.remove(&id);
        let toast_slot = self.discover_pending_toast.clone();
        let ok_msg = if delete_files {
            "Download deleted & files removed".to_string()
        } else {
            "Removed from queue (files kept)".to_string()
        };
        if self.selected_id == Some(id) {
            self.selected_id = None;
            self.piece_map = None;
            self.peers.clear();
            self.files_list.clear();
            self.files_draft.clear();
            self.files_loaded_for = None;
        }
        self.rt.spawn(async move {
            let outcome = match eng.remove(id, delete_files).await {
                Ok(()) => (ok_msg, false),
                Err(err) => (format!("Remove failed: {err:#}"), true),
            };
            if let Ok(mut q) = toast_slot.lock() {
                q.push_back(outcome);
            }
        });
    }

    fn open_downloads_folder(&self) {
        sounds::play(SoundKind::Click, self.sound_enabled);
        #[cfg(target_os = "macos")]
        {
            let _ = std::process::Command::new("/usr/bin/open")
                .arg(&self.download_dir)
                .spawn();
        }
        #[cfg(target_os = "windows")]
        {
            let _ = std::process::Command::new("explorer")
                .arg(&self.download_dir)
                .spawn();
        }
    }

    fn handle_discover_key(&mut self, ev: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        let len_chars = self.discover_query.chars().count();
        self.discover_cursor = self.discover_cursor.min(len_chars);

        let byte_idx_at = |s: &str, char_idx: usize| -> usize {
            s.char_indices().nth(char_idx).map(|(b, _)| b).unwrap_or(s.len())
        };

        if (ks.modifiers.platform || ks.modifiers.control) && ks.key.eq_ignore_ascii_case("v") {
            if let Some(clip) = cx.read_from_clipboard().and_then(|c| c.text()) {
                let ins = clip.trim();
                let pos = byte_idx_at(&self.discover_query, self.discover_cursor);
                self.discover_query.insert_str(pos, ins);
                self.discover_cursor += ins.chars().count();
                cx.notify();
            }
            return;
        }
        if (ks.modifiers.platform || ks.modifiers.control) && ks.key.eq_ignore_ascii_case("a") {
            self.discover_cursor = self.discover_query.chars().count();
            cx.notify();
            return;
        }
        match ks.key.as_str() {
            "left" => {
                if self.discover_cursor > 0 {
                    self.discover_cursor -= 1;
                }
                cx.notify();
            }
            "right" => {
                if self.discover_cursor < len_chars {
                    self.discover_cursor += 1;
                }
                cx.notify();
            }
            "home" => {
                self.discover_cursor = 0;
                cx.notify();
            }
            "end" => {
                self.discover_cursor = len_chars;
                cx.notify();
            }
            "enter" => {
                self.run_discover_search(cx);
            }
            "backspace" => {
                if self.discover_cursor > 0 {
                    let start = byte_idx_at(&self.discover_query, self.discover_cursor - 1);
                    let end = byte_idx_at(&self.discover_query, self.discover_cursor);
                    self.discover_query.replace_range(start..end, "");
                    self.discover_cursor -= 1;
                    cx.notify();
                }
            }
            "delete" => {
                if self.discover_cursor < len_chars {
                    let start = byte_idx_at(&self.discover_query, self.discover_cursor);
                    let end = byte_idx_at(&self.discover_query, self.discover_cursor + 1);
                    self.discover_query.replace_range(start..end, "");
                    cx.notify();
                }
            }
            "escape" => {
                self.discover_query.clear();
                self.discover_cursor = 0;
                self.discover_shown.clear();
                self.discover_error = None;
                cx.notify();
            }
            _ => {
                if let Some(ch) = &ks.key_char {
                    if !ks.modifiers.platform && !ks.modifiers.control && !ch.is_empty() {
                        let pos = byte_idx_at(&self.discover_query, self.discover_cursor);
                        self.discover_query.insert_str(pos, ch);
                        self.discover_cursor += ch.chars().count();
                        cx.notify();
                    }
                }
            }
        }
    }

    fn run_discover_search(&mut self, cx: &mut Context<Self>) {
        let q = self.discover_query.trim().to_string();
        if q.is_empty() {
            self.discover_search_seq = self.discover_search_seq.wrapping_add(1);
            self.discover_shown.clear();
            self.discover_academic_matches = 0;
            self.discover_archive_total = 0;
            self.discover_archive_loaded = 0;
            self.discover_filtered_adult = 0;
            self.discover_expanded_id = None;
            self.discover_error = None;
            self.discover_searching = false;
            self.discover_loading_more = false;
            cx.notify();
            return;
        }
        self.discover_search_seq = self.discover_search_seq.wrapping_add(1);
        let seq = self.discover_search_seq;
        let cat = self.discover_category.to_string();
        let safe = self.discover_safe_search;
        let hindi = self.discover_hindi;
        let results_slot = self.discover_results.clone();
        self.discover_searching = true;
        self.discover_loading_more = false;
        self.discover_expanded_id = None;
        self.discover_error = None;
        let rt = self.rt.clone();
        rt.spawn(async move {
            // `language` selects a Hindi/multi filter; None = no language preference.
            let language = if hindi { Some("hindi") } else { None };
            let res = discover::search_all(&q, &cat, safe, language).await;
            if let Ok(mut g) = results_slot.lock() {
                *g = Some((seq, res));
            }
        });
        cx.notify();
    }

    fn load_more_discover(&mut self, cx: &mut Context<Self>) {
        if self.discover_loading_more || self.discover_archive_loaded >= self.discover_archive_total {
            return;
        }
        let q = self.discover_query.trim().to_string();
        if q.is_empty() {
            return;
        }
        let seq = self.discover_search_seq;
        let cat = self.discover_category.to_string();
        let safe = self.discover_safe_search;
        let start = self.discover_archive_loaded;
        let slot = self.discover_more_results.clone();
        self.discover_loading_more = true;
        let rt = self.rt.clone();
        rt.spawn(async move {
            let res = discover::load_more_archive(&q, &cat, start, safe).await;
            if let Ok(mut g) = slot.lock() {
                *g = Some((seq, res));
            }
        });
        cx.notify();
    }

    fn sync_discover_state(&mut self) {
        if let Ok(mut g) = self.discover_results.lock() {
            if let Some((seq, res)) = g.take() {
                if seq == self.discover_search_seq {
                    self.discover_searching = false;
                    match res {
                        Ok(batch) => {
                            if batch.items.is_empty() {
                                self.discover_error = Some(match batch.archive_error {
                                    Some(_) => "No results found right now. Please try again.".to_string(),
                                    None => format!(
                                        "No open-data or public-domain torrents found for \"{}\".",
                                        self.discover_query.trim()
                                    ),
                                });
                            } else {
                                self.discover_error = batch
                                    .archive_error
                                    .map(|_| "Some sources are temporarily unavailable — showing available results.".to_string());
                            }
                            self.discover_academic_matches = batch.academic_matches;
                            self.discover_archive_total = batch.archive_total;
                            self.discover_archive_loaded = batch.archive_loaded;
                            self.discover_filtered_adult = batch.filtered_adult;
                            self.discover_detected_intent = batch.detected_intent;
                            self.discover_shown = batch.items;
                            discover::sort_items(&mut self.discover_shown, self.discover_sort);
                        }
                        Err(err) => {
                            self.discover_error = Some(err);
                        }
                    }
                }
            }
        }
        if let Ok(mut g) = self.discover_more_results.lock() {
            if let Some((seq, res)) = g.take() {
                if seq == self.discover_search_seq {
                    self.discover_loading_more = false;
                    match res {
                        Ok((more, total, filtered)) => {
                            let consumed = more.len() + filtered;
                            if consumed == 0 {
                                self.discover_archive_total = self.discover_archive_loaded;
                            } else {
                                self.discover_archive_loaded += consumed;
                                self.discover_archive_total = total.max(self.discover_archive_loaded);
                                self.discover_filtered_adult += filtered;
                            }
                            let existing: HashSet<String> =
                                self.discover_shown.iter().map(|i| i.id.clone()).collect();
                            for item in more {
                                if !existing.contains(&item.id) {
                                    self.discover_shown.push(item);
                                }
                            }
                            discover::sort_items(&mut self.discover_shown, self.discover_sort);
                        }
                        Err(err) => {
                            self.discover_error = Some(format!("Failed to load more results: {err}"));
                        }
                    }
                }
            }
        }
        if let Ok(mut g) = self.discover_pending_toast.lock() {
            if let Some((msg, is_err)) = g.pop_front() {
                self.toast = Some((msg, is_err, Instant::now() + Duration::from_secs(4)));
                if is_err {
                    sounds::play(SoundKind::Error, self.sound_enabled);
                } else {
                    sounds::play(SoundKind::Add, self.sound_enabled);
                }
            }
        }
        if let Ok(mut g) = self.update_result.lock() {
            if let Some(res) = g.take() {
                self.update_downloading = false;
                match res {
                    Ok(msg) => {
                        self.update_error = None;
                        self.toast = Some((msg, false, Instant::now() + Duration::from_secs(5)));
                    }
                    Err(err) => {
                        self.update_error = Some(err.clone());
                        self.toast = Some((err, true, Instant::now() + Duration::from_secs(5)));
                        sounds::play(SoundKind::Error, self.sound_enabled);
                    }
                }
            }
        }
    }

    fn download_discover_item(&mut self, item: discover::DiscoverItem, cx: &mut Context<Self>) {
        if let Ok(mut g) = self.discover_downloading.lock() {
            if !g.insert(item.id.clone()) {
                return;
            }
        }
        let eng_slot = self.engine.clone();
        let dl_set = self.discover_downloading.clone();
        let toast_slot = self.discover_pending_toast.clone();
        let pick_slot = self.pending_file_pick.clone();
        let item_id = item.id.clone();
        let title = item.title.clone();
        let url = item.torrent_url.clone();
        let rt = self.rt.clone();
        rt.spawn(async move {
            // Build the torrent source: aggregator results are magnet-centric, so a `magnet:`
            // URL goes straight to the engine; HTTP .torrent URLs are fetched into bytes first.
            let source = if url.starts_with("magnet:") {
                Ok(TorrentSource::Magnet(url.clone()))
            } else {
                discover::fetch_torrent_bytes(&url)
                    .await
                    .map(TorrentSource::TorrentFileBytes)
            };
            let outcome = match source {
                Ok(source) => {
                    let eng = eng_slot.lock().ok().and_then(|g| g.clone());
                    match eng {
                        Some(engine) => {
                            match engine
                                .add_torrent(AddTorrentParams {
                                    source,
                                    selected_files: None,
                                    overwrite: true,
                                    label: None,
                                })
                                .await
                            {
                                Ok(h) => {
                                    if let Ok(mut p) = pick_slot.lock() {
                                        p.push_back(h.id());
                                    }
                                    (format!("Started: {title}"), false)
                                }
                                Err(e) => (format!("Add failed: {e:#}"), true),
                            }
                        }
                        None => ("Engine not ready yet".to_string(), true),
                    }
                }
                Err(e) => (e, true),
            };
            if let Ok(mut g) = dl_set.lock() {
                g.remove(&item_id);
            }
            if let Ok(mut t) = toast_slot.lock() {
                t.push_back(outcome);
            }
        });
        cx.notify();
    }

    fn render_discover_page(&mut self, p: MusicPalette, cx: &mut Context<Self>) -> impl IntoElement {
        let showing_curated = self.discover_query.trim().is_empty() && self.discover_shown.is_empty();
        let mut items: Vec<discover::DiscoverItem> = if showing_curated {
            discover::curated_catalog()
                .into_iter()
                .filter(|i| self.discover_category == "All" || i.category == self.discover_category)
                .collect()
        } else {
            self.discover_shown.clone()
        };
        let dead_count = items
            .iter()
            .filter(|i| i.health == discover::HealthStatus::Dead)
            .count();
        if self.discover_hide_dead {
            items.retain(|i| i.health != discover::HealthStatus::Dead);
        }
        discover::sort_items(&mut items, self.discover_sort);

        let active_dl: HashSet<String> = self
            .discover_downloading
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default();

        let q_empty = self.discover_query.is_empty();
        let cur = self.discover_cursor.min(self.discover_query.chars().count());
        let byte_pos = self
            .discover_query
            .char_indices()
            .nth(cur)
            .map(|(b, _)| b)
            .unwrap_or(self.discover_query.len());
        let q_display: SharedString = if q_empty {
            "Search LLMs, datasets, books, movies, ISOs… (type, ←/→ cursor, Enter)".into()
        } else {
            format!("{}|{}", &self.discover_query[..byte_pos], &self.discover_query[byte_pos..]).into()
        };

        let mut cat_row = div().flex().flex_wrap().gap_2();
        for cat in discover::CATEGORIES {
            let sel = self.discover_category == cat;
            cat_row = cat_row.child(
                div()
                    .id(SharedString::from(format!("disc-cat-{cat}")))
                    .cursor_pointer()
                    .px_3()
                    .py_1()
                    .rounded_full()
                    .bg(if sel { p.accent } else { p.card })
                    .border_1()
                    .border_color(if sel { p.accent } else { p.hairline })
                    .text_xs()
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(if sel { rgb(0xFFFFFF).into() } else { p.text })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        sounds::play(SoundKind::Click, this.sound_enabled);
                        this.discover_category = cat;
                        if !this.discover_query.trim().is_empty() {
                            this.run_discover_search(cx);
                        }
                        cx.notify();
                    }))
                    .child(cat),
            );
        }

        let mut sort_row = div().flex().flex_wrap().items_center().gap_2();
        for mode in discover::SortMode::ALL {
            let sel = self.discover_sort == mode;
            sort_row = sort_row.child(
                div()
                    .id(SharedString::from(format!("disc-sort-{}", mode.label())))
                    .cursor_pointer()
                    .px_2p5()
                    .py_1()
                    .rounded_lg()
                    .bg(if sel { p.accent_soft } else { p.grouped_bg })
                    .border_1()
                    .border_color(if sel { p.accent } else { p.hairline })
                    .text_xs()
                    .font_weight(if sel { gpui::FontWeight::EXTRA_BOLD } else { gpui::FontWeight::MEDIUM })
                    .text_color(if sel { p.accent } else { p.text_secondary })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        sounds::play(SoundKind::Click, this.sound_enabled);
                        this.discover_sort = mode;
                        discover::sort_items(&mut this.discover_shown, mode);
                        cx.notify();
                    }))
                    .child(mode.label()),
            );
        }
        sort_row = sort_row.child(
            div()
                .id("disc-hide-dead")
                .cursor_pointer()
                .px_2p5()
                .py_1()
                .rounded_lg()
                .bg(if self.discover_hide_dead {
                    rgba(0xFF453A26).into()
                } else {
                    p.grouped_bg
                })
                .border_1()
                .border_color(if self.discover_hide_dead {
                    rgb(0xFF453A).into()
                } else {
                    p.hairline
                })
                .text_xs()
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(if self.discover_hide_dead {
                    rgb(0xFF453A).into()
                } else {
                    p.text_secondary
                })
                .on_click(cx.listener(|this, _, _, cx| {
                    sounds::play(SoundKind::Toggle, this.sound_enabled);
                    this.discover_hide_dead = !this.discover_hide_dead;
                    cx.notify();
                }))
                .child(format!("Hide Dead ({dead_count})")),
        )
        .child(
            div()
                .id("disc-safe-search")
                .cursor_pointer()
                .px_2p5()
                .py_1()
                .rounded_lg()
                .bg(if self.discover_safe_search {
                    p.green_soft
                } else {
                    p.grouped_bg
                })
                .border_1()
                .border_color(if self.discover_safe_search {
                    p.green
                } else {
                    p.hairline
                })
                .text_xs()
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(if self.discover_safe_search {
                    p.green
                } else {
                    p.text_secondary
                })
                .on_click(cx.listener(|this, _, _, cx| {
                    sounds::play(SoundKind::Toggle, this.sound_enabled);
                    this.discover_safe_search = !this.discover_safe_search;
                    if !this.discover_query.trim().is_empty() {
                        this.run_discover_search(cx);
                    }
                    cx.notify();
                }))
                .child(if self.discover_safe_search {
                    "Safe Search: On"
                } else {
                    "Safe Search: Off"
                }),
        )
        .child(
            div()
                .id("disc-hindi-filter")
                .cursor_pointer()
                .px_2p5()
                .py_1()
                .rounded_lg()
                .bg(if self.discover_hindi {
                    rgba(0xFF9F0A26).into()
                } else {
                    p.grouped_bg
                })
                .border_1()
                .border_color(if self.discover_hindi {
                    rgb(0xFF9F0A).into()
                } else {
                    p.hairline
                })
                .text_xs()
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(if self.discover_hindi {
                    rgb(0xFF9F0A).into()
                } else {
                    p.text_secondary
                })
                .on_click(cx.listener(|this, _, _, cx| {
                    sounds::play(SoundKind::Toggle, this.sound_enabled);
                    this.discover_hindi = !this.discover_hindi;
                    if !this.discover_query.trim().is_empty() {
                        this.run_discover_search(cx);
                    }
                    cx.notify();
                }))
                .child(if self.discover_hindi {
                    "Hindi: On"
                } else {
                    "Hindi: Off"
                }),
        );

        let mut list = div().flex().flex_col().gap_2();
        if self.discover_searching {
            list = list.child(
                div()
                    .id("disc-loading-row")
                    .px_3()
                    .py_3()
                    .rounded_lg()
                    .bg(p.grouped_bg)
                    .text_sm()
                    .text_color(p.text_secondary)
                    .child("Searching catalogs & checking live peer health…"),
            );
        }
        for item in items {
            let busy = active_dl.contains(&item.id);
            let expanded = self.discover_expanded_id.as_deref() == Some(item.id.as_str());
            let grad = artwork_gradient(&item.title);
            let (badge_bg, badge_fg): (gpui::Hsla, gpui::Hsla) = match item.health {
                discover::HealthStatus::Healthy => (rgba(0x30D15826).into(), rgb(0x30D158).into()),
                discover::HealthStatus::WebSeed => (rgba(0x0A84FF26).into(), rgb(0x0A84FF).into()),
                discover::HealthStatus::LowPeers => (rgba(0xFF9F0A26).into(), rgb(0xFF9F0A).into()),
                discover::HealthStatus::Dead => (rgba(0xFF453A26).into(), rgb(0xFF453A).into()),
                discover::HealthStatus::Unknown => (rgba(0x8E8E9326).into(), p.text_secondary),
            };
            let peer_label = match item.health {
                discover::HealthStatus::Healthy | discover::HealthStatus::LowPeers => {
                    format!("↑{} seed · ↓{} peer", item.seeders, item.leechers)
                }
                discover::HealthStatus::Dead => "0 seeders (stalled)".to_string(),
                discover::HealthStatus::WebSeed => "HTTP web-seed".to_string(),
                discover::HealthStatus::Unknown => "Peers unverified".to_string(),
            };
            let meta = {
                let mut parts = vec![item.category.clone(), peer_label];
                if !item.size_label.is_empty() {
                    parts.push(item.size_label.clone());
                }
                if item.downloads > 0 {
                    parts.push(format!("{} dl", item.downloads));
                }
                if !item.creator.is_empty() {
                    parts.push(item.creator.clone());
                }
                if !item.year.is_empty() {
                    parts.push(item.year.clone());
                }
                parts.push(item.source.to_string());
                parts.join(" · ")
            };
            let item_clone = item.clone();
            let toggle_id = item.id.clone();
            let health_text = format!("{} · {}", item.health.label(), item.score);
            list = list.child(
                div()
                    .w_full()
                    .min_w(px(0.))
                    .p_3()
                    .rounded_xl()
                    .bg(p.card)
                    .border_1()
                    .border_color(if item.health == discover::HealthStatus::Dead {
                        rgba(0xFF453A44).into()
                    } else {
                        p.hairline
                    })
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .size(px(48.))
                                    .flex_shrink_0()
                                    .rounded_lg()
                                    .bg(linear_gradient(
                                        135.0,
                                        linear_color_stop(grad.0, 0.0),
                                        linear_color_stop(grad.1, 1.0),
                                    ))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_color(rgb(0xFFFFFF))
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                    .child(match item.category.as_str() {
                                        "LLMs & AI" => "AI",
                                        "Datasets" => "DB",
                                        "Books" => "BK",
                                        "Open Movies" => "MV",
                                        "Audio" => "AU",
                                        "Linux ISOs" => "OS",
                                        _ => "↓",
                                    }),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("disc-exp-{}", item.id)))
                                    .flex_1()
                                    .min_w(px(0.))
                                    .cursor_pointer()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.discover_expanded_id.as_deref() == Some(toggle_id.as_str()) {
                                            this.discover_expanded_id = None;
                                        } else {
                                            this.discover_expanded_id = Some(toggle_id.clone());
                                        }
                                        cx.notify();
                                    }))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w(px(0.))
                                                    .text_sm()
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(p.text)
                                                    .truncate()
                                                    .child(item.title.clone()),
                                            )
                                            .child(
                                                div()
                                                    .flex_shrink_0()
                                                    .px_2()
                                                    .py_0p5()
                                                    .rounded_full()
                                                    .bg(badge_bg)
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                                    .text_color(badge_fg)
                                                    .child(health_text),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_secondary)
                                            .truncate()
                                            .child(item.subtitle.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_tertiary)
                                            .truncate()
                                            .child(meta),
                                    )
                                    .when(!item.format_tags.is_empty() || !item.warnings.is_empty(), |c| {
                                        let mut badges = div().flex().flex_wrap().gap_1p5().pt_1();
                                        for tag in &item.format_tags {
                                            badges = badges.child(
                                                div()
                                                    .px_2()
                                                    .py_0p5()
                                                    .rounded_md()
                                                    .bg(p.grouped_bg)
                                                    .border_1()
                                                    .border_color(p.hairline)
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(p.text_secondary)
                                                    .child(tag.clone()),
                                            );
                                        }
                                        for warn in &item.warnings {
                                            badges = badges.child(
                                                div()
                                                    .px_2()
                                                    .py_0p5()
                                                    .rounded_md()
                                                    .bg(rgba(0xFF9F0A24))
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(rgb(0xFF9F0A))
                                                    .child(format!("⚠ {warn}")),
                                            );
                                        }
                                        c.child(badges)
                                    }),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("disc-get-{}", item.id)))
                                    .cursor_pointer()
                                    .flex_shrink_0()
                                    .px_4()
                                    .py_2()
                                    .rounded_full()
                                    .bg(if busy {
                                        p.fill
                                    } else if !item.warnings.is_empty() {
                                        rgb(0xFF9F0A).into()
                                    } else {
                                        p.accent
                                    })
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                    .text_color(if busy { p.text_secondary } else { rgb(0xFFFFFF).into() })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if item_clone.warnings.is_empty() {
                                            this.download_discover_item(item_clone.clone(), cx);
                                        } else {
                                            sounds::play(SoundKind::Error, this.sound_enabled);
                                            this.discover_confirm_item = Some(item_clone.clone());
                                            cx.notify();
                                        }
                                    }))
                                    .child(if busy {
                                        "Adding…"
                                    } else if !item.warnings.is_empty() {
                                        "Check & Get"
                                    } else {
                                        "Get"
                                    }),
                            ),
                    )
                    .when(expanded, |d| {
                        d.child(
                            div()
                                .pt_2()
                                .border_t_1()
                                .border_color(p.hairline)
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_secondary)
                                        .child(item.full_description.clone()),
                                )
                                .when_some(item.info_hash.clone(), |c, hash| {
                                    c.child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_tertiary)
                                            .child(format!("InfoHash: {hash}")),
                                    )
                                }),
                        )
                    }),
            );
        }

        let summary_heading = if showing_curated {
            "Featured Open-Source, LLMs & ISOs".to_string()
        } else if self.discover_filtered_adult > 0 {
            format!(
                "{} results · {} ({} hidden)",
                self.discover_shown.len(),
                self.discover_detected_intent.label(),
                self.discover_filtered_adult
            )
        } else {
            format!(
                "{} results · {}",
                self.discover_shown.len(),
                self.discover_detected_intent.label()
            )
        };
        let can_load_more = !showing_curated
            && self.discover_archive_loaded < self.discover_archive_total
            && self.discover_archive_total > 0;

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.render_page_header("Discover", p, cx))
            .child(
                div()
                    .text_sm()
                    .text_color(p.text_secondary)
                    .child("Search datasets, AI models, books, movies, audio, and software with live availability checks."),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .id("discover-search-input")
                            .flex_1()
                            .min_w(px(0.))
                            .h(px(40.))
                            .px_3()
                            .rounded_xl()
                            .bg(p.card)
                            .border_1()
                            .border_color(p.hairline)
                            .track_focus(&self.discover_focus)
                            .flex()
                            .items_center()
                            .cursor_pointer()
                            .on_key_down(cx.listener(Self::handle_discover_key))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.discover_focus.focus(window, cx);
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(if q_empty { p.text_tertiary } else { p.text })
                                    .truncate()
                                    .child(q_display),
                            ),
                    )
                    .when(!q_empty, |d| {
                        d.child(
                            div()
                                .id("discover-clear")
                                .cursor_pointer()
                                .px_3()
                                .py_2()
                                .rounded_xl()
                                .bg(p.fill)
                                .text_xs()
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(p.text)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.discover_query.clear();
                                    this.discover_cursor = 0;
                                    this.discover_shown.clear();
                                    this.discover_academic_matches = 0;
                                    this.discover_archive_total = 0;
                                    this.discover_archive_loaded = 0;
                                    this.discover_expanded_id = None;
                                    this.discover_error = None;
                                    this.discover_focus.focus(window, cx);
                                    cx.notify();
                                }))
                                .child("Clear"),
                        )
                    })
                    .child(
                        div()
                            .id("discover-search-btn")
                            .cursor_pointer()
                            .px_4()
                            .h(px(40.))
                            .rounded_xl()
                            .bg(p.accent)
                            .flex()
                            .items_center()
                            .text_sm()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(rgb(0xFFFFFF))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.run_discover_search(cx);
                            }))
                            .child(if self.discover_searching { "Searching…" } else { "Search" }),
                    ),
            )
            .child(cat_row)
            .child(sort_row)
            .when_some(self.discover_error.clone(), |d, err| {
                d.child(
                    div()
                        .p_3()
                        .rounded_xl()
                        .bg(p.card)
                        .border_1()
                        .border_color(p.hairline)
                        .text_xs()
                        .text_color(p.text_secondary)
                        .child(err),
                )
            })
            .child(
                div()
                    .text_lg()
                    .font_weight(gpui::FontWeight::EXTRA_BOLD)
                    .text_color(p.text)
                    .child(summary_heading),
            )
            .child(list)
            .when(can_load_more, |d| {
                let remaining = self.discover_archive_total.saturating_sub(self.discover_archive_loaded);
                d.child(
                    div()
                        .id("discover-load-more")
                        .cursor_pointer()
                        .w_full()
                        .py_3()
                        .rounded_xl()
                        .bg(p.card)
                        .border_1()
                        .border_color(p.hairline)
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_xs()
                        .font_weight(gpui::FontWeight::EXTRA_BOLD)
                        .text_color(p.accent)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.load_more_discover(cx);
                        }))
                        .child(if self.discover_loading_more {
                            "Loading next 100 results…".to_string()
                        } else {
                            format!("Load More Results ({remaining} more available)")
                        }),
                )
            })
    }

    fn handle_magnet_key(&mut self, ev: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        if (ks.modifiers.platform || ks.modifiers.control) && ks.key.eq_ignore_ascii_case("v") {
            if let Some(clip) = cx.read_from_clipboard().and_then(|c| c.text()) {
                self.magnet_input.push_str(clip.trim());
                cx.notify();
            }
            return;
        }
        if (ks.modifiers.platform || ks.modifiers.control) && ks.key.eq_ignore_ascii_case("a") {
            // Simple clear helper on Cmd/Ctrl+A + Backspace feel: clear quickly via Escape or Backspace.
            return;
        }
        match ks.key.as_str() {
            "enter" => {
                let text = self.magnet_input.clone();
                self.add_magnet(text);
                cx.notify();
            }
            "backspace" => {
                self.magnet_input.pop();
                cx.notify();
            }
            "escape" => {
                self.show_add_modal = false;
                cx.notify();
            }
            _ => {
                if let Some(ch) = &ks.key_char {
                    if !ks.modifiers.platform && !ks.modifiers.control && !ch.is_empty() {
                        self.magnet_input.push_str(ch);
                        cx.notify();
                    }
                }
            }
        }
    }

    // -------------------------------------------------------------------------
    // PURE #000000 IN-APP UI OFF MODE (zero gradients, zero canvas, zero clutter!)
    // -------------------------------------------------------------------------
    fn render_ui_off_screen(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let active: Vec<_> = self
            .snapshot
            .sessions
            .iter()
            .filter(|s| !s.finished)
            .cloned()
            .collect();

        let mut list = div().w_full().max_w(px(680.)).flex().flex_col().gap_3();
        if active.is_empty() {
            list = list.child(
                div()
                    .w_full()
                    .p_6()
                    .rounded_xl()
                    .bg(rgb(0x111113))
                    .border_1()
                    .border_color(rgb(0x262629))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_base()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(rgb(0xFFFFFF))
                            .child("No active downloads"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(0x8E8E93))
                            .child("Everything is complete or idle. Return to Normal Mode to add downloads."),
                    ),
            );
        } else {
            for s in active {
                let sid = s.id;
                let paused = s.state_label.to_lowercase().contains("paused");
                let frac = (s.progress_pct / 100.0).clamp(0.0, 1.0) as f32;
                let snoozed = self
                    .stall_snoozed_until
                    .get(&sid)
                    .is_some_and(|u| *u > Instant::now());
                let warn = if snoozed || paused {
                    None
                } else {
                    stall_warning_info(
                        &s.stall_status,
                        s.stall_secs,
                        s.peers.live_seeders,
                        s.error_message.as_deref(),
                    )
                };
                let confirm_del = self.uoff_confirm_cancel == Some(sid);
                list = list.child(
                    div()
                        .w_full()
                        .p_4()
                        .rounded_xl()
                        .bg(rgb(0x111113))
                        .border_1()
                        .border_color(if warn.as_ref().is_some_and(|(_, red)| *red) {
                            rgb(0xFA2D48)
                        } else if warn.is_some() {
                            rgb(0xFF9F0A)
                        } else {
                            rgb(0x262629)
                        })
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.))
                                        .truncate()
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(rgb(0xFFFFFF))
                                        .child(s.name.clone()),
                                )
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                        .text_color(rgb(0xFA2D48))
                                        .child(format!("{:.1}%", s.progress_pct)),
                                ),
                        )
                        // Ultra-light flat progress bar (zero blur/shadow)
                        .child(
                            div()
                                .h(px(4.))
                                .w_full()
                                .rounded_full()
                                .bg(rgb(0x262629))
                                .overflow_hidden()
                                .child(
                                    div()
                                        .h_full()
                                        .w(gpui::relative(frac))
                                        .bg(rgb(0xFA2D48)),
                                ),
                        )
                        .when_some(warn, |d, (msg, is_red)| {
                            d.child(
                                div()
                                    .p_2p5()
                                    .rounded_lg()
                                    .bg(if is_red { rgba(0xFA2D481F) } else { rgba(0xFF9F0A1F) })
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(160.))
                                            .text_xs()
                                            .text_color(if is_red { rgb(0xFF6961) } else { rgb(0xFFD60A) })
                                            .child(format!("⚠ {msg}")),
                                    )
                                    .child(
                                        div()
                                            .id(("uoff-wait", sid))
                                            .cursor_pointer()
                                            .px_2p5()
                                            .py_1()
                                            .rounded_full()
                                            .bg(rgb(0x242426))
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(rgb(0xFFFFFF))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.stall_snoozed_until.insert(
                                                    sid,
                                                    Instant::now() + Duration::from_secs(120),
                                                );
                                                cx.notify();
                                            }))
                                            .child("Keep Waiting"),
                                    ),
                            )
                        })
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(0xA1A1A6))
                                        .child(format!(
                                            "{:.1} MB/s  ·  {} elapsed  ·  {}  ·  {} / {}",
                                            s.download_mbps,
                                            fmt_elapsed(s.elapsed_secs),
                                            fmt_eta_with_stall(
                                                s.eta_secs,
                                                false,
                                                paused,
                                                &s.stall_status,
                                                s.stall_secs,
                                            ),
                                            fmt_size(s.downloaded_bytes),
                                            fmt_size(s.total_bytes),
                                        )),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .gap_2()
                                        .child(
                                            div()
                                                .id(("uoff-pause", sid))
                                                .cursor_pointer()
                                                .px_3()
                                                .py_1()
                                                .rounded_full()
                                                .bg(rgb(0x242426))
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(rgb(0xFFFFFF))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.toggle_pause(sid, paused);
                                                    cx.notify();
                                                }))
                                                .child(if paused { "Resume" } else { "Pause" }),
                                        )
                                        .when(confirm_del, |d| {
                                            d.child(
                                                div()
                                                    .id(("uoff-keep", sid))
                                                    .cursor_pointer()
                                                    .px_3()
                                                    .py_1()
                                                    .rounded_full()
                                                    .bg(rgb(0x242426))
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(rgb(0xFFFFFF))
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.uoff_confirm_cancel = None;
                                                        cx.notify();
                                                    }))
                                                    .child("Keep"),
                                            )
                                            .child(
                                                div()
                                                    .id(("uoff-rm-only", sid))
                                                    .cursor_pointer()
                                                    .px_3()
                                                    .py_1()
                                                    .rounded_full()
                                                    .bg(rgb(0x3A3A3C))
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(rgb(0xFFFFFF))
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.cancel_torrent(sid, false);
                                                        cx.notify();
                                                    }))
                                                    .child("Remove Only"),
                                            )
                                            .child(
                                                div()
                                                    .id(("uoff-del-confirm", sid))
                                                    .cursor_pointer()
                                                    .px_3()
                                                    .py_1()
                                                    .rounded_full()
                                                    .bg(rgb(0xFA2D48))
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(rgb(0xFFFFFF))
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.cancel_torrent(sid, true);
                                                        cx.notify();
                                                    }))
                                                    .child("Delete Files"),
                                            )
                                        })
                                        .when(!confirm_del, |d| {
                                            d.child(
                                                div()
                                                    .id(("uoff-cancel", sid))
                                                    .cursor_pointer()
                                                    .px_3()
                                                    .py_1()
                                                    .rounded_full()
                                                    .bg(rgba(0xFA2D482E))
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(rgb(0xFA2D48))
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.uoff_confirm_cancel = Some(sid);
                                                        cx.notify();
                                                    }))
                                                    .child("Remove / Delete"),
                                            )
                                        }),
                                ),
                        ),
                );
            }
        }

        let toast = self.toast.clone();
        div()
            .font_family(APP_FONT)
            .size_full()
            .id("uoff-scroll")
            .overflow_y_scroll()
            .relative()
            .bg(rgb(0x000000))
            .text_color(rgb(0xFFFFFF))
            .p_8()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_6()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(gpui::FontWeight::EXTRA_BOLD)
                            .text_color(rgb(0x6E6E73))
                            .child("UI OFF MODE · MINIMAL RENDERING"),
                    )
                    .child(
                        div()
                            .text_3xl()
                            .font_weight(gpui::FontWeight::EXTRA_BOLD)
                            .text_color(rgb(0xFFFFFF))
                            .child(format!("{:.1} MB/s", self.snapshot.total_download_mbps)),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(0x8E8E93))
                            .child("Animations, charts, piece map, and peer polling are paused."),
                    ),
            )
            .child(list)
            .child(
                div()
                    .id("uoff-back-btn")
                    .cursor_pointer()
                    .px_5()
                    .py_2()
                    .rounded_full()
                    .bg(rgb(0xFFFFFF))
                    .text_color(rgb(0x000000))
                    .text_xs()
                    .font_weight(gpui::FontWeight::BOLD)
                    .hover(|s| s.opacity(0.88))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.ui_off = false;
                        this.last_detail_poll = Instant::now() - Duration::from_secs(5);
                        sounds::play(SoundKind::Toggle, this.sound_enabled);
                        cx.notify();
                    }))
                    .child("Back to Normal Mode"),
            )
            .when_some(toast, |d, (msg, is_err, _)| {
                d.child(
                    div()
                        .absolute()
                        .bottom_6()
                        .right_6()
                        .px_4()
                        .py_2()
                        .rounded_full()
                        .bg(if is_err { rgb(0xFA2D48) } else { rgb(0x242426) })
                        .text_color(rgb(0xFFFFFF))
                        .text_xs()
                        .font_weight(gpui::FontWeight::BOLD)
                        .child(msg),
                )
            })
    }

    // -------------------------------------------------------------------------
    // APPLE MUSIC LEFT SIDEBAR (navigation + animated logo + Add button)
    // -------------------------------------------------------------------------
    fn render_sidebar(&mut self, p: MusicPalette, cx: &mut Context<Self>) -> impl IntoElement {
        let logo = self.logo_image.clone();
        let pulse_seq = self.logo_pulse_seq;
        let current = self.page;

        let logo_button = div()
            .id("brand-logo-btn")
            .cursor_pointer()
            .flex_shrink_0()
            .relative()
            .size(px(40.))
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|this, _, _, cx| {
                this.on_logo_click();
                cx.notify();
            }))
            .child(
                div()
                    .absolute()
                    .rounded_xl()
                    .border_2()
                    .border_color(rgba(0xFA243C00))
                    .size(px(40.))
                    .with_animation(
                        ElementId::Name(format!("logo-ring-{pulse_seq}").into()),
                        Animation::new(Duration::from_millis(620)).with_easing(ease_out_quint()),
                        move |d, delta| {
                            if pulse_seq == 0 {
                                d
                            } else {
                                let grow = delta * 14.0;
                                let alpha = ((1.0 - delta).max(0.0) * 0.85 * 255.0) as u32;
                                d.size(px(40.0 + grow))
                                    .rounded_xl()
                                    .border_color(rgba((0xFA243C << 8) | alpha))
                            }
                        },
                    ),
            )
            .child(
                div()
                    .size(px(34.))
                    .rounded_xl()
                    .overflow_hidden()
                    .bg(rgb(0x0D0D10))
                    .border_1()
                    .border_color(rgba(0xFA243C55))
                    .with_animation(
                        ElementId::Name(format!("logo-bounce-{pulse_seq}").into()),
                        Animation::new(Duration::from_millis(420)).with_easing(ease_out_quint()),
                        move |d, delta| {
                            if pulse_seq == 0 {
                                d
                            } else {
                                let bump = (1.0 - (delta * 2.0 - 1.0).abs()) * 6.0;
                                d.size(px(34.0 + bump))
                            }
                        },
                    )
                    .child(img(logo).size_full()),
            );

        let active_count = self
            .snapshot
            .sessions
            .iter()
            .filter(|s| !s.finished && !s.state_label.to_lowercase().contains("paused"))
            .count();
        let total_peers: u32 = self.snapshot.sessions.iter().map(|s| s.peers.live).sum();

        let nav_items: [(Page, &'static str, &'static str, &'static str); 6] = [
            (Page::Home, "Home", "nav-home", "●"),
            (Page::Discover, "Discover", "nav-discover", "⌕"),
            (Page::Queue, "Downloads", "nav-queue", "↓"),
            (Page::Live, "Live", "nav-live", "◉"),
            (Page::Learn, "Learn", "nav-learn", "◈"),
            (Page::Settings, "Settings", "nav-settings", "⚙"),
        ];

        let mut nav = div().flex().flex_col().gap_1();
        for (page, label, id, glyph) in nav_items {
            let active = current == page;
            let badge: Option<(String, gpui::Hsla)> = match page {
                Page::Queue if !self.snapshot.sessions.is_empty() => Some((
                    self.snapshot.sessions.len().to_string(),
                    if active_count > 0 { p.accent } else { p.text_secondary },
                )),
                Page::Live if total_peers > 0 => Some((format!("{total_peers}"), p.green)),
                _ => None,
            };
            nav = nav.child(
                div()
                    .id(id)
                    .cursor_pointer()
                    .h(px(38.))
                    .px_3()
                    .rounded_xl()
                    .bg(if active {
                        p.accent_soft
                    } else {
                        rgba(0x00000000).into()
                    })
                    .border_1()
                    .border_color(if active {
                        gpui::Hsla::from(rgba(0xFA243C38))
                    } else {
                        gpui::Hsla::from(rgba(0x00000000))
                    })
                    .flex()
                    .items_center()
                    .gap_3()
                    .hover(|s| {
                        s.bg(if active { p.accent_soft } else { p.fill })
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if this.page != page {
                            sounds::play(SoundKind::Nav, this.sound_enabled);
                            if this.page == Page::Learn {
                                sounds::stop_narration();
                            }
                            this.page = page;
                            if page == Page::Discover {
                                this.discover_focus.focus(window, cx);
                            }
                            if page == Page::Learn && this.movie_playing {
                                this.start_movie_chapter(this.movie_chapter);
                            }
                            this.last_detail_poll = Instant::now() - Duration::from_secs(5);
                            this.poll_engine();
                        }
                        cx.notify();
                    }))
                    .child(
                        div()
                            .w(px(16.))
                            .text_sm()
                            .text_color(if active { p.accent } else { p.text_secondary })
                            .child(glyph),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_sm()
                            .font_weight(if active {
                                gpui::FontWeight::BOLD
                            } else {
                                gpui::FontWeight::MEDIUM
                            })
                            .text_color(if active { p.accent } else { p.text })
                            .child(label),
                    )
                    .when_some(badge, |d, (txt, col)| {
                        d.child(
                            div()
                                .px_2()
                                .py(px(1.))
                                .rounded_full()
                                .bg(p.fill)
                                .text_xs()
                                .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                .text_color(col)
                                .child(txt),
                        )
                    }),
            );
        }

        div()
            .flex_shrink_0()
            .w(px(220.))
            .h_full()
            .min_h(px(0.))
            .bg(p.sidebar_bg)
            .border_r_1()
            .border_color(p.hairline)
            .p_4()
            .flex()
            .flex_col()
            .gap_4()
            // Brand header
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(logo_button)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                    .text_color(p.text)
                                    .child("RawTorrent"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_secondary)
                                    .child("Max Speed"),
                            ),
                    ),
            )
            // Primary + Add CTA
            .child(
                div()
                    .id("sidebar-add-btn")
                    .cursor_pointer()
                    .h(px(36.))
                    .rounded_xl()
                    .bg(p.accent)
                    .text_color(rgb(0xFFFFFF))
                    .text_xs()
                    .font_weight(gpui::FontWeight::BOLD)
                    .flex()
                    .items_center()
                    .justify_center()
                    .hover(|s| s.opacity(0.9))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_add_modal(window, cx);
                        cx.notify();
                    }))
                    .child("+ Add Download"),
            )
            // Apple Music navigation list
            .child(nav)
            .child(div().flex_1())
            // Live Transfer Telemetry card in sidebar
            .child(
                div()
                    .p_3()
                    .rounded_xl()
                    .bg(p.card)
                    .border_1()
                    .border_color(p.hairline)
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .child(
                                        div()
                                            .size(px(7.))
                                            .rounded_full()
                                            .bg(if active_count > 0 { p.green } else { p.accent }),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(p.text_secondary)
                                            .child(if active_count > 0 {
                                                format!("{active_count} live")
                                            } else {
                                                "Ready".to_string()
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(p.text_tertiary)
                                    .child(format!("{total_peers} peers")),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                    .text_color(p.text)
                                    .child(format!("↓ {:.1} MB/s", self.snapshot.total_download_mbps)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(p.green)
                                    .child(format!("↑ {:.1} MB/s", self.snapshot.total_upload_mbps)),
                            ),
                    ),
            )
            // Quick UI Off toggle at bottom of sidebar
            .child(
                div()
                    .id("sidebar-uoff-btn")
                    .cursor_pointer()
                    .h(px(36.))
                    .px_3()
                    .rounded_xl()
                    .bg(p.card)
                    .border_1()
                    .border_color(p.hairline)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(p.text)
                    .hover(|s| s.opacity(0.85))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.ui_off = true;
                        sounds::stop_narration();
                        sounds::play(SoundKind::UiOff, this.sound_enabled);
                        cx.notify();
                    }))
                    .child("Switch to UI Off"),
            )
    }

    // -------------------------------------------------------------------------
    // PAGE 1: HOME (Airy Apple Music "Listen Now" style!)
    // -------------------------------------------------------------------------
    fn render_home_page(&mut self, p: MusicPalette, cx: &mut Context<Self>) -> impl IntoElement {
        let sessions = self.snapshot.sessions.clone();
        let total_peers: u32 = sessions.iter().map(|s| s.peers.live).sum();
        let speed = self.snapshot.total_download_mbps;

        // Top Picks / Right Now horizontal cards
        let mut cards = div().w_full().min_w(px(0.)).flex().flex_wrap().gap_4();
        cards = cards.child(
            div()
                .id("home-live-card")
                .cursor_pointer()
                .w(px(220.))
                .h(px(220.))
                .flex_shrink_0()
                .p_5()
                .rounded_2xl()
                .bg(linear_gradient(
                    135.0,
                    linear_color_stop(rgb(0xFA243C), 0.0),
                    linear_color_stop(rgb(0x7D1128), 1.0),
                ))
                .shadow_md()
                .flex()
                .flex_col()
                .justify_between()
                .on_click(cx.listener(|this, _, _, cx| {
                    sounds::play(SoundKind::Nav, this.sound_enabled);
                    this.page = Page::Live;
                    cx.notify();
                }))
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui::FontWeight::EXTRA_BOLD)
                        .text_color(rgba(0xFFFFFFCC))
                        .child(if speed > 0.05 {
                            "DOWNLOADING LIVE"
                        } else {
                            "READY"
                        }),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_3xl()
                                .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                .text_color(rgb(0xFFFFFF))
                                .child(format!("{speed:.1} MB/s")),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgba(0xFFFFFFDD))
                                .child(format!(
                                    "{total_peers} people sharing · Peak {:.1} MB/s",
                                    self.peak_mbps
                                )),
                        ),
                ),
        );

        for s in sessions.iter().take(2) {
            let sid = s.id;
            let (c1, _c2, c3) = artwork_gradient(&s.name);
            let paused = s.state_label.to_lowercase().contains("paused");
            cards = cards.child(
                div()
                    .id(("home-card", sid))
                    .cursor_pointer()
                    .w(px(220.))
                    .h(px(220.))
                    .flex_shrink_0()
                    .p_5()
                    .rounded_2xl()
                    .bg(linear_gradient(
                        135.0,
                        linear_color_stop(c1, 0.0),
                        linear_color_stop(c3, 1.0),
                    ))
                    .shadow_md()
                    .flex()
                    .flex_col()
                    .justify_between()
                    .overflow_hidden()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        sounds::play(SoundKind::Nav, this.sound_enabled);
                        this.selected_id = Some(sid);
                        this.page = Page::Live;
                        this.live_panel = LivePanel::Parts;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(gpui::FontWeight::EXTRA_BOLD)
                            .text_color(rgba(0xFFFFFFCC))
                            .child(if s.finished {
                                "COMPLETED".to_string()
                            } else {
                                format!("{}% COMPLETE", s.progress_pct.round() as i32)
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .min_w(px(0.))
                            .child(
                                div()
                                    .truncate()
                                    .text_lg()
                                    .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                    .text_color(rgb(0xFFFFFF))
                                    .child(s.name.clone()),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_xs()
                                    .text_color(rgba(0xFFFFFFDD))
                                    .child(fmt_session_timing(
                                        s.elapsed_secs,
                                        s.eta_secs,
                                        s.finished,
                                        paused,
                                    )),
                            ),
                    ),
            );
        }

        // Quick Add card
        if sessions.len() < 2 {
            cards = cards.child(
                div()
                    .id("home-add-card")
                    .cursor_pointer()
                    .w(px(220.))
                    .h(px(220.))
                    .flex_shrink_0()
                    .p_5()
                    .rounded_2xl()
                    .bg(linear_gradient(
                        135.0,
                        linear_color_stop(rgb(0x007AFF), 0.0),
                        linear_color_stop(rgb(0x1D3B8B), 1.0),
                    ))
                    .shadow_md()
                    .flex()
                    .flex_col()
                    .justify_between()
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_add_modal(window, cx);
                        cx.notify();
                    }))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(gpui::FontWeight::EXTRA_BOLD)
                            .text_color(rgba(0xFFFFFFCC))
                            .child("NEW DOWNLOAD"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_xl()
                                    .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                    .text_color(rgb(0xFFFFFF))
                                    .child("Add a Link or File"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgba(0xFFFFFFDD))
                                    .child("Paste a magnet link or browse a .torrent file"),
                            ),
                    ),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap_6()
            .child(self.render_page_header("Home", p, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .text_lg()
                            .font_weight(gpui::FontWeight::EXTRA_BOLD)
                            .text_color(p.text)
                            .child("Right Now"),
                    )
                    .child(cards),
            )
            // Dedicated Seeding & Upload section (matches Android!)
            .child({
                let total_seeded: u64 = sessions.iter().map(|s| s.uploaded_bytes).sum();
                let total_dl: u64 = sessions.iter().map(|s| s.downloaded_bytes).sum();
                let seeding_count = sessions
                    .iter()
                    .filter(|s| s.finished && !s.state_label.to_lowercase().contains("paused"))
                    .count();
                let ratio = if total_dl > 0 {
                    total_seeded as f64 / total_dl as f64
                } else {
                    0.0
                };
                div()
                    .w_full()
                    .p_4()
                    .rounded_2xl()
                    .bg(p.card)
                    .border_1()
                    .border_color(p.hairline)
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                    .text_color(p.text)
                                    .child("Seeding & Upload"),
                            )
                            .child(
                                div()
                                    .px_3()
                                    .py(px(3.))
                                    .rounded_full()
                                    .bg(p.green_soft)
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(p.green)
                                    .child(format!("{seeding_count} seeding · Stops when app closes")),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_6()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(div().text_xs().text_color(p.text_secondary).child("Total Data Seeded"))
                                    .child(div().text_lg().font_weight(gpui::FontWeight::EXTRA_BOLD).text_color(p.text).child(fmt_size(total_seeded))),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(div().text_xs().text_color(p.text_secondary).child("Live Seed Speed"))
                                    .child(div().text_lg().font_weight(gpui::FontWeight::EXTRA_BOLD).text_color(p.green).child(format!("↑ {:.2} MB/s", self.snapshot.total_upload_mbps))),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(div().text_xs().text_color(p.text_secondary).child("Share Ratio"))
                                    .child(div().text_lg().font_weight(gpui::FontWeight::EXTRA_BOLD).text_color(p.text).child(format!("{ratio:.2}×"))),
                            ),
                    )
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_lg()
                                    .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                    .text_color(p.text)
                                    .child("Recently Added"),
                            )
                            .when(!sessions.is_empty(), |d| {
                                d.child(
                                    div()
                                        .id("see-all-queue")
                                        .cursor_pointer()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(p.accent)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            sounds::play(SoundKind::Nav, this.sound_enabled);
                                            this.page = Page::Queue;
                                            cx.notify();
                                        }))
                                        .child("See All"),
                                )
                            }),
                    )
                    .child(self.render_tracklist(sessions.into_iter().take(5).collect(), p, cx)),
            )
    }

    // -------------------------------------------------------------------------
    // PAGE 2: QUEUE (Clean Apple Music tracklist + filter pills)
    // -------------------------------------------------------------------------
    fn render_queue_page(&mut self, p: MusicPalette, cx: &mut Context<Self>) -> impl IntoElement {
        let filter = self.queue_filter;
        let filtered: Vec<_> = self
            .snapshot
            .sessions
            .iter()
            .filter(|s| {
                let paused = s.state_label.to_lowercase().contains("paused");
                match filter {
                    QueueFilter::All => true,
                    QueueFilter::Active => !s.finished && !paused,
                    QueueFilter::Paused => paused,
                    QueueFilter::Done => s.finished,
                }
            })
            .cloned()
            .collect();

        let pills = [
            (QueueFilter::All, "All", "qf-all"),
            (QueueFilter::Active, "Active", "qf-act"),
            (QueueFilter::Paused, "Paused", "qf-pau"),
            (QueueFilter::Done, "Done", "qf-done"),
        ];
        let mut bar = div().flex().flex_wrap().items_center().gap_2();
        for (f, label, id) in pills {
            let sel = filter == f;
            bar = bar.child(
                div()
                    .id(id)
                    .cursor_pointer()
                    .px_3()
                    .py_1()
                    .rounded_full()
                    .bg(if sel { p.accent } else { p.fill })
                    .text_color(if sel { rgb(0xFFFFFF).into() } else { p.text })
                    .text_xs()
                    .font_weight(gpui::FontWeight::BOLD)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        sounds::play(SoundKind::Click, this.sound_enabled);
                        this.queue_filter = f;
                        cx.notify();
                    }))
                    .child(label),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap_5()
            .child(self.render_page_header("Downloads", p, cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(bar)
                    .child(
                        div()
                            .id("queue-open-folder")
                            .cursor_pointer()
                            .text_xs()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(p.accent)
                            .on_click(cx.listener(|this, _, _, _| {
                                this.open_downloads_folder();
                            }))
                            .child("Open Downloads Folder"),
                    ),
            )
            .child(self.render_tracklist(filtered, p, cx))
    }

    // -------------------------------------------------------------------------
    // PAGE 3: LIVE (Apple Music Browse 2x2 tiles -> ONE focused viewer at a time!)
    // -------------------------------------------------------------------------
    fn render_files_viewer(
        &mut self,
        active_id: Option<usize>,
        p: MusicPalette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let Some(tid) = active_id else {
            return div()
                .w_full()
                .p_6()
                .rounded_2xl()
                .bg(p.card)
                .border_1()
                .border_color(p.hairline)
                .text_sm()
                .text_color(p.text_secondary)
                .child("Select or start a download to choose individual sub-files.");
        };

        if self.files_list.is_empty() {
            return div()
                .w_full()
                .p_6()
                .rounded_2xl()
                .bg(p.card)
                .border_1()
                .border_color(p.hairline)
                .text_sm()
                .text_color(p.text_secondary)
                .child("Waiting for torrent metadata to list sub-files…");
        }

        let total = self.files_list.len();
        let selected_count = self.files_draft.len();
        let total_bytes: u64 = self.files_list.iter().map(|f| f.length).sum();
        let selected_bytes: u64 = self
            .files_list
            .iter()
            .filter(|f| self.files_draft.contains(&f.index))
            .map(|f| f.length)
            .sum();
        let sel_frac = if total_bytes > 0 {
            (selected_bytes as f32 / total_bytes as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let all_indices: Vec<usize> = self.files_list.iter().map(|f| f.index).collect();
        let video_idx: Vec<usize> = file_indices_for_group(&self.files_list, "video");
        let audio_idx: Vec<usize> = file_indices_for_group(&self.files_list, "audio");
        let docs_idx: Vec<usize> = file_indices_for_group(&self.files_list, "docs");
        let data_idx: Vec<usize> = file_indices_for_group(&self.files_list, "data");

        let mut rows = div()
            .id("live-subfiles-scroll")
            .flex()
            .flex_col()
            .gap_1p5()
            .max_h(px(360.))
            .overflow_y_scroll();
        for f in &self.files_list {
            let idx = f.index;
            let checked = self.files_draft.contains(&idx);
            let pct = if f.length > 0 {
                ((f.downloaded_bytes as f64 * 100.0) / f.length as f64).clamp(0.0, 100.0) as f32
            } else {
                0.0
            };
            let (fname, folder) = split_file_path(&f.path);
            let (badge_lbl, badge_col) = file_type_badge(&f.path);
            rows = rows.child(
                div()
                    .id(SharedString::from(format!("subfile-{idx}")))
                    .cursor_pointer()
                    .p_2p5()
                    .rounded_xl()
                    .bg(if checked { p.fill } else { p.grouped_bg })
                    .border_1()
                    .border_color(if checked { p.hairline } else { rgba(0x00000000).into() })
                    .flex()
                    .items_center()
                    .gap_3()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        sounds::play(SoundKind::Click, this.sound_enabled);
                        if this.files_draft.contains(&idx) {
                            this.files_draft.remove(&idx);
                        } else {
                            this.files_draft.insert(idx);
                        }
                        cx.notify();
                    }))
                    .child(
                        div()
                            .size(px(20.))
                            .flex_shrink_0()
                            .rounded_md()
                            .bg(if checked { p.green } else { p.card })
                            .border_1()
                            .border_color(if checked { p.green } else { p.hairline })
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .font_weight(gpui::FontWeight::EXTRA_BOLD)
                            .text_color(rgb(0xFFFFFF))
                            .child(if checked { "✓" } else { "" }),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .px_2()
                            .py_0p5()
                            .rounded_md()
                            .bg(rgba(0x8E8E9322))
                            .text_xs()
                            .font_weight(gpui::FontWeight::EXTRA_BOLD)
                            .text_color(badge_col)
                            .child(badge_lbl),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(if checked { p.text } else { p.text_secondary })
                                    .truncate()
                                    .child(fname),
                            )
                            .when(!folder.is_empty(), |c| {
                                c.child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_tertiary)
                                        .truncate()
                                        .child(folder),
                                )
                            })
                            .child(
                                div()
                                    .w_full()
                                    .h(px(3.))
                                    .rounded_full()
                                    .bg(p.hairline)
                                    .child(
                                        div()
                                            .h_full()
                                            .w(gpui::relative(pct / 100.0))
                                            .rounded_full()
                                            .bg(if checked { p.green } else { p.text_tertiary }),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .flex_col()
                            .items_end()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(p.text)
                                    .child(fmt_size(f.length)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_tertiary)
                                    .child(format!("{pct:.0}%")),
                            ),
                    ),
            );
        }

        let mut filters = div().flex().flex_wrap().gap_1p5();
        filters = filters
            .child(
                div()
                    .id("files-all")
                    .cursor_pointer()
                    .px_3()
                    .py_1()
                    .rounded_full()
                    .bg(p.fill)
                    .text_xs()
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(p.green)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.files_draft = all_indices.iter().copied().collect();
                        cx.notify();
                    }))
                    .child("All"),
            )
            .child(
                div()
                    .id("files-none")
                    .cursor_pointer()
                    .px_3()
                    .py_1()
                    .rounded_full()
                    .bg(p.fill)
                    .text_xs()
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(p.text_secondary)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.files_draft.clear();
                        cx.notify();
                    }))
                    .child("None"),
            )
            .child(
                div()
                    .id("files-invert")
                    .cursor_pointer()
                    .px_3()
                    .py_1()
                    .rounded_full()
                    .bg(p.fill)
                    .text_xs()
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(p.text_secondary)
                    .on_click(cx.listener(|this, _, _, cx| {
                        let next: HashSet<usize> = this
                            .files_list
                            .iter()
                            .filter(|f| !this.files_draft.contains(&f.index))
                            .map(|f| f.index)
                            .collect();
                        this.files_draft = next;
                        cx.notify();
                    }))
                    .child("Invert"),
            );
        for (lbl, group, id_s) in [
            ("Video", video_idx, "files-g-vid"),
            ("Audio", audio_idx, "files-g-aud"),
            ("Docs", docs_idx, "files-g-doc"),
            ("Models/Data", data_idx, "files-g-dat"),
        ] {
            if !group.is_empty() {
                let g_clone = group.clone();
                filters = filters.child(
                    div()
                        .id(id_s)
                        .cursor_pointer()
                        .px_3()
                        .py_1()
                        .rounded_full()
                        .bg(p.grouped_bg)
                        .border_1()
                        .border_color(p.hairline)
                        .text_xs()
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(p.text)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.files_draft = g_clone.iter().copied().collect();
                            cx.notify();
                        }))
                        .child(format!("{lbl} ({})", group.len())),
                );
            }
        }

        let can_apply = selected_count > 0;
        div()
            .w_full()
            .p_4()
            .rounded_2xl()
            .bg(p.card)
            .border_1()
            .border_color(p.hairline)
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                    .text_color(p.text)
                                    .child(format!(
                                        "{selected_count} of {total} files · {} / {}",
                                        fmt_size(selected_bytes),
                                        fmt_size(total_bytes)
                                    )),
                            )
                            .when(!can_apply, |c| {
                                c.child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(p.accent)
                                        .child("Select at least 1 file to continue"),
                                )
                            }),
                    )
                    .child(
                        div()
                            .id("files-apply")
                            .cursor_pointer()
                            .px_4()
                            .py_1p5()
                            .rounded_full()
                            .bg(if can_apply { p.accent } else { p.fill })
                            .text_xs()
                            .font_weight(gpui::FontWeight::EXTRA_BOLD)
                            .text_color(if can_apply { rgb(0xFFFFFF).into() } else { p.text_tertiary })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if this.files_draft.is_empty() {
                                    this.show_toast("Select at least 1 file to download.", true);
                                    return;
                                }
                                let chosen: Vec<usize> = this.files_draft.iter().copied().collect();
                                let eng_opt = this.engine.lock().ok().and_then(|g| g.clone());
                                let toast_slot = this.discover_pending_toast.clone();
                                if let Some(eng) = eng_opt {
                                    let count = chosen.len();
                                    this.rt.spawn(async move {
                                        let outcome = match eng.set_selected_files(tid, chosen).await {
                                            Ok(()) => (format!("Updated: downloading {count} file(s)"), false),
                                            Err(e) => (format!("File selection failed: {e:#}"), true),
                                        };
                                        if let Ok(mut t) = toast_slot.lock() {
                                            t.push_back(outcome);
                                        }
                                    });
                                    this.files_loaded_for = None;
                                    this.last_detail_poll = Instant::now() - Duration::from_secs(5);
                                }
                                cx.notify();
                            }))
                            .child("Apply Selection"),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .h(px(6.))
                    .rounded_full()
                    .bg(p.fill)
                    .child(
                        div()
                            .h_full()
                            .w(gpui::relative(sel_frac))
                            .rounded_full()
                            .bg(p.accent),
                    ),
            )
            .child(filters)
            .child(rows)
    }

    fn render_live_page(&mut self, p: MusicPalette, cx: &mut Context<Self>) -> impl IntoElement {
        let active = self
            .snapshot
            .sessions
            .iter()
            .find(|s| Some(s.id) == self.selected_id)
            .cloned();
        let panel = self.live_panel;
        let peers_count = active.as_ref().map(|s| s.peers.live).unwrap_or(0);
        let pct_label = active
            .as_ref()
            .map(|s| format!("{}% saved", s.progress_pct.round() as i32))
            .unwrap_or_else(|| "No file".to_string());

        let files_count_label = if !self.files_list.is_empty() {
            format!("{} files", self.files_list.len())
        } else {
            "Pick sub-files".to_string()
        };

        let tiles: [(LivePanel, &'static str, String, u32, u32, &'static str); 5] = [
            (LivePanel::Pipeline, "Packet Pipeline", "7 live stages".to_string(), 0x007AFF, 0x5AC8FA, "tile-pipe"),
            (LivePanel::Parts, "File Parts", pct_label, 0x00B4A0, 0x34D399, "tile-parts"),
            (LivePanel::People, "People Sharing", format!("{peers_count} connected"), 0xFA243C, 0xFF6B4A, "tile-people"),
            (LivePanel::Files, "Sub-Files", files_count_label, 0xFF9F0A, 0xFFD60A, "tile-files"),
            (LivePanel::SpeedAndLogs, "Speed & Logs", format!("{:.1} MB/s", self.snapshot.total_download_mbps), 0x8E2DE2, 0xC084FC, "tile-logs"),
        ];

        let mut tile_row = div().w_full().min_w(px(0.)).flex().flex_wrap().gap_3();
        for (lp, title, sub, c1, c2, id) in tiles {
            let sel = panel == lp;
            tile_row = tile_row.child(
                div()
                    .id(id)
                    .cursor_pointer()
                    .flex_1()
                    .min_w(px(160.))
                    .h(px(90.))
                    .p_4()
                    .rounded_2xl()
                    .bg(linear_gradient(
                        135.0,
                        linear_color_stop(rgb(c1), 0.0),
                        linear_color_stop(rgb(c2), 1.0),
                    ))
                    .border_2()
                    .border_color(if sel { rgb(0xFFFFFF) } else { rgba(0x00000000) })
                    .shadow_md()
                    .flex()
                    .flex_col()
                    .justify_between()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        sounds::play(SoundKind::Nav, this.sound_enabled);
                        this.live_panel = lp;
                        this.last_detail_poll = Instant::now() - Duration::from_secs(5);
                        this.poll_engine();
                        cx.notify();
                    }))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::EXTRA_BOLD)
                            .text_color(rgb(0xFFFFFF))
                            .child(title),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgba(0xFFFFFFDD))
                            .child(sub),
                    ),
            );
        }

        let viewer = match panel {
            LivePanel::Pipeline => self.render_pipeline_viewer(active.as_ref(), p).into_any_element(),
            LivePanel::Parts => self.render_parts_viewer(p).into_any_element(),
            LivePanel::Files => self.render_files_viewer(active.as_ref().map(|s| s.id), p, cx).into_any_element(),
            LivePanel::People => self.render_people_viewer(active.as_ref(), p).into_any_element(),
            LivePanel::SpeedAndLogs => self.render_speed_and_logs_viewer(p, cx).into_any_element(),
        };

        div()
            .flex()
            .flex_col()
            .gap_5()
            .child(self.render_page_header("Live", p, cx))
            .child(tile_row)
            .when_some(
                active.as_ref().and_then(|s| {
                    let paused = s.state_label.to_lowercase().contains("paused");
                    let snoozed = self
                        .stall_snoozed_until
                        .get(&s.id)
                        .is_some_and(|u| *u > Instant::now());
                    if s.finished || paused || snoozed {
                        None
                    } else {
                        stall_warning_info(
                            &s.stall_status,
                            s.stall_secs,
                            s.peers.live_seeders,
                            s.error_message.as_deref(),
                        )
                        .map(|(msg, is_red)| (s.id, s.name.clone(), msg, is_red))
                    }
                }),
                |d, (sid, sname, msg, is_red)| {
                    let sname_rm = sname.clone();
                    let sname_del = sname;
                    d.child(
                        div()
                            .w_full()
                            .p_4()
                            .rounded_2xl()
                            .bg(if is_red { rgba(0xFA2D481A) } else { rgba(0xFF9F0A1A) })
                            .border_1()
                            .border_color(if is_red { rgb(0xFA2D48) } else { rgb(0xFF9F0A) })
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(220.))
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(if is_red { rgb(0xFF6961).into() } else { p.amber })
                                    .child(format!("⚠ {msg}")),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .child(
                                        div()
                                            .id(("live-stall-wait", sid))
                                            .cursor_pointer()
                                            .px_3()
                                            .py_1()
                                            .rounded_full()
                                            .bg(p.fill)
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(p.text)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.stall_snoozed_until.insert(
                                                    sid,
                                                    Instant::now() + Duration::from_secs(120),
                                                );
                                                cx.notify();
                                            }))
                                            .child("Keep Waiting"),
                                    )
                                    .child(
                                        div()
                                            .id(("live-stall-rm", sid))
                                            .cursor_pointer()
                                            .px_3()
                                            .py_1()
                                            .rounded_full()
                                            .bg(p.fill)
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(p.text)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.remove_confirm = Some((sid, sname_rm.clone(), false));
                                                cx.notify();
                                            }))
                                            .child("Remove"),
                                    )
                                    .child(
                                        div()
                                            .id(("live-stall-del", sid))
                                            .cursor_pointer()
                                            .px_3()
                                            .py_1()
                                            .rounded_full()
                                            .bg(p.accent_soft)
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(p.accent)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.remove_confirm = Some((sid, sname_del.clone(), true));
                                                cx.notify();
                                            }))
                                            .child("Delete"),
                                    ),
                            ),
                    )
                },
            )
            .child(viewer)
    }

    fn render_pipeline_viewer(
        &self,
        active: Option<&rawtorrent_core::SessionSummary>,
        p: MusicPalette,
    ) -> impl IntoElement {
        let peers = active.map(|s| s.peers.clone()).unwrap_or_default();
        let (min_pipe, max_pipe, hash_threads) = self
            .limits
            .as_ref()
            .map(|l| (l.min_pipeline_blocks, l.max_pipeline_blocks, l.hash_threads))
            .unwrap_or((16, 256, 4));
        let dl_mbps = active.map(|s| s.download_mbps).unwrap_or(0.0);
        let avg_ms = active.and_then(|s| s.avg_piece_ms).unwrap_or(0);
        let pct = active.map(|s| s.progress_pct).unwrap_or(0.0);
        let finished = active.map(|s| s.finished).unwrap_or(false);

        let stages: [(&str, String, &str, bool, gpui::Hsla); 7] = [
            ("1. Discovery", format!("{} seen", peers.seen + peers.queued), "Finding peers via trackers, DHT, PEX & LSD.", peers.seen + peers.queued > 0 || peers.live > 0, p.blue),
            ("2. Handshake", format!("{} dialing", peers.connecting), "Opening TCP/uTP sockets and swapping bitfields.", peers.connecting > 0 || peers.live > 0, p.purple),
            ("3. Request Pipeline", format!("{min_pipe}–{max_pipe} blk"), "Keeping deep 16 KiB block queues filled.", peers.live > 0 && !finished, p.teal),
            ("4. Parallel Fetch", format!("{dl_mbps:.1} MB/s"), "Streaming pieces simultaneously across the swarm.", dl_mbps > 0.05, p.accent),
            ("5. Smart Rescue", format!("{} steals", peers.steals), "Re-requesting stalled tail blocks from faster peers.", peers.steals > 0, p.amber),
            ("6. Hash Verify", if avg_ms > 0 { format!("{avg_ms} ms/pc") } else { format!("{hash_threads} threads") }, "Hardware SHA-1/SHA-256 verification off-network.", dl_mbps > 0.05 || finished, p.green),
            ("7. Disk Assembly", format!("{pct:.0}%"), "Writing directly to final sparse offsets (no stitch).", pct > 0.0, p.green),
        ];

        let mut grid = div().w_full().min_w(px(0.)).flex().flex_wrap().gap_3();
        for (title, metric, desc, lit, col) in stages {
            grid = grid.child(
                div()
                    .flex_1()
                    .min_w(px(210.))
                    .p_4()
                    .rounded_2xl()
                    .bg(p.card)
                    .border_1()
                    .border_color(if lit { col } else { p.hairline })
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(if lit { col } else { p.text_secondary })
                                    .child(title),
                            )
                            .child(
                                div()
                                    .size(px(8.))
                                    .rounded_full()
                                    .bg(if lit { col } else { p.text_tertiary }),
                            ),
                    )
                    .child(
                        div()
                            .text_xl()
                            .font_weight(gpui::FontWeight::EXTRA_BOLD)
                            .text_color(p.text)
                            .child(metric),
                    )
                    .child(
                        div()
                            .text_xs()
                            .whitespace_normal()
                            .text_color(p.text_secondary)
                            .child(desc),
                    ),
            );
        }
        grid
    }

    fn render_parts_viewer(&self, p: MusicPalette) -> impl IntoElement {
        let pm = self.piece_map.clone();
        let meta = pm
            .as_ref()
            .map(|m| {
                format!(
                    "{} pieces · {} each · {} downloading now",
                    m.total_pieces,
                    fmt_size(m.piece_length as u64),
                    m.inflight.len()
                )
            })
            .unwrap_or_else(|| "Select or add a download to inspect its piece grid.".to_string());

        let green = p.green;
        let amber = p.amber;
        let fill_col = p.fill;

        div()
            .w_full()
            .p_5()
            .rounded_2xl()
            .bg(p.card)
            .border_1()
            .border_color(p.hairline)
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_base()
                            .font_weight(gpui::FontWeight::EXTRA_BOLD)
                            .text_color(p.text)
                            .child("File Assembly Map"),
                    )
                    .child(div().text_xs().text_color(p.text_secondary).child(meta)),
            )
            .child(
                div().h(px(280.)).w_full().rounded_xl().overflow_hidden().child(
                    canvas(
                        move |_, _, _| {},
                        move |bounds, _, window, _| {
                            let Some(ref data) = pm else {
                                window.paint_quad(fill(bounds, fill_col));
                                return;
                            };
                            let total = data.total_pieces as usize;
                            if total == 0 {
                                window.paint_quad(fill(bounds, fill_col));
                                return;
                            }
                            let inflight: HashSet<u32> = data.inflight.iter().copied().collect();
                            let w = (bounds.size.width / px(1.0)).max(1.0);
                            let h = (bounds.size.height / px(1.0)).max(1.0);
                            let aspect = (w / h).clamp(0.5, 4.0);
                            let cols = ((total as f32 * aspect).sqrt().ceil() as usize).clamp(1, 96);
                            let rows = ((total + cols - 1) / cols).max(1);
                            let max_cells = 96 * 48;
                            let draw_cols = cols;
                            let draw_rows = rows.min(max_cells / draw_cols.max(1)).max(1);
                            let draw_total = (draw_cols * draw_rows).min(total);
                            let cw = w / draw_cols as f32;
                            let ch = h / draw_rows as f32;
                            let gap = if cw > 5.0 && ch > 5.0 { 1.4 } else { 0.0 };

                            for cell in 0..draw_total {
                                let start_p = cell * total / draw_total;
                                let end_p =
                                    ((cell + 1) * total / draw_total).max(start_p + 1).min(total);
                                let mut has_all = true;
                                let mut any_inf = false;
                                for pi in start_p..end_p {
                                    let bi = pi >> 3;
                                    let bp = 7 - (pi & 7);
                                    let have =
                                        bi < data.bytes.len() && ((data.bytes[bi] >> bp) & 1) == 1;
                                    if !have {
                                        has_all = false;
                                    }
                                    if inflight.contains(&(pi as u32)) {
                                        any_inf = true;
                                    }
                                }
                                let col = if has_all {
                                    green
                                } else if any_inf {
                                    amber
                                } else {
                                    fill_col
                                };
                                let cx = bounds.origin.x + px((cell % draw_cols) as f32 * cw);
                                let cy = bounds.origin.y + px((cell / draw_cols) as f32 * ch);
                                window.paint_quad(fill(
                                    Bounds {
                                        origin: point(cx, cy),
                                        size: size(px((cw - gap).max(1.0)), px((ch - gap).max(1.0))),
                                    },
                                    col,
                                ));
                            }
                        },
                    )
                    .size_full(),
                ),
            )
            .child(
                div()
                    .flex()
                    .gap_4()
                    .text_xs()
                    .text_color(p.text_secondary)
                    .child("● Green: Hash-Verified & Saved")
                    .child("● Amber: Downloading Now")
                    .child("● Grey: Waiting"),
            )
    }

    fn render_people_viewer(
        &self,
        active: Option<&rawtorrent_core::SessionSummary>,
        p: MusicPalette,
    ) -> impl IntoElement {
        let tcp_n = active.map(|s| s.peers.live_tcp).unwrap_or(0);
        let utp_n = active.map(|s| s.peers.live_utp).unwrap_or(0);
        let seed_n = active.map(|s| s.peers.live_seeders).unwrap_or(0);
        let total_live = (tcp_n + utp_n).max(1) as f32;
        let peers_snap = self.peers.clone();
        let phase = self.phase;
        let hairline = p.hairline;
        let accent = p.accent;
        let green = p.green;
        let amber = p.amber;
        let blue = p.blue;
        let text_ter = p.text_tertiary;

        let mut rows = div().min_w(px(640.)).flex().flex_col().gap_1().child(
            div()
                .flex()
                .px_2()
                .py_1()
                .rounded_md()
                .bg(p.fill)
                .text_xs()
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(p.text_secondary)
                .child(div().w(px(160.)).child("ADDRESS"))
                .child(div().w(px(120.)).child("CLIENT"))
                .child(div().w(px(56.)).child("TYPE"))
                .child(div().w(px(86.)).child("STAGE"))
                .child(div().w(px(80.)).child("RECEIVED"))
                .child(div().w(px(66.)).child("PIECES"))
                .child(div().flex_1().child("AVG MS")),
        );
        for peer in self.peers.iter().take(20) {
            let (stage, col) = if peer.state.to_lowercase().contains("dead") {
                ("Dead", p.text_tertiary)
            } else if peer.verified_pieces > 0 {
                ("Verified", p.green)
            } else if peer.downloaded_bytes > 0 {
                ("Fetching", p.amber)
            } else if peer.state.to_lowercase().contains("live") {
                ("Connected", p.blue)
            } else {
                ("Handshake", p.text_secondary)
            };
            rows = rows.child(
                div()
                    .flex()
                    .px_2()
                    .py(px(5.))
                    .border_b_1()
                    .border_color(p.hairline)
                    .text_xs()
                    .text_color(p.text)
                    .child(div().w(px(160.)).truncate().child(peer.addr.clone()))
                    .child(div().w(px(120.)).truncate().text_color(p.text_secondary).child(peer.client.clone()))
                    .child(div().w(px(56.)).child(peer.kind.clone()))
                    .child(div().w(px(86.)).font_weight(gpui::FontWeight::BOLD).text_color(col).child(stage))
                    .child(div().w(px(80.)).child(fmt_size(peer.downloaded_bytes)))
                    .child(div().w(px(66.)).child(peer.verified_pieces.to_string()))
                    .child(div().flex_1().child(if peer.avg_piece_ms > 0 {
                        format!("{} ms", peer.avg_piece_ms)
                    } else {
                        "-".to_string()
                    })),
            );
        }

        div()
            .w_full()
            .p_5()
            .rounded_2xl()
            .bg(p.card)
            .border_1()
            .border_color(p.hairline)
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_5()
                    .child(
                        div().size(px(160.)).flex_shrink_0().child(
                            canvas(
                                move |_, _, _| {},
                                move |bounds, _, window, _| {
                                    let cx = bounds.origin.x + bounds.size.width / 2.0;
                                    let cy = bounds.origin.y + bounds.size.height / 2.0;
                                    let max_r = ((bounds.size.width.min(bounds.size.height) / px(2.0)) - 8.0).max(10.0);
                                    for ring in [0.38_f32, 0.68, 0.96] {
                                        let r = max_r * ring;
                                        for k in 0..28 {
                                            let a = (k as f32 / 28.0) * std::f32::consts::TAU;
                                            window.paint_quad(fill(
                                                Bounds {
                                                    origin: point(cx + px(a.cos() * r - 1.0), cy + px(a.sin() * r - 1.0)),
                                                    size: size(px(2.0), px(2.0)),
                                                },
                                                hairline,
                                            ));
                                        }
                                    }
                                    window.paint_quad(fill(
                                        Bounds {
                                            origin: point(cx - px(6.), cy - px(6.)),
                                            size: size(px(12.), px(12.)),
                                        },
                                        accent,
                                    ));
                                    let shown: Vec<_> = peers_snap.iter().take(48).collect();
                                    let n = shown.len().max(1);
                                    for (i, peer) in shown.into_iter().enumerate() {
                                        let (ring, col) = if peer.verified_pieces > 0 {
                                            (0.38_f32, green)
                                        } else if peer.downloaded_bytes > 0 {
                                            (0.56, amber)
                                        } else if peer.state.to_lowercase().contains("live") {
                                            (0.76, blue)
                                        } else {
                                            (0.94, text_ter)
                                        };
                                        let a = (i as f32 / n as f32) * std::f32::consts::TAU + phase * 0.12;
                                        window.paint_quad(fill(
                                            Bounds {
                                                origin: point(cx + px(a.cos() * max_r * ring - 3.0), cy + px(a.sin() * max_r * ring - 3.0)),
                                                size: size(px(6.), px(6.)),
                                            },
                                            col,
                                        ));
                                    }
                                },
                            )
                            .size_full(),
                        ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(200.))
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                    .text_color(p.text)
                                    .child(format!("{seed_n} seeders · {tcp_n} TCP · {utp_n} uTP")),
                            )
                            .child(
                                div()
                                    .h(px(8.))
                                    .w_full()
                                    .rounded_full()
                                    .bg(p.fill)
                                    .flex()
                                    .overflow_hidden()
                                    .child(div().h_full().w(gpui::relative(tcp_n as f32 / total_live)).bg(p.blue))
                                    .child(div().h_full().w(gpui::relative(utp_n as f32 / total_live)).bg(p.teal)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .whitespace_normal()
                                    .text_color(p.text_secondary)
                                    .child("TCP keeps CPU overhead low; uTP adapts automatically to avoid router congestion."),
                            ),
                    ),
            )
            .child(div().id("people-scroll").overflow_x_scroll().child(rows))
    }

    fn render_speed_and_logs_viewer(
        &mut self,
        p: MusicPalette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let history = self.smooth_speed_history.clone();
        let accent = p.accent;
        let fill_col = p.fill;
        let hairline = p.hairline;
        let lines = self.logs.snapshot_lines();

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .p_5()
                    .rounded_2xl()
                    .bg(p.card)
                    .border_1()
                    .border_color(p.hairline)
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                    .text_color(p.text)
                                    .child("Speed Waveform"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(p.accent)
                                    .child(format!("Peak {:.1} MB/s", self.peak_mbps)),
                            ),
                    )
                    .child(
                        div().h(px(150.)).w_full().rounded_lg().overflow_hidden().child(
                            canvas(
                                move |_, _, _| {},
                                move |bounds, _, window, _| {
                                    let max_v = history.iter().copied().fold(1.0_f32, f32::max);
                                    let n = history.len().max(1);
                                    let w = (bounds.size.width / px(1.0)).max(1.0);
                                    let h = (bounds.size.height / px(1.0)).max(1.0);
                                    let bw = w / n as f32;
                                    for gy in [0.25_f32, 0.5, 0.75] {
                                        window.paint_quad(fill(
                                            Bounds {
                                                origin: point(bounds.origin.x, bounds.origin.y + px(h * gy)),
                                                size: size(bounds.size.width, px(1.0)),
                                            },
                                            hairline,
                                        ));
                                    }
                                    for (i, &val) in history.iter().enumerate() {
                                        let bh = ((val / max_v) * (h - 6.0)).max(2.0);
                                        window.paint_quad(fill(
                                            Bounds {
                                                origin: point(bounds.origin.x + px(i as f32 * bw), bounds.origin.y + px(h - bh)),
                                                size: size(px((bw - 1.2).max(1.0)), px(bh)),
                                            },
                                            if val > 0.05 { accent } else { fill_col },
                                        ));
                                    }
                                },
                            )
                            .size_full(),
                        ),
                    ),
            )
            .child(
                div()
                    .p_5()
                    .rounded_2xl()
                    .bg(p.card)
                    .border_1()
                    .border_color(p.hairline)
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                    .text_color(p.text)
                                    .child("Recent Engine Logs"),
                            )
                            .child(
                                div()
                                    .id("clear-logs-btn")
                                    .cursor_pointer()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(p.accent)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        sounds::play(SoundKind::Click, this.sound_enabled);
                                        this.logs.clear_memory();
                                        this.events.clear();
                                        cx.notify();
                                    }))
                                    .child("Clear"),
                            ),
                    )
                    .children(lines.iter().rev().take(12).map(|l| {
                        div()
                            .text_xs()
                            .whitespace_normal()
                            .text_color(p.text_secondary)
                            .child(l.clone())
                    })),
            )
    }

    // -------------------------------------------------------------------------
    // PAGE 4: LEARN — 60 FPS Instagram-Reel Explainer + Andrew Neural Voice
    // -------------------------------------------------------------------------
    fn render_learn_page(&mut self, p: MusicPalette, cx: &mut Context<Self>) -> impl IntoElement {
        let idx = self.movie_chapter.min(protocol_movie::CHAPTERS.len() - 1);
        let ch = &protocol_movie::CHAPTERS[idx];
        let accent: gpui::Hsla = rgb(ch.color).into();
        let playing = self.movie_playing;
        let voice_on = self.movie_voice_on && self.sound_enabled;
        let elapsed = self.current_movie_elapsed();

        let mut acts = div().w_full().min_w(px(0.)).flex().flex_wrap().gap_2();
        for (i, c) in protocol_movie::CHAPTERS.iter().enumerate() {
            let sel = i == idx;
            let c_col: gpui::Hsla = rgb(c.color).into();
            acts = acts.child(
                div()
                    .id(("reel-pill", i))
                    .cursor_pointer()
                    .px_3()
                    .py_1()
                    .rounded_full()
                    .bg(if sel { c_col } else { p.fill })
                    .text_color(if sel { rgb(0xFFFFFF).into() } else { p.text_secondary })
                    .text_xs()
                    .font_weight(gpui::FontWeight::BOLD)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        sounds::play(SoundKind::Nav, this.sound_enabled);
                        this.start_movie_chapter(i);
                        cx.notify();
                    }))
                    .child(c.label),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.render_page_header("Learn", p, cx))
            .child(acts)
            // Pure 60 FPS dark cinema Reel viewport with story bars + ONE kinetic caption!
            .child(protocol_movie::render_reel_stage(idx, elapsed, self.movie_anim_t, p))
            // Sleek compact Reel controls
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .id("movie-prev")
                                    .cursor_pointer()
                                    .px_4()
                                    .py_2()
                                    .rounded_full()
                                    .bg(p.fill)
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(p.text)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        sounds::play(SoundKind::Click, this.sound_enabled);
                                        let len = protocol_movie::CHAPTERS.len();
                                        let prev = (this.movie_chapter + len - 1) % len;
                                        this.start_movie_chapter(prev);
                                        cx.notify();
                                    }))
                                    .child("← Prev"),
                            )
                            .child(
                                div()
                                    .id("movie-play")
                                    .cursor_pointer()
                                    .px_5()
                                    .py_2()
                                    .rounded_full()
                                    .bg(accent)
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(rgb(0xFFFFFF))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        sounds::play(SoundKind::Toggle, this.sound_enabled);
                                        if this.movie_playing {
                                            this.movie_paused_elapsed = this.current_movie_elapsed();
                                            this.movie_playing = false;
                                            sounds::stop_narration();
                                        } else {
                                            this.movie_playing = true;
                                            this.movie_chapter_started = Instant::now();
                                            if this.movie_voice_on && this.sound_enabled {
                                                sounds::play_narration(this.movie_chapter, true);
                                            }
                                        }
                                        cx.notify();
                                    }))
                                    .child(if playing { "Pause" } else { "Play" }),
                            )
                            .child(
                                div()
                                    .id("movie-replay")
                                    .cursor_pointer()
                                    .px_4()
                                    .py_2()
                                    .rounded_full()
                                    .bg(p.fill)
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(p.text)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        sounds::play(SoundKind::Click, this.sound_enabled);
                                        let cur = this.movie_chapter;
                                        this.movie_playing = true;
                                        this.start_movie_chapter(cur);
                                        cx.notify();
                                    }))
                                    .child("Replay"),
                            )
                            .child(
                                div()
                                    .id("movie-next")
                                    .cursor_pointer()
                                    .px_4()
                                    .py_2()
                                    .rounded_full()
                                    .bg(p.fill)
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(p.text)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        sounds::play(SoundKind::Click, this.sound_enabled);
                                        let next = (this.movie_chapter + 1) % protocol_movie::CHAPTERS.len();
                                        this.start_movie_chapter(next);
                                        cx.notify();
                                    }))
                                    .child("Next →"),
                            ),
                    )
                    .child(
                        div()
                            .id("movie-voice-btn")
                            .cursor_pointer()
                            .px_4()
                            .py_2()
                            .rounded_full()
                            .bg(if voice_on { p.green_soft } else { p.fill })
                            .text_color(if voice_on { p.green } else { p.text_secondary })
                            .text_xs()
                            .font_weight(gpui::FontWeight::BOLD)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.movie_voice_on = !this.movie_voice_on;
                                if this.movie_voice_on && this.movie_playing && this.sound_enabled {
                                    sounds::play_narration(this.movie_chapter, true);
                                } else {
                                    sounds::stop_narration();
                                }
                                cx.notify();
                            }))
                            .child(if voice_on { "Voice: On" } else { "Voice: Muted" }),
                    ),
            )
    }

    // -------------------------------------------------------------------------
    // PAGE 5: SETTINGS (Pure Apple Music / iOS inset cards!)
    // -------------------------------------------------------------------------
    fn render_settings_page(&mut self, p: MusicPalette, cx: &mut Context<Self>) -> impl IntoElement {
        let is_dark = p.is_dark;
        let sfx = self.sound_enabled;
        let upd_info = self
            .available_update
            .lock()
            .ok()
            .and_then(|g| g.clone());
        let upd_checking = self
            .update_checking
            .lock()
            .map(|g| *g)
            .unwrap_or(false);
        let upd_msg = self
            .update_check_msg
            .lock()
            .ok()
            .and_then(|g| g.clone());
        let current_ver = format!("v{}", env!("CARGO_PKG_VERSION"));

        div()
            .flex()
            .flex_col()
            .gap_5()
            .child(self.render_page_header("Settings", p, cx))
            .child(
                div()
                    .max_w(px(640.))
                    .flex()
                    .flex_col()
                    .gap_4()
                    // Mode Card
                    .child(
                        div()
                            .p_5()
                            .rounded_2xl()
                            .bg(p.card)
                            .border_1()
                            .border_color(p.hairline)
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                    .text_color(p.text_secondary)
                                    .child("MODE"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(p.text)
                                                    .child("Informative Mode"),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(p.text_secondary)
                                                    .child("Full speed with live progress, parts, people & pipeline."),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .px_2()
                                            .py(px(3.))
                                            .rounded_full()
                                            .bg(p.accent_soft)
                                            .text_color(p.accent)
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .child("Active"),
                                    ),
                            )
                            .child(
                                div()
                                    .id("settings-uoff-btn")
                                    .cursor_pointer()
                                    .h(px(40.))
                                    .rounded_xl()
                                    .bg(p.fill)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(p.text)
                                    .hover(|s| s.opacity(0.85))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.ui_off = true;
                                        sounds::play(SoundKind::UiOff, this.sound_enabled);
                                        cx.notify();
                                    }))
                                    .child("Switch to UI Off Mode (Blank Minimal Screen)"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .whitespace_normal()
                                    .text_color(p.text_secondary)
                                    .child("Stays inside this window on a pure black screen showing only ongoing downloads, time remaining, Cancel, and Back to Normal Mode — pausing all charts & animations."),
                            ),
                    )
                    // Appearance & Sound
                    .child(
                        div()
                            .p_5()
                            .rounded_2xl()
                            .bg(p.card)
                            .border_1()
                            .border_color(p.hairline)
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                    .text_color(p.text_secondary)
                                    .child("APPEARANCE & SOUND"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(div().text_sm().font_weight(gpui::FontWeight::MEDIUM).text_color(p.text).child("Theme"))
                                    .child(
                                        div()
                                            .id("settings-theme-btn")
                                            .cursor_pointer()
                                            .px_4()
                                            .py_1()
                                            .rounded_full()
                                            .bg(p.fill)
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(p.text)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                sounds::play(SoundKind::Toggle, this.sound_enabled);
                                                this.dark_override = Some(!is_dark);
                                                cx.notify();
                                            }))
                                            .child(if is_dark { "Dark (Switch to Light)" } else { "Light (Switch to Dark)" }),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .child(div().text_sm().font_weight(gpui::FontWeight::MEDIUM).text_color(p.text).child("Sound Effects"))
                                            .child(div().text_xs().text_color(p.text_secondary).child("Smooth, distinct chimes for tabs, toggles, add, logo & finish")),
                                    )
                                    .child(
                                        div()
                                            .id("settings-sfx-btn")
                                            .cursor_pointer()
                                            .px_4()
                                            .py_1()
                                            .rounded_full()
                                            .bg(if sfx { p.green_soft } else { p.fill })
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(if sfx { p.green } else { p.text_secondary })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.sound_enabled = !this.sound_enabled;
                                                if this.sound_enabled {
                                                    sounds::play(SoundKind::Toggle, true);
                                                }
                                                cx.notify();
                                            }))
                                            .child(if sfx { "On" } else { "Muted" }),
                                    ),
                            ),
                    )
                    // Storage
                    .child(
                        div()
                            .p_5()
                            .rounded_2xl()
                            .bg(p.card)
                            .border_1()
                            .border_color(p.hairline)
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                    .text_color(p.text_secondary)
                                    .child("STORAGE"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .whitespace_normal()
                                    .text_color(p.text_secondary)
                                    .child(format!("Downloads folder: {}", self.download_dir.display())),
                            )
                            .child(
                                div()
                                    .id("settings-folder-btn")
                                    .cursor_pointer()
                                    .mt_2()
                                    .px_4()
                                    .py_2()
                                    .rounded_xl()
                                    .bg(p.fill)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(p.accent)
                                    .on_click(cx.listener(|this, _, _, _| {
                                        this.open_downloads_folder();
                                    }))
                                    .child("Open Downloads Folder"),
                            ),
                    )
                    // About & Updates
                    .child(
                        div()
                            .p_5()
                            .rounded_2xl()
                            .bg(p.card)
                            .border_1()
                            .border_color(p.hairline)
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                    .text_color(p.text_secondary)
                                    .child("ABOUT & UPDATES"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(p.text)
                                                    .child(format!("RawTorrent {current_ver}")),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(if upd_info.is_some() {
                                                        p.accent
                                                    } else {
                                                        p.text_secondary
                                                    })
                                                    .child(if upd_checking {
                                                        "Checking for updates…".to_string()
                                                    } else if let Some(ref info) = upd_info {
                                                        format!("Update {} is available", info.version)
                                                    } else if let Some(msg) = upd_msg {
                                                        msg
                                                    } else {
                                                        "Updates are verified before installing.".to_string()
                                                    }),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .when(upd_info.is_some(), |row| {
                                                row.child(
                                                    div()
                                                        .id("settings-update-now-btn")
                                                        .cursor_pointer()
                                                        .px_3()
                                                        .py_1()
                                                        .rounded_full()
                                                        .bg(p.accent)
                                                        .text_xs()
                                                        .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                                        .text_color(rgb(0xFFFFFF))
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.update_modal_open = true;
                                                            cx.notify();
                                                        }))
                                                        .child("Update Now"),
                                                )
                                            })
                                            .child(
                                                div()
                                                    .id("settings-check-update-btn")
                                                    .cursor_pointer()
                                                    .px_3()
                                                    .py_1()
                                                    .rounded_full()
                                                    .bg(p.fill)
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(p.text)
                                                    .hover(|s| s.opacity(0.85))
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        let already = this
                                                            .update_checking
                                                            .lock()
                                                            .map(|g| *g)
                                                            .unwrap_or(false);
                                                        if already {
                                                            return;
                                                        }
                                                        if let Ok(mut g) = this.update_checking.lock() {
                                                            *g = true;
                                                        }
                                                        if let Ok(mut g) = this.update_check_msg.lock() {
                                                            *g = None;
                                                        }
                                                        sounds::play(SoundKind::Click, this.sound_enabled);
                                                        cx.notify();
                                                        let slot = this.available_update.clone();
                                                        let checking = this.update_checking.clone();
                                                        let msg_slot = this.update_check_msg.clone();
                                                        this.rt.spawn(async move {
                                                            let found = updater::check_for_update().await;
                                                            if let Some(info) = found {
                                                                if let Ok(mut g) = slot.lock() {
                                                                    *g = Some(info.clone());
                                                                }
                                                                if let Ok(mut g) = msg_slot.lock() {
                                                                    *g = Some(format!("Update {} is available", info.version));
                                                                }
                                                            } else if let Ok(mut g) = msg_slot.lock() {
                                                                *g = Some(format!(
                                                                    "You're on the latest version (v{})",
                                                                    env!("CARGO_PKG_VERSION")
                                                                ));
                                                            }
                                                            if let Ok(mut g) = checking.lock() {
                                                                *g = false;
                                                            }
                                                        });
                                                    }))
                                                    .child(if upd_checking { "Checking…" } else { "Check for Updates" }),
                                            ),
                                    ),
                            ),
                    ),
            )
    }

    // -------------------------------------------------------------------------
    // SHARED HELPERS: Page Header, Tracklist, Mini-Player, Add Download Modal
    // -------------------------------------------------------------------------
    fn render_page_header(
        &self,
        title: &'static str,
        p: MusicPalette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let is_dark = p.is_dark;
        div()
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_3xl()
                    .font_weight(gpui::FontWeight::EXTRA_BOLD)
                    .text_color(p.text)
                    .child(title),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .id("hdr-add-btn")
                            .cursor_pointer()
                            .h(px(34.))
                            .px_4()
                            .rounded_full()
                            .bg(p.accent)
                            .text_color(rgb(0xFFFFFF))
                            .text_xs()
                            .font_weight(gpui::FontWeight::BOLD)
                            .flex()
                            .items_center()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_add_modal(window, cx);
                                cx.notify();
                            }))
                            .child("+ Add"),
                    )
                    .child(
                        div()
                            .id("hdr-theme-btn")
                            .cursor_pointer()
                            .size(px(34.))
                            .rounded_full()
                            .bg(p.fill)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_sm()
                            .text_color(p.text)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                sounds::play(SoundKind::Toggle, this.sound_enabled);
                                this.dark_override = Some(!is_dark);
                                cx.notify();
                            }))
                            .child(if is_dark { "☀" } else { "☾" }),
                    ),
            )
    }

    fn render_tracklist(
        &self,
        sessions: Vec<rawtorrent_core::SessionSummary>,
        p: MusicPalette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        if sessions.is_empty() {
            return div()
                .w_full()
                .p_6()
                .rounded_2xl()
                .bg(p.card)
                .border_1()
                .border_color(p.hairline)
                .flex()
                .flex_col()
                .items_start()
                .gap_2()
                .child(
                    div()
                        .text_base()
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(p.text)
                        .child("Your queue is clear"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text_secondary)
                        .child("Click + Add to paste a custom magnet/URL link or choose a .torrent file."),
                )
                .into_any_element();
        }

        let mut list = div()
            .w_full()
            .rounded_2xl()
            .bg(p.card)
            .border_1()
            .border_color(p.hairline)
            .overflow_hidden()
            .flex()
            .flex_col();

        let len = sessions.len();
        for (i, s) in sessions.into_iter().enumerate() {
            let sid = s.id;
            let paused = s.state_label.to_lowercase().contains("paused");
            let snoozed = self
                .stall_snoozed_until
                .get(&sid)
                .is_some_and(|u| *u > Instant::now());
            let stall_warn = if s.finished || paused || snoozed {
                None
            } else {
                stall_warning_info(
                    &s.stall_status,
                    s.stall_secs,
                    s.peers.live_seeders,
                    s.error_message.as_deref(),
                )
            };
            let timing_str = if s.finished {
                format!("Done in {}", fmt_elapsed(s.elapsed_secs))
            } else if paused {
                format!("Paused · {} elapsed", fmt_elapsed(s.elapsed_secs))
            } else {
                format!(
                    "{} · {}",
                    fmt_elapsed(s.elapsed_secs),
                    fmt_eta_with_stall(
                        s.eta_secs,
                        false,
                        false,
                        &s.stall_status,
                        s.stall_secs,
                    )
                )
            };
            let (c1, _c2, c3) = artwork_gradient(&s.name);
            list = list.child(
                div()
                    .id(("track-row", sid))
                    .px_4()
                    .py_3()
                    .when(i + 1 < len, |d| d.border_b_1().border_color(p.hairline))
                    .flex()
                    .items_center()
                    .gap_3()
                    .hover(|st| st.bg(p.grouped_bg))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        sounds::play(SoundKind::Nav, this.sound_enabled);
                        this.selected_id = Some(sid);
                        this.page = Page::Live;
                        this.live_panel = LivePanel::Parts;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex_shrink_0()
                            .size(px(44.))
                            .rounded_xl()
                            .bg(linear_gradient(
                                135.0,
                                linear_color_stop(c1, 0.0),
                                linear_color_stop(c3, 1.0),
                            ))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(rgb(0xFFFFFF))
                            .text_xs()
                            .font_weight(gpui::FontWeight::EXTRA_BOLD)
                            .child(if s.finished {
                                "✓".to_string()
                            } else {
                                format!("{}%", s.progress_pct.round() as i32)
                            }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .truncate()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(s.name.clone()),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_xs()
                                    .text_color(if s.finished { p.green } else { p.text_secondary })
                                    .child(format!(
                                        "↓ {:.1} MB/s · ↑ {:.2} MB/s · {} · {} / {} (seeded {})",
                                        s.download_mbps,
                                        s.upload_mbps,
                                        timing_str,
                                        fmt_size(s.downloaded_bytes),
                                        fmt_size(s.total_bytes),
                                        fmt_size(s.uploaded_bytes),
                                    )),
                            )
                            .when_some(stall_warn, |d, (msg, is_red)| {
                                d.child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(if is_red {
                                                    p.accent
                                                } else {
                                                    p.amber
                                                })
                                                .child(format!("⚠ {msg}")),
                                        )
                                        .child(
                                            div()
                                                .id(("row-wait", sid))
                                                .cursor_pointer()
                                                .px_2()
                                                .py_0p5()
                                                .rounded_full()
                                                .bg(p.fill)
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(p.text)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    this.stall_snoozed_until.insert(
                                                        sid,
                                                        Instant::now() + Duration::from_secs(120),
                                                    );
                                                    cx.notify();
                                                }))
                                                .child("Keep Waiting"),
                                        ),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_shrink_0()
                            .gap_2()
                            .when(!s.finished, |d| {
                                d.child(
                                    div()
                                        .id(("row-pause", sid))
                                        .cursor_pointer()
                                        .px_3()
                                        .py_1()
                                        .rounded_full()
                                        .bg(p.fill)
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(p.text)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.toggle_pause(sid, paused);
                                            cx.notify();
                                        }))
                                        .child(if paused { "Resume" } else { "Pause" }),
                                )
                            })
                            .child({
                                let name_rm = s.name.clone();
                                div()
                                    .id(("row-remove", sid))
                                    .cursor_pointer()
                                    .px_3()
                                    .py_1()
                                    .rounded_full()
                                    .bg(p.fill)
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        sounds::play(SoundKind::Click, this.sound_enabled);
                                        this.remove_confirm = Some((sid, name_rm.clone(), false));
                                        cx.notify();
                                    }))
                                    .child("Remove")
                            })
                            .child({
                                let name_del = s.name.clone();
                                div()
                                    .id(("row-delete", sid))
                                    .cursor_pointer()
                                    .px_3()
                                    .py_1()
                                    .rounded_full()
                                    .bg(p.accent_soft)
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(p.accent)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        sounds::play(SoundKind::Click, this.sound_enabled);
                                        this.remove_confirm = Some((sid, name_del.clone(), true));
                                        cx.notify();
                                    }))
                                    .child("Delete")
                            }),
                    ),
            );
        }
        list.into_any_element()
    }

    /// Signature Apple Music Mini-Player bar along the bottom!
    fn render_mini_player(
        &self,
        session: &rawtorrent_core::SessionSummary,
        p: MusicPalette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let sid = session.id;
        let paused = session.state_label.to_lowercase().contains("paused");
        let (c1, _c2, c3) = artwork_gradient(&session.name);
        let frac = (session.progress_pct / 100.0).clamp(0.0, 1.0) as f32;

        div()
            .flex_shrink_0()
            .w_full()
            .bg(p.bg)
            .border_t_1()
            .border_color(p.hairline)
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(3.))
                    .w_full()
                    .bg(p.fill)
                    .child(
                        div()
                            .h_full()
                            .w(gpui::relative(frac))
                            .bg(if session.finished { p.green } else { p.accent }),
                    ),
            )
            .child(
                div()
                    .px_5()
                    .py_2()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .size(px(38.))
                            .rounded_lg()
                            .bg(linear_gradient(
                                135.0,
                                linear_color_stop(c1, 0.0),
                                linear_color_stop(c3, 1.0),
                            ))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(rgb(0xFFFFFF))
                            .text_xs()
                            .font_weight(gpui::FontWeight::EXTRA_BOLD)
                            .child(if session.finished {
                                "✓".to_string()
                            } else {
                                format!("{}%", session.progress_pct.round() as i32)
                            }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .truncate()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(session.name.clone()),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_xs()
                                    .text_color(p.text_secondary)
                                    .child(format!(
                                        "{:.1} MB/s · {} · {} peers",
                                        session.download_mbps,
                                        fmt_session_timing(
                                            session.elapsed_secs,
                                            session.eta_secs,
                                            session.finished,
                                            paused
                                        ),
                                        session.peers.live
                                    )),
                            ),
                    )
                    .when(!session.finished, |d| {
                        d.child(
                            div()
                                .id("mini-pause-btn")
                                .cursor_pointer()
                                .px_4()
                                .py_1()
                                .rounded_full()
                                .bg(p.fill)
                                .text_xs()
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(p.text)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.toggle_pause(sid, paused);
                                    cx.notify();
                                }))
                                .child(if paused { "Resume" } else { "Pause" }),
                        )
                    })
                    .child(
                        div()
                            .id("mini-live-btn")
                            .cursor_pointer()
                            .px_4()
                            .py_1()
                            .rounded_full()
                            .bg(p.accent_soft)
                            .text_xs()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(p.accent)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                sounds::play(SoundKind::Nav, this.sound_enabled);
                                this.selected_id = Some(sid);
                                this.page = Page::Live;
                                cx.notify();
                            }))
                            .child("Inspect"),
                    ),
            )
    }

    /// Clean, intuitive Add Download modal with REAL clickable keyboard focus + clear .torrent card!
    fn render_add_modal(
        &mut self,
        p: MusicPalette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let focused = self.magnet_focus.is_focused(window);
        let empty = self.magnet_input.is_empty();
        let display: SharedString = if empty {
            "Type or paste magnet:?xt=urn:btih:…".into()
        } else if focused {
            format!("{}|", self.magnet_input).into()
        } else {
            self.magnet_input.clone().into()
        };

        div()
            .id("add-modal-backdrop")
            .occlude()
            .absolute()
            .inset_0()
            .bg(rgba(0x00000088))
            .flex()
            .items_center()
            .justify_center()
            .p_6()
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _, _, cx| {
                this.show_add_modal = false;
                sounds::play(SoundKind::Click, this.sound_enabled);
                cx.notify();
            }))
            .child(
                div()
                    .id("add-modal-card")
                    .w_full()
                    .max_w(px(520.))
                    .p_6()
                    .rounded_2xl()
                    .bg(p.card_elevated)
                    .border_1()
                    .border_color(p.hairline)
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap_4()
                    // Stop backdrop click from closing when clicking inside modal
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_xl()
                                            .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                            .text_color(p.text)
                                            .child("Add a Download"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_secondary)
                                            .child("Enter a custom magnet/URL link or pick a .torrent file."),
                                    ),
                            )
                            .child(
                                div()
                                    .id("add-modal-close")
                                    .cursor_pointer()
                                    .size(px(30.))
                                    .rounded_full()
                                    .bg(p.fill)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(p.text_secondary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.show_add_modal = false;
                                        sounds::play(SoundKind::Click, this.sound_enabled);
                                        cx.notify();
                                    }))
                                    .child("✕"),
                            ),
                    )
                    // Step 1: Clickable custom URL / Magnet input box
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(p.text_secondary)
                                    .child("MAGNET LINK OR TORRENT URL"),
                            )
                            .child(
                                div()
                                    .id("modal-magnet-input")
                                    .track_focus(&self.magnet_focus)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.magnet_focus.focus(window, cx);
                                        cx.notify();
                                    }))
                                    .on_key_down(cx.listener(Self::handle_magnet_key))
                                    .cursor_text()
                                    .w_full()
                                    .min_h(px(44.))
                                    .px_3()
                                    .py_2()
                                    .rounded_xl()
                                    .bg(p.fill)
                                    .border_2()
                                    .border_color(if focused { p.accent } else { p.hairline })
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.))
                                            .truncate()
                                            .text_sm()
                                            .text_color(if empty { p.text_tertiary } else { p.text })
                                            .child(display),
                                    )
                                    .when(!empty, |d| {
                                        d.child(
                                            div()
                                                .id("modal-clear-btn")
                                                .flex_shrink_0()
                                                .cursor_pointer()
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(p.text_secondary)
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    cx.stop_propagation();
                                                    this.magnet_input.clear();
                                                    this.magnet_focus.focus(window, cx);
                                                    cx.notify();
                                                }))
                                                .child("Clear"),
                                        )
                                    })
                                    .child(
                                        div()
                                            .id("modal-paste-btn")
                                            .flex_shrink_0()
                                            .cursor_pointer()
                                            .px_3()
                                            .py_1()
                                            .rounded_lg()
                                            .bg(p.card)
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(p.accent)
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                cx.stop_propagation();
                                                if let Some(clip) =
                                                    cx.read_from_clipboard().and_then(|c| c.text())
                                                {
                                                    this.magnet_input = clip.trim().to_string();
                                                    sounds::play(SoundKind::Click, this.sound_enabled);
                                                    this.magnet_focus.focus(window, cx);
                                                } else {
                                                    this.show_toast("Clipboard is empty", true);
                                                }
                                                cx.notify();
                                            }))
                                            .child("Paste"),
                                    ),
                            )
                            .child(
                                div()
                                    .id("modal-start-btn")
                                    .cursor_pointer()
                                    .h(px(42.))
                                    .rounded_xl()
                                    .bg(p.accent)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(rgb(0xFFFFFF))
                                    .hover(|s| s.opacity(0.9))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let text = this.magnet_input.clone();
                                        this.add_magnet(text);
                                        cx.notify();
                                    }))
                                    .child("Start Download"),
                            ),
                    )
                    // Divider
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(div().flex_1().h(px(1.)).bg(p.hairline))
                            .child(div().text_xs().text_color(p.text_tertiary).child("OR"))
                            .child(div().flex_1().h(px(1.)).bg(p.hairline)),
                    )
                    // Step 2: Intuitive .torrent file picker card
                    .child(
                        div()
                            .id("modal-browse-file")
                            .cursor_pointer()
                            .w_full()
                            .p_5()
                            .rounded_2xl()
                            .bg(p.grouped_bg)
                            .border_2()
                            .border_color(p.hairline)
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap_1()
                            .hover(|s| s.border_color(p.accent))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_torrent_file(cx);
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(p.text)
                                    .child("Choose a .torrent File"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_secondary)
                                    .child("Click here to browse your computer for a local .torrent file"),
                            ),
                    ),
            )
    }
}

impl Render for DesktopApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.ui_off {
            return self.render_ui_off_screen(cx).into_any_element();
        }

        let p = self.palette(window);
        let toast = self.toast.clone();
        let mini = self
            .snapshot
            .sessions
            .iter()
            .find(|s| !s.finished)
            .or_else(|| self.snapshot.sessions.first())
            .cloned();

        let page_content = match self.page {
            Page::Home => self.render_home_page(p, cx).into_any_element(),
            Page::Discover => self.render_discover_page(p, cx).into_any_element(),
            Page::Queue => self.render_queue_page(p, cx).into_any_element(),
            Page::Live => self.render_live_page(p, cx).into_any_element(),
            Page::Learn => self.render_learn_page(p, cx).into_any_element(),
            Page::Settings => self.render_settings_page(p, cx).into_any_element(),
        };

        div()
            .font_family(APP_FONT)
            .size_full()
            .min_w(px(0.))
            .min_h(px(0.))
            .overflow_hidden()
            .bg(p.bg)
            .text_color(p.text)
            .flex()
            .relative()
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                if ev.keystroke.key == "escape" {
                    if this.remove_confirm.is_some() {
                        this.remove_confirm = None;
                        cx.notify();
                    } else if this.discover_confirm_item.is_some() {
                        this.discover_confirm_item = None;
                        cx.notify();
                    } else if this.file_picker_modal.is_some() {
                        this.file_picker_modal = None;
                        cx.notify();
                    } else if this.show_add_modal {
                        this.show_add_modal = false;
                        cx.notify();
                    }
                }
            }))
            .child(self.render_sidebar(p, cx))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .min_h(px(0.))
                    .h_full()
                    .flex()
                    .flex_col()
                    .bg(p.grouped_bg)
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .min_h(px(0.))
                            .id("page-scroll")
                            .overflow_y_scroll()
                            .p_6()
                            .when_some(
                                self.available_update.lock().ok().and_then(|g| g.clone()),
                                |d, upd| {
                                    let upd_ver = upd.version.clone();
                                    let upd_busy = self.update_downloading;
                                    let upd_err = self.update_error.clone();
                                    let btn_label = if upd_busy {
                                        "Verifying & Installing…"
                                    } else if upd_err.is_some() {
                                        "Retry Update"
                                    } else {
                                        "Update Now"
                                    };
                                    d.child(
                                        div()
                                            .w_full()
                                            .mb_4()
                                            .px_4()
                                            .py_2p5()
                                            .rounded_xl()
                                            .bg(p.accent_soft)
                                            .border_1()
                                            .border_color(gpui::Hsla::from(rgba(0xFA243C55)))
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap_3()
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap_0p5()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(gpui::FontWeight::BOLD)
                                                            .text_color(p.text)
                                                            .child(format!(
                                                                "Update {upd_ver} is available · Verified on install"
                                                            )),
                                                    )
                                                    .when_some(upd_err, |c, err| {
                                                        c.child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(p.accent)
                                                                .child(err),
                                                        )
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .id("update-install-btn")
                                                    .cursor_pointer()
                                                    .px_3()
                                                    .py_1()
                                                    .rounded_full()
                                                    .bg(p.accent)
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                                    .text_color(rgb(0xFFFFFF))
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        if this.update_downloading {
                                                            this.update_modal_open = true;
                                                            cx.notify();
                                                            return;
                                                        }
                                                        this.update_downloading = true;
                                                        this.update_modal_open = true;
                                                        this.update_error = None;
                                                        if let Ok(mut g) = this.update_progress.lock() {
                                                            *g = updater::UpdateProgress::default();
                                                        }
                                                        let res_slot = this.update_result.clone();
                                                        let prog_slot = this.update_progress.clone();
                                                        let info = upd.clone();
                                                        this.rt.spawn(async move {
                                                            match updater::download_and_install_with_progress(info, prog_slot).await {
                                                                Ok(updater::UpdateResult::HandingOff(m))
                                                                | Ok(updater::UpdateResult::Restarting(m)) => {
                                                                    if let Ok(mut t) = res_slot.lock() {
                                                                        *t = Some(Ok(m));
                                                                    }
                                                                    tokio::time::sleep(Duration::from_millis(600)).await;
                                                                    std::process::exit(0);
                                                                }
                                                                Err(e) => {
                                                                    if let Ok(mut t) = res_slot.lock() {
                                                                        *t = Some(Err(e));
                                                                    }
                                                                }
                                                            }
                                                        });
                                                        cx.notify();
                                                    }))
                                                    .child(btn_label),
                                            ),
                                    )
                                },
                            )
                            .child(page_content),
                    )
                    .when_some(mini, |d, s| d.child(self.render_mini_player(&s, p, cx))),
            )
            .when(self.show_add_modal, |d| {
                d.child(self.render_add_modal(p, window, cx))
            })
            .when(self.update_modal_open, |d| {
                let upd_info = self.available_update.lock().ok().and_then(|g| g.clone());
                let upd_ver = upd_info
                    .as_ref()
                    .map(|u| u.version.clone())
                    .unwrap_or_else(|| "latest".to_string());
                let prog = self
                    .update_progress
                    .lock()
                    .map(|g| g.clone())
                    .unwrap_or_default();
                let has_err = self.update_error.is_some() || prog.stage == "error";
                let err_msg = self
                    .update_error
                    .clone()
                    .unwrap_or_else(|| prog.message.clone());
                let rank: i32 = match prog.stage {
                    "connecting" => 0,
                    "downloading" => 1,
                    "verifying" => 2,
                    "installing" => 3,
                    "done" => 4,
                    _ => -1,
                };
                let frac = if prog.total_bytes > 0 {
                    (prog.bytes_downloaded as f32 / prog.total_bytes as f32).clamp(0.0, 1.0)
                } else if rank >= 2 {
                    1.0
                } else if rank == 0 {
                    0.18
                } else {
                    0.0
                };
                let pct = (frac * 100.0).round() as i32;
                let pulse = 0.5 + 0.5 * (self.phase * 1.4).sin();
                let tips = [
                    "Tip: Use UI Off Mode when downloading large files to cut rendering overhead.",
                    "Tip: You can pick individual sub-files from any multi-file torrent.",
                    "Tip: Every update is verified before replacing the app.",
                    "Tip: Keep Waiting lets you snooze stall warnings on rare 1-seeder swarms.",
                ];
                let tip_idx = ((self.phase * 0.25) as usize) % tips.len();
                let stages = [
                    "Check for latest package",
                    "Download update",
                    "Verify integrity",
                    "Install & relaunch app",
                ];
                let mut stage_list = div()
                    .p_3()
                    .rounded_xl()
                    .bg(p.grouped_bg)
                    .flex()
                    .flex_col()
                    .gap_2();
                for (i, label) in stages.iter().enumerate() {
                    let i32_i = i as i32;
                    let done_step = rank > i32_i;
                    let active_step = rank == i32_i && !has_err;
                    stage_list = stage_list.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2p5()
                            .child(
                                div()
                                    .size(px(18.))
                                    .rounded_full()
                                    .bg(if done_step {
                                        p.green
                                    } else if active_step {
                                        p.accent
                                    } else {
                                        p.fill
                                    })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                    .text_color(rgb(0xFFFFFF))
                                    .child(if done_step {
                                        "✓"
                                    } else if active_step {
                                        "•"
                                    } else {
                                        ""
                                    }),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(if active_step {
                                        gpui::FontWeight::BOLD
                                    } else {
                                        gpui::FontWeight::MEDIUM
                                    })
                                    .text_color(if rank >= i32_i {
                                        p.text
                                    } else {
                                        p.text_tertiary
                                    })
                                    .child(*label),
                            ),
                    );
                }

                d.child(
                    div()
                        .id("update-modal-backdrop")
                        .occlude()
                        .absolute()
                        .inset_0()
                        .bg(rgba(0x000000AA))
                        .flex()
                        .items_center()
                        .justify_center()
                        .p_6()
                        .on_scroll(|_, _, cx| cx.stop_propagation())
                        .child(
                            div()
                                .id("update-modal-card")
                                .w_full()
                                .max_w(px(460.))
                                .p_6()
                                .rounded_2xl()
                                .bg(p.card_elevated)
                                .border_1()
                                .border_color(if has_err { p.accent } else { p.hairline })
                                .shadow_lg()
                                .flex()
                                .flex_col()
                                .gap_4()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_3()
                                        .child(
                                            div()
                                                .size(px(44. + 4. * pulse))
                                                .flex_shrink_0()
                                                .rounded_full()
                                                .bg(if has_err {
                                                    p.accent
                                                } else if prog.stage == "done" {
                                                    p.green
                                                } else {
                                                    p.accent
                                                })
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .text_base()
                                                .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                                .text_color(rgb(0xFFFFFF))
                                                .child(if has_err {
                                                    "!"
                                                } else if prog.stage == "done" {
                                                    "✓"
                                                } else {
                                                    "↓"
                                                }),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w(px(0.))
                                                .flex()
                                                .flex_col()
                                                .gap_0p5()
                                                .child(
                                                    div()
                                                        .text_base()
                                                        .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                                        .text_color(p.text)
                                                        .child(if has_err {
                                                            "Update Paused".to_string()
                                                        } else if prog.stage == "done" {
                                                            "Update Ready!".to_string()
                                                        } else {
                                                            format!("Updating to {upd_ver}")
                                                        }),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(if has_err {
                                                            p.accent
                                                        } else {
                                                            p.text_secondary
                                                        })
                                                        .child(if has_err {
                                                            err_msg
                                                        } else {
                                                            prog.message.clone()
                                                        }),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .w_full()
                                                .h(px(8.))
                                                .rounded_full()
                                                .bg(p.fill)
                                                .overflow_hidden()
                                                .child(
                                                    div()
                                                        .h_full()
                                                        .w(gpui::relative(frac))
                                                        .rounded_full()
                                                        .bg(if prog.stage == "done" {
                                                            p.green
                                                        } else {
                                                            p.accent
                                                        }),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .text_xs()
                                                .text_color(p.text_secondary)
                                                .child(if prog.total_bytes > 0 {
                                                    format!(
                                                        "{} / {}",
                                                        fmt_size(prog.bytes_downloaded),
                                                        fmt_size(prog.total_bytes)
                                                    )
                                                } else if !prog.sha_prefix.is_empty() {
                                                    "Verified package".to_string()
                                                } else {
                                                    "Preparing…".to_string()
                                                })
                                                .child(if prog.speed_mbps > 0.05 && prog.stage == "downloading" {
                                                    format!("{:.1} MB/s · {pct}%", prog.speed_mbps)
                                                } else {
                                                    format!("{pct}%")
                                                }),
                                        ),
                                )
                                .child(stage_list)
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_secondary)
                                        .child(tips[tip_idx]),
                                )
                                .when(has_err || prog.stage == "done", |c| {
                                    let retry_info = upd_info.clone();
                                    c.child(
                                        div()
                                            .flex()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .id("upd-modal-close")
                                                    .flex_1()
                                                    .cursor_pointer()
                                                    .h(px(38.))
                                                    .rounded_xl()
                                                    .bg(p.fill)
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(p.text)
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.update_modal_open = false;
                                                        cx.notify();
                                                    }))
                                                    .child("Close"),
                                            )
                                            .when(has_err && retry_info.is_some(), |r| {
                                                let rinfo = retry_info.unwrap();
                                                r.child(
                                                    div()
                                                        .id("upd-modal-retry")
                                                        .flex_1()
                                                        .cursor_pointer()
                                                        .h(px(38.))
                                                        .rounded_xl()
                                                        .bg(p.accent)
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .text_xs()
                                                        .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                                        .text_color(rgb(0xFFFFFF))
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            this.update_downloading = true;
                                                            this.update_error = None;
                                                            if let Ok(mut g) = this.update_progress.lock() {
                                                                *g = updater::UpdateProgress::default();
                                                            }
                                                            let res_slot = this.update_result.clone();
                                                            let prog_slot = this.update_progress.clone();
                                                            let info = rinfo.clone();
                                                            this.rt.spawn(async move {
                                                                match updater::download_and_install_with_progress(info, prog_slot).await {
                                                                    Ok(updater::UpdateResult::HandingOff(m))
                                                                    | Ok(updater::UpdateResult::Restarting(m)) => {
                                                                        if let Ok(mut t) = res_slot.lock() {
                                                                            *t = Some(Ok(m));
                                                                        }
                                                                        tokio::time::sleep(Duration::from_millis(600)).await;
                                                                        std::process::exit(0);
                                                                    }
                                                                    Err(e) => {
                                                                        if let Ok(mut t) = res_slot.lock() {
                                                                            *t = Some(Err(e));
                                                                        }
                                                                    }
                                                                }
                                                            });
                                                            cx.notify();
                                                        }))
                                                        .child("Retry Update"),
                                                )
                                            }),
                                    )
                                }),
                        ),
                )
            })
            .when_some(self.file_picker_modal.clone(), |d, (_tid, tname, files, sel)| {
                let all_idx: Vec<usize> = files.iter().map(|f| f.index).collect();
                let total_bytes: u64 = files.iter().map(|f| f.length).sum();
                let selected_bytes: u64 = files
                    .iter()
                    .filter(|f| sel.contains(&f.index))
                    .map(|f| f.length)
                    .sum();
                let sel_frac = if total_bytes > 0 {
                    (selected_bytes as f32 / total_bytes as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let video_idx = file_indices_for_group(&files, "video");
                let audio_idx = file_indices_for_group(&files, "audio");
                let docs_idx = file_indices_for_group(&files, "docs");
                let data_idx = file_indices_for_group(&files, "data");
                let mut rows = div()
                    .id("fp-modal-list")
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .max_h(px(320.))
                    .overflow_y_scroll();
                for f in &files {
                    let fidx = f.index;
                    let checked = sel.contains(&fidx);
                    let (fname, folder) = split_file_path(&f.path);
                    let (badge_lbl, badge_col) = file_type_badge(&f.path);
                    rows = rows.child(
                        div()
                            .id(SharedString::from(format!("fp-row-{fidx}")))
                            .cursor_pointer()
                            .p_2p5()
                            .rounded_xl()
                            .bg(if checked { p.fill } else { p.grouped_bg })
                            .flex()
                            .items_center()
                            .gap_3()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                sounds::play(SoundKind::Click, this.sound_enabled);
                                if let Some((_, _, _, ref mut set)) = this.file_picker_modal {
                                    if set.contains(&fidx) {
                                        set.remove(&fidx);
                                    } else {
                                        set.insert(fidx);
                                    }
                                }
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .size(px(20.))
                                    .flex_shrink_0()
                                    .rounded_md()
                                    .bg(if checked { p.green } else { p.card })
                                    .border_1()
                                    .border_color(if checked { p.green } else { p.hairline })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                    .text_color(rgb(0xFFFFFF))
                                    .child(if checked { "✓" } else { "" }),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .px_2()
                                    .py_0p5()
                                    .rounded_md()
                                    .bg(rgba(0x8E8E9322))
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                    .text_color(badge_col)
                                    .child(badge_lbl),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(if checked { p.text } else { p.text_secondary })
                                            .truncate()
                                            .child(fname),
                                    )
                                    .when(!folder.is_empty(), |c| {
                                        c.child(
                                            div()
                                                .text_xs()
                                                .text_color(p.text_tertiary)
                                                .truncate()
                                                .child(folder),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(p.text_secondary)
                                    .child(fmt_size(f.length)),
                            ),
                    );
                }
                let chosen_count = sel.len();
                let total_count = files.len();
                let can_apply = chosen_count > 0;
                let mut filter_bar = div().flex().flex_wrap().gap_1p5();
                filter_bar = filter_bar
                    .child(
                        div()
                            .id("fp-all")
                            .cursor_pointer()
                            .px_3()
                            .py_1()
                            .rounded_full()
                            .bg(p.fill)
                            .text_xs()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(p.green)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some((_, _, _, ref mut set)) = this.file_picker_modal {
                                    *set = all_idx.iter().copied().collect();
                                }
                                cx.notify();
                            }))
                            .child("All"),
                    )
                    .child(
                        div()
                            .id("fp-none")
                            .cursor_pointer()
                            .px_3()
                            .py_1()
                            .rounded_full()
                            .bg(p.fill)
                            .text_xs()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(p.text_secondary)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some((_, _, _, ref mut set)) = this.file_picker_modal {
                                    set.clear();
                                }
                                cx.notify();
                            }))
                            .child("None"),
                    )
                    .child(
                        div()
                            .id("fp-invert")
                            .cursor_pointer()
                            .px_3()
                            .py_1()
                            .rounded_full()
                            .bg(p.fill)
                            .text_xs()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(p.text_secondary)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some((_, _, ref list, ref mut set)) = this.file_picker_modal {
                                    let next: HashSet<usize> = list
                                        .iter()
                                        .filter(|f| !set.contains(&f.index))
                                        .map(|f| f.index)
                                        .collect();
                                    *set = next;
                                }
                                cx.notify();
                            }))
                            .child("Invert"),
                    );
                for (lbl, grp, id_s) in [
                    ("Video", video_idx, "fp-g-vid"),
                    ("Audio", audio_idx, "fp-g-aud"),
                    ("Docs", docs_idx, "fp-g-doc"),
                    ("Models/Data", data_idx, "fp-g-dat"),
                ] {
                    if !grp.is_empty() {
                        let g_clone = grp.clone();
                        filter_bar = filter_bar.child(
                            div()
                                .id(id_s)
                                .cursor_pointer()
                                .px_3()
                                .py_1()
                                .rounded_full()
                                .bg(p.grouped_bg)
                                .border_1()
                                .border_color(p.hairline)
                                .text_xs()
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(p.text)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some((_, _, _, ref mut set)) = this.file_picker_modal {
                                        *set = g_clone.iter().copied().collect();
                                    }
                                    cx.notify();
                                }))
                                .child(format!("{lbl} ({})", grp.len())),
                        );
                    }
                }
                d.child(
                    div()
                        .id("fp-modal-backdrop")
                        .occlude()
                        .absolute()
                        .inset_0()
                        .bg(rgba(0x000000AA))
                        .flex()
                        .items_center()
                        .justify_center()
                        .p_6()
                        .on_scroll(|_, _, cx| {
                            cx.stop_propagation();
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.file_picker_modal = None;
                            cx.notify();
                        }))
                        .child(
                            div()
                                .id("fp-modal-card")
                                .w_full()
                                .max_w(px(620.))
                                .max_h(px(540.))
                                .p_5()
                                .rounded_2xl()
                                .bg(p.card)
                                .border_1()
                                .border_color(p.hairline)
                                .shadow_lg()
                                .flex()
                                .flex_col()
                                .gap_3()
                                .on_click(|_, _, cx| {
                                    cx.stop_propagation();
                                })
                                .on_scroll(|_, _, cx| {
                                    cx.stop_propagation();
                                })
                                .child(
                                    div()
                                        .flex()
                                        .items_start()
                                        .justify_between()
                                        .gap_3()
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w(px(0.))
                                                .flex()
                                                .flex_col()
                                                .gap_1()
                                                .child(
                                                    div()
                                                        .text_lg()
                                                        .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                                        .text_color(p.text)
                                                        .child("Choose Sub-Files to Download"),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(p.text_secondary)
                                                        .truncate()
                                                        .child(format!(
                                                            "{tname} · {chosen_count} of {total_count} files · {} / {}",
                                                            fmt_size(selected_bytes),
                                                            fmt_size(total_bytes)
                                                        )),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .id("fp-close-x")
                                                .cursor_pointer()
                                                .flex_shrink_0()
                                                .size(px(28.))
                                                .rounded_full()
                                                .bg(p.fill)
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .text_sm()
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(p.text_secondary)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    sounds::play(SoundKind::Click, this.sound_enabled);
                                                    this.file_picker_modal = None;
                                                    cx.notify();
                                                }))
                                                .child("×"),
                                        ),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .h(px(6.))
                                        .rounded_full()
                                        .bg(p.fill)
                                        .child(
                                            div()
                                                .h_full()
                                                .w(gpui::relative(sel_frac))
                                                .rounded_full()
                                                .bg(p.accent),
                                        ),
                                )
                                .child(filter_bar)
                                .child(rows)
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(if can_apply { p.text_tertiary } else { p.accent })
                                                .child(if can_apply {
                                                    format!("Will download {}", fmt_size(selected_bytes))
                                                } else {
                                                    "Select at least 1 file".to_string()
                                                }),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .id("fp-cancel")
                                                        .cursor_pointer()
                                                        .px_4()
                                                        .py_2()
                                                        .rounded_xl()
                                                        .bg(p.fill)
                                                        .text_xs()
                                                        .font_weight(gpui::FontWeight::BOLD)
                                                        .text_color(p.text)
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.file_picker_modal = None;
                                                            cx.notify();
                                                        }))
                                                        .child("Keep All"),
                                                )
                                                .child(
                                                    div()
                                                        .id("fp-apply")
                                                        .cursor_pointer()
                                                        .px_4()
                                                        .py_2()
                                                        .rounded_xl()
                                                        .bg(if can_apply { p.accent } else { p.fill })
                                                        .text_xs()
                                                        .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                                        .text_color(if can_apply {
                                                            rgb(0xFFFFFF).into()
                                                        } else {
                                                            p.text_tertiary
                                                        })
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            if let Some((_, _, _, ref set)) = this.file_picker_modal {
                                                                if set.is_empty() {
                                                                    this.show_toast("Select at least 1 file to download.", true);
                                                                    return;
                                                                }
                                                            }
                                                            if let Some((id, _, _, set)) = this.file_picker_modal.take() {
                                                                let chosen: Vec<usize> = set.into_iter().collect();
                                                                let eng_opt = this.engine.lock().ok().and_then(|g| g.clone());
                                                                let toast_slot = this.discover_pending_toast.clone();
                                                                let count = chosen.len();
                                                                if let Some(eng) = eng_opt {
                                                                    this.rt.spawn(async move {
                                                                        let outcome = match eng.set_selected_files(id, chosen).await {
                                                                            Ok(()) => (format!("Downloading {count} selected file(s)"), false),
                                                                            Err(e) => (format!("File selection failed: {e:#}"), true),
                                                                        };
                                                                        if let Ok(mut t) = toast_slot.lock() {
                                                                            t.push_back(outcome);
                                                                        }
                                                                    });
                                                                    this.files_loaded_for = None;
                                                                }
                                                            }
                                                            cx.notify();
                                                        }))
                                                        .child("Download Selected"),
                                                ),
                                        ),
                                ),
                        ),
                )
            })
            .when_some(self.discover_confirm_item.clone(), |d, warn_item| {
                let warn_list = warn_item.warnings.join(" · ");
                let warn_title = warn_item.title.clone();
                let proceed_item = warn_item.clone();
                d.child(
                    div()
                        .id("disc-warn-backdrop")
                        .occlude()
                        .absolute()
                        .inset_0()
                        .bg(rgba(0x00000099))
                        .flex()
                        .items_center()
                        .justify_center()
                        .p_6()
                        .on_scroll(|_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.discover_confirm_item = None;
                            cx.notify();
                        }))
                        .child(
                            div()
                                .id("disc-warn-card")
                                .w_full()
                                .max_w(px(460.))
                                .p_6()
                                .rounded_2xl()
                                .bg(p.card_elevated)
                                .border_1()
                                .border_color(rgb(0xFF9F0A))
                                .shadow_lg()
                                .flex()
                                .flex_col()
                                .gap_3()
                                .on_click(|_, _, cx| cx.stop_propagation())
                                .child(
                                    div()
                                        .flex()
                                        .items_start()
                                        .justify_between()
                                        .gap_3()
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w(px(0.))
                                                .text_base()
                                                .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                                .text_color(rgb(0xFF9F0A))
                                                .child("Pre-Download Check Warning"),
                                        )
                                        .child(
                                            div()
                                                .id("disc-warn-x")
                                                .cursor_pointer()
                                                .flex_shrink_0()
                                                .size(px(28.))
                                                .rounded_full()
                                                .bg(p.fill)
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .text_sm()
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(p.text_secondary)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.discover_confirm_item = None;
                                                    cx.notify();
                                                }))
                                                .child("×"),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(p.text)
                                        .child(warn_title),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_secondary)
                                        .child(warn_list),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .gap_2()
                                        .pt_1()
                                        .child(
                                            div()
                                                .id("disc-warn-cancel")
                                                .flex_1()
                                                .cursor_pointer()
                                                .h(px(38.))
                                                .rounded_xl()
                                                .bg(p.fill)
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(p.text)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.discover_confirm_item = None;
                                                    cx.notify();
                                                }))
                                                .child("Cancel"),
                                        )
                                        .child(
                                            div()
                                                .id("disc-warn-proceed")
                                                .flex_1()
                                                .cursor_pointer()
                                                .h(px(38.))
                                                .rounded_xl()
                                                .bg(rgb(0xFF9F0A))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                                .text_color(rgb(0x000000))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.discover_confirm_item = None;
                                                    this.download_discover_item(proceed_item.clone(), cx);
                                                }))
                                                .child("Download Anyway"),
                                        ),
                                ),
                        ),
                )
            })
            .when_some(self.remove_confirm.clone(), |d, (tid, tname, del_files)| {
                d.child(
                    div()
                        .id("rm-confirm-backdrop")
                        .occlude()
                        .absolute()
                        .inset_0()
                        .bg(rgba(0x00000088))
                        .flex()
                        .items_center()
                        .justify_center()
                        .p_6()
                        .on_scroll(|_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.remove_confirm = None;
                            cx.notify();
                        }))
                        .child(
                            div()
                                .id("rm-confirm-card")
                                .w_full()
                                .max_w(px(440.))
                                .p_6()
                                .rounded_2xl()
                                .bg(p.card_elevated)
                                .border_1()
                                .border_color(if del_files { p.accent } else { p.hairline })
                                .shadow_lg()
                                .flex()
                                .flex_col()
                                .gap_3()
                                .on_click(|_, _, cx| cx.stop_propagation())
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_3()
                                        .child(
                                            div()
                                                .text_lg()
                                                .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                                .text_color(if del_files { p.accent } else { p.text })
                                                .child(if del_files {
                                                    "Delete Torrent & Files?"
                                                } else {
                                                    "Remove from App?"
                                                }),
                                        )
                                        .child(
                                            div()
                                                .id("rm-confirm-x")
                                                .cursor_pointer()
                                                .flex_shrink_0()
                                                .size(px(28.))
                                                .rounded_full()
                                                .bg(p.fill)
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .text_sm()
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(p.text_secondary)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.remove_confirm = None;
                                                    sounds::play(SoundKind::Click, this.sound_enabled);
                                                    cx.notify();
                                                }))
                                                .child("×"),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .whitespace_normal()
                                        .text_color(p.text_secondary)
                                        .child(if del_files {
                                            format!(
                                                "WARNING: This permanently deletes \"{tname}\" AND all downloaded source files from your disk. This action cannot be undone."
                                            )
                                        } else {
                                            format!(
                                                "This only removes \"{tname}\" from RawTorrent's list. Your downloaded files will stay safely on disk."
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .gap_2()
                                        .child(
                                            div()
                                                .id("rm-confirm-cancel")
                                                .flex_1()
                                                .cursor_pointer()
                                                .h(px(40.))
                                                .rounded_xl()
                                                .bg(p.fill)
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(p.text)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.remove_confirm = None;
                                                    sounds::play(SoundKind::Click, this.sound_enabled);
                                                    cx.notify();
                                                }))
                                                .child("Cancel"),
                                        )
                                        .child(
                                            div()
                                                .id("rm-confirm-ok")
                                                .flex_1()
                                                .cursor_pointer()
                                                .h(px(40.))
                                                .rounded_xl()
                                                .bg(if del_files { p.accent } else { rgb(0x1C1C1E).into() })
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(rgb(0xFFFFFF))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.remove_confirm = None;
                                                    this.cancel_torrent(tid, del_files);
                                                    cx.notify();
                                                }))
                                                .child(if del_files {
                                                    "Delete Permanently"
                                                } else {
                                                    "Remove Only"
                                                }),
                                        ),
                                ),
                        ),
                )
            })
            .when_some(toast, |d, (msg, is_err, _)| {
                d.child(
                    div()
                        .absolute()
                        .bottom_20()
                        .right_6()
                        .px_4()
                        .py_2()
                        .rounded_full()
                        .bg(if is_err { p.accent } else { rgb(0x1C1C1E).into() })
                        .text_color(rgb(0xFFFFFF))
                        .text_xs()
                        .font_weight(gpui::FontWeight::BOLD)
                        .shadow_lg()
                        .child(msg),
                )
            })
            .into_any_element()
    }
}

fn split_file_path(raw: &str) -> (String, String) {
    let norm = raw.replace('\\', "/");
    if let Some(pos) = norm.rfind('/') {
        let name = norm[pos + 1..].to_string();
        let dir = norm[..pos].to_string();
        (if name.is_empty() { norm } else { name }, dir)
    } else {
        (norm, String::new())
    }
}

fn file_ext_lower(raw: &str) -> String {
    let norm = raw.replace('\\', "/");
    let name = norm.rsplit('/').next().unwrap_or(&norm);
    name.rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .unwrap_or_default()
}

fn file_group_of(raw: &str) -> &'static str {
    match file_ext_lower(raw).as_str() {
        "mp4" | "mkv" | "avi" | "mov" | "webm" | "wmv" | "m4v" => "video",
        "mp3" | "flac" | "wav" | "aac" | "ogg" | "m4a" | "opus" => "audio",
        "pdf" | "epub" | "txt" | "md" | "docx" | "doc" | "mobi" | "djvu" | "nfo" => "docs",
        "gguf" | "safetensors" | "bin" | "pt" | "pth" | "onnx" | "parquet" | "csv" | "jsonl"
        | "json" | "tar" | "gz" | "zip" | "7z" | "iso" => "data",
        _ => "other",
    }
}

fn file_indices_for_group(files: &[TorrentFileEntry], group: &str) -> Vec<usize> {
    files
        .iter()
        .filter(|f| file_group_of(&f.path) == group)
        .map(|f| f.index)
        .collect()
}

fn file_type_badge(raw: &str) -> (&'static str, gpui::Hsla) {
    match file_group_of(raw) {
        "video" => ("VID", rgb(0xFA243C).into()),
        "audio" => ("AUD", rgb(0xFF9F0A).into()),
        "docs" => ("DOC", rgb(0x0A84FF).into()),
        "data" => ("DAT", rgb(0x30D158).into()),
        _ => ("FILE", rgb(0x8E8E93).into()),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--ui-off" || a == "--headless") {
        let muted = args.iter().any(|a| a == "--mute");
        let magnet = args.iter().find(|a| a.starts_with("magnet:?")).cloned();
        headless::run_ui_off_mode(!muted, magnet);
        return;
    }

    let (download_dir, data_dir, log_path) = app_dirs();
    let logs = init_logging(log_path, "GPUI");
    updater::cleanup_stale_update_files();

    application().run(move |cx: &mut App| {
        load_embedded_fonts(cx);
        cx.on_action(|_: &Quit, cx| {
            sounds::stop_narration();
            tracing::info!("Quit action (Cmd+Q / Menu) — terminating process cleanly");
            cx.quit();
            std::process::exit(0);
        });
        cx.bind_keys([
            #[cfg(target_os = "macos")]
            KeyBinding::new("cmd-q", Quit, None),
            #[cfg(not(target_os = "macos"))]
            KeyBinding::new("ctrl-q", Quit, None),
        ]);
        cx.set_menus(vec![Menu {
            name: "RawTorrent".into(),
            items: vec![MenuItem::action("Quit RawTorrent", Quit)],
            disabled: false,
        }]);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                sounds::stop_narration();
                tracing::info!("All windows closed — terminating process cleanly (no background daemons)");
                cx.quit();
                std::process::exit(0);
            }
        })
        .detach();

        let bounds = Bounds::centered(None, size(px(1120.0), px(720.0)), cx);
        let logs_c = logs.clone();
        let dl_c = download_dir.clone();
        let data_c = data_dir.clone();
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(860.0), px(580.0))),
                titlebar: Some(TitlebarOptions {
                    title: Some("RawTorrent".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            move |window, cx| cx.new(|cx| DesktopApp::new(window, cx, logs_c, dl_c, data_c)),
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}

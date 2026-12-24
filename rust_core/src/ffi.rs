//! Stable, minimal C-ABI (`extern "C"`) exports for linking `rawtorrent_core`
//! directly into Android (Kotlin/JNI or Flutter Dart FFI), macOS (Swift/GPUI),
//! and Windows (C#/GPUI) without locking into a single UI framework.
//!
//! All heavy work stays on the internal Tokio multi-thread runtime.
//! Telemetry is polled/streamed as compact snapshots (never per-block callbacks).

use crate::config::{DeviceTier, EngineConfig, SpeedProfile, StorageFlavor};
use crate::engine::{AddTorrentParams, RawTorrentEngine, TorrentSource};
use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::runtime::Runtime;

pub struct RawTorrentHandle {
    rt: Runtime,
    engine: Arc<RawTorrentEngine>,
}

fn to_c_string(s: String) -> *mut c_char {
    CString::new(s).unwrap_or_else(|_| CString::new("{\"error\":\"nul\"}").unwrap()).into_raw()
}

/// Returns the crate version string (caller must NOT free).
#[no_mangle]
pub extern "C" fn rawtorrent_version() -> *const c_char {
    concat!(env!("CARGO_PKG_VERSION"), "\0").as_ptr() as *const c_char
}

/// Create a new engine handle configured for Android/desktop.
/// `download_dir`: POSIX path (on Android pass `getExternalFilesDir("torrents")`).
/// `data_dir`: app-private directory for SQLite DB + DHT persistence.
/// `profile`: 0=Eco, 1=Balanced, 2=HighSpeed, 3=MaxTurbo.
/// `tier`: 0=LowMobile, 1=MidMobile, 2=FlagshipMobile, 3=Desktop.
/// `foss_direct_posix`: 0=PlayStorePosixThenExport, 1=FossDirectPosix.
#[no_mangle]
pub unsafe extern "C" fn rawtorrent_engine_create(
    download_dir: *const c_char,
    data_dir: *const c_char,
    listen_port: u16,
    profile: u8,
    tier: u8,
    foss_direct_posix: u8,
) -> *mut RawTorrentHandle {
    if download_dir.is_null() || data_dir.is_null() {
        return std::ptr::null_mut();
    }

    let Ok(dl_str) = CStr::from_ptr(download_dir).to_str() else {
        return std::ptr::null_mut();
    };
    let Ok(data_str) = CStr::from_ptr(data_dir).to_str() else {
        return std::ptr::null_mut();
    };

    let speed_profile = match profile {
        0 => SpeedProfile::Eco,
        1 => SpeedProfile::Balanced,
        2 => SpeedProfile::HighSpeed,
        _ => SpeedProfile::MaxTurbo,
    };
    let device_tier = match tier {
        0 => DeviceTier::LowMobile,
        1 => DeviceTier::MidMobile,
        2 => DeviceTier::FlagshipMobile,
        _ => DeviceTier::Desktop,
    };
    let storage_flavor = if foss_direct_posix != 0 {
        StorageFlavor::FossDirectPosix
    } else {
        StorageFlavor::PlayStorePosixThenExport
    };

    let mut cfg = EngineConfig::desktop_default(PathBuf::from(dl_str), PathBuf::from(data_str));
    cfg.listen_port = listen_port;
    cfg.profile = speed_profile;
    cfg.device_tier = device_tier;
    cfg.storage_flavor = storage_flavor;

    let Ok(rt) = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .worker_threads(device_tier.disk_io_threads().max(2))
        .build()
    else {
        return std::ptr::null_mut();
    };

    match rt.block_on(RawTorrentEngine::new(cfg)) {
        Ok(engine) => Box::into_raw(Box::new(RawTorrentHandle {
            rt,
            engine: Arc::new(engine),
        })),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Add a magnet URI. Returns torrent ID (>=0) or -1 on error.
#[no_mangle]
pub unsafe extern "C" fn rawtorrent_add_magnet(
    handle: *mut RawTorrentHandle,
    magnet_uri: *const c_char,
) -> i64 {
    if handle.is_null() || magnet_uri.is_null() {
        return -1;
    }
    let h = &*handle;
    let Ok(uri) = CStr::from_ptr(magnet_uri).to_str() else {
        return -1;
    };

    match h.rt.block_on(h.engine.add_torrent(AddTorrentParams {
        source: TorrentSource::Magnet(uri.to_string()),
        selected_files: None,
        overwrite: true,
        label: None,
    })) {
        Ok(t) => t.id() as i64,
        Err(_) => -1,
    }
}

/// Add a `.torrent` file from raw bytes. Returns torrent ID (>=0) or -1 on error.
#[no_mangle]
pub unsafe extern "C" fn rawtorrent_add_torrent_bytes(
    handle: *mut RawTorrentHandle,
    bytes: *const u8,
    len: usize,
) -> i64 {
    if handle.is_null() || bytes.is_null() || len == 0 {
        return -1;
    }
    let h = &*handle;
    let data = std::slice::from_raw_parts(bytes, len).to_vec();

    match h.rt.block_on(h.engine.add_torrent(AddTorrentParams {
        source: TorrentSource::TorrentFileBytes(data),
        selected_files: None,
        overwrite: true,
        label: None,
    })) {
        Ok(t) => t.id() as i64,
        Err(_) => -1,
    }
}

/// Pause a torrent. Returns 0 on success, -1 on error.
#[no_mangle]
pub unsafe extern "C" fn rawtorrent_pause(handle: *mut RawTorrentHandle, torrent_id: usize) -> i32 {
    if handle.is_null() {
        return -1;
    }
    let h = &*handle;
    if h.rt.block_on(h.engine.pause(torrent_id)).is_ok() { 0 } else { -1 }
}

/// Resume a torrent. Returns 0 on success, -1 on error.
#[no_mangle]
pub unsafe extern "C" fn rawtorrent_unpause(handle: *mut RawTorrentHandle, torrent_id: usize) -> i32 {
    if handle.is_null() {
        return -1;
    }
    let h = &*handle;
    if h.rt.block_on(h.engine.unpause(torrent_id)).is_ok() { 0 } else { -1 }
}

/// Remove a torrent (optionally deleting files). Returns 0 on success, -1 on error.
#[no_mangle]
pub unsafe extern "C" fn rawtorrent_remove(
    handle: *mut RawTorrentHandle,
    torrent_id: usize,
    delete_files: u8,
) -> i32 {
    if handle.is_null() {
        return -1;
    }
    let h = &*handle;
    if h.rt.block_on(h.engine.remove(torrent_id, delete_files != 0)).is_ok() {
        0
    } else {
        -1
    }
}

/// Return a compact JSON snapshot for UI polling at 2-4 Hz.
/// Caller must free the returned string with `rawtorrent_string_free`.
#[no_mangle]
pub unsafe extern "C" fn rawtorrent_snapshot_json(handle: *mut RawTorrentHandle) -> *mut c_char {
    if handle.is_null() {
        return to_c_string("{\"error\":\"null handle\"}".to_string());
    }
    let h = &*handle;
    let snap = h.engine.snapshot();
    to_c_string(serde_json::to_string(&snap).unwrap_or_else(|_| "{}".to_string()))
}

/// Free a string returned by `rawtorrent_snapshot_json`.
#[no_mangle]
pub unsafe extern "C" fn rawtorrent_string_free(ptr: *mut c_char) {
    if !ptr.is_null() {
        drop(CString::from_raw(ptr));
    }
}

/// Destroy an engine handle and stop its Tokio runtime cleanly.
#[no_mangle]
pub unsafe extern "C" fn rawtorrent_engine_destroy(handle: *mut RawTorrentHandle) {
    if !handle.is_null() {
        drop(Box::from_raw(handle));
    }
}

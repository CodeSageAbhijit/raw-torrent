//! Direct JNI bridge for `com.rawtorrent.app.NativeEngine` on Android.
//!
//! Uses `jni 0.22` (`EnvUnowned::with_env`) so panics are safely caught and
//! never unwind into the Android JVM. Also initializes `rustls-platform-verifier`
//! with the Android `Context` so HTTPS trackers validate against system CAs.

use crate::config::{
    DeviceTier, EngineConfig, NetworkContext, NetworkKind, SpeedProfile, StorageFlavor,
    ThermalLevel,
};
use crate::engine::{AddTorrentParams, RawTorrentEngine, TorrentSource};
use jni::errors::LogErrorAndDefault;
use jni::objects::{JByteArray, JClass, JObject, JString};
use jni::sys::{jboolean, jint, jlong, jstring, JNI_FALSE, JNI_TRUE};
use jni::EnvUnowned;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use tokio::runtime::Runtime;

struct AndroidEngineState {
    rt: Runtime,
    engine: Arc<RawTorrentEngine>,
}

static ENGINE: OnceLock<Mutex<Option<AndroidEngineState>>> = OnceLock::new();
static LAST_ERROR: OnceLock<Mutex<String>> = OnceLock::new();

fn engine_slot() -> &'static Mutex<Option<AndroidEngineState>> {
    ENGINE.get_or_init(|| Mutex::new(None))
}

fn set_last_error(msg: String) {
    let slot = LAST_ERROR.get_or_init(|| Mutex::new(String::new()));
    if let Ok(mut g) = slot.lock() {
        *g = msg;
    }
}

#[no_mangle]
pub extern "system" fn Java_com_rawtorrent_app_NativeEngine_nativeLastError<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
) -> jstring {
    env.with_env(|env| -> jni::errors::Result<jstring> {
        let msg = LAST_ERROR
            .get()
            .and_then(|m| m.lock().ok())
            .map(|s| s.clone())
            .unwrap_or_default();
        Ok(env.new_string(msg)?.into_raw())
    })
    .resolve::<LogErrorAndDefault>()
}

#[no_mangle]
pub extern "system" fn Java_com_rawtorrent_app_NativeEngine_nativeVersion<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
) -> jstring {
    let out = env
        .with_env(|env| -> jni::errors::Result<jstring> {
            Ok(env.new_string(env!("CARGO_PKG_VERSION"))?.into_raw())
        })
        .resolve::<LogErrorAndDefault>();
    out
}

#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_com_rawtorrent_app_NativeEngine_nativeInit<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    context: JObject<'local>,
    download_dir: JString<'local>,
    data_dir: JString<'local>,
    listen_port: jint,
    profile: jint,
    tier: jint,
    foss_direct_posix: jboolean,
) -> jboolean {
    let ok = env
        .with_env(|env| -> jni::errors::Result<bool> {
            // Initialize Android system CA verifier for HTTPS trackers (best-effort once).
            let _ = rustls_platform_verifier::android::init_with_env(env, context);

            let dl_path: String = download_dir.try_to_string(env)?;
            let data_path: String = data_dir.try_to_string(env)?;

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
            let storage_flavor = if foss_direct_posix {
                StorageFlavor::FossDirectPosix
            } else {
                StorageFlavor::PlayStorePosixThenExport
            };

            let mut slot = engine_slot().lock().expect("engine mutex poisoned");
            if slot.is_some() {
                return Ok(true);
            }

            let mut cfg = EngineConfig::android_default(
                PathBuf::from(dl_path),
                None,
                PathBuf::from(data_path).join("rawtorrent.db"),
            );
            cfg.listen_port = listen_port.clamp(0, 65535) as u16;
            cfg.profile = speed_profile;
            cfg.device_tier = device_tier;
            cfg.storage_flavor = storage_flavor;

            let rt = match tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .worker_threads(device_tier.disk_io_threads().max(2))
                .build()
            {
                Ok(rt) => rt,
                Err(e) => {
                    set_last_error(format!("tokio runtime error: {e:#}"));
                    return Ok(false);
                }
            };

            match rt.block_on(RawTorrentEngine::new(cfg)) {
                Ok(engine) => {
                    set_last_error(String::new());
                    *slot = Some(AndroidEngineState {
                        rt,
                        engine: Arc::new(engine),
                    });
                    Ok(true)
                }
                Err(e) => {
                    set_last_error(format!("engine init error: {e:#}"));
                    Ok(false)
                }
            }
        })
        .resolve::<LogErrorAndDefault>();

    if ok {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

#[no_mangle]
pub extern "system" fn Java_com_rawtorrent_app_NativeEngine_nativeAddMagnet<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    magnet_uri: JString<'local>,
) -> jlong {
    let id = env
        .with_env(|env| -> jni::errors::Result<i64> {
            let uri: String = magnet_uri.try_to_string(env)?;
            let slot = engine_slot().lock().expect("engine mutex poisoned");
            let Some(state) = slot.as_ref() else {
                return Ok(-1);
            };
            let res = state.rt.block_on(state.engine.add_torrent(AddTorrentParams {
                source: TorrentSource::Magnet(uri),
                selected_files: None,
                overwrite: true,
                label: None,
            }));
            match res {
                Ok(h) => {
                    set_last_error(String::new());
                    Ok(h.id() as i64)
                }
                Err(e) => {
                    let msg = format!("Add magnet failed: {e:#}");
                    state.engine.push_event("ERROR", "TORRENT", msg.clone());
                    set_last_error(msg);
                    Ok(-1)
                }
            }
        })
        .resolve::<LogErrorAndDefault>();
    id
}

#[no_mangle]
pub extern "system" fn Java_com_rawtorrent_app_NativeEngine_nativeAddTorrentBytes<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    bytes: JByteArray<'local>,
) -> jlong {
    let id = env
        .with_env(|env| -> jni::errors::Result<i64> {
            let data = env.convert_byte_array(&bytes)?;
            let slot = engine_slot().lock().expect("engine mutex poisoned");
            let Some(state) = slot.as_ref() else {
                return Ok(-1);
            };
            let res = state.rt.block_on(state.engine.add_torrent(AddTorrentParams {
                source: TorrentSource::TorrentFileBytes(data),
                selected_files: None,
                overwrite: true,
                label: None,
            }));
            match res {
                Ok(h) => {
                    set_last_error(String::new());
                    Ok(h.id() as i64)
                }
                Err(e) => {
                    let msg = format!("Add .torrent failed: {e:#}");
                    state.engine.push_event("ERROR", "TORRENT", msg.clone());
                    set_last_error(msg);
                    Ok(-1)
                }
            }
        })
        .resolve::<LogErrorAndDefault>();
    id
}

#[no_mangle]
pub extern "system" fn Java_com_rawtorrent_app_NativeEngine_nativePause<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    torrent_id: jlong,
) -> jboolean {
    let slot = engine_slot().lock().expect("engine mutex poisoned");
    let Some(state) = slot.as_ref() else {
        return JNI_FALSE;
    };
    match state.rt.block_on(state.engine.pause(torrent_id as usize)) {
        Ok(()) => JNI_TRUE,
        Err(e) => {
            let msg = format!("Pause failed: {e:#}");
            state.engine.push_event("ERROR", "PAUSE", msg.clone());
            set_last_error(msg);
            JNI_FALSE
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_rawtorrent_app_NativeEngine_nativeUnpause<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    torrent_id: jlong,
) -> jboolean {
    let slot = engine_slot().lock().expect("engine mutex poisoned");
    let Some(state) = slot.as_ref() else {
        set_last_error("Engine not initialized".into());
        return JNI_FALSE;
    };
    match state.rt.block_on(state.engine.unpause(torrent_id as usize)) {
        Ok(()) => JNI_TRUE,
        Err(e) => {
            let msg = format!("Resume failed: {e:#}");
            state.engine.push_event("ERROR", "RESUME", msg.clone());
            set_last_error(msg);
            JNI_FALSE
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_rawtorrent_app_NativeEngine_nativePauseAll<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
) -> jint {
    let slot = engine_slot().lock().expect("engine mutex poisoned");
    let Some(state) = slot.as_ref() else {
        return 0;
    };
    state.rt.block_on(state.engine.pause_all()).unwrap_or(0) as jint
}

#[no_mangle]
pub extern "system" fn Java_com_rawtorrent_app_NativeEngine_nativeUnpauseAll<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
) -> jint {
    let slot = engine_slot().lock().expect("engine mutex poisoned");
    let Some(state) = slot.as_ref() else {
        return 0;
    };
    state.rt.block_on(state.engine.unpause_all()).unwrap_or(0) as jint
}

#[no_mangle]
pub extern "system" fn Java_com_rawtorrent_app_NativeEngine_nativeRemove<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    torrent_id: jlong,
    delete_files: jboolean,
) -> jboolean {
    let slot = engine_slot().lock().expect("engine mutex poisoned");
    let Some(state) = slot.as_ref() else {
        set_last_error("Engine not initialized".into());
        return JNI_FALSE;
    };
    match state
        .rt
        .block_on(state.engine.remove(torrent_id as usize, delete_files))
    {
        Ok(()) => JNI_TRUE,
        Err(e) => {
            let msg = format!("Remove failed: {e:#}");
            state.engine.push_event("ERROR", "REMOVE", msg.clone());
            set_last_error(msg);
            JNI_FALSE
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_rawtorrent_app_NativeEngine_nativeUpdateNetwork<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    kind: jint,
    thermal: jint,
    is_foreground: jboolean,
    is_charging: jboolean,
    is_cgnat: jboolean,
) {
    let slot = engine_slot().lock().expect("engine mutex poisoned");
    let Some(state) = slot.as_ref() else {
        return;
    };
    state.engine.update_network_context(NetworkContext {
        kind: match kind {
            0 => NetworkKind::WifiUnmetered,
            1 => NetworkKind::Ethernet,
            2 => NetworkKind::CellularMetered,
            3 => NetworkKind::Offline,
            _ => NetworkKind::Unknown,
        },
        thermal: match thermal {
            0 => ThermalLevel::Nominal,
            1 => ThermalLevel::Fair,
            2 => ThermalLevel::Serious,
            _ => ThermalLevel::Critical,
        },
        is_foreground,
        is_charging,
        is_cgnat,
    });
}

#[no_mangle]
pub extern "system" fn Java_com_rawtorrent_app_NativeEngine_nativeSnapshotJson<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
) -> jstring {
    env.with_env(|env| -> jni::errors::Result<jstring> {
        let json = {
            let slot = engine_slot().lock().expect("engine mutex poisoned");
            match slot.as_ref() {
                Some(state) => serde_json::to_string(&state.engine.snapshot())
                    .unwrap_or_else(|_| "{\"sessions\":[]}".to_string()),
                None => "{\"sessions\":[]}".to_string(),
            }
        };
        Ok(env.new_string(json)?.into_raw())
    })
    .resolve::<LogErrorAndDefault>()
}

#[no_mangle]
pub extern "system" fn Java_com_rawtorrent_app_NativeEngine_nativePeersJson<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    torrent_id: jlong,
) -> jstring {
    env.with_env(|env| -> jni::errors::Result<jstring> {
        let json = {
            let slot = engine_slot().lock().expect("engine mutex poisoned");
            match slot.as_ref() {
                Some(state) => {
                    serde_json::to_string(&state.engine.peers_detail(torrent_id as usize))
                        .unwrap_or_else(|_| "[]".to_string())
                }
                None => "[]".to_string(),
            }
        };
        Ok(env.new_string(json)?.into_raw())
    })
    .resolve::<LogErrorAndDefault>()
}

#[no_mangle]
pub extern "system" fn Java_com_rawtorrent_app_NativeEngine_nativePeersJsonAll<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    torrent_id: jlong,
    include_all: jboolean,
) -> jstring {
    env.with_env(|env| -> jni::errors::Result<jstring> {
        let json = {
            let slot = engine_slot().lock().expect("engine mutex poisoned");
            match slot.as_ref() {
                Some(state) => serde_json::to_string(
                    &state
                        .engine
                        .peers_detail_filtered(torrent_id as usize, include_all),
                )
                .unwrap_or_else(|_| "[]".to_string()),
                None => "[]".to_string(),
            }
        };
        Ok(env.new_string(json)?.into_raw())
    })
    .resolve::<LogErrorAndDefault>()
}

/// Binary layout (LE): [total_pieces u32][piece_len u32][have_len u32][inflight_len u32][have_bytes...][inflight u32...]
#[no_mangle]
pub extern "system" fn Java_com_rawtorrent_app_NativeEngine_nativePieceMapBytes<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    torrent_id: jlong,
) -> jni::sys::jbyteArray {
    env.with_env(|env| -> jni::errors::Result<jni::sys::jbyteArray> {
        let bytes = {
            let slot = engine_slot().lock().expect("engine mutex poisoned");
            slot.as_ref()
                .and_then(|s| s.engine.piece_map_snapshot(torrent_id as usize))
                .map(|m| {
                    let mut buf = Vec::with_capacity(16 + m.bytes.len() + m.inflight.len() * 4);
                    buf.extend_from_slice(&m.total_pieces.to_le_bytes());
                    buf.extend_from_slice(&m.piece_length.to_le_bytes());
                    buf.extend_from_slice(&(m.bytes.len() as u32).to_le_bytes());
                    buf.extend_from_slice(&(m.inflight.len() as u32).to_le_bytes());
                    buf.extend_from_slice(&m.bytes);
                    for idx in &m.inflight {
                        buf.extend_from_slice(&idx.to_le_bytes());
                    }
                    buf
                })
                .unwrap_or_default()
        };
        Ok(env.byte_array_from_slice(&bytes)?.into_raw())
    })
    .resolve::<LogErrorAndDefault>()
}

#[no_mangle]
pub extern "system" fn Java_com_rawtorrent_app_NativeEngine_nativeEventsJson<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    since_seq: jlong,
) -> jstring {
    env.with_env(|env| -> jni::errors::Result<jstring> {
        let json = {
            let slot = engine_slot().lock().expect("engine mutex poisoned");
            match slot.as_ref() {
                Some(state) => serde_json::to_string(&state.engine.recent_events(since_seq.max(0) as u64))
                    .unwrap_or_else(|_| "[]".to_string()),
                None => "[]".to_string(),
            }
        };
        Ok(env.new_string(json)?.into_raw())
    })
    .resolve::<LogErrorAndDefault>()
}

#[no_mangle]
pub extern "system" fn Java_com_rawtorrent_app_NativeEngine_nativeFilesJson<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    torrent_id: jlong,
) -> jstring {
    env.with_env(|env| -> jni::errors::Result<jstring> {
        let json = {
            let slot = engine_slot().lock().expect("engine mutex poisoned");
            match slot.as_ref() {
                Some(state) => state
                    .engine
                    .list_files(torrent_id as usize)
                    .ok()
                    .and_then(|files| serde_json::to_string(&files).ok())
                    .unwrap_or_else(|| "[]".to_string()),
                None => "[]".to_string(),
            }
        };
        Ok(env.new_string(json)?.into_raw())
    })
    .resolve::<LogErrorAndDefault>()
}

#[no_mangle]
pub extern "system" fn Java_com_rawtorrent_app_NativeEngine_nativeSetSelectedFiles<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    torrent_id: jlong,
    indices_json: JString<'local>,
) -> jboolean {
    let raw = match env
        .with_env(|env| -> jni::errors::Result<String> { Ok(indices_json.try_to_string(env)?) })
        .resolve::<LogErrorAndDefault>()
    {
        s => s,
    };
    let parsed: Vec<usize> = match serde_json::from_str(&raw) {
        Ok(v) => v,
        Err(e) => {
            set_last_error(format!("Invalid file indices JSON: {e}"));
            return JNI_FALSE;
        }
    };
    let slot = engine_slot().lock().expect("engine mutex poisoned");
    let Some(state) = slot.as_ref() else {
        set_last_error("Engine not initialized".into());
        return JNI_FALSE;
    };
    match state
        .rt
        .block_on(state.engine.set_selected_files(torrent_id as usize, parsed))
    {
        Ok(()) => JNI_TRUE,
        Err(e) => {
            let msg = format!("Update selected files failed: {e:#}");
            state.engine.push_event("ERROR", "FILES", msg.clone());
            set_last_error(msg);
            JNI_FALSE
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_rawtorrent_app_NativeEngine_nativeLimitsJson<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
) -> jstring {
    env.with_env(|env| -> jni::errors::Result<jstring> {
        let json = {
            let slot = engine_slot().lock().expect("engine mutex poisoned");
            match slot.as_ref() {
                Some(state) => serde_json::to_string(&state.engine.effective_limits())
                    .unwrap_or_else(|_| "{}".to_string()),
                None => "{}".to_string(),
            }
        };
        Ok(env.new_string(json)?.into_raw())
    })
    .resolve::<LogErrorAndDefault>()
}

#[no_mangle]
pub extern "system" fn Java_com_rawtorrent_app_NativeEngine_nativeSetCustomLimits<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    dl_limit_bps: jlong,
    ul_limit_bps: jlong,
    max_peers: jint,
    max_pipeline_blocks: jint,
) {
    let slot = engine_slot().lock().expect("engine mutex poisoned");
    let Some(state) = slot.as_ref() else {
        return;
    };
    state.engine.set_custom_limits(
        dl_limit_bps.max(0) as u64,
        ul_limit_bps.max(0) as u64,
        max_peers.max(8) as usize,
        max_pipeline_blocks.max(8) as u32,
    );
}

#[no_mangle]
pub extern "system" fn Java_com_rawtorrent_app_NativeEngine_nativeBitfieldBytes<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    torrent_id: jlong,
) -> jni::sys::jbyteArray {
    env.with_env(|env| -> jni::errors::Result<jni::sys::jbyteArray> {
        let bytes = {
            let slot = engine_slot().lock().expect("engine mutex poisoned");
            slot.as_ref()
                .and_then(|s| s.engine.piece_bitfield(torrent_id as usize))
                .map(|b| {
                    // Header: 4 bytes LE total_pieces followed by packed bitfield bytes.
                    let mut buf = Vec::with_capacity(4 + b.bytes.len());
                    buf.extend_from_slice(&b.total_pieces.to_le_bytes());
                    buf.extend_from_slice(&b.bytes);
                    buf
                })
                .unwrap_or_default()
        };
        Ok(env.byte_array_from_slice(&bytes)?.into_raw())
    })
    .resolve::<LogErrorAndDefault>()
}

#[no_mangle]
pub extern "system" fn Java_com_rawtorrent_app_NativeEngine_nativeSetProfile<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    profile: jint,
) {
    let slot = engine_slot().lock().expect("engine mutex poisoned");
    let Some(state) = slot.as_ref() else {
        return;
    };
    let p = match profile {
        0 => SpeedProfile::Eco,
        1 => SpeedProfile::Balanced,
        2 => SpeedProfile::HighSpeed,
        _ => SpeedProfile::MaxTurbo,
    };
    state.engine.set_speed_profile(p);
}

#[no_mangle]
pub extern "system" fn Java_com_rawtorrent_app_NativeEngine_nativeShutdown<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
) {
    let mut slot = engine_slot().lock().expect("engine mutex poisoned");
    *slot = None;
}

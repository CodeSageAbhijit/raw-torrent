//! UI-agnostic high-speed BitTorrent engine core for RawTorrent.
//!
//! Designed to run identically behind:
//! - Android (Flutter FRB v2 or native Kotlin Compose via UniFFI/C-FFI)
//! - macOS & Windows (Flutter or GPUI)
//! - Headless CLI benchmark runner (`rawtorrent-bench`)
//!
//! Also reserves clean byte-range streaming hooks (`streaming`) for future
//! Stremio-style media playback without coupling to any UI or media player.

pub mod config;
pub mod engine;
pub mod ffi;
#[cfg(target_os = "android")]
pub mod jni_bridge;
pub mod persistence;
pub mod scheduler;
pub mod storage;
pub mod streaming;
pub mod trackers;

pub use config::{
    DeviceTier, EngineConfig, NetworkContext, NetworkKind, RuntimeLimits, SpeedProfile,
    StorageFlavor, ThermalLevel, TransportPreference,
};
pub use engine::{
    AddTorrentParams, BitfieldSnapshot, EngineEvent, EngineSnapshot, PeerCounts, PeerDetail,
    PieceMapSnapshot, RawTorrentEngine, SessionSummary, TorrentFileEntry, TorrentSource,
};
pub use persistence::{PersistenceStore, StoredSessionRecord, TrackerHealth};
pub use scheduler::{
    AdaptiveScheduler, HedgedRequest, PeerMetrics, PeerPipelineState, PipelineConfig,
    UploadQueueAllocation,
};
pub use storage::{ExportState, StorageManager};
pub use streaming::{LoopbackStreamEndpoint, StreamConfig, StreamWindow};
pub use trackers::{curated_default_trackers, dedupe_and_normalize_trackers, rank_trackers};

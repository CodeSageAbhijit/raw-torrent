use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// User-facing speed profile. Unlike the legacy Electron backend, NO hidden
/// `DISK_SAFETY_GUARD` silently overrides these limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpeedProfile {
    /// Battery & data-saver mode (cellular, background, or hot device).
    Eco,
    /// Healthy everyday mobile speed with good network friendliness.
    Balanced,
    /// Aggressive Wi-Fi / desktop throughput without full Turbo log suppression.
    HighSpeed,
    /// Maximum raw throughput: large BDP pipelines, TCP preferred, verbose logs paused.
    MaxTurbo,
}

impl Default for SpeedProfile {
    fn default() -> Self {
        Self::HighSpeed
    }
}

/// Hardware tier used to size bounded RAM caches & pipeline caps safely.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceTier {
    /// <= 4 GB RAM Android phones.
    LowMobile,
    /// 6-8 GB RAM Android phones.
    MidMobile,
    /// 12+ GB RAM flagship phones / tablets.
    FlagshipMobile,
    /// macOS / Windows desktops & workstations.
    Desktop,
}

impl DeviceTier {
    pub fn default_cache_bytes(self) -> usize {
        match self {
            Self::LowMobile => 16 * 1024 * 1024,
            Self::MidMobile => 32 * 1024 * 1024,
            Self::FlagshipMobile => 64 * 1024 * 1024,
            Self::Desktop => 256 * 1024 * 1024,
        }
    }

    pub fn max_peers_cap(self) -> usize {
        match self {
            Self::LowMobile => 64,
            Self::MidMobile => 128,
            Self::FlagshipMobile => 200,
            Self::Desktop => 300,
        }
    }

    pub fn max_pipeline_blocks(self) -> u32 {
        match self {
            Self::LowMobile => 64,
            Self::MidMobile => 128,
            Self::FlagshipMobile => 192,
            Self::Desktop => 256,
        }
    }

    pub fn hash_worker_threads(self) -> usize {
        match self {
            Self::LowMobile => 1,
            Self::MidMobile => 2,
            Self::FlagshipMobile => 3,
            Self::Desktop => 4,
        }
    }

    pub fn disk_io_threads(self) -> usize {
        match self {
            Self::LowMobile => 1,
            Self::MidMobile => 2,
            Self::FlagshipMobile => 2,
            Self::Desktop => 4,
        }
    }
}

/// Distribution storage mode distinguishing Play Store vs unrestricted open-source APK.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StorageFlavor {
    /// Download inside app-specific POSIX dir (`getExternalFilesDir`) to bypass FUSE,
    /// then export sequentially to public `Downloads/` via `MediaStore` on completion.
    PlayStorePosixThenExport,
    /// Direct POSIX writes into user-selected folders (e.g., open-source APK with
    /// `MANAGE_EXTERNAL_STORAGE` or macOS/Windows desktop native folders).
    FossDirectPosix,
}

impl Default for StorageFlavor {
    fn default() -> Self {
        Self::PlayStorePosixThenExport
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NetworkKind {
    WifiUnmetered,
    Ethernet,
    CellularMetered,
    Offline,
    Unknown,
}

impl Default for NetworkKind {
    fn default() -> Self {
        Self::WifiUnmetered
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThermalLevel {
    Nominal,
    Fair,
    Serious,
    Critical,
}

impl Default for ThermalLevel {
    fn default() -> Self {
        Self::Nominal
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransportPreference {
    /// Prefer TCP for raw sustained throughput (uTP still used as NAT fallback).
    PreferTcp,
    /// Allow uTP LEDBAT fairness so interactive browsing/gaming stays snappy.
    BalancedTcpAndUtp,
    /// Force TCP only (debugging / dedicated wired links).
    TcpOnly,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkContext {
    pub kind: NetworkKind,
    pub thermal: ThermalLevel,
    pub is_foreground: bool,
    pub is_charging: bool,
    /// If true, UPnP / NAT-PMP are skipped (carriers use CGNAT on mobile data).
    pub is_cgnat: bool,
}

impl Default for NetworkContext {
    fn default() -> Self {
        Self {
            kind: NetworkKind::WifiUnmetered,
            thermal: ThermalLevel::Nominal,
            is_foreground: true,
            is_charging: false,
            is_cgnat: false,
        }
    }
}

/// Effective live engine parameters computed from profile + device tier + network/thermal state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeLimits {
    /// 0 means truly unlimited (never silently clamped to 4-6 MB/s!).
    pub download_limit_bps: u64,
    /// 0 means unlimited; on public swarms we recommend ~70-80% of uplink instead of 1 B/s.
    pub upload_limit_bps: u64,
    pub max_peers_per_torrent: usize,
    pub min_pipeline_blocks: u32,
    pub initial_pipeline_blocks: u32,
    pub max_pipeline_blocks: u32,
    pub request_timeout_ms: u64,
    pub transport: TransportPreference,
    pub enable_dht: bool,
    pub enable_pex: bool,
    pub enable_lsd: bool,
    pub enable_upnp: bool,
    pub enable_webseeds: bool,
    pub suppress_verbose_telemetry: bool,
    pub hash_threads: usize,
}

impl RuntimeLimits {
    pub fn compute(profile: SpeedProfile, tier: DeviceTier, net: &NetworkContext) -> Self {
        let mut max_peers = match profile {
            SpeedProfile::Eco => (tier.max_peers_cap() / 2).max(24),
            SpeedProfile::Balanced => ((tier.max_peers_cap() * 3) / 4).max(48),
            SpeedProfile::HighSpeed => tier.max_peers_cap(),
            SpeedProfile::MaxTurbo => tier.max_peers_cap(),
        };

        let (min_pipe, init_pipe, mut max_pipe) = match profile {
            SpeedProfile::Eco => (8, 12, tier.max_pipeline_blocks().min(48)),
            SpeedProfile::Balanced => (12, 16, tier.max_pipeline_blocks().min(96)),
            SpeedProfile::HighSpeed => (16, 24, tier.max_pipeline_blocks().min(192)),
            SpeedProfile::MaxTurbo => (16, 32, tier.max_pipeline_blocks()),
        };

        let mut hash_threads = tier.hash_worker_threads();

        // Thermal protection ladder — gently backs off before OS forces severe throttling.
        match net.thermal {
            ThermalLevel::Nominal => {}
            ThermalLevel::Fair => {
                hash_threads = hash_threads.saturating_sub(1).max(1);
            }
            ThermalLevel::Serious => {
                hash_threads = 1;
                max_peers = (max_peers / 2).max(24);
                max_pipe = (max_pipe / 2).max(min_pipe);
            }
            ThermalLevel::Critical => {
                hash_threads = 1;
                max_peers = 24;
                max_pipe = min_pipe.max(16);
            }
        }

        // Healthy default upload limit on metered cellular prevents uplink ACK starvation
        // without choking tit-for-tat down to 1 byte/sec.
        let upload_limit_bps = match (profile, net.kind) {
            (_, NetworkKind::CellularMetered) => 512 * 1024, // 512 KiB/s reciprocity floor on cellular
            (SpeedProfile::Eco, _) => 256 * 1024,
            _ => 0, // Unlimited on unmetered Wi-Fi / desktop unless user specifies a cap
        };

        let enable_upnp = !net.is_cgnat
            && matches!(net.kind, NetworkKind::WifiUnmetered | NetworkKind::Ethernet);

        let transport = match profile {
            SpeedProfile::MaxTurbo | SpeedProfile::HighSpeed => TransportPreference::PreferTcp,
            SpeedProfile::Balanced | SpeedProfile::Eco => TransportPreference::BalancedTcpAndUtp,
        };

        Self {
            download_limit_bps: 0, // Unlimited by default!
            upload_limit_bps,
            max_peers_per_torrent: max_peers,
            min_pipeline_blocks: min_pipe,
            initial_pipeline_blocks: init_pipe.min(max_pipe),
            max_pipeline_blocks: max_pipe,
            request_timeout_ms: match profile {
                SpeedProfile::MaxTurbo => 10_000,
                SpeedProfile::HighSpeed => 12_000,
                SpeedProfile::Balanced => 15_000,
                SpeedProfile::Eco => 20_000,
            },
            transport,
            enable_dht: true,
            enable_pex: true,
            enable_lsd: matches!(net.kind, NetworkKind::WifiUnmetered | NetworkKind::Ethernet),
            enable_upnp,
            enable_webseeds: true,
            suppress_verbose_telemetry: matches!(profile, SpeedProfile::MaxTurbo),
            hash_threads,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineConfig {
    /// Primary POSIX download folder. On Android, use `getExternalFilesDir("torrents")`.
    pub download_dir: PathBuf,
    /// Optional public export destination (e.g., `Downloads/RawTorrent` on Android).
    pub export_dir: Option<PathBuf>,
    /// SQLite database path for sessions, DHT bootstrap nodes, tracker scores, and settings.
    pub db_path: PathBuf,
    pub listen_port: u16,
    pub profile: SpeedProfile,
    pub device_tier: DeviceTier,
    pub storage_flavor: StorageFlavor,
    pub enable_fastresume: bool,
    pub enable_dht_persistence: bool,
    pub extra_trackers: Vec<String>,
    /// Optional loopback HTTP port for future Stremio-style byte-range streaming.
    pub streaming_http_port: Option<u16>,
    /// Optional user overrides (0 = unlimited).
    pub user_download_limit_bps: Option<u64>,
    pub user_upload_limit_bps: Option<u64>,
    /// Optional explicit peer-cap / pipeline overrides (for tuning & benchmarks).
    pub peer_limit_override: Option<usize>,
    pub max_request_window_override: Option<u32>,
    pub force_tcp_only: bool,
}

impl EngineConfig {
    pub fn desktop_default(download_dir: PathBuf, data_dir: PathBuf) -> Self {
        Self {
            download_dir,
            export_dir: None,
            db_path: data_dir.join("rawtorrent.db"),
            listen_port: 6881,
            profile: SpeedProfile::MaxTurbo,
            device_tier: DeviceTier::Desktop,
            storage_flavor: StorageFlavor::FossDirectPosix,
            enable_fastresume: true,
            enable_dht_persistence: true,
            extra_trackers: Vec::new(),
            streaming_http_port: None,
            user_download_limit_bps: None,
            user_upload_limit_bps: None,
            peer_limit_override: None,
            max_request_window_override: None,
            force_tcp_only: false,
        }
    }

    pub fn android_default(private_posix_dir: PathBuf, public_export_dir: Option<PathBuf>, db_path: PathBuf) -> Self {
        Self {
            download_dir: private_posix_dir,
            export_dir: public_export_dir,
            db_path,
            listen_port: 6881,
            profile: SpeedProfile::HighSpeed,
            device_tier: DeviceTier::MidMobile,
            storage_flavor: if cfg!(feature = "foss-unrestricted") {
                StorageFlavor::FossDirectPosix
            } else {
                StorageFlavor::PlayStorePosixThenExport
            },
            enable_fastresume: true,
            enable_dht_persistence: true,
            extra_trackers: Vec::new(),
            streaming_http_port: None,
            user_download_limit_bps: None,
            user_upload_limit_bps: None,
            peer_limit_override: None,
            max_request_window_override: None,
            force_tcp_only: false,
        }
    }
}

# RawTorrent Target Architecture (Decoupled Native Rust Core + Cross-Platform UI)

> **Priority Order:** **Android first** (beating µTorrent, BitTorrent App, and LibreTorrent), with **macOS & Windows** side-by-side from the exact same `rust_core` engine. **Stremio-like streaming** is cleanly reserved at the engine boundary.

## 0. UI Framework Decision (Flutter vs. GPUI vs. Native Compose)

First, the honest engineering answer: **Flutter is NOT a torrent download speed bottleneck.** All sockets, bencode parsing, disk I/O, hashing, and scheduling run inside native Rust (`tokio` threads). The UI only reads a throttled **2–4 Hz snapshot**.

| Option | Android Readiness | macOS / Windows | RAM / Binary | Verdict |
| :--- | :--- | :--- | :--- | :--- |
| **Flutter (Impeller + FRB v2)** | Production-ready (120 Hz, rich mobile UX) | Production-ready (shared UI code!) | ~25–45 MB idle UI | **Fastest path to ship Android + macOS + Windows** |
| **GPUI (Zed)** | **Experimental / community-only** (`gpui-mobile`, no official core support, immature touch/sheet/input widgets) | Excellent (native GPU speed on macOS/Windows) | Ultra-low (~15–30 MB) | **Great future desktop shell; NOT ready for primary Android app yet** |
| **Native Compose (Android) + GPUI (Desktop)** | Best-in-class Android OS/FGS/MediaStore integration | Native macOS/Windows speed | Lowest total overhead | **Best long-term max-lightness split** |
| **Slint** | Good for embedded/kiosk, sparse mobile widgets | Good | Very low | Niche fallback |

**Our Decision:** Keep **`rust_core/` 100% UI-agnostic** (exposes clean async Rust API + optional C-FFI / UniFFI / FRB v2 + optional loopback HTTP API). That way:
- Speed work starts **immediately in `rust_core/`** and benchmarks headlessly on Android/macOS/Windows via `rawtorrent_bench`.
- Android can ship with **Flutter OR native Kotlin Compose**; macOS & Windows can ship with **Flutter OR GPUI** — zero engine rewrites!

## 0.1 Distribution Flavors (`foss` vs. `playstore`)

| Capability | `playstore` Flavor | `foss` (Open-Source APK / GitHub / F-Droid) |
| :--- | :--- | :--- |
| Default Download Path | App-specific POSIX dir (`getExternalFilesDir`) → sequential `MediaStore` export | App-specific POSIX dir (fastest!) **or** direct POSIX custom folder (`MANAGE_EXTERNAL_STORAGE`) |
| Background Service | `dataSync` FGS + graceful Android 15 6-hour cap handling | `specialUse` / user-prompted unrestricted battery exemption (`REQUEST_IGNORE_BATTERY_OPTIMIZATIONS`) |
| Speed Limits / Ad-Free | Zero ads, zero hidden caps | Zero ads, zero hidden caps |
| Streaming Server | Local loopback `127.0.0.1` HTTP 206 range server | Local loopback `127.0.0.1` HTTP 206 range server |

*Rule:* Play Store compliance must **never** silently slow down downloads. If a Play rule interferes with max performance, gate it behind the `playstore` flavor and ship unrestricted defaults in `foss`.

## 0.2 Future Stremio-Style Streaming Architecture (Reserved)
`rust_core/src/streaming.rs` reserves clean hooks so we can add instant media playback later without refactoring the engine:
- **Sequential sliding-window priority** on a selected file + high-priority **header/moov atom** fetch (first & last pieces of MKV/MP4 for instant seeking!).
- **Seek-aware read cursor:** when a player seeks to byte offset `X`, boost priority of the owning piece + next `N` MiB read-ahead window.
- **Loopback HTTP `206 Partial Content` Range Server** (`http://127.0.0.1:<port>/stream/<session_id>/<file_idx>`) backed by `librqbit`'s native byte-range streaming — plugs straight into ExoPlayer/Media3 (Android), mpv/libmpv, VLC, or `media_kit`.

## 1. High-Level System Diagram

```mermaid
flowchart TB
    subgraph UI["Pluggable UI Shells (Flutter / Compose / GPUI)"]
        Screens["Screens: Dashboard / Add / Detail / Pieces / Swarm / Settings"]
        Painters["GPU Canvas: PieceMap / SwarmGraph / SpeedSparkline"]
        State["State Controllers"]
        BridgeDart["FRB v2 / UniFFI / Native Rust Binding"]
    end

    subgraph FFI["Zero-Copy Boundary"]
        Commands["Async/Sync Commands: add / pause / resume / select / tune / stream"]
        Streams["Throttled Typed & Zero-Copy Byte Streams (2-4 Hz)"]
    end

    subgraph RUST["rust_core (UI-Agnostic Native Rust Library: .so / .dylib / .dll)"]
        Coord["RawTorrentEngine (Tokio Multi-Thread Runtime)"]
        Core["Tuned librqbit Core (TCP + uTP + IPv4/IPv6 + DHT + PEX + LSD + WebSeed + BEP-52)"]
        Sched["High-Speed Scheduler (BDP AIMD Pipelining + Endgame Hedging + Smart Choke)"]
        StreamMod["Streaming Reservation (Range Priority + Loopback HTTP 206 Hook)"]
        Crypto["Hardware Crypto Worker Pool (ring ARMv8 SHA-1 / SHA-256)"]
        IO["Coalesced Async Disk Writer (Sparse Direct POSIX I/O)"]
        Store["SQLite Persistence (WAL mode: sessions, trackers, DHT cache, settings)"]
        Metrics["Telemetry Aggregator (Ring Buffer, Protocol Logs, Peer Stats)"]
    end

    subgraph OS["Native Platform Layer (Android Kotlin / macOS / Windows)"]
        AndroidFGS["Android ForegroundService (foss / playstore) + WakeLock + WifiLock"]
        AndroidStorage["App-Specific POSIX Dir (FUSE Bypass) + Optional MediaStore Export"]
        NetMon["Connectivity / Cellular / CGNAT / Thermal Monitor"]
        DeepLinks["Magnet URI / .torrent Intent & Share Sheet"]
    end

    Screens --> State --> BridgeDart
    Painters --> State
    BridgeDart --> Commands --> Coord
    Metrics --> Streams --> BridgeDart
    Coord --> Core
    Core <--> Sched
    Core <--> StreamMod
    Core <--> Crypto
    Core <--> IO
    Coord <--> Store
    Coord <--> Metrics
    OS <--> Coord
    OS <--> Screens
```

---

## 2. Target Monorepo Layout

Keep the legacy Electron app intact on a git tag/branch (`legacy-electron`) before restructuring. Proposed active layout:

```text
raw-torrent/
├── AGENTS.md                        # Coding agent rules & invariants
├── .agents/skills/                  # Reusable engineering skills
├── docs/                            # Audit, research, architecture, migration plan
├── rust_core/                       # Pure Rust torrent engine crate (cdylib + staticlib)
│   ├── Cargo.toml                   # LTO release profile, ring, tokio, rusqlite, librqbit*
│   ├── src/
│   │   ├── lib.rs                   # FRB export surface
│   │   ├── api/                     # FRB v2 public structs, commands, streams
│   │   ├── engine/                  # Session coordinator & tuned librqbit wrapper
│   │   ├── scheduler/               # BDP adaptive pipelining, endgame hedging, peer scoring
│   │   ├── io/                      # Coalesced write-behind slab cache & sparse pwritev writer
│   │   ├── crypto/                  # Bounded ARM64 SHA-1/SHA-256 verification pool
│   │   ├── discovery/               # Warm DHT persistence, tracker health scoring, WebSeeds
│   │   ├── persistence/             # SQLite (WAL) schema & migrations
│   │   └── telemetry/               # Zero-churn binary/typed snapshot & log ring buffer
│   └── benches/                     # Criterion & loopback throughput benchmarks
├── app_flutter/                     # Flutter mobile (+ optional desktop) application
│   ├── pubspec.yaml
│   ├── flutter_rust_bridge.yaml
│   ├── android/                     # Kotlin ForegroundService, MediaStore mover, cargo-ndk hook
│   ├── ios/                         # Swift xcframework wiring, Live Activity, background lifecycle
│   └── lib/
│       ├── main.dart
│       ├── theme/                   # RawTorrent ThemeData (ported from globals.css)
│       ├── src/rust/                # Generated FRB v2 bindings (do not hand-edit)
│       ├── state/                   # Controllers / Riverpod providers
│       ├── screens/                 # Dashboard, Add, Detail, Pieces, Swarm, Peer, Settings
│       └── widgets/                 # CustomPainter PieceMap, SwarmGraph, SpeedChart, TurboToggle
└── scripts/                         # build_android.sh, build_ios.sh, bench.sh
```

---

## 3. FRB v2 API Contract (Rust ↔ Dart)

Keep the surface minimal, typed, and low-frequency. **Never stream per-block events to Dart.**

### Commands (Dart → Rust)
- `init_engine(config: EngineConfig) -> Result<()>`
- `parse_source(source: TorrentSource) -> Result<TorrentPreview>` (`.torrent` bytes or magnet URI)
- `add_torrent(req: AddTorrentRequest) -> Result<SessionId>` (supports `selected_file_indices`, `speed_profile`, `save_dir`)
- `pause_torrent(id: SessionId) -> Result<()>`
- `resume_torrent(id: SessionId) -> Result<()>`
- `stop_torrent(id: SessionId) -> Result<()>`
- `remove_torrent(id: SessionId, delete_files: bool) -> Result<()>`
- `set_file_selection(id: SessionId, indices: Vec<u32>) -> Result<()>`
- `set_speed_profile(id: Option<SessionId>, profile: SpeedProfile) -> Result<()>` (`Eco`, `Balanced`, `HighSpeed`, `MaxTurbo`)
- `set_runtime_limits(limits: RuntimeLimits) -> Result<()>` (updates token buckets live, no restart)
- `update_network_context(ctx: NetworkContext) -> Result<()>` (Wi-Fi/Cellular/Metered, thermal level, app foreground/background)
- `reannounce(id: SessionId) -> Result<()>`
- `list_sessions() -> Result<Vec<SessionSummary>>`
- `get_settings() -> Result<AppSettings>` / `save_settings(s: AppSettings) -> Result<()>`

### Streams (Rust → Dart)
- `subscribe_dashboard(hz: u8) -> Stream<DashboardSnapshot>` (default 2 Hz foreground, 0.5 Hz background)
- `subscribe_session_detail(id: SessionId, turbo: bool) -> Stream<SessionDetailSnapshot>` (summary + top peers + packed bitfield via `ZeroCopyBuffer<Vec<u8>>`!)
- `subscribe_protocol_logs(id: SessionId) -> Stream<Vec<ProtocolLogEntry>>` (batched ring buffer; automatically paused when `turbo == true` or user pauses stream)

> **Key Optimization:** Representing a 50,000-piece Piece Map as a packed `bitfield: ZeroCopyBuffer<Vec<u8>>` takes only **6.25 KB** instead of ~5 MB of JSON objects!

---

## 4. Storage & Persistence Schema (SQLite WAL)

Replace `persistenceService.ts` (in-memory maps) and `resumable-sessions.json` with a single embedded **SQLite** database (`rusqlite` with `WAL` mode, `synchronous = NORMAL`):

- `sessions`: `id`, `info_hash_v1`, `info_hash_v2`, `name`, `source_type`, `source_blob`, `save_dir`, `final_export_dir`, `status`, `selected_files_json`, `total_bytes`, `downloaded_bytes`, `uploaded_bytes`, `piece_length`, `speed_profile`, `created_at`, `updated_at`
- `resume_bitfields`: `session_id`, `verified_bitfield BLOB`, `exported_flag`, `updated_at`
- `trackers`: `url PK`, `success_count`, `fail_count`, `median_rtt_ms`, `avg_peers_returned`, `last_seen_at`, `is_user_custom`
- `dht_nodes`: `node_id BLOB`, `addr`, `last_ok_at` (for <1 s warm DHT bootstrap)
- `settings`: `key PK`, `value_json`

---

## 5. Threading, Memory & Thermal Budgets

| Device Tier | RAM Cache Slab | Max Peers / Torrent | Pipeline Range / Peer | Hash Threads | Disk I/O Threads |
| :--- | :--- | :--- | :--- | :--- | :--- |
| Low (≤4 GB RAM mobile) | 16 MB | 64 | 16–64 blocks | 1–2 | 1 |
| Mid (6–8 GB RAM mobile) | 32 MB | 120 | 16–128 blocks | 2 | 2 |
| Flagship (12+ GB RAM mobile) | 64 MB | 200 | 24–192 blocks | 2–3 | 2 |
| Desktop / Tablet AC Power | 128–256 MB | 250–300 | 24–256 blocks | 4 | 2–4 |

Thermal backpressure ladder (fed by native OS monitor):
- `Nominal` → Full profile
- `Fair` → Cap hash concurrency by -1 thread
- `Serious` → Halve background peer fan-out, pause verbose UI telemetry
- `Critical` → Switch to `Eco` limits, flush dirty cache, keep active verified progress safe

---

## 6. UI Design System Reuse (from `app/globals.css`)

Keep the distinctive **RawTorrεnt** visual identity while upgrading for mobile ergonomics:

### Color Tokens (HSL → Flutter `ColorScheme`)
| Token | Dark Mode (Default) | Light Mode | Role |
| :--- | :--- | :--- | :--- |
| `background` | `hsl(0, 0%, 3.9%)` (`#0A0A0A`) | `hsl(0, 0%, 100%)` | App scaffold |
| `card` | `hsl(0, 0%, 5.5%)` (`#0E0E0E`) | `hsl(0, 0%, 100%)` | Cards, bottom sheets |
| `primary` | `hsl(0, 72%, 58%)` | `hsl(0, 72%, 51%)` | Complete pieces, active CTAs, Turbo glow |
| `accent` | `hsl(24, 95%, 58%)` | `hsl(24, 95%, 53%)` | Downloading highlights, request tags |
| `secondary` | `hsl(0, 0%, 12%)` | `hsl(0, 0%, 96.1%)` | Pending pieces, chips, input fills |
| `border` | `hsl(0, 0%, 14.9%)` | `hsl(0, 0%, 89.8%)` | Hairline 1 px dividers |
| `mutedForeground` | `hsl(0, 0%, 63.9%)` | `hsl(0, 0%, 45.1%)` | Secondary labels & metadata |
| `verifiedGreen` | `hsl(145, 70%, 45%)` | `hsl(145, 70%, 40%)` | Verified pieces / hash OK logs |
| `downloadingYellow` | `hsl(35, 95%, 52%)` | `hsl(35, 95%, 45%)` | In-flight pieces & fetching peers |

### Mobile Navigation Shell
- **Bottom Navigation Bar (3 core tabs + FAB):**
  1. `Torrents` (Dashboard — Active / Queued / Done filter pills, global ↓/↑ speed header)
  2. `Add` (Primary `+` FAB → modal sheet with Magnet Paste / Clipboard Detect / `.torrent` File Picker)
  3. `Settings` (Speed Profiles, Wi-Fi Only, Battery Guard, Trackers, Storage & Export Path)
- **Push Routes:**
  - `/torrent/:id` — Segmented tabs: `Overview`, `Pieces`, `Peers`, `Files`, `Logs` + persistent **Turbo Mode** pill
  - `/torrent/:id/pieces` — Fullscreen zoomable `CustomPainter` Piece Map
  - `/torrent/:id/swarm` — Fullscreen interactive `CustomPainter` Concentric Swarm Graph
  - `/peer/:key` — Live Peer Analytics (transport, RTT, pipeline depth, pieces, goodput)

---

## 7. Security & Reliability Guardrails
- Validate `.torrent` bencode size & path traversal (`..` stripping) in Rust before creating any file.
- Rate-limit incoming peer messages & malformed handshake buffers (Rust memory safety protects against buffer overflows common in C++ clients).
- Never depend on remote CDNs (e.g., jsDelivr) for UI rendering.
- Never silently delete user files on session stop; only delete on explicit `remove_torrent(id, delete_files: true)`.

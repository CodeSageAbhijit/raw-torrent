# Migration Plan: Electron → UI-Agnostic Native Rust Core + Android / macOS / Windows

> **Immediate Priority:** Make torrent downloads **faster on Android** than current clients (µTorrent, BitTorrent App, LibreTorrent), while keeping **macOS & Windows** side-by-side and reserving clean room for **Stremio-style streaming**. Play Store restrictions are isolated to a build flavor (`playstore` vs unrestricted open-source `foss`).

## Overview Timeline

```mermaid
flowchart LR
    P0["Phase 0: Baseline Bench"] --> P1["Phase 1: rust_core + librqbit"]
    P1 --> P2["Phase 2: Speed Engine Tuning"]
    P2 --> P3["Phase 3: Android FFI + Native Ops"]
    P3 --> P4["Phase 4: UI Shells (Android / macOS / Win)"]
    P4 --> P5["Phase 5: FOSS & Play Flavors + Streaming"]
    P5 --> P6["Phase 6: Competitive Bench & Ship"]
```

---

## Phase 0: Freeze Legacy & Establish Baseline Benchmarks
**Goal:** Lock a reproducible baseline before deleting or replacing anything.
- [ ] Tag current `main` as `legacy-electron` for safe reference.
- [ ] Remove/archive dead artifacts (`allfileshas.txt`, unused `public/vendor/webtorrent.min.js`) on the new migration branch.
- [ ] Define benchmark test suite (see `.agents/skills/torrent-benchmarking/SKILL.md`):
  - LAN gigabit seeder (pure engine ceiling)
  - Public high-seed Linux ISO torrent
  - High-RTT / throttled link (`tc netem` 80–150 ms RTT)
  - Sparse / low-seeder swarm (discovery & tit-for-tat test)
  - Android mid-range device flash storage test
- [ ] Record baseline numbers for: current RawTorrent Electron, uTorrent Mobile, LibreTorrent, and qBittorrent (desktop reference).

**Exit Criteria:** Baseline CSV/markdown report recorded with speed, ramp-up time, RAM, CPU, write amplification, and binary size.

---

## Phase 1: Build `rust_core` Foundation
**Goal:** Standalone headless Rust torrent engine CLI that already beats Electron by 5–15×.
- [ ] Create `rust_core/` workspace with release profile (`opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `strip = true`, `panic = "abort"` optional).
- [ ] Integrate modular `librqbit` crates (`librqbit`, `librqbit-dht`, `librqbit-utp`, `librqbit-upnp`, `librqbit-dualstack-sockets`, `librqbit-peer-protocol`).
- [ ] Wire **`ring`** hardware-accelerated SHA-1 / SHA-256 verification on a bounded thread pool.
- [ ] Replace piece-file storage with **direct sparse file pre-allocation (`ftruncate`) + write-behind coalesced slab cache (`pwrite`/`pwritev`)**.
- [ ] Implement **SQLite (WAL)** persistence for sessions, resume bitfields, tracker health scores, DHT routing table, and settings.
- [ ] Add minimal CLI runner (`rust_core/examples/bench_cli.rs`) to test magnet + `.torrent` downloads.
- [ ] Add `.torrent` path-traversal sanitization tests and corrupted-piece hash recovery tests.

**Exit Criteria:** `bench_cli` downloads a Linux ISO with ~1.0× write amplification, <60 MB RAM, and zero GC stalls.

---

## Phase 2: High-Speed Engine Tuning (Beat uTorrent / BitTorrent)
**Goal:** Outperform stock clients on ramp-up, high-RTT links, and tail completion.
- [ ] **BDP-Aware Adaptive Pipelining (AIMD):** Per-peer RTT & delivery EMA sizing request queue from 16 up to 256 blocks (respecting `reqq` and RAM budget).
- [ ] **Fast Discovery Burst:** Parallel UDP + HTTP tracker announces + warm DHT + PEX + LSD + BEP-19 WebSeeds + BEP-6 Fast Extension.
- [ ] **Smart TCP vs. uTP Transport Policy:** Prefer TCP on unmetered/Turbo Wi-Fi, keep uTP fallback for NAT/holepunch; dynamic `SO_RCVBUF`/`SO_SNDBUF`.
- [ ] **Endgame Mode + Mid-Download Hedged Requests:** Cancel slow duplicates cleanly; evict zero-goodput choked peers.
- [ ] **Smart Tit-for-Tat & Dual-Queue Token Bucket:** Prioritize outgoing control frames (`REQUEST`/`CANCEL`/`HAVE`) over upload payload so ACKs never starve.
- [ ] **Dynamic Device-Tier & Thermal Scaling:** Auto-tune cache slab, peer cap, pipeline depth, and hash threads.

**Exit Criteria:** Head-to-head desktop/LAN bench matches or beats qBittorrent and clearly outperforms uTorrent on ramp-up, high-RTT, and tail completion.

---

## Phase 3: `flutter_rust_bridge` v2 + Cross-Platform Build Pipeline
**Goal:** Zero-copy Dart ↔ Rust bridge compiling cleanly on both Android and iOS.
- [ ] Scaffold `app_flutter/` (Flutter stable, Impeller enabled).
- [ ] Configure `flutter_rust_bridge` v2 (`flutter_rust_bridge.yaml`) with `zero-copy` enabled.
- [ ] Implement typed command API + throttled snapshot streams (`DashboardSnapshot`, `SessionDetailSnapshot` with `ZeroCopyBuffer<Vec<u8>>` packed bitfield, batched `ProtocolLogEntry`).
- [ ] Build Android pipeline via `cargo-ndk` (`arm64-v8a`, `armeabi-v7a`, `x86_64`) into `android/app/src/main/jniLibs/` + Gradle task hook.
- [ ] Build iOS pipeline generating `rust_core.xcframework` (`aarch64-apple-ios`, `aarch64-apple-ios-sim`) + dummy linker keep-alive symbol.
- [ ] Verify release binary size per ABI (<30 MB arm64 target).

**Exit Criteria:** Dummy Flutter screen calls `rust_core`, starts a real torrent on physical Android & iOS devices, and renders live MB/s at 60+ FPS.

---

## Phase 4: Flutter UI Rebuild (Reuse & Upgrade RawTorrent Design)
**Goal:** Deliver a sharper, faster, mobile-first RawTorrent UI with zero jank.
- [ ] Port `app/globals.css` HSL palette (Dark + Light) into `lib/theme/rawtorrent_theme.dart`.
- [ ] Build mobile navigation shell (Bottom Nav: `Torrents`, `+` Add sheet, `Settings`).
- [ ] **Dashboard Screen:** Global ↓/↑ sparkline, active/done/paused filter chips, swipe actions (pause/resume/delete), empty state.
- [ ] **Add Torrent Sheet:** Auto-detect clipboard magnet URI, `.torrent` file picker, preview & selective file checklist, save mode (Fast Private + Export on Complete).
- [ ] **Torrent Detail Screen:** Segmented tabs (`Overview`, `Pieces`, `Peers`, `Files`, `Logs`) + animated **Turbo Mode** pill (pauses verbose log rendering while boosting throughput).
- [ ] **`CustomPainter` Piece Map:** Packed bitfield rendering (120 FPS for 50,000+ pieces), pinch-zoom, tap to inspect piece state.
- [ ] **`CustomPainter` Swarm Graph:** Concentric rings from `peer-graph.tsx`, pan/zoom, tap-to-pin peer card.
- [ ] **Real Peer Detail Screen:** Live transport, RTT, pipeline depth, pieces, encryption, goodput (replacing `mock-data.ts`).
- [ ] **Settings Screen:** Synced directly with Rust `AppSettings` (Eco / Balanced / High-Speed / Max Turbo presets, Wi-Fi Only, Battery Guard, Custom Trackers).

**Exit Criteria:** Full feature parity with Electron app (minus deprecated web server), zero frame drops in Flutter DevTools while downloading at >20 MB/s.

---

## Phase 5: Native Mobile OS Integration
**Goal:** Real-world reliability under Android & iOS OS constraints.
- [ ] **Android Foreground Service:** Persistent notification showing ↓/↑ speed, ETA, Pause/Resume actions; proper `foregroundServiceType` (`dataSync` / justified `specialUse`).
- [ ] **Android 15 6-Hour Cap Resilience:** Clean SQLite checkpointing, timeout warning notification, one-tap user resume.
- [ ] **Android Scoped Storage Fast Path:** Download to `getExternalFilesDir()` (POSIX, no FUSE!) → sequential `MediaStore` move/export to `Downloads/RawTorrent/` on completion.
- [ ] **Android Locks:** Active-only `WakeLock` + `WifiLock` during downloads; release immediately on pause/complete.
- [ ] **Network & Thermal Listeners (Android/iOS):** Wi-Fi-only guard, Wi-Fi ↔ 5G socket rebind, CGNAT UPnP skip, thermal state listener feeding `update_network_context`.
- [ ] **Deep Links & Share Sheet:** Handle `magnet:` URIs and `.torrent` files opened from browsers/file managers.
- [ ] **iOS Lifecycle Compliance:** Live Activity/progress while active, instant checkpoint on background/suspend, honest resume UX (no rejected background hacks).
- [ ] Optional: Rust `.torrent` v1/v2 creator for the `/publish` feature.

**Exit Criteria:** App survives screen-off download on Android, network switches without corruption, exports cleanly to public Downloads, and handles iOS suspend/resume cleanly.

---

## Phase 6: Competitive Benchmarking, Profiling & Release
- [ ] Run full Phase 0 benchmark suite on identical hardware vs. uTorrent Mobile, BitTorrent App, and LibreTorrent.
- [ ] Profile CPU hot paths (`cargo-flamegraph` / Android `simpleperf` / Xcode `Instruments`) and Flutter raster thread (DevTools).
- [ ] Optimize any regressions (buffer copies, lock contention, excessive wakeups).
- [ ] Verify Play Store / App Store metadata & policy compliance (no misleading permissions, clear FGS justification).
- [ ] Cut `v1.0.0-mobile` release + update root `README.md`.

---

## Risk Register

| Risk | Likelihood | Impact | Mitigation |
| :--- | :--- | :--- | :--- |
| Android 15 kills `dataSync` FGS after 6h/day | High | High | Checkpoint SQLite continuously; inform user clearly; evaluate `specialUse` policy or sideload build |
| Google Play rejects torrent client / FGS justification | Medium | High | Strict lawful P2P framing, no pirated content links, accurate FGS declaration; also provide GitHub APK/F-Droid build |
| Android FUSE slows user-selected public folder | High | High | Default to app-specific POSIX dir + sequential `MediaStore` export on complete |
| iOS suspends downloads when backgrounded | Certain | High | Never abuse silent audio/location; maximize foreground speed, clean checkpoint & Live Activity |
| `ring` C/asm cross-compile friction in CI | Medium | Medium | Pin NDK/Xcode versions in CI scripts; keep feature flag fallback to RustCrypto `sha1`/`sha2` (`asm`) |
| Excessive battery/heat on flagship 5G | Medium | Medium | Thermal ladder scaling, coalesced writes, Wi-Fi/charging Boost preset vs. Balanced default |

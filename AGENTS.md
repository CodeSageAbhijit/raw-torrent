# AGENTS.md — RawTorrent Engineering Guide

This repository is transitioning from an **Electron + Next.js + Node.js/WebTorrent** desktop prototype (preserved as legacy baseline) to a **UI-agnostic native Rust (`rust_core`) BitTorrent engine** powering:
- **Primary target:** **Android** (with both `foss` max-speed open-source APK and optional `playstore` flavor)
- **Side-by-side desktop targets:** **macOS & Windows** (sharing the exact same `rust_core`)
- **Future capability reserved:** **Stremio-like media streaming** (sequential sliding-window priority + loopback HTTP 206 byte-range server)

The UI layer is intentionally **decoupled** from `rust_core`: Flutter (production-ready on Android/macOS/Windows) or native Kotlin Compose (Android) + GPUI (macOS/Windows) can sit on top without changing a single line of engine code.

## Authoritative Docs
- [docs/CODEBASE_AUDIT.md](docs/CODEBASE_AUDIT.md) — Current Electron codebase inventory, bottlenecks, and UI reuse matrix.
- [docs/RESEARCH_HIGH_SPEED_ENGINE.md](docs/RESEARCH_HIGH_SPEED_ENGINE.md) — Evidence-based speed research (engine comparison, BDP pipelining, disk I/O, FUSE bypass, hardware hashing).
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — Target Flutter + FRB v2 + Rust architecture, API contract, SQLite schema, design tokens.
- [docs/MIGRATION_PLAN.md](docs/MIGRATION_PLAN.md) — Phased roadmap from Phase 0 to Phase 6.

## Repo Skills (`.agents/skills/`)
Load the relevant skill before working in that area:
- `rust-torrent-engine` — Writing/tuning `rust_core` (`librqbit`, BDP pipelining, disk I/O, hashing, SQLite).
- `flutter-rust-bridge` — `flutter_rust_bridge` v2 bindings, zero-copy streams, `cargo-ndk` & `.xcframework` builds.
- `mobile-ui-rawtorrent` — RawTorrent visual design tokens, mobile screens, `CustomPainter` visualizations, Turbo Mode.
- `android-ios-torrent-ops` — Scoped Storage POSIX-first strategy, ForegroundService, Android 15 6h cap, iOS lifecycle.
- `torrent-benchmarking` — Reproducible speed/RAM/battery benchmarks comparing RawTorrent vs uTorrent/LibreTorrent/qBittorrent.

## Non-Negotiable Architecture Rules
1. **No Electron/Node regressions in new code**: Do not add new features to `rawtorrent_backend/`, `electron/`, or `app/` unless explicitly asked.
2. **Never hard-cap speed silently**: No hidden `DISK_SAFETY_GUARD`-style ceilings that contradict UI settings.
3. **Never choke upload to 1 byte/sec**: Maintain healthy reciprocity and prioritize control frames over upload payload.
4. **Never write 1-file-per-piece + stitch copy**: Write directly to sparse file offsets through a coalesced write-behind slab cache.
5. **Android POSIX-first storage (both flavors)**: Download to `getExternalFilesDir()` first (bypasses FUSE). In `playstore` flavor, export sequentially to `MediaStore` / `Downloads` on completion; in `foss` open-source flavor, optionally allow direct POSIX paths via user-granted `MANAGE_EXTERNAL_STORAGE`.
6. **Zero-copy & throttled FFI**: Never send per-block events or multi-MB JSON across the UI/Rust boundary. Emit packed `bitfield` via zero-copy byte buffers at 2–4 Hz.
7. **Always verify piece hashes off the network thread pool** using hardware-accelerated SHA-1 / SHA-256 (`ring` / `rustls` preferred, RustCrypto `asm` fallback).
8. **Offline-safe UI**: Never rely on external CDNs for core UI rendering.
9. **Keep `rust_core` UI-agnostic & stream-ready**: No UI crate dependencies inside `rust_core`, and preserve byte-range streaming hooks (`streaming.rs`) for future Stremio-style playback.

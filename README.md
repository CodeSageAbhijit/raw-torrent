# RawTorrent

A high-speed, UI-agnostic native **Rust** BitTorrent engine powering lightweight, native apps on **Android**, **macOS**, and **Windows** — built for maximum throughput, low RAM usage, and clear protocol visibility.

[![Latest Release](https://img.shields.io/github/v/release/CodeSageAbhijit/raw-torrent?style=flat-square&color=e11d48)](https://github.com/CodeSageAbhijit/raw-torrent/releases/latest)
[![Platform](https://img.shields.io/badge/platforms-Android%20%7C%20macOS%20%7C%20Windows-111827?style=flat-square)](https://apps.abhijit-kad.dev/rawtorrent)
[![License: MIT](https://img.shields.io/badge/license-MIT-374151?style=flat-square)](LICENSE)

**Downloads & Release Hub:** https://apps.abhijit-kad.dev/rawtorrent  
*(Automatically synced to the latest GitHub Release — version badge, exact file sizes, and direct download URLs.)*

| Platform | Artifact | Direct Download |
|---|---|---|
| **Android (ARM64)** | `rawtorrent-android-arm64.apk` | [Download APK](https://github.com/CodeSageAbhijit/raw-torrent/releases/latest/download/rawtorrent-android-arm64.apk) |
| **macOS (Apple Silicon)** | `RawTorrent-macOS-arm64.dmg` | [Download DMG](https://github.com/CodeSageAbhijit/raw-torrent/releases/latest/download/RawTorrent-macOS-arm64.dmg) |
| **Windows (x64)** | `rawtorrent-desktop-windows-x64.exe` | [Download EXE](https://github.com/CodeSageAbhijit/raw-torrent/releases/latest/download/rawtorrent-desktop-windows-x64.exe) |

All binaries include corresponding `*-sha256.txt` checksums in the [latest release](https://github.com/CodeSageAbhijit/raw-torrent/releases/latest).

---

## Release Trailer (60 FPS)

[![Watch RawTorrent Release Trailer](docs/trailer-poster.webp)](https://github.com/CodeSageAbhijit/raw-torrent/releases/download/v0.2.5/rawtorrent-trailer-16x9-60fps.mp4)

> Click the preview above to watch or download the full **1080p 60 FPS** trailer (`50s`, MP4) — or experience it inside the interactive MacBook showcase on **[apps.abhijit-kad.dev/rawtorrent](https://apps.abhijit-kad.dev/rawtorrent)**.

---

## Architecture

RawTorrent separates the BitTorrent engine from every platform UI so speed, memory efficiency, and protocol behavior stay consistent across devices:

- **`rust_core/`** — Shared native BitTorrent engine built on Rust & `librqbit` crates with hardware-accelerated piece hashing, direct sparse file I/O (no 1-file-per-piece stitching), live BEP-15 UDP tracker scraping, automatic ephemeral port fallback (`os error 48`), and zero silent speed caps.
- **`app_desktop/`** — Native **GPUI** desktop app for **macOS** and **Windows** sharing `rust_core`.
- **`app_flutter/`** — **Flutter** Android app (`arm64-v8a`) connected directly to `rust_core` with POSIX-first storage and zero idle notifications.
- **`website/`** — Release hub and interactive showcase built with React + Vite, automatically pulling `releases/latest` from GitHub.

---

## Highlights

- **Two Simple Modes:** *Informative Mode* (live piece map, swarm telemetry, seeding stats, and interactive protocol Learn view) and *UI Off Mode* (minimal `#000000` screen to eliminate rendering overhead while downloading).
- **Zero Idle Background Overhead:** Closing the app when no download is active terminates cleanly — no lingering seeding or stuck notifications.
- **Selective Multi-File Downloads:** Pick individual sub-files with category filters (*All / None / Invert / Video / Models & Data*) before or while adding torrents.
- **Health-Aware Discover:** Searches open datasets, Linux ISOs, and public archives with Safe Search filtering, live seeder/leecher checks, and stall / low-seeder warnings (*Keep Waiting / Remove / Delete*).
- **Animated In-App Updater:** Streams updates directly inside the app with real byte progress (`MB / total`, `%`, `MB/s`), 4-step verification (*Connect → Download → Verify SHA-256 → Install*), and clean Retry/Close controls.
- **Safe Delete vs. Remove:** Clear distinction between removing a torrent from the list and permanently deleting its downloaded files from disk.

---

## Measured Load-Test Benchmarks (`v0.2.3`, macOS)

| Scenario | Peak Speed | Live Peers | Memory (RSS) | CPU |
|---|---|---|---|---|
| **Ubuntu 24.04.4 (6 GB) + Debian 13.8.0 (~700 MB)** concurrent | **40.75 MB/s** combined (`15.38` + `25.37 MB/s`) | **274** (`119` + `155`) | **~93 MB** total | **13–23%** |
| **ImageNet-21K-P (259.9 GB sparse)** | 0 B wasted preallocation | — | **20.0 MB** | **0.0–6.5%** |

---

## Repository Structure

```text
raw-torrent/
├── rust_core/          # Shared UI-agnostic native Rust BitTorrent engine
├── app_desktop/        # Native GPUI desktop shell (macOS & Windows)
├── app_flutter/        # Flutter Android app (arm64-v8a)
├── website/            # Auto-syncing release site (apps.abhijit-kad.dev/rawtorrent)
├── scripts/            # Packaging helpers (macOS DMG, Android APK)
└── .github/
    ├── ISSUE_TEMPLATE/ # Structured Bug Report & Feature Request forms
    └── workflows/      # CI builds for macOS & Windows release binaries
```

---

## Build From Source

### Rust Engine Tests
```bash
cargo test -p rawtorrent-core
```

### Desktop App (GPUI — macOS / Windows)
```bash
cargo test -p rawtorrent-desktop
cargo build --release -p rawtorrent-desktop
```

### Android App (Flutter + ARM64 Rust `.so`)
```bash
cd app_flutter
flutter analyze
flutter test
flutter build apk --release --target-platform android-arm64
```

### Release Website
```bash
cd website
npm install
npm run build
```

---

## Reporting Bugs & Requesting Features

- [Report a Bug](https://github.com/CodeSageAbhijit/raw-torrent/issues/new?template=bug_report.yml)
- [Request a Feature](https://github.com/CodeSageAbhijit/raw-torrent/issues/new?template=feature_request.yml)

---

## License

MIT © [Abhijit Kad](https://github.com/CodeSageAbhijit)

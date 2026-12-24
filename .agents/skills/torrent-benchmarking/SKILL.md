---
name: torrent-benchmarking
description: Run reproducible, fair head-to-head benchmarks comparing RawTorrent (Electron baseline and Flutter+Rust) against uTorrent Mobile, BitTorrent App, LibreTorrent, and qBittorrent across speed, ramp-up, RAM, CPU, write amplification, battery, and binary size.
---

# Torrent Benchmarking Skill

Use this skill in Phase 0 (baseline), after every major engine change in Phases 1–2, and for final Phase 6 competitive validation.

## Core Principles
- **Compare apples-to-apples:** Same device, same Wi-Fi/router/network, same torrent hash, cold cache vs. warm cache explicitly labeled, same time window.
- **Measure more than peak MB/s:** Real user-perceived speed is dominated by **Time-to-First-Byte**, **time to 80% peak speed**, **sustained average MB/s**, and **tail time (95% → 100%)**.

## Standard Test Matrix
| Scenario | Setup | What It Proves |
| :--- | :--- | :--- |
| **1. Gigabit LAN Seeder** | Local seedbox / qBittorrent on wired LAN, 2–5 GB test file | Pure client ceiling: pipelining, hashing, disk I/O, FFI/UI overhead |
| **2. High-RTT Fiber** | Same LAN seeder with 80–150 ms RTT shaping (`tc netem` / proxy) | BDP-aware adaptive pipelining vs. static request queues |
| **3. Public Linux ISO** | Popular multi-hundred-seeder ISO (e.g., Ubuntu/Debian) | Real-world swarm ramp-up, TCP/uTP mix, discovery burst |
| **4. Sparse / Low-Seeder** | 5–15 peers (mostly leechers + 1–2 seeders) | DHT/PEX/WebSeed speed + tit-for-tat reciprocity |
| **5. Android Flash Stress** | Mid-range Android device (UFS 2.2/3.1), 4+ GB torrent | POSIX app-dir vs. FUSE/SAF penalty, coalesced writes, thermal throttling |
| **6. Mobile Resume & Handover** | Kill app mid-download / toggle Wi-Fi→5G | SQLite WAL resume speed, hash integrity, zero lost progress |

## Required Metrics Per Run
- `time_to_first_byte_s` (from Add tap to first verified block)
- `time_to_peak_80pct_s`
- `avg_download_mbps` & `peak_download_mbps`
- `tail_95_to_100_s`
- `total_completion_s`
- `idle_ram_mb`, `peak_ram_mb`, `avg_cpu_pct`
- `bytes_written_disk / torrent_size` (**write amplification target: ≤1.05×**)
- `battery_pct_per_gb` (mobile runs)
- `ui_frame_jank_pct` (Flutter DevTools raster/UI threads >16.6 ms / >8.3 ms)
- `apk_arm64_size_mb` / `ipa_size_mb`

## Tools
- **Rust:** `cargo bench` (Criterion), `cargo flamegraph`, `examples/bench_cli.rs`
- **Android:** `adb shell dumpsys meminfo <pkg>`, `simpleperf`, `Perfetto` (disk/FUSE trace), `adb shell dumpsys batterystats`
- **iOS:** Xcode `Instruments` (Time Profiler, Allocations, Energy Log)
- **Flutter:** `flutter run --profile` + DevTools Frame Chart

## Regression Gates
Fail/investigate a change if:
- LAN ceiling or high-RTT avg speed drops **>5%**
- Write amplification exceeds **1.10×**
- Active download RAM exceeds device tier slab + **40 MB** overhead
- Flutter DevTools reports dropped frames during >20 MB/s transfer
- Any torrent resumes with hash mismatches or lost completed pieces

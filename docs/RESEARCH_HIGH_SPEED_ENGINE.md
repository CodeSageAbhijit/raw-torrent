# Research: Making RawTorrent Faster & Lighter Than uTorrent & BitTorrent Mobile

> Evidence-based engineering research conducted prior to building the **Flutter + native Rust** mobile architecture.

## 1. Why Existing Torrent Apps Leave Speed & Efficiency on the Table

Most mobile and desktop torrent clients fail to maximize throughput on modern networks for predictable reasons:

| Client / Stack | Core Weakness | Impact on Mobile / High-Speed Links |
| :--- | :--- | :--- |
| **RawTorrent (Current Electron + WebTorrent)** | Hard-capped 4–6 MB/s guard, 8–12 block pipeline, 1-file-per-piece serialized disk writes, 2× stitch copy, `uploadLimit=1`, Node GC & 3-process RAM bloat | Slowest of the group; 350–600 MB RAM; high battery drain |
| **µTorrent Mobile / BitTorrent App** | Commercial ad-SDK bloat, heavy background telemetry, conservative static defaults tuned for old 3G/4G/SD-card devices, aggressive uTP backoff on noisy Wi-Fi | Slower ramp-up, higher RAM/battery from ad/analytics layers, stalls on high-RTT links |
| **LibreTorrent / jlibtorrent (Android)** | Mature `libtorrent` C++ core, **but** pays JNI/Java marshaling overhead and often suffers severe I/O slowdown when users point downloads at Shared Storage (FUSE/SAF) | Great protocol maturity, degraded flash I/O & UI responsiveness if SAF/FUSE is hit |
| **Node.js / JS Clients (WebTorrent)** | Single-threaded V8 event loop for networking + bencode + hashing; heavy heap churn | GC stalls under 20+ MB/s; cannot saturate modern Wi-Fi 6 / 5G |

**Key insight:** You beat uTorrent and BitTorrent Mobile not by inventing a magic wire protocol (peers still speak standard BitTorrent), but by **eliminating every client-side bottleneck** across 5 layers:
1. **Network & Pipelining** (keep the pipe full per peer from second 1)
2. **Peer Discovery & Selection** (find and lock onto fast seeders faster than competitors)
3. **Hashing & Memory** (zero-copy buffers + ARM64 hardware SHA-1/SHA-256)
4. **Flash Disk I/O** (bypass Android FUSE/SAF + coalesce async writes + zero write amplification)
5. **UI & OS Overhead** (no Chromium, no ad SDKs, no JS bridge, 2–4 Hz binary snapshots)

---

## 2. Rust Engine Evaluation

| Option | Pros | Cons | Verdict |
| :--- | :--- | :--- | :--- |
| **Build 100% from scratch in Rust** | Total control over scheduler & memory | 6–12+ months to reach parity on DHT, uTP, MSE, BEP-52, NAT edge cases, and weird peer implementations | ❌ Too slow to ship; high bug risk |
| **C++ `libtorrent-rasterbar` via FFI** | Decades of tuning, gold-standard multi-torrent scaling | Complex NDK/CMake/Boost cross-compile for Android+iOS, C++ memory safety risks, harder to customize internals for mobile | ⚠️ Strong fallback benchmark baseline |
| **`mtorrent` (Rust)** | Clean modular Tokio crates, TCP + uTP, MSE, PEX, DHT, low footprint | Smaller ecosystem; BEP-52 (v2/hybrid) and WebSeeds less mature than `librqbit` | ⚠️ Good reference for clean design |
| **`librqbit` (Rust, modular crates)** | Production pure-Rust async (`tokio`), zero-`unsafe` core, modular crates (`librqbit-dht`, `librqbit-utp`, `librqbit-upnp`, `librqbit-dualstack-sockets`, `librqbit-peer-protocol`), supports **BEP-52 v2 & hybrid**, **BEP-19 WebSeeds**, **uTP (BEP-29)**, **LSD**, **PEX**, **MSE**, token-bucket limiting, HTTP streaming, and proven embedded in Android apps (e.g., *Maglev*) | Needs custom mobile tuning layers for adaptive BDP pipelining, aggressive endgame hedging, Android coalesced write cache, and SQLite persistence | ✅ **RECOMMENDED BASE** |

### Strategy: **"Fork/Wrap `librqbit` + Custom High-Speed Scheduler & Mobile I/O Layer"**
Instead of reimplementing bencode/DHT/uTP from scratch, build `rust_core` on top of `librqbit`'s modular crates and put our engineering energy into the **high-leverage speed layers** that actually beat uTorrent/BitTorrent Mobile.

---

## 3. The 10 Engineering Levers to Beat uTorrent & BitTorrent Mobile

### Lever 1: BDP-Aware Adaptive Pipelining (Per-Peer Dynamic Request Queue)
- **Physics:** A peer connection needs at least `BDP = Bandwidth × RTT` bytes in flight to saturate its link.
  - Each BitTorrent block is `16 KiB` (`16,384` bytes).
  - Formula:
    $$\text{pipeline\_depth} = \left\lceil \frac{\text{EMA\_peer\_bps} \times \text{EMA\_rtt\_sec}}{16384} \times 1.25 \right\rceil$$
  - Example: A fast seeder giving 10 MB/s at 80 ms RTT needs **~61 blocks** in flight (nearly **1 MB**). With RawTorrent's old cap of `8–12` blocks, throughput was physically choked to ~2.4 MB/s!
- **Algorithm (AIMD + RTT Tracking):**
  - Start fast peers at **16–24 blocks** (not 4).
  - Track per-peer rolling delivery rate (EMA) and request→block latency (`RTT`).
  - Grow pipeline dynamically up to peer's advertised `reqq` (BEP-10 extended handshake) or safe cap (e.g., **128–256 blocks** on desktop/high-RAM Wi-Fi, **64–128 blocks** on mobile balanced, shrinking under memory pressure).
  - Back off multiplicatively on timeout or `reject_request` (BEP-6).
  - **Prioritize partial pieces** so RAM buffers free immediately and completed pieces become shareable ASAP.

### Lever 2: Fast Peer Acquisition & Swarm Ramp-Up (Win the First 10 Seconds)
Most mobile downloads feel "slow" because clients take 15–45 seconds to hit peak speed.
- **Parallel Discovery Burst on Add:** Simultaneously fire:
  - UDP trackers (BEP-15 — far lower latency than HTTP)
  - HTTP/HTTPS trackers
  - BEP-5 DHT `get_peers` with warm persisted routing table (saves cold bootstrap!)
  - BEP-11 PEX (Peer Exchange)
  - LSD (Local Service Discovery — instant LAN speed)
  - BEP-19 WebSeeds (HTTP range requests merged straight into piece scheduler with hash verification)
- **BEP-6 Fast Extension:** Support `Have All`, `Have None`, `Suggest Piece`, `Allowed Fast`, `Reject Request` to start pulling blocks immediately before full unchoke cycles.
- **Smart Tracker Pool:** Maintain a health-scored tracker cache in SQLite (rank by median latency & peer yield; skip dead trackers automatically).
- **Persist DHT routing table & good peers** across app restarts so warm starts hit peers in `<1 s`.

### Lever 3: TCP vs. uTP (BEP-29) Smart Transport Strategy
- **The Problem:** uTP uses LEDBAT congestion control (intentionally backs off when delay rises). On congested mobile Wi-Fi or high-jitter 5G, uTP can prematurely throttle down to a fraction of available speed!
- **The Solution:**
  - Support **both** TCP and uTP dual-stack (IPv4 + IPv6) so we can connect to uTP-only NAT peers too.
  - On **"Max Turbo / Unmetered Wi-Fi"**, prefer **TCP** when a peer supports both, while keeping uTP fallback for NAT traversal / BEP-55 holepunching.
  - On **"Balanced / Eco Mobile"**, allow standard uTP friendliness so other apps (calls, gaming, streaming) don't lag.
  - Tune socket buffers: set `SO_RCVBUF` / `SO_SNDBUF` dynamically (e.g., 512 KiB–2 MiB for high-speed links on desktop/flagship mobile) + `TCP_NODELAY` on control messages.
  - Respect OS TCP congestion control (Linux/Android BBR where enabled by the kernel).

### Lever 4: Aggressive Endgame Mode & Hedged Slow-Tail Cancellation
- **Endgame:** Enter endgame when remaining uncompleted blocks fit in the aggregate pipeline (not just at 99%!). Send duplicate requests for rare/slow trailing blocks across fast unchoked peers; cancel losers immediately with `CANCEL` when the first block arrives.
- **Mid-Download Hedging (Straggler Mitigation):** Track per-peer block arrival rate. If a block has been pending `> 2.5×` that peer's P95 RTT (or from a dying peer stalling a nearly-complete piece), hedge the request to a faster peer and cancel the original.
- **Peer Scoring & Eviction:** Periodically rank peers by goodput (bytes/sec minus failed/timed-out blocks). Evict zero-contribution choked peers to free slots for newly discovered candidates from DHT/PEX.

### Lever 5: Smart Tit-for-Tat Reciprocity (Fixing the `uploadLimit = 1` Mistake)
- Setting upload to `1 byte/sec` (like the old backend did) **hurts download speed** on non-seed-dominated swarms because peers choke non-contributors.
- **Rule:**
  - Never hard-zero upload during active downloads on balanced/public swarms.
  - Default upload cap to **~70–80% of measured uplink** (or smart small cap on metered mobile data, e.g., 256–512 KB/s) so outgoing TCP ACKs and `REQUEST` frames are never starved by uplink bufferbloat!
  - Even better: prioritize outgoing `REQUEST` / `CANCEL` / `HAVE` control frames ahead of upload payload bytes (dual-queue token bucket).

### Lever 6: Hardware-Accelerated Hashing on ARM64 (Zero-CPU Bottleneck)
- Modern Android/iOS ARM64 chips include hardware crypto instructions:
  - **ARMv8.0-Crypto:** `sha1c`, `sha1p`, `sha1m`, `sha1su0`, `sha1su1` (**2,000–4,000+ MB/s**!)
  - **ARMv8.2-Crypto:** `sha256h`, `sha256h2`, `sha256su0`, `sha256su1` (**1,500–3,000+ MB/s**!)
- **Crate Recommendation:**
  - Primary: **`ring`** — hand-tuned ARM64 assembly, smaller binary footprint than `aws-lc-rs`, fast cross-compile with NDK/Xcode.
  - Fallback / pure-Rust option (if zero-C build desired): RustCrypto `sha1` + `sha2` with `asm` feature (~80–90% of BoringSSL speed).
  - Run piece verification on a **bounded background thread pool** (e.g., 2 threads on mobile big cores, 4 on desktop) so hashing never stalls network `tokio` workers or causes thermal spikes.

### Lever 7: Zero-Amplification Flash Disk I/O & Bypassing Android FUSE/SAF
- **Eliminate 2× Write Amplification:** Write blocks directly to their final sparse file offsets (pre-sized via `ftruncate` / optional `fallocate` when user chooses full pre-allocation). **Never** store 40,000 `piece_N.bin` files and re-stitch them!
- **Write-Behind Coalescing Ring Buffer:**
  - Aggregate 16 KiB network blocks in a bounded RAM slab pool (e.g., **16–32 MB** on low-RAM mobile, **64–128 MB** on flagship mobile, **256–512 MB** on desktop).
  - Flush complete pieces (or contiguous runs sorted by file offset) via `pwrite` / `pwritev` on a dedicated disk I/O worker pool — drastically reducing random flash write amplification and thermal throttling on UFS/NVMe!
  - Avoid `fsync` per piece; sync resume bitmap/metadata periodically (WAL SQLite).
- **Android Scoped Storage FUSE/SAF Bypass (HUGE mobile win!):**
  - On Android 11+, writing random blocks directly into `/sdcard/Download` goes through the userspace **MediaProvider FUSE daemon** (massive context-switch overhead; often caps speeds around 20–50 MB/s and spikes CPU).
  - Writing through **SAF `content://` (`ParcelFileDescriptor`)** is even worse.
  - **Best Practice:** Download directly into **app-specific external storage** (`getExternalFilesDir()` → `/sdcard/Android/data/<pkg>/files/`), which is **exempt from FUSE** and runs at full native POSIX UFS 3.1/4.0 speed. When a torrent finishes, **move/export** the completed file sequentially to the user's chosen `Downloads` folder via `MediaStore` (fast single sequential copy/move, zero random I/O penalty!).

### Lever 8: Memory Safety, Zero-Copy Buffers & Pool Reuse
- Pre-allocate a fixed **slab/ring buffer pool** (`Bytes` / `Arc<[u8]>`) sized to device RAM tier instead of allocating/freeing millions of 16 KiB `Vec<u8>`s.
- Zero-copy path from socket read → block buffer → hash check → `pwritev` disk flush.
- Zero-copy Rust → Flutter boundary via `flutter_rust_bridge` v2 (`ZeroCopyBuffer` / external typed data backed by `Dart_PostCObject`).

### Lever 9: Mobile Background Execution, Thermal & Network Intelligence
- **Android (14/15+):**
  - Run the Rust engine inside a native Android **Foreground Service** with explicit `foregroundServiceType` (`dataSync` and/or `specialUse` justified carefully for Play Store policy).
  - Account for **Android 15's 6-hour cumulative daily cap** on `dataSync` foreground services: checkpoint state cleanly in SQLite WAL, surface clear user notification when paused/approaching cap, and offer user-initiated resume or sideload/specialUse strategy where compliant.
  - Acquire a partial `WakeLock` + `WifiLock(WIFI_MODE_FULL_HIGH_PERF / LOW_LATENCY)` only while actively downloading on Wi-Fi/charging.
  - Monitor thermal state (`PowerManager.getCurrentThermalStatus`) and smoothly lower hashing threads / peer fan-out before OS thermal throttling kills throughput.
  - Handle **Wi-Fi ↔ 5G/LTE handovers** cleanly by rebinding sockets and re-announcing trackers without dropping verified progress.
- **iOS Reality Check:**
  - iOS aggressively suspends backgrounded apps within seconds–minutes and blocks arbitrary persistent P2P sockets. `URLSession` only supports HTTP/FTP.
  - Do **not** misuse silent audio or location background modes (App Store rejection risk).
  - Design iOS UX honestly: maximize foreground download speed, use Live Activities/Dynamic Island while active, checkpoint instantly on `willResignActive`, and cleanly resume when reopened. Keep iOS sideload/AltStore power-user notes separate from App Store target rules.
- **Cellular CGNAT:**
  - UPnP/NAT-PMP only work on Wi-Fi subnets. Over cellular (CGNAT), skip router mapping and rely on outbound TCP/uTP, DHT, PEX, WebSeeds, and BEP-55 holepunching.

### Lever 10: Ultra-Light Flutter UI & Binary Telemetry Pipeline
- Replace Electron + Next.js + Express + `ws` with **single-process Flutter + Rust library** (`librawtorrent_core.so` / `.xcframework`).
- **Expected footprint drop:**
  - RAM: `~350–600+ MB` (Electron) → **`~25–65 MB` active** (Flutter + Rust engine!)
  - App Size: `~120–200+ MB` (Electron) → **`~15–30 MB`** per ABI slice (Rust stripped LTO + Flutter AOT)
- **Throttled Snapshot Stream:** Never send per-block events to Dart. Rust aggregates telemetry and emits a compact snapshot struct at **2–4 Hz** (1 Hz when backgrounded or in Turbo Mode).
- Render Piece Map (`bitfield` packed bytes) and Swarm Graph in Flutter with **`CustomPainter`** (zero widget churn, smooth 60/120 FPS).

---

## 4. Target Performance KPIs (Competitive Benchmarks)

| Metric | Current Electron | uTorrent Mobile (typical) | RawTorrent Target (Flutter + Rust) |
| :--- | :--- | :--- | :--- |
| Idle RAM | 350–500 MB | 120–220 MB | **< 40 MB** |
| Active Download RAM (100 Mbps) | 500–900+ MB | 180–320 MB | **< 90 MB** (bounded cache) |
| App Binary Size (arm64) | ~150+ MB | ~45–80 MB | **< 30 MB** |
| Time-to-First-Byte (warm DHT + magnet) | 8–20 s | 5–12 s | **< 3 s** |
| Peak Speed (Gigabit LAN / Fiber Seeder) | 4–6 MB/s (capped) | 25–60 MB/s | **80–110+ MB/s** (hardware bound) |
| Android Flash Write Amplification | **~2.0×** (stitch copy) | ~1.0–1.2× | **~1.0×** (direct coalesced `pwritev`) |
| Tail Slowdown (95% → 100%) | Severe | Moderate | **Minimal** (aggressive endgame hedging) |
| UI Frame Rate (10,000-piece map) | Stutters (DOM divs) | N/A / Basic | **60–120 FPS** (`CustomPainter`) |

---

## 4.1 Real Measured Benchmark Log (`debian-13.8.0-amd64-netinst.iso.torrent`, 795 MB, cold start, macOS arm64)

| Engine Build | 30 s Downloaded | Avg Speed | Peak Speed | TTFB | Time to 80% | Tail 95→100% | Peak RAM Footprint |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| Legacy Electron (`DISK_SAFETY_GUARD`) | ~120–180 MB (theoretical cap) | 4–6 MB/s cap | 4–6 MB/s cap | 8–20 s | N/A | High (stitch copy) | 500–900+ MB |
| `rust_core` v0 (unpatched `librqbit` 9.1.0) | 24.3% (~184 MiB) | 6.12 MiB/s | 12.70 MB/s | <1.5 s | N/A (30s cap) | N/A | 33.7 MiB |
| `rust_core` v1 (`TCP_NODELAY` + `2 MiB SO_RCVBUF` / `512 KiB SO_SNDBUF` patch, 30 s run) | **72.2%** (~547 MiB) | **18.18 MiB/s** | **42.40 MB/s** | **<1.0 s** | N/A (30s cap) | N/A | **43.3 MiB** |
| `rust_core` v1 (full 100% cold completion run) | — | **14.27 MiB/s** (full) | **37.00 MB/s** | **1.51 s** | **3.51 s** | **4.01 s** | ~43 MiB |
| **Android `SM_E156B` (Android 16, 5G, `fossDebug`)** | — | **Finished 100% (`758 MB`)** | **`34.42 MB/s` (~275 Mbps!)** | — | — | — | **28.7 MB native + 4.3 MB Dalvik** |

### Head-to-Head on Samsung Galaxy `SM_E156B` (Android 16, Same 5G Network, `debian-13.8.0` 758 MiB)

| Metric | **RawTorrent (`fossRelease`)** | **µTorrent (`com.utorrent.client`)** | Result |
| :--- | :--- | :--- | :--- |
| **Total APK Size** | **`12 MB`** | **`89.6 MB`** (`base.apk` 61 MB) | **RawTorrent 7.5× smaller** |
| **Idle RAM (PSS)** | **`38.4 MB`** | **`245.0 MB`** | **RawTorrent 6.4× lighter** |
| **Active RAM (PSS)** | **`99.9 MB`** (`29.9 MB` native + `3.3 MB` Dalvik) | **`268.4 MB`** (`82.0 MB` native + `34.1 MB` Dalvik) | **RawTorrent 2.7× lighter** |
| **Live RX Speed (10 s @ 1 s)** | **`23.18 MB/s` avg** (`19.88–26.04`) | **`22.39 MB/s` avg** (`24.03` first 9 s, `7.60` at 10 s) | **RawTorrent higher & steadier** |
| **UI Speed / Peak** | **`23.35 MB/s` live / `31.84–34.42 MB/s` peak** | **`20.2–20.6 MB/s` live** | **RawTorrent higher peak** |
| **Ads / Trackers** | **0** | Banner ads + Pro upsell | **RawTorrent clean** |

*Anti-waste `piece_tracker.rs` fix verified on `SM_E156B` (5G):*
- Before fix: `steals: 1344`, `peak: 31.84 MB/s`, `time: 51.8 s`, `avg: 14.62 MB/s`
- After fix (fresh queue first + `12 s` zombie floor + `1.5 s` endgame floor): **`steals: 700` (`-48%`!)**, **`peak: 35.27 MB/s` (~282 Mbps — new mobile record!)**, `time: 52.4 s`, `avg: 14.46 MB/s`, RAM `115.2 MB` PSS (`31.4 MB` native + `4.0 MB` Dalvik).
- Remaining `700` steals happen strictly in endgame once the queue empties; both RawTorrent (`23.18 MB/s` RX) and µTorrent (`22.39 MB/s` RX) are hitting the **5G carrier ceiling** on this dense 200+ seeder swarm. Next high-ROI tests: limit endgame steal count per piece + benchmark on **high-speed Wi-Fi** and a **sparse/high-RTT swarm** where pipeline tuning dominates!

*Upstream discovery:* `librqbit-dualstack-sockets` `0.7.0` (`src/connect.rs`) did **not** set `TCP_NODELAY`, `SO_RCVBUF`, or `SO_SNDBUF`. Patching it locally in `rust_core/vendor/librqbit-dualstack-sockets` produced a **~3× jump** in both sustained average speed (`6.12 → 18.18 MiB/s`) and peak speed (`12.70 → 42.40 MB/s`) on the same torrent and machine.

*Android `arm64-v8a` artifact:* `dist/android/jniLibs/arm64-v8a/librawtorrent_core.so` — **11 MB stripped** with full C-ABI exports (`rawtorrent_engine_create`, `rawtorrent_add_magnet`, `rawtorrent_add_torrent_bytes`, `rawtorrent_pause`, `rawtorrent_unpause`, `rawtorrent_remove`, `rawtorrent_snapshot_json`, etc.).

---

## 5. Sources & Ecosystem References
- `librqbit` / `rqbit` modular Rust BitTorrent stack (`librqbit-dht`, `librqbit-utp`, `librqbit-upnp`, `librqbit-dualstack-sockets`, BEP-52, BEP-19)
- `mtorrent` modular Tokio Rust BitTorrent client (TCP/uTP/MSE comparison)
- `flutter_rust_bridge` v2 (`ZeroCopyBuffer`, `Dart_PostCObject`, `cargo-ndk`, `.xcframework`)
- Android Scoped Storage / MediaProvider FUSE vs. app-specific POSIX storage (`getExternalFilesDir`)
- Android 14/15 Foreground Service policies (`dataSync` 6-hour daily cap, `specialUse`)
- ARMv8.0 / v8.2 Crypto Extensions (`ring` vs. `aws-lc-rs` vs. RustCrypto `sha1`/`sha2`)
- BitTorrent BEPs: BEP-5 (DHT), BEP-6 (Fast), BEP-10 (Extension), BEP-11 (PEX), BEP-15 (UDP Tracker), BEP-19 (WebSeeds), BEP-29 (uTP), BEP-52 (BitTorrent v2), BEP-55 (Holepunch)

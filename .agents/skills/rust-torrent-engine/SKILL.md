---
name: rust-torrent-engine
description: Build and optimize RawTorrent's native Rust BitTorrent engine (`rust_core`) built on `librqbit` crates with BDP-aware adaptive pipelining, coalesced async disk I/O, ARM64 hardware hashing, smart choking, and SQLite WAL persistence.
---

# Rust Torrent Engine Skill (`rust_core`)

Use this skill whenever creating, modifying, or tuning the native Rust BitTorrent engine.

## Core Stack
- **Base crates:** Modular `librqbit` family (`librqbit`, `librqbit-dht`, `librqbit-utp`, `librqbit-upnp`, `librqbit-dualstack-sockets`, `librqbit-peer-protocol`).
- **Async runtime:** `tokio` multi-thread runtime (keep network workers free from blocking disk I/O and CPU-heavy hashing).
- **Crypto:** `ring` (ARMv8.0 SHA-1 / ARMv8.2 SHA-256 hardware acceleration). Keep a cargo feature fallback for RustCrypto `sha1` + `sha2` with `asm` if cross-compiling without C toolchain.
- **Persistence:** `rusqlite` in `WAL` mode (`PRAGMA synchronous = NORMAL`).
- **Release profile:**
  ```toml
  [profile.release]
  opt-level = 3
  lto = "fat"
  codegen-units = 1
  strip = true
  ```

## High-Speed Rules (Must Preserve)
1. **BDP-Aware Adaptive Pipelining (AIMD)**
   - Compute per-peer target in-flight blocks (`16 KiB` each):
     `target = ceil((ema_bps * ema_rtt_sec / 16384.0) * 1.25)`
   - Respect peer's BEP-10 `reqq` limit and device-tier cap (e.g., 16–64 low RAM, 16–128 mid, 24–192 flagship, 24–256 desktop).
   - Start fast peers at 16–24 blocks; halve/backoff on timeout or BEP-6 `RejectRequest`.
   - Prioritize partially downloaded pieces to free slab memory and advertise `HAVE` quickly.
2. **Smart Transport (TCP vs. uTP)**
   - Keep dual-stack IPv4/IPv6 + both TCP and uTP enabled for reachability.
   - In `MaxTurbo` / unmetered Wi-Fi, prefer TCP when peers support both; keep uTP fallback for NAT / BEP-55 holepunch.
   - Tune `SO_RCVBUF`/`SO_SNDBUF` (512 KiB–2 MiB for high-speed links) and `TCP_NODELAY`.
3. **Aggressive Endgame & Hedging**
   - Enter endgame when remaining blocks fit in aggregate pipeline capacity.
   - Hedge stalled blocks pending `> 2.5 × peer P95 RTT` to faster unchoked peers; emit `CANCEL` immediately on winner receipt.
   - Periodically evict zero-goodput choked peers so fresh DHT/PEX peers get slots.
4. **Healthy Reciprocity (No 1 B/s Bug)**
   - Never hard-zero upload during downloads on public swarms.
   - Dual-queue token bucket: control frames (`REQUEST`, `CANCEL`, `HAVE`, `INTERESTED`) always preempt upload payload bytes so ACKs never starve.
   - Default upload limit to ~70–80% of measured uplink (smaller cap on metered cellular).
5. **Coalesced Direct Disk I/O (1.0× Write Amplification)**
   - Write directly to target file offsets (sparse `ftruncate`; optional `fallocate`). Never write 1-file-per-piece + stitch copy.
   - Buffer incoming 16 KiB blocks in a bounded RAM slab pool (16/32/64/128 MB by device tier).
   - Flush contiguous runs sorted by offset using `pwrite`/`pwritev` on dedicated I/O threads.
6. **Hardware Crypto Off the Net Loop**
   - Never hash pieces inline on `tokio` network tasks. Dispatch completed pieces to a bounded verification pool (1–3 threads on mobile, 4 on desktop).
7. **Discovery Burst & Warm State**
   - Fire UDP (BEP-15) + HTTP trackers, DHT (BEP-5), PEX (BEP-11), LSD, and WebSeeds (BEP-19) in parallel on add.
   - Persist DHT routing table nodes and tracker RTT/yield scores in SQLite.
   - Skip UPnP/NAT-PMP when `NetworkContext` reports cellular/CGNAT.

## Security & Robustness Checklist
- Sanitize all file paths inside `.torrent` metadata (reject `..`, absolute paths, symlinks escaping `save_dir`).
- Enforce max bencode decode size and nesting depth.
- Validate BEP-52 hybrid hashes (both SHA-1 and SHA-256) when present.
- Test corrupted-piece detection, disk-full error handling, and clean resume after forced kill.

## Verification
- Run `cargo test` in `rust_core/`.
- Run throughput/memory loopback benchmark (`cargo bench` / `examples/bench_cli.rs`) after any scheduler, I/O, or crypto change.

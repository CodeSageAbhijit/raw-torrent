# RawTorrent Codebase Audit (Current Electron Architecture)

> Generated from a full repository scan before migrating from **Electron + Next.js + Node.js/WebTorrent** to **Flutter + native Rust mobile**.

## 1. Repository Inventory

| Area | Path | Size / Role |
| :--- | :--- | :--- |
| Desktop Shell | `electron/main.js`, `electron-builder.yml` | Spawns two Node.js child processes (Next.js standalone + Express backend) inside Electron 41 |
| Frontend UI | `app/`, `components/`, `lib/` (~360 KB) | Next.js 16 + React 19 + Tailwind CSS v4 + `d3-geo` / `react-simple-maps` |
| Static Assets | `public/vendor/webtorrent.min.js` (~236 KB total) | Unused/legacy vendored WebTorrent bundle plus default SVGs |
| Backend Daemon | `rawtorrent_backend/src/` (~528 KB) | Express 4 + `ws` + `webtorrent` 1.9.7 + `bittorrent-dht` + `bittorrent-tracker` + `bencode` |
| Unused / Legacy | `rawtorrent_backend/src/torrent/*` | Parallel hand-rolled `DownloadManager`, `dhtDiscovery`, `pex`, `tracker`, `handshake`, `messages`, `pieceManager` |
| Empty File | `allfileshas.txt` | 0 bytes (artifact left in root) |

### Frontend Routes (`app/`)
- `/` — Landing page (`app/page.tsx`) with `ParticleBackground` and terminal mockup
- `/dashboard` — Active torrents table, network overview cards, pause/resume/delete (`app/(dashboard)/dashboard/page.tsx`)
- `/add` — Drag/drop `.torrent` + magnet URI form (`app/(dashboard)/add/page.tsx`, `components/start-session-form.tsx`, `components/file-selection-modal.tsx`)
- `/torrent/[id]` — Main session inspector: stats, Piece Map, Swarm Graph, protocol log, Turbo Mode, seeding modal (`app/(dashboard)/torrent/[id]/torrent-session-view.tsx`)
- `/torrent/[id]/pieces` — Fullscreen Piece Map (`app/(dashboard)/torrent/[id]/pieces/page.tsx`)
- `/torrent/[id]/map` — Fullscreen Swarm Graph (`app/(dashboard)/torrent/[id]/map/page.tsx`)
- `/peer/[id]` — Peer details page (`app/(dashboard)/peer/[id]/page.tsx`, currently driven by `lib/mock-data.ts`)
- `/settings` — Connection, Bandwidth, Tracker, Extra Trackers, Performance, Presets (`app/(dashboard)/settings/page.tsx`)
- `/publish` — Placeholder ("Coming Soon", redirects to `/dashboard`)

### Backend API (`rawtorrent_backend/src/routes/`)
- `POST /torrent/parse`, `POST /torrent/start` (`ingest.routes.ts`)
- `GET /torrent/sessions`, `GET /torrent/sessions/:id`, `GET /torrent/sessions/:id/events` (`sessions.routes.ts`)
- `GET /torrent/sessions/:id/progress`, `/pieces`, `/peers`, `/download` (with HTTP Range streaming), `POST /open-folder` (`download.routes.ts`)
- `POST /torrent/sessions/:id/pause`, `/resume`, `/stop`, `/seeding`, `/reannounce`, `DELETE /torrent/sessions/:id` (`control.routes.ts`)
- `GET/POST /torrent/settings`, `GET /torrent/choose-directory` (`settings.routes.ts`)
- WebSocket `/ws` (`src/ws/socket.ts`) broadcasting JSON events from `eventBus.ts`

---

## 2. Critical Speed & Performance Bottlenecks Found

These are the concrete reasons the current Electron build cannot compete with uTorrent, qBittorrent, or native Rust engines:

### A. Hard-Coded Speed & Concurrency Ceilings
1. **`DISK_SAFETY_GUARD` hard-caps downloads at 4–6 MB/s** (`rawtorrent_backend/src/services/torrentService.ts`, lines 107–112):
   - `maxDownloadKb`: `4096` (≤8 GB RAM) or `6144` (>8 GB RAM) — literally caps throughput even on gigabit Wi-Fi/fiber!
   - `maxPeers`: `48` or `72`.
   - `maxRequestsPerPeer`: `8` or `12`. With 16 KB BitTorrent blocks, 12 requests in flight = **192 KB**. At 100 ms RTT, Bandwidth-Delay Product limits a single fast seeder to **1.92 MB/s**!
2. **Settings layer clamps even further** (`rawtorrent_backend/src/settings.ts`, lines 124–138):
   - `downloadLimit` clamped to `512–6144 KB/s` (contradicting the UI preset in `app/(dashboard)/settings/page.tsx` which advertises `12288 KB/s`!).
   - `maxPeers` clamped to `16–96` (UI preset shows `120–160`!).
   - `maxRequestsPerPeer` clamped to `4–12` (UI preset shows `20–24`!).

### B. Severe Disk I/O Bottlenecks & 2× Write Amplification
3. **One file per piece + strictly serialized write queue** (`rawtorrent_backend/src/services/pieceFileStore.ts`):
   - Stores every piece as `pieces/piece_<index>.bin` (inode explosion on mobile flash: a 10 GB torrent with 256 KB pieces = ~40,000 tiny files).
   - `this.writeQueue = this.writeQueue.then(...)` forces strictly **1-at-a-time** `fs.writeFile` calls.
   - `get()` calls synchronous `fs.existsSync`, spawns a `ReadStream`, and runs `Buffer.concat` on every read.
4. **Full second write pass on completion** (`pieceFileStore.ts`, `stitchPieceFiles`):
   - After hitting 100%, it reads every `piece_*.bin` back into memory and writes the entire torrent payload a **second time** into final files — 2× flash wear, 2× peak storage, and massive UI stall at 99→100%.

### C. Protocol Bugs That Actively Tank Download Speed
5. **Upload choked to `1 byte/sec`** (`torrentService.ts`, lines 403–409 & 927–931):
   - To avoid WebTorrent's `speedo` treating `0` as unlimited, the backend sets `clientRef.uploadLimit = 1`.
   - In BitTorrent swarms, peers rank uploaders using tit-for-tat reciprocity. Uploading at 1 B/s gets your client choked/deprioritized by non-seeders and slows peer ramp-up dramatically.
6. **Aggressive forced `sequential` mode** (`torrentService.ts`, lines 346–348 & 369–371):
   - Switches to sequential when `speedMbps < 1.5`, `sparseSwarm`, or torrent `> 4 GB`. That hurts rarest-first piece diversity and delays swarm reciprocal exchanges.
7. **Global client mutation across sessions** (`torrentService.ts`, lines 383–394 & 901–922):
   - `tuneAdaptiveWebTorrent` mutates shared `client.maxConns`, `client.downloadLimit`, and `client.uploadLimit` from whichever torrent ticks last.
8. **No BDP-aware pipelining, no explicit endgame duplicate-request hedging, no BitTorrent v2 (BEP-52), no BEP-19 WebSeeds**.

### D. Runtime, Memory & Architecture Overhead
9. **Triple process stack**:
   - Electron Chromium shell + Next.js standalone Node server + Express/WebTorrent Node server = **~350–600+ MB idle RAM** and **120–200+ MB installer**.
10. **Single-threaded JS event loop & GC pressure**:
    - `webtorrent` runs packet parsing, bencoding, SHA-1 checks, and socket callbacks inside V8. Under high throughput, GC pauses spike latency and drop socket read responsiveness.
11. **CPU busy-wait loop on disk writes** (`rawtorrent_backend/src/services/fileStorageService.ts`, lines 92–96):
    - `while (Date.now() < end) {}` blocks the entire Node.js event loop during rename retry backoff.
12. **High-frequency JSON telemetry over WebSocket**:
    - `snapshotTimer` runs every 1 s scanning bitfields (`updatePieceStatesInPlace`), scanning wires, writing JSON to disk every 5 s, and broadcasting `JSON.stringify` payloads to every WS client.
13. **In-memory-only session persistence** (`rawtorrent_backend/src/services/persistenceService.ts`):
    - Sessions, user indices, and events live only in JS `Map`s; only resumable pointers survive restarts via `resumable-sessions.json`.
14. **Duplicate / dead code & dependency mismatches**:
    - Root `package.json` depends on `webtorrent: ^2.8.5` while backend uses `webtorrent: ^1.9.7` (+ unused `public/vendor/webtorrent.min.js`).
    - Hand-rolled `DownloadManager`, `dhtDiscovery.ts`, `pex.ts`, `tracker.ts`, `handshake.ts`, `messages.ts` are bypassed by `webtorrent` (`getDownloadManager` literally returns `undefined`).
    - `rawtorrent_backend/package.json` pairs `express: ^4.21.2` with `@types/express: ^5.0.0`.
    - `server.ts` CORS only allows `localhost:3000` / `127.0.0.1:3000`, whereas `electron/main.js` assigns random ephemeral ports and waits a blind `setTimeout(..., 2000)` before opening the window.
    - `interactive-map.tsx` fetches `world-atlas@2/countries-110m.json` from jsDelivr CDN at runtime (breaks offline).

---

## 3. Asset Reuse Matrix (Electron → Flutter + Rust)

| Component / Feature | Decision | Notes for Flutter + Rust |
| :--- | :--- | :--- |
| Visual Design System (`app/globals.css`) | **REUSE & REFINE** | Port exact HSL tokens (crimson primary, amber accent, neutral dark/light surfaces, monospace telemetry style) into Flutter `ThemeData` |
| Brand Identity ("RawTorrεnt", lightning icon, Turbo Mode aesthetic) | **REUSE & REFINE** | Keep sleek animated Turbo Mode badge, convert CSS shimmer/pulse into GPU-lightweight Flutter animations (respecting reduced-motion & battery) |
| Dashboard (`dashboard/page.tsx`) | **REUSE & UPGRADE** | Mobile card list with swipe actions (pause/resume/delete), live global ↓/↑ sparkline, active peer pill, filter tabs (All / Active / Completed / Paused) |
| Add Torrent (`start-session-form.tsx` + `file-selection-modal.tsx`) | **REUSE & UPGRADE** | Mobile bottom sheet / modal, clipboard magnet auto-detect, Android/iOS intent & share-sheet handler, `.torrent` picker, file priority & selective download |
| Torrent Session Detail (`torrent-session-view.tsx`) | **REUSE & UPGRADE** | Tabbed mobile view: **Overview** (speed chart, ETA, piece summary), **Pieces** (Canvas `CustomPainter`), **Peers** (sortable list + flags), **Files**, **Protocol Log** (live ring buffer, Turbo pauses verbose logs) |
| Fullscreen Piece Map (`piece-grid.tsx`) | **REUSE & UPGRADE** | Replace thousands of DOM `<div>`s with single-pass `CustomPainter` bitmap/rect grid supporting pinch-zoom & tap inspection (120 FPS even for 50,000+ pieces!) |
| Fullscreen Swarm Graph (`peer-graph.tsx`) | **REUSE & UPGRADE** | Replace SVG DOM with `CustomPainter` concentric ring graph + pan/zoom + tap-to-pin peer card |
| Geo Map (`interactive-map.tsx`) | **UPGRADE (Optional)** | Bundle lightweight offline GeoJSON / topo asset + local MaxMind-style DB optional plugin — never depend on CDN for core UX |
| Peer Detail (`peer/[id]/page.tsx`) | **UPGRADE** | Wire to **real Rust telemetry** (client ID, transport TCP/uTP, encryption, RTT, inflight pipeline depth, choke flags, piece availability) instead of `mock-data.ts` |
| Settings (`settings/page.tsx`) | **REUSE & FIX** | Remove misleading `DISK_SAFETY_GUARD` mismatch; expose real Rust knobs: Mobile Battery Mode, Wi-Fi Only, Speed Presets (Balanced / High-Speed / Max Turbo), Custom Trackers, Port, Storage Location |
| Publish / Create Torrent (`publish/page.tsx`) | **DEFER (Phase 5/6)** | Implement native Rust `.torrent` v1/v2 creator with hardware-accelerated hashing |
| Electron, Next.js, Express, `ws`, `webtorrent`, `mock-data.ts` | **DROP** | Completely replaced by Flutter + `flutter_rust_bridge` v2 + native Rust (`librqbit` tuned core) |

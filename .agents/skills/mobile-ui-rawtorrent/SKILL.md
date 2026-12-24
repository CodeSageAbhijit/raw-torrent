---
name: mobile-ui-rawtorrent
description: Build RawTorrent's mobile-first Flutter UI reusing the original crimson/amber/obsidian design system from `app/globals.css`, with 60/120 FPS `CustomPainter` Piece Map and Swarm Graph, Turbo Mode UX, and zero-jank telemetry.
---

# RawTorrent Mobile UI Skill (Flutter)

Use this skill when designing, theming, or building screens and widgets in `app_flutter/`.

## Design System Tokens (Ported from `app/globals.css`)
Keep RawTorrent's sharp, developer-first protocol aesthetic:

| Token | Dark (Default) | Light | Usage |
| :--- | :--- | :--- | :--- |
| `background` | `HSL(0, 0%, 3.9%)` | `HSL(0, 0%, 100%)` | Scaffold background |
| `card` | `HSL(0, 0%, 5.5%)` | `HSL(0, 0%, 100%)` | Session cards, sheets |
| `primary` | `HSL(0, 72%, 58%)` | `HSL(0, 72%, 51%)` | Complete pieces, primary CTA, Turbo active glow |
| `accent` | `HSL(24, 95%, 58%)` | `HSL(24, 95%, 53%)` | Downloading highlights, request tags |
| `secondary` | `HSL(0, 0%, 12%)` | `HSL(0, 0%, 96.1%)` | Pending pieces, chips, input fills |
| `border` | `HSL(0, 0%, 14.9%)` | `HSL(0, 0%, 89.8%)` | Crisp 1 px hairline borders |
| `mutedForeground` | `HSL(0, 0%, 63.9%)` | `HSL(0, 0%, 45.1%)` | Metadata labels |
| `verifiedGreen` | `HSL(145, 70%, 45%)` | `HSL(145, 70%, 40%)` | Verified pieces & `verify` logs |
| `downloadingYellow` | `HSL(35, 95%, 52%)` | `HSL(35, 95%, 45%)` | Active piece fetches |

Typography:
- UI font: Clean geometric sans (e.g., Inter / Geist / system default).
- Telemetry font: **Monospace with tabular numerals** (`FontFeature.tabularFigures()`) for speeds, ETA, bytes, peer IPs, hashes, and piece counts so numbers never jitter horizontally!

## Navigation & Core Screens
1. **Bottom Navigation Shell:** `Torrents` (Dashboard), primary `+` FAB (Add Sheet), `Settings`.
2. **Dashboard:**
   - Top bar with live global ↓/↑ speed pill & compact sparkline.
   - Filter chips: `All`, `Active`, `Paused`, `Completed`.
   - Swipeable session cards (Pause/Resume, Delete confirmation) showing progress bar, ↓/↑ rate, peers, ETA, and status badge.
3. **Add Sheet (Magnet / `.torrent`):**
   - Auto-detect magnet URI on clipboard (one-tap paste chip).
   - `.torrent` file picker + parsed file checklist (selective download with live total size).
   - Storage indicator explaining "Fast Private Storage → Export to Downloads on Complete" (Android).
4. **Torrent Detail (`/torrent/:id`):**
   - Persistent **Turbo Mode** pill in app bar (respects `MediaQuery.disableAnimations` for accessibility/battery!).
   - Segmented tabs: `Overview`, `Pieces`, `Peers`, `Files`, `Logs`.
   - Keep **overview snappy**: speed sparkline, ETA, piece summary bar, active peers, Play/Pause/Reannounce/Export actions.
5. **Fullscreen Piece Map (`/torrent/:id/pieces`):**
   - **Never** use thousands of `Container` widgets or `GridView` items.
   - Use a single **`CustomPainter`** drawing directly from packed `Uint8List` bitfield + active-pieces overlay inside an `InteractiveViewer` (pinch-zoom + tap hit-test). Target: 120 FPS at 50,000+ pieces!
6. **Fullscreen Swarm Graph (`/torrent/:id/swarm`):**
   - Port `components/peer-graph.tsx` concentric ring layout to **`CustomPainter`**.
   - Stage colors: `0=muted (seen)`, `1=accent (handshake)`, `2=primary (unchoked)`, `3=yellow (fetching)`, `4=green (verified)`.
   - Tap node to pin bottom-sheet peer card; link straight to `/peer/:key`.
7. **Peer Detail (`/peer/:key`):**
   - Always backed by real Rust telemetry (never mock data): client string, transport (`TCP`/`uTP`), encryption, RTT, pipeline depth, goodput ↓/↑, flags, pieces owned.
8. **Settings:**
   - Speed Presets: `Eco`, `Balanced`, `High-Speed`, `Max Turbo` (values MUST exactly match Rust defaults — no misleading mismatches!).
   - Mobile toggles: `Wi-Fi Only`, `Pause on Low Battery`, `Thermal Protection`, `Auto-Export to Downloads`.
   - Custom Trackers manager + Port + Cache size tier.

## Performance Rules
- Wrap independent high-frequency widgets (speed numbers, sparkline, piece canvas) in `RepaintBoundary`.
- Avoid `Opacity` / heavy `BackdropFilter` blur animations over live canvases on mobile GPUs.
- Keep rebuilds scoped to small selectors/providers — updating 1 torrent's speed must not rebuild the whole screen tree.
- Never fetch map tiles/GeoJSON from external CDNs for core UI.

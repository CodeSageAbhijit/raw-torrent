---
name: android-ios-torrent-ops
description: Handle mobile OS realities for BitTorrent clients: Android Scoped Storage FUSE/SAF bypass, ForegroundService types & Android 15 6-hour cap, WakeLock/WifiLock, Wi-Fi/5G handover, CGNAT, thermal throttling, and iOS background lifecycle.
---

# Android & iOS Torrent Operations Skill

Use this skill when working in `app_flutter/android/`, `app_flutter/ios/`, storage export logic, background services, or `NetworkContext` handling.

## Android Rules

### 1. Scoped Storage — Beat the FUSE/SAF Bottleneck
- **Why:** On Android 11+, writing random 16 KiB torrent blocks directly into `/sdcard/Download` goes through userspace **MediaProvider FUSE** (severe context-switch overhead, caps speeds around ~20–50 MB/s). SAF (`content://` `ParcelFileDescriptor`) is even slower.
- **Required pattern:**
  1. Download all active torrents directly into **app-specific external storage** (`context.getExternalFilesDir("torrents")`), which bypasses FUSE and gives full native POSIX UFS 3.1/4.0 speed.
  2. On torrent completion (or user tap), **export/move sequentially** to the user's chosen public directory (`Downloads/RawTorrent/`) via `MediaStore`.
  3. Only use `MANAGE_EXTERNAL_STORAGE` in non-Play-Store sideload builds if ever needed — never depend on it for Play Store builds.

### 2. Foreground Service Compliance (Android 14 / 15+)
- Always declare an explicit `foregroundServiceType` in `AndroidManifest.xml` (e.g., `dataSync`; document `specialUse` carefully if used for Play Store review).
- Show a persistent, low-noise notification with ↓/↑ speed, active count, ETA, and **Pause / Resume** actions.
- **Android 15 6-hour cumulative cap (`dataSync`):**
  - Handle `Service.onTimeout(startId, fgsType)` gracefully: pause active torrents cleanly, checkpoint SQLite WAL, release locks, and notify the user with a tap-to-resume action.
  - Never swallow timeout exceptions (OS will force-crash the process).

### 3. Locks, Power & Thermal Management
- Acquire partial `PowerManager.WakeLock` + `WifiManager.WifiLock` **only** while ≥1 torrent is actively transferring; release immediately on pause/stop/complete.
- Subscribe to `PowerManager.OnThermalStatusChangedListener` and push thermal state to Rust `update_network_context()`.
- Respect `BatteryManager` / user "Charge-only Turbo" and "Pause below X% battery" settings.

### 4. Connectivity & CGNAT
- Listen to `ConnectivityManager.NetworkCallback`:
  - Enforce **Wi-Fi Only** immediately on switching to metered cellular.
  - On Wi-Fi ↔ 5G/LTE handover, notify Rust to rebind listening sockets and trigger tracker reannounce.
  - On cellular (CGNAT), disable UPnP/NAT-PMP attempts; rely on outbound TCP/uTP, DHT, PEX, WebSeeds, and BEP-55 holepunching.

### 5. Deep Links & Intents
- Handle `android.intent.action.VIEW` for `magnet:` scheme and `application/x-bittorrent` MIME type (`.torrent` files) cleanly into the Add Sheet.

## iOS Rules
- **Reality:** iOS suspends backgrounded apps within seconds–minutes and does not allow persistent background P2P sockets (`URLSession` supports HTTP/FTP only).
- **Do NOT** misuse silent audio loops or location background modes (App Store rejection).
- Checkpoint engine state immediately in `applicationWillResignActive` / `sceneDidEnterBackground`.
- Flush dirty slab cache buffers before suspension completes so zero verified bytes are lost.
- Maximize foreground download speed; display live progress via Live Activities / Dynamic Island while active and clean resume notification/prompt when reopened.
- Keep `magnet:` URL scheme and `.torrent` document type handlers wired in `Info.plist`.

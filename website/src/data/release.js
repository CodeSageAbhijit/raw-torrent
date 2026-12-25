export const REPO_URL = 'https://github.com/CodeSageAbhijit/raw-torrent';
export const RELEASES_URL = `${REPO_URL}/releases`;
export const PORTFOLIO_URL = 'https://abhijit-kad.dev';
export const APP_VERSION = 'v0.2.2';

export const TRUST_PILLARS = [
  {
    title: 'Zero ads or account',
    desc: 'Open RawTorrent and start downloading immediately. No sign-ups, no sponsored torrents, no Pro upsells.',
  },
  {
    title: 'Zero background bloat',
    desc: 'No lingering tray process, no idle Android notification, and automatic seeding shutdown when you close the app.',
  },
  {
    title: 'Open source & native Rust',
    desc: 'One audited rust_core engine compiles straight to ARM64 Android JNI, Apple Silicon macOS, and Windows x64.',
  },
];

export const PLATFORMS = [
  {
    id: 'macos',
    name: 'macOS',
    tag: 'Apple Silicon',
    arch: 'arm64',
    size: '~11.5 MB dmg',
    os: 'macOS 13.0+',
    stack: 'GPUI 0.3 · Metal',
    color: '#FA243C',
    downloadUrl: `${RELEASES_URL}/latest/download/RawTorrent-macOS-arm64.dmg`,
    filename: 'RawTorrent-macOS-arm64.dmg',
    downloadLabel: 'Download .dmg',
    note: 'Direct download · 21 MB .app · ~79 MB RAM',
    highlights: [
      'Pure Metal-accelerated GPUI shell — zero Chromium, zero WebView',
      'Multipage Apple-inspired interface with smooth audio feedback',
      'Interactive 10-reel protocol guide with 2-line TCP handshake diagram',
      'Selective sub-file downloads, Remove vs Delete, and strict exit on close',
    ],
  },
  {
    id: 'windows',
    name: 'Windows',
    tag: 'Windows x64',
    arch: 'x86_64',
    size: '~25 MB exe',
    os: 'Windows 10 / 11 (64-bit)',
    stack: 'GPUI 0.3 · rust_core',
    color: '#FF6B4A',
    downloadUrl: `${RELEASES_URL}/latest/download/rawtorrent-desktop-windows-x64.exe`,
    filename: 'rawtorrent-desktop-windows-x64.exe',
    downloadLabel: 'Download .exe',
    note: 'Direct download · Native x64 · Zero console window',
    highlights: [
      'Exact same Rust engine, layout, and features as the macOS build',
      'Embedded multi-resolution icon, native .torrent picker & Explorer links',
      'UI Off Mode (#000000 minimal view), sub-file selector & Windows MCI audio',
      'Strict exit on close — zero background seeding when idle',
    ],
  },
  {
    id: 'android',
    name: 'Android',
    tag: 'ARM64 APK',
    arch: 'arm64-v8a',
    size: '30.8 MB apk',
    os: 'Android 7.0+ (API 24+)',
    stack: 'Flutter · rust_core JNI',
    color: '#30D158',
    downloadUrl: `${RELEASES_URL}/latest/download/rawtorrent-android-arm64.apk`,
    filename: 'rawtorrent-android-arm64.apk',
    downloadLabel: 'Download .apk',
    note: 'Direct download · POSIX-first storage bypasses FUSE',
    highlights: [
      'Writes directly to app-specific POSIX storage before optional export',
      'Notification appears only while downloading — gone immediately when idle',
      'True UI Off Mode releases Flutter/GPU overhead while Rust finishes',
      '10 neural-voiced reels, selective sub-files & battery/Wi-Fi safeguards',
    ],
  },
];

export const COMPARISON_ROWS = [
  {
    feature: 'Idle RAM (Android PSS)*',
    raw: '38.4 MB (6.4× lighter)',
    utorrent: '245.0 MB (ad SDKs)',
    libre: '~80–120 MB (ref.)',
  },
  {
    feature: 'Active RAM (Android PSS)*',
    raw: '99.9 MB (2.7× lighter)',
    utorrent: '268.4 MB',
    libre: '~140–220 MB (ref.)',
  },
  {
    feature: 'Peak Download Speed*',
    raw: '35.27 MB/s mobile · 42.40 MB/s Mac',
    utorrent: '24.03 MB/s RX (20.6 MB/s UI)',
    libre: '~18–26 MB/s (SAF/FUSE var.)',
  },
  {
    feature: 'Sustained Avg RX (5G)*',
    raw: '23.18 MB/s (steady)',
    utorrent: '22.39 MB/s (dips to 7.6)',
    libre: '~16–22 MB/s (ref.)',
  },
  {
    feature: 'Desktop Size (zipped)',
    raw: '11.0 MB Win · 11.5 MB Mac',
    utorrent: 'Ad-bundled installer',
    libre: 'Android only',
  },
  {
    feature: 'Desktop Memory Footprint',
    raw: '~79 MB (GPUI + Metal)',
    utorrent: 'High (embedded ad WebViews)',
    libre: 'Android only',
  },
  {
    feature: 'Download Engine',
    raw: 'Pure Rust (librqbit + Tokio)',
    utorrent: 'Proprietary C++ + ad layers',
    libre: 'jlibtorrent (C++ / JNI)',
  },
  {
    feature: 'Ads, Tracking & Upsells',
    raw: 'None — 100% open & clean',
    utorrent: 'Banner ads + Pro prompts',
    libre: 'None (FOSS)',
  },
  {
    feature: 'Android FUSE Overhead',
    raw: 'Bypassed (POSIX-first)',
    utorrent: 'Often hits SAF/FUSE',
    libre: 'Hits FUSE with SAF',
  },
  {
    feature: 'Idle Notification & Seeding',
    raw: 'Hidden · stops on close',
    utorrent: 'Persistent tray/notification',
    libre: 'Persistent service',
  },
  {
    feature: 'In-App Auto-Updater',
    raw: 'SHA-256 verified + rollback',
    utorrent: 'Store / external installer',
    libre: 'F-Droid / Play Store',
  },
  {
    feature: 'UI Off Mode',
    raw: 'Yes (minimal #000000 mode)',
    utorrent: 'No',
    libre: 'No',
  },
];

export const COMPARISON_NOTE =
  '* RawTorrent and µTorrent Mobile figures were measured head-to-head on Galaxy SM_E156B (Android 16, 5G) on the same 758 MB swarm; Mac peak (42.40 MB/s) measured locally with rust_core. LibreTorrent figures are representative jlibtorrent/Android reference ranges (not yet run side-by-side on the same device).';

export const FAQ_ITEMS = [
  {
    q: 'Does RawTorrent keep seeding or show a notification after I close it?',
    a: 'No. On Android the foreground notification only exists while a download is actively running (never when paused, finished, or idle). Closing any platform with no active downloads stops seeding and exits completely.',
  },
  {
    q: 'Why build desktop with GPUI instead of Electron or Tauri?',
    a: 'GPUI renders directly on the GPU in native Rust with zero Chromium or WebView process. That drops the macOS bundle to 21 MB unpacked (11.5 MB zipped), Windows to 11.0 MB zipped, and RAM usage to ~79 MB while sharing the exact same rust_core crate as Android.',
  },
  {
    q: 'Can I download only specific files from a multi-file torrent?',
    a: 'Yes. On Android open any torrent and tap the Files pill. On macOS and Windows go to Live → Sub-Files. Check or uncheck individual files anytime and hit Apply.',
  },
  {
    q: 'How does UI Off Mode save battery and RAM?',
    a: 'On desktop it replaces the dashboard with a bare #000000 progress list at 1 Hz polling. On Android it leaves the native Rust foreground service downloading while flushing the Flutter UI when active downloads are running.',
  },
  {
    q: 'How does RawTorrent stay up to date?',
    a: 'All platforms check GitHub Releases on startup and verify every update with SHA-256 checksums before applying it directly inside the app — zero browser redirects, with automatic backup rollback on desktop.',
  },
  {
    q: 'Is RawTorrent really free with zero ads?',
    a: 'Yes. Completely open source on GitHub — zero ad SDKs, zero tracking, zero Pro paywall, and zero silent speed caps.',
  },
];

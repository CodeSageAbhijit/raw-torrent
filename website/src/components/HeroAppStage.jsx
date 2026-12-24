import React, { useEffect, useState } from 'react';
import { motion, AnimatePresence } from 'framer-motion';
import {
  ArrowLeft,
  Check,
  FileCode2,
  Folder,
  Github,
  Laptop,
  Lock,
  Monitor,
  Pause,
  Play,
  RotateCw,
  Smartphone,
  Star,
  Wifi,
  X,
} from 'lucide-react';
import { REPO_URL } from '../data/release';

const REPO_TREE = [
  { name: 'rust_core/', kind: 'dir', note: 'Pure Rust engine · librqbit + Tokio · BDP scheduler' },
  { name: 'app_desktop/', kind: 'dir', note: 'GPUI 0.3 · macOS Metal & Windows x64 MSVC' },
  { name: 'app_flutter/', kind: 'dir', note: 'Android Flutter · POSIX FUSE bypass · JNI' },
  { name: 'scripts/', kind: 'dir', note: 'cargo-ndk & macOS .app bundle packagers' },
  { name: 'AGENTS.md', kind: 'file', note: 'Architecture rules & repo conventions' },
  { name: '.github/workflows/', kind: 'dir', note: 'Automated Windows & macOS release builds' },
];

const MINI_FILES = [
  { name: 'Blender_4K_Open.mkv', size: '9.8 GB', on: true },
  { name: 'assets_pack.tar.zst', size: '2.4 GB', on: true },
  { name: 'unused_proxy.mp4', size: '1.6 GB', on: false },
];

export default function HeroAppStage({ activePlatform, onSelect }) {
  const [browserTab, setBrowserTab] = useState('app');
  const [uiOffDemo, setUiOffDemo] = useState(false);
  const [paused, setPaused] = useState(false);
  const [tick, setTick] = useState(0);
  const [eggToast, setEggToast] = useState(null);
  const [miniFiles, setMiniFiles] = useState(MINI_FILES);

  useEffect(() => {
    if (paused) return;
    const id = setInterval(() => setTick((t) => t + 1), 360);
    return () => clearInterval(id);
  }, [paused]);

  const showEgg = (msg) => {
    setEggToast(msg);
    setTimeout(() => setEggToast(null), 2400);
  };

  const speed = paused ? 0.0 : 54.2 + Math.sin(tick * 0.45) * 6.8;
  const pct = Math.min(99.4, 67.2 + ((tick * 0.35) % 31));
  const peers = 152 + ((tick * 3) % 26);

  const osTabs = [
    { id: 'macos', label: 'macOS', icon: Laptop },
    { id: 'windows', label: 'Windows', icon: Monitor },
    { id: 'android', label: 'Android', icon: Smartphone },
  ];

  return (
    <div className="w-full max-w-[820px] mx-auto">
      {/* OS switcher pills with animated crimson glow */}
      <div className="flex items-center justify-center gap-2 mb-5">
        {osTabs.map((t) => {
          const active = activePlatform === t.id;
          return (
            <motion.button
              key={t.id}
              type="button"
              whileHover={{ scale: 1.05, y: -1 }}
              whileTap={{ scale: 0.95 }}
              onClick={() => {
                onSelect(t.id);
                setBrowserTab('app');
                setUiOffDemo(false);
              }}
              className={`px-4 py-1.5 rounded-full text-xs font-bold transition-all ${
                active
                  ? 'bg-gradient-to-r from-[#FA243C] to-[#FF6B4A] text-white shadow-[0_0_24px_rgba(250,36,60,0.45)]'
                  : 'bg-surface border border-white/10 text-muted hover:text-ink hover:border-crimson/40'
              }`}
            >
              {t.label}
            </motion.button>
          );
        })}
      </div>

      {/* Android gets its authentic sleek rounded phone bezel! */}
      <AnimatePresence mode="wait">
        {activePlatform === 'android' ? (
          <motion.div
            key="android-phone"
            initial={{ opacity: 0, y: 18, scale: 0.96 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: -12, scale: 0.96 }}
            transition={{ duration: 0.3, ease: [0.16, 1, 0.3, 1] }}
            className="relative mx-auto max-w-[330px]"
          >
            <div className="absolute -inset-x-6 -bottom-4 h-36 rounded-full bg-mint/25 blur-[75px] pointer-events-none" />
            <div className="relative rounded-[42px] p-2.5 bg-[#191b24] border border-white/15 shadow-hero">
              {uiOffDemo ? (
                <div className="rounded-[33px] bg-black text-white p-5 min-h-[470px] flex flex-col justify-between text-left">
                  <div className="flex items-center justify-between pt-2">
                    <span className="font-mono text-[10px] tracking-[0.16em] uppercase text-white/45">UI Off · 1 Hz</span>
                    <button
                      type="button"
                      onClick={() => setUiOffDemo(false)}
                      className="btn-sheen px-3 py-1 rounded-full border border-white/25 text-[10px] font-bold hover:bg-white hover:text-black"
                    >
                      Restore
                    </button>
                  </div>
                  <div>
                    <div className="text-4xl font-extrabold tabular-nums">
                      {speed.toFixed(1)} <span className="text-sm text-white/60">MB/s</span>
                    </div>
                    <div className="text-[11px] font-mono text-white/55 mt-1">Blender_4K_Open.mkv · 12.2 GB</div>
                    <div className="mt-4 h-1.5 rounded-full bg-white/15 overflow-hidden">
                      <div className="h-full bg-white rounded-full transition-all duration-300" style={{ width: `${pct}%` }} />
                    </div>
                    <div className="mt-2 flex justify-between font-mono text-[10px] text-white/45 tabular-nums">
                      <span>{pct.toFixed(1)}%</span>
                      <span>ETA 1m 08s</span>
                    </div>
                  </div>
                  <div className="font-mono text-[10px] text-white/35 text-center">
                    Flutter UI flushed · Rust keeps flying.
                  </div>
                </div>
              ) : (
                <div className="rounded-[33px] overflow-hidden bg-[#0a0b10] border border-white/10 p-4 text-left min-h-[470px] flex flex-col justify-between">
                  <div>
                    {/* Status bar (zero idle notification!) */}
                    <div className="flex items-center justify-between text-[11px] font-mono text-white/60 px-2 pb-3">
                      <span>9:41</span>
                      <div className="w-16 h-4 rounded-full bg-black border border-white/10" />
                      <span className="inline-flex items-center gap-1">
                        <Wifi className="w-3 h-3" /> 100%
                      </span>
                    </div>

                    <div className="flex items-center justify-between mb-3.5">
                      <div className="flex items-center gap-2">
                        <img src="/logo.png" alt="RawTorrent" className="w-7 h-7 rounded-lg" />
                        <span className="font-extrabold text-sm">RawTorrent</span>
                      </div>
                      <span className="px-2 py-0.5 rounded-full bg-mint/15 border border-mint/40 text-mint text-[9.5px] font-bold">
                        POSIX • FAST
                      </span>
                    </div>

                    {/* Live streaming card */}
                    <div className="rounded-2xl p-4 bg-gradient-to-br from-[#FA243C] via-[#e13c4f] to-[#6d1223] shadow-lg">
                      <div className="flex items-center justify-between text-[10px] font-bold uppercase tracking-widest text-white/80">
                        <span>{paused ? 'PAUSED' : '12.2 GB LIVE'}</span>
                        <span className="tabular-nums">{peers} peers</span>
                      </div>
                      <div className="text-3xl font-extrabold tabular-nums mt-1 text-white">
                        {speed.toFixed(1)} <span className="text-sm font-bold opacity-85">MB/s</span>
                      </div>
                      <div className="mt-3 h-1.5 rounded-full bg-black/30 overflow-hidden">
                        <motion.div
                          animate={{ width: `${pct}%` }}
                          transition={{ duration: 0.3 }}
                          className="h-full rounded-full bg-white"
                        />
                      </div>
                      <div className="mt-1.5 flex justify-between text-[10px] font-mono text-white/85 tabular-nums">
                        <span>{pct.toFixed(1)}%</span>
                        <span>{paused ? '0 idle notifications' : '1m 08s left'}</span>
                      </div>
                    </div>

                    {/* Live Piece Map */}
                    <div className="mt-3 rounded-2xl bg-surface2/95 border border-white/[0.08] p-3">
                      <div className="flex items-center justify-between text-[10.5px] font-bold mb-2">
                        <span className="text-white/85">Live Piece Map</span>
                        <span className="font-mono text-[9.5px] text-mint">SHA Verified</span>
                      </div>
                      <div className="grid grid-cols-12 gap-[3px]">
                        {Array.from({ length: 36 }).map((_, i) => {
                          const w = (i + (paused ? 0 : tick * 2)) % 15;
                          const done = i < Math.floor(36 * (pct / 100));
                          const busy = !done && w > 10 && !paused;
                          return (
                            <div
                              key={i}
                              className="h-2.5 rounded-[2px] transition-colors duration-200"
                              style={{
                                backgroundColor: done ? '#30D158' : busy ? '#FF9F0A' : 'rgba(255,255,255,0.12)',
                              }}
                            />
                          );
                        })}
                      </div>
                    </div>
                  </div>

                  {/* Phone bottom actions */}
                  <div className="mt-3 flex items-center gap-2">
                    <motion.button
                      type="button"
                      whileTap={{ scale: 0.94 }}
                      onClick={() => setPaused((p) => !p)}
                      className="btn-sheen flex-1 py-2.5 rounded-2xl bg-white text-black text-xs font-extrabold inline-flex items-center justify-center gap-1.5"
                    >
                      {paused ? <Play className="w-3.5 h-3.5 fill-black" /> : <Pause className="w-3.5 h-3.5 fill-black" />}
                      {paused ? 'Resume' : 'Pause'}
                    </motion.button>
                    <motion.button
                      type="button"
                      whileTap={{ scale: 0.94 }}
                      onClick={() => setUiOffDemo(true)}
                      className="btn-sheen px-4 py-2.5 rounded-2xl bg-crimson text-white text-xs font-extrabold"
                    >
                      UI Off
                    </motion.button>
                  </div>
                </div>
              )}
            </div>
          </motion.div>
        ) : (
          /* Desktop (macOS & Windows): compact 2-tab browser frame with hidden GitHub tab Easter Egg */
          <motion.div
            key={`desktop-${activePlatform}`}
            initial={{ opacity: 0, y: 18, scale: 0.97 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: -12, scale: 0.97 }}
            transition={{ duration: 0.3, ease: [0.16, 1, 0.3, 1] }}
            className="relative"
          >
            <div
              className="absolute -inset-x-6 -bottom-5 h-36 rounded-full blur-[80px] opacity-30 pointer-events-none transition-colors duration-500"
              style={{
                backgroundColor:
                  browserTab === 'github'
                    ? '#FF6B4A'
                    : activePlatform === 'windows'
                    ? '#FF9F0A'
                    : '#FA243C',
              }}
            />

            <div className="relative rounded-[18px] overflow-hidden border border-white/15 bg-[#f4f6fb] text-[#0f172a] shadow-hero text-left">
              {/* Browser tab bar */}
              <div className="h-10 px-3 bg-[#dfe4ee] flex items-center gap-2 border-b border-black/[0.08]">
                <div className="flex items-center gap-1.5 mr-1 shrink-0">
                  <span className="w-2.5 h-2.5 rounded-full bg-[#ff5f57]" />
                  <span className="w-2.5 h-2.5 rounded-full bg-[#febc2e]" />
                  <span className="w-2.5 h-2.5 rounded-full bg-[#28c840]" />
                </div>

                <button
                  type="button"
                  onClick={() => setBrowserTab('app')}
                  className={`inline-flex items-center gap-1.5 px-3 py-1 rounded-t-lg text-[11px] font-bold transition ${
                    browserTab === 'app'
                      ? 'bg-white text-[#0f172a] shadow-sm'
                      : 'text-black/55 hover:text-black hover:bg-white/40'
                  }`}
                >
                  <span className="w-2 h-2 rounded-full bg-[#30D158]" />
                  <span className="truncate max-w-[140px]">{activePlatform}-node · RawTorrent</span>
                  {browserTab === 'app' && <X className="w-3 h-3 opacity-40" />}
                </button>

                <button
                  type="button"
                  onClick={() => {
                    setBrowserTab('github');
                    showEgg('Easter egg found: hidden GitHub tab!');
                  }}
                  className={`inline-flex items-center gap-1.5 px-3 py-1 rounded-t-lg text-[11px] font-bold transition ${
                    browserTab === 'github'
                      ? 'bg-white text-[#0f172a] shadow-sm'
                      : 'text-black/55 hover:text-black hover:bg-white/40'
                  }`}
                >
                  <Github className="w-3 h-3" />
                  <span className="hidden sm:inline">CodeSageAbhijit/raw-torrent</span>
                  <span className="sm:hidden">GitHub</span>
                </button>
              </div>

              {/* URL bar */}
              <div className="h-9 px-3 bg-white flex items-center gap-2 border-b border-black/[0.07]">
                <ArrowLeft className="w-3.5 h-3.5 text-black/30" />
                <RotateCw
                  className="w-3.5 h-3.5 text-black/40 cursor-pointer hover:text-crimson hover:rotate-180 transition-all duration-500"
                  onClick={() => showEgg('Refreshed swarm · 192 blocks pipelined!')}
                />
                <div className="flex-1 h-6 px-3 rounded-md bg-[#f5f3f4] border border-black/[0.06] flex items-center gap-1.5 font-mono text-[11px] text-[#b91c30] truncate">
                  <Lock className="w-3 h-3 shrink-0 opacity-70" />
                  <span className="truncate">
                    {browserTab === 'github'
                      ? 'https://github.com/CodeSageAbhijit/raw-torrent'
                      : `rawtorrent://${activePlatform}.local/swarm/blender-4k-12gb`}
                  </span>
                </div>
                <Star
                  className="w-3.5 h-3.5 text-black/35 hover:text-amber hover:scale-110 cursor-pointer transition"
                  onClick={() => showEgg('Bookmarked RawTorrent ★')}
                />
              </div>

              <AnimatePresence>
                {eggToast && (
                  <motion.div
                    initial={{ opacity: 0, y: -10 }}
                    animate={{ opacity: 1, y: 0 }}
                    exit={{ opacity: 0, y: -10 }}
                    className="absolute top-[84px] left-1/2 -translate-x-1/2 z-40 px-3.5 py-1 rounded-full bg-[#0f172a] text-white text-[11px] font-bold shadow-xl border border-white/15"
                  >
                    {eggToast}
                  </motion.div>
                )}
              </AnimatePresence>

              <AnimatePresence mode="wait">
                {browserTab === 'github' ? (
                  <motion.div
                    key="github"
                    initial={{ opacity: 0, y: 8 }}
                    animate={{ opacity: 1, y: 0 }}
                    exit={{ opacity: 0, y: -6 }}
                    transition={{ duration: 0.22 }}
                    className="bg-white p-5 sm:p-6 min-h-[340px]"
                  >
                    <div className="flex flex-wrap items-center justify-between gap-3 pb-4 border-b border-black/[0.08]">
                      <div className="flex items-center gap-2 text-sm">
                        <Github className="w-4 h-4 text-black/80" />
                        <span className="text-black/65 font-medium">CodeSageAbhijit</span>
                        <span className="text-black/30">/</span>
                        <span className="font-extrabold text-[#FA243C]">raw-torrent</span>
                        <span className="px-2 py-0.5 rounded-full text-[10px] font-semibold bg-black/[0.05] text-black/60">
                          release
                        </span>
                      </div>
                      <a
                        href={REPO_URL}
                        target="_blank"
                        rel="noreferrer"
                        className="btn-sheen inline-flex items-center gap-1.5 px-3 py-1 rounded-lg border border-black/15 text-xs font-bold hover:bg-black/[0.04]"
                      >
                        <Star className="w-3.5 h-3.5" />
                        GitHub
                      </a>
                    </div>

                    <div className="grid grid-cols-1 md:grid-cols-12 gap-5 mt-5">
                      <div className="md:col-span-6 rounded-xl border border-black/[0.09] divide-y divide-black/[0.06] overflow-hidden">
                        {REPO_TREE.map((item) => (
                          <div
                            key={item.name}
                            className="px-3.5 py-2.5 flex items-center justify-between gap-3 hover:bg-[#fff5f6] transition text-xs"
                          >
                            <span className="inline-flex items-center gap-2 font-mono font-semibold text-[#0f172a] shrink-0">
                              {item.kind === 'dir' ? (
                                <Folder className="w-3.5 h-3.5 text-crimson/70 fill-crimson/15" />
                              ) : (
                                <FileCode2 className="w-3.5 h-3.5 text-black/40" />
                              )}
                              {item.name}
                            </span>
                            <span className="text-[10.5px] text-black/45 truncate text-right">{item.note}</span>
                          </div>
                        ))}
                      </div>

                      <div className="md:col-span-6 rounded-xl border border-black/[0.09] bg-[#fff5f6] p-5 flex flex-col justify-center">
                        <span className="text-[10px] font-mono uppercase tracking-[0.16em] text-[#FA243C] font-bold">
                          OPEN SOURCE · NATIVE RUST
                        </span>
                        <h4 className="text-base font-extrabold text-[#0f172a] mt-1.5">
                          Found the hidden GitHub tab?
                        </h4>
                        <p className="text-xs text-black/60 leading-relaxed mt-2">
                          One pure-Rust BitTorrent core powering Android (30.8 MB), macOS (21 MB), and Windows (11.0 MB zip) — zero ads, zero telemetry, zero Chromium.
                        </p>
                        <div className="flex flex-wrap gap-2.5 mt-4">
                          <a
                            href={REPO_URL}
                            target="_blank"
                            rel="noreferrer"
                            className="btn-sheen inline-flex items-center gap-1.5 px-3.5 py-2 rounded-lg bg-[#0f172a] text-white text-xs font-bold hover:bg-black"
                          >
                            <Star className="w-3.5 h-3.5" />
                            Star on GitHub
                          </a>
                          <button
                            type="button"
                            onClick={() => setBrowserTab('app')}
                            className="btn-sheen inline-flex items-center gap-1.5 px-3.5 py-2 rounded-lg border border-black/15 bg-white text-[#0f172a] text-xs font-bold hover:bg-black/[0.04]"
                          >
                            ← Back to Live Swarm
                          </button>
                        </div>
                      </div>
                    </div>
                  </motion.div>
                ) : uiOffDemo ? (
                  <motion.div
                    key="uioff-mini"
                    initial={{ opacity: 0 }}
                    animate={{ opacity: 1 }}
                    exit={{ opacity: 0 }}
                    className="bg-black text-white min-h-[340px] p-6 flex flex-col justify-between"
                  >
                    <div className="flex items-center justify-between">
                      <span className="font-mono text-[10px] tracking-[0.18em] uppercase text-white/45">
                        UI Off Mode · Pure #000000 · 1 Hz
                      </span>
                      <button
                        type="button"
                        onClick={() => setUiOffDemo(false)}
                        className="btn-sheen px-3 py-1 rounded-full border border-white/25 text-[11px] font-bold hover:bg-white hover:text-black"
                      >
                        Restore UI
                      </button>
                    </div>
                    <div className="my-auto">
                      <div className="text-4xl font-extrabold tabular-nums">
                        {speed.toFixed(1)} <span className="text-lg text-white/60">MB/s</span>
                      </div>
                      <div className="text-xs font-mono text-white/55 mt-1">
                        Blender_4K_Open.mkv · 12.2 GB · {peers} peers
                      </div>
                      <div className="mt-4 h-1.5 w-full rounded-full bg-white/15 overflow-hidden">
                        <div className="h-full bg-white rounded-full transition-all duration-300" style={{ width: `${pct}%` }} />
                      </div>
                      <div className="mt-2 flex justify-between font-mono text-[10px] text-white/45 tabular-nums">
                        <span>{pct.toFixed(1)}%</span>
                        <span>ETA 1m 08s</span>
                      </div>
                    </div>
                    <div className="font-mono text-[10px] text-white/35">
                      GPU canvas & animations flushed — Rust keeps flying.
                    </div>
                  </motion.div>
                ) : (
                  <motion.div
                    key={`app-${activePlatform}`}
                    initial={{ opacity: 0, scale: 0.985 }}
                    animate={{ opacity: 1, scale: 1 }}
                    exit={{ opacity: 0, scale: 0.985 }}
                    transition={{ duration: 0.25 }}
                    className="relative min-h-[340px] p-5 bg-gradient-to-br from-[#1f1016] via-[#0f1018] to-[#1a130e] text-white flex flex-col justify-between overflow-hidden"
                  >
                    <motion.div
                      animate={{ x: [0, 24, 0], y: [0, -16, 0] }}
                      transition={{ duration: 7, repeat: Infinity, ease: 'easeInOut' }}
                      className="absolute -top-12 right-12 w-56 h-56 rounded-full bg-crimson/25 blur-3xl pointer-events-none"
                    />

                    <div className="relative z-10 grid grid-cols-1 md:grid-cols-12 gap-4 items-start">
                      <div className="md:col-span-6 space-y-3">
                        <div className="rounded-xl p-4 bg-[#11131d]/90 border border-white/12 shadow-xl hover:border-crimson/40 transition-colors">
                          <div className="flex items-center justify-between text-[10px] font-mono text-white/60">
                            <span className="inline-flex items-center gap-1.5 text-mint">
                              <span className="w-1.5 h-1.5 rounded-full bg-mint animate-pulse" />
                              {paused ? 'PAUSED' : 'STREAMING 12.2 GB'}
                            </span>
                            <span className="tabular-nums">{peers} peers</span>
                          </div>
                          <div className="flex items-baseline justify-between mt-1.5">
                            <div className="text-2xl font-extrabold tabular-nums">
                              {speed.toFixed(1)} <span className="text-xs font-bold text-white/60">MB/s</span>
                            </div>
                            <span className="text-xs font-mono text-[#FF6B4A] tabular-nums">{pct.toFixed(1)}%</span>
                          </div>
                          <div className="mt-3 grid grid-cols-12 gap-[3px]">
                            {Array.from({ length: 24 }).map((_, i) => {
                              const w = (i + (paused ? 0 : tick * 2)) % 13;
                              const done = i < Math.floor(24 * (pct / 100));
                              const busy = !done && w > 8 && !paused;
                              return (
                                <div
                                  key={i}
                                  className="h-2.5 rounded-[2px] transition-colors duration-200"
                                  style={{
                                    backgroundColor: done ? '#30D158' : busy ? '#FF9F0A' : 'rgba(255,255,255,0.12)',
                                  }}
                                />
                              );
                            })}
                          </div>
                        </div>

                        <div className="rounded-xl px-3.5 py-2.5 bg-[#11131d]/85 border border-white/10 flex items-center justify-between hover:border-white/25 transition-colors">
                          <div className="flex items-center gap-2.5">
                            <img src="/logo.png" alt="" className="w-7 h-7 rounded-lg" />
                            <div>
                              <div className="text-[11px] font-bold leading-tight">Blender Open Movies 4K</div>
                              <div className="text-[10px] font-mono text-white/50">192 blocks · 2 MiB buffers</div>
                            </div>
                          </div>
                          <motion.button
                            type="button"
                            whileHover={{ scale: 1.12 }}
                            whileTap={{ scale: 0.9 }}
                            onClick={() => setPaused((p) => !p)}
                            className="w-7 h-7 rounded-full bg-white text-black flex items-center justify-center shrink-0"
                            aria-label={paused ? 'Resume' : 'Pause'}
                          >
                            {paused ? <Play className="w-3 h-3 fill-black" /> : <Pause className="w-3 h-3 fill-black" />}
                          </motion.button>
                        </div>
                      </div>

                      {/* Floating crisp light popup card */}
                      <motion.div
                        whileHover={{ y: -3, rotate: 0.4 }}
                        transition={{ duration: 0.25 }}
                        className="md:col-span-4 rounded-xl bg-white text-[#0f172a] p-3.5 shadow-[0_18px_50px_rgba(0,0,0,0.55)] border border-white"
                      >
                        <div className="flex items-center justify-between pb-2 mb-2 border-b border-black/[0.07]">
                          <span className="text-[10px] font-extrabold text-[#0f172a]">Sub-Files</span>
                          <span className="text-[9px] font-mono px-1.5 py-0.5 rounded bg-rose-50 text-[#FA243C] font-bold">
                            Live
                          </span>
                        </div>
                        <div className="space-y-1.5">
                          {miniFiles.map((f, idx) => (
                            <button
                              key={f.name}
                              type="button"
                              onClick={() => {
                                setMiniFiles((prev) =>
                                  prev.map((r, i) => (i === idx ? { ...r, on: !r.on } : r))
                                );
                                showEgg(f.on ? `Skipped ${f.name}` : `Queued ${f.name}`);
                              }}
                              className="w-full flex items-center gap-2 p-1.5 rounded-lg hover:bg-rose-50 transition text-left"
                            >
                              <span
                                className={`w-3.5 h-3.5 rounded flex items-center justify-center shrink-0 transition-colors ${
                                  f.on ? 'bg-[#FA243C] text-white' : 'border border-black/25'
                                }`}
                              >
                                {f.on && <Check className="w-2.5 h-2.5" />}
                              </span>
                              <span className={`text-[10px] font-bold truncate flex-1 ${f.on ? '' : 'line-through opacity-40'}`}>
                                {f.name}
                              </span>
                            </button>
                          ))}
                        </div>
                      </motion.div>

                      {/* Playful desktop icons */}
                      <div className="hidden md:flex md:col-span-2 flex-col items-center gap-3 pt-1">
                        {[
                          { label: '4K.mkv', color: '#FA243C', msg: '12.2 GB verified via hardware SHA!' },
                          { label: 'SHA.txt', color: '#FF9F0A', msg: 'All piece hashes match 100% ✓' },
                          { label: 'Notes.md', color: '#30D158', msg: 'Zero ads. Zero telemetry. Pure Rust.' },
                        ].map((ico) => (
                          <motion.button
                            key={ico.label}
                            type="button"
                            whileHover={{ scale: 1.14, rotate: -4, y: -2 }}
                            whileTap={{ scale: 0.92 }}
                            onClick={() => showEgg(ico.msg)}
                            className="flex flex-col items-center gap-1 focus:outline-none"
                          >
                            <div
                              className="w-9 h-9 rounded-xl flex items-center justify-center border border-white/15 shadow-md"
                              style={{ backgroundColor: `${ico.color}28`, color: ico.color }}
                            >
                              <Folder className="w-4 h-4 fill-current opacity-85" />
                            </div>
                            <span className="text-[9.5px] font-mono text-white/70">{ico.label}</span>
                          </motion.button>
                        ))}
                      </div>
                    </div>

                    <div className="relative z-10 mt-5 flex items-center justify-between">
                      <div className="px-2.5 py-1 rounded-full bg-black/55 border border-white/10 font-mono text-[10px] text-white/70 tabular-nums">
                        {activePlatform === 'windows' ? 'x64 MSVC · 11.0 MB zip' : 'Metal GPUI · ~79 MB RAM'}
                      </div>

                      <div className="px-2 py-1.5 rounded-2xl bg-black/55 border border-white/12 backdrop-blur-md flex items-center gap-2">
                        <motion.button
                          type="button"
                          whileHover={{ scale: 1.12 }}
                          whileTap={{ scale: 0.92 }}
                          onClick={() => setBrowserTab('github')}
                          className="w-7 h-7 rounded-lg bg-white/10 hover:bg-white/20 flex items-center justify-center"
                          title="Open hidden GitHub tab"
                        >
                          <Github className="w-3.5 h-3.5" />
                        </motion.button>
                        <motion.button
                          type="button"
                          whileHover={{ scale: 1.06 }}
                          whileTap={{ scale: 0.94 }}
                          onClick={() => setUiOffDemo(true)}
                          className="btn-sheen px-2.5 py-1 rounded-lg bg-crimson text-[10px] font-bold"
                          title="Try UI Off Mode"
                        >
                          UI Off
                        </motion.button>
                      </div>

                      <div className="hidden sm:block font-mono text-[10px] text-white/40">
                        psst: try the GitHub tab ↗
                      </div>
                    </div>
                  </motion.div>
                )}
              </AnimatePresence>
            </div>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}

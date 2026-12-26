import React, { useEffect, useRef, useState } from 'react';
import { AnimatePresence, motion, useMotionValue, useSpring } from 'framer-motion';
import { ArrowRight, Check, Folder, FolderOpen, Link2, RotateCcw } from 'lucide-react';
import { PLATFORMS } from '../data/release';
import SpotlightCard from './SpotlightCard';

const INSTALL_TARGET = {
  macos: {
    appLabel: 'RawTorrent.app',
    folderLabel: 'Applications',
    badge: 'macOS · .dmg',
  },
  windows: {
    appLabel: 'RawTorrent.exe',
    folderLabel: 'Program Files',
    badge: 'Windows · .exe',
  },
  android: {
    appLabel: 'RawTorrent.apk',
    folderLabel: 'Apps',
    badge: 'Android · .apk',
  },
};

function detectOsPlatformId() {
  if (typeof navigator === 'undefined') return 'macos';
  const ua = (navigator.userAgent || '').toLowerCase();
  if (ua.includes('android')) return 'android';
  if (ua.includes('win')) return 'windows';
  return 'macos';
}

function triggerDownload(platform) {
  if (!platform?.downloadUrl) return;
  const a = document.createElement('a');
  a.href = platform.downloadUrl;
  a.download = platform.filename;
  a.rel = 'noopener';
  document.body.appendChild(a);
  a.click();
  a.remove();
}

export default function InstallStepVisuals({ activePlatform, platforms = PLATFORMS }) {
  const effectiveId = activePlatform || detectOsPlatformId();
  const platform = platforms.find((p) => p.id === effectiveId) || platforms[0];
  const target = INSTALL_TARGET[platform?.id] || INSTALL_TARGET.macos;

  const startRef = useRef(null);
  const dropRef = useRef(null);
  const draggingRef = useRef(false);
  const pointerStartRef = useRef({ x: 0, y: 0 });

  const rawX = useMotionValue(0);
  const rawY = useMotionValue(0);
  const x = useSpring(rawX, { stiffness: 360, damping: 26 });
  const y = useSpring(rawY, { stiffness: 360, damping: 26 });

  const [isDragging, setIsDragging] = useState(false);
  const [isOverTarget, setIsOverTarget] = useState(false);
  const [status, setStatus] = useState('idle'); // 'idle' | 'downloading' | 'done'

  useEffect(() => {
    setStatus('idle');
    setIsDragging(false);
    setIsOverTarget(false);
    rawX.set(0);
    rawY.set(0);
  }, [platform?.id, rawX, rawY]);

  const isHit = (clientX, clientY) => {
    const el = dropRef.current;
    if (!el) return false;
    const rect = el.getBoundingClientRect();
    const pad = 26;
    return (
      clientX >= rect.left - pad &&
      clientX <= rect.right + pad &&
      clientY >= rect.top - pad &&
      clientY <= rect.bottom + pad
    );
  };

  const snapAndDownload = () => {
    const s = startRef.current?.getBoundingClientRect();
    const d = dropRef.current?.getBoundingClientRect();
    if (s && d) {
      rawX.set(d.left + d.width / 2 - (s.left + s.width / 2));
      rawY.set(d.top + d.height / 2 - (s.top + s.height / 2));
    }
    setStatus('downloading');
    triggerDownload(platform);
    window.setTimeout(() => setStatus('done'), 900);
  };

  useEffect(() => {
    const onMove = (e) => {
      if (!draggingRef.current) return;
      rawX.set(e.clientX - pointerStartRef.current.x);
      rawY.set(e.clientY - pointerStartRef.current.y);
      setIsOverTarget(isHit(e.clientX, e.clientY));
    };

    const onUp = (e) => {
      if (!draggingRef.current) return;
      draggingRef.current = false;
      setIsDragging(false);
      const hit = isHit(e.clientX, e.clientY);
      setIsOverTarget(false);
      if (hit) {
        snapAndDownload();
      } else {
        rawX.set(0);
        rawY.set(0);
      }
    };

    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
    window.addEventListener('pointercancel', onUp);
    return () => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      window.removeEventListener('pointercancel', onUp);
    };
  });

  const handlePointerDown = (e) => {
    if (status !== 'idle') return;
    e.preventDefault();
    draggingRef.current = true;
    pointerStartRef.current = { x: e.clientX, y: e.clientY };
    setIsDragging(true);
  };

  const handleReset = () => {
    setStatus('idle');
    setIsOverTarget(false);
    rawX.set(0);
    rawY.set(0);
  };

  const macSize = platforms.find((p) => p.id === 'macos')?.size || 'Lightweight';
  const winSize = platforms.find((p) => p.id === 'windows')?.size || 'Lightweight';
  const apkSize = platforms.find((p) => p.id === 'android')?.size || 'Lightweight';

  return (
    <div className="grid grid-cols-1 md:grid-cols-2 gap-5">
      {/* Step 01 — Interactive Drag-to-Download DMG Card */}
      <SpotlightCard className="rounded-[20px] p-7 flex flex-col justify-between group">
        <div>
          <span className="inline-flex items-center justify-center w-8 h-7 rounded-md bg-crimson/15 border border-crimson/35 font-mono text-xs font-bold text-[#FF6B4A]">
            01
          </span>
          <h3 className="text-xl font-extrabold text-ink mt-4">
            Install & open RawTorrent
          </h3>
          <p className="text-sm text-muted leading-relaxed mt-2">
            Drag the icon into <span className="text-ink font-semibold">{target.folderLabel}</span> below to automatically download for your device — macOS ({macSize}), Windows ({winSize}), or Android ({apkSize}).
          </p>
        </div>

        <div className="mt-7 rounded-2xl bg-[#f5f7fb] text-[#0d1017] overflow-hidden shadow-[0_18px_45px_rgba(0,0,0,0.45)] border border-white transition-transform duration-300 select-none">
          {/* Window title bar */}
          <div className="h-8 px-3.5 flex items-center justify-between bg-[#eaedf5] border-b border-black/[0.07]">
            <div className="flex items-center gap-1.5">
              <span className="w-2.5 h-2.5 rounded-full bg-[#ff5f57]" />
              <span className="w-2.5 h-2.5 rounded-full bg-[#febc2e]" />
              <span className="w-2.5 h-2.5 rounded-full bg-[#28c840]" />
            </div>
            <span className="text-[11px] font-bold text-black/65">RawTorrent</span>
            <span className="text-[10px] font-mono font-semibold px-2 py-0.5 rounded-full bg-black/[0.06] text-black/60">
              {target.badge}
            </span>
          </div>

          {/* Interactive drop stage */}
          <div className="relative px-6 sm:px-8 pt-9 pb-6 flex flex-col items-center">
            <div className="w-full flex items-center justify-center gap-5 sm:gap-9">
              {/* Draggable App Icon */}
              <div className="flex flex-col items-center gap-2 w-24">
                <div ref={startRef} className="relative w-14 h-14 flex items-center justify-center">
                  {/* Dashed ghost slot when dragging */}
                  <div
                    className="absolute inset-0 rounded-2xl border-2 border-dashed border-[#FA243C]/35 transition-opacity duration-200"
                    style={{ opacity: isDragging || status !== 'idle' ? 1 : 0 }}
                  />

                  <motion.div
                    onPointerDown={handlePointerDown}
                    style={{ x, y, touchAction: 'none' }}
                    animate={
                      status === 'done'
                        ? { scale: 0, opacity: 0 }
                        : status === 'downloading'
                          ? { scale: 0.42, opacity: 0.9 }
                          : isDragging
                            ? { scale: 1.16, opacity: 1 }
                            : { scale: 1, opacity: 1 }
                    }
                    whileHover={status === 'idle' ? { scale: 1.09 } : undefined}
                    transition={{ type: 'spring', stiffness: 360, damping: 24 }}
                    className={`relative z-30 w-14 h-14 rounded-2xl ${
                      status === 'idle'
                        ? isDragging
                          ? 'cursor-grabbing'
                          : 'cursor-grab'
                        : 'pointer-events-none'
                    }`}
                  >
                    <motion.img
                      src="/logo.png"
                      alt={target.appLabel}
                      draggable={false}
                      animate={
                        status === 'idle' && !isDragging
                          ? { x: [0, 5, 0] }
                          : { x: 0 }
                      }
                      transition={{ duration: 2.2, repeat: Infinity, ease: 'easeInOut' }}
                      className="w-14 h-14 rounded-2xl shadow-lg pointer-events-none"
                      style={{
                        boxShadow: isDragging
                          ? '0 18px 34px rgba(250,36,60,0.35), 0 0 0 2px rgba(250,36,60,0.6)'
                          : '0 10px 22px rgba(13,16,23,0.28)',
                      }}
                    />
                  </motion.div>
                </div>
                <span className="text-[11px] font-bold text-black/75 whitespace-nowrap">
                  {target.appLabel}
                </span>
              </div>

              {/* Animated Arrow */}
              <motion.div
                animate={{
                  x: isOverTarget ? [0, 7, 0] : [-3, 4, -3],
                  opacity: isOverTarget ? 1 : [0.45, 1, 0.45],
                  scale: isOverTarget ? 1.2 : 1,
                }}
                transition={{ duration: isOverTarget ? 0.9 : 2.0, repeat: Infinity, ease: 'easeInOut' }}
                className="text-[#FA243C] shrink-0"
              >
                <ArrowRight className="w-5 h-5" />
              </motion.div>

              {/* Drop Target Folder */}
              <div className="flex flex-col items-center gap-2 w-24">
                <motion.div
                  ref={dropRef}
                  animate={{
                    scale: isOverTarget ? 1.15 : status === 'downloading' ? 1.1 : 1,
                    backgroundColor:
                      isOverTarget || status === 'downloading'
                        ? 'rgba(250,36,60,0.22)'
                        : status === 'done'
                          ? 'rgba(48,209,88,0.18)'
                          : 'rgba(250,36,60,0.12)',
                    borderColor:
                      status === 'done'
                        ? 'rgba(22,163,74,0.6)'
                        : isOverTarget || status === 'downloading'
                          ? 'rgba(250,36,60,0.85)'
                          : 'rgba(250,36,60,0.35)',
                  }}
                  transition={{ type: 'spring', stiffness: 380, damping: 24 }}
                  className="relative w-14 h-14 rounded-2xl border-2 flex items-center justify-center"
                  style={{
                    boxShadow: isOverTarget
                      ? '0 0 0 8px rgba(250,36,60,0.14)'
                      : status === 'done'
                        ? '0 0 0 6px rgba(22,163,74,0.14)'
                        : 'none',
                  }}
                >
                  <AnimatePresence mode="wait">
                    {status === 'done' ? (
                      <motion.div
                        key="done"
                        initial={{ scale: 0.35, opacity: 0, rotate: -20 }}
                        animate={{ scale: 1, opacity: 1, rotate: 0 }}
                        exit={{ scale: 0.4, opacity: 0 }}
                        className="text-[#16a34a]"
                      >
                        <Check className="w-7 h-7 stroke-[3]" />
                      </motion.div>
                    ) : isOverTarget || status === 'downloading' ? (
                      <motion.div
                        key="open"
                        initial={{ scale: 0.85, opacity: 0 }}
                        animate={{ scale: 1, opacity: 1 }}
                        exit={{ scale: 0.85, opacity: 0 }}
                        className="text-[#FA243C]"
                      >
                        <FolderOpen className="w-8 h-8 fill-[#FA243C]/25" />
                      </motion.div>
                    ) : (
                      <motion.div
                        key="closed"
                        initial={{ scale: 0.9, opacity: 0 }}
                        animate={{ scale: 1, opacity: 1 }}
                        exit={{ scale: 0.9, opacity: 0 }}
                        className="text-[#FA243C]"
                      >
                        <Folder className="w-8 h-8 fill-[#FA243C]/25" />
                      </motion.div>
                    )}
                  </AnimatePresence>

                  {/* Burst ring while snapping / downloading */}
                  {(status === 'downloading' || isOverTarget) && (
                    <motion.span
                      className="absolute inset-0 rounded-2xl border-2 border-[#FA243C]"
                      initial={{ scale: 1, opacity: 0.8 }}
                      animate={{ scale: 1.45, opacity: 0 }}
                      transition={{ duration: 0.75, repeat: Infinity }}
                    />
                  )}
                </motion.div>
                <span className="text-[11px] font-bold text-black/75 whitespace-nowrap">
                  {target.folderLabel}
                </span>
              </div>
            </div>

            {/* Live hint / status line */}
            <div className="mt-5 h-5 flex items-center justify-center gap-2 text-[11px] font-mono">
              {status === 'downloading' ? (
                <span className="text-[#FA243C] font-semibold">
                  Downloading {platform.filename}…
                </span>
              ) : status === 'done' ? (
                <>
                  <span className="text-[#15803d] font-semibold">
                    Started {platform.filename}
                  </span>
                  <button
                    type="button"
                    onClick={handleReset}
                    className="inline-flex items-center gap-1 text-black/55 hover:text-black font-semibold underline underline-offset-2"
                  >
                    <RotateCcw className="w-3 h-3" />
                    Replay
                  </button>
                </>
              ) : isOverTarget ? (
                <span className="text-[#FA243C] font-semibold">
                  Drop to download {platform.filename}
                </span>
              ) : (
                <button
                  type="button"
                  onClick={snapAndDownload}
                  className="text-black/45 hover:text-[#FA243C] transition-colors"
                >
                  Drag icon → {target.folderLabel} (or click here)
                </button>
              )}
            </div>
          </div>
        </div>
      </SpotlightCard>

      {/* Step 02 */}
      <SpotlightCard className="rounded-[20px] p-7 flex flex-col justify-between group">
        <div>
          <span className="inline-flex items-center justify-center w-8 h-7 rounded-md bg-crimson/15 border border-crimson/35 font-mono text-xs font-bold text-[#FF6B4A]">
            02
          </span>
          <h3 className="text-xl font-extrabold text-ink mt-4">
            Add a magnet & pick sub-files
          </h3>
          <p className="text-sm text-muted leading-relaxed mt-2">
            Paste any magnet link or drop a .torrent file. Multi-file torrents let you toggle exact sub-files live — or flip UI Off Mode for pure speed.
          </p>
        </div>

        <div className="mt-7 rounded-2xl bg-[#f5f7fb] text-[#0d1017] overflow-hidden shadow-[0_18px_45px_rgba(0,0,0,0.45)] border border-white group-hover:-translate-y-1 transition-transform duration-300">
          <div className="h-8 px-3.5 flex items-center justify-between bg-[#eaedf5] border-b border-black/[0.07]">
            <div className="flex items-center gap-1.5">
              <span className="w-2.5 h-2.5 rounded-full bg-[#ff5f57]" />
              <span className="w-2.5 h-2.5 rounded-full bg-[#febc2e]" />
              <span className="w-2.5 h-2.5 rounded-full bg-[#28c840]" />
            </div>
            <span className="px-2 py-0.5 rounded-full bg-[#30D158]/15 text-[#15803d] text-[10px] font-bold">
              Ready
            </span>
          </div>
          <div className="p-4 space-y-2.5">
            <div className="flex items-center gap-2 px-3 py-2 rounded-xl bg-white border border-black/10 text-[11px] font-mono text-black/65">
              <Link2 className="w-3.5 h-3.5 text-crimson shrink-0" />
              <span className="truncate">magnet:?xt=urn:btih:blender-4k-bundle…</span>
            </div>

            {[
              { name: 'blender-open-4k.mkv', size: '9.8 GB', on: true },
              { name: 'production-assets.tar.zst', size: '2.4 GB', on: true },
              { name: 'unused-proxy.mp4', size: '1.6 GB', on: false },
            ].map((row) => (
              <div
                key={row.name}
                className="flex items-center justify-between px-3 py-2 rounded-xl bg-white border border-black/[0.06] hover:border-crimson/30 transition-colors"
              >
                <div className="flex items-center gap-2 min-w-0">
                  <span
                    className={`w-4 h-4 rounded flex items-center justify-center shrink-0 ${
                      row.on ? 'bg-[#FA243C] text-white' : 'border border-black/20'
                    }`}
                  >
                    {row.on && <Check className="w-2.5 h-2.5" />}
                  </span>
                  <span className={`text-xs font-bold truncate ${row.on ? 'text-[#0d1017]' : 'text-black/35'}`}>
                    {row.name}
                  </span>
                </div>
                <span className="text-[10px] font-mono text-black/50 shrink-0 ml-2">
                  {row.size}
                </span>
              </div>
            ))}
          </div>
        </div>
      </SpotlightCard>
    </div>
  );
}

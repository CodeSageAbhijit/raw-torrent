import React, { useEffect, useRef, useState } from 'react';
import { motion, useMotionValue, useSpring, AnimatePresence } from 'framer-motion';
import {
  Check,
  Download,
  Folder,
  FolderOpen,
  RotateCcw,
  Smartphone,
  Laptop,
  Monitor,
  ArrowRight,
} from 'lucide-react';
import { PLATFORMS } from '../data/release';

const TARGET_META = {
  macos: {
    folder: 'Applications',
    path: '/Applications',
    windowTitle: 'RawTorrent Installer.dmg',
    hint: 'Drag RawTorrent into Applications',
    icon: Laptop,
    accent: '#FA243C',
  },
  windows: {
    folder: 'Program Files',
    path: 'C:\\Program Files',
    windowTitle: 'RawTorrent Setup.exe',
    hint: 'Drag RawTorrent into Program Files',
    icon: Monitor,
    accent: '#3B82F6',
  },
  android: {
    folder: 'Apps',
    path: '/data/app',
    windowTitle: 'RawTorrent ARM64.apk',
    hint: 'Drag RawTorrent into Apps',
    icon: Smartphone,
    accent: '#30D158',
  },
};

function triggerDownload(platform) {
  const a = document.createElement('a');
  a.href = platform.downloadUrl;
  a.download = platform.filename;
  a.rel = 'noopener';
  document.body.appendChild(a);
  a.click();
  a.remove();
}

export default function DragToInstall({
  activePlatform,
  onSelect,
  platforms = PLATFORMS,
  version = 'v0.2.3',
}) {
  const platform = platforms.find((p) => p.id === activePlatform) || platforms[0];
  const meta = TARGET_META[platform.id] || TARGET_META.macos;

  const dropRef = useRef(null);
  const startRef = useRef(null);
  const draggingRef = useRef(false);
  const pointerStartRef = useRef({ x: 0, y: 0 });

  const rawX = useMotionValue(0);
  const rawY = useMotionValue(0);
  const x = useSpring(rawX, { stiffness: 360, damping: 28 });
  const y = useSpring(rawY, { stiffness: 360, damping: 28 });

  const [isDragging, setIsDragging] = useState(false);
  const [isOverTarget, setIsOverTarget] = useState(false);
  const [status, setStatus] = useState('idle'); // 'idle' | 'downloading' | 'done'

  useEffect(() => {
    setStatus('idle');
    setIsOverTarget(false);
    setIsDragging(false);
    rawX.set(0);
    rawY.set(0);
  }, [platform.id, rawX, rawY]);

  const checkHit = (clientX, clientY) => {
    const el = dropRef.current;
    if (!el) return false;
    const rect = el.getBoundingClientRect();
    const pad = 28;
    return (
      clientX >= rect.left - pad &&
      clientX <= rect.right + pad &&
      clientY >= rect.top - pad &&
      clientY <= rect.bottom + pad
    );
  };

  const snapAndDownload = () => {
    const startEl = startRef.current;
    const dropEl = dropRef.current;
    if (startEl && dropEl) {
      const s = startEl.getBoundingClientRect();
      const d = dropEl.getBoundingClientRect();
      rawX.set(d.left + d.width / 2 - (s.left + s.width / 2));
      rawY.set(d.top + d.height / 2 - (s.top + s.height / 2));
    }
    setStatus('downloading');
    triggerDownload(platform);
    window.setTimeout(() => {
      setStatus('done');
    }, 950);
  };

  useEffect(() => {
    const onMove = (e) => {
      if (!draggingRef.current) return;
      const dx = e.clientX - pointerStartRef.current.x;
      const dy = e.clientY - pointerStartRef.current.y;
      rawX.set(dx);
      rawY.set(dy);
      setIsOverTarget(checkHit(e.clientX, e.clientY));
    };

    const onUp = (e) => {
      if (!draggingRef.current) return;
      draggingRef.current = false;
      setIsDragging(false);
      const hit = checkHit(e.clientX, e.clientY);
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

  return (
    <div className="mb-8 rounded-[24px] border border-white/[0.1] bg-[#0c0e14]/90 backdrop-blur-xl overflow-hidden shadow-[0_28px_80px_rgba(0,0,0,0.65)]">
      {/* Window title bar */}
      <div className="flex flex-wrap items-center justify-between gap-3 px-4 sm:px-5 py-3 border-b border-white/[0.08] bg-white/[0.025]">
        <div className="flex items-center gap-2">
          <span className="w-2.5 h-2.5 rounded-full bg-[#FF5F57]" />
          <span className="w-2.5 h-2.5 rounded-full bg-[#FEBC2E]" />
          <span className="w-2.5 h-2.5 rounded-full bg-[#28C840]" />
          <span className="ml-2 font-mono text-[11px] sm:text-xs text-muted truncate">
            {meta.windowTitle} · {version}
          </span>
        </div>

        {/* Platform selector pills */}
        <div className="inline-flex items-center gap-1 p-1 rounded-full bg-void/80 border border-white/[0.08]">
          {platforms.map((p) => {
            const m = TARGET_META[p.id] || TARGET_META.macos;
            const PIcon = m.icon;
            const active = p.id === platform.id;
            return (
              <button
                key={p.id}
                type="button"
                onClick={() => onSelect(p.id)}
                className="relative inline-flex items-center gap-1.5 px-3 py-1 rounded-full text-[11px] font-semibold transition-colors"
                style={{ color: active ? '#f4f6fb' : '#9ca3af' }}
              >
                {active && (
                  <motion.span
                    layoutId="dmg-platform-pill"
                    transition={{ type: 'spring', stiffness: 420, damping: 32 }}
                    className="absolute inset-0 rounded-full border border-white/15"
                    style={{ backgroundColor: `${m.accent}2e` }}
                  />
                )}
                <PIcon className="w-3 h-3 relative z-10" />
                <span className="relative z-10">{p.name}</span>
              </button>
            );
          })}
        </div>
      </div>

      {/* Installer canvas */}
      <div className="relative px-5 sm:px-10 py-10 sm:py-12 select-none">
        <div
          aria-hidden="true"
          className="absolute inset-0 pointer-events-none transition-opacity duration-500"
          style={{
            background: `radial-gradient(ellipse 55% 65% at 50% 50%, ${meta.accent}20, transparent 72%)`,
          }}
        />
        <div
          aria-hidden="true"
          className="absolute inset-0 pointer-events-none opacity-[0.18]"
          style={{
            backgroundImage: 'radial-gradient(rgba(255,255,255,0.4) 1px, transparent 1px)',
            backgroundSize: '22px 22px',
          }}
        />

        <div className="relative z-10 max-w-[680px] mx-auto flex flex-col sm:flex-row items-center justify-between gap-8 sm:gap-4">
          {/* Draggable App Icon */}
          <div className="flex flex-col items-center gap-3 w-36">
            <div ref={startRef} className="relative w-24 h-24 flex items-center justify-center">
              {/* Subtle ghost outline when dragging */}
              <div
                className="w-20 h-20 rounded-[20px] border border-dashed transition-opacity duration-200"
                style={{
                  borderColor: 'rgba(255,255,255,0.22)',
                  opacity: isDragging || status !== 'idle' ? 1 : 0,
                }}
              />

              <motion.div
                onPointerDown={handlePointerDown}
                style={{ x, y, touchAction: 'none' }}
                whileHover={status === 'idle' ? { scale: 1.07 } : undefined}
                whileTap={status === 'idle' ? { scale: 0.98 } : undefined}
                animate={
                  status === 'done'
                    ? { scale: 0, opacity: 0 }
                    : status === 'downloading'
                      ? { scale: 0.45, opacity: 0.9 }
                      : { scale: isDragging ? 1.12 : 1, opacity: 1 }
                }
                transition={{ type: 'spring', stiffness: 320, damping: 24 }}
                className={`absolute inset-0 flex items-center justify-center ${
                  status === 'idle'
                    ? isDragging
                      ? 'cursor-grabbing z-40'
                      : 'cursor-grab z-30'
                    : 'pointer-events-none z-20'
                }`}
              >
                <div
                  className="w-20 h-20 rounded-[20px] overflow-hidden border border-white/20 shadow-[0_16px_38px_rgba(0,0,0,0.65)] bg-[#111318]"
                  style={{
                    boxShadow: isDragging
                      ? `0 24px 55px rgba(0,0,0,0.75), 0 0 0 2px ${meta.accent}aa`
                      : `0 16px 38px rgba(0,0,0,0.65), 0 0 24px ${meta.accent}28`,
                  }}
                >
                  <img
                    src="/logo.png"
                    alt="RawTorrent app icon"
                    draggable={false}
                    className="w-full h-full object-cover pointer-events-none"
                  />
                </div>
              </motion.div>
            </div>

            <div className="text-center">
              <div className="text-sm font-bold text-ink">RawTorrent</div>
              <div className="text-[11px] font-mono text-faint mt-0.5">{platform.size}</div>
            </div>
          </div>

          {/* Animated arrow trail */}
          <div className="flex flex-col items-center gap-2">
            <div className="hidden sm:flex items-center gap-2">
              {[0, 1, 2, 3, 4].map((i) => (
                <motion.span
                  key={i}
                  className="w-2 h-0.5 rounded-full"
                  style={{ backgroundColor: isOverTarget ? meta.accent : 'rgba(255,255,255,0.28)' }}
                  animate={{ opacity: [0.25, 1, 0.25] }}
                  transition={{ duration: 1.5, repeat: Infinity, delay: i * 0.14 }}
                />
              ))}
              <motion.div
                animate={{ x: isOverTarget ? [0, 6, 0] : [0, 3, 0] }}
                transition={{ duration: 1.1, repeat: Infinity }}
              >
                <ArrowRight
                  className="w-6 h-6"
                  style={{ color: isOverTarget ? meta.accent : '#9ca3af' }}
                />
              </motion.div>
            </div>
            <span className="text-[11px] font-mono text-muted text-center">
              {status === 'downloading'
                ? 'Starting download…'
                : status === 'done'
                  ? 'Download started!'
                  : isOverTarget
                    ? `Release to download ${platform.filename}`
                    : meta.hint}
            </span>
          </div>

          {/* Target Folder Drop Zone */}
          <div className="flex flex-col items-center gap-3 w-36">
            <motion.div
              ref={dropRef}
              animate={{
                scale: isOverTarget ? 1.12 : status === 'downloading' ? 1.08 : 1,
                borderColor:
                  isOverTarget || status !== 'idle'
                    ? `${meta.accent}cc`
                    : 'rgba(255,255,255,0.14)',
              }}
              transition={{ type: 'spring', stiffness: 360, damping: 24 }}
              className="relative w-24 h-24 rounded-[24px] flex items-center justify-center border-2 border-dashed bg-void/65"
              style={{
                boxShadow:
                  isOverTarget || status !== 'idle'
                    ? `0 0 0 6px ${meta.accent}1f, 0 20px 50px rgba(0,0,0,0.6)`
                    : '0 12px 30px rgba(0,0,0,0.45)',
              }}
            >
              <AnimatePresence mode="wait">
                {status === 'done' ? (
                  <motion.div
                    key="done"
                    initial={{ scale: 0.4, opacity: 0 }}
                    animate={{ scale: 1, opacity: 1 }}
                    exit={{ scale: 0.4, opacity: 0 }}
                    className="w-12 h-12 rounded-full flex items-center justify-center"
                    style={{ backgroundColor: `${meta.accent}2e`, color: meta.accent }}
                  >
                    <Check className="w-6 h-6 stroke-[3]" />
                  </motion.div>
                ) : isOverTarget || status === 'downloading' ? (
                  <motion.div
                    key="open"
                    initial={{ scale: 0.85, opacity: 0 }}
                    animate={{ scale: 1, opacity: 1 }}
                    exit={{ scale: 0.85, opacity: 0 }}
                  >
                    <FolderOpen
                      className="w-12 h-12"
                      style={{ color: meta.accent }}
                    />
                  </motion.div>
                ) : (
                  <motion.div
                    key="closed"
                    initial={{ scale: 0.9, opacity: 0 }}
                    animate={{ scale: 1, opacity: 1 }}
                    exit={{ scale: 0.9, opacity: 0 }}
                  >
                    <Folder className="w-12 h-12 text-[#8ab4f8]" />
                  </motion.div>
                )}
              </AnimatePresence>

              {status === 'downloading' && (
                <motion.span
                  className="absolute inset-0 rounded-[24px] border-2"
                  style={{ borderColor: meta.accent }}
                  initial={{ scale: 1, opacity: 0.9 }}
                  animate={{ scale: 1.28, opacity: 0 }}
                  transition={{ duration: 0.8, repeat: Infinity }}
                />
              )}
            </motion.div>

            <div className="text-center">
              <div className="text-sm font-bold text-ink">{meta.folder}</div>
              <div className="text-[11px] font-mono text-faint mt-0.5 truncate max-w-[140px]">
                {meta.path}
              </div>
            </div>
          </div>
        </div>

        {/* Footer fallback controls */}
        <div className="relative z-10 mt-8 pt-5 border-t border-white/[0.06] flex flex-wrap items-center justify-between gap-3">
          <div className="text-[11px] font-mono text-faint truncate">
            {platform.filename} · {platform.os} ({platform.arch})
          </div>
          <div className="flex items-center gap-2">
            {status === 'done' && (
              <button
                type="button"
                onClick={handleReset}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-[10px] text-xs font-semibold text-muted hover:text-ink border border-white/10 hover:border-white/25 transition"
              >
                <RotateCcw className="w-3.5 h-3.5" />
                Drag again
              </button>
            )}
            <button
              type="button"
              onClick={snapAndDownload}
              className="btn-sheen inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-[10px] text-xs font-bold text-void bg-ink hover:bg-white transition"
            >
              <Download className="w-3.5 h-3.5" />
              {status === 'done' ? 'Download again' : 'Or click to download'}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}

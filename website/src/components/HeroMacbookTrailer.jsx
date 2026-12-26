import React, { useEffect, useRef, useState } from 'react';
import { motion } from 'framer-motion';
import {
  Maximize2,
  Minimize2,
  Pause,
  Play,
  RotateCcw,
  Volume2,
  VolumeX,
} from 'lucide-react';

function formatTime(sec) {
  if (!Number.isFinite(sec) || sec < 0) return '0:00';
  const m = Math.floor(sec / 60);
  const s = Math.floor(sec % 60);
  return `${m}:${String(s).padStart(2, '0')}`;
}

export default function HeroMacbookTrailer() {
  const videoRef = useRef(null);
  const canvasRef = useRef(null);
  const frameRef = useRef(null);

  const [isPlaying, setIsPlaying] = useState(true);
  const [isMuted, setIsMuted] = useState(true);
  const [isFullscreen, setIsFullscreen] = useState(false);
  const [isHovering, setIsHovering] = useState(false);
  const [currentTime, setCurrentTime] = useState(0);
  const [duration, setDuration] = useState(50);
  const [hasEnded, setHasEnded] = useState(false);

  // Real-time YouTube-style ambient glow sampler (48x27 low-res frame at ~20fps)
  useEffect(() => {
    const video = videoRef.current;
    const canvas = canvasRef.current;
    if (!video || !canvas) return;
    const ctx = canvas.getContext('2d', { alpha: false });
    let rafId;
    let lastDraw = 0;

    const drawOnce = () => {
      if (video.readyState >= 2) {
        try {
          ctx.drawImage(video, 0, 0, canvas.width, canvas.height);
        } catch {}
      }
    };

    const sample = (ts) => {
      if (video.readyState >= 2 && ts - lastDraw > 50) {
        drawOnce();
        lastDraw = ts;
      }
      if (!video.paused && !video.ended) {
        rafId = requestAnimationFrame(sample);
      }
    };

    const onPlay = () => {
      setIsPlaying(true);
      setHasEnded(false);
      cancelAnimationFrame(rafId);
      rafId = requestAnimationFrame(sample);
    };
    const onPause = () => {
      setIsPlaying(false);
      cancelAnimationFrame(rafId);
      drawOnce();
    };
    const onTime = () => setCurrentTime(video.currentTime || 0);
    const onMeta = () => {
      if (Number.isFinite(video.duration) && video.duration > 0) setDuration(video.duration);
      drawOnce();
    };
    const onEnded = () => {
      // Automatically turn sound back off after one full playthrough and loop cleanly
      video.muted = true;
      setIsMuted(true);
      video.currentTime = 0;
      setCurrentTime(0);
      const p = video.play();
      if (p && typeof p.catch === 'function') {
        p.catch(() => {
          setHasEnded(true);
          setIsPlaying(false);
          cancelAnimationFrame(rafId);
        });
      }
    };

    video.addEventListener('play', onPlay);
    video.addEventListener('pause', onPause);
    video.addEventListener('timeupdate', onTime);
    video.addEventListener('loadedmetadata', onMeta);
    video.addEventListener('loadeddata', drawOnce);
    video.addEventListener('seeked', drawOnce);
    video.addEventListener('ended', onEnded);

    video.muted = true;
    const p = video.play();
    if (p && typeof p.catch === 'function') {
      p.catch(() => {
        setIsPlaying(false);
        drawOnce();
      });
    }

    return () => {
      cancelAnimationFrame(rafId);
      video.removeEventListener('play', onPlay);
      video.removeEventListener('pause', onPause);
      video.removeEventListener('timeupdate', onTime);
      video.removeEventListener('loadedmetadata', onMeta);
      video.removeEventListener('loadeddata', drawOnce);
      video.removeEventListener('seeked', drawOnce);
      video.removeEventListener('ended', onEnded);
    };
  }, []);

  useEffect(() => {
    const onFsChange = () => setIsFullscreen(Boolean(document.fullscreenElement));
    document.addEventListener('fullscreenchange', onFsChange);
    return () => document.removeEventListener('fullscreenchange', onFsChange);
  }, []);

  const togglePlay = (e) => {
    if (e) e.stopPropagation();
    const v = videoRef.current;
    if (!v) return;
    if (v.paused || v.ended) {
      if (v.ended) v.currentTime = 0;
      v.play().catch(() => {});
    } else {
      v.pause();
    }
  };

  const toggleMute = (e) => {
    if (e) e.stopPropagation();
    const v = videoRef.current;
    if (!v) return;
    const nextMuted = !v.muted;
    v.muted = nextMuted;
    setIsMuted(nextMuted);
    if (!nextMuted && v.paused) v.play().catch(() => {});
  };

  const handleSeek = (e) => {
    e.stopPropagation();
    const v = videoRef.current;
    if (!v || !duration) return;
    const rect = e.currentTarget.getBoundingClientRect();
    const ratio = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
    v.currentTime = ratio * duration;
    setCurrentTime(v.currentTime);
  };

  const toggleFullscreen = async (e) => {
    if (e) e.stopPropagation();
    const target = frameRef.current;
    if (!target) return;
    try {
      if (document.fullscreenElement) {
        await document.exitFullscreen();
      } else if (target.requestFullscreen) {
        await target.requestFullscreen();
      }
    } catch {}
  };

  const progressPct = duration > 0 ? Math.min(100, (currentTime / duration) * 100) : 0;

  return (
    <div
      onMouseEnter={() => setIsHovering(true)}
      onMouseLeave={() => setIsHovering(false)}
      className="relative w-full max-w-[700px] mx-auto select-none"
    >
      {/* Live ambient glow sampled from the playing video frame */}
      <canvas
        ref={canvasRef}
        width={48}
        height={27}
        aria-hidden="true"
        className={`pointer-events-none absolute -inset-x-6 -inset-y-5 w-[calc(100%+48px)] h-[calc(100%+40px)] rounded-[40%] blur-[62px] saturate-[1.45] transition-opacity duration-700 ${
          isPlaying ? 'opacity-[0.30]' : 'opacity-[0.16]'
        }`}
      />

      {/* Soft obsidian-crimson grounding wash */}
      <div
        aria-hidden="true"
        className="pointer-events-none absolute -bottom-8 left-1/2 -translate-x-1/2 w-[78%] h-14 rounded-full bg-[#FA243C]/[0.14] blur-[38px]"
      />

      {/* Clean edge-to-edge video surface */}
      <div className="relative z-10">
        <div
          ref={frameRef}
          onClick={togglePlay}
          className={`relative aspect-video w-full overflow-hidden cursor-pointer ${
            isFullscreen
              ? 'bg-black rounded-none ring-0 shadow-none flex items-center justify-center'
              : 'rounded-[16px] bg-[#101218] ring-1 ring-white/[0.12] shadow-[0_28px_80px_-20px_rgba(0,0,0,0.88)]'
          }`}
        >
          <video
            ref={videoRef}
            src="/trailer.mp4"
            poster="/trailer-poster.webp"
            playsInline
            autoPlay
            muted
            preload="metadata"
            className={`w-full h-full transition-[filter] duration-500 ${
              isFullscreen
                ? 'object-contain brightness-100 contrast-100'
                : `object-cover ${
                    isHovering
                      ? 'brightness-100 contrast-100'
                      : 'brightness-[0.94] contrast-[1.03]'
                  }`
            }`}
          />

          {/* Subtle dark edge feather so bright footage settles calmly into the obsidian page */}
          {!isFullscreen && (
            <div
              aria-hidden="true"
              className="pointer-events-none absolute inset-0 z-10"
              style={{ boxShadow: 'inset 0 0 22px rgba(9,10,14,0.22)' }}
            />
          )}

          {/* Center Play / Replay when paused */}
          {!isPlaying && (
            <div className="absolute inset-0 z-20 flex items-center justify-center bg-[#090a0e]/35 backdrop-blur-[2px]">
              <motion.button
                type="button"
                whileHover={{ scale: 1.07 }}
                whileTap={{ scale: 0.94 }}
                onClick={togglePlay}
                aria-label={hasEnded ? 'Replay trailer' : 'Play trailer'}
                className="w-12 h-12 sm:w-14 sm:h-14 rounded-full bg-[#090a0e]/85 border border-white/20 text-white flex items-center justify-center shadow-[0_14px_40px_rgba(0,0,0,0.65)] hover:border-[#FA243C]/70 transition-colors"
              >
                {hasEnded ? (
                  <RotateCcw className="w-5 h-5" />
                ) : (
                  <Play className="w-5 h-5 fill-white ml-0.5" />
                )}
              </motion.button>
            </div>
          )}
        </div>
      </div>

      {/* Detached floating pill dock below the video */}
      <div className="relative z-10 mt-3.5 flex justify-center">
        <div className="w-full max-w-[460px] rounded-full bg-[#101218]/90 backdrop-blur-xl border border-white/[0.09] px-2.5 py-1.5 shadow-[0_14px_34px_rgba(0,0,0,0.55)]">
          <div className="flex items-center gap-3">
            <button
              type="button"
              onClick={togglePlay}
              aria-label={isPlaying ? 'Pause' : 'Play'}
              className="w-7 h-7 rounded-full bg-white/[0.06] hover:bg-white/[0.12] border border-white/[0.08] flex items-center justify-center text-ink transition-colors shrink-0"
            >
              {isPlaying ? (
                <Pause className="w-3 h-3 fill-current" />
              ) : hasEnded ? (
                <RotateCcw className="w-3 h-3" />
              ) : (
                <Play className="w-3 h-3 fill-current ml-[1px]" />
              )}
            </button>

            <span className="font-mono text-[10px] text-faint tabular-nums shrink-0 w-9">
              {formatTime(currentTime)}
            </span>

            <div
              role="slider"
              aria-label="Seek video"
              aria-valuemin={0}
              aria-valuemax={Math.round(duration)}
              aria-valuenow={Math.round(currentTime)}
              tabIndex={0}
              onClick={handleSeek}
              className="relative flex-1 h-4 flex items-center cursor-pointer group/rail"
            >
              <div className="w-full h-[2.5px] group-hover/rail:h-[4px] transition-all rounded-full bg-white/[0.12] overflow-hidden">
                <div
                  className="h-full rounded-full bg-gradient-to-r from-[#FA243C] via-[#FF6B4A] to-[#FF9F0A]"
                  style={{ width: `${progressPct}%` }}
                />
              </div>
              <div
                className="absolute top-1/2 -translate-y-1/2 -translate-x-1/2 w-2.5 h-2.5 rounded-full bg-white shadow-[0_0_8px_rgba(250,36,60,0.85)] opacity-0 group-hover/rail:opacity-100 transition-opacity"
                style={{ left: `${progressPct}%` }}
              />
            </div>

            <span className="font-mono text-[10px] text-faint tabular-nums shrink-0 hidden sm:inline">
              {formatTime(duration)}
            </span>

            <button
              type="button"
              onClick={toggleMute}
              aria-label={isMuted ? 'Unmute' : 'Mute'}
              className={`inline-flex items-center gap-1.5 h-7 px-2.5 rounded-full border text-[10px] font-semibold transition-colors shrink-0 ${
                isMuted
                  ? 'bg-[#FA243C]/12 border-[#FA243C]/35 text-[#FF6B4A] hover:bg-[#FA243C]/20'
                  : 'bg-white/[0.06] border-white/[0.08] text-ink hover:bg-white/[0.12]'
              }`}
            >
              {isMuted ? <VolumeX className="w-3 h-3" /> : <Volume2 className="w-3 h-3" />}
              <span className="hidden sm:inline">{isMuted ? 'Sound' : 'On'}</span>
            </button>

            <button
              type="button"
              onClick={toggleFullscreen}
              aria-label={isFullscreen ? 'Exit fullscreen' : 'Fullscreen'}
              className="w-7 h-7 rounded-full bg-white/[0.06] hover:bg-white/[0.12] border border-white/[0.08] flex items-center justify-center text-muted hover:text-ink transition-colors shrink-0"
            >
              {isFullscreen ? (
                <Minimize2 className="w-3 h-3" />
              ) : (
                <Maximize2 className="w-3 h-3" />
              )}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}

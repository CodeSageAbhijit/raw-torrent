import React, { useRef } from 'react';

export default function CloserCtaCard({ children }) {
  const cardRef = useRef(null);
  const glowTextRef = useRef(null);

  const handleMove = (e) => {
    const card = cardRef.current;
    const text = glowTextRef.current;
    if (!card || !text) return;
    const tr = text.getBoundingClientRect();
    const x = ((e.clientX - tr.left) / tr.width) * 100;
    const y = ((e.clientY - tr.top) / tr.height) * 100;
    card.style.setProperty('--wm-x', `${x}%`);
    card.style.setProperty('--wm-y', `${y}%`);
    card.style.setProperty('--wm-o', '1');
  };

  const handleLeave = () => {
    const card = cardRef.current;
    if (!card) return;
    card.style.setProperty('--wm-o', '0');
  };

  return (
    <div
      ref={cardRef}
      onMouseMove={handleMove}
      onMouseLeave={handleLeave}
      className="group/cta tr-card rounded-[26px] px-6 py-20 text-center relative overflow-hidden"
      style={{ '--wm-x': '50%', '--wm-y': '50%', '--wm-o': '0' }}
    >
      {/* Top radial crimson atmosphere */}
      <div className="absolute inset-0 bg-[radial-gradient(ellipse_65%_55%_at_50%_0%,rgba(250,36,60,0.22),transparent_72%)] pointer-events-none" />

      {/* Base subtle obsidian ghost watermark */}
      <div
        aria-hidden="true"
        className="absolute -bottom-6 left-1/2 -translate-x-1/2 text-[72px] sm:text-[134px] font-extrabold tracking-[-0.05em] text-white/[0.045] select-none pointer-events-none whitespace-nowrap leading-none transition-all duration-500 group-hover/cta:text-transparent"
        style={{
          WebkitTextStroke: '1px rgba(255, 255, 255, 0.09)',
        }}
      >
        RawTorrent
      </div>

      {/* Animated crimson/coral/amber shimmer flowing inside letters on hover */}
      <div
        aria-hidden="true"
        className="watermark-shimmer absolute -bottom-6 left-1/2 -translate-x-1/2 text-[72px] sm:text-[134px] font-extrabold tracking-[-0.05em] select-none pointer-events-none whitespace-nowrap leading-none opacity-0 group-hover/cta:opacity-100 transition-opacity duration-500"
      >
        RawTorrent
      </div>

      {/* Razor-sharp cursor-tracked liquid light spotlight clipped directly INSIDE the letters */}
      <div
        ref={glowTextRef}
        aria-hidden="true"
        className="absolute -bottom-6 left-1/2 -translate-x-1/2 text-[72px] sm:text-[134px] font-extrabold tracking-[-0.05em] select-none pointer-events-none whitespace-nowrap leading-none transition-opacity duration-300"
        style={{
          opacity: 'var(--wm-o)',
          backgroundImage:
            'radial-gradient(190px circle at var(--wm-x) var(--wm-y), #ffffff 0%, #FF9F0A 28%, #FA243C 58%, transparent 82%)',
          WebkitBackgroundClip: 'text',
          backgroundClip: 'text',
          color: 'transparent',
          filter: 'drop-shadow(0 0 18px rgba(250, 36, 60, 0.38))',
        }}
      >
        RawTorrent
      </div>

      {children}
    </div>
  );
}

import React from 'react';
import { motion } from 'framer-motion';
import { Check, Download, Laptop, Monitor, Smartphone } from 'lucide-react';
import { PLATFORMS } from '../data/release';
import SpotlightCard from './SpotlightCard';

const ICONS = {
  macos: Laptop,
  windows: Monitor,
  android: Smartphone,
};

export default function DownloadsHub({ activePlatform, onSelect }) {
  return (
    <div className="grid grid-cols-1 lg:grid-cols-3 gap-5">
      {PLATFORMS.map((p) => {
        const Icon = ICONS[p.id];
        const selected = activePlatform === p.id;
        return (
          <SpotlightCard
            key={p.id}
            onClick={() => onSelect(p.id)}
            className="rounded-[20px] p-6 flex flex-col cursor-pointer"
            style={{
              borderColor: selected ? `${p.color}99` : undefined,
              boxShadow: selected
                ? `0 22px 60px rgba(0,0,0,0.55), 0 0 0 1px ${p.color}55, inset 0 1px 0 rgba(255,255,255,0.06)`
                : undefined,
            }}
          >
            <div className="flex items-start justify-between gap-3">
              <motion.div
                whileHover={{ scale: 1.08, rotate: -4 }}
                className="w-10 h-10 rounded-[12px] flex items-center justify-center border border-white/10"
                style={{ backgroundColor: `${p.color}1c`, color: p.color }}
              >
                <Icon className="w-5 h-5" />
              </motion.div>
              <span className="font-mono text-[11px] font-medium px-2.5 py-1 rounded-full bg-white/[0.04] border border-white/10 text-muted">
                {p.tag}
              </span>
            </div>

            <div className="mt-5">
              <h3 className="text-xl font-extrabold text-ink">{p.name}</h3>
              <p className="text-xs text-faint font-mono mt-1">
                {p.os} · {p.arch}
              </p>
            </div>

            <div className="mt-5 grid grid-cols-2 gap-2.5">
              <div className="rounded-[12px] bg-void/70 border border-white/[0.07] px-3 py-2.5">
                <div className="text-[10px] uppercase tracking-wider text-faint font-semibold">Download</div>
                <div className="text-sm font-extrabold tabular-nums text-ink mt-0.5">{p.size}</div>
              </div>
              <div className="rounded-[12px] bg-void/70 border border-white/[0.07] px-3 py-2.5">
                <div className="text-[10px] uppercase tracking-wider text-faint font-semibold">Runtime</div>
                <div className="text-xs font-bold text-ink mt-1 truncate">{p.stack}</div>
              </div>
            </div>

            <ul className="mt-5 space-y-2.5 text-[13px] text-muted flex-1">
              {p.highlights.map((h) => (
                <li key={h} className="flex items-start gap-2">
                  <Check className="w-3.5 h-3.5 shrink-0 mt-1" style={{ color: p.color }} />
                  <span className="leading-snug">{h}</span>
                </li>
              ))}
            </ul>

            <a
              href={p.downloadUrl}
              target="_blank"
              rel="noreferrer"
              onClick={(e) => e.stopPropagation()}
              className="btn-sheen mt-6 w-full inline-flex items-center justify-center gap-2 px-4 py-3 rounded-[12px] text-sm font-bold"
              style={{
                backgroundColor: selected ? '#f4f6fb' : '#161922',
                color: selected ? '#090a0e' : '#f4f6fb',
                border: selected ? '1px solid #f4f6fb' : '1px solid rgba(255,255,255,0.14)',
              }}
            >
              <Download className="w-4 h-4" />
              {p.downloadLabel}
            </a>
            <p className="text-[11px] font-mono text-faint text-center mt-2.5">{p.note}</p>
          </SpotlightCard>
        );
      })}
    </div>
  );
}

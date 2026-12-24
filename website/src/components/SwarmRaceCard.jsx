import React, { useEffect, useState } from 'react';
import { motion } from 'framer-motion';
import { Play, RotateCcw, Zap } from 'lucide-react';
import SpotlightCard from './SpotlightCard';

export default function SwarmRaceCard() {
  const [runId, setRunId] = useState(0);
  const [progress, setProgress] = useState(0);
  const [legacy, setLegacy] = useState(0);
  const [running, setRunning] = useState(true);

  useEffect(() => {
    if (!running) return;
    const id = setInterval(() => {
      setProgress((p) => (p >= 100 ? 100 : Math.min(100, p + 1.85)));
      setLegacy((l) => (l >= 100 ? 100 : Math.min(100, l + 0.56)));
    }, 65);
    return () => clearInterval(id);
  }, [running, runId]);

  useEffect(() => {
    if (progress < 100) return;
    const t = setTimeout(() => {
      setProgress(0);
      setLegacy(0);
      setRunId((r) => r + 1);
    }, 3400);
    return () => clearTimeout(t);
  }, [progress]);

  const restart = () => {
    setProgress(0);
    setLegacy(0);
    setRunning(true);
    setRunId((r) => r + 1);
  };

  return (
    <SpotlightCard className="rounded-[20px] p-6 sm:p-7">
      <div className="flex flex-wrap items-center justify-between gap-3 mb-6">
        <div>
          <div className="inline-flex items-center gap-1.5 text-[11px] font-mono uppercase tracking-[0.16em] text-[#FF6B4A]">
            <Zap className="w-3.5 h-3.5" />
            Pipeline Simulation · 12.2 GB Swarm
          </div>
          <h3 className="text-lg sm:text-xl font-extrabold text-ink mt-1">
            Why adaptive pipelining changes everything.
          </h3>
        </div>
        <div className="flex items-center gap-2">
          <motion.button
            type="button"
            whileHover={{ scale: 1.05 }}
            whileTap={{ scale: 0.94 }}
            onClick={() => setRunning((r) => !r)}
            className="btn-sheen px-3 py-1.5 rounded-full bg-surface2 border border-white/12 hover:border-crimson/40 text-xs font-bold inline-flex items-center gap-1.5"
          >
            <Play className="w-3 h-3" />
            {running ? 'Pause' : 'Resume'}
          </motion.button>
          <motion.button
            type="button"
            whileHover={{ scale: 1.1, rotate: -30 }}
            whileTap={{ scale: 0.9 }}
            onClick={restart}
            className="p-1.5 rounded-full bg-surface2 border border-white/12 hover:border-crimson/40 text-muted hover:text-ink transition"
            aria-label="Restart race"
          >
            <RotateCcw className="w-3.5 h-3.5" />
          </motion.button>
        </div>
      </div>

      <div className="space-y-5">
        <div>
          <div className="flex items-center justify-between text-xs mb-2">
            <span className="inline-flex items-center gap-2 font-bold text-ink">
              <img src="/logo.png" alt="" className="w-4 h-4 rounded-sm" />
              RawTorrent (rust_core · 192-block BDP pipeline)
            </span>
            <span className="font-mono font-bold text-mint tabular-nums">
              {progress >= 100 ? 'Complete ✓' : `${progress.toFixed(0)}% · ~58 MB/s`}
            </span>
          </div>
          <div className="relative h-9 rounded-xl bg-void border border-white/10 overflow-hidden p-1.5">
            <motion.div
              className="h-full rounded-lg bg-gradient-to-r from-[#FA243C] via-[#FF6B4A] to-[#FF9F0A] relative overflow-hidden"
              style={{ width: `${progress}%` }}
            >
              {running && progress < 100 && (
                <motion.div
                  animate={{ x: ['-100%', '220%'] }}
                  transition={{ duration: 1.0, repeat: Infinity, ease: 'linear' }}
                  className="absolute inset-y-0 w-16 bg-gradient-to-r from-transparent via-white/40 to-transparent"
                />
              )}
            </motion.div>
            <div className="absolute inset-0 flex items-center justify-end pr-2.5 pointer-events-none">
              <span className="font-mono text-[10px] font-bold text-white/95 drop-shadow">
                {((progress / 100) * 12.2).toFixed(1)} / 12.2 GB
              </span>
            </div>
          </div>
        </div>

        <div>
          <div className="flex items-center justify-between text-xs mb-2">
            <span className="font-semibold text-muted">
              Static 12-block queue (typical choked default)
            </span>
            <span className="font-mono text-faint tabular-nums">
              {legacy.toFixed(0)}% · ~17 MB/s
            </span>
          </div>
          <div className="relative h-7 rounded-xl bg-void border border-white/[0.07] overflow-hidden p-1">
            <motion.div className="h-full rounded-lg bg-white/20" style={{ width: `${legacy}%` }} />
            <div className="absolute inset-0 flex items-center justify-end pr-2.5 pointer-events-none">
              <span className="font-mono text-[10px] text-white/55">
                {((legacy / 100) * 12.2).toFixed(1)} / 12.2 GB
              </span>
            </div>
          </div>
        </div>
      </div>

      <p className="text-[11px] font-mono text-faint mt-4">
        Illustrative simulation showing Bandwidth × RTT pipe saturation (16 KiB blocks).
      </p>
    </SpotlightCard>
  );
}

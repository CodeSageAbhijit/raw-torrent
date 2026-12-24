import React from 'react';
import { motion } from 'framer-motion';
import { Cpu, Globe2, HardDrive } from 'lucide-react';
import SpotlightCard from './SpotlightCard';

export default function P2pDiagram() {
  return (
    <SpotlightCard className="rounded-[22px] p-6 sm:p-10 overflow-hidden">
      <div className="grid grid-cols-1 md:grid-cols-[1fr_auto_1fr] items-center gap-6 md:gap-4">
        {/* Left Node: Global Swarm */}
        <motion.div
          whileHover={{ y: -4, scale: 1.02 }}
          transition={{ duration: 0.22 }}
          className="flex flex-col items-center text-center"
        >
          <div className="w-full max-w-[200px] aspect-[16/10] rounded-2xl bg-[#16131a] border border-white/15 p-3 relative overflow-hidden shadow-[0_12px_40px_rgba(0,0,0,0.45)] hover:border-crimson/40 transition-colors">
            <div className="flex items-center gap-1 mb-2">
              <span className="w-2 h-2 rounded-full bg-white/25" />
              <span className="w-2 h-2 rounded-full bg-white/15" />
              <span className="w-2 h-2 rounded-full bg-white/10" />
            </div>
            <div className="flex items-center justify-center h-[calc(100%-16px)] relative">
              {[0, 1, 2].map((r) => (
                <motion.span
                  key={r}
                  animate={{ scale: [0.6, 1.85], opacity: [0.6, 0] }}
                  transition={{
                    duration: 2.4,
                    repeat: Infinity,
                    delay: r * 0.8,
                    ease: 'easeOut',
                  }}
                  className="absolute w-10 h-10 rounded-full border border-[#FF6B4A]/60"
                />
              ))}
              <div className="w-9 h-9 rounded-xl bg-[#FA243C]/15 border border-[#FA243C]/50 flex items-center justify-center text-[#FF6B4A] relative z-10">
                <Globe2 className="w-5 h-5" />
              </div>
            </div>
          </div>
          <div className="mt-3.5 font-bold text-sm text-ink">Global Swarm Peers</div>
          <div className="text-xs text-faint mt-0.5">TCP · uTP · DHT · PEX · LSD</div>
        </motion.div>

        {/* Center Beam + Animated Packets */}
        <div className="flex flex-col items-center justify-center min-w-[220px] relative py-4 md:py-0">
          <div className="hidden md:block absolute top-1/2 -translate-y-1/2 left-0 right-0 h-[2px] bg-gradient-to-r from-[#FF6B4A]/70 via-[#FA243C] to-[#30D158]/70" />
          <motion.span
            animate={{ left: ['4%', '92%'], opacity: [0, 1, 1, 0] }}
            transition={{ duration: 1.85, repeat: Infinity, ease: 'easeInOut' }}
            className="hidden md:block absolute top-1/2 -translate-y-1/2 w-2.5 h-2.5 rounded-full bg-[#FF6B4A] shadow-[0_0_14px_#FF6B4A]"
          />
          <motion.span
            animate={{ left: ['92%', '4%'], opacity: [0, 1, 1, 0] }}
            transition={{ duration: 2.25, repeat: Infinity, delay: 0.7, ease: 'easeInOut' }}
            className="hidden md:block absolute top-1/2 -translate-y-1/2 w-2 h-2 rounded-full bg-mint shadow-[0_0_12px_#30D158]"
          />

          <motion.div
            whileHover={{ scale: 1.06 }}
            className="relative z-10 px-4 py-2 rounded-full bg-[#15121a] border border-crimson/55 shadow-[0_0_30px_rgba(250,36,60,0.24)] inline-flex items-center gap-2"
          >
            <Cpu className="w-3.5 h-3.5 text-crimson" />
            <span className="text-xs font-extrabold text-ink whitespace-nowrap">
              BDP-Pipelined rust_core
            </span>
          </motion.div>
          <div className="text-[11px] font-mono text-faint mt-3 text-center">
            2 MiB buffers · SHA verify off net thread
          </div>
        </div>

        {/* Right Node: Direct POSIX Storage */}
        <motion.div
          whileHover={{ y: -4, scale: 1.02 }}
          transition={{ duration: 0.22 }}
          className="flex flex-col items-center text-center"
        >
          <div className="w-full max-w-[200px] aspect-[16/10] rounded-2xl bg-[#131715] border border-white/15 p-3 shadow-[0_12px_40px_rgba(0,0,0,0.45)] hover:border-mint/40 transition-colors flex flex-col justify-between">
            <div className="flex items-center justify-between">
              <span className="inline-flex items-center gap-1 text-[10px] font-mono text-mint">
                <HardDrive className="w-3 h-3" /> POSIX
              </span>
              <span className="text-[10px] font-mono text-faint">DIRECT</span>
            </div>
            <div className="grid grid-cols-6 gap-1 mt-1">
              {Array.from({ length: 18 }).map((_, i) => (
                <motion.div
                  key={i}
                  animate={{
                    opacity: [0.35, 1, 0.75],
                    backgroundColor:
                      i % 5 === 0
                        ? ['rgba(255,255,255,0.12)', '#FF9F0A', '#30D158']
                        : '#30D158',
                  }}
                  transition={{
                    duration: 2.2,
                    repeat: Infinity,
                    delay: i * 0.08,
                  }}
                  className="h-3 rounded-[3px]"
                />
              ))}
            </div>
            <div className="h-1.5 w-full rounded-full bg-white/10 overflow-hidden mt-1.5">
              <motion.div
                animate={{ width: ['35%', '98%'] }}
                transition={{ duration: 3.4, repeat: Infinity, ease: 'easeInOut' }}
                className="h-full bg-mint rounded-full"
              />
            </div>
          </div>
          <div className="mt-3.5 font-bold text-sm text-ink">Your Device Disk</div>
          <div className="text-xs text-faint mt-0.5">macOS · Windows · Android</div>
        </motion.div>
      </div>
    </SpotlightCard>
  );
}

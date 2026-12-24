import React from 'react';
import { motion } from 'framer-motion';
import { ArrowRight, Check, Folder, Link2 } from 'lucide-react';
import SpotlightCard from './SpotlightCard';

export default function InstallStepVisuals() {
  return (
    <div className="grid grid-cols-1 md:grid-cols-2 gap-5">
      {/* Step 01 */}
      <SpotlightCard className="rounded-[20px] p-7 flex flex-col justify-between group">
        <div>
          <span className="inline-flex items-center justify-center w-8 h-7 rounded-md bg-crimson/15 border border-crimson/35 font-mono text-xs font-bold text-[#FF6B4A]">
            01
          </span>
          <h3 className="text-xl font-extrabold text-ink mt-4">
            Install & open RawTorrent
          </h3>
          <p className="text-sm text-muted leading-relaxed mt-2">
            Download the native build for macOS (11.5 MB zip), Windows (11.0 MB zip), or Android (30.8 MB APK). Launch instantly — no account, no browser runtime.
          </p>
        </div>

        <div className="mt-7 rounded-2xl bg-[#f5f7fb] text-[#0d1017] overflow-hidden shadow-[0_18px_45px_rgba(0,0,0,0.45)] border border-white group-hover:-translate-y-1 transition-transform duration-300">
          <div className="h-8 px-3.5 flex items-center gap-1.5 bg-[#eaedf5] border-b border-black/[0.07]">
            <span className="w-2.5 h-2.5 rounded-full bg-[#ff5f57]" />
            <span className="w-2.5 h-2.5 rounded-full bg-[#febc2e]" />
            <span className="w-2.5 h-2.5 rounded-full bg-[#28c840]" />
            <span className="mx-auto text-[11px] font-bold text-black/65">RawTorrent</span>
          </div>
          <div className="px-8 py-9 flex items-center justify-center gap-6 sm:gap-10">
            <motion.div
              animate={{ x: [0, 8, 0] }}
              transition={{ duration: 2.6, repeat: Infinity, ease: 'easeInOut' }}
              className="flex flex-col items-center gap-2"
            >
              <img src="/logo.png" alt="RawTorrent" className="w-14 h-14 rounded-2xl shadow-lg" />
              <span className="text-[11px] font-bold text-black/75">RawTorrent.app</span>
            </motion.div>

            <motion.div
              animate={{ x: [-3, 4, -3], opacity: [0.45, 1, 0.45] }}
              transition={{ duration: 2.0, repeat: Infinity, ease: 'easeInOut' }}
              className="text-crimson/70"
            >
              <ArrowRight className="w-5 h-5" />
            </motion.div>

            <div className="flex flex-col items-center gap-2">
              <div className="w-14 h-14 rounded-2xl bg-[#FA243C]/12 border border-[#FA243C]/35 flex items-center justify-center text-[#FA243C]">
                <Folder className="w-8 h-8 fill-[#FA243C]/25" />
              </div>
              <span className="text-[11px] font-bold text-black/75">Applications</span>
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

import React from 'react';
import { Check } from 'lucide-react';
import { COMPARISON_NOTE, COMPARISON_ROWS } from '../data/release';

export default function ComparisonTable() {
  return (
    <div>
      <div className="tr-card rounded-[22px] overflow-hidden">
        <div className="overflow-x-auto">
          <table className="w-full text-left border-collapse min-w-[680px]">
            <thead>
              <tr className="border-b border-white/[0.08] text-xs font-semibold text-muted">
                <th className="py-5 px-6 font-semibold text-faint">Capability / Benchmark</th>
                <th className="py-5 px-5 font-extrabold text-ink bg-[#FA243C]/[0.08] border-t-2 border-t-[#FA243C] border-x border-x-[#FA243C]/25">
                  <span className="inline-flex items-center gap-2">
                    <img src="/logo.png" alt="RawTorrent" className="w-5 h-5 rounded-md" />
                    RawTorrent
                  </span>
                </th>
                <th className="py-5 px-5 font-semibold text-muted">µTorrent</th>
                <th className="py-5 px-5 font-semibold text-muted">LibreTorrent</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-white/[0.06] text-[13px]">
              {COMPARISON_ROWS.map((row) => (
                <tr key={row.feature} className="hover:bg-white/[0.03] transition-colors">
                  <td className="py-4 px-6 font-bold text-ink/90">{row.feature}</td>
                  <td className="py-4 px-5 font-bold text-ink bg-[#FA243C]/[0.05] border-x border-x-[#FA243C]/18">
                    <span className="inline-flex items-center gap-2">
                      <Check className="w-3.5 h-3.5 text-[#FF6B4A] shrink-0" />
                      <span>{row.raw}</span>
                    </span>
                  </td>
                  <td className="py-4 px-5 text-muted">{row.utorrent}</td>
                  <td className="py-4 px-5 text-muted">{row.libre}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>
      <p className="mt-3 text-[11.5px] text-faint leading-relaxed max-w-4xl">
        {COMPARISON_NOTE}
      </p>
    </div>
  );
}

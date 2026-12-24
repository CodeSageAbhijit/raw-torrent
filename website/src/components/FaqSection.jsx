import React, { useState } from 'react';
import { motion, AnimatePresence } from 'framer-motion';
import { Plus, X } from 'lucide-react';
import { FAQ_ITEMS } from '../data/release';

export default function FaqSection() {
  const [open, setOpen] = useState(0);

  return (
    <div className="space-y-3">
      {FAQ_ITEMS.map((item, i) => {
        const isOpen = open === i;
        return (
          <div
            key={item.q}
            className={`rounded-[16px] border transition-all duration-200 ${
              isOpen
                ? 'bg-[#151117] border-[#FA243C]/45 shadow-[0_0_32px_rgba(250,36,60,0.10)]'
                : 'bg-surface border-white/[0.08] hover:border-crimson/30 hover:translate-x-0.5'
            }`}
          >
            <button
              type="button"
              onClick={() => setOpen(isOpen ? -1 : i)}
              className="w-full px-6 py-5 flex items-center justify-between gap-4 text-left"
              aria-expanded={isOpen}
            >
              <span className="text-[15px] font-bold text-ink">{item.q}</span>
              <span className="text-[#FF6B4A] shrink-0 transition-transform duration-200">
                {isOpen ? <X className="w-4 h-4" /> : <Plus className="w-4 h-4" />}
              </span>
            </button>
            <AnimatePresence initial={false}>
              {isOpen && (
                <motion.div
                  initial={{ height: 0, opacity: 0 }}
                  animate={{ height: 'auto', opacity: 1 }}
                  exit={{ height: 0, opacity: 0 }}
                  transition={{ duration: 0.24, ease: [0.16, 1, 0.3, 1] }}
                  className="overflow-hidden"
                >
                  <div className="px-6 pb-5 text-sm text-muted leading-relaxed max-w-3xl">
                    {item.a}
                  </div>
                </motion.div>
              )}
            </AnimatePresence>
          </div>
        );
      })}
    </div>
  );
}

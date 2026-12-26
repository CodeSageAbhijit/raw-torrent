import React, { useState } from 'react';
import { motion, AnimatePresence } from 'framer-motion';
import { ArrowRight, Download, Github, Rocket } from 'lucide-react';
import {
  PORTFOLIO_URL,
  REPO_URL,
  TRUST_PILLARS,
} from './data/release';
import { useLatestRelease } from './data/useLatestRelease';
import HeroAppStage from './components/HeroAppStage';
import HeroMacbookTrailer from './components/HeroMacbookTrailer';
import P2pDiagram from './components/P2pDiagram';
import InstallStepVisuals from './components/InstallStepVisuals';
import SwarmRaceCard from './components/SwarmRaceCard';
import DownloadsHub from './components/DownloadsHub';
import ComparisonTable from './components/ComparisonTable';
import FaqSection from './components/FaqSection';
import SupportSection from './components/SupportSection';
import SpotlightCard from './components/SpotlightCard';
import ScrollProgressBar from './components/ScrollProgressBar';
import AnimatedCounter from './components/AnimatedCounter';
import CloserCtaCard from './components/CloserCtaCard';

const reveal = {
  initial: { opacity: 0, y: 22 },
  whileInView: { opacity: 1, y: 0 },
  viewport: { once: true, amount: 0.16 },
  transition: { duration: 0.5, ease: [0.16, 1, 0.3, 1] },
};

export default function App() {
  const [activePlatform, setActivePlatform] = useState('macos');
  const [logoClicks, setLogoClicks] = useState(0);
  const [turboToast, setTurboToast] = useState(false);
  const latestRelease = useLatestRelease();

  const handleLogoClick = (e) => {
    e.preventDefault();
    const next = logoClicks + 1;
    setLogoClicks(next);
    if (next >= 3) {
      setLogoClicks(0);
      setTurboToast(true);
      setTimeout(() => setTurboToast(false), 3200);
    }
  };

  return (
    <div className="min-h-screen bg-void text-ink relative">
      <ScrollProgressBar />
      <div className="fixed inset-0 hero-mesh pointer-events-none" />

      {/* Secret 3-click logo Easter Egg toast */}
      <AnimatePresence>
        {turboToast && (
          <motion.div
            initial={{ opacity: 0, y: -24, scale: 0.92 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: -18, scale: 0.94 }}
            className="fixed top-20 left-1/2 -translate-x-1/2 z-50 px-5 py-2.5 rounded-full bg-[#151117] border border-crimson/60 shadow-[0_0_40px_rgba(250,36,60,0.45)] flex items-center gap-2 text-xs font-extrabold text-white"
          >
            <Rocket className="w-4 h-4 text-crimson" />
            MAX TURBO UNLOCKED · 192 blocks in flight · zero silent caps!
          </motion.div>
        )}
      </AnimatePresence>

      {/* Clean 68px sticky navbar */}
      <header className="sticky top-0 z-40 h-[68px] border-b border-white/[0.08] bg-void/80 backdrop-blur-xl">
        <div className="max-w-[1100px] mx-auto px-5 sm:px-8 h-full flex items-center justify-between gap-4">
          <a
            href="#"
            onClick={handleLogoClick}
            className="flex items-center gap-2.5 group"
            title="Click 3 times for an Easter egg"
          >
            <motion.img
              src="/logo.png"
              alt="RawTorrent"
              whileHover={{ rotate: 8, scale: 1.08 }}
              whileTap={{ scale: 0.86, rotate: -10 }}
              className="w-7 h-7 rounded-[8px]"
            />
            <span className="font-extrabold tracking-tight text-[15px]">RawTorrent</span>
            <span className="font-mono text-[11px] text-[#FF6B4A] bg-crimson/10 border border-crimson/30 px-2 py-0.5 rounded-full">
              {latestRelease.version}
            </span>
          </a>

          <nav className="hidden md:flex items-center gap-7 text-[13px] font-semibold text-muted">
            <a href="#architecture" className="nav-link hover:text-ink transition">Architecture</a>
            <a href="#pipeline" className="nav-link hover:text-ink transition">Speed</a>
            <a href="#how" className="nav-link hover:text-ink transition">Quick Start</a>
            <a href="#compare" className="nav-link hover:text-ink transition">Compare</a>
            <a href="#faq" className="nav-link hover:text-ink transition">FAQ</a>
            <a href="#support" className="nav-link hover:text-ink transition">Support</a>
          </nav>

          <div className="flex items-center gap-2.5">
            <a
              href={REPO_URL}
              className="btn-sheen inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-[10px] border border-white/12 bg-surface hover:border-crimson/40 text-xs font-semibold text-ink"
            >
              <Github className="w-3.5 h-3.5" />
              <span className="hidden sm:inline">GitHub</span>
            </a>
            <a
              href="#downloads"
              className="btn-sheen inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-[10px] bg-ink text-void hover:bg-white text-xs font-bold shadow-btn"
            >
              <Download className="w-3.5 h-3.5" />
              Download
            </a>
          </div>
        </div>
      </header>

      <main className="relative z-10 max-w-[1100px] mx-auto px-5 sm:px-8">
        {/* HERO */}
        <section className="pt-14 sm:pt-20 pb-16 text-center">
          <motion.h1
            initial={{ opacity: 0, y: 18 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ duration: 0.55 }}
            className="text-4xl sm:text-6xl font-extrabold tracking-[-0.035em] leading-[1.06] max-w-3xl mx-auto"
          >
            Lightweight torrent engine,
            <br />
            built for{' '}
            <span className="text-transparent bg-clip-text bg-gradient-to-r from-[#FA243C] via-[#FF6B4A] to-[#FF9F0A]">
              pure speed.
            </span>
          </motion.h1>

          <motion.p
            initial={{ opacity: 0, y: 14 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ duration: 0.55, delay: 0.08 }}
            className="mt-5 text-base sm:text-lg text-muted max-w-2xl mx-auto leading-relaxed"
          >
            Native macOS, Windows, and Android clients sharing one{' '}
            <span className="relative inline-block px-1.5 text-ink font-semibold">
              rust_core
              <svg
                aria-hidden="true"
                viewBox="0 0 110 34"
                className="absolute -inset-x-1 -inset-y-1 w-[calc(100%+8px)] h-[calc(100%+8px)] pointer-events-none text-[#FF6B4A]/55"
              >
                <ellipse
                  cx="55"
                  cy="17"
                  rx="51"
                  ry="14"
                  fill="none"
                  stroke="currentColor"
                  strokeWidth="1.2"
                  transform="rotate(-2 55 17)"
                />
              </svg>
            </span>{' '}
            engine.
            <br className="hidden sm:block" />
            Zero ads, zero idle notifications, zero background bloat.
          </motion.p>

          <motion.div
            initial={{ opacity: 0, y: 12 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ duration: 0.5, delay: 0.14 }}
            className="mt-7 flex flex-wrap items-center justify-center gap-3"
          >
            <a
              href="#downloads"
              className="btn-sheen inline-flex items-center gap-2.5 px-6 py-3 rounded-[12px] bg-ink text-void font-bold text-sm shadow-btn hover:bg-white"
            >
              <Download className="w-4 h-4" />
              Download RawTorrent
            </a>
            <a
              href="#pipeline"
              className="btn-sheen inline-flex items-center gap-2 px-5 py-3 rounded-[12px] bg-surface border border-crimson/35 hover:border-crimson/70 text-ink font-semibold text-sm group"
            >
              Watch Pipeline Race
              <ArrowRight className="w-4 h-4 text-[#FF6B4A] group-hover:translate-x-1 transition-transform" />
            </a>
          </motion.div>

          <div className="mt-4 flex flex-wrap items-center justify-center gap-2">
            <a
              href="#downloads"
              onClick={() => setActivePlatform('android')}
              className="btn-sheen inline-flex items-center gap-2 px-3.5 py-1.5 rounded-full bg-surface border border-white/10 hover:border-mint/50 text-xs font-medium text-muted hover:text-ink group"
            >
              <span className="w-1.5 h-1.5 rounded-full bg-mint" />
              Android ARM64 · Lightweight · Zero FUSE
              <ArrowRight className="w-3 h-3 text-faint group-hover:translate-x-0.5 transition-transform" />
            </a>
            <a
              href="#compare"
              className="btn-sheen inline-flex items-center gap-2 px-3.5 py-1.5 rounded-full bg-surface border border-white/10 hover:border-crimson/50 text-xs font-medium text-muted hover:text-ink group"
            >
              <span className="w-1.5 h-1.5 rounded-full bg-[#FF6B4A]" />
              Compare vs µTorrent & LibreTorrent
              <ArrowRight className="w-3 h-3 text-faint group-hover:translate-x-0.5 transition-transform" />
            </a>
          </div>

          <motion.div
            initial={{ opacity: 0, y: 20 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ duration: 0.65, delay: 0.18 }}
            className="mt-10"
          >
            <HeroAppStage
              activePlatform={activePlatform}
              onSelect={setActivePlatform}
            />
          </motion.div>

          <motion.div
            {...reveal}
            className="mt-12 grid grid-cols-2 sm:grid-cols-4 gap-4 max-w-[820px] mx-auto"
          >
            {[
              { label: 'Footprint', text: 'Lightweight' },
              { label: 'Ad bloat', text: 'Zero' },
              { label: 'Desktop RAM', val: 79, dec: 0, pre: '~', suf: ' MB' },
              { label: 'Pipeline blocks', val: 192, dec: 0, suf: '' },
            ].map((m) => (
              <motion.div
                key={m.label}
                whileHover={{ y: -3, borderColor: 'rgba(250,36,60,0.4)' }}
                className="rounded-2xl bg-surface/80 border border-white/[0.08] px-4 py-3.5 transition-colors"
              >
                <div className="text-xl sm:text-2xl font-extrabold text-ink">
                  {m.text ? (
                    m.text
                  ) : (
                    <AnimatedCounter
                      value={m.val}
                      decimals={m.dec}
                      prefix={m.pre}
                      suffix={m.suf}
                    />
                  )}
                </div>
                <div className="text-[11px] font-mono text-faint mt-0.5">{m.label}</div>
              </motion.div>
            ))}
          </motion.div>
        </section>

        {/* TRAILER SHOWCASE */}
        <motion.section {...reveal} id="trailer" className="py-14 sm:py-16 border-t border-white/[0.07]">
          <div className="text-center max-w-xl mx-auto mb-8">
            <h2 className="text-3xl sm:text-4xl font-extrabold tracking-[-0.025em] leading-[1.12]">
              See RawTorrent in action.
            </h2>
            <p className="text-muted mt-2.5 text-sm sm:text-base leading-relaxed">
              Native speed across desktop and mobile — built on a single lightweight Rust engine.
            </p>
          </div>
          <HeroMacbookTrailer />
        </motion.section>

        {/* P2P ARCHITECTURE DIAGRAM */}
        <motion.section {...reveal} id="architecture" className="py-14 sm:py-16 border-t border-white/[0.07]">
          <div className="max-w-2xl mb-8">
            <div className="inline-flex items-center gap-2 text-[11px] font-mono uppercase tracking-[0.16em] text-[#FF6B4A] mb-2.5">
              <span className="w-1.5 h-1.5 rounded-full bg-[#FF6B4A]" />
              Zero-Relay Architecture
            </div>
            <h2 className="text-3xl sm:text-4xl font-extrabold tracking-[-0.025em] leading-[1.12]">
              Your downloads never touch our servers.
            </h2>
            <p className="text-muted mt-2.5 text-sm sm:text-base leading-relaxed">
              RawTorrent connects directly to swarm peers over TCP/uTP, verifies piece hashes off the network thread, and writes straight to disk.
            </p>
          </div>

          <P2pDiagram />

          <div className="grid grid-cols-1 md:grid-cols-3 gap-4 mt-5">
            {TRUST_PILLARS.map((p, idx) => (
              <motion.div
                key={p.title}
                initial={{ opacity: 0, y: 16 }}
                whileInView={{ opacity: 1, y: 0 }}
                viewport={{ once: true, amount: 0.2 }}
                transition={{ duration: 0.4, delay: idx * 0.08 }}
              >
                <SpotlightCard className="rounded-[18px] p-5 h-full">
                  <h3 className="text-[15px] font-bold text-ink">{p.title}</h3>
                  <p className="text-sm text-muted leading-relaxed mt-1.5">{p.desc}</p>
                </SpotlightCard>
              </motion.div>
            ))}
          </div>
        </motion.section>

        {/* PIPELINE RACE */}
        <motion.section {...reveal} id="pipeline" className="py-14 sm:py-16 border-t border-white/[0.07]">
          <SwarmRaceCard />
        </motion.section>

        {/* 2-STEP INSTALL */}
        <motion.section {...reveal} id="how" className="py-14 sm:py-16 border-t border-white/[0.07]">
          <div className="max-w-2xl mb-8">
            <h2 className="text-3xl sm:text-4xl font-extrabold tracking-[-0.025em] leading-[1.12]">
              From download to full speed in seconds.
            </h2>
          </div>
          <InstallStepVisuals
            activePlatform={activePlatform}
            platforms={latestRelease.platforms}
          />
        </motion.section>

        {/* COMPARISON TABLE */}
        <motion.section {...reveal} id="compare" className="py-14 sm:py-16 border-t border-white/[0.07]">
          <div className="max-w-2xl mb-8">
            <h2 className="text-3xl sm:text-4xl font-extrabold tracking-[-0.025em] leading-[1.12]">
              Why RawTorrent over the alternatives?
            </h2>
          </div>
          <ComparisonTable />
        </motion.section>

        {/* DOWNLOADS */}
        <motion.section {...reveal} id="downloads" className="py-14 sm:py-16 border-t border-white/[0.07]">
          <div className="max-w-2xl mb-8">
            <div className="inline-flex items-center gap-2 text-[11px] font-mono uppercase tracking-[0.16em] text-mint mb-2.5">
              <span className="w-1.5 h-1.5 rounded-full bg-mint" />
              All Platforms · {latestRelease.version}
            </div>
            <h2 className="text-3xl sm:text-4xl font-extrabold tracking-[-0.025em] leading-[1.12]">
              Download for every device.
            </h2>
          </div>
          <DownloadsHub
            activePlatform={activePlatform}
            onSelect={setActivePlatform}
            platforms={latestRelease.platforms}
          />
        </motion.section>

        {/* FAQ */}
        <motion.section {...reveal} id="faq" className="py-14 sm:py-16 border-t border-white/[0.07]">
          <div className="max-w-2xl mb-8">
            <div className="inline-flex items-center gap-2 text-[11px] font-mono uppercase tracking-[0.16em] text-[#FF6B4A] mb-2.5">
              <span className="w-1.5 h-1.5 rounded-full bg-[#FF6B4A]" />
              FAQ
            </div>
            <h2 className="text-3xl sm:text-4xl font-extrabold tracking-[-0.025em] leading-[1.12]">
              Quick answers before you install.
            </h2>
          </div>
          <FaqSection />
        </motion.section>

        {/* SUPPORT, BUG REPORTS & CONTACT */}
        <motion.section {...reveal} id="support" className="py-14 sm:py-16 border-t border-white/[0.07]">
          <div className="max-w-2xl mb-8">
            <div className="inline-flex items-center gap-2 text-[11px] font-mono uppercase tracking-[0.16em] text-[#FF6B4A] mb-2.5">
              <span className="w-1.5 h-1.5 rounded-full bg-[#FF6B4A]" />
              Support & Contact
            </div>
            <h2 className="text-3xl sm:text-4xl font-extrabold tracking-[-0.025em] leading-[1.12]">
              Report a bug, pitch an idea, or say hi.
            </h2>
            <p className="text-muted mt-2.5 text-sm sm:text-base leading-relaxed">
              Use structured GitHub templates for issues and feature requests, or send a direct message below.
            </p>
          </div>
          <SupportSection />
        </motion.section>

        {/* WATERMARK CLOSER CTA */}
        <motion.section {...reveal} className="py-14">
          <CloserCtaCard>
            <h2 className="relative z-10 text-3xl sm:text-5xl font-extrabold tracking-[-0.03em] leading-[1.08] max-w-2xl mx-auto">
              Ditch the ad bloat. Download with pure Rust.
            </h2>
            <p className="relative z-10 text-muted mt-4 text-sm sm:text-base max-w-lg mx-auto">
              Open source and ready in seconds on macOS, Windows, and Android.
            </p>
            <div className="relative z-10 mt-8 flex flex-wrap items-center justify-center gap-3">
              <a
                href="#downloads"
                className="btn-sheen inline-flex items-center gap-2 px-6 py-3 rounded-[12px] bg-ink text-void font-bold text-sm shadow-btn hover:bg-white"
              >
                Download RawTorrent
              </a>
              <a
                href={REPO_URL}
                className="btn-sheen inline-flex items-center gap-2 px-6 py-3 rounded-[12px] bg-surface2 border border-white/12 hover:border-crimson/40 font-semibold text-sm"
              >
                View Source Code
              </a>
            </div>
          </CloserCtaCard>
        </motion.section>
      </main>

      <footer className="border-t border-white/[0.08] mt-8 py-12 bg-[#07080b]">
        <div className="max-w-[1100px] mx-auto px-5 sm:px-8">
          <div className="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-4 gap-10">
            <div>
              <div className="flex items-center gap-2.5">
                <img src="/logo.png" alt="RawTorrent" className="w-7 h-7 rounded-[8px]" />
                <span className="font-extrabold text-[15px]">RawTorrent</span>
              </div>
              <p className="text-xs text-faint leading-relaxed mt-3 max-w-[220px]">
                High-speed native BitTorrent engine in pure Rust. Built for Android, macOS, and Windows.
              </p>
            </div>
            <div>
              <div className="text-[11px] font-mono uppercase tracking-wider text-faint mb-3">Product</div>
              <ul className="space-y-2 text-sm text-muted">
                <li><a href="#downloads" className="hover:text-ink transition">Downloads</a></li>
                <li><a href="#architecture" className="hover:text-ink transition">Architecture</a></li>
                <li><a href="#pipeline" className="hover:text-ink transition">Pipeline Race</a></li>
                <li><a href="#compare" className="hover:text-ink transition">Compare</a></li>
              </ul>
            </div>
            <div>
              <div className="text-[11px] font-mono uppercase tracking-wider text-faint mb-3">Platforms</div>
              <ul className="space-y-2 text-sm text-muted">
                <li><a href="#downloads" onClick={() => setActivePlatform('macos')} className="hover:text-ink transition">macOS (arm64)</a></li>
                <li><a href="#downloads" onClick={() => setActivePlatform('windows')} className="hover:text-ink transition">Windows (x64)</a></li>
                <li><a href="#downloads" onClick={() => setActivePlatform('android')} className="hover:text-ink transition">Android (ARM64)</a></li>
              </ul>
            </div>
            <div>
              <div className="text-[11px] font-mono uppercase tracking-wider text-faint mb-3">Open Source</div>
              <ul className="space-y-2 text-sm text-muted">
                <li><a href={REPO_URL} className="hover:text-ink transition">GitHub</a></li>
                <li><a href={`${REPO_URL}/issues/new?template=bug_report.yml`} className="hover:text-ink transition">Report a Bug</a></li>
                <li><a href={`${REPO_URL}/issues/new?template=feature_request.yml`} className="hover:text-ink transition">Request Feature</a></li>
                <li><a href="#support" className="hover:text-ink transition">Contact</a></li>
                <li><a href={PORTFOLIO_URL} className="hover:text-ink transition">Portfolio</a></li>
              </ul>
            </div>
          </div>

          <div className="mt-10 pt-6 border-t border-white/[0.06] flex flex-col sm:flex-row items-center justify-between gap-3 text-xs text-faint">
            <span>© 2026 RawTorrent · All rights reserved.</span>
            <span>
              Built by{' '}
              <a
                href={PORTFOLIO_URL}
                className="text-ink font-semibold hover:text-[#FF6B4A] transition"
              >
                Abhijeet Kad
              </a>
            </span>
          </div>
        </div>
      </footer>
    </div>
  );
}

import React, { useState } from 'react';
import { motion } from 'framer-motion';
import {
  Bug,
  Check,
  Copy,
  ExternalLink,
  Lightbulb,
  Mail,
  MessageSquare,
  Send,
} from 'lucide-react';
import { PORTFOLIO_URL, REPO_URL } from '../data/release';
import SpotlightCard from './SpotlightCard';

const BUG_URL = `${REPO_URL}/issues/new?template=bug_report.yml`;
const FEATURE_URL = `${REPO_URL}/issues/new?template=feature_request.yml`;
const ISSUES_URL = `${REPO_URL}/issues`;

export default function SupportSection() {
  const [name, setName] = useState('');
  const [email, setEmail] = useState('');
  const [topic, setTopic] = useState('Feedback');
  const [message, setMessage] = useState('');
  const [error, setError] = useState('');
  const [copied, setCopied] = useState(false);
  const [opened, setOpened] = useState(false);

  const buildPayload = () => {
    const cleanName = name.trim() || 'RawTorrent User';
    const cleanEmail = email.trim();
    const subject = `[RawTorrent · ${topic}] Message from ${cleanName}`;
    const body = [
      message.trim(),
      '',
      '---',
      `From: ${cleanName}${cleanEmail ? ` <${cleanEmail}>` : ''}`,
      `Topic: ${topic}`,
      'Sent via: apps.abhijit-kad.dev/rawtorrent',
    ].join('\n');
    return { subject, body };
  };

  const handleSubmit = (e) => {
    e.preventDefault();
    if (message.trim().length < 8) {
      setError('Please write a short message (at least 8 characters).');
      return;
    }
    if (email.trim() && !/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email.trim())) {
      setError('Please enter a valid email address or leave it blank.');
      return;
    }
    setError('');
    const { subject, body } = buildPayload();
    const mailto = `mailto:abhijitkad62@gmail.com?subject=${encodeURIComponent(
      subject
    )}&body=${encodeURIComponent(body)}`;
    window.location.href = mailto;
    setOpened(true);
    setTimeout(() => setOpened(false), 4500);
  };

  const handleCopy = async () => {
    if (message.trim().length < 8) {
      setError('Please write a short message first so we can copy it.');
      return;
    }
    setError('');
    const { subject, body } = buildPayload();
    try {
      await navigator.clipboard.writeText(`${subject}\n\n${body}`);
      setCopied(true);
      setTimeout(() => setCopied(false), 2600);
    } catch {
      setError('Could not access clipboard — please use Send Email instead.');
    }
  };

  return (
    <div className="grid grid-cols-1 lg:grid-cols-5 gap-6">
      {/* Left: GitHub Issue Templates */}
      <div className="lg:col-span-2 flex flex-col gap-4">
        <SpotlightCard className="rounded-[20px] p-5">
          <div className="flex items-start gap-3">
            <div className="w-10 h-10 rounded-[12px] bg-crimson/15 border border-crimson/35 flex items-center justify-center text-[#FF6B4A] shrink-0">
              <Bug className="w-5 h-5" />
            </div>
            <div>
              <h3 className="text-[15px] font-bold text-ink">Report a Bug</h3>
              <p className="text-xs text-muted mt-1 leading-relaxed">
                Found a crash, speed drop, or UI glitch? Open a pre-formatted GitHub issue so it gets fixed fast.
              </p>
              <a
                href={BUG_URL}
                target="_blank"
                rel="noreferrer"
                className="btn-sheen mt-3 inline-flex items-center gap-1.5 px-3.5 py-2 rounded-[10px] bg-crimson/15 border border-crimson/40 hover:border-crimson/80 text-xs font-bold text-ink"
              >
                Open Bug Report
                <ExternalLink className="w-3.5 h-3.5 text-[#FF6B4A]" />
              </a>
            </div>
          </div>
        </SpotlightCard>

        <SpotlightCard className="rounded-[20px] p-5">
          <div className="flex items-start gap-3">
            <div className="w-10 h-10 rounded-[12px] bg-amber/15 border border-amber/35 flex items-center justify-center text-amber shrink-0">
              <Lightbulb className="w-5 h-5" />
            </div>
            <div>
              <h3 className="text-[15px] font-bold text-ink">Request a Feature</h3>
              <p className="text-xs text-muted mt-1 leading-relaxed">
                Have an idea for Android, macOS, or Windows? Share it using the feature request template.
              </p>
              <a
                href={FEATURE_URL}
                target="_blank"
                rel="noreferrer"
                className="btn-sheen mt-3 inline-flex items-center gap-1.5 px-3.5 py-2 rounded-[10px] bg-surface2 border border-white/15 hover:border-amber/60 text-xs font-bold text-ink"
              >
                Suggest Feature
                <ExternalLink className="w-3.5 h-3.5 text-amber" />
              </a>
            </div>
          </div>
        </SpotlightCard>

        <div className="flex items-center justify-between px-4 py-3 rounded-[14px] bg-surface/60 border border-white/[0.07] text-xs text-muted">
          <span className="inline-flex items-center gap-2">
            <MessageSquare className="w-3.5 h-3.5 text-mint" />
            Browse open discussions & fixes
          </span>
          <a
            href={ISSUES_URL}
            target="_blank"
            rel="noreferrer"
            className="font-bold text-ink hover:text-[#FF6B4A] transition inline-flex items-center gap-1"
          >
            All Issues <ExternalLink className="w-3 h-3" />
          </a>
        </div>
      </div>

      {/* Right: Validated Contact Form */}
      <SpotlightCard className="lg:col-span-3 rounded-[22px] p-6">
        <div className="flex items-center justify-between gap-3 mb-5">
          <div>
            <h3 className="text-lg font-extrabold text-ink flex items-center gap-2">
              <Mail className="w-4 h-4 text-[#FF6B4A]" />
              Send a Direct Message
            </h3>
            <p className="text-xs text-muted mt-0.5">
              Opens your email app pre-filled — or copy the formatted message in one click.
            </p>
          </div>
          <a
            href={`${PORTFOLIO_URL}/#contact`}
            target="_blank"
            rel="noreferrer"
            className="hidden sm:inline-flex items-center gap-1 text-[11px] font-mono text-faint hover:text-ink transition"
          >
            Portfolio Contact <ExternalLink className="w-3 h-3" />
          </a>
        </div>

        <form onSubmit={handleSubmit} className="space-y-4">
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-3.5">
            <div>
              <label htmlFor="rt-name" className="block text-[11px] font-mono uppercase tracking-wider text-faint mb-1.5">
                Name
              </label>
              <input
                id="rt-name"
                type="text"
                value={name}
                onChange={(e) => setName(e.target.value)}
                placeholder="Alex"
                className="w-full px-3.5 py-2.5 rounded-[11px] bg-void/80 border border-white/10 focus:border-crimson/70 focus:outline-none text-sm text-ink placeholder:text-faint/60 transition"
              />
            </div>
            <div>
              <label htmlFor="rt-email" className="block text-[11px] font-mono uppercase tracking-wider text-faint mb-1.5">
                Email (optional)
              </label>
              <input
                id="rt-email"
                type="email"
                value={email}
                onChange={(e) => setEmail(e.target.value)}
                placeholder="you@example.com"
                className="w-full px-3.5 py-2.5 rounded-[11px] bg-void/80 border border-white/10 focus:border-crimson/70 focus:outline-none text-sm text-ink placeholder:text-faint/60 transition"
              />
            </div>
          </div>

          <div>
            <span className="block text-[11px] font-mono uppercase tracking-wider text-faint mb-1.5">
              Topic
            </span>
            <div className="flex flex-wrap gap-2">
              {['Feedback', 'Bug', 'Feature Idea', 'Collaboration'].map((t) => {
                const active = topic === t;
                return (
                  <button
                    key={t}
                    type="button"
                    onClick={() => setTopic(t)}
                    className={`px-3 py-1.5 rounded-full text-xs font-semibold border transition cursor-pointer ${
                      active
                        ? 'bg-crimson/20 border-crimson/60 text-white'
                        : 'bg-void/60 border-white/10 text-muted hover:text-ink hover:border-white/25'
                    }`}
                  >
                    {t}
                  </button>
                );
              })}
            </div>
          </div>

          <div>
            <label htmlFor="rt-msg" className="block text-[11px] font-mono uppercase tracking-wider text-faint mb-1.5">
              Message
            </label>
            <textarea
              id="rt-msg"
              rows={4}
              value={message}
              onChange={(e) => {
                setMessage(e.target.value);
                if (error) setError('');
              }}
              placeholder="Tell us what's working well, what broke, or what you'd love to see next…"
              className="w-full px-3.5 py-2.5 rounded-[11px] bg-void/80 border border-white/10 focus:border-crimson/70 focus:outline-none text-sm text-ink placeholder:text-faint/60 resize-none transition"
            />
          </div>

          {error && (
            <p className="text-xs font-semibold text-[#FF6B4A]">{error}</p>
          )}
          {opened && (
            <motion.p
              initial={{ opacity: 0, y: 4 }}
              animate={{ opacity: 1, y: 0 }}
              className="text-xs font-semibold text-mint flex items-center gap-1.5"
            >
              <Check className="w-3.5 h-3.5" />
              Draft opened in your email app — thanks for reaching out!
            </motion.p>
          )}

          <div className="flex flex-wrap items-center gap-2.5 pt-1">
            <button
              type="submit"
              className="btn-sheen inline-flex items-center gap-2 px-5 py-2.5 rounded-[11px] bg-ink text-void hover:bg-white font-bold text-xs shadow-btn cursor-pointer"
            >
              <Send className="w-3.5 h-3.5" />
              Send Email
            </button>
            <button
              type="button"
              onClick={handleCopy}
              className="btn-sheen inline-flex items-center gap-2 px-4 py-2.5 rounded-[11px] bg-surface2 border border-white/12 hover:border-crimson/45 text-ink font-semibold text-xs cursor-pointer"
            >
              {copied ? <Check className="w-3.5 h-3.5 text-mint" /> : <Copy className="w-3.5 h-3.5" />}
              {copied ? 'Copied!' : 'Copy Message'}
            </button>
          </div>
        </form>
      </SpotlightCard>
    </div>
  );
}

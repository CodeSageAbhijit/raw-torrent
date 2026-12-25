import { useEffect, useState } from 'react';
import { APP_VERSION, PLATFORMS } from './release';

const API_URL = 'https://api.github.com/repos/CodeSageAbhijit/raw-torrent/releases/latest';
const CACHE_KEY = 'rawtorrent_latest_release_v1';
const CACHE_TTL_MS = 5 * 60 * 1000;

function formatAssetSize(bytes, suffix) {
  if (!bytes || bytes <= 0) return null;
  const mb = bytes / (1024 * 1024);
  return `${mb.toFixed(1)} MB ${suffix}`;
}

function applyRelease(data) {
  const version = typeof data?.tag_name === 'string' && data.tag_name.trim()
    ? data.tag_name.trim()
    : APP_VERSION;
  const assets = Array.isArray(data?.assets) ? data.assets : [];

  const platforms = PLATFORMS.map((p) => {
    const ext = p.id === 'macos' ? '.dmg' : p.id === 'windows' ? '.exe' : '.apk';
    const match = assets.find(
      (a) => typeof a?.name === 'string' && a.name.toLowerCase().endsWith(ext)
    );
    if (!match) return p;
    return {
      ...p,
      size: formatAssetSize(match.size, ext.slice(1)) || p.size,
      downloadUrl: match.browser_download_url || p.downloadUrl,
      filename: match.name || p.filename,
    };
  });

  return {
    version,
    platforms,
    publishedAt: data?.published_at || null,
  };
}

export function useLatestRelease() {
  const [release, setRelease] = useState(() => ({
    version: APP_VERSION,
    platforms: PLATFORMS,
    publishedAt: null,
  }));

  useEffect(() => {
    let cancelled = false;
    try {
      const raw = sessionStorage.getItem(CACHE_KEY);
      if (raw) {
        const cached = JSON.parse(raw);
        if (cached?.ts && Date.now() - cached.ts < CACHE_TTL_MS && cached.data) {
          setRelease(applyRelease(cached.data));
          return undefined;
        }
      }
    } catch {
      // ignore storage errors
    }

    fetch(API_URL, { headers: { Accept: 'application/vnd.github+json' } })
      .then((res) => (res.ok ? res.json() : null))
      .then((data) => {
        if (cancelled || !data?.tag_name) return;
        try {
          sessionStorage.setItem(CACHE_KEY, JSON.stringify({ ts: Date.now(), data }));
        } catch {
          // ignore storage errors
        }
        setRelease(applyRelease(data));
      })
      .catch(() => {
        // offline fallback: keep static release.js defaults
      });

    return () => {
      cancelled = true;
    };
  }, []);

  return release;
}

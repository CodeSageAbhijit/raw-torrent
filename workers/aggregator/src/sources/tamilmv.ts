/**
 * TamilMV HTML adapter (Tamil + Indian content).
 *
 * TamilMV mirrors change domains frequently and their markup varies between mirror generations,
 * so this adapter uses structure-agnostic extraction: every `magnet:?xt=urn:btih:` link is a
 * result; the title comes from the nearest preceding complete anchor; size is opportunistically
 * scanned from nearby text and stays null when absent. Domains come from the mirror registry.
 *
 * Search URL pattern: `https://<domain>/search/<query>`.
 */

import { SourceAdapter, UnifiedTorrent } from '../model';
import { getRegistry } from '../mirrors';
import { fetchText, parseSizeBytes, stripHtml } from './helpers';

/** Nearest complete `<a ...>TEXT</a>` at or before pos (searches backwards up to 900 chars). */
function nearestTitle(html: string, pos: number): string | null {
  const from = Math.max(0, pos - 900);
  const window = html.slice(from, pos);
  let cursor = window.length;
  for (let attempt = 0; attempt < 4; attempt++) {
    const aRel = window.lastIndexOf('<a', cursor);
    if (aRel < 0) return null;
    const gt = window.indexOf('>', aRel);
    if (gt >= 0) {
      const textStart = gt + 1;
      const aClose = window.indexOf('</a>', textStart);
      if (aClose >= 0) {
        const title = stripHtml(window.slice(textStart, aClose));
        if (title && title.length <= 200 && title.toLowerCase() !== 'magnet') {
          return title;
        }
      }
    }
    // Incomplete tag or unusable text — step back to the previous anchor.
    cursor = aRel;
  }
  return null;
}

/** Scan a ±300-char window around pos for a human size like "1.5 GB" / "700 MB". */
function nearbySize(html: string, pos: number): number | null {
  const from = Math.max(0, pos - 300);
  const to = Math.min(html.length, pos + 300);
  const window = html.slice(from, to);
  for (const m of window.matchAll(/([\d.,]+)\s*([a-zA-Z]{1,4})/g)) {
    const parsed = parseSizeBytes(`${m[1]} ${m[2]}`);
    if (parsed !== null) return parsed;
  }
  return null;
}

export const tamilmvAdapter: SourceAdapter = {
  name: 'tamilmv',
  async search(query: string, signal: AbortSignal): Promise<UnifiedTorrent[]> {
    const registry = await getRegistry();
    const domains = (registry['tamilmv'] ?? ['tamilmv.run', 'tamilmv.co']).slice(0, 3);
    let lastErr: unknown = null;
    for (const domain of domains) {
      try {
        const url = `https://${domain}/search/${encodeURIComponent(query)}`;
        const html = await fetchText(url, { signal });
        const out: UnifiedTorrent[] = [];
        const seen = new Set<string>();
        let cursor = 0;
        while (out.length < 30) {
          const lower = html.slice(cursor).toLowerCase();
          const rel = lower.indexOf('magnet:?xt=urn:btih:');
          if (rel < 0) break;
          const mStart = cursor + rel;
          const rest = html.slice(mStart);
          const endMatch = rest.search(/["'<\n]/);
          const mEnd =
            endMatch < 0 ? Math.min(mStart + 500, html.length) : mStart + endMatch;
          const magnet = html.slice(mStart, mEnd).trim();

          const hashMatch = /btih:([0-9a-f]{16,})/i.exec(magnet);
          const key = hashMatch ? hashMatch[1].toLowerCase() : magnet.slice(0, 80);
          if (!seen.has(key)) {
            seen.add(key);
            const title = nearestTitle(html, mStart) ?? `TamilMV result ${out.length + 1}`;
            out.push({
              title,
              info_hash: hashMatch ? hashMatch[1].toLowerCase() : null,
              magnet_uri: magnet,
              size_bytes: nearbySize(html, mStart),
              seeders: null,
              leechers: null,
              source: 'tamilmv',
              category: 'Movies',
              language: null,
              poster_image_url: null,
              file_list: null,
              publish_date: null,
              download_url: null,
              description: null,
              extra: {},
            });
          }
          cursor = Math.max(mEnd, cursor + 1);
        }
        // A 200-status parked/placeholder page parses to zero rows — keep trying
        // the remaining mirrors instead of returning empty.
        if (out.length > 0) return out;
        lastErr = new Error(`tamilmv: ${domain} returned no parseable results`);
      } catch (e) {
        lastErr = e;
      }
    }
    throw lastErr instanceof Error ? lastErr : new Error('tamilmv: all domains failed');
  },
};
/**
 * 1337x HTML adapter.
 *
 * Search URL: `https://<domain>/search/<query>/1/`. 1337x uses a stable table layout that has
 * survived its domain changes for years: each result row uses `coll-1` (title + magnet anchor),
 * `coll-2` (seeders), `coll-3` (leechers), `coll-4` (human-readable size). Domains come from
 * the mirror registry, so a TLD swap is a config change, not a redeploy.
 */

import { SourceAdapter, UnifiedTorrent, magnetFromHash } from '../model';
import { getRegistry } from '../mirrors';
import { extractMagnet, fetchText, parseSizeBytes, stripHtml } from './helpers';

function cellText(row: string, cls: string): string | null {
  const marker = `class="${cls}"`;
  const i = row.indexOf(marker);
  if (i < 0) return null;
  const hs = i + marker.length;
  const gt = row.indexOf('>', hs);
  if (gt < 0) return null;
  const end = row.indexOf('</td>', gt);
  if (end < 0) return null;
  return stripHtml(row.slice(gt + 1, end));
}

function toInt(s: string | null): number | null {
  if (s == null) return null;
  const n = parseInt(s.trim(), 10);
  return Number.isFinite(n) ? n : null;
}

function mapRow(row: string): UnifiedTorrent | null {
  // Title: first anchor text in the row.
  const aOpen = row.indexOf('<a');
  if (aOpen < 0) return null;
  const gt = row.indexOf('>', aOpen);
  if (gt < 0) return null;
  const aClose = row.indexOf('</a>', gt);
  if (aClose < 0) return null;
  const title = stripHtml(row.slice(gt + 1, aClose));
  if (!title) return null;

  // Magnet lives inside the coll-1 cell alongside the title link.
  const magnet = extractMagnet(row) ?? magnetFromHash('', title);
  const hashMatch = /btih:([0-9a-f]{16,})/i.exec(magnet);

  return {
    title,
    info_hash: hashMatch ? hashMatch[1].toLowerCase() : null,
    magnet_uri: magnet,
    size_bytes: (() => {
      const raw = cellText(row, 'coll-4');
      return raw ? parseSizeBytes(raw.trim()) : null;
    })(),
    seeders: toInt(cellText(row, 'coll-2')),
    leechers: toInt(cellText(row, 'coll-3')),
    source: '1337x',
    category: 'General',
    language: null,
    poster_image_url: null,
    file_list: null,
    publish_date: null,
    download_url: null,
    description: null,
    extra: {},
  };
}

export const x1337Adapter: SourceAdapter = {
  name: '1337x',
  async search(query: string, signal: AbortSignal): Promise<UnifiedTorrent[]> {
    const registry = await getRegistry();
    const domains = (registry['1337x'] ?? ['1337x.to', '1337x.is']).slice(0, 3);
    let lastErr: unknown = null;
    for (const domain of domains) {
      try {
        const url = `https://${domain}/search/${encodeURIComponent(query)}/1/`;
        const html = await fetchText(url, { signal });
        const out: UnifiedTorrent[] = [];
        let cursor = 0;
        while (out.length < 30) {
          const rel = html.indexOf('coll-1', cursor);
          if (rel < 0) break;
          const rowStart = cursor + rel;
          const next = html.indexOf('coll-1', rowStart + 6);
          const row = next < 0 ? html.slice(rowStart) : html.slice(rowStart, next);
          cursor = next < 0 ? html.length : next;
          const item = mapRow(row);
          if (item) out.push(item);
        }
        // A 200-status parked/placeholder page parses to zero rows — keep trying
        // the remaining mirrors instead of returning empty.
        if (out.length > 0) return out;
        lastErr = new Error(`1337x: ${domain} returned no parseable results`);
      } catch (e) {
        lastErr = e;
      }
    }
    throw lastErr instanceof Error ? lastErr : new Error('1337x: all domains failed');
  },
};
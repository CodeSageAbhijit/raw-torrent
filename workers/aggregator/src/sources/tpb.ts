/**
 * The Pirate Bay HTML adapter (scraped — no public API). Uses the mirror registry so TPB
 * TLD swaps don't break the worker.
 *
 * Endpoint: `https://<domain>/s/?q=<query>&page=1`. Result rows use `class="detLink"` for the
 * title+magnet anchor and `class="detDesc"` for the size line; seeders/leechers are the two
 * trailing numeric `</font>` cells. Parsing is index-based (no regex-heavy work — CPU budget).
 */

import { SourceAdapter, UnifiedTorrent, magnetFromHash } from '../model';
import { getRegistry } from '../mirrors';
import { extractMagnet, fetchText, parseSizeBytes, stripHtml, unescapeXml } from './helpers';

function mapRow(row: string): UnifiedTorrent | null {
  // Title + magnet from the detLink anchor: <a href="magnet:..." class="detLink">Title</a>
  const hrefStart = row.indexOf('href="');
  if (hrefStart < 0) return null;
  const hs = hrefStart + 6;
  const he = row.indexOf('"', hs);
  if (he < 0) return null;
  const href = unescapeXml(row.slice(hs, he));

  const titleOpen = row.indexOf('>');
  if (titleOpen < 0) return null;
  const ts = titleOpen + 1;
  const te = row.indexOf('</a>', ts);
  if (te < 0) return null;
  const title = stripHtml(row.slice(ts, te));
  if (!title) return null;

  // Magnet: prefer the anchor href; else scan the row; else synthesize from the title.
  const magnet = href.startsWith('magnet:')
    ? href
    : extractMagnet(row) ?? magnetFromHash('', title);

  // Size from the detDesc line ("... Size 4.7 GiB ..."). TPB uses &nbsp; between parts.
  let size: number | null = null;
  const di = row.indexOf('detDesc');
  if (di >= 0) {
    const desc = unescapeXml(row.slice(di));
    const si = desc.toLowerCase().indexOf('size');
    if (si >= 0) {
      const words = desc.slice(si).split(/\s+/).filter(Boolean);
      // words[0] is "Size"; the next two words are number + unit (e.g. "4.7" "GiB").
      size =
        parseSizeBytes(`${words[1] ?? ''} ${words[2] ?? ''}`.trim()) ??
        parseSizeBytes(words[1] ?? '');
    }
  }

  // Seeders/leechers: text content of the numeric `</font>` cells (skips color codes like
  // `#555`, which live inside the tag, not its text). TPB order: seeders, then leechers.
  const nums: number[] = [];
  let rest = row;
  for (;;) {
    const i = rest.indexOf('</font>');
    if (i < 0) break;
    const before = rest.slice(0, i);
    const gt = before.lastIndexOf('>');
    if (gt >= 0) {
      const n = parseInt(before.slice(gt + 1).trim(), 10);
      if (Number.isFinite(n)) nums.push(n);
    }
    rest = rest.slice(i + 7);
  }
  let seeders: number | null = null;
  let leechers: number | null = null;
  if (nums.length === 1) {
    seeders = nums[0];
  } else if (nums.length >= 2) {
    seeders = nums[nums.length - 2];
    leechers = nums[nums.length - 1];
  }

  const hashMatch = magnet ? /btih:([0-9a-f]{16,})/i.exec(magnet) : null;
  return {
    title,
    info_hash: hashMatch ? hashMatch[1].toLowerCase() : null,
    magnet_uri: magnet,
    size_bytes: size,
    seeders,
    leechers,
    source: 'tpb',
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

function parseTpb(html: string): UnifiedTorrent[] {
  const out: UnifiedTorrent[] = [];
  let cursor = 0;
  while (out.length < 30) {
    const rel = html.indexOf('detLink', cursor);
    if (rel < 0) break;
    const rowStart = cursor + rel;
    const next = html.indexOf('detLink', rowStart + 7);
    const row = next < 0 ? html.slice(rowStart) : html.slice(rowStart, next);
    cursor = next < 0 ? html.length : next;
    const item = mapRow(row);
    if (item) out.push(item);
  }
  return out;
}

export const tpbAdapter: SourceAdapter = {
  name: 'tpb',
  async search(query: string, signal: AbortSignal): Promise<UnifiedTorrent[]> {
    const registry = await getRegistry();
    const domains = (registry.tpb ?? ['thepiratebay.org', 'tpbs.to']).slice(0, 3);
    let lastErr: unknown = null;
    for (const domain of domains) {
      try {
        const url = `https://${domain}/s/?q=${encodeURIComponent(query)}&page=1`;
        const html = await fetchText(url, { signal });
        return parseTpb(html);
      } catch (e) {
        lastErr = e;
      }
    }
    throw lastErr instanceof Error ? lastErr : new Error('tpb: all domains failed');
  },
};
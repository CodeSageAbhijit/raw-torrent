/**
 * Nyaa RSS adapter (anime, software, general).
 *
 * Endpoint: `https://<domain>/?page=rss&q=<query>` (note: no `c=` param — `c=0` returns
 * HTTP 400, learned from live probing). `<item>` blocks carry title, link (.torrent URL),
 * nyaa:infoHash, nyaa:seeders, nyaa:leechers, nyaa:size (human string), nyaa:category, pubDate.
 */

import { SourceAdapter, UnifiedTorrent, magnetFromHash } from '../model';
import { getRegistry } from '../mirrors';
import { extractTag, fetchText, parseSizeBytes, unescapeXml } from './helpers';

function intOf(s: string | null): number | null {
  if (!s) return null;
  const n = parseInt(s.trim(), 10);
  return Number.isFinite(n) ? n : null;
}

function mapItem(block: string): UnifiedTorrent | null {
  const rawTitle = extractTag(block, 'title');
  if (!rawTitle) return null;
  const title = unescapeXml(rawTitle).trim();
  if (!title) return null;

  const hash = (extractTag(block, 'nyaa:infoHash') ?? '').trim().toLowerCase() || null;
  const link = unescapeXml((extractTag(block, 'link') ?? '').trim());
  const category = (extractTag(block, 'nyaa:category') ?? '').trim();
  const pubDate = (extractTag(block, 'pubDate') ?? '').trim();

  return {
    title,
    info_hash: hash,
    magnet_uri: magnetFromHash(hash ?? '0000000000000000000000000000000000000000', title),
    size_bytes: parseSizeBytes((extractTag(block, 'nyaa:size') ?? '').trim()),
    seeders: intOf(extractTag(block, 'nyaa:seeders')),
    leechers: intOf(extractTag(block, 'nyaa:leechers')),
    source: 'nyaa',
    category: category ? category : null,
    language: null,
    poster_image_url: null,
    file_list: null,
    publish_date: pubDate || null,
    download_url: link.startsWith('http') ? link : null,
    description: null,
    extra: {},
  };
}

export const nyaaAdapter: SourceAdapter = {
  name: 'nyaa',
  async search(query: string, signal: AbortSignal): Promise<UnifiedTorrent[]> {
    const registry = await getRegistry();
    const domains = (registry.nyaa ?? ['nyaa.si']).slice(0, 2);
    let lastErr: unknown = null;
    for (const domain of domains) {
      try {
        const url = `https://${domain}/?page=rss&q=${encodeURIComponent(query)}`;
        const xml = await fetchText(url, { signal });
        const out: UnifiedTorrent[] = [];
        let cursor = 0;
        while (out.length < 40) {
          const s = xml.indexOf('<item>', cursor);
          if (s < 0) break;
          const e = xml.indexOf('</item>', s + 6);
          const block = xml.slice(s + 6, e < 0 ? xml.length : e);
          cursor = e < 0 ? xml.length : e + 7;
          const item = mapItem(block);
          if (item) out.push(item);
        }
        return out;
      } catch (e) {
        lastErr = e;
      }
    }
    throw lastErr instanceof Error ? lastErr : new Error('nyaa: all domains failed');
  },
};
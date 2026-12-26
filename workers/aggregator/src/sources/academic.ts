/**
 * Academic Torrents public dataset/course index adapter (open ML datasets, research corpora,
 * courses).
 *
 * NOTE: the site serves `database.xml` — there is no `database.json` endpoint (it 404s),
 * so this adapter parses the XML `<item>` blocks (infohash/title/category/description/size),
 * mirroring the app's own Academic Torrents parser.
 */

import { SourceAdapter, UnifiedTorrent, magnetFromHash } from '../model';
import { extractTag, fetchText, stripHtml } from './helpers';

function mapItem(block: string): UnifiedTorrent | null {
  const hash = (extractTag(block, 'infohash') ?? '').trim().toLowerCase();
  if (!/^[0-9a-f]{40}$/.test(hash)) return null;
  const title = stripHtml(extractTag(block, 'title') ?? '');
  if (!title) return null;
  const category = (extractTag(block, 'category') ?? '').trim() || 'Dataset';
  const description = stripHtml(extractTag(block, 'description') ?? '');
  const sizeRaw = parseInt((extractTag(block, 'size') ?? '0').trim(), 10);

  return {
    title,
    info_hash: hash,
    magnet_uri: magnetFromHash(hash, title),
    size_bytes: Number.isFinite(sizeRaw) && sizeRaw > 0 ? sizeRaw : null,
    seeders: null,
    leechers: null,
    source: 'academictorrents',
    category,
    language: null,
    poster_image_url: null,
    file_list: null,
    publish_date: null,
    download_url: `https://academictorrents.com/download/${hash}.torrent`,
    description: description.slice(0, 280) || null,
    extra: {},
  };
}

export const academicAdapter: SourceAdapter = {
  name: 'academictorrents',
  async search(query: string, signal: AbortSignal): Promise<UnifiedTorrent[]> {
    // ~3,700 entries; edge-cached 1 h so repeat searches cost zero upstream requests.
    const xml = await fetchText('https://academictorrents.com/database.xml', {
      signal,
      cacheTtl: 3600,
    });
    const needle = query.trim().toLowerCase();
    const out: UnifiedTorrent[] = [];
    let cursor = 0;
    while (out.length < 40) {
      const s = xml.indexOf('<item>', cursor);
      if (s < 0) break;
      const e = xml.indexOf('</item>', s + 6);
      const block = xml.slice(s + 6, e < 0 ? xml.length : e);
      cursor = e < 0 ? xml.length : e + 7;

      const item = mapItem(block);
      if (!item) continue;
      const haystack = `${item.title} ${item.category ?? ''} ${item.description ?? ''}`.toLowerCase();
      if (!haystack.includes(needle)) continue;
      out.push(item);
    }
    return out;
  },
};
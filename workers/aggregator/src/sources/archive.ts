import { SourceAdapter, UnifiedTorrent } from '../model';

interface ArchiveDoc {
  identifier?: string;
  title?: string;
  description?: string | string[];
  mediatype?: string;
  language?: string | string[];
  item_size?: number;
  downloads?: number;
  publicdate?: string;
}

interface ArchiveResponse {
  response?: {
    docs?: ArchiveDoc[];
  };
}

function asString(value: string | string[] | undefined): string | null {
  if (!value) return null;
  return Array.isArray(value) ? value.join(', ') : value;
}

/**
 * Internet Archive public search adapter (open books, software, datasets, public-domain media).
 */
export const archiveAdapter: SourceAdapter = {
  name: 'archive',
  async search(query: string, signal: AbortSignal): Promise<UnifiedTorrent[]> {
    const q = encodeURIComponent(query);
    const url =
      `https://archive.org/advancedsearch.php?q=${q}` +
      `&fl[]=identifier&fl[]=title&fl[]=description&fl[]=mediatype` +
      `&fl[]=language&fl[]=item_size&fl[]=downloads&fl[]=publicdate` +
      `&sort[]=downloads+desc&rows=40&output=json`;

    const res = await fetch(url, {
      signal,
      headers: {
        'User-Agent': 'RawTorrent-Aggregator/0.2 (+https://apps.abhijit-kad.dev/rawtorrent)',
        Accept: 'application/json',
      },
    });
    if (!res.ok) {
      throw new Error(`archive HTTP ${res.status}`);
    }
    const json = (await res.json()) as ArchiveResponse;
    const docs = json.response?.docs ?? [];

    return docs
      .filter((d): d is ArchiveDoc & { identifier: string } => Boolean(d.identifier))
      .map((d): UnifiedTorrent => {
        const id = d.identifier;
        const title = d.title?.trim() || id;
        return {
          title,
          info_hash: null,
          magnet_uri: null,
          size_bytes: typeof d.item_size === 'number' ? d.item_size : null,
          seeders: null,
          leechers: null,
          source: 'archive',
          category: d.mediatype ?? 'archive',
          language: asString(d.language),
          poster_image_url: `https://archive.org/services/img/${encodeURIComponent(id)}`,
          file_list: null,
          publish_date: d.publicdate ?? null,
          download_url: `https://archive.org/download/${encodeURIComponent(id)}/${encodeURIComponent(id)}_archive.torrent`,
          description: asString(d.description)?.slice(0, 280) ?? null,
          extra: {
            identifier: id,
            downloads: d.downloads ?? 0,
          },
        };
      });
  },
};

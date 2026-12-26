/**
 * YTS JSON API adapter (movies).
 *
 * Endpoint: `https://<domain>/api/v2/list_movies.json?query_term=<q>&limit=20`.
 * `data.movies[]` carries title_long, year, large_cover_image, summary, genres[], and a
 * torrents[] array (url = magnet, hash, seed, peers, size as a human string). We pick the
 * highest-seeder torrent per movie.
 */

import { SourceAdapter, UnifiedTorrent, magnetFromHash } from '../model';
import { getRegistry } from '../mirrors';
import { fetchJson, parseSizeBytes } from './helpers';

function num(v: unknown): number | null {
  return typeof v === 'number' && Number.isFinite(v) ? Math.floor(v) : null;
}

function str(v: unknown): string | null {
  return typeof v === 'string' && v.trim().length > 0 ? v.trim() : null;
}

function mapMovie(m: Record<string, unknown>): UnifiedTorrent | null {
  const title = (str(m.title_long) ?? str(m.title))?.trim();
  if (!title) return null;
  const torrents = Array.isArray(m.torrents) ? m.torrents : [];
  if (torrents.length === 0) return null;

  // Pick the highest-seeder torrent for this movie.
  let best = torrents[0] as Record<string, unknown>;
  for (const t of torrents) {
    if (
      t && typeof t === 'object' &&
      (num((t as Record<string, unknown>).seed) ?? 0) > (num(best.seed) ?? 0)
    ) {
      best = t as Record<string, unknown>;
    }
  }

  const hash = str(best.hash)?.toLowerCase() ?? null;
  const magnet =
    (str(best.url)?.startsWith('magnet:') ? str(best.url) : null) ??
    (hash ? magnetFromHash(hash, title) : null);
  if (!magnet) return null;

  const genres = Array.isArray(m.genres) ? m.genres : [];
  const year = num(m.year);
  const rating = typeof m.rating === 'number' ? m.rating : null;
  const quality = str(best.quality);
  const summary = str(m.summary);

  const extra: Record<string, unknown> = {};
  if (quality) extra.quality = quality;
  if (rating !== null) extra.rating = rating;

  return {
    title,
    info_hash: hash,
    magnet_uri: magnet,
    size_bytes: parseSizeBytes(str(best.size) ?? ''),
    seeders: num(best.seed),
    leechers: num(best.peers),
    source: 'yts',
    category: genres.length > 0 ? String(genres[0]) : 'Movies',
    language: null,
    poster_image_url: str(m.large_cover_image) ?? str(m.poster_image),
    file_list: null,
    publish_date: year !== null ? String(year) : null,
    download_url: null,
    description: summary ? summary.slice(0, 280) : null,
    extra,
  };
}

export const ytsAdapter: SourceAdapter = {
  name: 'yts',
  async search(query: string, signal: AbortSignal): Promise<UnifiedTorrent[]> {
    const registry = await getRegistry();
    const domains = (registry.yts ?? ['yts.mx', 'yts.lt']).slice(0, 3);
    let lastErr: unknown = null;
    for (const domain of domains) {
      try {
        const url =
          `https://${domain}/api/v2/list_movies.json?query_term=${encodeURIComponent(query)}&limit=20`;
        const data = await fetchJson<Record<string, unknown>>(url, { signal });
        const inner = data.data as Record<string, unknown> | undefined;
        const movies = Array.isArray(inner?.movies) ? inner!.movies : [];
        const out: UnifiedTorrent[] = [];
        for (const m of movies.slice(0, 20)) {
          if (!m || typeof m !== 'object') continue;
          const item = mapMovie(m as Record<string, unknown>);
          if (item) out.push(item);
        }
        return out;
      } catch (e) {
        lastErr = e;
      }
    }
    throw lastErr instanceof Error ? lastErr : new Error('yts: all domains failed');
  },
};
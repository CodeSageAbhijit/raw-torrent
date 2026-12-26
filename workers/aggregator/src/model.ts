export interface UnifiedTorrent {
  title: string;
  info_hash: string | null;
  magnet_uri: string | null;
  size_bytes: number | null;
  seeders: number | null;
  leechers: number | null;
  source: string;
  category: string | null;
  language: string | null;
  poster_image_url: string | null;
  file_list: string[] | null;
  publish_date: string | null;
  download_url: string | null;
  description: string | null;
  extra: Record<string, unknown>;
}

export interface FilterOptions {
  minSeeders: number;
  language: string | null;
  limit: number | null;
  /** Provider filter: keep only items whose `source` matches (case-insensitive). */
  source: string | null;
}

export interface AggregatedSearch {
  items: UnifiedTorrent[];
  errors: Array<{ source: string; error: string }>;
  sources_queried: number;
  sources_with_results: number;
}

export interface SourceAdapter {
  name: string;
  search(query: string, signal: AbortSignal): Promise<UnifiedTorrent[]>;
}

export function dedupKey(item: UnifiedTorrent): string {
  if (item.info_hash && item.info_hash.length > 0) {
    return item.info_hash.toLowerCase();
  }
  return `title:${item.title.toLowerCase()}|${item.source}`;
}

export function magnetFromHash(hash: string, name: string): string {
  const clean = hash.toLowerCase();
  const dn = encodeURIComponent(name);
  return (
    `magnet:?xt=urn:btih:${clean}&dn=${dn}` +
    `&tr=udp%3A%2F%2Ftracker.opentrackr.org%3A1337%2Fannounce` +
    `&tr=udp%3A%2F%2Fopen.stealth.si%3A80%2Fannounce` +
    `&tr=udp%3A%2F%2Ftracker-udp.gbitt.info%3A80%2Fannounce` +
    `&tr=udp%3A%2F%2Ftracker.dler.org%3A6969%2Fannounce`
  );
}

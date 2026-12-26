import { FilterOptions, UnifiedTorrent, dedupKey } from './model';

const HINDI_TAGS = [
  'hindi',
  'bollywood',
  'south hindi',
  'hindi dubbed',
  'hindiplex',
  'hindi org',
  'hindi 1080p',
  'hindi 720p',
];

export function looksHindi(title: string): boolean {
  const t = title.toLowerCase();
  return HINDI_TAGS.some((tag) => t.includes(tag));
}

function languageOk(item: UnifiedTorrent, wantRaw: string): boolean {
  const want = wantRaw.toLowerCase();
  const itemLang = item.language?.toLowerCase() ?? null;
  if (want === 'hindi') {
    return Boolean(itemLang && (itemLang.includes('hindi') || itemLang.includes('multi'))) || looksHindi(item.title);
  }
  if (want === 'multi') {
    return Boolean(itemLang && itemLang.includes('multi')) || looksHindi(item.title);
  }
  return itemLang ? itemLang.includes(want) : true;
}

export function applyPipeline(items: UnifiedTorrent[], opts: FilterOptions): UnifiedTorrent[] {
  const wantSource = opts.source?.toLowerCase() ?? null;
  const kept = items.filter((item) => {
    const hasLink = Boolean(item.magnet_uri?.trim() || item.download_url?.trim());
    if (!hasLink) return false;
    if (item.seeders !== null && item.seeders < opts.minSeeders) return false;
    if (opts.language && !languageOk(item, opts.language)) return false;
    if (wantSource && item.source.toLowerCase() !== wantSource) return false;
    return true;
  });

  const best = new Map<string, UnifiedTorrent>();
  for (const item of kept) {
    const key = dedupKey(item);
    const existing = best.get(key);
    if (!existing || (item.seeders ?? 0) > (existing.seeders ?? 0)) {
      best.set(key, item);
    }
  }

  const sorted = Array.from(best.values()).sort(
    (a, b) => (b.seeders ?? 0) - (a.seeders ?? 0),
  );

  if (opts.limit !== null && opts.limit >= 0) {
    return sorted.slice(0, opts.limit);
  }
  return sorted;
}

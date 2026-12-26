/**
 * Knaben v2 API adapter — the primary metadata-rich source.
 *
 * Endpoint: `https://<domain>/v2/search?q=<query>` (JSON `hits` array with title, hash,
 * magnetUrl, bytes, liveSeeders/seeders, livePeers/peers, category, tracker, date, lastSeen,
 * grabs, description, link). Knaben's `tracker`, `lastSeen`, `grabs`, and `cachedOrigin` map
 * into `extra` per the RawTorrent spec.
 */

import { SourceAdapter, UnifiedTorrent, magnetFromHash } from '../model';
import { getRegistry } from '../mirrors';
import { fetchJson, stripHtml } from './helpers';

function num(v: unknown): number | null {
  return typeof v === 'number' && Number.isFinite(v) ? Math.floor(v) : null;
}

function str(v: unknown): string | null {
  return typeof v === 'string' && v.trim().length > 0 ? v.trim() : null;
}

function mapHit(h: Record<string, unknown>): UnifiedTorrent | null {
  const title = str(h.title);
  if (!title) return null;
  const hash = str(h.hash)?.toLowerCase() ?? null;
  const magnet = str(h.magnetUrl) ?? (hash ? magnetFromHash(hash, title) : null);
  if (!magnet) return null;

  const extra: Record<string, unknown> = {};
  const tracker = str(h.tracker);
  if (tracker) extra.tracker = tracker;
  const lastSeen = str(h.lastSeen);
  if (lastSeen) extra.lastSeen = lastSeen;
  const grabs = num(h.grabs);
  if (grabs !== null) extra.grabs = grabs;
  const cachedOrigin = str(h.cachedOrigin);
  if (cachedOrigin) extra.cachedOrigin = cachedOrigin;

  const description = str(h.description);
  return {
    title,
    info_hash: hash,
    magnet_uri: magnet,
    size_bytes: num(h.bytes),
    // Prefer live figures when Knaben reports them.
    seeders: num(h.liveSeeders) ?? num(h.seeders),
    leechers: num(h.livePeers) ?? num(h.peers),
    source: 'knaben',
    category: str(h.category),
    language: null,
    poster_image_url: null,
    file_list: null,
    publish_date: str(h.date) ?? lastSeen,
    download_url: str(h.link),
    description: description ? stripHtml(description).slice(0, 280) || null : null,
    extra,
  };
}

export const knabenAdapter: SourceAdapter = {
  name: 'knaben',
  async search(query: string, signal: AbortSignal): Promise<UnifiedTorrent[]> {
    const registry = await getRegistry();
    const domains = (registry.knaben ?? ['api.knaben.org']).slice(0, 2);
    let lastErr: unknown = null;
    for (const domain of domains) {
      try {
        const url = `https://${domain}/v2/search?q=${encodeURIComponent(query)}`;
        const data = await fetchJson<Record<string, unknown>>(url, { signal });
        const hits = Array.isArray(data.hits) ? data.hits : [];
        const out: UnifiedTorrent[] = [];
        for (const h of hits.slice(0, 40)) {
          if (!h || typeof h !== 'object') continue;
          const item = mapHit(h as Record<string, unknown>);
          if (item) out.push(item);
        }
        return out;
      } catch (e) {
        lastErr = e;
      }
    }
    throw lastErr instanceof Error ? lastErr : new Error('knaben: all domains failed');
  },
};
/**
 * DODI Repacks adapter (WordPress site — game repacks). Same shape as FitGirl; magnet URIs
 * are extracted from post bodies via the shared WP mapper. DODI redirects between domains
 * over time — the mirror registry keeps the current one.
 */

import { SourceAdapter, UnifiedTorrent } from '../model';
import { getRegistry } from '../mirrors';
import { fetchWpPosts, mapWpPost } from './helpers';

export const dodiAdapter: SourceAdapter = {
  name: 'dodi',
  async search(query: string, signal: AbortSignal): Promise<UnifiedTorrent[]> {
    const registry = await getRegistry();
    const domains = (registry.dodi ?? ['dodi-repacks.download']).slice(0, 2);
    let lastErr: unknown = null;
    for (const domain of domains) {
      try {
        const posts = await fetchWpPosts(domain, query, signal);
        const out: UnifiedTorrent[] = [];
        for (const p of posts) {
          const item = mapWpPost(p, 'dodi', 'Games');
          if (item) out.push(item);
        }
        return out;
      } catch (e) {
        lastErr = e;
      }
    }
    throw lastErr instanceof Error ? lastErr : new Error('dodi: all domains failed');
  },
};
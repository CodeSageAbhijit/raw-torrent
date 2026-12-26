/**
 * FitGirl Repacks adapter (WordPress site — game repacks). Magnet URIs are extracted from
 * post bodies via the shared WP mapper. FitGirl reports no peer counts (seeders stay null).
 */

import { SourceAdapter, UnifiedTorrent } from '../model';
import { getRegistry } from '../mirrors';
import { fetchWpPosts, mapWpPost } from './helpers';

export const fitgirlAdapter: SourceAdapter = {
  name: 'fitgirl',
  async search(query: string, signal: AbortSignal): Promise<UnifiedTorrent[]> {
    const registry = await getRegistry();
    const domains = (registry.fitgirl ?? ['fitgirl-repacks.site']).slice(0, 2);
    let lastErr: unknown = null;
    for (const domain of domains) {
      try {
        const posts = await fetchWpPosts(domain, query, signal);
        const out: UnifiedTorrent[] = [];
        for (const p of posts) {
          const item = mapWpPost(p, 'fitgirl', 'Games');
          if (item) out.push(item);
        }
        return out;
      } catch (e) {
        lastErr = e;
      }
    }
    throw lastErr instanceof Error ? lastErr : new Error('fitgirl: all domains failed');
  },
};
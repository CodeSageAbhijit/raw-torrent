import { AggregatedSearch, FilterOptions, SourceAdapter, UnifiedTorrent } from '../model';
import { applyPipeline } from '../pipeline';
import { academicAdapter } from './academic';
import { archiveAdapter } from './archive';
import { dodiAdapter } from './dodi';
import { fitgirlAdapter } from './fitgirl';
import { knabenAdapter } from './knaben';
import { nyaaAdapter } from './nyaa';
import { tamilmvAdapter } from './tamilmv';
import { tpbAdapter } from './tpb';
import { x1337Adapter } from './x1337';
import { ytsAdapter } from './yts';

/**
 * Pluggable source registry. Order is irrelevant (all adapters run in parallel via
 * Promise.allSettled); Knaben is the metadata-rich primary, the rest broaden coverage.
 */
export const SOURCE_ADAPTERS: SourceAdapter[] = [
  knabenAdapter,
  ytsAdapter,
  nyaaAdapter,
  tpbAdapter,
  fitgirlAdapter,
  dodiAdapter,
  x1337Adapter,
  tamilmvAdapter,
  academicAdapter,
  archiveAdapter,
];

const PER_SOURCE_TIMEOUT_MS = 6000;

export async function fanOutSearch(
  query: string,
  opts: FilterOptions,
  adapters: SourceAdapter[] = SOURCE_ADAPTERS,
): Promise<AggregatedSearch> {
  const settled = await Promise.allSettled(
    adapters.map(async (adapter) => {
      const items = await adapter.search(query, AbortSignal.timeout(PER_SOURCE_TIMEOUT_MS));
      return { name: adapter.name, items };
    }),
  );

  const raw: UnifiedTorrent[] = [];
  const errors: Array<{ source: string; error: string }> = [];
  let sourcesWithResults = 0;

  for (let i = 0; i < settled.length; i++) {
    const result = settled[i];
    if (result.status === 'fulfilled') {
      if (result.value.items.length > 0) sourcesWithResults += 1;
      raw.push(...result.value.items);
    } else {
      const msg = result.reason instanceof Error ? result.reason.message : String(result.reason);
      errors.push({ source: adapters[i].name, error: msg });
    }
  }

  return {
    items: applyPipeline(raw, opts),
    errors,
    sources_queried: adapters.length,
    sources_with_results: sourcesWithResults,
  };
}
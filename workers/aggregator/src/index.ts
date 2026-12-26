import { AggregatedSearch, FilterOptions } from './model';
import { configureManifestUrl } from './mirrors';
import { fanOutSearch } from './sources';

export interface Env {
  RAWTORRENT_MIRROR_MANIFEST_URL?: string;
}

const FRESH_TTL_SEC = 30 * 60; // 30 minutes fresh
const STALE_TTL_SEC = 2 * 60 * 60; // serve stale up to 2 hours while refreshing

const CORS_HEADERS: Record<string, string> = {
  'Access-Control-Allow-Origin': '*',
  'Access-Control-Allow-Methods': 'GET, OPTIONS',
  'Access-Control-Allow-Headers': 'Content-Type',
};

function jsonResponse(body: unknown, status = 200, extraHeaders: Record<string, string> = {}): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: {
      'Content-Type': 'application/json; charset=utf-8',
      ...CORS_HEADERS,
      ...extraHeaders,
    },
  });
}

function buildPayload(search: AggregatedSearch, cached: boolean, stale: boolean) {
  return {
    status: 'ok',
    cached,
    stale,
    count: search.items.length,
    sources_queried: search.sources_queried,
    sources_with_results: search.sources_with_results,
    source_errors: search.errors,
    data: search.items,
  };
}

function parseOpts(url: URL): { query: string; opts: FilterOptions } {
  const query = (url.searchParams.get('query') ?? url.searchParams.get('q') ?? '').trim();
  const minRaw = Number(url.searchParams.get('min_seeders'));
  const limitRaw = Number(url.searchParams.get('limit'));
  const languageRaw = url.searchParams.get('language')?.trim() || null;
  const sourceRaw = url.searchParams.get('source')?.trim() || null;

  return {
    query,
    opts: {
      // Default 10: aggressive enough to drop stalled/low-peer torrents.
      minSeeders: Number.isFinite(minRaw) && minRaw >= 0 ? Math.floor(minRaw) : 10,
      language: languageRaw,
      limit: Number.isFinite(limitRaw) && limitRaw > 0 ? Math.min(Math.floor(limitRaw), 250) : 100,
      source: sourceRaw,
    },
  };
}

async function handleSearch(request: Request, ctx: ExecutionContext): Promise<Response> {
  const url = new URL(request.url);
  const { query, opts } = parseOpts(url);
  if (!query) {
    return jsonResponse({ status: 'error', message: 'missing `query`' }, 400);
  }

  const cache = caches.default;
  const cacheUrl = new URL(url.origin + '/__cache/search');
  cacheUrl.searchParams.set('q', query.toLowerCase());
  cacheUrl.searchParams.set('min', String(opts.minSeeders));
  cacheUrl.searchParams.set('lang', opts.language ?? '');
  cacheUrl.searchParams.set('limit', String(opts.limit ?? 0));
  cacheUrl.searchParams.set('src', opts.source ?? '');
  const cacheKey = new Request(cacheUrl.toString(), { method: 'GET' });

  const cachedResp = await cache.match(cacheKey);
  if (cachedResp) {
    const cachedAt = Number(cachedResp.headers.get('X-RT-Cached-At') ?? '0');
    const ageSec = (Date.now() - cachedAt) / 1000;
    const isStale = ageSec >= FRESH_TTL_SEC;

    if (isStale) {
      ctx.waitUntil(
        fanOutSearch(query, opts).then(async (fresh) => {
          const resp = jsonResponse(buildPayload(fresh, true, false), 200, {
            'Cache-Control': `public, max-age=${STALE_TTL_SEC}`,
            'X-RT-Cached-At': String(Date.now()),
          });
          await cache.put(cacheKey, resp);
        }),
      );
    }

    const payload = (await cachedResp.json()) as Record<string, unknown>;
    return jsonResponse({ ...payload, cached: true, stale: isStale }, 200, {
      'X-Cache': isStale ? 'STALE' : 'HIT',
    });
  }

  const result = await fanOutSearch(query, opts);
  console.log(
    JSON.stringify({
      event: 'search',
      query,
      count: result.items.length,
      sources_queried: result.sources_queried,
      sources_with_results: result.sources_with_results,
      errors: result.errors.length,
    }),
  );

  const toCache = jsonResponse(buildPayload(result, true, false), 200, {
    'Cache-Control': `public, max-age=${STALE_TTL_SEC}`,
    'X-RT-Cached-At': String(Date.now()),
  });
  ctx.waitUntil(cache.put(cacheKey, toCache));

  return jsonResponse(buildPayload(result, false, false), 200, {
    'X-Cache': 'MISS',
  });
}

export default {
  async fetch(request: Request, env: Env, ctx: ExecutionContext): Promise<Response> {
    // Wire the configured manifest URL into the mirror registry (domain-churn resilience:
    // remote manifest overrides compiled-in defaults, edge-cached 24 h).
    configureManifestUrl(env.RAWTORRENT_MIRROR_MANIFEST_URL);

    if (request.method === 'OPTIONS') {
      return new Response(null, { status: 204, headers: CORS_HEADERS });
    }

    const url = new URL(request.url);
    if (url.pathname === '/healthz') {
      return jsonResponse({ status: 'ok', runtime: 'cloudflare-workers' });
    }
    if (url.pathname === '/api/v1/all/search' && request.method === 'GET') {
      return handleSearch(request, ctx);
    }
    if (url.pathname === '/debug/fetch' && request.method === 'GET') {
      const target = url.searchParams.get('url');
      if (!target) {
        return jsonResponse({ status: 'error', message: 'missing `url`' }, 400);
      }
      const ua =
        url.searchParams.get('ua') ??
        'RawTorrent-Aggregator/0.2 (+https://apps.abhijit-kad.dev/rawtorrent)';
      const maxRaw = Number(url.searchParams.get('max'));
      const max = Number.isFinite(maxRaw) && maxRaw > 0 ? Math.min(maxRaw, 200000) : 6000;
      try {
        const res = await fetch(target, {
          headers: { 'User-Agent': ua },
          signal: AbortSignal.timeout(8000),
        });
        const body = await res.text();
        return jsonResponse({
          status: 'ok',
          url: target,
          http_status: res.status,
          length: body.length,
          head: body.slice(0, max),
        });
      } catch (e) {
        return jsonResponse({ status: 'error', message: String(e) }, 502);
      }
    }
    return jsonResponse({ status: 'error', message: 'not found' }, 404);
  },
} satisfies ExportedHandler<Env>;

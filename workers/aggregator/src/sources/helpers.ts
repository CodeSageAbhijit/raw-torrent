/**
 * Shared helpers for source adapters: polite fetch wrapper, XML/HTML text utilities,
 * human-size parsing, magnet extraction, and the WordPress post mapper (FitGirl/Dodi).
 *
 * Everything here is allocation-lean — the Workers free tier caps CPU at ~10 ms per
 * invocation, and eight adapters parse in the same request.
 */

import { UnifiedTorrent, magnetFromHash } from '../model';

export const USER_AGENT =
  'RawTorrent-Aggregator/0.2 (+https://apps.abhijit-kad.dev/rawtorrent)';

export interface FetchOpts {
  signal?: AbortSignal;
  /** Cloudflare edge cache TTL in seconds (omit for uncached, fresh fetches). */
  cacheTtl?: number;
}

export async function fetchText(url: string, opts: FetchOpts = {}): Promise<string> {
  const init: RequestInit = {
    signal: opts.signal,
    headers: { 'User-Agent': USER_AGENT },
  };
  if (opts.cacheTtl !== undefined) {
    (init as RequestInit & { cf?: unknown }).cf = {
      cacheTtl: opts.cacheTtl,
      cacheEverything: true,
    };
  }
  const res = await fetch(url, init);
  if (!res.ok) throw new Error(`HTTP ${res.status} for ${url}`);
  return res.text();
}

export async function fetchJson<T = unknown>(
  url: string,
  opts: FetchOpts = {},
): Promise<T> {
  const text = await fetchText(url, opts);
  try {
    return JSON.parse(text) as T;
  } catch {
    throw new Error(`JSON parse failed for ${url}`);
  }
}

export function unescapeXml(s: string): string {
  return s
    .replace(/&amp;/g, '&')
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&quot;/g, '"')
    .replace(/&#39;/g, "'")
    .replace(/&apos;/g, "'")
    .replace(/&nbsp;/g, ' ');
}

export function stripHtml(s: string): string {
  return unescapeXml(s.replace(/<[^>]+>/g, ' ')).replace(/\s+/g, ' ').trim();
}

/** Extract the inner text of the first `<tag>...</tag>` (handles CDATA). */
export function extractTag(block: string, tag: string): string | null {
  const open = `<${tag}>`;
  const close = `</${tag}>`;
  const i = block.indexOf(open);
  if (i < 0) return null;
  const start = i + open.length;
  const end = block.indexOf(close, start);
  if (end < 0) return null;
  let inner = block.slice(start, end).trim();
  if (inner.startsWith('<![CDATA[')) {
    inner = inner.slice(9);
    if (inner.endsWith(']]>')) inner = inner.slice(0, -3);
  }
  return inner;
}

/** Parse human sizes like "624.0 MiB", "1.5 GB", "700 MiB" into bytes. */
export function parseSizeBytes(s: string): number | null {
  const m = /^\s*([\d.,]+)\s*([a-zA-Z]*)/.exec(s);
  if (!m) return null;
  const num = parseFloat(m[1].replace(/,/g, ''));
  if (!Number.isFinite(num)) return null;
  const mult: Record<string, number> = {
    '': 1,
    b: 1,
    kib: 1024,
    kb: 1024,
    k: 1024,
    mib: 1024 ** 2,
    mb: 1024 ** 2,
    m: 1024 ** 2,
    gib: 1024 ** 3,
    gb: 1024 ** 3,
    g: 1024 ** 3,
    tib: 1024 ** 4,
    tb: 1024 ** 4,
    t: 1024 ** 4,
  };
  const unit = m[2].toLowerCase();
  if (!(unit in mult)) return null;
  return Math.round(num * mult[unit]);
}

/** Extract the first magnet URI from an HTML blob (FitGirl/Dodi post bodies embed them). */
export function extractMagnet(html: string): string | null {
  const idx = html.toLowerCase().indexOf('magnet:?xt=urn:btih:');
  if (idx < 0) return null;
  const rest = html.slice(idx);
  const end = rest.search(/["'<\s]/);
  const magnet = (end < 0 ? rest : rest.slice(0, end)).trim();
  return magnet.length > 30 ? magnet : null;
}

// ---------- WordPress helpers (FitGirl / Dodi) ----------

/** Fetch WordPress REST posts for a query. Both sites run WordPress with REST exposed. */
export async function fetchWpPosts(
  domain: string,
  query: string,
  signal?: AbortSignal,
): Promise<Array<Record<string, unknown>>> {
  const url =
    `https://${domain}/wp-json/wp/v2/posts?search=${encodeURIComponent(query)}` +
    '&per_page=15&_fields=title,link,date,excerpt,content';
  const data = await fetchJson(url, { signal });
  return Array.isArray(data) ? (data as Array<Record<string, unknown>>) : [];
}

function rendered(value: unknown): string | null {
  if (value && typeof value === 'object') {
    const r = (value as Record<string, unknown>).rendered;
    if (typeof r === 'string') return r;
  }
  return typeof value === 'string' ? value : null;
}

/**
 * Map a WordPress REST post to a UnifiedTorrent. Shared by FitGirl and Dodi.
 * WP sources expose no peer counts, so seeders/leechers stay null (the pipeline keeps
 * them — absence of data ≠ dead swarm).
 */
export function mapWpPost(
  post: Record<string, unknown>,
  source: string,
  category = 'Games',
): UnifiedTorrent | null {
  const rawTitle = rendered(post.title);
  if (!rawTitle) return null;
  const title = stripHtml(rawTitle);
  if (!title) return null;

  const link = typeof post.link === 'string' ? post.link : null;
  const date = typeof post.date === 'string' ? post.date : null;
  const excerptRaw = rendered(post.excerpt);
  const contentRaw = rendered(post.content) ?? '';
  const description = excerptRaw ? stripHtml(excerptRaw) : stripHtml(contentRaw).slice(0, 280);

  // Magnet: from the post body if present; else a title-based magnet so the result stays
  // actionable (download_url carries the post link as fallback).
  const magnet =
    extractMagnet(contentRaw) ?? magnetFromHash('', title);
  const hashMatch = magnet ? /btih:([0-9a-f]{16,})/i.exec(magnet) : null;

  return {
    title,
    info_hash: hashMatch ? hashMatch[1].toLowerCase() : null,
    magnet_uri: magnet,
    size_bytes: null,
    seeders: null,
    leechers: null,
    source,
    category,
    language: null,
    poster_image_url: null,
    file_list: null,
    publish_date: date,
    download_url: link,
    description: description || null,
    extra: {},
  };
}
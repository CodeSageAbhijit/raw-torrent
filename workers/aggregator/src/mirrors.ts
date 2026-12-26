/**
 * Mirror registry: current domains per torrent site.
 *
 * Compiled-in defaults are always available. A remote JSON manifest (served free from
 * rawtorrent.abhijeet-kad.dev/mirrors.json, edge-cached 24 h via Cloudflare) overrides and
 * prepends domains, so site TLD churn is a config change — not a worker redeploy.
 *
 * Manifest shape (flat or wrapped in "sites"):
 *   { "yts": ["yts.mx", "yts.lt"], ... }  or  { "sites": { "yts": [...] } }
 */

export const DEFAULT_DOMAINS: Record<string, readonly string[]> = {
  knaben: ['api.knaben.org'],
  yts: ['yts.mx', 'yts.lt', 'yts.yt'],
  nyaa: ['nyaa.si'],
  tpb: ['thepiratebay.org', 'tpbs.to', 'piratebay.online'],
  fitgirl: ['fitgirl-repacks.site', 'fitgirl-repacks.xyz'],
  dodi: ['dodi-repacks.download', 'dodi-repacks.site'],
  '1337x': ['1337x.to', '1337x.is', '1337x.st', '1337x.gov'],
  tamilmv: ['tamilmv.run', 'tamilmv.co', 'tamilmv.website', 'tamilmv.style'],
};

export const DEFAULT_MANIFEST_URL =
  'https://rawtorrent.abhijeet-kad.dev/mirrors.json';

let manifestUrl = DEFAULT_MANIFEST_URL;
let registryPromise: Promise<Record<string, string[]>> | null = null;

/** Called from the fetch handler with the worker's env var (idempotent, cheap). */
export function configureManifestUrl(url?: string): void {
  const next = url?.trim();
  if (next && next !== manifestUrl) {
    manifestUrl = next;
    registryPromise = null; // re-fetch with the new URL
  }
}

function defaultsOnly(): Record<string, string[]> {
  const out: Record<string, string[]> = {};
  for (const [site, domains] of Object.entries(DEFAULT_DOMAINS)) {
    out[site] = [...domains];
  }
  return out;
}

/** Merge a remote manifest over the compiled-in defaults (remote domains win, order kept). */
function mergeManifest(value: unknown): Record<string, string[]> {
  const out = defaultsOnly();
  const obj = value && typeof value === 'object' ? (value as Record<string, unknown>) : {};
  const sites =
    obj.sites && typeof obj.sites === 'object'
      ? (obj.sites as Record<string, unknown>)
      : obj;
  for (const [site, domains] of Object.entries(sites)) {
    if (!Array.isArray(domains)) continue;
    const list = domains
      .filter((d): d is string => typeof d === 'string' && d.trim().length > 0)
      .map((d) => d.trim());
    if (list.length === 0) continue;
    const existing = out[site] ?? [];
    const merged = [...list];
    for (const d of existing) {
      if (!merged.some((m) => m.toLowerCase() === d.toLowerCase())) merged.push(d);
    }
    out[site] = merged;
  }
  return out;
}

/**
 * Resolve the site → domains map. Memoized per isolate; the manifest fetch is edge-cached
 * (cacheTtl 24 h) so repeated invocations cost zero upstream requests. Any failure falls
 * back to compiled-in defaults — search never breaks on a stale/unreachable manifest.
 */
export async function getRegistry(): Promise<Record<string, string[]>> {
  if (registryPromise) return registryPromise;
  registryPromise = (async () => {
    try {
      const res = await fetch(manifestUrl, {
        cf: { cacheTtl: 86400, cacheEverything: true },
      } as RequestInit);
      if (!res.ok) return defaultsOnly();
      const value = (await res.json()) as unknown;
      return mergeManifest(value);
    } catch {
      return defaultsOnly();
    }
  })();
  return registryPromise;
}
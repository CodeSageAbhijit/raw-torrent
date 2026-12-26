//! Mirror registry: keeps current domains per torrent site so domain churn (TPB-style TLD swaps)
//! is a config change, not an app release.
//!
//! Resolution order per site:
//! 1. Remote JSON manifest (fetched from [`MirrorRegistry::manifest_url`], cached 24 h) — remote
//!    domains are prepended, so you can push fixes instantly without rebuilding the app.
//! 2. Compiled-in defaults below.
//!
//! Manifest shape (flat or wrapped in `"sites"`):
//! ```json
//! { "tpb": ["thepiratebay.org", "tpbs.to"], "yts": ["yts.mx", "yts.lt"] }
//! ```

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use reqwest::Client;

const MANIFEST_TTL: Duration = Duration::from_secs(24 * 3600);

/// Default hosted manifest location. Override with `RAWTORRENT_MIRROR_MANIFEST_URL` (e.g. your
/// Vercel website deploy: `https://<your-app>.vercel.app/mirrors.json`).
pub fn manifest_url() -> String {
    std::env::var("RAWTORRENT_MIRROR_MANIFEST_URL").unwrap_or_else(|_| {
        "https://rawtorrent.abhijeet-kad.dev/mirrors.json".to_string()
    })
}

/// Compiled-in fallback domains, in preference order. First entry is used unless the remote
/// manifest or a runtime health check says otherwise.
pub fn default_domains(site: &str) -> &'static [&'static str] {
    match site {
        "knaben" => &["api.knaben.org"],
        "yts" => &["yts.mx", "yts.lt", "yts.yt"],
        "nyaa" => &["nyaa.si"],
        "tpb" => &["thepiratebay.org", "tpbs.to", "piratebay.online"],
        "fitgirl" => &["fitgirl-repacks.site", "fitgirl-repacks.xyz"],
        "dodi" => &["dodi-repacks.download", "dodi-repacks.site"],
        "1337x" => &["1337x.to", "1337x.is", "1337x.st", "1337x.gov"],
        "tamilmv" => &["tamilmv.run", "tamilmv.co", "tamilmv.website", "tamilmv.style"],
        _ => &[],
    }
}

pub const ALL_SITES: [&str; 8] = [
    "knaben", "yts", "nyaa", "tpb", "fitgirl", "dodi", "1337x", "tamilmv",
];

#[derive(Debug, Default)]
pub struct MirrorRegistry {
    sites: HashMap<String, Vec<String>>,
    fetched_at: Option<Instant>,
}

impl MirrorRegistry {
    /// Domains for a site, remote-manifest first then compiled-in defaults.
    pub fn domains(&self, site: &str) -> Vec<String> {
        let mut out = self.sites.get(site).cloned().unwrap_or_default();
        for d in default_domains(site) {
            if !out.iter().any(|x| x.eq_ignore_ascii_case(d)) {
                out.push((*d).to_string());
            }
        }
        out
    }

    /// Best current domain for a site (first healthy candidate).
    pub fn domain(&self, site: &str) -> Option<String> {
        self.domains(site).into_iter().next()
    }

    /// Merge a remote manifest JSON object into the registry (remote entries win, order kept).
    pub fn merge_manifest(&mut self, value: &serde_json::Value) {
        let obj = match value {
            serde_json::Value::Object(o) => o,
            _ => return,
        };
        // Accept both flat {site: [...]} and wrapped {"sites": {site: [...]}} shapes.
        let sites = obj.get("sites").unwrap_or(value);
        if let Some(map) = sites.as_object() {
            for (site, domains) in map {
                if let Some(arr) = domains.as_array() {
                    let list: Vec<String> = arr
                        .iter()
                        .filter_map(|v| v.as_str().map(|s| s.to_string()))
                        .collect();
                    if !list.is_empty() {
                        self.sites.insert(site.clone(), list);
                    }
                }
            }
        }
        self.fetched_at = Some(Instant::now());
    }

    /// Whether a cached remote manifest is still fresh.
    pub fn manifest_fresh(&self) -> bool {
        self.fetched_at
            .map(|t| t.elapsed() < MANIFEST_TTL)
            .unwrap_or(false)
    }

    /// Fetch and merge the remote manifest. Failures are non-fatal — compiled-in defaults remain.
    pub async fn refresh_remote(&mut self, client: &Client) -> Result<(), String> {
        let value = fetch_manifest(client).await?;
        self.merge_manifest(&value);
        Ok(())
    }
}

static REGISTRY: OnceLock<Mutex<MirrorRegistry>> = OnceLock::new();

fn global_registry() -> &'static Mutex<MirrorRegistry> {
    REGISTRY.get_or_init(|| Mutex::new(MirrorRegistry::default()))
}

/// Fetch the remote manifest JSON. Non-fatal on any failure (callers fall back to defaults).
async fn fetch_manifest(client: &Client) -> Result<serde_json::Value, String> {
    let url = manifest_url();
    let res = client
        .get(&url)
        .timeout(Duration::from_secs(5))
        .send()
        .await
        .map_err(|e| format!("manifest fetch failed: {e}"))?;
    if !res.status().is_success() {
        return Err(format!("manifest HTTP {}", res.status()));
    }
    res.json()
        .await
        .map_err(|e| format!("manifest parse failed: {e}"))
}

/// Process-wide registry accessor. Returns the current view **immediately** (compiled-in defaults
/// are always present) and refreshes the remote manifest in a **background task** so the first
/// search never waits on a network round-trip. This was the biggest latency source: a blocking
/// manifest fetch added up to ~10 s before any source query even started.
///
/// NOTE: `std::sync::MutexGuard` is `!Send`; guards are scoped so none is held across an `.await`
/// (which would break axum's `Handler` bound).
pub async fn registry(client: &Client) -> MirrorRegistry {
    let snapshot = registry_snapshot();
    if !snapshot.manifest_fresh() {
        let client = client.clone();
        tokio::spawn(async move {
            if let Ok(value) = fetch_manifest(&client).await {
                if let Ok(mut g) = global_registry().lock() {
                    g.merge_manifest(&value);
                }
            }
        });
    }
    snapshot
}

/// Synchronous accessor for already-loaded state (no network).
pub fn registry_snapshot() -> MirrorRegistry {
    let guard = global_registry().lock().unwrap_or_else(|e| e.into_inner());
    MirrorRegistry {
        sites: guard.sites.clone(),
        fetched_at: guard.fetched_at,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_always_available() {
        let r = MirrorRegistry::default();
        assert_eq!(r.domain("yts").unwrap(), "yts.mx");
        assert!(r.domains("tpb").len() >= 2);
    }

    #[test]
    fn remote_manifest_overrides_and_merges() {
        let mut r = MirrorRegistry::default();
        r.merge_manifest(&serde_json::json!({
            "sites": {
                "yts": ["yts.newtld.com"],
                "tpb": ["tpb.fresh.example"]
            }
        }));
        assert_eq!(r.domain("yts").unwrap(), "yts.newtld.com");
        // Defaults still appended after remote entries.
        assert_eq!(r.domains("yts")[1], "yts.mx");
        assert_eq!(r.domain("tpb").unwrap(), "tpb.fresh.example");
    }
}
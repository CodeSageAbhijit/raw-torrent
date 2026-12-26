//! In-process aggregation client — the free-tier primary path.
//!
//! [`search`] fans out to every source adapter in parallel, merges into the unified model, and
//! applies the [`pipeline`] filters. Callable directly from rust_core / GPUI / Flutter-via-FFI
//! with zero hosted servers. [`search_via_service`] is the alternative: call a deployed
//! [`server`](crate::server) over HTTP instead of doing the work locally.

use crate::model::UnifiedTorrent;
use crate::pipeline::{self, FilterOptions};
use crate::sources::{self, dodi, fitgirl, knaben, nyaa, tamilmv, tpb, x1337, yts};
use reqwest::Client;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// In-process result cache TTL. Repeat/typo-ed searches hit this instead of re-querying all
/// six sources, so the common case returns in milliseconds.
const CLIENT_CACHE_TTL: Duration = Duration::from_secs(15 * 60);
const CLIENT_CACHE_MAX: usize = 256;

fn cache() -> &'static Mutex<HashMap<String, (Instant, AggregatedSearch)>> {
    static CACHE: OnceLock<Mutex<HashMap<String, (Instant, AggregatedSearch)>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn cache_key(query: &str, opts: &FilterOptions) -> String {
    format!(
        "{}|{}|{}|{}",
        query.trim().to_lowercase(),
        opts.min_seeders,
        opts.language.as_deref().unwrap_or(""),
        opts.limit.unwrap_or(0)
    )
}

/// Result of a fan-out search: the filtered unified items plus a per-source error log so the UI
/// can show "3 of 6 sources responded" instead of failing the whole search on one bad source.
#[derive(Clone, Debug, Default)]
pub struct AggregatedSearch {
    pub items: Vec<UnifiedTorrent>,
    /// `(source_name, error_message)` for adapters that failed.
    pub errors: Vec<(String, String)>,
    /// Number of sources queried.
    pub sources_queried: usize,
    /// Number of sources that returned at least one result.
    pub sources_with_results: usize,
}

/// Run a multi-source search in-process. `opts` controls the seeders threshold, language, and
/// result cap. Individual source failures are captured in [`AggregatedSearch::errors`] and do
/// not abort the search.
pub async fn search(client: &Client, query: &str, opts: &FilterOptions) -> AggregatedSearch {
    // Fast path: serve from the in-process cache when fresh (repeat searches are instant).
    let key = cache_key(query, opts);
    if let Ok(g) = cache().lock() {
        if let Some((ts, cached)) = g.get(&key) {
            if ts.elapsed() < CLIENT_CACHE_TTL {
                return cached.clone();
            }
        }
    }

    let registry = crate::mirrors::registry(client).await;

    // Fan out to all six adapters concurrently, each under its own timeout budget so one slow
    // site can't stall the search beyond HTTP_TIMEOUT. A source that fails is recorded in
    // `errors` and the rest still contribute results (graceful degradation, hidden from the UI).
    let q = query.to_string();
    let per_source = Duration::from_secs(6);
    let (kn, yt, ny, tp, fg, dd, x13, tmv) = tokio::join!(
        tokio::time::timeout(per_source, knaben::search(client, &q, &registry)),
        tokio::time::timeout(per_source, yts::search(client, &q, &registry)),
        tokio::time::timeout(per_source, nyaa::search(client, &q, &registry)),
        tokio::time::timeout(per_source, tpb::search(client, &q, &registry)),
        tokio::time::timeout(per_source, fitgirl::search(client, &q, &registry)),
        tokio::time::timeout(per_source, dodi::search(client, &q, &registry)),
        tokio::time::timeout(per_source, x1337::search(client, &q, &registry)),
        tokio::time::timeout(per_source, tamilmv::search(client, &q, &registry)),
    );

    let mut raw: Vec<UnifiedTorrent> = Vec::new();
    let mut errors = Vec::new();
    let mut with_results = 0;

    for (name, res) in [
        ("knaben", kn),
        ("yts", yt),
        ("nyaa", ny),
        ("tpb", tp),
        ("fitgirl", fg),
        ("dodi", dd),
        ("1337x", x13),
        ("tamilmv", tmv),
    ] {
        match res {
            Ok(Ok(items)) => {
                if !items.is_empty() {
                    with_results += 1;
                }
                raw.extend(items);
            }
            Ok(Err(e)) => errors.push((name.to_string(), e)),
            Err(_) => errors.push((name.to_string(), "timed out".to_string())),
        }
    }

    let result = AggregatedSearch {
        items: pipeline::apply(raw, opts),
        errors,
        sources_queried: 8,
        sources_with_results: with_results,
    };

    // Store in cache for the next identical query.
    if let Ok(mut g) = cache().lock() {
        if g.len() >= CLIENT_CACHE_MAX {
            g.clear();
        }
        g.insert(key, (Instant::now(), result.clone()));
    }
    result
}

/// Call a deployed aggregator service instead of searching in-process. Useful when you later
/// move aggregation server-side (free tier) and want the app to stay thin.
pub async fn search_via_service(
    client: &Client,
    service_base: &str,
    query: &str,
    opts: &FilterOptions,
) -> Result<AggregatedSearch, String> {
    let mut url = format!(
        "{}/api/v1/all/search?query={}&limit={}",
        service_base.trim_end_matches('/'),
        urlencoding::encode(query),
        opts.limit.unwrap_or(100)
    );
    if let Some(lang) = &opts.language {
        url.push_str(&format!("&language={}", urlencoding::encode(lang)));
    }
    if let Some(src) = &opts.source {
        url.push_str(&format!("&source={}", urlencoding::encode(src)));
    }
    let value: serde_json::Value = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("aggregator service → {e}"))?
        .json()
        .await
        .map_err(|e| format!("aggregator service → JSON: {e}"))?;

    let data = value
        .get("data")
        .and_then(|d| d.as_array())
        .cloned()
        .unwrap_or_default();
    let items: Vec<UnifiedTorrent> = data
        .iter()
        .filter_map(|v| serde_json::from_value::<UnifiedTorrent>(v.clone()).ok())
        .collect();

    Ok(AggregatedSearch {
        items,
        errors: Vec::new(),
        sources_queried: value
            .get("sources_queried")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as usize,
        sources_with_results: value
            .get("sources_with_results")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as usize,
    })
}

/// Convenience: build the shared HTTP client. Re-exported so callers don't need to reach into
/// `sources`.
pub fn http_client() -> Client {
    sources::http_client()
}
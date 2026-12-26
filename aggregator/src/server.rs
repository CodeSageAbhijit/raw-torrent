//! Axum HTTP service exposing the aggregator (the optional scale path).
//!
//! Endpoint (matches the torrent-api-py pattern from the spec):
//! `GET /api/v1/all/search?query=<q>&limit=<n>&language=<lang>&min_seeders=<n>`
//!
//! A small in-memory TTL cache absorbs repeat/typo-ed searches so we hit upstream sources once
//! per unique query per window — the main rate-limit-resilience lever when running server-side.
//! The cache is per-instance; on a free tier that's fine, and a shared Redis can slot in later.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;

use crate::client::{self, AggregatedSearch};
use crate::pipeline::FilterOptions;

const CACHE_TTL: Duration = Duration::from_secs(30 * 60);
const CACHE_MAX: usize = 512;

#[derive(Clone)]
struct AppState {
    http: reqwest::Client,
    cache: Arc<Mutex<HashMap<String, (Instant, AggregatedSearch)>>>,
    /// Keys whose background refresh is in flight (prevents refresh storms on stale hits).
    refreshing: Arc<Mutex<HashSet<String>>>,
}

/// Build the JSON response body from an [`AggregatedSearch`].
fn json_response(search: &AggregatedSearch, cached: bool, stale: bool) -> Response {
    Json(serde_json::json!({
        "status": "ok",
        "cached": cached,
        "stale": stale,
        "count": search.items.len(),
        "sources_queried": search.sources_queried,
        "sources_with_results": search.sources_with_results,
        "source_errors": search.errors.iter()
            .map(|(s, e)| serde_json::json!({ "source": s, "error": e }))
            .collect::<Vec<_>>(),
        "data": search.items,
    }))
    .into_response()
}

#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    /// Accepts `query` or `q` (torrent-api-py compatibility).
    #[serde(alias = "q")]
    pub query: Option<String>,
    pub limit: Option<usize>,
    pub language: Option<String>,
    pub min_seeders: Option<u32>,
    /// Provider filter: keep only results from this source (case-insensitive),
    /// e.g. `"knaben"`, `"1337x"`, `"tpb"`, `"tamilmv"`. `None` = all providers.
    pub source: Option<String>,
}

pub fn router() -> Router {
    let state = AppState {
        http: client::http_client(),
        cache: Arc::new(Mutex::new(HashMap::new())),
        refreshing: Arc::new(Mutex::new(HashSet::new())),
    };
    Router::new()
        .route("/api/v1/all/search", get(search_handler))
        .route("/healthz", get(|| async { StatusCode::OK }))
        .with_state(state)
}

async fn search_handler(
    State(state): State<AppState>,
    Query(params): Query<SearchQuery>,
) -> Response {
    let query = params.query.unwrap_or_default().trim().to_string();
    if query.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "status": "error", "message": "missing `query`" })),
        )
            .into_response();
    }

    let opts = FilterOptions {
        min_seeders: params.min_seeders.unwrap_or(10),
        language: params.language.clone(),
        limit: Some(params.limit.unwrap_or(100)),
        source: params.source.clone(),
    };

    // Cache key includes the filters that change results.
    let cache_key = format!(
        "{}|{}|{}|{}|{}",
        query.to_lowercase(),
        opts.min_seeders,
        opts.language.as_deref().unwrap_or(""),
        opts.limit.unwrap_or(0),
        opts.source.as_deref().unwrap_or("")
    );

    // 1. Fresh cache hit → serve instantly.
    let cached = state
        .cache
        .lock()
        .ok()
        .and_then(|g| g.get(&cache_key).map(|(ts, s)| (ts.elapsed(), s.clone())));
    if let Some((elapsed, search)) = &cached {
        if *elapsed < CACHE_TTL {
            return json_response(search, true, false);
        }
        // 2. Stale hit → serve immediately AND refresh in the background (stale-while-revalidate),
        //    so the user never waits on a slow fan-out for a query we've answered before.
        if let Ok(mut r) = state.refreshing.lock() {
            if r.insert(cache_key.clone()) {
                let http = state.http.clone();
                let q = query.clone();
                let o = opts.clone();
                let key = cache_key.clone();
                let cache = state.cache.clone();
                let refreshing = state.refreshing.clone();
                tokio::spawn(async move {
                    let result = client::search(&http, &q, &o).await;
                    if let Ok(mut g) = cache.lock() {
                        g.insert(key.clone(), (Instant::now(), result));
                    }
                    if let Ok(mut r) = refreshing.lock() {
                        r.remove(&key);
                    }
                });
            }
        }
        return json_response(search, true, true);
    }

    // 3. Miss → run the search synchronously, then cache it.
    let result = client::search(&state.http, &query, &opts).await;
    if let Ok(mut g) = state.cache.lock() {
        if g.len() >= CACHE_MAX {
            g.clear();
        }
        g.insert(cache_key, (Instant::now(), result.clone()));
    }
    json_response(&result, false, false)
}

/// Run the server. `addr` is like "0.0.0.0:3000" (defaults to `PORT` env or 3000).
pub async fn run(addr: String) {
    let app = router();
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .unwrap_or_else(|e| panic!("bind {addr}: {e}"));
    tracing::info!("aggregator listening on {addr}");
    axum::serve(listener, app).await.unwrap_or_else(|e| panic!("serve: {e}"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_query_accepts_q_alias() {
        let parsed: SearchQuery = serde_json::from_str(r#"{"q":"ubuntu","limit":10}"#).unwrap();
        assert_eq!(parsed.query.as_deref(), Some("ubuntu"));
        assert_eq!(parsed.limit, Some(10));
    }

    #[test]
    fn router_builds() {
        let _ = router();
    }
}
//! Aggregator service entry point.
//!
//! Local dev:  `cargo run --bin aggregator-server`  → http://localhost:3000
//! Env config: `PORT` (default 3000), `RAWTORRENT_MIRROR_MANIFEST_URL` (remote domain manifest),
//!             `RUST_LOG` (tracing filter, e.g. "info" or "rawtorrent_aggregator=debug").

use rawtorrent_aggregator::server;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "rawtorrent_aggregator=info,axum=warn,tower_http=warn".into()),
        )
        .init();

    let port = std::env::var("PORT").unwrap_or_else(|_| "3000".to_string());
    let addr = match std::env::var("AGGREGATOR_ADDR") {
        Ok(a) => a,
        Err(_) => format!("0.0.0.0:{port}"),
    };
    server::run(addr).await;
}
# RawTorrent Aggregator

Multi-source torrent search for RawTorrent. Fans out to six sources in parallel, merges into one
unified model, filters dead/low-peer results, dedups by info-hash, and sorts by seeders.

## Sources

| Source | Method | Coverage |
|---|---|---|
| **Knaben v2** (primary) | JSON API `api.knaben.org/v2/search?q=` | Aggregates TPB, 1337x, and more; rich metadata (tracker, category, lastSeen, liveSeeders) |
| **YTS** | JSON API `/api/v2/list_movies.json` | Movies (posters, ratings, quality) |
| **Nyaa** | RSS `/?page=rss&q=` | Anime, software, general |
| **TPB** | HTML scrape `/s/?q=` | General (covered by Knaben too, kept as direct fallback) |
| **FitGirl** | WordPress REST `/wp-json/wp/v2/posts` | Game repacks |
| **Dodi** | WordPress REST `/wp-json/wp/v2/posts` | Game repacks |

## Two deployment shapes (both free)

1. **In-process (default, zero servers):** call `rawtorrent_aggregator::client::search()` directly
   from rust_core / GPUI / Flutter-via-FFI. No hosted backend needed — ideal for the test phase.
2. **HTTP service (scale path):** run the axum server (`cargo run --bin aggregator-server`) and
   call `GET /api/v1/all/search?query=<q>&limit=<n>&language=<lang>`. Deploy the Dockerfile to any
   free tier (Fly.io free allowance, a small VPS) later with no code change.

## Domain-churn resilience

Sites change TLDs constantly. Domains live in a **mirror registry** (`src/mirrors.rs`) with:
- compiled-in defaults, and
- a remote JSON manifest (`website/public/mirrors.json`, served at
  `https://rawtorrent.abhijeet-kad.dev/mirrors.json`) that overrides defaults at runtime.

Update the manifest when a site moves domains — **no app rebuild required**. Override the manifest
URL with `RAWTORRENT_MIRROR_MANIFEST_URL`.

## Filtering pipeline (`src/pipeline.rs`)

- Drop results with `seeders < min_seeders` (default 5). Sources with no peer data are kept.
- Drop results with a null/empty `magnet_uri`.
- Dedup by `info_hash`, keeping the highest-seeder entry.
- Sort by seeders descending.
- Hindi: pass `language=hindi`/`multi`; results also pass on a client-side Hindi title-keyword
  match (Hindi, Bollywood, South Hindi Dubbed, …) for sources that ignore the language param.

## Usage

```rust
use rawtorrent_aggregator::{client, pipeline::FilterOptions};

let http = client::http_client();
let opts = FilterOptions { min_seeders: 5, language: Some("hindi".into()), limit: Some(50) };
let result = client::search(&http, "inception", &opts).await;
for t in &result.items {
    println!("{} — {} seeders [{}]", t.title, t.seeders.unwrap_or(0), t.source);
}
```

```bash
# Run the HTTP service locally
cargo run --bin aggregator-server
curl "http://localhost:3000/api/v1/all/search?query=ubuntu&limit=10&language=multi"
```

## Tests

```bash
cargo test
```
//! YTS.ag JSON API adapter (movies).
//!
//! Endpoint: `https://<domain>/api/v2/list_movies.json?query_term=<q>&limit=<n>`.
//! Response `data.movies[]` carries `title_long`, `year`, `large_cover_image`, `summary`,
//! `genres[]`, and a `torrents[]` array (each with `url` = magnet, `hash`, `seed`, `peers`,
//! `size` as a human string like "1.41 GB"). We pick the highest-seeder torrent per movie.

use super::{get_json, parse_size_bytes};
use crate::mirrors::MirrorRegistry;
use crate::model::UnifiedTorrent;
use reqwest::Client;
use serde_json::Value;

pub async fn search(
    client: &Client,
    query: &str,
    registry: &MirrorRegistry,
) -> Result<Vec<UnifiedTorrent>, String> {
    let q = urlencoding::encode(query);
    let mut last_err = String::from("yts: no domains configured");
    for domain in registry.domains("yts") {
        let url = format!(
            "https://{domain}/api/v2/list_movies.json?query_term={q}&limit=20&minimum_rating=0"
        );
        match get_json(client, &url).await {
            Ok(value) => {
                let movies = value
                    .pointer("/data/movies")
                    .and_then(|m| m.as_array())
                    .cloned()
                    .unwrap_or_default();
                let mut out = Vec::with_capacity(movies.len());
                for m in &movies {
                    if let Some(item) = map_movie(m) {
                        out.push(item);
                    }
                }
                return Ok(out);
            }
            Err(e) => last_err = e,
        }
    }
    Err(last_err)
}

fn map_movie(m: &Value) -> Option<UnifiedTorrent> {
    let title = m
        .get("title_long")
        .or_else(|| m.get("title"))
        .and_then(|v| v.as_str())?
        .to_string();
    if title.trim().is_empty() {
        return None;
    }

    // Pick the torrent with the most seeders.
    let best = m
        .get("torrents")
        .and_then(|t| t.as_array())
        .and_then(|arr| {
            arr.iter()
                .max_by_key(|t| t.get("seed").and_then(|v| v.as_u64()).unwrap_or(0))
                .cloned()
        });

    let torrent = best?;
    let magnet = torrent
        .get("url")
        .and_then(|v| v.as_str())
        .filter(|u| u.starts_with("magnet:"))
        .map(|s| s.to_string());
    let hash = torrent
        .get("hash")
        .and_then(|v| v.as_str())
        .map(|s| s.to_ascii_lowercase());
    let size = torrent
        .get("size")
        .and_then(|v| v.as_str())
        .and_then(parse_size_bytes);
    let seeders = torrent.get("seed").and_then(|v| v.as_u64()).map(|v| v as u32);
    let leechers = torrent.get("peers").and_then(|v| v.as_u64()).map(|v| v as u32);

    let category = m
        .get("genres")
        .and_then(|g| g.as_array())
        .and_then(|arr| arr.first())
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let poster = m
        .get("large_cover_image")
        .or_else(|| m.get("poster_image"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let year = m.get("year").and_then(|v| v.as_i64()).map(|y| y.to_string());
    let summary = m
        .get("summary")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .filter(|s| !s.trim().is_empty());
    let rating = m.get("rating").and_then(|v| v.as_f64());

    let mut item = UnifiedTorrent::new(title, "yts");
    item.info_hash = hash;
    item.magnet_uri = magnet.or_else(|| {
        item.info_hash
            .as_ref()
            .map(|hh| UnifiedTorrent::magnet_from_hash(hh, &item.title))
    });
    item.size_bytes = size;
    item.seeders = seeders;
    item.leechers = leechers;
    item.category = category;
    item.poster_image_url = poster;
    item.publish_date = year;
    item.description = summary;
    if let Some(r) = rating {
        item.extra.insert("rating".into(), Value::from(r));
    }
    // Quality/type of the chosen torrent is useful metadata.
    if let Some(q) = torrent.get("quality").and_then(|v| v.as_str()) {
        item.extra.insert("quality".into(), Value::String(q.to_string()));
    }

    Some(item)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn maps_yts_movie_pick_best_torrent() {
        let movie = json!({
            "title_long": "Inception (2010)",
            "year": 2010,
            "large_cover_image": "https://yts.mx/images/inception.jpg",
            "summary": "A thief steals secrets.",
            "genres": ["Sci-Fi", "Thriller"],
            "rating": 8.8,
            "torrents": [
                { "url": "magnet:?xt=urn:btih:aaa", "hash": "AAA", "seed": 100, "peers": 10, "size": "1.41 GB", "quality": "1080p" },
                { "url": "magnet:?xt=urn:btih:bbb", "hash": "BBB", "seed": 500, "peers": 40, "size": "2.1 GB", "quality": "2160p" }
            ]
        });
        let item = map_movie(&movie).unwrap();
        assert_eq!(item.title, "Inception (2010)");
        assert_eq!(item.seeders, Some(500)); // picked the higher-seeder torrent
        assert_eq!(item.info_hash.as_deref(), Some("bbb"));
        assert_eq!(item.category.as_deref(), Some("Sci-Fi"));
        assert_eq!(item.size_bytes, parse_size_bytes("2.1 GB"));
        assert_eq!(item.extra.get("quality").unwrap(), "2160p");
    }

    #[test]
    fn skips_movie_without_torrents() {
        let movie = json!({ "title_long": "No Torrents", "torrents": [] });
        assert!(map_movie(&movie).is_none());
    }
}
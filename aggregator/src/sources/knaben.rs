//! Knaben v2 API adapter — the primary metadata-rich source.
//!
//! Endpoint: `https://api.knaben.org/v2/search?q=<query>` (confirmed live shape: a `hits` array
//! with `title`, `hash`, `magnetUrl`, `bytes`, `seeders`, `liveSeeders`, `leechers`/`peers`,
//! `category`, `tracker`, `date`, `lastSeen`, `grabs`, `description`).
//!
//! Knaben maps `tracker`, `category`, and `lastSeen` into `extra` per the spec.

use super::{strip_html, HTTP_TIMEOUT};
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
    let mut last_err = String::from("knaben: no domains configured");
    for domain in registry.domains("knaben") {
        let url = format!("https://{domain}/v2/search?q={q}");
        match client.get(&url).timeout(HTTP_TIMEOUT).send().await {
            Ok(res) if res.status().is_success() => match res.json::<Value>().await {
                Ok(value) => {
                    let hits = value
                        .get("hits")
                        .and_then(|h| h.as_array())
                        .cloned()
                        .unwrap_or_default();
                    let mut out = Vec::with_capacity(hits.len());
                    for h in hits {
                        if let Some(item) = map_hit(&h) {
                            out.push(item);
                        }
                    }
                    return Ok(out);
                }
                Err(e) => last_err = format!("knaben → JSON: {e}"),
            },
            Ok(res) => last_err = format!("knaben → HTTP {}", res.status()),
            Err(e) => last_err = format!("knaben → {e}"),
        }
    }
    Err(last_err)
}

fn map_hit(h: &Value) -> Option<UnifiedTorrent> {
    let title = h.get("title")?.as_str()?.to_string();
    if title.trim().is_empty() {
        return None;
    }

    let hash = h
        .get("hash")
        .and_then(|v| v.as_str())
        .map(|s| s.to_ascii_lowercase());

    // Prefer the provided magnetUrl; else synthesize from the hash.
    let magnet = h
        .get("magnetUrl")
        .and_then(|v| v.as_str())
        .filter(|m| !m.trim().is_empty())
        .map(|s| s.to_string())
        .or_else(|| {
            hash.as_ref()
                .map(|hh| UnifiedTorrent::magnet_from_hash(hh, &title))
        });

    let bytes = h.get("bytes").and_then(|v| v.as_u64());
    // Knaben reports both `seeders` and `liveSeeders`; prefer the live figure when present.
    let seeders = h
        .get("liveSeeders")
        .and_then(|v| v.as_u64())
        .or_else(|| h.get("seeders").and_then(|v| v.as_u64()))
        .map(|v| v as u32);
    let leechers = h
        .get("livePeers")
        .and_then(|v| v.as_u64())
        .or_else(|| h.get("peers").and_then(|v| v.as_u64()))
        .map(|v| v as u32);

    let tracker = h.get("tracker").and_then(|v| v.as_str()).map(|s| s.to_string());
    let category = h
        .get("category")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let last_seen = h
        .get("lastSeen")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let date = h.get("date").and_then(|v| v.as_str()).map(|s| s.to_string());
    let grabs = h.get("grabs").and_then(|v| v.as_u64());

    let description = h
        .get("description")
        .and_then(|v| v.as_str())
        .map(|d| strip_html(d))
        .filter(|d| !d.is_empty());

    // Knaben's `link` is a download redirect; keep it as download_url when present.
    let download_url = h
        .get("link")
        .and_then(|v| v.as_str())
        .filter(|u| !u.is_empty())
        .map(|s| s.to_string());

    let mut item = UnifiedTorrent::new(title, "knaben");
    item.info_hash = hash;
    item.magnet_uri = magnet;
    item.size_bytes = bytes;
    item.seeders = seeders;
    item.leechers = leechers;
    item.category = category;
    item.publish_date = date.or(last_seen.clone());
    item.download_url = download_url;
    item.description = description;

    // Spec-required metadata extras for Knaben results.
    if let Some(tr) = tracker {
        item.extra.insert("tracker".into(), Value::String(tr));
        item.source = "knaben".to_string();
    }
    if let Some(ls) = last_seen {
        item.extra.insert("lastSeen".into(), Value::String(ls));
    }
    if let Some(g) = grabs {
        item.extra.insert("grabs".into(), Value::from(g));
    }
    if let Some(c) = h.get("cachedOrigin").and_then(|v| v.as_str()) {
        item.extra.insert("cachedOrigin".into(), Value::String(c.to_string()));
    }

    // Ensure a magnet exists (spec drops empty-magnet results downstream anyway).
    if item.magnet_uri.is_none() && item.info_hash.is_some() {
        item.magnet_uri = item
            .info_hash
            .as_ref()
            .map(|hh| UnifiedTorrent::magnet_from_hash(hh, &item.title));
    }

    Some(item)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn maps_knaben_hit() {
        let hit = json!({
            "title": "Hardening Ubuntu Server",
            "hash": "07DA867F2C85BB15370DB3F760BA8780C1FE7B71",
            "magnetUrl": "magnet:?xt=urn:btih:07DA",
            "bytes": 455847444,
            "liveSeeders": 2,
            "seeders": 4,
            "livePeers": 0,
            "peers": 0,
            "tracker": "The Pirate Bay",
            "category": "Other / Misc",
            "date": "2022-08-10T23:00:00+00:00",
            "lastSeen": "2026-12-26T03:48:52+00:00",
            "grabs": 41,
            "description": "Uploader: tuts756<br>Hardening Ubuntu Server",
            "link": "https://knaben.org/live/dl/..."
        });
        let item = map_hit(&hit).unwrap();
        assert_eq!(item.title, "Hardening Ubuntu Server");
        assert_eq!(item.info_hash.as_deref(), Some("07da867f2c85bb15370db3f760ba8780c1fe7b71"));
        assert_eq!(item.seeders, Some(2)); // prefers liveSeeders
        assert_eq!(item.size_bytes, Some(455847444));
        assert_eq!(item.extra.get("tracker").unwrap(), "The Pirate Bay");
        assert!(item.extra.contains_key("lastSeen"));
        assert!(item.magnet_uri.is_some());
    }

    #[test]
    fn synthesizes_magnet_from_hash_when_no_magnet_url() {
        let hit = json!({
            "title": "No Magnet Movie",
            "hash": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "bytes": 1000
        });
        let item = map_hit(&hit).unwrap();
        assert!(item.magnet_uri.unwrap().starts_with("magnet:?xt=urn:btih:aaaa"));
    }

    #[test]
    fn skips_hit_without_title() {
        assert!(map_hit(&json!({ "hash": "abc" })).is_none());
    }
}
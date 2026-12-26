//! Dodi Repacks adapter (WordPress site — game repacks). Same shape as FitGirl; magnet URIs are
//! extracted from post bodies via the shared WP mapper.

use super::{fetch_wp_posts, map_wp_post};
use crate::mirrors::MirrorRegistry;
use crate::model::UnifiedTorrent;
use reqwest::Client;

pub async fn search(
    client: &Client,
    query: &str,
    registry: &MirrorRegistry,
) -> Result<Vec<UnifiedTorrent>, String> {
    let mut last_err = String::from("dodi: no domains configured");
    for domain in registry.domains("dodi") {
        match fetch_wp_posts(client, &domain, query).await {
            Ok(posts) => {
                let mut out = Vec::with_capacity(posts.len());
                for p in &posts {
                    if let Some(mut item) = map_wp_post(p, "dodi") {
                        item.category = Some("Games".into());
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn maps_dodi_post() {
        let post = json!({
            "title": { "rendered": "Elden Ring Repack by DODI" },
            "link": "https://dodi-repacks.download/elden-ring/",
            "date": "2024-03-01T08:00:00",
            "excerpt": { "rendered": "<p>Highly compressed Elden Ring.</p>" },
            "content": { "rendered": "<p>magnet:?xt=urn:btih:cafebabecafebabecafebabecafebabecafebaea&dn=Elden</p>" }
        });
        let item = map_wp_post(&post, "dodi").unwrap();
        assert_eq!(item.title, "Elden Ring Repack by DODI");
        assert!(item.magnet_uri.unwrap().contains("cafebabecafebabe"));
        assert_eq!(item.category, None); // category set by the adapter, not the mapper
    }
}
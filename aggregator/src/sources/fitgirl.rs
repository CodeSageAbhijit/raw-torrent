//! FitGirl Repacks adapter (WordPress site — game repacks with high compression ratios).
//!
//! Uses the WordPress REST API (`/wp-json/wp/v2/posts?search=<q>`); magnet URIs are extracted
//! from post bodies. FitGirl reports no peer counts, so seeders stay `None`.

use super::{fetch_wp_posts, map_wp_post};
use crate::mirrors::MirrorRegistry;
use crate::model::UnifiedTorrent;
use reqwest::Client;

pub async fn search(
    client: &Client,
    query: &str,
    registry: &MirrorRegistry,
) -> Result<Vec<UnifiedTorrent>, String> {
    let mut last_err = String::from("fitgirl: no domains configured");
    for domain in registry.domains("fitgirl") {
        match fetch_wp_posts(client, &domain, query).await {
            Ok(posts) => {
                let mut out = Vec::with_capacity(posts.len());
                for p in &posts {
                    if let Some(mut item) = map_wp_post(p, "fitgirl") {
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
    fn maps_wp_post_with_embedded_magnet() {
        let post = json!({
            "title": { "rendered": "Grand Theft Auto V Repack" },
            "link": "https://fitgirl-repacks.site/gta-v-repack/",
            "date": "2024-05-01T10:00:00",
            "excerpt": { "rendered": "<p>A compressed repack of GTA V.</p>" },
            "content": { "rendered": "<p>Download: <a href=\"magnet:?xt=urn:btih:deadbeefdeadbeefdeadbeefdeadbeefdeadbeef&dn=GTA+V\">magnet</a></p>" }
        });
        let item = map_wp_post(&post, "fitgirl").unwrap();
        assert_eq!(item.title, "Grand Theft Auto V Repack");
        assert!(item.magnet_uri.unwrap().starts_with("magnet:?xt=urn:btih:deadbeef"));
        assert_eq!(item.download_url.as_deref(), Some("https://fitgirl-repacks.site/gta-v-repack/"));
        assert_eq!(item.seeders, None); // WP sources report no peer counts
    }
}
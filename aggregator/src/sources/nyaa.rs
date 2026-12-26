//! Nyaa.si RSS adapter (anime, software, and general torrents).
//!
//! Endpoint: `https://<domain>/?page=rss&q=<query>`. Confirmed live shape: `<item>` blocks with
//! `<title>`, `<link>` (a `.torrent` download URL), `<nyaa:infoHash>`, `<nyaa:seeders>`,
//! `<nyaa:leechers>`, `<nyaa:size>` (human string), `<nyaa:category>`, `<pubDate>`.

use super::{extract_tag, get_text, parse_size_bytes, unescape};
use crate::mirrors::MirrorRegistry;
use crate::model::UnifiedTorrent;
use reqwest::Client;

pub async fn search(
    client: &Client,
    query: &str,
    registry: &MirrorRegistry,
) -> Result<Vec<UnifiedTorrent>, String> {
    let q = urlencoding::encode(query);
    let mut last_err = String::from("nyaa: no domains configured");
    // Try each candidate domain (registry order) until one responds — mirrors the churn-safe
    // design: a dead/moved domain falls through to the next.
    for domain in registry.domains("nyaa") {
        let url = format!("https://{domain}/?page=rss&q={q}");
        match get_text(client, &url).await {
            Ok(xml) => {
                let mut out = Vec::new();
                let mut rest = xml.as_str();
                while let Some(pos) = rest.find("<item>") {
                    let after = &rest[pos + 6..];
                    let end = after.find("</item>").unwrap_or(after.len());
                    let block = &after[..end];
                    if let Some(item) = map_item(block) {
                        out.push(item);
                    }
                    rest = &after[end..];
                }
                return Ok(out);
            }
            Err(e) => last_err = e,
        }
    }
    Err(last_err)
}

fn map_item(block: &str) -> Option<UnifiedTorrent> {
    let title = extract_tag(block, "title").map(|t| unescape(t.trim()))?;
    if title.trim().is_empty() {
        return None;
    }

    let hash = extract_tag(block, "nyaa:infoHash")
        .map(|h| h.trim().to_ascii_lowercase())
        .filter(|h| !h.is_empty());
    let download_url = extract_tag(block, "link")
        .map(|l| unescape(l.trim()))
        .filter(|u| u.starts_with("http"));
    let seeders = extract_tag(block, "nyaa:seeders")
        .and_then(|s| s.trim().parse::<u32>().ok());
    let leechers = extract_tag(block, "nyaa:leechers")
        .and_then(|s| s.trim().parse::<u32>().ok());
    let size = extract_tag(block, "nyaa:size").and_then(parse_size_bytes);
    let category = extract_tag(block, "nyaa:category").map(|c| unescape(c.trim()));
    let pub_date = extract_tag(block, "pubDate").map(|d| d.trim().to_string());

    let magnet = hash
        .as_ref()
        .map(|h| UnifiedTorrent::magnet_from_hash(h, &title));

    let mut item = UnifiedTorrent::new(title, "nyaa");
    item.info_hash = hash;
    item.magnet_uri = magnet;
    item.download_url = download_url;
    item.seeders = seeders;
    item.leechers = leechers;
    item.size_bytes = size;
    item.category = category;
    item.publish_date = pub_date;

    // Ensure magnet presence even if the RSS lacked a hash.
    if item.magnet_uri.is_none() {
        item.magnet_uri = Some(UnifiedTorrent::magnet_from_hash(
            item.info_hash.as_deref().unwrap_or("0000000000000000000000000000000000000000"),
            &item.title,
        ));
    }
    Some(item)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_nyaa_rss_item() {
        let block = r#"
            <title>Koha Live CD (Ubuntu 9.10)</title>
            <link>https://nyaa.si/download/96659.torrent</link>
            <pubDate>Tue, 03 Nov 2009 07:03:00 -0000</pubDate>
            <nyaa:seeders>12</nyaa:seeders>
            <nyaa:leechers>3</nyaa:leechers>
            <nyaa:infoHash>45008e48c8800b7d7643337b2e70a634e4c69f6a</nyaa:infoHash>
            <nyaa:category>Anime - English-translated</nyaa:category>
            <nyaa:size>624.0 MiB</nyaa:size>
        "#;
        let item = map_item(block).unwrap();
        assert_eq!(item.title, "Koha Live CD (Ubuntu 9.10)");
        assert_eq!(item.seeders, Some(12));
        assert_eq!(item.size_bytes, Some(624 * 1024 * 1024));
        assert_eq!(
            item.info_hash.as_deref(),
            Some("45008e48c8800b7d7643337b2e70a634e4c69f6a")
        );
        assert!(item.magnet_uri.unwrap().starts_with("magnet:?xt=urn:btih:45008e"));
        assert_eq!(item.download_url.as_deref(), Some("https://nyaa.si/download/96659.torrent"));
    }
}
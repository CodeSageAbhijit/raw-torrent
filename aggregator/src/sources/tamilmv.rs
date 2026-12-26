//! TamilMV HTML adapter (Tamil + Indian content).
//!
//! TamilMV mirrors change domains frequently and their markup varies between mirror generations,
//! so this adapter uses **structure-agnostic extraction**: every `magnet:?xt=urn:btih:` link is a
//! result; the title comes from the nearest preceding anchor text; size is opportunistically
//! scanned from nearby text and stays `None` when absent. Domains come from the mirror registry.
//!
//! Search URL pattern: `https://<domain>/search/<query>`.

use super::{get_text, parse_size_bytes, strip_html};
use crate::mirrors::MirrorRegistry;
use crate::model::UnifiedTorrent;
use reqwest::Client;

pub async fn search(
    client: &Client,
    query: &str,
    registry: &MirrorRegistry,
) -> Result<Vec<UnifiedTorrent>, String> {
    let q = urlencoding::encode(query);
    let mut last_err = String::from("tamilmv: no domains configured");
    for domain in registry.domains("tamilmv") {
        let url = format!("https://{domain}/search/{q}");
        match get_text(client, &url).await {
            Ok(html) => {
                let rows = parse_results(&html);
                // A parked/placeholder page (200 status) parses to zero rows — keep
                // trying the remaining mirrors instead of returning empty.
                if !rows.is_empty() {
                    return Ok(rows);
                }
                last_err = format!("tamilmv: {domain} returned no parseable results");
            }
            Err(e) => last_err = e,
        }
    }
    Err(last_err)
}

/// Find the anchor text of the nearest complete `<a ...>TEXT</a>` at or before `pos`
/// (searches backwards up to 900 chars). The window ends mid-tag at the magnet link, so an
/// incomplete anchor is skipped and the previous one tried (up to 4 anchors).
fn nearest_title(html: &str, pos: usize) -> Option<String> {
    let from = pos.saturating_sub(900);
    let window = &html[from..pos];
    let mut cursor = window.len();
    for _ in 0..4 {
        let Some(a_rel) = window[..cursor].rfind("<a") else {
            return None;
        };
        if let Some(gt_rel) = window[a_rel..].find('>') {
            let text_start = a_rel + gt_rel + 1;
            if let Some(close_rel) = window[text_start..].find("</a>") {
                let title = strip_html(&window[text_start..text_start + close_rel]);
                if !title.is_empty()
                    && title.len() <= 200
                    && !title.eq_ignore_ascii_case("magnet")
                {
                    return Some(title);
                }
            }
        }
        // Incomplete tag or unusable text — step back to the previous anchor.
        cursor = a_rel;
    }
    None
}

/// Scan a window around `pos` for a human size like "1.5 GB" / "700 MB".
fn nearby_size(html: &str, pos: usize) -> Option<u64> {
    let from = pos.saturating_sub(300);
    let to = (pos + 300).min(html.len());
    let window = &html[from..to];
    // Find digit runs followed by an optional space and a size unit.
    let bytes = window.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let mut j = i;
            while j < bytes.len() && (bytes[j].is_ascii_digit() || bytes[j] == b'.' || bytes[j] == b',') {
                j += 1;
            }
            let num = &window[i..j];
            // Skip spaces, then read the unit letters.
            let mut k = j;
            while k < window.len() && window[k..].starts_with(' ') {
                k += 1;
            }
            let mut l = k;
            while l < window.len() && window[l..].starts_with(|c: char| c.is_ascii_alphabetic()) {
                l += 1;
            }
            let unit = &window[k..l];
            if !unit.is_empty() {
                if let Some(bytes_val) = parse_size_bytes(&format!("{num} {unit}")) {
                    return Some(bytes_val);
                }
            }
            i = j;
        } else {
            i += 1;
        }
    }
    None
}

fn parse_results(html: &str) -> Vec<UnifiedTorrent> {
    let mut out = Vec::new();
    let mut seen_hashes: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut cursor = 0;
    while out.len() < 30 {
        let lower = html[cursor..].to_ascii_lowercase();
        let Some(rel) = lower.find("magnet:?xt=urn:btih:") else { break };
        let m_start = cursor + rel;
        let rest = &html[m_start..];
        let m_end = rest
            .find(['"', '\n', '<', ' '])
            .map(|o| m_start + o)
            .unwrap_or((m_start + 500).min(html.len()));
        let magnet = html[m_start..m_end].trim().to_string();

        let lower_magnet = magnet.to_ascii_lowercase();
        let hash = lower_magnet.find("btih:").map(|i| {
            let hex: String = lower_magnet[i + 5..]
                .chars()
                .take_while(|c| c.is_ascii_hexdigit())
                .collect();
            hex.to_ascii_lowercase()
        });

        // Dedup within the page (mirrors sometimes repeat magnets).
        let key = hash.clone().unwrap_or_else(|| magnet.chars().take(80).collect());
        if seen_hashes.insert(key) {
            let title = nearest_title(html, m_start)
                .unwrap_or_else(|| format!("TamilMV result {}", out.len() + 1));
            let mut item = UnifiedTorrent::new(title, "tamilmv");
            item.info_hash = hash;
            item.magnet_uri = Some(magnet);
            item.size_bytes = nearby_size(html, m_start);
            item.category = Some("Movies".into());
            out.push(item);
        }
        cursor = m_end.max(cursor + 1);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_magnets_with_titles_and_sizes() {
        let html = r#"<div class="card">
            <a href="/movie/kanthappa" title="Kanthappa">Kanthappa (2022) Tamil HC 1080p HEVC</a>
            <span class="size">1.8 GB</span>
            <a href="magnet:?xt=urn:btih:deadbeefdeadbeefdeadbeefdeadbeefdeadbeef&dn=Kanthappa">Magnet</a>
        </div>
        <div class="card">
            <a href="/movie/vikram">Vikram (2022) Tamil TS 720p</a>
            <span>900 MB</span>
            <a href="magnet:?xt=urn:btih:cafebabecafebabecafebabecafebabecafebaea">Magnet</a>
        </div>"#;
        let rows = parse_results(html);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].title, "Kanthappa (2022) Tamil HC 1080p HEVC");
        assert_eq!(rows[0].size_bytes, parse_size_bytes("1.8 GB"));
        assert_eq!(
            rows[0].info_hash.as_deref(),
            Some("deadbeefdeadbeefdeadbeefdeadbeefdeadbeef")
        );
        assert_eq!(rows[1].title, "Vikram (2022) Tamil TS 720p");
        assert_eq!(rows[1].source, "tamilmv");
    }

    #[test]
    fn dedups_repeated_magnets() {
        let html = r#"<a href="magnet:?xt=urn:btih:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa">m</a>
        <a href="magnet:?xt=urn:btih:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa">m</a>"#;
        assert_eq!(parse_results(html).len(), 1);
    }
}
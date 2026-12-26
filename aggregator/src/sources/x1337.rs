//! 1337x HTML adapter.
//!
//! Search URL: `https://<domain>/search/<query>/1/`. 1337x uses a stable table layout that has
//! survived its domain changes for years: each result row uses `coll-1` (title + magnet anchor),
//! `coll-2` (seeders), `coll-3` (leechers), `coll-4` (human-readable size). Domains come from
//! the mirror registry, so a TLD swap is a config change, not a code change.

use super::{extract_magnet, get_text, parse_size_bytes, strip_html};
use crate::mirrors::MirrorRegistry;
use crate::model::UnifiedTorrent;
use reqwest::Client;

pub async fn search(
    client: &Client,
    query: &str,
    registry: &MirrorRegistry,
) -> Result<Vec<UnifiedTorrent>, String> {
    let q = urlencoding::encode(query);
    let mut last_err = String::from("1337x: no domains configured");
    for domain in registry.domains("1337x") {
        let url = format!("https://{domain}/search/{q}/1/");
        match get_text(client, &url).await {
            Ok(html) => {
                let rows = parse_rows(&html);
                // A parked/placeholder page (200 status) parses to zero rows — keep
                // trying the remaining mirrors instead of returning empty.
                if !rows.is_empty() {
                    return Ok(rows);
                }
                last_err = format!("1337x: {domain} returned no parseable results");
            }
            Err(e) => last_err = e,
        }
    }
    Err(last_err)
}

/// Extract the text content of a `<td class="{class}">…</td>` cell.
fn cell_text(row: &str, class: &str) -> Option<String> {
    let marker = format!("class=\"{class}\"");
    let i = row.find(&marker)? + marker.len();
    let gt = row[i..].find('>')? + i + 1;
    let end = row[gt..].find("</td>")? + gt;
    Some(strip_html(&row[gt..end]))
}

fn map_row(row: &str) -> Option<UnifiedTorrent> {
    // Title: first anchor text in the row.
    let lt = row.find('<')?;
    let title_open = row[lt..].find('>')? + lt + 1;
    let title_close = row[title_open..].find("</a>")? + title_open;
    let title = strip_html(&row[title_open..title_close]);
    if title.is_empty() {
        return None;
    }

    // Magnet lives inside the coll-1 cell alongside the title link.
    let magnet =
        extract_magnet(row).unwrap_or_else(|| UnifiedTorrent::magnet_from_hash("", &title));
    let hash = magnet.to_ascii_lowercase().find("btih:").map(|i| {
        let hex: String = magnet[i + 5..]
            .chars()
            .take_while(|c| c.is_ascii_hexdigit())
            .collect();
        hex.to_ascii_lowercase()
    });

    let seeders = cell_text(row, "coll-2")
        .and_then(|s| s.trim().parse::<u32>().ok());
    let leechers = cell_text(row, "coll-3")
        .and_then(|s| s.trim().parse::<u32>().ok());
    let size = cell_text(row, "coll-4").and_then(|s| parse_size_bytes(s.trim()));

    let mut item = UnifiedTorrent::new(title, "1337x");
    item.info_hash = hash.filter(|h| !h.is_empty());
    item.magnet_uri = Some(magnet);
    item.seeders = seeders;
    item.leechers = leechers;
    item.size_bytes = size;
    item.category = Some("General".into());
    Some(item)
}

fn parse_rows(html: &str) -> Vec<UnifiedTorrent> {
    let mut out = Vec::new();
    let mut cursor = 0;
    while out.len() < 30 {
        let Some(rel) = html[cursor..].find("coll-1") else { break };
        let row_start = cursor + rel;
        let row_end = html[row_start + 6..]
            .find("coll-1")
            .map(|o| row_start + 6 + o)
            .unwrap_or(html.len());
        let row = &html[row_start..row_end];
        if let Some(item) = map_row(row) {
            out.push(item);
        }
        cursor = row_end;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_1337x_row() {
        let row = r##"<td class="coll-1"><a href="/torrent/ubuntu-24-04/">Ubuntu 24.04 LTS</a><br><a href="magnet:?xt=urn:btih:abc123def456abc123def456abc123def456ab&dn=Ubuntu">magnet</a></td>
        <td class="coll-2">842</td>
        <td class="coll-3">37</td>
        <td class="coll-4">4.7 GB</td>"##;
        let item = map_row(row).unwrap();
        assert_eq!(item.title, "Ubuntu 24.04 LTS");
        assert_eq!(item.seeders, Some(842));
        assert_eq!(item.leechers, Some(37));
        assert_eq!(item.size_bytes, parse_size_bytes("4.7 GB"));
        assert_eq!(item.info_hash.as_deref(), Some("abc123def456abc123def456abc123def456ab"));
        assert_eq!(item.source, "1337x");
    }

    #[test]
    fn parses_multiple_rows() {
        let html = r#"<table><tr><td class="coll-1"><a href="/t/one">Movie One</a> <a href="magnet:?xt=urn:btih:aaaa1111bbbb2222cccc3333dddd4444eeee5555">m</a></td><td class="coll-2">100</td><td class="coll-3">5</td><td class="coll-4">1.4 GB</td></tr>
        <tr><td class="coll-1"><a href="/t/two">Movie Two</a> <a href="magnet:?xt=urn:btih:1111aaaa2222bbbb3333cccc4444dddd5555eeee">m</a></td><td class="coll-2">50</td><td class="coll-3">3</td><td class="coll-4">700 MB</td></tr></table>"#;
        let rows = parse_rows(html);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].title, "Movie One");
        assert_eq!(rows[1].seeders, Some(50));
    }
}
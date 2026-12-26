//! The Pirate Bay HTML adapter (scraped — no public API, so this is the one hand-written
//! scraper the spec allows). Uses the mirror registry so TPB TLD swaps don't break the app.
//!
//! Endpoint: `https://<domain>/s/?q=<query>&page=1`. TPB result rows use `class="detLink"` for
//! the title+magnet anchor and `class="detDesc"` for the size/desc line; seeders/leechers are the
//! two trailing numeric cells. Parsing is intentionally defensive (regex-free, index-based) so a
//! minor markup shift degrades to "fewer results" rather than a hard error.

use super::{extract_magnet, get_text, parse_size_bytes, strip_html, unescape};
use crate::mirrors::MirrorRegistry;
use crate::model::UnifiedTorrent;
use reqwest::Client;

pub async fn search(
    client: &Client,
    query: &str,
    registry: &MirrorRegistry,
) -> Result<Vec<UnifiedTorrent>, String> {
    let q = urlencoding::encode(query);
    let mut last_err = String::from("tpb: no domains configured");
    for domain in registry.domains("tpb") {
        let url = format!("https://{domain}/s/?q={q}&page=1");
        match get_text(client, &url).await {
            Ok(html) => {
                let mut out = Vec::new();
                // Each result row starts at a `detLink` anchor.
                let mut cursor = 0;
                while let Some(rel) = html[cursor..].find("detLink") {
                    let row_start = cursor + rel;
                    let row_end = html[row_start + 7..]
                        .find("detLink")
                        .map(|o| row_start + 7 + o)
                        .unwrap_or(html.len());
                    let row = &html[row_start..row_end];
                    if let Some(item) = map_row(row) {
                        out.push(item);
                    }
                    cursor = row_end;
                }
                return Ok(out);
            }
            Err(e) => last_err = e,
        }
    }
    Err(last_err)
}

fn map_row(row: &str) -> Option<UnifiedTorrent> {
    // Title + magnet from the detLink anchor: <a href="magnet:..." class="detLink" ...>Title</a>
    let href_start = row.find("href=\"")? + 6;
    let href_end = href_start + row[href_start..].find('"')?;
    let href = unescape(&row[href_start..href_end]);

    let title_open = row.find('>')? + 1;
    let title_close = row[title_open..].find("</a>")? + title_open;
    let title = strip_html(&row[title_open..title_close]);
    if title.trim().is_empty() {
        return None;
    }

    // Magnet: prefer the anchor href; else scan the row for an embedded magnet.
    let magnet = if href.starts_with("magnet:") {
        Some(href.clone())
    } else {
        extract_magnet(row).or_else(|| Some(UnifiedTorrent::magnet_from_hash("", &title)))
    };

    // Size from the detDesc line ("... Size 4.7 GiB ..."). TPB uses &nbsp; between the parts,
    // so unescape first, then combine the number and unit words into one parseable token.
    let size = row.find("detDesc").and_then(|p| {
        let desc = unescape(&row[p..]);
        let lower = desc.to_ascii_lowercase();
        let size_idx = lower.find("size")?;
        let mut words = desc[size_idx..].split_whitespace();
        let _ = words.next(); // the "Size" word itself
        let num_word = words.next()?;
        let unit_word = words.next().unwrap_or("");
        parse_size_bytes(&format!("{num_word} {unit_word}"))
            .or_else(|| parse_size_bytes(num_word))
    });

    // Seeders/leechers: TPB puts them in the last two `<font ...>NUM</font>` cells. Extract the
    // text content of each `</font>` tag and keep the purely-numeric ones (this skips color codes
    // like `#555`, which live inside the tag, not its text).
    let mut nums: Vec<u32> = Vec::new();
    let mut rest = row;
    while let Some(i) = rest.find("</font>") {
        let before = &rest[..i];
        if let Some(gt) = before.rfind('>') {
            if let Ok(n) = before[gt + 1..].trim().parse::<u32>() {
                nums.push(n);
            }
        }
        rest = &rest[i + "</font>".len()..];
    }
    let (seeders, leechers) = match nums.len() {
        0 => (None, None),
        1 => (Some(nums[0]), None),
        _ => {
            let n = nums.len();
            (Some(nums[n - 2]), Some(nums[n - 1]))
        }
    };

    let hash = magnet.as_ref().and_then(|m| {
        m.to_ascii_lowercase()
            .find("btih:")
            .map(|i| {
                let rest = &m[i + 5..];
                let hex: String = rest.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
                if hex.len() >= 32 {
                    hex.to_ascii_lowercase()
                } else {
                    // Try 40-char v2 or fall back to whatever we got.
                    hex
                }
            })
            .filter(|h| !h.is_empty())
    });

    let mut item = UnifiedTorrent::new(title, "tpb");
    item.info_hash = hash;
    item.magnet_uri = magnet;
    item.size_bytes = size;
    item.seeders = seeders;
    item.leechers = leechers;
    item.category = Some("General".into());
    Some(item)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_tpb_row() {
        let row = r##"<a href="magnet:?xt=urn:btih:abc123def456abc123def456abc123def456ab&dn=Ubuntu+24" class="detLink" title="Download">Ubuntu 24.04 Desktop</a>
        <font class="detDesc">Uploaded 2024-04-25 Size&nbsp;4.7&nbsp;GiB ULed by canonical</font>
        <td align="right"><font color="#555">1234</font></td>
        <td align="right"><font color="#555">56</font></td>"##;
        let item = map_row(row).unwrap();
        assert_eq!(item.title, "Ubuntu 24.04 Desktop");
        assert!(item.magnet_uri.as_ref().unwrap().starts_with("magnet:?xt=urn:btih:abc123"));
        assert_eq!(item.seeders, Some(1234));
        assert_eq!(item.leechers, Some(56));
        assert_eq!(item.size_bytes, parse_size_bytes("4.7 GiB"));
    }

    #[test]
    fn returns_none_for_empty_title() {
        let row = r#"<a href="magnet:?xt=urn:btih:x" class="detLink"></a>"#;
        assert!(map_row(row).is_none());
    }
}
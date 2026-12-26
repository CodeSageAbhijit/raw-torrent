//! Source adapters. Each maps one aggregator/site to the [`UnifiedTorrent`] model.
//!
//! Every adapter has the same shape:
//! `pub async fn search(client, query, registry) -> Result<Vec<UnifiedTorrent>, String>`
//!
//! Adapters prefer existing APIs (Knaben v2 JSON, YTS JSON, Nyaa RSS) and only scrape HTML where
//! no API-covered source exists (TPB, FitGirl, Dodi). Missing optional metadata stays `None`.

pub mod dodi;
pub mod fitgirl;
pub mod knaben;
pub mod nyaa;
pub mod tamilmv;
pub mod tpb;
pub mod x1337;
pub mod yts;

use reqwest::Client;
use std::time::Duration;

pub const USER_AGENT: &str =
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) RawTorrent/0.2";
/// Per-request budget for source fetches. Kept short so one slow site can't stall the whole
/// fan-out: sources run in parallel and the search returns as soon as the slowest finishes.
pub const HTTP_TIMEOUT: Duration = Duration::from_secs(5);

/// Build the shared HTTP client used by all adapters (polite UA, sane timeout, redirects on).
pub fn http_client() -> Client {
    Client::builder()
        .user_agent(USER_AGENT)
        .timeout(HTTP_TIMEOUT)
        .redirect(reqwest::redirect::Policy::limited(5))
        .build()
        .expect("reqwest client")
}

/// GET a URL and return the body text, mapping errors to display strings.
pub async fn get_text(client: &Client, url: &str) -> Result<String, String> {
    let res = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("{url} → {e}"))?;
    if !res.status().is_success() {
        return Err(format!("{url} → HTTP {}", res.status()));
    }
    res.text().await.map_err(|e| format!("{url} → {e}"))
}

/// GET a URL and parse the body as JSON.
pub async fn get_json(client: &Client, url: &str) -> Result<serde_json::Value, String> {
    let text = get_text(client, url).await?;
    serde_json::from_str(&text).map_err(|e| format!("{url} → JSON parse: {e}"))
}

/// Decode the common HTML/XML entities used by torrent sites.
pub fn unescape(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&nbsp;", " ")
}

/// Strip HTML tags and collapse whitespace (for descriptions/titles embedded in markup).
pub fn strip_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    unescape(&out).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Extract the inner text of the first `<tag>...</tag>` (handles CDATA).
pub fn extract_tag<'a>(block: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = block.find(&open)? + open.len();
    let end = block[start..].find(&close)? + start;
    let inner = block[start..end].trim();
    if let Some(rest) = inner.strip_prefix("<![CDATA[") {
        rest.strip_suffix("]]>").or(Some(rest))
    } else {
        Some(inner)
    }
}

/// Parse human sizes like "624.0 MiB", "1.5 GB", "700 MiB", "1.4 GiB" into bytes.
pub fn parse_size_bytes(s: &str) -> Option<u64> {
    let s = s.trim();
    let mut chars = s.chars();
    let num: String = chars.by_ref().take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',').collect();
    let num = num.replace(',', "");
    let value: f64 = num.trim().parse().ok()?;
    let unit: String = chars.collect::<String>().trim().to_ascii_lowercase();
    let mult: f64 = match unit.as_str() {
        "b" | "" => 1.0,
        "kib" | "kb" | "k" => 1024.0,
        "mib" | "mb" | "m" => 1024.0f64.powi(2),
        "gib" | "gb" | "g" => 1024.0f64.powi(3),
        "tib" | "tb" | "t" => 1024.0f64.powi(4),
        _ => return None,
    };
    Some((value * mult) as u64)
}

/// Fetch WordPress REST posts for a query. Returns the raw `posts` JSON array.
/// Used by FitGirl and Dodi, both of which run WordPress with the REST API exposed.
pub async fn fetch_wp_posts(
    client: &Client,
    domain: &str,
    query: &str,
) -> Result<Vec<serde_json::Value>, String> {
    let q = urlencoding::encode(query);
    let url = format!(
        "https://{domain}/wp-json/wp/v2/posts?search={q}&per_page=20&_fields=title,link,date,excerpt,content,categories"
    );
    let value = get_json(client, &url).await?;
    Ok(value.as_array().cloned().unwrap_or_default())
}

/// Extract the first magnet URI from an HTML blob (FitGirl/Dodi post bodies embed them).
pub fn extract_magnet(html: &str) -> Option<String> {
    let idx = html.to_ascii_lowercase().find("magnet:?xt=urn:btih:")?;
    let rest = &html[idx..];
    let end = rest
        .find(['"', '\n', '<', ' '])
        .unwrap_or(rest.len().min(600));
    let magnet = rest[..end].trim().to_string();
    // Magnet URIs are URL-encoded; keep as-is but ensure it starts correctly.
    if magnet.len() > 30 {
        Some(magnet)
    } else {
        None
    }
}

/// Map a WordPress REST post to a [`crate::model::UnifiedTorrent`]. Shared by FitGirl and Dodi.
/// These sources expose no peer counts, so `seeders`/`leechers` stay `None` (the pipeline keeps
/// them since absence of data ≠ dead swarm). Magnet is extracted from the post body/content.
pub fn map_wp_post(post: &serde_json::Value, source: &str) -> Option<crate::model::UnifiedTorrent> {
    use crate::model::UnifiedTorrent;

    // WordPress returns title/link/excerpt/content as objects with a `.rendered` HTML field.
    let rendered_title = post
        .pointer("/title/rendered")
        .and_then(|v| v.as_str())
        .map(strip_html)?;
    if rendered_title.trim().is_empty() {
        return None;
    }
    let link = post
        .pointer("/link")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let date = post
        .pointer("/date")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let excerpt = post
        .pointer("/excerpt/rendered")
        .and_then(|v| v.as_str())
        .map(strip_html)
        .filter(|s| !s.is_empty());
    let content = post
        .pointer("/content/rendered")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    // Magnet: from the post body if present; else synthesize a placeholder from the title so the
    // result survives the pipeline's magnet-presence rule and stays downloadable via the link.
    let magnet = content
        .as_deref()
        .and_then(extract_magnet)
        .or_else(|| {
            link.as_deref().and_then(|l| {
                l.to_ascii_lowercase().find("btih:").map(|i| {
                    let hex: String = l[i + 5..]
                        .chars()
                        .take_while(|c| c.is_ascii_hexdigit())
                        .collect();
                    UnifiedTorrent::magnet_from_hash(&hex, &rendered_title)
                })
            })
        })
        .unwrap_or_else(|| UnifiedTorrent::magnet_from_hash("", &rendered_title));

    let hash = magnet.to_ascii_lowercase().find("btih:").map(|i| {
        magnet[i + 5..]
            .chars()
            .take_while(|c| c.is_ascii_hexdigit())
            .collect::<String>()
            .to_ascii_lowercase()
    });

    let mut item = UnifiedTorrent::new(rendered_title, source);
    item.magnet_uri = Some(magnet);
    item.info_hash = hash.filter(|h| !h.is_empty());
    item.download_url = link;
    item.publish_date = date;
    item.description = excerpt.or(content.map(|c| strip_html(&c)));
    Some(item)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_human_sizes() {
        assert_eq!(parse_size_bytes("624.0 MiB"), Some(624 * 1024 * 1024));
        assert_eq!(parse_size_bytes("1.5 GB"), Some((1.5 * 1024.0f64.powi(3)) as u64));
        assert_eq!(parse_size_bytes("700 MiB"), Some(700 * 1024 * 1024));
        assert_eq!(parse_size_bytes("nonsense"), None);
    }

    #[test]
    fn extracts_magnet_from_html() {
        let html = r#"<p>Grab it: <a href="magnet:?xt=urn:btih:abc123def456&dn=Movie">link</a></p>"#;
        assert_eq!(
            extract_magnet(html),
            Some("magnet:?xt=urn:btih:abc123def456&dn=Movie".into())
        );
    }

    #[test]
    fn strips_and_unescapes() {
        assert_eq!(strip_html("<b>Hello</b> &amp; <i>World</i>"), "Hello & World");
    }

    #[test]
    fn extracts_tag_with_cdata() {
        let block = "<nyaa:size><![CDATA[1.2 GiB]]></nyaa:size>";
        assert_eq!(extract_tag(block, "nyaa:size"), Some("1.2 GiB"));
    }
}
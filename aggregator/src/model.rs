//! Unified torrent result model shared by every source adapter.
//!
//! Rule: fields a source cannot provide stay `None` — never fail a whole result for missing
//! optional metadata (posters, file lists, publish dates).

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UnifiedTorrent {
    pub title: String,
    pub info_hash: Option<String>,
    pub magnet_uri: Option<String>,
    pub size_bytes: Option<u64>,
    /// `None` when the source does not report peer counts (e.g. FitGirl/Dodi scrape).
    pub seeders: Option<u32>,
    pub leechers: Option<u32>,
    /// Aggregator/site identifier, e.g. `"knaben/thepiratebay"`, `"yts"`, `"nyaa"`.
    pub source: String,
    pub category: Option<String>,
    pub language: Option<String>,
    pub poster_image_url: Option<String>,
    pub file_list: Option<Vec<String>>,
    pub publish_date: Option<String>,
    /// Direct `.torrent` file URL when the source offers one (may be `None` if magnet-only).
    pub download_url: Option<String>,
    pub description: Option<String>,
    /// Source-specific extras: `tracker`, `lastSeen`, `grabs`, `cachedOrigin`, …
    #[serde(default)]
    pub extra: Map<String, Value>,
}

impl UnifiedTorrent {
    pub fn new(title: impl Into<String>, source: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            info_hash: None,
            magnet_uri: None,
            size_bytes: None,
            seeders: None,
            leechers: None,
            source: source.into(),
            category: None,
            language: None,
            poster_image_url: None,
            file_list: None,
            publish_date: None,
            download_url: None,
            description: None,
            extra: Map::new(),
        }
    }

    /// Seeders with `None` treated as 0 (for comparisons/sorting).
    pub fn seeders_or(&self) -> u32 {
        self.seeders.unwrap_or(0)
    }

    /// Lowercased info hash used as the dedup key; falls back to a normalized title key.
    pub fn dedup_key(&self) -> String {
        match &self.info_hash {
            Some(h) if !h.is_empty() => h.to_ascii_lowercase(),
            _ => format!(
                "title:{}|{}",
                self.title.to_ascii_lowercase(),
                self.source
            ),
        }
    }

    /// Build a magnet URI from an info hash + display name when the source only gives a hash.
    pub fn magnet_from_hash(hash: &str, name: &str) -> String {
        format!(
            "magnet:?xt=urn:btih:{}&dn={}&tr=udp%3A%2F%2Ftracker.opentrackr.org%3A1337%2Fannounce&tr=udp%3A%2F%2Fopen.stealth.si%3A80%2Fannounce",
            hash.to_ascii_lowercase(),
            urlencoding::encode(name)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dedup_prefers_hash() {
        let mut t = UnifiedTorrent::new("Foo", "yts");
        t.info_hash = Some("ABC123".into());
        assert_eq!(t.dedup_key(), "abc123");
    }

    #[test]
    fn dedup_falls_back_to_title() {
        let t = UnifiedTorrent::new("Foo", "fitgirl");
        assert_eq!(t.dedup_key(), "title:foo|fitgirl");
    }

    #[test]
    fn magnet_from_hash_is_lowercased_and_encoded() {
        let m = UnifiedTorrent::magnet_from_hash("ABCD1234", "South Hindi Dubbed Movie");
        assert!(m.starts_with("magnet:?xt=urn:btih:abcd1234&dn="));
        // Space encoding (%20 or +) is encoding-dependent; assert the words survive.
        assert!(m.contains("South") && m.contains("Hindi") && m.contains("Dubbed"));
    }
}
//! Aggregation pipeline: filtering, dedup, sorting, and Hindi-content handling.
//!
//! Rules (from the RawTorrent discover spec):
//! 1. Drop results with `seeders < threshold` (default 5). Sources that report no peer counts
//!    (`seeders == None`, e.g. FitGirl/Dodi scrapes) are kept — absence of data ≠ dead swarm.
//! 2. Drop results with a null/empty `magnet_uri`.
//! 3. Dedup by `info_hash`, keeping the entry with the highest seeders.
//! 4. Sort by seeders descending (ties broken by relevance-ish title match is left to the UI).
//!
//! Hindi content: when `language == Some("hindi")`, results pass if their `language` field says
//! hindi/multi OR their title matches common Hindi release tags (client-side fallback for
//! sources that ignore the language parameter).

use crate::model::UnifiedTorrent;
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct FilterOptions {
    /// Minimum seeders for a torrent to count as "alive". Default 10 — aggressive enough to
    /// drop stalled/low-peer torrents while keeping healthy ones. Sources reporting no peer
    /// data (`seeders == None`) are kept regardless.
    pub min_seeders: u32,
    /// Optional language preference passed to sources and used for the Hindi title fallback.
    pub language: Option<String>,
    /// Optional cap on returned results (after filtering/sorting). `None` = no cap.
    pub limit: Option<usize>,
    /// Optional provider filter: keep only items whose `source` matches (case-insensitive),
    /// e.g. `"knaben"`, `"1337x"`, `"tpb"`, `"tamilmv"`. `None` = all providers.
    pub source: Option<String>,
}

impl Default for FilterOptions {
    fn default() -> Self {
        Self {
            min_seeders: 10,
            language: None,
            limit: None,
            source: None,
        }
    }
}

/// Client-side Hindi release-tag detection (title keywords).
pub fn looks_hindi(title: &str) -> bool {
    let t = title.to_ascii_lowercase();
    const TAGS: [&str; 8] = [
        "hindi",
        "bollywood",
        "south hindi",
        "hindi dubbed",
        "hindiplex",
        "hindi org",
        "hindi 1080p",
        "hindi 720p",
    ];
    TAGS.iter().any(|tag| t.contains(tag))
}

/// Whether a result satisfies the requested language filter.
fn language_ok(item: &UnifiedTorrent, want: &str) -> bool {
    let want = want.to_ascii_lowercase();
    match want.as_str() {
        "hindi" => {
            item.language
                .as_deref()
                .map(|l| {
                    let l = l.to_ascii_lowercase();
                    l.contains("hindi") || l == "multi" || l.contains("multi")
                })
                .unwrap_or(false)
                || looks_hindi(&item.title)
        }
        "multi" => {
            item.language
                .as_deref()
                .map(|l| l.to_ascii_lowercase().contains("multi"))
                .unwrap_or(false)
                || looks_hindi(&item.title)
        }
        other => item
            .language
            .as_deref()
            .map(|l| l.to_ascii_lowercase().contains(other))
            .unwrap_or(true), // unknown language on the item → don't exclude
    }
}

/// Apply the full filtering pipeline. Returns results sorted by seeders descending.
pub fn apply(items: Vec<UnifiedTorrent>, opts: &FilterOptions) -> Vec<UnifiedTorrent> {
    // 1 + 2: seeders threshold and magnet presence.
    let kept: Vec<UnifiedTorrent> = items
        .into_iter()
        .filter(|t| {
            t.magnet_uri
                .as_deref()
                .map(|m| !m.trim().is_empty())
                .unwrap_or(false)
        })
        .filter(|t| t.seeders.map(|s| s >= opts.min_seeders).unwrap_or(true))
        .filter(|t| match &opts.language {
            Some(lang) => language_ok(t, lang),
            None => true,
        })
        .filter(|t| match &opts.source {
            Some(want) => t.source.eq_ignore_ascii_case(want),
            None => true,
        })
        .collect();

    // 3: dedup by info_hash keeping highest seeders (unknown seeders count as 0).
    let mut best: HashMap<String, UnifiedTorrent> = HashMap::new();
    for t in kept.into_iter() {
        let key = t.dedup_key();
        match best.get(&key) {
            Some(cur) if cur.seeders_or() >= t.seeders_or() => {}
            _ => {
                best.insert(key, t);
            }
        }
    }
    let mut out: Vec<UnifiedTorrent> = best.into_values().collect();

    // 4: sort by seeders descending.
    out.sort_by(|a, b| b.seeders_or().cmp(&a.seeders_or()));

    // Optional cap.
    if let Some(limit) = opts.limit {
        out.truncate(limit);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(title: &str, hash: &str, seeders: Option<u32>, magnet: Option<&str>) -> UnifiedTorrent {
        let mut item = UnifiedTorrent::new(title, "test");
        item.info_hash = Some(hash.into());
        item.seeders = seeders;
        item.magnet_uri = magnet.map(|m| m.to_string());
        item
    }

    #[test]
    fn drops_empty_magnets() {
        let items = vec![
            t("A", "aaa", Some(10), Some("magnet:?xt=urn:btih:aaa")),
            t("B", "bbb", Some(10), None),
            t("C", "ccc", Some(10), Some("   ")),
        ];
        let out = apply(items, &FilterOptions::default());
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].title, "A");
    }

    #[test]
    fn drops_low_seeders_but_keeps_unknown() {
        let items = vec![
            t("A", "aaa", Some(4), Some("magnet:x")),
            t("B", "bbb", Some(5), Some("magnet:x")),
            t("C", "ccc", None, Some("magnet:x")),
        ];
        // Explicit threshold so the test is independent of the default value.
        let opts = FilterOptions {
            min_seeders: 5,
            ..Default::default()
        };
        let out = apply(items, &opts);
        let titles: Vec<_> = out.iter().map(|t| t.title.as_str()).collect();
        assert!(titles.contains(&"B"));
        assert!(titles.contains(&"C"));
        assert!(!titles.contains(&"A"));
    }

    #[test]
    fn default_min_seeders_is_ten() {
        assert_eq!(FilterOptions::default().min_seeders, 10);
    }

    #[test]
    fn dedups_by_hash_keeping_highest_seeders() {
        let items = vec![
            t("Same Movie", "dup1", Some(8), Some("magnet:x")),
            t("Same Movie (yts)", "dup1", Some(20), Some("magnet:x")),
            t("Same Movie (nyaa)", "dup1", Some(12), Some("magnet:x")),
        ];
        let opts = FilterOptions {
            min_seeders: 5,
            ..Default::default()
        };
        let out = apply(items, &opts);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].seeders, Some(20));
    }

    #[test]
    fn source_filter_keeps_only_matching_provider() {
        let mut a = t("Knaben item", "aaa", Some(20), Some("magnet:x"));
        a.source = "knaben".into();
        let mut b = t("YTS item", "bbb", Some(20), Some("magnet:x"));
        b.source = "yts".into();
        let opts = FilterOptions {
            source: Some("knaben".into()),
            ..Default::default()
        };
        let out = apply(vec![a, b], &opts);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].source, "knaben");
    }

    #[test]
    fn sorts_by_seeders_desc() {
        let items = vec![
            t("A", "aaa", Some(3), Some("m:1")),
            t("B", "bbb", Some(50), Some("m:2")),
            t("C", "ccc", Some(7), Some("m:3")),
        ];
        // min_seeders=1 so all three survive and we test pure ordering.
        let opts = FilterOptions {
            min_seeders: 1,
            ..Default::default()
        };
        let out = apply(items, &opts);
        let titles: Vec<_> = out.iter().map(|t| t.title.as_str()).collect();
        assert_eq!(titles, vec!["B", "C", "A"]);
    }

    #[test]
    fn hindi_filter_matches_language_field_and_title_tags() {
        let opts = FilterOptions {
            language: Some("hindi".into()),
            ..Default::default()
        };
        let mut multi = t("Some Movie", "aaa", Some(10), Some("m:1"));
        multi.language = Some("Multi Audio".into());
        let items = vec![
            multi,
            t("Kabhi Bollywood Things 2024 Hindi 1080p", "bbb", Some(10), Some("m:2")),
            t("Only English Movie", "ccc", Some(10), Some("m:3")),
        ];
        let out = apply(items, &opts);
        let titles: Vec<_> = out.iter().map(|t| t.title.as_str()).collect();
        assert!(titles.contains(&"Kabhi Bollywood Things 2024 Hindi 1080p"));
        assert!(titles.iter().any(|t| t.contains("Some Movie")));
        assert!(!titles.contains(&"Only English Movie"));
    }

    #[test]
    fn limit_caps_results() {
        let items: Vec<_> = (0..30)
            .map(|i| t(&format!("M{i}"), &format!("h{i}"), Some(i), Some("m:x")))
            .collect();
        let opts = FilterOptions {
            limit: Some(10),
            ..Default::default()
        };
        assert_eq!(apply(items, &opts).len(), 10);
    }
}
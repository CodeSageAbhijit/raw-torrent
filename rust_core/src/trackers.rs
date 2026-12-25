//! Curated high-speed tracker pool & health-ranked selection.
//!
//! Prioritizes low-latency UDP trackers (BEP-15) and healthy trackers
//! persisted in SQLite, cutting dead-tracker timeout stalls during ramp-up.

use crate::persistence::TrackerHealth;
use std::collections::{HashMap, HashSet};
use url::Url;

const ALLOWED_SCHEMES: &[&str] = &["udp", "http", "https"];

/// Default fast public trackers (UDP-first for lowest announce latency).
pub fn curated_default_trackers() -> Vec<String> {
    vec![
        "udp://tracker.torrent.eu.org:451/announce",
        "udp://tracker-udp.gbitt.info:80/announce",
        "udp://open.stealth.si:80/announce",
        "udp://tracker.opentrackr.org:1337/announce",
        "udp://open.demonii.com:1337/announce",
        "udp://tracker.dler.org:6969/announce",
        "udp://exodus.desync.com:6969/announce",
        "udp://tracker.internetwarriors.net:1337/announce",
        "udp://explodie.org:6969/announce",
        "udp://open.tracker.cl:1337/announce",
        "http://tracker.opentrackr.org:1337/announce",
        "https://tracker.opentrackr.org:443/announce",
    ]
    .into_iter()
    .map(String::from)
    .collect()
}

pub fn dedupe_and_normalize_trackers(inputs: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();

    for raw in inputs {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(parsed) = Url::parse(trimmed) else {
            continue;
        };
        if !ALLOWED_SCHEMES.contains(&parsed.scheme()) {
            continue;
        }
        let key = trimmed.trim_end_matches('/').to_ascii_lowercase();
        if seen.insert(key) {
            out.push(trimmed.to_string());
        }
    }
    out
}

/// Rank trackers: healthy + UDP-first + high peer yield + low RTT first.
pub fn rank_trackers(candidates: Vec<String>, health: &[TrackerHealth]) -> Vec<String> {
    let deduped = dedupe_and_normalize_trackers(candidates);
    let map: HashMap<String, &TrackerHealth> = health
        .iter()
        .map(|h| (h.url.trim().trim_end_matches('/').to_ascii_lowercase(), h))
        .collect();

    let mut scored: Vec<(f64, String)> = deduped
        .into_iter()
        .map(|url| {
            let lower = url.trim().trim_end_matches('/').to_ascii_lowercase();
            let mut score = if lower.starts_with("udp://") { 20.0 } else { 5.0 };
            if let Some(h) = map.get(&lower) {
                let total = (h.success_count + h.fail_count) as f64;
                if total > 0.0 {
                    let reliability = h.success_count as f64 / total;
                    score += reliability * 60.0;
                }
                score += (h.avg_peers_returned.min(100.0)) * 0.4;
                score -= (h.median_rtt_ms.min(2000.0)) * 0.01;
            } else {
                // Slight neutral exploration bonus for untested trackers.
                score += 25.0;
            }
            (score, url)
        })
        .collect();

    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    scored.into_iter().map(|(_, u)| u).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dedupes_and_filters_invalid_schemes() {
        let out = dedupe_and_normalize_trackers(vec![
            "udp://tracker.opentrackr.org:1337/announce".into(),
            "UDP://tracker.opentrackr.org:1337/announce".into(),
            "ftp://bad.example/announce".into(),
            "not a url".into(),
            "https://tracker.opentrackr.org:443/announce".into(),
        ]);
        assert_eq!(out.len(), 2);
    }

    #[test]
    fn ranks_healthy_udp_above_dead_http() {
        let candidates = vec![
            "http://dead.example:80/announce".into(),
            "udp://fast.example:6969/announce".into(),
        ];
        let health = vec![
            TrackerHealth {
                url: "http://dead.example:80/announce".into(),
                success_count: 0,
                fail_count: 8,
                median_rtt_ms: 1500.0,
                avg_peers_returned: 0.0,
                last_seen_ms: 0,
            },
            TrackerHealth {
                url: "udp://fast.example:6969/announce".into(),
                success_count: 10,
                fail_count: 0,
                median_rtt_ms: 45.0,
                avg_peers_returned: 80.0,
                last_seen_ms: 0,
            },
        ];
        let ranked = rank_trackers(candidates, &health);
        assert_eq!(ranked[0], "udp://fast.example:6969/announce");
    }
}

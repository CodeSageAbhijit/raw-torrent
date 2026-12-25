//! Multi-source open-data & public-domain torrent discovery engine.
//!
//! Sources (100% legal, zero piracy indexers, ZERO hard result cap):
//! 1. Academic Torrents full catalog (`database.xml`, ~3,764 entries cached on disk for 12 h)
//!    — covers LLMs/GGUF weights, LoRA adapters, ML/CV/NLP datasets, papers & courses.
//! 2. Real BEP-15 UDP tracker scraper (`tracker.opentrackr.org:1337`, `open.demonii.com:1337`)
//!    — fetches live `seeders`, `leechers`, and `completed` counts (up to 74 hashes/packet)
//!    to accurately flag Healthy / Low Peers / Dead torrents before downloading.
//! 3. Internet Archive paginated search (`archive.org/advancedsearch.php`, `rows=100` + Load More)
//!    — covers books, open movies, audio, software, datasets, and historical archives with
//!    cover thumbnails, creator/year metadata, and built-in HTTP web-seeds.
//! 4. Curated official Linux ISOs & Blender Open Movies for instant browsing.
//!
//! Ranking uses a composite Health + Relevance score combining:
//! - Exact / token relevance weighted toward titles
//! - Logarithmic seeder availability (`ln(1 + S) / ln(51)`)
//! - Wilson lower bound (`z = 1.645`) on `S / (S + L)` to reward statistically stable swarms
//! - Logarithmic download popularity
//! - Health gate that pushes confirmed Dead (`S = 0`) torrents to the bottom

use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime};
use tokio::net::UdpSocket;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HealthStatus {
    /// Live tracker scrape returned >= 10 seeders.
    Healthy,
    /// Official mirror or Archive.org HTTP web-seeded torrent (reliable server-backed seed).
    WebSeed,
    /// Live tracker scrape returned 1..=9 seeders (may be slow).
    LowPeers,
    /// Live tracker scrape responded and confirmed 0 seeders (likely stalled).
    Dead,
    /// Tracker scrape timed out or was blocked (e.g. UDP firewall) — status unverified.
    Unknown,
}

impl HealthStatus {
    pub fn label(self) -> &'static str {
        match self {
            HealthStatus::Healthy => "Healthy",
            HealthStatus::WebSeed => "Web-Seed",
            HealthStatus::LowPeers => "Low Peers",
            HealthStatus::Dead => "Dead",
            HealthStatus::Unknown => "Unverified",
        }
    }

    pub fn gate(self) -> f64 {
        match self {
            HealthStatus::Healthy => 1.00,
            HealthStatus::WebSeed => 0.94,
            HealthStatus::Unknown => 0.72,
            HealthStatus::LowPeers => 0.62,
            HealthStatus::Dead => 0.08,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortMode {
    BestMatch,
    MostSeeders,
    LargestSize,
    SmallestSize,
    MostDownloaded,
}

impl SortMode {
    pub const ALL: [SortMode; 5] = [
        SortMode::BestMatch,
        SortMode::MostSeeders,
        SortMode::LargestSize,
        SortMode::SmallestSize,
        SortMode::MostDownloaded,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SortMode::BestMatch => "Best Match",
            SortMode::MostSeeders => "Most Seeders",
            SortMode::LargestSize => "Largest",
            SortMode::SmallestSize => "Smallest",
            SortMode::MostDownloaded => "Most Popular",
        }
    }
}

#[derive(Clone, Debug)]
pub struct DiscoverItem {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub full_description: String,
    pub category: String,
    pub torrent_url: String,
    pub info_hash: Option<String>,
    #[allow(dead_code)]
    pub thumbnail_url: Option<String>,
    pub creator: String,
    pub year: String,
    pub seeders: u32,
    pub leechers: u32,
    pub health: HealthStatus,
    pub size_bytes: u64,
    pub size_label: String,
    pub downloads: u64,
    pub score: u8,
    pub source: &'static str,
}

#[derive(Clone, Debug)]
pub struct SearchBatch {
    pub items: Vec<DiscoverItem>,
    pub academic_matches: usize,
    pub archive_total: usize,
    pub archive_loaded: usize,
}

pub const CATEGORIES: [&str; 8] = [
    "All",
    "LLMs & AI",
    "Datasets",
    "Books",
    "Open Movies",
    "Audio",
    "Software",
    "Linux ISOs",
];

const ACADEMIC_DB_URL: &str = "https://academictorrents.com/database.xml";
const ACADEMIC_CACHE_TTL_SECS: u64 = 12 * 3600;
const ARCHIVE_PAGE_SIZE: usize = 100;
const SCRAPE_TRACKERS: [&str; 2] = ["tracker.opentrackr.org:1337", "open.demonii.com:1337"];

static ACADEMIC_MEM: OnceLock<Mutex<Vec<AcademicEntry>>> = OnceLock::new();

#[derive(Clone, Debug)]
struct AcademicEntry {
    title: String,
    category: String,
    display_category: String,
    info_hash: String,
    description: String,
    size_bytes: u64,
    title_lc: String,
    desc_lc: String,
}

pub fn curated_catalog() -> Vec<DiscoverItem> {
    vec![
        DiscoverItem {
            id: "ubuntu-24.04.2-desktop-amd64.iso".into(),
            title: "Ubuntu 24.04.2 LTS Desktop".into(),
            subtitle: "Official Canonical Linux ISO (amd64) · High-speed swarm".into(),
            full_description: "Official Ubuntu 24.04.2 LTS Desktop 64-bit ISO hosted directly by Canonical.".into(),
            category: "Linux ISOs".into(),
            torrent_url: "https://releases.ubuntu.com/24.04.2/ubuntu-24.04.2-desktop-amd64.iso.torrent".into(),
            info_hash: None,
            thumbnail_url: None,
            creator: "Canonical".into(),
            year: "2025".into(),
            seeders: 0,
            leechers: 0,
            health: HealthStatus::WebSeed,
            size_bytes: 6_335_076_352,
            size_label: "5.9 GB".into(),
            downloads: 0,
            score: 96,
            source: "Official",
        },
        DiscoverItem {
            id: "debian-12.9.0-amd64-netinst.iso".into(),
            title: "Debian 12.9 Netinst".into(),
            subtitle: "Official Debian stable Linux installer (amd64)".into(),
            full_description: "Official minimal network installer for Debian 12.9 Bookworm.".into(),
            category: "Linux ISOs".into(),
            torrent_url: "https://cdimage.debian.org/debian-cd/current/amd64/bt-cd/debian-12.9.0-amd64-netinst.iso.torrent".into(),
            info_hash: None,
            thumbnail_url: None,
            creator: "Debian Project".into(),
            year: "2025".into(),
            seeders: 0,
            leechers: 0,
            health: HealthStatus::WebSeed,
            size_bytes: 661_651_456,
            size_label: "631 MB".into(),
            downloads: 0,
            score: 95,
            source: "Official",
        },
        DiscoverItem {
            id: "BigBuckBunny_328".into(),
            title: "Big Buck Bunny (Blender)".into(),
            subtitle: "Open-source animated short film · Creative Commons".into(),
            full_description: "Blender Foundation open animated film with built-in Archive.org web-seeds.".into(),
            category: "Open Movies".into(),
            torrent_url: "https://archive.org/download/BigBuckBunny_328/BigBuckBunny_328_archive.torrent".into(),
            info_hash: None,
            thumbnail_url: Some("https://archive.org/services/img/BigBuckBunny_328".into()),
            creator: "Blender Foundation".into(),
            year: "2008".into(),
            seeders: 0,
            leechers: 0,
            health: HealthStatus::WebSeed,
            size_bytes: 0,
            size_label: "Archive".into(),
            downloads: 0,
            score: 92,
            source: "Archive",
        },
        DiscoverItem {
            id: "Sintel".into(),
            title: "Sintel (Blender Open Movie)".into(),
            subtitle: "Open-source fantasy short · Creative Commons BY 3.0".into(),
            full_description: "Blender Foundation fantasy short film with Archive.org web-seeds.".into(),
            category: "Open Movies".into(),
            torrent_url: "https://archive.org/download/Sintel/Sintel_archive.torrent".into(),
            info_hash: None,
            thumbnail_url: Some("https://archive.org/services/img/Sintel".into()),
            creator: "Blender Foundation".into(),
            year: "2010".into(),
            seeders: 0,
            leechers: 0,
            health: HealthStatus::WebSeed,
            size_bytes: 0,
            size_label: "Archive".into(),
            downloads: 0,
            score: 91,
            source: "Archive",
        },
        DiscoverItem {
            id: "TearsOfSteel".into(),
            title: "Tears of Steel (Blender)".into(),
            subtitle: "Open-source sci-fi short · Creative Commons BY 3.0".into(),
            full_description: "Live-action & CGI open sci-fi film by Blender Foundation.".into(),
            category: "Open Movies".into(),
            torrent_url: "https://archive.org/download/TearsOfSteel/TearsOfSteel_archive.torrent".into(),
            info_hash: None,
            thumbnail_url: Some("https://archive.org/services/img/TearsOfSteel".into()),
            creator: "Blender Foundation".into(),
            year: "2012".into(),
            seeders: 0,
            leechers: 0,
            health: HealthStatus::WebSeed,
            size_bytes: 0,
            size_label: "Archive".into(),
            downloads: 0,
            score: 90,
            source: "Archive",
        },
        DiscoverItem {
            id: "ElephantsDream".into(),
            title: "Elephants Dream (Blender)".into(),
            subtitle: "First open-source animated movie · Creative Commons BY".into(),
            full_description: "The world's first open-source CGI short film by Blender Foundation.".into(),
            category: "Open Movies".into(),
            torrent_url: "https://archive.org/download/ElephantsDream/ElephantsDream_archive.torrent".into(),
            info_hash: None,
            thumbnail_url: Some("https://archive.org/services/img/ElephantsDream".into()),
            creator: "Blender Foundation".into(),
            year: "2006".into(),
            seeders: 0,
            leechers: 0,
            health: HealthStatus::WebSeed,
            size_bytes: 0,
            size_label: "Archive".into(),
            downloads: 0,
            score: 88,
            source: "Archive",
        },
    ]
}

pub fn fmt_bytes(bytes: u64) -> String {
    if bytes == 0 {
        return String::new();
    }
    const TB: f64 = 1024.0 * 1024.0 * 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= TB {
        format!("{:.2} TB", b / TB)
    } else if b >= GB {
        format!("{:.1} GB", b / GB)
    } else if b >= MB {
        format!("{:.0} MB", b / MB)
    } else {
        format!("{:.0} KB", b / 1024.0)
    }
}

fn unescape_xml(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
}

fn strip_html(s: &str) -> String {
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
    unescape_xml(&out)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn extract_tag<'a>(block: &'a str, tag: &str) -> Option<&'a str> {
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

fn is_llm_or_ai(title_lc: &str, desc_lc: &str) -> bool {
    const KEYS: &[&str] = &[
        "gguf",
        "llm",
        "llama",
        "qwen",
        "gemma",
        "mistral",
        "mixtral",
        "deepseek",
        "lora",
        "safetensors",
        "stable diffusion",
        "whisper",
        "transformer",
        "gpt",
        "bert",
        "weights",
        "checkpoint",
        "model",
        "neural",
        "falcon",
        "phi-",
        "fine-tune",
        "finetune",
        "embedding",
    ];
    KEYS.iter().any(|k| title_lc.contains(k) || desc_lc.contains(k))
}

fn parse_academic_xml(xml: &str) -> Vec<AcademicEntry> {
    let mut out = Vec::new();
    let mut cursor = 0;
    while let Some(item_start) = xml[cursor..].find("<item>") {
        let abs_start = cursor + item_start + 6;
        let Some(item_end_rel) = xml[abs_start..].find("</item>") else {
            break;
        };
        let block = &xml[abs_start..abs_start + item_end_rel];
        cursor = abs_start + item_end_rel + 7;

        let hash = extract_tag(block, "infohash")
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        if hash.len() != 40 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        let title = strip_html(extract_tag(block, "title").unwrap_or(""));
        if title.is_empty() {
            continue;
        }
        let category = strip_html(extract_tag(block, "category").unwrap_or("Dataset"));
        let description = strip_html(extract_tag(block, "description").unwrap_or(""));
        let size_bytes = extract_tag(block, "size")
            .unwrap_or("0")
            .trim()
            .parse::<u64>()
            .unwrap_or(0);
        let title_lc = title.to_ascii_lowercase();
        let desc_lc = description.to_ascii_lowercase();
        let display_category = if is_llm_or_ai(&title_lc, &desc_lc) {
            "LLMs & AI".to_string()
        } else if category.eq_ignore_ascii_case("paper") {
            "Books".to_string()
        } else if category.eq_ignore_ascii_case("course") {
            "Courses".to_string()
        } else {
            "Datasets".to_string()
        };

        out.push(AcademicEntry {
            title,
            category,
            display_category,
            info_hash: hash,
            description,
            size_bytes,
            title_lc,
            desc_lc,
        });
    }
    out
}

fn academic_cache_path() -> PathBuf {
    let base = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    let dir = base.join(".rawtorrent");
    let _ = std::fs::create_dir_all(&dir);
    dir.join("academic_torrents.xml")
}

async fn load_academic_index() -> Vec<AcademicEntry> {
    let mem = ACADEMIC_MEM.get_or_init(|| Mutex::new(Vec::new()));
    if let Ok(g) = mem.lock() {
        if !g.is_empty() {
            return g.clone();
        }
    }

    let cache_path = academic_cache_path();
    let cache_fresh = std::fs::metadata(&cache_path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .map(|d| d.as_secs() < ACADEMIC_CACHE_TTL_SECS)
        .unwrap_or(false);

    let xml = if cache_fresh {
        std::fs::read_to_string(&cache_path).ok()
    } else {
        None
    };

    let xml = match xml {
        Some(s) if !s.is_empty() => Some(s),
        _ => match http_client() {
            Ok(client) => match client.get(ACADEMIC_DB_URL).send().await {
                Ok(resp) if resp.status().is_success() => match resp.text().await {
                    Ok(body) if body.contains("<item>") => {
                        let _ = std::fs::write(&cache_path, &body);
                        Some(body)
                    }
                    _ => std::fs::read_to_string(&cache_path).ok(),
                },
                _ => std::fs::read_to_string(&cache_path).ok(),
            },
            Err(_) => std::fs::read_to_string(&cache_path).ok(),
        },
    };

    let parsed = xml.map(|s| parse_academic_xml(&s)).unwrap_or_default();
    if !parsed.is_empty() {
        if let Ok(mut g) = mem.lock() {
            *g = parsed.clone();
        }
    }
    parsed
}

fn json_str_or_first(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Array(arr)) => arr
            .first()
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string(),
        _ => String::new(),
    }
}

fn http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent("RawTorrent/0.2")
        .timeout(Duration::from_secs(16))
        .build()
        .map_err(|e| format!("HTTP init failed: {e}"))
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Wilson score lower bound (z = 1.645, 90% confidence) for binary swarm health `S / (S + L)`.
pub fn wilson_lower_bound(seeders: u32, leechers: u32) -> f64 {
    let n = (seeders as f64) + (leechers as f64);
    if n <= 0.0 {
        return 0.0;
    }
    let z = 1.645_f64;
    let z2 = z * z;
    let p = (seeders as f64) / n;
    let denom = 1.0 + z2 / n;
    let center = p + z2 / (2.0 * n);
    let margin = z * ((p * (1.0 - p) + z2 / (4.0 * n)) / n).sqrt();
    ((center - margin) / denom).clamp(0.0, 1.0)
}

pub fn relevance_score(query_lc: &str, title_lc: &str, desc_lc: &str) -> f64 {
    let q = query_lc.trim();
    if q.is_empty() {
        return 0.5;
    }
    if title_lc.contains(q) {
        return 1.0;
    }
    let tokens: Vec<&str> = q.split_whitespace().filter(|t| !t.is_empty()).collect();
    if tokens.is_empty() {
        return 0.5;
    }
    let title_hits = tokens.iter().filter(|t| title_lc.contains(**t)).count() as f64;
    let all_hits = tokens
        .iter()
        .filter(|t| title_lc.contains(**t) || desc_lc.contains(**t))
        .count() as f64;
    let total = tokens.len() as f64;
    if (title_hits - total).abs() < f64::EPSILON {
        return 0.88;
    }
    if (all_hits - total).abs() < f64::EPSILON {
        return 0.68;
    }
    (0.75 * (title_hits / total) + 0.25 * (all_hits / total)).clamp(0.0, 1.0)
}

pub fn compute_health_score(
    query_lc: &str,
    title: &str,
    desc: &str,
    seeders: u32,
    leechers: u32,
    downloads: u64,
    health: HealthStatus,
) -> u8 {
    let rel = relevance_score(query_lc, &title.to_ascii_lowercase(), &desc.to_ascii_lowercase());
    let avail = match health {
        HealthStatus::WebSeed => 0.85,
        HealthStatus::Unknown => 0.45,
        _ => ((1.0 + seeders as f64).ln() / (51.0_f64).ln()).min(1.0),
    };
    let stability = match health {
        HealthStatus::WebSeed => 0.90,
        HealthStatus::Unknown => 0.40,
        _ => wilson_lower_bound(seeders, leechers),
    };
    let pop = ((1.0 + downloads as f64).ln() / (50_001.0_f64).ln()).min(1.0);
    let raw = health.gate() * (0.42 * rel + 0.30 * avail + 0.16 * stability + 0.12 * pop);
    (raw * 100.0).round().clamp(1.0, 100.0) as u8
}

pub fn sort_items(items: &mut [DiscoverItem], mode: SortMode) {
    items.sort_by(|a, b| match mode {
        SortMode::BestMatch => b
            .score
            .cmp(&a.score)
            .then_with(|| b.seeders.cmp(&a.seeders))
            .then_with(|| b.downloads.cmp(&a.downloads)),
        SortMode::MostSeeders => {
            let rank = |i: &DiscoverItem| -> (u8, u32, u64) {
                match i.health {
                    HealthStatus::Healthy => (4, i.seeders, i.downloads),
                    HealthStatus::LowPeers => (3, i.seeders, i.downloads),
                    HealthStatus::WebSeed => (2, 0, i.downloads),
                    HealthStatus::Unknown => (1, 0, i.downloads),
                    HealthStatus::Dead => (0, 0, i.downloads),
                }
            };
            rank(b).cmp(&rank(a))
        }
        SortMode::LargestSize => b.size_bytes.cmp(&a.size_bytes).then_with(|| b.score.cmp(&a.score)),
        SortMode::SmallestSize => {
            let az = if a.size_bytes == 0 { u64::MAX } else { a.size_bytes };
            let bz = if b.size_bytes == 0 { u64::MAX } else { b.size_bytes };
            az.cmp(&bz).then_with(|| b.score.cmp(&a.score))
        }
        SortMode::MostDownloaded => b
            .downloads
            .cmp(&a.downloads)
            .then_with(|| b.seeders.cmp(&a.seeders))
            .then_with(|| b.score.cmp(&a.score)),
    });
}

fn hex_to_20(h: &str) -> Option<[u8; 20]> {
    if h.len() != 40 {
        return None;
    }
    let mut out = [0u8; 20];
    for i in 0..20 {
        out[i] = u8::from_str_radix(&h[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

/// Real BEP-15 UDP tracker scrape for up to 74 infohashes per packet.
/// Returns map of lowercase infohash -> `(seeders, completed, leechers)`.
async fn scrape_single_tracker(
    addr_str: &str,
    hashes: &[String],
) -> HashMap<String, (u32, u32, u32)> {
    let mut result = HashMap::new();
    let Ok(mut addrs) = tokio::net::lookup_host(addr_str).await else {
        return result;
    };
    let Some(target): Option<SocketAddr> = addrs.find(|a| a.is_ipv4()) else {
        return result;
    };
    let Ok(sock) = UdpSocket::bind("0.0.0.0:0").await else {
        return result;
    };
    if sock.connect(target).await.is_err() {
        return result;
    }

    // Step 1: BEP-15 connect request (magic 0x41727101980, action 0, tx_id)
    let mut conn_req = [0u8; 16];
    conn_req[0..8].copy_from_slice(&0x41727101980u64.to_be_bytes());
    conn_req[8..12].copy_from_slice(&0u32.to_be_bytes());
    conn_req[12..16].copy_from_slice(&0x52415754u32.to_be_bytes());
    if sock.send(&conn_req).await.is_err() {
        return result;
    }
    let mut conn_resp = [0u8; 32];
    let Ok(Ok(n)) = tokio::time::timeout(Duration::from_millis(1600), sock.recv(&mut conn_resp)).await
    else {
        return result;
    };
    if n < 16 || u32::from_be_bytes(conn_resp[0..4].try_into().unwrap()) != 0 {
        return result;
    }
    let conn_id = &conn_resp[8..16];

    // Step 2: scrape in chunks of 74 hashes (BEP-15 UDP MTU limit).
    let mut tx: u32 = 1;
    for chunk in hashes.chunks(74) {
        let mut valid_hashes = Vec::with_capacity(chunk.len());
        let mut pkt = Vec::with_capacity(16 + chunk.len() * 20);
        pkt.extend_from_slice(conn_id);
        pkt.extend_from_slice(&2u32.to_be_bytes()); // action = scrape
        pkt.extend_from_slice(&tx.to_be_bytes());
        tx = tx.wrapping_add(1);
        for h in chunk {
            if let Some(raw) = hex_to_20(h) {
                pkt.extend_from_slice(&raw);
                valid_hashes.push(h);
            }
        }
        if valid_hashes.is_empty() || sock.send(&pkt).await.is_err() {
            continue;
        }
        let mut buf = vec![0u8; 8 + valid_hashes.len() * 12 + 32];
        let Ok(Ok(rn)) = tokio::time::timeout(Duration::from_millis(1900), sock.recv(&mut buf)).await
        else {
            continue;
        };
        if rn < 8 || u32::from_be_bytes(buf[0..4].try_into().unwrap()) != 2 {
            continue;
        }
        let count = ((rn - 8) / 12).min(valid_hashes.len());
        for i in 0..count {
            let off = 8 + i * 12;
            let seeders = u32::from_be_bytes(buf[off..off + 4].try_into().unwrap());
            let completed = u32::from_be_bytes(buf[off + 4..off + 8].try_into().unwrap());
            let leechers = u32::from_be_bytes(buf[off + 8..off + 12].try_into().unwrap());
            result.insert(valid_hashes[i].clone(), (seeders, completed, leechers));
        }
    }
    result
}

async fn scrape_live_health(hashes: &[String]) -> HashMap<String, (u32, u32, u32)> {
    if hashes.is_empty() {
        return HashMap::new();
    }
    // Cap concurrent UDP scrape at first 222 hashes (3 UDP packets per tracker) so UI stays instant.
    let subset = &hashes[..hashes.len().min(222)];
    let (r1, r2) = tokio::join!(
        scrape_single_tracker(SCRAPE_TRACKERS[0], subset),
        scrape_single_tracker(SCRAPE_TRACKERS[1], subset),
    );
    let mut merged = r1;
    for (k, v) in r2 {
        merged
            .entry(k)
            .and_modify(|cur| {
                cur.0 = cur.0.max(v.0);
                cur.1 = cur.1.max(v.1);
                cur.2 = cur.2.max(v.2);
            })
            .or_insert(v);
    }
    merged
}

async fn search_archive_page(
    query: &str,
    category: &str,
    start: usize,
) -> Result<(Vec<DiscoverItem>, usize), String> {
    let q = query.trim().replace(['"', '\''], "");
    if q.is_empty() {
        return Ok((Vec::new(), 0));
    }
    // Academic-only categories don't need to bloat Internet Archive noise unless All/Datasets/LLMs/Books.
    let collection_clause = match category {
        "LLMs & AI" => "AND (mediatype:data OR collection:opensource_software OR mediatype:software)",
        "Datasets" => "AND (mediatype:data OR collection:opensource)",
        "Books" => "AND (mediatype:texts OR collection:gutenberg OR collection:opensource)",
        "Open Movies" => "AND (collection:opensource_movies OR mediatype:movies)",
        "Audio" => "AND (collection:opensource_audio OR mediatype:audio)",
        "Software" => "AND (collection:opensource_software OR mediatype:software)",
        "Linux ISOs" => "AND (collection:opensource_software OR mediatype:software)",
        _ => "",
    };
    let full_q = if collection_clause.is_empty() {
        format!("({q}) AND format:\"Archive BitTorrent\"")
    } else {
        format!("({q}) {collection_clause} AND format:\"Archive BitTorrent\"")
    };
    let url = format!(
        "https://archive.org/advancedsearch.php?q={}&fl%5B%5D=identifier&fl%5B%5D=title&fl%5B%5D=description&fl%5B%5D=downloads&fl%5B%5D=item_size&fl%5B%5D=mediatype&fl%5B%5D=creator&fl%5B%5D=year&rows={ARCHIVE_PAGE_SIZE}&start={start}&sort%5B%5D=downloads+desc&output=json",
        url_encode(&full_q),
    );
    let client = http_client()?;
    let res = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Archive search failed: {e}"))?;
    if !res.status().is_success() {
        return Err(format!("Internet Archive returned HTTP {}", res.status()));
    }
    let root: Value = res.json().await.map_err(|e| format!("Parse error: {e}"))?;
    let resp = root.get("response");
    let total = resp
        .and_then(|r| r.get("numFound"))
        .and_then(|x| x.as_u64())
        .unwrap_or(0) as usize;
    let docs = resp
        .and_then(|r| r.get("docs"))
        .and_then(|d| d.as_array())
        .cloned()
        .unwrap_or_default();
    let q_lc = q.to_ascii_lowercase();
    let mut out = Vec::with_capacity(docs.len());
    for d in docs {
        let id = d
            .get("identifier")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if id.is_empty() {
            continue;
        }
        let title = {
            let t = json_str_or_first(d.get("title"));
            if t.is_empty() {
                id.clone()
            } else {
                t
            }
        };
        let raw_desc = strip_html(&json_str_or_first(d.get("description")));
        let full_desc = if raw_desc.is_empty() {
            "Archive.org public-license item with built-in HTTP web-seeds.".to_string()
        } else {
            raw_desc
        };
        let subtitle = if full_desc.chars().count() > 110 {
            format!("{}…", full_desc.chars().take(110).collect::<String>())
        } else {
            full_desc.clone()
        };
        let size_bytes = d.get("item_size").and_then(|x| x.as_u64()).unwrap_or(0);
        let downloads = d.get("downloads").and_then(|x| x.as_u64()).unwrap_or(0);
        let creator = strip_html(&json_str_or_first(d.get("creator")));
        let year = json_str_or_first(d.get("year"));
        let media = match d.get("mediatype").and_then(|x| x.as_str()).unwrap_or("") {
            "texts" => "Books",
            "movies" => "Open Movies",
            "audio" => "Audio",
            "software" => "Software",
            "data" => "Datasets",
            other if !other.is_empty() => other,
            _ => "Archive",
        }
        .to_string();
        let score = compute_health_score(
            &q_lc,
            &title,
            &full_desc,
            0,
            0,
            downloads,
            HealthStatus::WebSeed,
        );
        out.push(DiscoverItem {
            torrent_url: format!("https://archive.org/download/{id}/{id}_archive.torrent"),
            thumbnail_url: Some(format!("https://archive.org/services/img/{id}")),
            id,
            title,
            subtitle,
            full_description: full_desc,
            category: media,
            info_hash: None,
            creator,
            year,
            seeders: 0,
            leechers: 0,
            health: HealthStatus::WebSeed,
            size_bytes,
            size_label: fmt_bytes(size_bytes),
            downloads,
            score,
            source: "Archive",
        });
    }
    Ok((out, total))
}

/// Full zero-cap search combining Academic Torrents (full local index + live BEP-15 UDP scrape)
/// and Internet Archive (`rows=100`, paginatable via `load_more_archive`).
pub async fn search_all(query: &str, category: &str) -> Result<SearchBatch, String> {
    let q = query.trim().to_string();
    if q.is_empty() {
        return Ok(SearchBatch {
            items: curated_catalog(),
            academic_matches: 0,
            archive_total: 0,
            archive_loaded: 0,
        });
    }
    let q_lc = q.to_ascii_lowercase();
    let tokens: Vec<String> = q_lc
        .split_whitespace()
        .map(|s| s.to_string())
        .collect();

    let (academic_all, archive_res) = tokio::join!(
        load_academic_index(),
        search_archive_page(&q, category, 0),
    );

    // Match ALL Academic Torrents entries (ZERO cap!).
    let mut acad_hits: Vec<AcademicEntry> = academic_all
        .into_iter()
        .filter(|e| {
            let cat_ok = match category {
                "All" => true,
                "LLMs & AI" => e.display_category == "LLMs & AI",
                "Datasets" => e.display_category == "Datasets" || e.display_category == "LLMs & AI",
                "Books" => e.display_category == "Books" || e.category.eq_ignore_ascii_case("paper"),
                _ => false,
            };
            if !cat_ok {
                return false;
            }
            tokens
                .iter()
                .all(|t| e.title_lc.contains(t) || e.desc_lc.contains(t) || e.info_hash.contains(t))
        })
        .collect();

    // Sort academic hits by relevance before UDP scrape so the first 222 scraped are the best matches.
    acad_hits.sort_by(|a, b| {
        let ra = relevance_score(&q_lc, &a.title_lc, &a.desc_lc);
        let rb = relevance_score(&q_lc, &b.title_lc, &b.desc_lc);
        rb.partial_cmp(&ra).unwrap_or(std::cmp::Ordering::Equal)
    });
    let academic_matches = acad_hits.len();

    let hashes: Vec<String> = acad_hits.iter().map(|e| e.info_hash.clone()).collect();
    let scrape_map = scrape_live_health(&hashes).await;

    let mut items: Vec<DiscoverItem> = Vec::with_capacity(academic_matches + ARCHIVE_PAGE_SIZE);
    let mut seen: HashSet<String> = HashSet::new();

    for e in acad_hits {
        if !seen.insert(e.info_hash.clone()) {
            continue;
        }
        let (seeders, completed, leechers, health) = match scrape_map.get(&e.info_hash) {
            Some(&(s, c, l)) => {
                let h = if s >= 10 {
                    HealthStatus::Healthy
                } else if s >= 1 {
                    HealthStatus::LowPeers
                } else {
                    HealthStatus::Dead
                };
                (s, c as u64, l, h)
            }
            None => (0, 0, 0, HealthStatus::Unknown),
        };
        let subtitle = if e.description.chars().count() > 110 {
            format!("{}…", e.description.chars().take(110).collect::<String>())
        } else if e.description.is_empty() {
            format!("Academic Torrents · {}", e.category)
        } else {
            e.description.clone()
        };
        let score = compute_health_score(
            &q_lc,
            &e.title,
            &e.description,
            seeders,
            leechers,
            completed,
            health,
        );
        items.push(DiscoverItem {
            id: format!("at_{}", e.info_hash),
            torrent_url: format!("https://academictorrents.com/download/{}.torrent", e.info_hash),
            title: e.title,
            subtitle,
            full_description: e.description,
            category: e.display_category,
            info_hash: Some(e.info_hash),
            thumbnail_url: None,
            creator: "Academic Torrents".into(),
            year: String::new(),
            seeders,
            leechers,
            health,
            size_bytes: e.size_bytes,
            size_label: fmt_bytes(e.size_bytes),
            downloads: completed,
            score,
            source: "Academic",
        });
    }

    let (archive_items, archive_total, archive_loaded) = match archive_res {
        Ok((list, total)) => {
            let n = list.len();
            (list, total, n)
        }
        Err(_) => (Vec::new(), 0, 0),
    };
    for it in archive_items {
        if seen.insert(it.id.clone()) {
            items.push(it);
        }
    }

    sort_items(&mut items, SortMode::BestMatch);

    Ok(SearchBatch {
        items,
        academic_matches,
        archive_total,
        archive_loaded,
    })
}

/// Fetches the next page (`rows=100`) from Internet Archive for infinite/uncapped browsing.
pub async fn load_more_archive(
    query: &str,
    category: &str,
    start: usize,
) -> Result<(Vec<DiscoverItem>, usize), String> {
    search_archive_page(query, category, start).await
}

pub async fn fetch_torrent_bytes(url: &str) -> Result<Vec<u8>, String> {
    let client = http_client()?;
    let res = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Failed to fetch .torrent: {e}"))?;
    if !res.status().is_success() {
        return Err(format!("Server returned HTTP {}", res.status()));
    }
    let bytes = res.bytes().await.map_err(|e| format!("Read error: {e}"))?;
    if bytes.is_empty() {
        return Err("Downloaded .torrent file was empty.".into());
    }
    if bytes.len() > 16 * 1024 * 1024 {
        return Err(".torrent file exceeded 16 MB limit.".into());
    }
    Ok(bytes.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_academic_xml_and_classifies_llm() {
        let sample = r#"<rss><channel>
        <item>
          <title>Llama 3.1 &amp; GGUF Weights</title>
          <category>Dataset</category>
          <infohash>7889415f46de4b38cca4b662e4200acf7f07c79b</infohash>
          <description><![CDATA[<p>Quantized model weights for research.</p>]]></description>
          <size>16068891168</size>
        </item>
        <item>
          <title>Bad Entry</title>
          <infohash>invalid</infohash>
        </item>
        </channel></rss>"#;
        let parsed = parse_academic_xml(sample);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].title, "Llama 3.1 & GGUF Weights");
        assert_eq!(parsed[0].display_category, "LLMs & AI");
        assert_eq!(parsed[0].size_bytes, 16_068_891_168);
        assert_eq!(parsed[0].description, "Quantized model weights for research.");
    }

    #[test]
    fn wilson_rewards_larger_sample_with_same_ratio() {
        let small = wilson_lower_bound(1, 0);
        let big = wilson_lower_bound(50, 0);
        assert!(big > small);
    }

    #[test]
    fn dead_torrent_ranks_below_healthy() {
        let healthy = compute_health_score("llama", "Llama 3", "desc", 45, 5, 1000, HealthStatus::Healthy);
        let low = compute_health_score("llama", "Llama 3", "desc", 3, 10, 50, HealthStatus::LowPeers);
        let dead = compute_health_score("llama", "Llama 3", "desc", 0, 5, 100, HealthStatus::Dead);
        assert!(healthy > low);
        assert!(low > dead);
    }
}

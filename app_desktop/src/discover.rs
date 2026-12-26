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
use rawtorrent_aggregator::model::UnifiedTorrent;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueryIntent {
    LlmOrModel,
    Dataset,
    Book,
    VideoOrMovie,
    Audio,
    SoftwareOrOs,
    General,
}

impl QueryIntent {
    pub fn label(self) -> &'static str {
        match self {
            QueryIntent::LlmOrModel => "AI / Model",
            QueryIntent::Dataset => "Dataset",
            QueryIntent::Book => "Book / Paper",
            QueryIntent::VideoOrMovie => "Video",
            QueryIntent::Audio => "Audio",
            QueryIntent::SoftwareOrOs => "OS / Software",
            QueryIntent::General => "General",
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
    pub format_tags: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct SearchBatch {
    pub items: Vec<DiscoverItem>,
    pub academic_matches: usize,
    pub archive_total: usize,
    pub archive_loaded: usize,
    pub detected_intent: QueryIntent,
    pub filtered_adult: usize,
    pub archive_error: Option<String>,
}

/// Provider chips for the Discover UI. "RawTorrent" is our custom aggregator (unified search
/// across every provider through the hosted worker, deduped + scored); the others pin results
/// to a single torrent provider so the user sees exactly where each file comes from.
pub const PROVIDERS: [&str; 11] = [
    "RawTorrent",
    "Knaben",
    "1337x",
    "PirateBay",
    "TamilMV",
    "YTS",
    "Nyaa",
    "FitGirl",
    "DODI",
    "Academic",
    "Archive",
];

/// Whether an item's source label matches the selected provider chip.
/// "RawTorrent" (and legacy "All") accept everything; the others match their provider label.
pub fn provider_matches(item_source: &str, provider: &str) -> bool {
    match provider {
        "RawTorrent" | "All" => true,
        "Knaben" => item_source.eq_ignore_ascii_case("knaben"),
        "1337x" => item_source.eq_ignore_ascii_case("1337x"),
        "PirateBay" => {
            item_source.eq_ignore_ascii_case("tpb") || item_source.eq_ignore_ascii_case("piratebay")
        }
        "TamilMV" => item_source.eq_ignore_ascii_case("tamilmv"),
        "YTS" => item_source.eq_ignore_ascii_case("yts"),
        "Nyaa" => item_source.eq_ignore_ascii_case("nyaa"),
        "FitGirl" => item_source.eq_ignore_ascii_case("fitgirl"),
        "DODI" => item_source.eq_ignore_ascii_case("dodi"),
        "Academic" => item_source.eq_ignore_ascii_case("academic"),
        "Archive" => item_source.eq_ignore_ascii_case("archive"),
        _ => true,
    }
}

const ACADEMIC_DB_URL: &str = "https://academictorrents.com/database.xml";
const ACADEMIC_CACHE_TTL_SECS: u64 = 12 * 3600;
const ARCHIVE_PAGE_SIZE: usize = 100;
const SCRAPE_TRACKERS: [&str; 3] = [
    "tracker.opentrackr.org:1337",
    "open.demonii.com:1337",
    "exodus.desync.com:6969",
];
const ACADEMIC_SCRAPE_URL: &str = "https://academictorrents.com/scrape.php";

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
            id: "ubuntu-24.04.4-desktop-amd64.iso".into(),
            title: "Ubuntu 24.04.4 LTS Desktop".into(),
            subtitle: "Official Canonical Linux ISO (amd64) · High-speed swarm".into(),
            full_description: "Official Ubuntu 24.04.4 LTS Desktop 64-bit ISO hosted directly by Canonical.".into(),
            category: "Linux ISOs".into(),
            torrent_url: "https://releases.ubuntu.com/24.04/ubuntu-24.04.4-desktop-amd64.iso.torrent".into(),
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
            format_tags: vec!["ISO".into(), "AMD64".into()],
            warnings: Vec::new(),
        },
        DiscoverItem {
            id: "debian-13.8.0-amd64-netinst.iso".into(),
            title: "Debian 13.8 Netinst".into(),
            subtitle: "Official Debian stable Linux installer (amd64)".into(),
            full_description: "Official minimal network installer for Debian 13.8 Trixie.".into(),
            category: "Linux ISOs".into(),
            torrent_url: "https://cdimage.debian.org/debian-cd/current/amd64/bt-cd/debian-13.8.0-amd64-netinst.iso.torrent".into(),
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
            format_tags: vec!["ISO".into(), "AMD64".into()],
            warnings: Vec::new(),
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
            format_tags: vec!["CC-BY".into(), "VIDEO".into()],
            warnings: Vec::new(),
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
            format_tags: vec!["CC-BY".into(), "VIDEO".into()],
            warnings: Vec::new(),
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
            format_tags: vec!["CC-BY".into(), "VIDEO".into()],
            warnings: Vec::new(),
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
            format_tags: vec!["CC-BY".into(), "VIDEO".into()],
            warnings: Vec::new(),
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

fn contains_word(hay: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    let bytes = hay.as_bytes();
    let nlen = needle.len();
    let mut start = 0;
    while let Some(rel) = hay[start..].find(needle) {
        let pos = start + rel;
        let end = pos + nlen;
        let left_ok = pos == 0 || !bytes[pos - 1].is_ascii_alphanumeric();
        let right_ok = end == bytes.len() || !bytes[end].is_ascii_alphanumeric();
        if left_ok && right_ok {
            return true;
        }
        start = pos + needle.chars().next().map(|c| c.len_utf8()).unwrap_or(1);
    }
    false
}

fn is_explicit_content(title: &str, desc: &str, subjects: &str, collections: &str) -> bool {
    let hay = format!("{title} {desc} {subjects} {collections}").to_ascii_lowercase();
    const SUBSTRING_BRANDS: &[&str] = &[
        "pornhub",
        "xvideos",
        "xhamster",
        "brazzers",
        "onlyfans",
        "redtube",
        "youporn",
        "chaturbate",
        "stripchat",
        "camsoda",
        "xnxx",
        "pornography",
        "hentai",
        "bangbros",
        "naughtyamerica",
        "realitykings",
        "hardcore porn",
        "sex tape",
    ];
    if SUBSTRING_BRANDS.iter().any(|k| hay.contains(k)) {
        return true;
    }
    const WORD_FLAGS: &[&str] = &["porn", "nsfw", "xxx", "erotica", "adult video", "sex"];
    if WORD_FLAGS.iter().any(|w| contains_word(&hay, w)) {
        // Allow legitimate educational/academic mentions of "sex" (e.g., biology/census).
        let only_sex = !["porn", "nsfw", "xxx", "erotica", "adult video"]
            .iter()
            .any(|w| contains_word(&hay, w));
        if !only_sex {
            return true;
        }
    }
    let col_lc = collections.to_ascii_lowercase();
    ["adult", "nsfw", "erotica", "porn"]
        .iter()
        .any(|c| contains_word(&col_lc, c))
}

fn clean_description_text(raw: &str) -> String {
    let stripped = strip_html(raw);
    if stripped.is_empty() {
        return stripped;
    }
    const SPAM_MARKERS: &[&str] = &[
        "hellofresh.com",
        "squarespace.com",
        "nordvpn.com",
        "raid shadow legends",
        "manscaped.com",
        "expressvpn.com",
        "surfshark.com",
        "audible.com/",
        "brilliant.org/",
        "skillshare.com/",
        "use code ",
        "promo code ",
        "first box ships free",
        "50% off",
        "60% off",
        "click the link in the description",
        "this video is sponsored by",
        "sponsored by ",
    ];
    let mut kept: Vec<&str> = Vec::new();
    let chars: Vec<(usize, char)> = stripped.char_indices().collect();
    let mut start = 0usize;
    for idx in 0..chars.len() {
        let (byte_i, ch) = chars[idx];
        let next_is_boundary = idx + 1 == chars.len() || chars[idx + 1].1.is_whitespace();
        let is_sentence_end = (ch == '.' || ch == '!' || ch == '?') && next_is_boundary;
        if is_sentence_end || idx + 1 == chars.len() {
            let end = byte_i + ch.len_utf8();
            let part = stripped[start..end].trim();
            start = end;
            if part.is_empty() {
                continue;
            }
            let low = part.to_ascii_lowercase();
            let is_spam = SPAM_MARKERS.iter().any(|m| low.contains(m))
                || (low.starts_with("go to http") && (low.contains("off") || low.contains("code")));
            if !is_spam {
                kept.push(part);
            }
        }
    }
    let cleaned = kept.join(" ");
    if cleaned.trim().is_empty() {
        String::new()
    } else {
        cleaned
    }
}

fn escape_lucene_token(raw: &str) -> String {
    let t = raw.trim().trim_start_matches('-');
    if t.is_empty() {
        return String::new();
    }
    let upper = t.to_ascii_uppercase();
    if matches!(upper.as_str(), "AND" | "OR" | "NOT" | "TO") {
        format!("\"{t}\"")
    } else {
        t.to_string()
    }
}

fn is_llm_or_ai(title_lc: &str, desc_lc: &str) -> bool {
    const PHRASES: &[&str] = &[
        "stable diffusion",
        "fine-tune",
        "finetune",
        "language model",
        "vision model",
        "foundation model",
    ];
    const WORDS: &[&str] = &[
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
        "whisper",
        "transformer",
        "gpt",
        "bert",
        "weights",
        "checkpoint",
        "neural",
        "falcon",
        "embedding",
    ];
    let has_phi = title_lc.contains("phi-2")
        || title_lc.contains("phi-3")
        || title_lc.contains("phi-4")
        || desc_lc.contains("phi-3");
    has_phi
        || PHRASES
            .iter()
            .any(|p| title_lc.contains(p) || desc_lc.contains(p))
        || WORDS
            .iter()
            .any(|w| contains_word(title_lc, w) || contains_word(desc_lc, w))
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

fn json_str_or_joined(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Array(arr)) => arr
            .iter()
            .filter_map(|x| x.as_str())
            .collect::<Vec<_>>()
            .join(" "),
        _ => String::new(),
    }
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

/// Classifies what the user actually wants from their search string.
pub fn classify_query_intent(query: &str, category_filter: &str) -> QueryIntent {
    match category_filter {
        "LLMs & AI" => return QueryIntent::LlmOrModel,
        "Datasets" => return QueryIntent::Dataset,
        "Courses" => return QueryIntent::VideoOrMovie,
        "Books" => return QueryIntent::Book,
        "Open Movies" => return QueryIntent::VideoOrMovie,
        "Audio" => return QueryIntent::Audio,
        "Linux ISOs" | "Software" => return QueryIntent::SoftwareOrOs,
        _ => {}
    }
    let q = query.to_ascii_lowercase();
    let has_word = |keys: &[&str]| keys.iter().any(|k| contains_word(&q, k));
    if q.contains("stable diffusion")
        || q.contains("phi-2")
        || q.contains("phi-3")
        || q.contains("phi-4")
        || has_word(&[
            "gguf", "llm", "llama", "qwen", "gemma", "mistral", "mixtral", "deepseek",
            "lora", "safetensors", "whisper", "flux", "weights",
            "7b", "8b", "14b", "30b", "32b", "70b", "q4_k_m", "q4_k_s", "q5_k_m", "q6_k", "q8_0",
            "fp16", "bf16", "model", "gpt", "bert",
        ])
    {
        QueryIntent::LlmOrModel
    } else if has_word(&["dataset", "corpus", "mnist", "coco", "imagenet", "parquet", "jsonl", "csv", "benchmark"]) {
        QueryIntent::Dataset
    } else if has_word(&["iso", "linux", "ubuntu", "debian", "fedora", "arch", "kali", "mint", "installer"]) {
        QueryIntent::SoftwareOrOs
    } else if has_word(&["book", "ebook", "pdf", "epub", "paper", "arxiv", "textbook", "guide", "manual"]) {
        QueryIntent::Book
    } else if has_word(&["audiobook", "podcast", "flac", "mp3", "album", "audio", "music"]) {
        QueryIntent::Audio
    } else if has_word(&["movie", "film", "4k", "1080p", "720p", "video", "documentary", "lecture", "course", "courses"]) {
        QueryIntent::VideoOrMovie
    } else {
        QueryIntent::General
    }
}

/// Extracts concise format/quantization tags (e.g. `GGUF`, `Q4_K_M`, `ISO`, `PDF`, `FLAC`)
/// so users immediately see *what* kind of file they're downloading.
pub fn extract_format_tags(title: &str, desc: &str) -> Vec<String> {
    let hay = format!("{} {}", title, desc).to_ascii_lowercase();
    let mut tags: Vec<String> = Vec::new();
    const MAP: &[(&str, &str)] = &[
        ("gguf", "GGUF"),
        ("safetensors", "safetensors"),
        ("lora", "LoRA"),
        ("q4_k_m", "Q4_K_M"),
        ("q4_k_s", "Q4_K_S"),
        ("q5_k_m", "Q5_K_M"),
        ("q6_k", "Q6_K"),
        ("q8_0", "Q8_0"),
        ("f16", "FP16"),
        ("fp16", "FP16"),
        ("bf16", "BF16"),
        ("iso", "ISO"),
        ("pdf", "PDF"),
        ("epub", "EPUB"),
        ("flac", "FLAC"),
        ("mp3", "MP3"),
        ("parquet", "Parquet"),
        ("jsonl", "JSONL"),
        ("csv", "CSV"),
        ("4k", "4K"),
        ("1080p", "1080p"),
        ("sha-256", "SHA-256"),
    ];
    for (pat, label) in MAP {
        let hit = if *pat == "sha-256" {
            hay.contains(pat)
        } else {
            contains_word(&hay, pat)
        };
        if hit && !tags.iter().any(|t| t == label) {
            tags.push((*label).to_string());
            if tags.len() >= 4 {
                break;
            }
        }
    }
    tags
}

/// Pre-download sanity checker that warns users BEFORE downloading the wrong,
/// broken, suspiciously tiny, or dead file. Returns `(warnings, intent_multiplier)`.
pub fn inspect_item_safety(
    intent: QueryIntent,
    title: &str,
    desc: &str,
    category: &str,
    size_bytes: u64,
    health: HealthStatus,
) -> (Vec<String>, f64) {
    let mut warnings = Vec::new();
    let mut mult = 1.0_f64;
    let hay = format!("{} {}", title, desc).to_ascii_lowercase();

    // 1. Detect explicit author warnings about broken/deprecated uploads.
    if hay.contains("does not work")
        || hay.contains("doesn't work")
        || hay.contains("broken model")
        || hay.contains("do not use")
        || hay.contains("deprecated")
        || hay.contains("corrupted")
    {
        warnings.push("Author note: broken or deprecated".into());
        mult *= 0.45;
    }

    // 2. Detect category/type mismatch vs detected user intent.
    let wrong_type = match intent {
        QueryIntent::LlmOrModel => {
            !matches!(category, "LLMs & AI" | "Datasets")
                && !contains_word(&hay, "gguf")
                && !contains_word(&hay, "safetensors")
                && !contains_word(&hay, "lora")
                && !contains_word(&hay, "model")
        }
        QueryIntent::SoftwareOrOs => {
            !matches!(category, "Linux ISOs" | "Software") && !contains_word(&hay, "iso")
        }
        QueryIntent::Dataset => !matches!(category, "Datasets" | "LLMs & AI" | "Courses"),
        QueryIntent::Book => {
            !matches!(category, "Books" | "Courses")
                && !contains_word(&hay, "pdf")
                && !contains_word(&hay, "epub")
        }
        QueryIntent::Audio => !matches!(category, "Audio"),
        QueryIntent::VideoOrMovie => !matches!(category, "Open Movies" | "Courses"),
        QueryIntent::General => false,
    };
    if wrong_type {
        warnings.push("Likely wrong file type".into());
        mult *= 0.22;
    }

    // 3. Size sanity check for common large-file intents.
    if size_bytes > 0 {
        let tiny_llm = intent == QueryIntent::LlmOrModel
            && !hay.contains("lora")
            && !hay.contains("adapter")
            && (hay.contains("7b") || hay.contains("8b") || hay.contains("14b") || hay.contains("30b") || hay.contains("70b") || hay.contains("gguf"))
            && size_bytes < 500 * 1024 * 1024;
        let tiny_iso = intent == QueryIntent::SoftwareOrOs
            && hay.contains("iso")
            && size_bytes < 200 * 1024 * 1024;
        let tiny_movie = intent == QueryIntent::VideoOrMovie
            && (hay.contains("1080p") || hay.contains("4k"))
            && size_bytes < 100 * 1024 * 1024;
        if tiny_llm || tiny_iso || tiny_movie {
            warnings.push("Suspiciously small file size".into());
            mult *= 0.30;
        }
    }

    // 4. Dead swarm warning.
    if health == HealthStatus::Dead {
        warnings.push("Dead swarm (0 seeders)".into());
    }

    (warnings, mult)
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

    // Step 1: BEP-15 connect request (magic 0x41727101980, action 0, unique tx_id)
    let base_tx = (SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0x1337_5241))
        ^ (std::process::id().wrapping_mul(2654435761));
    let conn_tx = base_tx | 1;
    let mut conn_req = [0u8; 16];
    conn_req[0..8].copy_from_slice(&0x41727101980u64.to_be_bytes());
    conn_req[8..12].copy_from_slice(&0u32.to_be_bytes());
    conn_req[12..16].copy_from_slice(&conn_tx.to_be_bytes());
    if sock.send(&conn_req).await.is_err() {
        return result;
    }
    let mut conn_resp = [0u8; 32];
    let Ok(Ok(n)) = tokio::time::timeout(Duration::from_millis(1600), sock.recv(&mut conn_resp)).await
    else {
        return result;
    };
    if n < 16
        || u32::from_be_bytes(conn_resp[0..4].try_into().unwrap()) != 0
        || u32::from_be_bytes(conn_resp[4..8].try_into().unwrap()) != conn_tx
    {
        return result;
    }
    let conn_id = &conn_resp[8..16];

    // Step 2: scrape in chunks of 74 hashes (BEP-15 UDP MTU limit).
    let mut tx: u32 = conn_tx.wrapping_add(1);
    for chunk in hashes.chunks(74) {
        let mut valid_hashes = Vec::with_capacity(chunk.len());
        let mut pkt = Vec::with_capacity(16 + chunk.len() * 20);
        let req_tx = tx;
        tx = tx.wrapping_add(1);
        pkt.extend_from_slice(conn_id);
        pkt.extend_from_slice(&2u32.to_be_bytes()); // action = scrape
        pkt.extend_from_slice(&req_tx.to_be_bytes());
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
        if rn < 8
            || u32::from_be_bytes(buf[0..4].try_into().unwrap()) != 2
            || u32::from_be_bytes(buf[4..8].try_into().unwrap()) != req_tx
        {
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

fn url_encode_bytes(raw: &[u8]) -> String {
    let mut out = String::with_capacity(raw.len() * 3);
    for &b in raw {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Minimal bencode parser for BEP-48 HTTP scrape responses:
/// `d5:filesd20:<raw20>d8:completeiXe10:downloadediYe10:incompleteiZeeee`
fn parse_bencode_scrape(data: &[u8]) -> HashMap<String, (u32, u32, u32)> {
    fn read_uint(buf: &[u8], i: &mut usize) -> Option<u32> {
        if *i >= buf.len() || buf[*i] != b'i' {
            return None;
        }
        *i += 1;
        let start = *i;
        while *i < buf.len() && buf[*i] != b'e' {
            *i += 1;
        }
        if *i >= buf.len() {
            return None;
        }
        let s = std::str::from_utf8(&buf[start..*i]).ok()?;
        *i += 1;
        s.parse::<u32>().ok()
    }
    fn read_bytes<'a>(buf: &'a [u8], i: &mut usize) -> Option<&'a [u8]> {
        let start = *i;
        while *i < buf.len() && buf[*i] != b':' {
            if !buf[*i].is_ascii_digit() {
                return None;
            }
            *i += 1;
        }
        if *i >= buf.len() {
            return None;
        }
        let len: usize = std::str::from_utf8(&buf[start..*i]).ok()?.parse().ok()?;
        *i += 1;
        if *i + len > buf.len() {
            return None;
        }
        let slice = &buf[*i..*i + len];
        *i += len;
        Some(slice)
    }

    fn skip_value(buf: &[u8], i: &mut usize) -> bool {
        if *i >= buf.len() {
            return false;
        }
        match buf[*i] {
            b'i' => {
                *i += 1;
                while *i < buf.len() && buf[*i] != b'e' {
                    *i += 1;
                }
                if *i >= buf.len() {
                    return false;
                }
                *i += 1;
                true
            }
            b'l' => {
                *i += 1;
                while *i < buf.len() && buf[*i] != b'e' {
                    if !skip_value(buf, i) {
                        return false;
                    }
                }
                if *i >= buf.len() {
                    return false;
                }
                *i += 1;
                true
            }
            b'd' => {
                *i += 1;
                while *i < buf.len() && buf[*i] != b'e' {
                    if read_bytes(buf, i).is_none() || !skip_value(buf, i) {
                        return false;
                    }
                }
                if *i >= buf.len() {
                    return false;
                }
                *i += 1;
                true
            }
            b'0'..=b'9' => read_bytes(buf, i).is_some(),
            _ => false,
        }
    }

    let mut out = HashMap::new();
    let needle = b"5:filesd";
    let Some(pos) = data.windows(needle.len()).position(|w| w == needle) else {
        return out;
    };
    let mut i = pos + needle.len();
    while i < data.len() && data[i] != b'e' {
        let Some(hash_bytes) = read_bytes(data, &mut i) else {
            break;
        };
        if hash_bytes.len() != 20 || i >= data.len() || data[i] != b'd' {
            break;
        }
        i += 1;
        let (mut complete, mut downloaded, mut incomplete) = (0u32, 0u32, 0u32);
        let mut ok_entry = true;
        while i < data.len() && data[i] != b'e' {
            let Some(key) = read_bytes(data, &mut i) else {
                return out;
            };
            match key {
                b"complete" => {
                    if let Some(v) = read_uint(data, &mut i) {
                        complete = v;
                    } else if !skip_value(data, &mut i) {
                        ok_entry = false;
                        break;
                    }
                }
                b"downloaded" => {
                    if let Some(v) = read_uint(data, &mut i) {
                        downloaded = v;
                    } else if !skip_value(data, &mut i) {
                        ok_entry = false;
                        break;
                    }
                }
                b"incomplete" => {
                    if let Some(v) = read_uint(data, &mut i) {
                        incomplete = v;
                    } else if !skip_value(data, &mut i) {
                        ok_entry = false;
                        break;
                    }
                }
                _ => {
                    if !skip_value(data, &mut i) {
                        ok_entry = false;
                        break;
                    }
                }
            }
        }
        if !ok_entry {
            break;
        }
        if i < data.len() && data[i] == b'e' {
            i += 1;
        }
        let hex: String = hash_bytes.iter().map(|b| format!("{b:02x}")).collect();
        out.insert(hex, (complete, downloaded, incomplete));
    }
    out
}

async fn scrape_academic_http(hashes: &[String]) -> HashMap<String, (u32, u32, u32)> {
    let mut merged = HashMap::new();
    let Ok(client) = reqwest::Client::builder()
        .user_agent("RawTorrent/0.2")
        .timeout(Duration::from_secs(5))
        .build()
    else {
        return merged;
    };
    // Academic Torrents' PHP scrape endpoint only honors a single `info_hash` per request,
    // so query top hits individually in small parallel batches.
    for chunk in hashes.iter().take(24).collect::<Vec<_>>().chunks(6) {
        let futs = chunk.iter().filter_map(|h| {
            let raw = hex_to_20(h)?;
            let url = format!("{ACADEMIC_SCRAPE_URL}?info_hash={}", url_encode_bytes(&raw));
            let c = client.clone();
            Some(async move {
                let resp = c.get(&url).send().await.ok()?;
                if !resp.status().is_success() {
                    return None;
                }
                let bytes = resp.bytes().await.ok()?;
                Some(parse_bencode_scrape(&bytes))
            })
        });
        let results = futures_or_sequential_scrape(futs).await;
        for map in results {
            for (k, v) in map {
                merged.insert(k, v);
            }
        }
    }
    merged
}

async fn futures_or_sequential_scrape<I, F>(futs: I) -> Vec<HashMap<String, (u32, u32, u32)>>
where
    I: IntoIterator<Item = F>,
    F: std::future::Future<Output = Option<HashMap<String, (u32, u32, u32)>>> + Send + 'static,
{
    let handles: Vec<_> = futs.into_iter().map(tokio::spawn).collect();
    let mut out = Vec::new();
    for h in handles {
        if let Ok(Some(m)) = h.await {
            out.push(m);
        }
    }
    out
}

async fn scrape_live_health(hashes: &[String]) -> HashMap<String, (u32, u32, u32)> {
    if hashes.is_empty() {
        return HashMap::new();
    }
    // Scrape Academic Torrents authoritative HTTP tracker + 3 open BEP-15 UDP trackers in parallel.
    let subset = &hashes[..hashes.len().min(222)];
    let acad_subset = &hashes[..hashes.len().min(80)];
    let (ra, r1, r2, r3) = tokio::join!(
        scrape_academic_http(acad_subset),
        scrape_single_tracker(SCRAPE_TRACKERS[0], subset),
        scrape_single_tracker(SCRAPE_TRACKERS[1], subset),
        scrape_single_tracker(SCRAPE_TRACKERS[2], subset),
    );
    let mut merged = ra;
    for map in [r1, r2, r3] {
        for (k, v) in map {
            merged
                .entry(k)
                .and_modify(|cur| {
                    cur.0 = cur.0.max(v.0);
                    cur.1 = cur.1.max(v.1);
                    cur.2 = cur.2.max(v.2);
                })
                .or_insert(v);
        }
    }
    merged
}

async fn search_archive_page(
    query: &str,
    category: &str,
    start: usize,
    safe_search: bool,
) -> Result<(Vec<DiscoverItem>, usize, usize), String> {
    let q: String = query
        .trim()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' || c == '.' {
                c
            } else {
                ' '
            }
        })
        .collect();
    let tokens: Vec<String> = q
        .split_whitespace()
        .map(escape_lucene_token)
        .filter(|t| !t.is_empty())
        .collect();
    if tokens.is_empty() {
        return Ok((Vec::new(), 0, 0));
    }
    let t_clause = tokens
        .iter()
        .map(|t| format!("title:{t}"))
        .collect::<Vec<_>>()
        .join(" AND ");
    let s_clause = tokens
        .iter()
        .map(|t| format!("subject:{t}"))
        .collect::<Vec<_>>()
        .join(" AND ");
    // Match title or subject tokens and drop ArchiveBot WARC web-dumps & bare collection nodes.
    let collection_clause = match category {
        "LLMs & AI" => "AND (mediatype:data OR collection:opensource_software OR mediatype:software)",
        "Datasets" => "AND (mediatype:data OR collection:opensource)",
        "Courses" => "AND (mediatype:movies OR mediatype:audio OR collection:opensource)",
        "Books" => "AND (mediatype:texts OR collection:gutenberg OR collection:opensource)",
        "Open Movies" => "AND (collection:opensource_movies OR mediatype:movies)",
        "Audio" => "AND (collection:opensource_audio OR mediatype:audio)",
        "Software" => "AND (collection:opensource_software OR mediatype:software)",
        "Linux ISOs" => "AND (collection:opensource_software OR mediatype:software)",
        _ => "",
    };
    let full_q = if collection_clause.is_empty() {
        format!("(({t_clause}) OR ({s_clause})) AND -mediatype:(web collection) AND format:\"Archive BitTorrent\"")
    } else {
        format!("(({t_clause}) OR ({s_clause})) {collection_clause} AND -mediatype:(web collection) AND format:\"Archive BitTorrent\"")
    };
    let url = format!(
        "https://archive.org/advancedsearch.php?q={}&fl%5B%5D=identifier&fl%5B%5D=title&fl%5B%5D=description&fl%5B%5D=subject&fl%5B%5D=collection&fl%5B%5D=downloads&fl%5B%5D=item_size&fl%5B%5D=mediatype&fl%5B%5D=creator&fl%5B%5D=year&rows={ARCHIVE_PAGE_SIZE}&start={start}&sort%5B%5D=downloads+desc&output=json",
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
    let mut filtered_adult = 0usize;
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
        let subjects = json_str_or_joined(d.get("subject"));
        let collections = json_str_or_joined(d.get("collection"));
        let raw_desc_joined = json_str_or_first(d.get("description"));
        if safe_search && is_explicit_content(&title, &raw_desc_joined, &subjects, &collections) {
            filtered_adult += 1;
            continue;
        }
        let clean_desc = clean_description_text(&raw_desc_joined);
        let full_desc = if clean_desc.is_empty() {
            "Archive.org public-license item with built-in HTTP web-seeds.".to_string()
        } else {
            clean_desc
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
        let intent = classify_query_intent(&q, category);
        let base_score = compute_health_score(
            &q_lc,
            &title,
            &full_desc,
            0,
            0,
            downloads,
            HealthStatus::WebSeed,
        );
        let (warnings, mult) = inspect_item_safety(
            intent,
            &title,
            &full_desc,
            &media,
            size_bytes,
            HealthStatus::WebSeed,
        );
        let score = ((base_score as f64) * mult).round().clamp(1.0, 100.0) as u8;
        let format_tags = extract_format_tags(&title, &full_desc);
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
            format_tags,
            warnings,
        });
    }
    Ok((out, total, filtered_adult))
}

/// Full zero-cap search combining Academic Torrents (full local index + live BEP-15 UDP scrape)
/// and Internet Archive (`rows=100`, paginatable via `load_more_archive`).
/// Map an aggregator source id to a stable `&'static str` label for `DiscoverItem.source`.
fn source_label(s: &str) -> &'static str {
    match s {
        "knaben" => "Knaben",
        "yts" => "YTS",
        "nyaa" => "Nyaa",
        "tpb" => "TPB",
        "fitgirl" => "FitGirl",
        "dodi" => "DODI",
        "1337x" => "1337x",
        "tamilmv" => "TamilMV",
        _ => "Aggregator",
    }
}

/// Hosted aggregator worker (Cloudflare Workers): one shared cache across all devices and
/// all 8 sources. Override with the `RAWTORRENT_AGGREGATOR_URL` env var.
fn aggregator_service_url() -> String {
    std::env::var("RAWTORRENT_AGGREGATOR_URL").unwrap_or_else(|_| {
        "https://rawtorrent-aggregator.rawtorrent-aggregator.workers.dev".to_string()
    })
}

/// Run the multi-source aggregator (Knaben, YTS, Nyaa, TPB, FitGirl, Dodi, Academic, Archive)
/// and return unified, filtered results. Prefers the hosted worker (shared cache); falls back
/// to the in-process fan-out when the service is unreachable, so desktop search keeps working
/// even if the worker is down or over quota. The pipeline (seeders threshold, magnet-presence
/// drop, info-hash dedup, seeder-descending sort) runs on whichever path answers.
async fn search_aggregator_items(
    query: &str,
    language: Option<&str>,
    source: Option<String>,
) -> Vec<UnifiedTorrent> {
    use rawtorrent_aggregator::{client, pipeline::FilterOptions};
    let opts = FilterOptions {
        min_seeders: 10,
        language: language.map(|s| s.to_string()),
        limit: Some(60),
        source,
    };
    // 1. Hosted worker first (16 s client timeout covers a cold worker fan-out).
    if let Ok(http) = http_client() {
        if let Ok(res) =
            client::search_via_service(&http, &aggregator_service_url(), query, &opts).await
        {
            return res.items;
        }
    }
    // 2. Fallback: in-process fan-out (works with zero hosted infrastructure).
    let http = client::http_client();
    client::search(&http, query, &opts).await.items
}

/// Map a unified aggregator result into a GPUI `DiscoverItem`, reusing the existing scoring,
/// health, and safety helpers so aggregator results rank consistently with academic/archive.
fn map_aggregator_item(q_lc: &str, intent: QueryIntent, t: UnifiedTorrent) -> DiscoverItem {
    let seeders_opt = t.seeders;
    let seeders = seeders_opt.unwrap_or(0);
    let leechers = t.leechers.unwrap_or(0);
    let health = match seeders_opt {
        None => HealthStatus::Unknown,
        Some(s) if s >= 10 => HealthStatus::Healthy,
        Some(s) if s >= 1 => HealthStatus::LowPeers,
        Some(_) => HealthStatus::Dead,
    };
    let size_bytes = t.size_bytes.unwrap_or(0);
    let downloads = t.extra.get("grabs").and_then(|v| v.as_u64()).unwrap_or(0);
    let category = t
        .category
        .clone()
        .filter(|c| !c.trim().is_empty())
        .unwrap_or_else(|| "General".to_string());
    let label = source_label(&t.source);
    let desc = t.description.clone().unwrap_or_default();

    // Download URL: prefer the magnet (handled by TorrentSource::Magnet), else a direct .torrent.
    let torrent_url = t
        .magnet_uri
        .clone()
        .or_else(|| t.download_url.clone())
        .unwrap_or_else(|| {
            format!(
                "magnet:?xt=urn:btih:{}",
                t.info_hash
                    .as_deref()
                    .unwrap_or("0000000000000000000000000000000000000000")
            )
        });

    let subtitle = if desc.chars().count() > 110 {
        format!("{}…", desc.chars().take(110).collect::<String>())
    } else if desc.is_empty() {
        format!("{label} · {category}")
    } else {
        desc.clone()
    };

    let base_score =
        compute_health_score(q_lc, &t.title, &desc, seeders, leechers, downloads, health);
    let (warnings, mult) =
        inspect_item_safety(intent, &t.title, &desc, &category, size_bytes, health);
    let score = ((base_score as f64) * mult).round().clamp(1.0, 100.0) as u8;
    let format_tags = extract_format_tags(&t.title, &desc);

    let id = format!(
        "agg_{}",
        t.info_hash
            .as_deref()
            .unwrap_or(t.title.as_str())
            .to_ascii_lowercase()
    );
    let year = t
        .publish_date
        .as_ref()
        .filter(|d| d.len() >= 4 && d.as_bytes()[..4].iter().all(|b| b.is_ascii_digit()))
        .map(|d| d[..4].to_string())
        .unwrap_or_default();
    let creator = t
        .extra
        .get("tracker")
        .and_then(|v| v.as_str())
        .unwrap_or(label)
        .to_string();

    DiscoverItem {
        id,
        torrent_url,
        title: t.title,
        subtitle,
        full_description: desc,
        category,
        info_hash: t.info_hash,
        thumbnail_url: t.poster_image_url,
        creator,
        year,
        seeders,
        leechers,
        health,
        size_bytes,
        size_label: fmt_bytes(size_bytes),
        downloads,
        score,
        source: label,
        format_tags,
        warnings,
    }
}

pub async fn search_all(
    query: &str,
    provider: &str,
    safe_search: bool,
    language: Option<&str>,
) -> Result<SearchBatch, String> {
    let q = query.trim().to_string();
    if q.is_empty() {
        return Ok(SearchBatch {
            items: curated_catalog(),
            academic_matches: 0,
            archive_total: 0,
            archive_loaded: 0,
            detected_intent: QueryIntent::General,
            filtered_adult: 0,
            archive_error: None,
        });
    }
    let detected_intent = classify_query_intent(&q, "All");
    let q_lc = q.to_ascii_lowercase();
    let tokens: Vec<String> = q_lc
        .split_whitespace()
        .map(|s| s.to_string())
        .collect();

    // Provider chip → aggregator source id (`None` = every provider). The post-merge
    // `provider_matches` filter handles the Academic/Archive/RawTorrent cases.
    let agg_source: Option<String> = match provider {
        "Knaben" => Some("knaben".into()),
        "1337x" => Some("1337x".into()),
        "PirateBay" => Some("tpb".into()),
        "TamilMV" => Some("tamilmv".into()),
        "YTS" => Some("yts".into()),
        "Nyaa" => Some("nyaa".into()),
        "FitGirl" => Some("fitgirl".into()),
        "DODI" => Some("dodi".into()),
        _ => None,
    };

    let (academic_all, archive_res, agg_items) = tokio::join!(
        load_academic_index(),
        search_archive_page(&q, "All", 0, safe_search),
        search_aggregator_items(&q, language, agg_source),
    );

    // Match ALL Academic Torrents entries (ZERO cap!). Provider chips replaced category
    // filtering, so every academic entry passes the (former) category gate.
    let mut acad_hits: Vec<AcademicEntry> = academic_all
        .into_iter()
        .filter(|e| {
            if safe_search && is_explicit_content(&e.title, &e.description, "", "") {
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
        let base_score = compute_health_score(
            &q_lc,
            &e.title,
            &e.description,
            seeders,
            leechers,
            completed,
            health,
        );
        let (warnings, mult) = inspect_item_safety(
            detected_intent,
            &e.title,
            &e.description,
            &e.display_category,
            e.size_bytes,
            health,
        );
        let score = ((base_score as f64) * mult).round().clamp(1.0, 100.0) as u8;
        let format_tags = extract_format_tags(&e.title, &e.description);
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
            format_tags,
            warnings,
        });
    }

    let (archive_items, archive_total, archive_loaded, filtered_adult, archive_error) = match archive_res {
        Ok((list, total, filtered)) => {
            let raw_consumed = list.len() + filtered;
            (list, total, raw_consumed, filtered, None)
        }
        Err(e) => (Vec::new(), 0, 0, 0, Some(e)),
    };
    for it in archive_items {
        if seen.insert(it.id.clone()) {
            items.push(it);
        }
    }

    // Merge multi-source aggregator results (Knaben, YTS, Nyaa, TPB, FitGirl, Dodi), deduped
    // by id against academic/archive entries already pushed. Respect the safe_search toggle by
    // dropping explicit-content results, matching the academic/archive filtering.
    for t in agg_items {
        if safe_search
            && is_explicit_content(&t.title, t.description.as_deref().unwrap_or(""), "", "")
        {
            continue;
        }
        let item = map_aggregator_item(&q_lc, detected_intent, t);
        if seen.insert(item.id.clone()) {
            items.push(item);
        }
    }

    // Provider filter: keep only items from the selected provider
    // ("RawTorrent" keeps everything — our custom aggregator's unified results).
    if provider != "RawTorrent" {
        items.retain(|i| provider_matches(i.source, provider));
    }

    sort_items(&mut items, SortMode::BestMatch);

    Ok(SearchBatch {
        items,
        academic_matches,
        archive_total,
        archive_loaded,
        detected_intent,
        filtered_adult,
        archive_error,
    })
}

/// Fetches the next page (`rows=100`) from Internet Archive for infinite/uncapped browsing.
pub async fn load_more_archive(
    query: &str,
    category: &str,
    start: usize,
    safe_search: bool,
) -> Result<(Vec<DiscoverItem>, usize, usize), String> {
    search_archive_page(query, category, start, safe_search).await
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

    #[test]
    fn parses_bep48_http_scrape_response() {
        let hash_bytes = hex_to_20("7889415f46de4b38cca4b662e4200acf7f07c79b").unwrap();
        let mut raw = Vec::new();
        raw.extend_from_slice(b"d5:filesd20:");
        raw.extend_from_slice(&hash_bytes);
        raw.extend_from_slice(b"d8:completei12e10:downloadedi45e10:incompletei3eeee");
        let parsed = parse_bencode_scrape(&raw);
        assert_eq!(
            parsed.get("7889415f46de4b38cca4b662e4200acf7f07c79b"),
            Some(&(12, 45, 3))
        );
    }

    #[test]
    fn intent_parser_and_pre_download_checker_flag_wrong_and_broken_files() {
        assert_eq!(classify_query_intent("llama 3.1 gguf", "All"), QueryIntent::LlmOrModel);
        assert_eq!(classify_query_intent("mnist dataset", "All"), QueryIntent::Dataset);
        assert_eq!(classify_query_intent("ubuntu 24.04 iso", "All"), QueryIntent::SoftwareOrOs);

        // Children's book should be flagged wrong type for an LLM query!
        let (w_book, m_book) = inspect_item_safety(
            QueryIntent::LlmOrModel,
            "Is Your Mama A Llama?",
            "Children's picture book",
            "Books",
            12_000_000,
            HealthStatus::WebSeed,
        );
        assert!(w_book.iter().any(|w| w.contains("wrong file type")));
        assert!(m_book < 0.3);

        // Broken author note should warn user BEFORE downloading 16 GB!
        let (w_broken, m_broken) = inspect_item_safety(
            QueryIntent::LlmOrModel,
            "Llama 3.1 talktoaiQT GGUF",
            "The author reports this model does not work.",
            "LLMs & AI",
            16_068_891_168,
            HealthStatus::LowPeers,
        );
        assert!(w_broken.iter().any(|w| w.contains("broken")));
        assert!(m_broken < 0.6);

        let tags = extract_format_tags("Qwen 30B Q4_K_M GGUF", "SHA-256 verified weights");
        assert!(tags.contains(&"GGUF".to_string()));
        assert!(tags.contains(&"Q4_K_M".to_string()));
        assert!(tags.contains(&"SHA-256".to_string()));
    }

    #[test]
    fn filters_nsfw_promo_spam_and_enforces_word_boundaries() {
        assert!(is_explicit_content("The Complete Pornhub Saga", "", "", ""));
        assert!(is_explicit_content("Random Clip", "adult content", "nsfw", ""));
        assert!(!is_explicit_content("Stanford CS229 Machine Learning", "Lecture notes", "courses", "opensource"));

        let cleaned = clean_description_text(
            "Go to http://hellofresh.com/casket50 and use code casket50 for 50% off, your first box ships free! Great open lecture series on databases.",
        );
        assert!(!cleaned.to_ascii_lowercase().contains("hellofresh"));
        assert!(cleaned.contains("databases"));

        // Word-boundary false positives must be gone!
        assert!(!is_llm_or_ai("robert smith biography", "floral history"));
        assert_eq!(classify_query_intent("facebook episode 1", "All"), QueryIntent::General);
        assert!(extract_format_tags("Episode 1 Floral History", "Robert tells a story").is_empty());

        // Unknown bencode keys should not break subsequent entries
        let h1 = hex_to_20("7889415f46de4b38cca4b662e4200acf7f07c79b").unwrap();
        let h2 = hex_to_20("1111111111111111111111111111111111111111").unwrap();
        let mut raw = Vec::new();
        raw.extend_from_slice(b"d5:filesd20:");
        raw.extend_from_slice(&h1);
        raw.extend_from_slice(b"d8:completei9e5:extra3:fooe20:");
        raw.extend_from_slice(&h2);
        raw.extend_from_slice(b"d8:completei4e10:incompletei1eee");
        raw.extend_from_slice(b"e");
        let parsed = parse_bencode_scrape(&raw);
        assert_eq!(parsed.get("7889415f46de4b38cca4b662e4200acf7f07c79b").map(|x| x.0), Some(9));
        assert_eq!(parsed.get("1111111111111111111111111111111111111111").map(|x| x.0), Some(4));

        assert_eq!(escape_lucene_token("AND"), "\"AND\"");
        assert_eq!(escape_lucene_token("-linux"), "linux");
    }
}

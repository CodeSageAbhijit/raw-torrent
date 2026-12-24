use serde_json::Value;
use std::collections::HashMap;
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct DiscoverItem {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub category: String,
    pub torrent_url: String,
    pub magnet_uri: Option<String>,
    pub info_hash: Option<String>,
    pub seeders: u64,
    pub leechers: u64,
    pub size_label: String,
    pub downloads: u64,
    pub source: String,
}

pub const CATEGORIES: [&str; 5] = ["All", "Open Movies", "Linux ISOs", "Audio", "Software"];

// Replace with your Vercel domain.
const BACKEND_BASE: &str = "https://torrentapi-nine.vercel.app/";

pub fn curated_catalog() -> Vec<DiscoverItem> {
    vec![
        DiscoverItem {
            id: "BigBuckBunny_328".into(),
            title: "Big Buck Bunny (Blender)".into(),
            subtitle: "Open-source animated short film · Creative Commons".into(),
            category: "Open Movies".into(),
            torrent_url: "https://archive.org/download/BigBuckBunny_328/BigBuckBunny_328_archive.torrent".into(),
            magnet_uri: None,
            info_hash: None,
            seeders: 0,
            leechers: 0,
            size_label: "Archive".into(),
            downloads: 0,
            source: "curated".into(),
        },
        DiscoverItem {
            id: "Sintel".into(),
            title: "Sintel (Blender Open Movie)".into(),
            subtitle: "Open-source fantasy short · Creative Commons BY 3.0".into(),
            category: "Open Movies".into(),
            torrent_url: "https://archive.org/download/Sintel/Sintel_archive.torrent".into(),
            magnet_uri: None,
            info_hash: None,
            seeders: 0,
            leechers: 0,
            size_label: "Archive".into(),
            downloads: 0,
            source: "curated".into(),
        },
        DiscoverItem {
            id: "TearsOfSteel".into(),
            title: "Tears of Steel (Blender)".into(),
            subtitle: "Open-source sci-fi short · Creative Commons BY 3.0".into(),
            category: "Open Movies".into(),
            torrent_url: "https://archive.org/download/TearsOfSteel/TearsOfSteel_archive.torrent".into(),
            magnet_uri: None,
            info_hash: None,
            seeders: 0,
            leechers: 0,
            size_label: "Archive".into(),
            downloads: 0,
            source: "curated".into(),
        },
        DiscoverItem {
            id: "ElephantsDream".into(),
            title: "Elephants Dream (Blender)".into(),
            subtitle: "First open-source movie · Creative Commons BY".into(),
            category: "Open Movies".into(),
            torrent_url: "https://archive.org/download/ElephantsDream/ElephantsDream_archive.torrent".into(),
            magnet_uri: None,
            info_hash: None,
            seeders: 0,
            leechers: 0,
            size_label: "Archive".into(),
            downloads: 0,
            source: "curated".into(),
        },
        DiscoverItem {
            id: "ubuntu-24.04.2-desktop-amd64.iso".into(),
            title: "Ubuntu 24.04.2 LTS Desktop".into(),
            subtitle: "Official Canonical Linux ISO (amd64)".into(),
            category: "Linux ISOs".into(),
            torrent_url: "https://releases.ubuntu.com/24.04.2/ubuntu-24.04.2-desktop-amd64.iso.torrent".into(),
            magnet_uri: None,
            info_hash: None,
            seeders: 0,
            leechers: 0,
            size_label: "5.9 GB".into(),
            downloads: 0,
            source: "curated".into(),
        },
        DiscoverItem {
            id: "debian-12.9.0-amd64-netinst.iso".into(),
            title: "Debian 12.9 Netinst".into(),
            subtitle: "Official Debian stable Linux installer".into(),
            category: "Linux ISOs".into(),
            torrent_url: "https://cdimage.debian.org/debian-cd/current/amd64/bt-cd/debian-12.9.0-amd64-netinst.iso.torrent".into(),
            magnet_uri: None,
            info_hash: None,
            seeders: 0,
            leechers: 0,
            size_label: "631 MB".into(),
            downloads: 0,
            source: "curated".into(),
        },
    ]
}

fn fmt_bytes(bytes: u64) -> String {
    if bytes == 0 {
        return String::new();
    }
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    if bytes as f64 >= GB {
        format!("{:.1} GB", bytes as f64 / GB)
    } else if bytes as f64 >= MB {
        format!("{:.0} MB", bytes as f64 / MB)
    } else {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    }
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
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn json_str_or_first(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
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
        .user_agent("RawTorrent/1.0")
        .timeout(Duration::from_secs(14))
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

pub async fn search_internet_archive(query: &str, category: &str) -> Result<Vec<DiscoverItem>, String> {
    let q = query.trim().replace(['"', '\''], "");
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let collection_clause = match category {
        "Open Movies" => "AND (collection:opensource_movies OR mediatype:movies)",
        "Audio" => "AND (collection:opensource_audio OR mediatype:audio)",
        "Software" => "AND (collection:opensource_software OR mediatype:software)",
        _ => "AND (collection:opensource_movies OR collection:opensource_audio OR collection:opensource_software OR collection:publicdomain)",
    };
    let full_q = format!("({q}) {collection_clause} AND format:\"Archive BitTorrent\"");
    let url = format!(
        "https://archive.org/advancedsearch.php?q={}&fl%5B%5D=identifier&fl%5B%5D=title&fl%5B%5D=description&fl%5B%5D=downloads&fl%5B%5D=item_size&fl%5B%5D=mediatype&rows=20&sort%5B%5D=downloads+desc&output=json",
        url_encode(&full_q),
    );

    let client = http_client()?;
    let res = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Search request failed: {e}"))?;

    if !res.status().is_success() {
        return Err(format!("Internet Archive returned HTTP {}", res.status()));
    }
    let root: Value = res.json().await.map_err(|e| format!("Parse error: {e}"))?;
    let docs = root
        .get("response")
        .and_then(|r| r.get("docs"))
        .and_then(|d| d.as_array())
        .cloned()
        .unwrap_or_default();

    let mut out = Vec::with_capacity(docs.len());
    for d in docs {
        let id = d.get("identifier").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
        if id.is_empty() {
            continue;
        }
        let title = {
            let t = json_str_or_first(d.get("title"));
            if t.is_empty() { id.clone() } else { t }
        };
        let desc = {
            let raw = strip_html(&json_str_or_first(d.get("description")));
            if raw.is_empty() {
                "Public-domain / open-license archive item".to_string()
            } else if raw.chars().count() > 110 {
                format!("{}…", raw.chars().take(110).collect::<String>())
            } else {
                raw
            }
        };
        let size_bytes = d.get("item_size").and_then(|x| x.as_u64()).unwrap_or(0);
        let downloads = d.get("downloads").and_then(|x| x.as_u64()).unwrap_or(0);
        let category = d
            .get("mediatype")
            .and_then(|x| x.as_str())
            .unwrap_or("Open Archive")
            .to_string();

        out.push(DiscoverItem {
            torrent_url: format!("https://archive.org/download/{id}/{id}_archive.torrent"),
            id,
            title,
            subtitle: desc,
            category,
            magnet_uri: None,
            info_hash: None,
            seeders: 0,
            leechers: 0,
            size_label: fmt_bytes(size_bytes),
            downloads,
            source: "archive".into(),
        });
    }
    Ok(out)
}

pub async fn search_unified(query: &str) -> Result<Vec<DiscoverItem>, String> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let url = format!(
        "{BACKEND_BASE}/api/v1/search?site=1337x,nyaasi,yts&query={}&limit=20",
        url_encode(q),
    );
    let client = http_client()?;
    let res = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Unified search request failed: {e}"))?;

    if !res.status().is_success() {
        return Err(format!("Unified search returned HTTP {}", res.status()));
    }
    let root: Value = res.json().await.map_err(|e| format!("Parse error: {e}"))?;
    let data = root.get("data").and_then(|d| d.as_array()).cloned().unwrap_or_default();

    let mut out = Vec::with_capacity(data.len());
    for d in data {
        let name = d.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
        if name.is_empty() {
            continue;
        }
        let hash = d.get("hash").and_then(|x| x.as_str()).map(|s| s.to_string());
        let magnet = d.get("magnet").and_then(|x| x.as_str()).map(|s| s.to_string());
        let seeders = d.get("seeders").and_then(|x| x.as_u64()).unwrap_or(0);
        let leechers = d.get("leechers").and_then(|x| x.as_u64()).unwrap_or(0);
        let size_bytes = d.get("size_bytes").and_then(|x| x.as_u64()).unwrap_or(0);
        let found_on = d
            .get("found_on")
            .and_then(|x| x.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();

        out.push(DiscoverItem {
            id: format!("tap_{}", hash.clone().unwrap_or_else(|| name.clone())),
            title: name,
            subtitle: format!("{found_on} · {seeders} seeders · {leechers} leechers"),
            category: "Torrent".into(),
            torrent_url: String::new(),
            magnet_uri: magnet,
            info_hash: hash,
            seeders,
            leechers,
            size_label: fmt_bytes(size_bytes),
            downloads: 0,
            source: "unified".into(),
        });
    }
    Ok(out)
}

/// Aggregate unified + Internet Archive, deduplicate by info_hash (or id),
/// keep the entry with more seeders, sort by seeders desc.
pub async fn search_all(query: &str, category: &str) -> Vec<DiscoverItem> {
    let (unified, archive) = tokio::join!(
        search_unified(query),
        search_internet_archive(query, category),
    );

    let mut by_hash: HashMap<String, DiscoverItem> = HashMap::new();
    for item in unified.unwrap_or_default().into_iter().chain(archive.unwrap_or_default().into_iter()) {
        let key = item.info_hash.clone().unwrap_or_else(|| item.id.clone());
        match by_hash.get(&key) {
            Some(existing) if existing.seeders >= item.seeders => {}
            _ => {
                by_hash.insert(key, item);
            }
        }
    }

    let mut out: Vec<DiscoverItem> = by_hash.into_values().collect();
    out.sort_by(|a, b| b.seeders.cmp(&a.seeders));
    out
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
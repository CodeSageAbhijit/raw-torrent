//! Lightweight, zero-daemon GitHub Releases update checker (macOS & Windows).
//! Checks `/releases/latest` once on startup, compares semver against
//! `CARGO_PKG_VERSION`, and on Windows can download + swap + relaunch the `.exe`.

use serde_json::Value;
use std::time::Duration;

const RELEASES_API: &str =
    "https://api.github.com/repos/CodeSageAbhijit/raw-torrent/releases/latest";

#[derive(Clone, Debug)]
pub struct UpdateInfo {
    pub version: String,
    pub download_url: String,
    pub asset_name: String,
}

fn parse_semver(raw: &str) -> (u32, u32, u32) {
    let clean = raw.trim().trim_start_matches(['v', 'V']);
    let mut parts = clean.split('.').map(|p| {
        p.chars()
            .take_while(|c| c.is_ascii_digit())
            .collect::<String>()
            .parse::<u32>()
            .unwrap_or(0)
    });
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

pub async fn check_for_update() -> Option<UpdateInfo> {
    let client = reqwest::Client::builder()
        .user_agent("RawTorrent-Updater/0.2")
        .timeout(Duration::from_secs(10))
        .build()
        .ok()?;
    let resp = client.get(RELEASES_API).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let json: Value = resp.json().await.ok()?;
    let tag = json.get("tag_name")?.as_str()?;
    let current = parse_semver(env!("CARGO_PKG_VERSION"));
    let latest = parse_semver(tag);
    if latest <= current {
        return None;
    }

    let wanted_suffix = if cfg!(target_os = "windows") {
        ".exe"
    } else if cfg!(target_os = "macos") {
        ".dmg"
    } else {
        return None;
    };

    let assets = json.get("assets")?.as_array()?;
    for a in assets {
        let name = a.get("name").and_then(|x| x.as_str()).unwrap_or("");
        let url = a
            .get("browser_download_url")
            .and_then(|x| x.as_str())
            .unwrap_or("");
        if name.to_lowercase().ends_with(wanted_suffix) && !url.is_empty() {
            return Some(UpdateInfo {
                version: tag.trim().to_string(),
                download_url: url.to_string(),
                asset_name: name.to_string(),
            });
        }
    }
    None
}

/// Downloads the update and applies it:
/// - On Windows: writes to `%TEMP%`, launches a detached PowerShell swapper that
///   waits for the current PID to exit, replaces the `.exe`, and relaunches it.
/// - On macOS: downloads the `.dmg` to `~/Downloads` and opens it with Finder/hdiutil.
pub async fn download_and_install(info: UpdateInfo) -> Result<String, String> {
    let client = reqwest::Client::builder()
        .user_agent("RawTorrent-Updater/0.2")
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|e| format!("HTTP init failed: {e}"))?;
    let resp = client
        .get(&info.download_url)
        .send()
        .await
        .map_err(|e| format!("Download failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Server returned HTTP {}", resp.status()));
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("Read error: {e}"))?;

    #[cfg(target_os = "windows")]
    {
        let temp_path = std::env::temp_dir().join(&info.asset_name);
        std::fs::write(&temp_path, &bytes).map_err(|e| format!("Write failed: {e}"))?;
        let current_exe =
            std::env::current_exe().map_err(|e| format!("Cannot locate current exe: {e}"))?;
        let pid = std::process::id();
        let script = format!(
            "Start-Sleep -Seconds 1; while (Get-Process -Id {pid} -ErrorAction SilentlyContinue) {{ Start-Sleep -Milliseconds 300 }}; Move-Item -Force '{}' '{}'; Start-Process '{}'",
            temp_path.display(),
            current_exe.display(),
            current_exe.display()
        );
        std::process::Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
            .spawn()
            .map_err(|e| format!("Updater launch failed: {e}"))?;
        std::process::exit(0);
    }

    #[cfg(target_os = "macos")]
    {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
        let dest = std::path::PathBuf::from(home)
            .join("Downloads")
            .join(&info.asset_name);
        std::fs::write(&dest, &bytes).map_err(|e| format!("Write failed: {e}"))?;
        let _ = std::process::Command::new("/usr/bin/open")
            .arg(&dest)
            .spawn();
        Ok(format!("Opened {} — drag RawTorrent to Applications", info.asset_name))
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = bytes;
        Err("Auto-update not supported on this OS".into())
    }
}

//! Hardened, zero-redirect, crash-proof GitHub Releases auto-updater (macOS & Windows).
//!
//! Guarantees:
//! - Never panics or crashes the running app on any network, disk, or verification error.
//! - Strictly enforces HTTPS + allowed GitHub release hosts.
//! - Mandatory SHA-256 verification against the release checksum file (`windows-sha256.txt`
//!   or `macos-sha256.txt`) before touching the installed app.
//! - Magic-byte + size bounds verification (`1 MiB ..= 120 MiB`, `MZ` header on Windows).
//! - Atomic swap with `.bak` backup & automatic rollback on any failure:
//!   - Windows: detached PowerShell waits for PID exit, backs up `.exe` -> `.exe.bak`,
//!     moves verified `.tmp` into place, relaunches, and restores `.bak` on failure.
//!   - macOS: silently mounts `.dmg` via `hdiutil attach -nobrowse -readonly`, copies
//!     `RawTorrent.app` via `ditto` into staging, swaps with `.bak` + rollback, always
//!     detaches the mount via RAII guard, and relaunches `open -n <app>`.
//! - Zero browser or Finder redirects!

use ring::digest::{Context, SHA256};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::Duration;

const RELEASES_API: &str =
    "https://api.github.com/repos/CodeSageAbhijit/raw-torrent/releases/latest";
const ALLOWED_HOSTS: &[&str] = &[
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];
const MIN_BINARY_BYTES: usize = 1024 * 1024; // 1 MiB
const MAX_BINARY_BYTES: usize = 120 * 1024 * 1024; // 120 MiB

#[derive(Clone, Debug)]
pub struct UpdateInfo {
    pub version: String,
    pub download_url: String,
    pub sha256_url: String,
    pub asset_name: String,
}

#[derive(Clone, Debug)]
pub enum UpdateResult {
    /// macOS bundle swapped successfully — caller should exit gracefully to complete restart.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Restarting(String),
    /// Windows detached swapper launched and will exit/relaunch automatically.
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    HandingOff(String),
}

pub fn parse_semver(raw: &str) -> (u32, u32, u32) {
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

pub fn validate_download_url(raw: &str) -> Result<(), String> {
    let trimmed = raw.trim();
    if !trimmed.starts_with("https://") {
        return Err("Refused non-HTTPS update URL.".into());
    }
    let after_scheme = &trimmed["https://".len()..];
    let host_port = after_scheme.split('/').next().unwrap_or("");
    let host = host_port
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if ALLOWED_HOSTS.contains(&host.as_str()) {
        Ok(())
    } else {
        Err(format!("Refused untrusted update host: {host}"))
    }
}

pub fn sanitize_filename(raw: &str) -> Result<String, String> {
    let name = raw.trim();
    if name.is_empty()
        || name.contains("..")
        || name.contains('/')
        || name.contains('\\')
        || name.contains('\0')
    {
        return Err("Invalid update asset filename.".into());
    }
    Ok(name.to_string())
}

pub fn parse_sha256_text(text: &str) -> Result<String, String> {
    let token = text
        .split_whitespace()
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if token.len() == 64 && token.chars().all(|c| c.is_ascii_hexdigit()) {
        Ok(token)
    } else {
        Err("Invalid SHA-256 checksum file format.".into())
    }
}

pub fn compute_sha256_hex(bytes: &[u8]) -> String {
    let mut ctx = Context::new(&SHA256);
    ctx.update(bytes);
    hex::encode(ctx.finish().as_ref())
}

pub fn verify_sha256(bytes: &[u8], expected_hex: &str) -> Result<(), String> {
    let actual = compute_sha256_hex(bytes);
    let expected = expected_hex.trim().to_ascii_lowercase();
    if actual == expected {
        Ok(())
    } else {
        Err("Integrity check failed (SHA-256 mismatch). Update discarded safely.".into())
    }
}

pub fn verify_magic_bytes(bytes: &[u8], is_windows: bool) -> Result<(), String> {
    if bytes.len() < MIN_BINARY_BYTES {
        return Err(format!(
            "Downloaded file is too small ({} KB). Update aborted safely.",
            bytes.len() / 1024
        ));
    }
    if bytes.len() > MAX_BINARY_BYTES {
        return Err("Downloaded file exceeds safety size cap (120 MB).".into());
    }
    if is_windows && !bytes.starts_with(b"MZ") {
        return Err("Downloaded Windows update is not a valid executable.".into());
    }
    Ok(())
}

/// Removes leftover `.bak`, `.staging`, and `.tmp` update files from previous runs.
/// Never panics or blocks startup.
pub fn cleanup_stale_update_files() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    #[cfg(target_os = "windows")]
    {
        let bak = PathBuf::from(format!("{}.bak", exe.display()));
        let _ = std::fs::remove_file(bak);
        if let Ok(entries) = std::fs::read_dir(std::env::temp_dir()) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with("rawtorrent-update-") && name.ends_with(".tmp") {
                    let _ = std::fs::remove_file(entry.path());
                }
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(app_path) = current_macos_app_bundle(&exe) {
            if let Some(parent) = app_path.parent() {
                let _ = std::fs::remove_dir_all(parent.join(".RawTorrent.app.bak"));
                let _ = std::fs::remove_dir_all(parent.join(".RawTorrent.app.staging"));
            }
        }
        if let Ok(entries) = std::fs::read_dir(std::env::temp_dir()) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with("rawtorrent-update-") && name.ends_with(".dmg") {
                    let _ = std::fs::remove_file(entry.path());
                }
                if name.starts_with("rawtorrent-mnt-") {
                    let _ = std::fs::remove_dir_all(entry.path());
                }
            }
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = exe;
    }
}

#[cfg(target_os = "macos")]
fn current_macos_app_bundle(exe: &Path) -> Option<PathBuf> {
    // Expected: /.../RawTorrent.app/Contents/MacOS/rawtorrent-desktop
    let macos_dir = exe.parent()?;
    if macos_dir.file_name()? != "MacOS" {
        return None;
    }
    let contents_dir = macos_dir.parent()?;
    if contents_dir.file_name()? != "Contents" {
        return None;
    }
    let app_dir = contents_dir.parent()?;
    let ext = app_dir.extension()?.to_str()?;
    if ext.eq_ignore_ascii_case("app") {
        Some(app_dir.to_path_buf())
    } else {
        None
    }
}

pub async fn check_for_update() -> Option<UpdateInfo> {
    let client = reqwest::Client::builder()
        .user_agent(concat!("RawTorrent-Updater/", env!("CARGO_PKG_VERSION")))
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

    let (wanted_suffix, wanted_sha_name) = if cfg!(target_os = "windows") {
        (".exe", "windows-sha256.txt")
    } else if cfg!(target_os = "macos") {
        (".dmg", "macos-sha256.txt")
    } else {
        return None;
    };

    let assets = json.get("assets")?.as_array()?;
    let mut bin_asset: Option<(String, String)> = None;
    let mut sha_url: Option<String> = None;

    for a in assets {
        let name = a.get("name").and_then(|x| x.as_str()).unwrap_or("");
        let url = a
            .get("browser_download_url")
            .and_then(|x| x.as_str())
            .unwrap_or("");
        if url.is_empty() || validate_download_url(url).is_err() {
            continue;
        }
        let lower = name.to_ascii_lowercase();
        if lower == wanted_sha_name {
            sha_url = Some(url.to_string());
        } else if lower.ends_with(wanted_suffix) && bin_asset.is_none() {
            if let Ok(safe) = sanitize_filename(name) {
                bin_asset = Some((safe, url.to_string()));
            }
        }
    }

    let (asset_name, download_url) = bin_asset?;
    let sha256_url = sha_url?;

    Some(UpdateInfo {
        version: tag.trim().to_string(),
        download_url,
        sha256_url,
        asset_name,
    })
}

#[derive(Clone, Debug)]
pub struct UpdateProgress {
    pub stage: &'static str, // "connecting" | "downloading" | "verifying" | "installing" | "done" | "error"
    pub message: String,
    pub bytes_downloaded: u64,
    pub total_bytes: u64,
    pub speed_mbps: f64,
    pub sha_prefix: String,
}

impl Default for UpdateProgress {
    fn default() -> Self {
        Self {
            stage: "connecting",
            message: "Connecting to GitHub Releases…".into(),
            bytes_downloaded: 0,
            total_bytes: 0,
            speed_mbps: 0.0,
            sha_prefix: String::new(),
        }
    }
}

async fn download_bounded(
    client: &reqwest::Client,
    url: &str,
    progress: Option<&std::sync::Arc<std::sync::Mutex<UpdateProgress>>>,
) -> Result<Vec<u8>, String> {
    validate_download_url(url)?;
    let mut resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Network error downloading update: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Update server returned HTTP {}.", resp.status()));
    }
    let total = resp.content_length().unwrap_or(0);
    if total as usize > MAX_BINARY_BYTES {
        return Err("Update exceeds safety size cap (120 MB).".into());
    }
    let mut out = Vec::with_capacity(total.min(MAX_BINARY_BYTES as u64) as usize);
    let started = std::time::Instant::now();
    let mut last_push = started - Duration::from_secs(1);
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| format!("Download interrupted: {e}"))?
    {
        if out.len().saturating_add(chunk.len()) > MAX_BINARY_BYTES {
            return Err("Update exceeded safety size cap (120 MB).".into());
        }
        out.extend_from_slice(&chunk);
        if let Some(slot) = progress {
            if last_push.elapsed() >= Duration::from_millis(80) || (total > 0 && out.len() as u64 >= total) {
                last_push = std::time::Instant::now();
                let secs = started.elapsed().as_secs_f64().max(0.05);
                let speed = (out.len() as f64 / (1024.0 * 1024.0)) / secs;
                if let Ok(mut g) = slot.lock() {
                    g.stage = "downloading";
                    g.bytes_downloaded = out.len() as u64;
                    g.total_bytes = total;
                    g.speed_mbps = speed;
                    g.message = if total > 0 {
                        format!(
                            "Downloading update ({:.1} / {:.1} MB)…",
                            out.len() as f64 / (1024.0 * 1024.0),
                            total as f64 / (1024.0 * 1024.0),
                        )
                    } else {
                        format!("Downloading update ({:.1} MB)…", out.len() as f64 / (1024.0 * 1024.0))
                    };
                }
            }
        }
    }
    Ok(out)
}

/// Downloads, cryptographically verifies (SHA-256 + magic bytes), and atomically installs
/// the update in-app with zero browser/Finder redirect and automatic `.bak` rollback.
pub async fn download_and_install_with_progress(
    info: UpdateInfo,
    progress: std::sync::Arc<std::sync::Mutex<UpdateProgress>>,
) -> Result<UpdateResult, String> {
    let set_stage = |stage: &'static str, msg: &str, sha_prefix: Option<&str>| {
        if let Ok(mut g) = progress.lock() {
            g.stage = stage;
            g.message = msg.to_string();
            if let Some(s) = sha_prefix {
                g.sha_prefix = s.to_string();
            }
        }
    };

    set_stage("connecting", "Validating HTTPS release host…", None);
    validate_download_url(&info.download_url)?;
    validate_download_url(&info.sha256_url)?;
    let _safe_name = sanitize_filename(&info.asset_name)?;

    let client = reqwest::Client::builder()
        .user_agent(concat!("RawTorrent-Updater/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(180))
        .build()
        .map_err(|e| format!("Updater HTTP init failed: {e}"))?;

    // 1. Fetch & parse authoritative SHA-256 checksum first.
    set_stage("connecting", "Fetching SHA-256 checksum manifest…", None);
    let sha_resp = client
        .get(&info.sha256_url)
        .send()
        .await
        .map_err(|e| format!("Could not fetch update checksum: {e}"))?;
    if !sha_resp.status().is_success() {
        return Err(format!(
            "Checksum file unavailable (HTTP {}). Update aborted safely.",
            sha_resp.status()
        ));
    }
    let sha_text = sha_resp
        .text()
        .await
        .map_err(|e| format!("Could not read checksum file: {e}"))?;
    let expected_sha = parse_sha256_text(&sha_text)?;
    let sha_short = expected_sha.chars().take(12).collect::<String>();
    set_stage("downloading", "Starting update download…", Some(&sha_short));

    // 2. Download binary with hard size limit and live byte progress.
    let bytes = download_bounded(&client, &info.download_url, Some(&progress)).await?;

    // 3. Verify magic bytes, bounds, and SHA-256 BEFORE touching disk install.
    set_stage("verifying", "Checking package integrity & SHA-256…", Some(&sha_short));
    verify_magic_bytes(&bytes, cfg!(target_os = "windows"))?;
    verify_sha256(&bytes, &expected_sha)?;

    set_stage("installing", "Installing verified bundle safely…", Some(&sha_short));

    #[cfg(target_os = "windows")]
    let res = install_windows(&info.version, &bytes);

    #[cfg(target_os = "macos")]
    let res = install_macos(&info.version, &bytes);

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let res: Result<UpdateResult, String> = Err("In-app auto-update is not supported on this OS.".into());

    match &res {
        Ok(_) => set_stage("done", "Update ready — relaunching RawTorrent…", Some(&sha_short)),
        Err(e) => set_stage("error", e, Some(&sha_short)),
    }
    res
}

#[cfg(target_os = "windows")]
fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

#[cfg(target_os = "windows")]
fn install_windows(version: &str, bytes: &[u8]) -> Result<UpdateResult, String> {
    let pid = std::process::id();
    let temp_path = std::env::temp_dir().join(format!("rawtorrent-update-{pid}.exe.tmp"));
    std::fs::write(&temp_path, bytes).map_err(|e| format!("Could not stage update: {e}"))?;

    let current_exe = match std::env::current_exe() {
        Ok(p) => p,
        Err(e) => {
            let _ = std::fs::remove_file(&temp_path);
            return Err(format!("Cannot locate current executable: {e}"));
        }
    };
    let bak_path = PathBuf::from(format!("{}.bak", current_exe.display()));

    let q_tmp = ps_quote(&temp_path.to_string_lossy());
    let q_cur = ps_quote(&current_exe.to_string_lossy());
    let q_bak = ps_quote(&bak_path.to_string_lossy());

    // Wait up to 30s for PID exit, back up current .exe -> .exe.bak, swap atomically,
    // relaunch new .exe, and automatically roll back from .bak if swap or launch throws.
    let script = format!(
        concat!(
            "$ErrorActionPreference = 'Stop'; ",
            "$tmp = {tmp}; $cur = {cur}; $bak = {bak}; ",
            "for ($i = 0; $i -lt 100; $i++) {{ ",
            "  if (-not (Get-Process -Id {pid} -ErrorAction SilentlyContinue)) {{ break }}; ",
            "  Start-Sleep -Milliseconds 300 ",
            "}}; ",
            "Start-Sleep -Milliseconds 300; ",
            "try {{ ",
            "  if (Test-Path $bak) {{ Remove-Item -Force $bak }}; ",
            "  Copy-Item -Force $cur $bak; ",
            "  Move-Item -Force $tmp $cur; ",
            "  Start-Process -FilePath $cur ",
            "}} catch {{ ",
            "  try {{ ",
            "    if (Test-Path $bak) {{ Copy-Item -Force $bak $cur }}; ",
            "    if (Test-Path $tmp) {{ Remove-Item -Force $tmp }}; ",
            "    Start-Process -FilePath $cur ",
            "  }} catch {{ }} ",
            "}}"
        ),
        tmp = q_tmp,
        cur = q_cur,
        bak = q_bak,
        pid = pid,
    );

    if let Err(e) = std::process::Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
        .spawn()
    {
        let _ = std::fs::remove_file(&temp_path);
        return Err(format!("Could not launch updater helper: {e}"));
    }

    Ok(UpdateResult::HandingOff(format!(
        "Verified {version} — restarting to apply update…"
    )))
}

#[cfg(target_os = "macos")]
struct DmgMountGuard {
    mount_point: PathBuf,
    dmg_path: PathBuf,
    mounted: bool,
}

#[cfg(target_os = "macos")]
impl Drop for DmgMountGuard {
    fn drop(&mut self) {
        if self.mounted {
            let _ = std::process::Command::new("/usr/bin/hdiutil")
                .args(["detach", "-force"])
                .arg(&self.mount_point)
                .status();
        }
        let _ = std::fs::remove_dir_all(&self.mount_point);
        let _ = std::fs::remove_file(&self.dmg_path);
    }
}

#[cfg(target_os = "macos")]
fn install_macos(version: &str, bytes: &[u8]) -> Result<UpdateResult, String> {
    let exe =
        std::env::current_exe().map_err(|e| format!("Cannot locate current executable: {e}"))?;
    let app_path = current_macos_app_bundle(&exe).ok_or_else(|| {
        "In-app replacement requires running RawTorrent.app bundle.".to_string()
    })?;
    let parent = app_path
        .parent()
        .ok_or_else(|| "Cannot determine Applications parent directory.".to_string())?
        .to_path_buf();

    let pid = std::process::id();
    let tmp_dir = std::env::temp_dir();
    let dmg_path = tmp_dir.join(format!("rawtorrent-update-{pid}.dmg"));
    let mount_point = tmp_dir.join(format!("rawtorrent-mnt-{pid}"));

    std::fs::write(&dmg_path, bytes).map_err(|e| format!("Could not write update image: {e}"))?;
    let _ = std::fs::remove_dir_all(&mount_point);
    if let Err(e) = std::fs::create_dir_all(&mount_point) {
        let _ = std::fs::remove_file(&dmg_path);
        return Err(format!("Could not prepare mount point: {e}"));
    }

    let mut guard = DmgMountGuard {
        mount_point: mount_point.clone(),
        dmg_path: dmg_path.clone(),
        mounted: false,
    };

    // Silently mount verified DMG without opening Finder.
    let attach = std::process::Command::new("/usr/bin/hdiutil")
        .args(["attach", "-nobrowse", "-readonly", "-quiet", "-mountpoint"])
        .arg(&mount_point)
        .arg(&dmg_path)
        .output()
        .map_err(|e| format!("Could not invoke hdiutil: {e}"))?;
    if !attach.status.success() {
        return Err("Update image failed to mount safely. Old version untouched.".into());
    }
    guard.mounted = true;

    let src_app = mount_point.join("RawTorrent.app");
    if !src_app.join("Contents/MacOS/rawtorrent-desktop").exists() {
        return Err("Update package is missing RawTorrent.app binary.".into());
    }

    let staging = parent.join(".RawTorrent.app.staging");
    let backup = parent.join(".RawTorrent.app.bak");
    let _ = std::fs::remove_dir_all(&staging);
    let _ = std::fs::remove_dir_all(&backup);

    // Copy preserving bundle signatures, permissions, and symlinks.
    let copy_status = std::process::Command::new("/usr/bin/ditto")
        .arg(&src_app)
        .arg(&staging)
        .status()
        .map_err(|e| format!("Could not copy updated bundle: {e}"))?;
    if !copy_status.success() || !staging.join("Contents/MacOS/rawtorrent-desktop").exists() {
        let _ = std::fs::remove_dir_all(&staging);
        return Err("Update staging failed (check folder write permissions).".into());
    }

    // Atomic swap with immediate rollback if the second rename fails.
    std::fs::rename(&app_path, &backup).map_err(|e| {
        let _ = std::fs::remove_dir_all(&staging);
        format!("Could not prepare app swap: {e}")
    })?;

    if let Err(e) = std::fs::rename(&staging, &app_path) {
        // Immediate rollback to keep the original app intact!
        let _ = std::fs::rename(&backup, &app_path);
        let _ = std::fs::remove_dir_all(&staging);
        return Err(format!("App swap failed and rolled back cleanly: {e}"));
    }

    // Verify new executable exists before relaunch; roll back if missing.
    if !app_path.join("Contents/MacOS/rawtorrent-desktop").exists() {
        let _ = std::fs::remove_dir_all(&app_path);
        let _ = std::fs::rename(&backup, &app_path);
        return Err("Swapped bundle failed sanity check; rolled back cleanly.".into());
    }

    // Remove quarantine flag best-effort (never fail update if absent).
    let _ = std::process::Command::new("/usr/bin/xattr")
        .args(["-dr", "com.apple.quarantine"])
        .arg(&app_path)
        .status();

    // Launch new instance; roll back if launch fails.
    let relaunch = std::process::Command::new("/usr/bin/open")
        .arg("-n")
        .arg(&app_path)
        .status();
    match relaunch {
        Ok(st) if st.success() => {
            // Drop guard cleanly detaches DMG & removes temp files before returning.
            drop(guard);
            Ok(UpdateResult::Restarting(format!(
                "Updated to {version} — restarting…"
            )))
        }
        _ => {
            let _ = std::fs::remove_dir_all(&app_path);
            let _ = std::fs::rename(&backup, &app_path);
            Err("Could not launch updated app; rolled back to previous version.".into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_parsing_handles_prefixes() {
        assert_eq!(parse_semver("v0.2.0"), (0, 2, 0));
        assert_eq!(parse_semver("V1.10.3-beta"), (1, 10, 3));
        assert_eq!(parse_semver("0.2"), (0, 2, 0));
        assert!(parse_semver("v0.2.1") > parse_semver("0.2.0"));
        assert!(parse_semver("v0.2.0") <= parse_semver("0.2.0"));
    }

    #[test]
    fn url_validation_enforces_https_and_host() {
        assert!(validate_download_url(
            "https://github.com/CodeSageAbhijit/raw-torrent/releases/latest/download/app.dmg"
        )
        .is_ok());
        assert!(validate_download_url(
            "https://objects.githubusercontent.com/github-production-release-asset/foo"
        )
        .is_ok());
        assert!(validate_download_url("http://github.com/foo").is_err());
        assert!(validate_download_url("https://evil.example.com/app.exe").is_err());
    }

    #[test]
    fn filename_sanitization_rejects_traversal() {
        assert!(sanitize_filename("rawtorrent-desktop-windows-x64.exe").is_ok());
        assert!(sanitize_filename("../evil.exe").is_err());
        assert!(sanitize_filename("sub/file.dmg").is_err());
        assert!(sanitize_filename("").is_err());
    }

    #[test]
    fn sha256_parse_and_verify() {
        let sample = b"rawtorrent-verified-payload";
        let digest = compute_sha256_hex(sample);
        let line = format!("{digest}  RawTorrent-macOS-arm64.dmg\n");
        let parsed = parse_sha256_text(&line).unwrap();
        assert_eq!(parsed, digest);
        assert!(verify_sha256(sample, &parsed).is_ok());
        assert!(verify_sha256(b"tampered", &parsed).is_err());
        assert!(parse_sha256_text("not-a-hash").is_err());
    }

    #[test]
    fn magic_bytes_and_size_checks() {
        let mut fake_exe = vec![0u8; MIN_BINARY_BYTES];
        assert!(verify_magic_bytes(&fake_exe, true).is_err());
        fake_exe[0] = b'M';
        fake_exe[1] = b'Z';
        assert!(verify_magic_bytes(&fake_exe, true).is_ok());
        assert!(verify_magic_bytes(&[0u8; 1024], false).is_err());
    }
}

//! Android POSIX-first storage policy & `.torrent` path traversal protection.
//!
//! Avoids the Android 11+ MediaProvider FUSE & SAF bottlenecks by writing active
//! torrents directly to `getExternalFilesDir()` POSIX paths (UFS 3.1/4.0 speed),
//! then sequentially exporting completed files via MediaStore (in `playstore` flavor).

use crate::config::StorageFlavor;
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportState {
    NotNeeded,
    DownloadingPrivate,
    ReadyToExport,
    Exporting,
    Exported,
    ExportFailed,
}

#[derive(Debug, Clone)]
pub struct StorageManager {
    pub active_posix_root: PathBuf,
    pub public_export_root: Option<PathBuf>,
    pub flavor: StorageFlavor,
}

impl StorageManager {
    pub fn new(
        active_posix_root: PathBuf,
        public_export_root: Option<PathBuf>,
        flavor: StorageFlavor,
    ) -> Self {
        Self {
            active_posix_root,
            public_export_root,
            flavor,
        }
    }

    /// Always resolves the fast direct POSIX path for active downloads.
    pub fn session_download_dir(&self, session_id: &str) -> Result<PathBuf> {
        let safe = sanitize_relative_path(session_id)?;
        Ok(self.active_posix_root.join(safe))
    }

    pub fn initial_export_state(&self) -> ExportState {
        match (&self.flavor, &self.public_export_root) {
            (StorageFlavor::PlayStorePosixThenExport, Some(_)) => ExportState::DownloadingPrivate,
            _ => ExportState::NotNeeded,
        }
    }
}

/// Reject absolute paths, drive prefixes, and `..` escapes from untrusted `.torrent` metadata.
pub fn sanitize_relative_path(raw: &str) -> Result<PathBuf> {
    let normalized = raw.replace('\\', "/");
    let path = Path::new(&normalized);
    let mut clean = PathBuf::new();

    for component in path.components() {
        match component {
            Component::Normal(part) => clean.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                bail!("unsafe path component in torrent metadata: {raw}");
            }
        }
    }

    if clean.as_os_str().is_empty() {
        bail!("empty sanitized path: {raw}");
    }
    Ok(clean)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_path_traversal() {
        assert!(sanitize_relative_path("../etc/passwd").is_err());
        assert!(sanitize_relative_path("/abs/path.mkv").is_err());
        assert!(sanitize_relative_path("folder\\..\\secret").is_err());
        assert!(sanitize_relative_path("").is_err());
    }

    #[test]
    fn accepts_clean_nested_paths() {
        let p = sanitize_relative_path("Movie/sample.mkv").unwrap();
        assert_eq!(p, PathBuf::from("Movie/sample.mkv"));
    }
}

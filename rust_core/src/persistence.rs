//! Embedded SQLite (WAL mode) persistence replacing the legacy Electron
//! in-memory maps and JSON files with synchronous CPU busy-wait loops.

use crate::storage::ExportState;
use anyhow::{Context, Result};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackerHealth {
    pub url: String,
    pub success_count: u64,
    pub fail_count: u64,
    pub median_rtt_ms: f64,
    pub avg_peers_returned: f64,
    pub last_seen_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredSessionRecord {
    pub id: String,
    pub name: String,
    pub source_uri: String,
    pub download_dir: String,
    pub export_state: ExportState,
    pub selected_files_json: Option<String>,
    pub total_bytes: u64,
    pub downloaded_bytes: u64,
    pub status: String,
    pub updated_at_ms: i64,
}

#[derive(Clone)]
pub struct PersistenceStore {
    conn: Arc<Mutex<Connection>>,
}

impl PersistenceStore {
    pub fn open(db_path: &Path) -> Result<Self> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("failed to create db directory {}", parent.display()))?;
        }
        let conn = Connection::open(db_path)
            .with_context(|| format!("failed to open sqlite db {}", db_path.display()))?;
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            PRAGMA temp_store = MEMORY;
            PRAGMA foreign_keys = ON;

            CREATE TABLE IF NOT EXISTS sessions (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                source_uri TEXT NOT NULL,
                download_dir TEXT NOT NULL,
                export_state TEXT NOT NULL,
                selected_files_json TEXT,
                total_bytes INTEGER NOT NULL DEFAULT 0,
                downloaded_bytes INTEGER NOT NULL DEFAULT 0,
                status TEXT NOT NULL,
                updated_at_ms INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS trackers (
                url TEXT PRIMARY KEY,
                success_count INTEGER NOT NULL DEFAULT 0,
                fail_count INTEGER NOT NULL DEFAULT 0,
                median_rtt_ms REAL NOT NULL DEFAULT 0.0,
                avg_peers_returned REAL NOT NULL DEFAULT 0.0,
                last_seen_ms INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value_json TEXT NOT NULL
            );
            ",
        )?;

        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    pub fn upsert_session(&self, rec: &StoredSessionRecord) -> Result<()> {
        let export_str = serde_json::to_string(&rec.export_state)?;
        let conn = self.conn.lock().expect("sqlite mutex poisoned");
        conn.execute(
            "
            INSERT INTO sessions (
                id, name, source_uri, download_dir, export_state,
                selected_files_json, total_bytes, downloaded_bytes, status, updated_at_ms
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
            ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                export_state = excluded.export_state,
                selected_files_json = excluded.selected_files_json,
                total_bytes = excluded.total_bytes,
                downloaded_bytes = excluded.downloaded_bytes,
                status = excluded.status,
                updated_at_ms = excluded.updated_at_ms
            ",
            params![
                rec.id,
                rec.name,
                rec.source_uri,
                rec.download_dir,
                export_str,
                rec.selected_files_json,
                rec.total_bytes as i64,
                rec.downloaded_bytes as i64,
                rec.status,
                rec.updated_at_ms,
            ],
        )?;
        Ok(())
    }

    pub fn list_sessions(&self) -> Result<Vec<StoredSessionRecord>> {
        let conn = self.conn.lock().expect("sqlite mutex poisoned");
        let mut stmt = conn.prepare(
            "SELECT id, name, source_uri, download_dir, export_state, selected_files_json,
                    total_bytes, downloaded_bytes, status, updated_at_ms
             FROM sessions ORDER BY updated_at_ms DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            let export_raw: String = row.get(4)?;
            let export_state: ExportState =
                serde_json::from_str(&export_raw).unwrap_or(ExportState::NotNeeded);
            Ok(StoredSessionRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                source_uri: row.get(2)?,
                download_dir: row.get(3)?,
                export_state,
                selected_files_json: row.get(5)?,
                total_bytes: row.get::<_, i64>(6)?.max(0) as u64,
                downloaded_bytes: row.get::<_, i64>(7)?.max(0) as u64,
                status: row.get(8)?,
                updated_at_ms: row.get(9)?,
            })
        })?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn delete_session(&self, id: &str) -> Result<()> {
        let conn = self.conn.lock().expect("sqlite mutex poisoned");
        conn.execute("DELETE FROM sessions WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn list_tracker_health(&self) -> Result<Vec<TrackerHealth>> {
        let conn = self.conn.lock().expect("sqlite mutex poisoned");
        let mut stmt = conn.prepare(
            "SELECT url, success_count, fail_count, median_rtt_ms, avg_peers_returned, last_seen_ms
             FROM trackers",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(TrackerHealth {
                url: row.get(0)?,
                success_count: row.get::<_, i64>(1)?.max(0) as u64,
                fail_count: row.get::<_, i64>(2)?.max(0) as u64,
                median_rtt_ms: row.get(3)?,
                avg_peers_returned: row.get(4)?,
                last_seen_ms: row.get(5)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn record_tracker_result(
        &self,
        url: &str,
        succeeded: bool,
        rtt_ms: f64,
        peers_returned: usize,
        now_ms: i64,
    ) -> Result<()> {
        let conn = self.conn.lock().expect("sqlite mutex poisoned");
        conn.execute(
            "
            INSERT INTO trackers (url, success_count, fail_count, median_rtt_ms, avg_peers_returned, last_seen_ms)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            ON CONFLICT(url) DO UPDATE SET
                success_count = success_count + ?2,
                fail_count = fail_count + ?3,
                median_rtt_ms = (median_rtt_ms * 0.7) + (?4 * 0.3),
                avg_peers_returned = (avg_peers_returned * 0.7) + (?5 * 0.3),
                last_seen_ms = ?6
            ",
            params![
                url,
                if succeeded { 1i64 } else { 0i64 },
                if succeeded { 0i64 } else { 1i64 },
                rtt_ms,
                peers_returned as f64,
                now_ms,
            ],
        )?;
        Ok(())
    }
}

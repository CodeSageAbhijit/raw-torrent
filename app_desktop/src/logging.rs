//! Persistent tee logger writing `~/.rawtorrent/desktop.log` (capped at 5 MiB)
//! and keeping the latest 600 lines in memory for the live Informative Mode timeline.

use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::EnvFilter;

const MAX_LOG_LINES: usize = 600;
const MAX_LOG_FILE_BYTES: u64 = 5 * 1024 * 1024;

#[derive(Clone)]
pub struct SharedLogBuffer {
    lines: Arc<Mutex<VecDeque<String>>>,
    file: Arc<Mutex<Option<File>>>,
    pub path: PathBuf,
}

impl SharedLogBuffer {
    pub fn open(path: PathBuf, mode_label: &str) -> Self {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let truncate = std::fs::metadata(&path)
            .map(|m| m.len() > MAX_LOG_FILE_BYTES)
            .unwrap_or(false);
        let file = OpenOptions::new()
            .create(true)
            .write(true)
            .append(!truncate)
            .truncate(truncate)
            .open(&path)
            .ok();
        let buf = Self {
            lines: Arc::new(Mutex::new(VecDeque::with_capacity(MAX_LOG_LINES))),
            file: Arc::new(Mutex::new(file)),
            path,
        };
        buf.push_raw(&format!(
            "=== RawTorrent Desktop [{mode_label}] started (pid={}) ===",
            std::process::id()
        ));
        buf
    }

    pub fn push_raw(&self, line: &str) {
        let trimmed = line.trim_end_matches(&['\r', '\n'][..]);
        if trimmed.is_empty() {
            return;
        }
        if let Ok(mut lines) = self.lines.lock() {
            if lines.len() >= MAX_LOG_LINES {
                lines.pop_front();
            }
            lines.push_back(trimmed.to_string());
        }
        if let Ok(mut guard) = self.file.lock() {
            if let Some(f) = guard.as_mut() {
                let _ = writeln!(f, "{trimmed}");
                let _ = f.flush();
            }
        }
    }

    pub fn clear_memory(&self) {
        if let Ok(mut lines) = self.lines.lock() {
            lines.clear();
        }
    }

    pub fn snapshot_lines(&self) -> Vec<String> {
        self.lines
            .lock()
            .map(|l| l.iter().cloned().collect())
            .unwrap_or_default()
    }
}

struct TeeLogWriter {
    buf: SharedLogBuffer,
    pending: Vec<u8>,
}

impl Write for TeeLogWriter {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.pending.extend_from_slice(data);
        while let Some(pos) = self.pending.iter().position(|&b| b == b'\n') {
            let chunk: Vec<u8> = self.pending.drain(..=pos).collect();
            let text = String::from_utf8_lossy(&chunk);
            self.buf.push_raw(&text);
        }
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        if !self.pending.is_empty() {
            let text = String::from_utf8_lossy(&self.pending).to_string();
            self.pending.clear();
            self.buf.push_raw(&text);
        }
        Ok(())
    }
}

impl Drop for TeeLogWriter {
    fn drop(&mut self) {
        let _ = self.flush();
    }
}

#[derive(Clone)]
struct TeeMakeWriter(SharedLogBuffer);

impl<'a> MakeWriter<'a> for TeeMakeWriter {
    type Writer = TeeLogWriter;

    fn make_writer(&'a self) -> Self::Writer {
        TeeLogWriter {
            buf: self.0.clone(),
            pending: Vec::new(),
        }
    }
}

pub fn init_logging(log_path: PathBuf, mode_label: &str) -> SharedLogBuffer {
    let buf = SharedLogBuffer::open(log_path, mode_label);
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        EnvFilter::new(
            "info,rawtorrent_core=info,rawtorrent_desktop=info,librqbit=warn,librqbit_dht=warn",
        )
    });
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(false)
        .with_target(true)
        .with_writer(TeeMakeWriter(buf.clone()))
        .try_init();
    buf
}

pub fn app_dirs() -> (PathBuf, PathBuf, PathBuf) {
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    let download_dir = home.join("Downloads").join("RawTorrent");
    let data_dir = home.join(".rawtorrent");
    let log_path = data_dir.join("desktop.log");
    let _ = std::fs::create_dir_all(&download_dir);
    let _ = std::fs::create_dir_all(&data_dir);
    (download_dir, data_dir, log_path)
}

//! Future Stremio-style media streaming reservation.
//!
//! Keeps clean room for instant video/audio playback over a local loopback HTTP
//! `206 Partial Content` range server (`127.0.0.1`) compatible with ExoPlayer/Media3,
//! mpv/libmpv, VLC, and Flutter `media_kit`.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamConfig {
    /// Bytes to prioritize sequentially ahead of the current playback cursor.
    pub read_ahead_bytes: u64,
    /// Bytes at the start of the file (MKV EBML / MP4 header) to always grab first.
    pub header_bytes: u64,
    /// Bytes at the end of the file (MP4 `moov` atom / MKV cues) for instant seeking.
    pub tail_bytes: u64,
}

impl Default for StreamConfig {
    fn default() -> Self {
        Self {
            read_ahead_bytes: 24 * 1024 * 1024, // 24 MiB sliding buffer
            header_bytes: 4 * 1024 * 1024,      // 4 MiB head
            tail_bytes: 4 * 1024 * 1024,        // 4 MiB tail (moov / seek index)
        }
    }
}

/// Piece ranges that must be prioritized urgently for smooth seeking & playback.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamWindow {
    pub header_pieces: (u32, u32),
    pub tail_pieces: (u32, u32),
    pub active_pieces: (u32, u32),
}

/// Localhost URL handed to any external or embedded media player.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoopbackStreamEndpoint {
    pub session_id: String,
    pub file_index: usize,
    pub url: String,
    pub supports_range_requests: bool,
}

impl LoopbackStreamEndpoint {
    pub fn build(port: u16, torrent_id: usize, file_index: usize, session_id: String) -> Self {
        Self {
            session_id,
            file_index,
            url: format!("http://127.0.0.1:{port}/torrents/{torrent_id}/stream/{file_index}"),
            supports_range_requests: true,
        }
    }
}

/// Compute urgent head, tail, and cursor read-ahead piece ranges for a media file.
pub fn calculate_stream_window(
    file_byte_offset_in_torrent: u64,
    file_len: u64,
    piece_length: u64,
    cursor_byte_in_file: u64,
    cfg: &StreamConfig,
) -> Option<StreamWindow> {
    if file_len == 0 || piece_length == 0 {
        return None;
    }

    let file_end = file_byte_offset_in_torrent.saturating_add(file_len).saturating_sub(1);
    let last_piece = (file_end / piece_length) as u32;
    let first_piece = (file_byte_offset_in_torrent / piece_length) as u32;

    let header_end = file_byte_offset_in_torrent
        .saturating_add(cfg.header_bytes.min(file_len))
        .saturating_sub(1);
    let header_end_piece = ((header_end / piece_length) as u32).min(last_piece);

    let tail_start = file_end.saturating_sub(cfg.tail_bytes.min(file_len));
    let tail_start_piece = ((tail_start / piece_length) as u32).max(first_piece);

    let clamped_cursor = cursor_byte_in_file.min(file_len.saturating_sub(1));
    let abs_cursor = file_byte_offset_in_torrent.saturating_add(clamped_cursor);
    let abs_cursor_end = abs_cursor
        .saturating_add(cfg.read_ahead_bytes)
        .min(file_end);

    Some(StreamWindow {
        header_pieces: (first_piece, header_end_piece),
        tail_pieces: (tail_start_piece, last_piece),
        active_pieces: (
            (abs_cursor / piece_length) as u32,
            (abs_cursor_end / piece_length) as u32,
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calculates_head_tail_and_seek_window() {
        let piece_len = 1024 * 1024; // 1 MiB
        let file_len = 100 * 1024 * 1024; // 100 MiB
        let cfg = StreamConfig::default();

        let w = calculate_stream_window(0, file_len, piece_len, 40 * piece_len, &cfg).unwrap();
        assert_eq!(w.header_pieces, (0, 3));
        assert_eq!(w.tail_pieces, (95, 99));
        assert_eq!(w.active_pieces, (40, 64));
    }
}

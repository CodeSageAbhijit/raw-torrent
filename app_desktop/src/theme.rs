//! Pure Apple Music Light & OLED Dark theme tokens, offline Plus Jakarta Sans
//! font registration, deterministic artwork gradients, and time/size formatters.

use gpui::{App, Hsla, rgb, rgba};
use std::borrow::Cow;

pub const APP_FONT: &str = "Plus Jakarta Sans";

#[derive(Clone, Copy)]
pub struct MusicPalette {
    pub is_dark: bool,
    pub bg: Hsla,
    pub grouped_bg: Hsla,
    pub sidebar_bg: Hsla,
    pub card: Hsla,
    pub card_elevated: Hsla,
    pub fill: Hsla,
    pub hairline: Hsla,
    pub text: Hsla,
    pub text_secondary: Hsla,
    pub text_tertiary: Hsla,
    pub accent: Hsla,
    pub accent_soft: Hsla,
    pub green: Hsla,
    pub green_soft: Hsla,
    pub amber: Hsla,
    pub blue: Hsla,
    pub purple: Hsla,
    pub teal: Hsla,
}

impl MusicPalette {
    pub fn light() -> Self {
        Self {
            is_dark: false,
            bg: rgb(0xFFFFFF).into(),
            grouped_bg: rgb(0xF5F5F7).into(),
            sidebar_bg: rgb(0xF2F2F7).into(),
            card: rgb(0xFFFFFF).into(),
            card_elevated: rgb(0xFFFFFF).into(),
            fill: rgb(0xEEEEF3).into(),
            hairline: rgb(0xE2E2E8).into(),
            text: rgb(0x0D0D10).into(),
            text_secondary: rgb(0x636369).into(),
            text_tertiary: rgb(0x9A9AA2).into(),
            accent: rgb(0xFA243C).into(),
            accent_soft: rgba(0xFA243C1A).into(),
            green: rgb(0x28A745).into(),
            green_soft: rgba(0x28A74518).into(),
            amber: rgb(0xF59E0B).into(),
            blue: rgb(0x007AFF).into(),
            purple: rgb(0x8E2DE2).into(),
            teal: rgb(0x00B4A0).into(),
        }
    }

    pub fn dark() -> Self {
        Self {
            is_dark: true,
            bg: rgb(0x000000).into(),
            grouped_bg: rgb(0x0B0B0D).into(),
            sidebar_bg: rgb(0x111113).into(),
            card: rgb(0x1C1C1E).into(),
            card_elevated: rgb(0x262629).into(),
            fill: rgb(0x2C2C2E).into(),
            hairline: rgb(0x343438).into(),
            text: rgb(0xFFFFFF).into(),
            text_secondary: rgb(0x98989F).into(),
            text_tertiary: rgb(0x6E6E73).into(),
            accent: rgb(0xFA2D48).into(),
            accent_soft: rgba(0xFA2D482B).into(),
            green: rgb(0x30D158).into(),
            green_soft: rgba(0x30D15826).into(),
            amber: rgb(0xFF9F0A).into(),
            blue: rgb(0x0A84FF).into(),
            purple: rgb(0xBF5AF2).into(),
            teal: rgb(0x40C8E0).into(),
        }
    }
}

pub fn load_embedded_fonts(cx: &App) {
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(
            include_bytes!("../../app_flutter/assets/fonts/PlusJakartaSans-Regular.ttf")
                .as_slice(),
        ),
        Cow::Borrowed(
            include_bytes!("../../app_flutter/assets/fonts/PlusJakartaSans-Medium.ttf").as_slice(),
        ),
        Cow::Borrowed(
            include_bytes!("../../app_flutter/assets/fonts/PlusJakartaSans-SemiBold.ttf")
                .as_slice(),
        ),
        Cow::Borrowed(
            include_bytes!("../../app_flutter/assets/fonts/PlusJakartaSans-Bold.ttf").as_slice(),
        ),
        Cow::Borrowed(
            include_bytes!("../../app_flutter/assets/fonts/PlusJakartaSans-ExtraBold.ttf")
                .as_slice(),
        ),
    ];
    if let Err(err) = cx.text_system().add_fonts(fonts) {
        tracing::warn!(error = %format!("{err:#}"), "Could not register embedded Plus Jakarta Sans fonts");
    }
}

pub fn artwork_gradient(seed: &str) -> (Hsla, Hsla, Hsla) {
    const PALETTES: &[(u32, u32, u32)] = &[
        (0xFA243C, 0xFF6B4A, 0x8B1538),
        (0x007AFF, 0x5AC8FA, 0x1D3B8B),
        (0x8E2DE2, 0x4A00E0, 0x2B0F54),
        (0x11998E, 0x38EF7D, 0x0B4F4A),
        (0xFF512F, 0xDD2476, 0x6B1037),
        (0xF7971E, 0xFFD200, 0x9C4D06),
        (0x1A2980, 0x26D0CE, 0x0C184F),
        (0xE94057, 0xF27121, 0x8A2387),
    ];
    let mut h: u64 = 0;
    for b in seed.bytes() {
        h = (h.wrapping_mul(31).wrapping_add(b as u64)) & 0x7FFF_FFFF;
    }
    let (a, b, c) = PALETTES[(h as usize) % PALETTES.len()];
    (rgb(a).into(), rgb(b).into(), rgb(c).into())
}

pub fn fmt_size(bytes: u64) -> String {
    if bytes == 0 {
        return "0 B".to_string();
    }
    let kb = bytes as f64 / 1024.0;
    let mb = kb / 1024.0;
    let gb = mb / 1024.0;
    if gb >= 1.0 {
        format!("{gb:.2} GB")
    } else if mb >= 1.0 {
        format!("{mb:.1} MB")
    } else if kb >= 1.0 {
        format!("{kb:.0} KB")
    } else {
        format!("{bytes} B")
    }
}

pub fn fmt_elapsed(secs: u64) -> String {
    if secs < 3600 {
        format!("{:02}:{:02}", secs / 60, secs % 60)
    } else {
        format!("{}h {:02}m", secs / 3600, (secs % 3600) / 60)
    }
}

pub fn fmt_eta(eta_secs: Option<u64>, finished: bool, paused: bool) -> String {
    if finished {
        return "Done".to_string();
    }
    if paused {
        return "Paused".to_string();
    }
    match eta_secs {
        Some(s) if s > 0 && s < 60 => format!("{s}s left"),
        Some(s) if s >= 60 && s < 3600 => format!("{}m {:02}s left", s / 60, s % 60),
        Some(s) if s >= 3600 => format!("{}h {:02}m left", s / 3600, (s % 3600) / 60),
        _ => "Calculating…".to_string(),
    }
}

pub fn fmt_eta_with_stall(
    eta_secs: Option<u64>,
    finished: bool,
    paused: bool,
    stall_status: &str,
    stall_secs: u64,
) -> String {
    if finished {
        return "Done".to_string();
    }
    if paused {
        return "Paused".to_string();
    }
    match stall_status {
        "no_seeders" => "No seeders".to_string(),
        "no_peers" => "No peers yet".to_string(),
        "stalled" => format!("Stalled ({})", fmt_elapsed(stall_secs)),
        "error" => "Error".to_string(),
        _ => fmt_eta(eta_secs, false, false),
    }
}

pub fn stall_warning_info(
    stall_status: &str,
    stall_secs: u64,
    live_seeders: u32,
    error_message: Option<&str>,
) -> Option<(String, bool)> {
    match stall_status {
        "no_seeders" => Some((
            format!(
                "No seeders online for {} — this torrent looks dead. You can keep waiting or delete it.",
                fmt_elapsed(stall_secs)
            ),
            true,
        )),
        "no_peers" => Some((
            format!(
                "No peers found after {} — try waiting briefly, or remove/delete if it stays stuck.",
                fmt_elapsed(stall_secs)
            ),
            false,
        )),
        "stalled" => Some((
            format!(
                "No data received for {} — peer swarm is stalled.",
                fmt_elapsed(stall_secs)
            ),
            true,
        )),
        "low_seeders" => Some((
            format!(
                "Low seeders ({} online) — download may be very slow or stop unexpectedly.",
                live_seeders
            ),
            false,
        )),
        "error" => Some((
            error_message
                .filter(|m| !m.is_empty())
                .unwrap_or("Torrent hit an engine error.")
                .to_string(),
            true,
        )),
        _ => None,
    }
}

pub fn fmt_session_timing(elapsed_secs: u64, eta_secs: Option<u64>, finished: bool, paused: bool) -> String {
    let e = fmt_elapsed(elapsed_secs);
    if finished {
        format!("Done in {e}")
    } else if paused {
        format!("Paused · {e} elapsed")
    } else {
        format!("{e} · {}", fmt_eta(eta_secs, false, false))
    }
}

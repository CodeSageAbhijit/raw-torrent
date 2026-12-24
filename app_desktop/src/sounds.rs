//! Smooth, cohesive, zero-bloat bundled sound effects.
//! macOS uses native `/usr/bin/afplay` on a cached temp WAV; Windows uses Win32
//! `winmm::PlaySoundW` directly from embedded bytes (`SND_MEMORY | SND_ASYNC`).

#[derive(Clone, Copy, Debug)]
pub enum SoundKind {
    Nav,
    Click,
    Toggle,
    Add,
    Complete,
    Error,
    Logo,
    UiOff,
}

impl SoundKind {
    fn bytes(self) -> &'static [u8] {
        match self {
            SoundKind::Nav => include_bytes!("../assets/sounds/sfx_nav.wav"),
            SoundKind::Click => include_bytes!("../assets/sounds/sfx_click.wav"),
            SoundKind::Toggle => include_bytes!("../assets/sounds/sfx_toggle.wav"),
            SoundKind::Add => include_bytes!("../assets/sounds/sfx_add.wav"),
            SoundKind::Complete => include_bytes!("../assets/sounds/sfx_complete.wav"),
            SoundKind::Error => include_bytes!("../assets/sounds/sfx_error.wav"),
            SoundKind::Logo => include_bytes!("../assets/sounds/sfx_logo.wav"),
            SoundKind::UiOff => include_bytes!("../assets/sounds/sfx_uoff.wav"),
        }
    }

    #[cfg(target_os = "macos")]
    fn file_name(self) -> &'static str {
        match self {
            SoundKind::Nav => "rawtorrent_sfx_nav_v2.wav",
            SoundKind::Click => "rawtorrent_sfx_click_v2.wav",
            SoundKind::Toggle => "rawtorrent_sfx_toggle_v2.wav",
            SoundKind::Add => "rawtorrent_sfx_add_v2.wav",
            SoundKind::Complete => "rawtorrent_sfx_complete_v2.wav",
            SoundKind::Error => "rawtorrent_sfx_error_v2.wav",
            SoundKind::Logo => "rawtorrent_sfx_logo_v2.wav",
            SoundKind::UiOff => "rawtorrent_sfx_uoff_v2.wav",
        }
    }
}

pub fn play(kind: SoundKind, enabled: bool) {
    if !enabled {
        return;
    }

    #[cfg(target_os = "macos")]
    {
        let path = std::env::temp_dir().join(kind.file_name());
        std::thread::spawn(move || {
            let bytes = kind.bytes();
            let needs_write = std::fs::metadata(&path)
                .map(|m| m.len() as usize != bytes.len())
                .unwrap_or(true);
            if needs_write {
                let _ = std::fs::write(&path, bytes);
            }
            let _ = std::process::Command::new("/usr/bin/afplay")
                .arg("-v")
                .arg("0.55")
                .arg(&path)
                .status();
        });
    }

    #[cfg(target_os = "windows")]
    {
        const SND_ASYNC: u32 = 0x0001;
        const SND_NODEFAULT: u32 = 0x0002;
        const SND_MEMORY: u32 = 0x0004;
        #[link(name = "winmm")]
        unsafe extern "system" {
            fn PlaySoundW(psz_sound: *const u8, hmod: usize, fdw_sound: u32) -> i32;
        }
        let data = kind.bytes();
        unsafe {
            let _ = PlaySoundW(data.as_ptr(), 0, SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
        }
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = kind.bytes();
    }
}

pub fn notify_complete(title: &str, body: &str) {
    #[cfg(target_os = "macos")]
    {
        let escaped_title = title.replace('"', "'");
        let escaped_body = body.replace('"', "'");
        let script = format!(
            "display notification \"{escaped_body}\" with title \"{escaped_title}\""
        );
        let _ = std::process::Command::new("/usr/bin/osascript")
            .arg("-e")
            .arg(script)
            .spawn();
    }

    #[cfg(not(target_os = "macos"))]
    {
        let _ = (title, body);
    }
}

fn narration_bytes(act: usize) -> &'static [u8] {
    match act {
        0 => include_bytes!("../assets/narration/narr_act1.mp3"),
        1 => include_bytes!("../assets/narration/narr_act2.mp3"),
        2 => include_bytes!("../assets/narration/narr_act3.mp3"),
        3 => include_bytes!("../assets/narration/narr_act4.mp3"),
        4 => include_bytes!("../assets/narration/narr_act5.mp3"),
        5 => include_bytes!("../assets/narration/narr_act6.mp3"),
        6 => include_bytes!("../assets/narration/narr_act7.mp3"),
        7 => include_bytes!("../assets/narration/narr_act8.mp3"),
        8 => include_bytes!("../assets/narration/narr_act9.mp3"),
        _ => include_bytes!("../assets/narration/narr_act10.mp3"),
    }
}

#[cfg(target_os = "macos")]
static NARR_CHILD: std::sync::OnceLock<std::sync::Mutex<Option<std::process::Child>>> =
    std::sync::OnceLock::new();

pub fn stop_narration() {
    #[cfg(target_os = "macos")]
    {
        if let Some(m) = NARR_CHILD.get() {
            if let Ok(mut g) = m.lock() {
                if let Some(mut child) = g.take() {
                    let _ = child.kill();
                    let _ = child.wait();
                }
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        #[link(name = "winmm")]
        unsafe extern "system" {
            fn mciSendStringW(
                lpsz_command: *const u16,
                lpsz_return_string: *mut u16,
                cch_return: u32,
                hwnd_callback: usize,
            ) -> u32;
        }
        let cmd: Vec<u16> = "close rawtorrent_narr\0".encode_utf16().collect();
        unsafe {
            let _ = mciSendStringW(cmd.as_ptr(), std::ptr::null_mut(), 0, 0);
        }
    }
}

pub fn play_narration(act: usize, enabled: bool) {
    stop_narration();
    if !enabled {
        return;
    }

    let bytes = narration_bytes(act);
    let path = std::env::temp_dir().join(format!("rawtorrent_narr_andrew_v3_act{}.mp3", act + 1));
    let needs_write = std::fs::metadata(&path)
        .map(|m| m.len() as usize != bytes.len())
        .unwrap_or(true);
    if needs_write {
        let _ = std::fs::write(&path, bytes);
    }

    #[cfg(target_os = "macos")]
    {
        let child = std::process::Command::new("/usr/bin/afplay")
            .arg("-v")
            .arg("0.9")
            .arg(&path)
            .spawn()
            .ok();
        let slot = NARR_CHILD.get_or_init(|| std::sync::Mutex::new(None));
        if let Ok(mut g) = slot.lock() {
            *g = child;
        }
    }

    #[cfg(target_os = "windows")]
    {
        #[link(name = "winmm")]
        unsafe extern "system" {
            fn mciSendStringW(
                lpsz_command: *const u16,
                lpsz_return_string: *mut u16,
                cch_return: u32,
                hwnd_callback: usize,
            ) -> u32;
        }
        let p = path.to_string_lossy().replace('"', "");
        let open: Vec<u16> = format!("open \"{p}\" type mpegvideo alias rawtorrent_narr\0")
            .encode_utf16()
            .collect();
        let play_cmd: Vec<u16> = "play rawtorrent_narr\0".encode_utf16().collect();
        unsafe {
            let _ = mciSendStringW(open.as_ptr(), std::ptr::null_mut(), 0, 0);
            let _ = mciSendStringW(play_cmd.as_ptr(), std::ptr::null_mut(), 0, 0);
        }
    }
}

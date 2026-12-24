//! 60 FPS Instagram-Reel-style animated BitTorrent explainer.
//! Features real composite Device Models (Laptop, Server, Phone, Desktop) and a
//! classic 2-vertical-line TCP-style sequence diagram for the Handshake protocol,
//! synced to exact sentence timestamps of `en-US-AndrewMultilingualNeural`.

use crate::theme::MusicPalette;
use gpui::{
    Bounds, IntoElement, Pixels, canvas, div, fill, linear_color_stop, linear_gradient, point,
    prelude::*, px, rgb, rgba, size,
};

pub struct Beat {
    pub start: f32,
    pub end: f32,
    pub caption: &'static str,
}

pub struct Reel {
    pub label: &'static str,
    pub duration_secs: f32,
    pub color: u32,
    pub beats: &'static [Beat],
}

pub const CHAPTERS: [Reel; 10] = [
    Reel {
        label: "01 · Slice It",
        duration_secs: 11.4,
        color: 0xFA243C,
        beats: &[
            Beat { start: 0.05, end: 1.72, caption: "Start with one huge file." },
            Beat { start: 1.72, end: 4.88, caption: "The creator slices it into tiny equal pieces." },
            Beat { start: 4.88, end: 8.55, caption: "Each piece gets its own secret SHA fingerprint." },
            Beat { start: 8.55, end: 11.32, caption: "Zip those up → you get a magnet link." },
        ],
    },
    Reel {
        label: "02 · Find Peers",
        duration_secs: 10.99,
        color: 0x007AFF,
        beats: &[
            Beat { start: 0.05, end: 2.87, caption: "Open that link — knowing zero people." },
            Beat { start: 2.87, end: 7.51, caption: "Blast pings: Trackers · DHT · PEX · Wi-Fi." },
            Beat { start: 7.51, end: 8.25, caption: "Boom." },
            Beat { start: 8.25, end: 10.91, caption: "Real IP addresses fly right back!" },
        ],
    },
    Reel {
        label: "03 · Handshake",
        duration_secs: 19.51,
        color: 0x8E2DE2,
        beats: &[
            Beat { start: 0.05, end: 3.39, caption: "Before any data moves: the Handshake." },
            Beat { start: 3.39, end: 7.11, caption: "Step 1 · Open TCP / uTP socket." },
            Beat { start: 7.11, end: 11.51, caption: "Step 2 · Swap 68B Handshake (match infohash)." },
            Beat { start: 11.50, end: 14.65, caption: "Step 3 · Trade BITFIELD checklist." },
            Beat { start: 14.65, end: 16.25, caption: "Step 4 · Send INTERESTED." },
            Beat { start: 16.25, end: 17.85, caption: "Step 5 · UNCHOKE!" },
            Beat { start: 17.85, end: 19.44, caption: "Green light to download." },
        ],
    },
    Reel {
        label: "04 · Pipeline",
        duration_secs: 12.24,
        color: 0x00B4A0,
        beats: &[
            Beat { start: 0.05, end: 1.87, caption: "Zoom into a single piece." },
            Beat { start: 1.87, end: 5.04, caption: "Cut it into 16 KiB blocks." },
            Beat { start: 5.05, end: 8.58, caption: "Fire dozens of REQUESTs — never waiting." },
            Beat { start: 8.58, end: 12.16, caption: "Data pours down the pipe at full speed!" },
        ],
    },
    Reel {
        label: "05 · Peer 2 Joins",
        duration_secs: 13.15,
        color: 0xF59E0B,
        beats: &[
            Beat { start: 0.05, end: 2.29, caption: "Here’s where torrents get crazy fast." },
            Beat { start: 2.29, end: 4.14, caption: "A 2nd peer joins the party." },
            Beat { start: 4.14, end: 6.84, caption: "Creator sends Piece #0 → Peer 2." },
            Beat { start: 6.84, end: 10.27, caption: "Meanwhile, Peer 1 uploads Piece #2!" },
            Beat { start: 10.27, end: 13.07, caption: "Every downloader becomes a helper." },
        ],
    },
    Reel {
        label: "06 · The Swarm",
        duration_secs: 12.93,
        color: 0xFA2D48,
        beats: &[
            Beat { start: 0.05, end: 2.48, caption: "Put everyone together → a SWARM." },
            Beat { start: 2.48, end: 5.33, caption: "Leechers download & share together." },
            Beat { start: 5.32, end: 8.56, caption: "Seeders hit 100% and keep uploading." },
            Beat { start: 8.56, end: 9.96, caption: "Stuck on a slow peer?" },
            Beat { start: 9.97, end: 12.86, caption: "Smart Rescue steals it from a fast one!" },
        ],
    },
    Reel {
        label: "07 · SHA Verify",
        duration_secs: 12.81,
        color: 0x28A745,
        beats: &[
            Beat { start: 0.05, end: 1.98, caption: "How do we block garbage data?" },
            Beat { start: 1.98, end: 5.66, caption: "Every piece hits the SHA hash scanner." },
            Beat { start: 5.66, end: 6.82, caption: "Exact match?" },
            Beat { start: 6.82, end: 8.96, caption: "Locked in ✓ and shared with everyone." },
            Beat { start: 8.96, end: 10.30, caption: "One bad bit?" },
            Beat { start: 10.30, end: 12.73, caption: "Smashed ✗ and downloaded again." },
        ],
    },
    Reel {
        label: "08 · Final File",
        duration_secs: 11.93,
        color: 0x30D158,
        beats: &[
            Beat { start: 0.05, end: 3.30, caption: "Pieces drop in totally out of order." },
            Beat { start: 3.30, end: 6.48, caption: "Each knows its exact seat on your disk." },
            Beat { start: 6.48, end: 9.48, caption: "Snaps right in — zero extra copying." },
            Beat { start: 9.48, end: 11.85, caption: "One complete, byte-perfect file." },
        ],
    },
    Reel {
        label: "09 · Why Faster?",
        duration_secs: 14.52,
        color: 0xFF6B4A,
        beats: &[
            Beat { start: 0.05, end: 2.37, caption: "Why is a torrent faster than normal downloads?" },
            Beat { start: 2.37, end: 6.95, caption: "Normal: 1 server = traffic jam." },
            Beat { start: 6.96, end: 11.05, caption: "Torrent: dozens of devices blast pieces at once!" },
            Beat { start: 11.04, end: 14.44, caption: "Zero bottleneck → pipe stays packed at max speed." },
        ],
    },
    Reel {
        label: "10 · Give & Take",
        duration_secs: 17.54,
        color: 0x34D399,
        beats: &[
            Beat { start: 0.05, end: 3.12, caption: "Torrents survive on a Give & Take rule." },
            Beat { start: 3.12, end: 7.59, caption: "Share pieces back → faster download rewards!" },
            Beat { start: 7.59, end: 13.50, caption: "Everyone leaves at 100%? 0 seeders = DEAD torrent." },
            Beat { start: 13.51, end: 17.47, caption: "Seeding keeps the file alive for newcomers." },
        ],
    },
];

pub fn active_beat(reel_idx: usize, elapsed: f32) -> (usize, f32, &'static str) {
    let reel = &CHAPTERS[reel_idx.min(CHAPTERS.len() - 1)];
    for (i, b) in reel.beats.iter().enumerate() {
        if elapsed < b.end || i == reel.beats.len() - 1 {
            let span = (b.end - b.start).max(0.2);
            let local = ((elapsed - b.start) / span).clamp(0.0, 1.0);
            return (i, local, b.caption);
        }
    }
    (0, 0.0, "")
}

fn ease_out_cubic(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

fn ease_out_back(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    let c1 = 1.70158;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

/// Draw crisp composite hardware devices instead of bare rectangles!
#[derive(Clone, Copy)]
enum DeviceKind {
    Laptop,
    Server,
    Phone,
    Desktop,
}

fn paint_device(
    win: &mut gpui::Window,
    ox: Pixels,
    oy: Pixels,
    x: f32,
    y: f32,
    scale: f32,
    kind: DeviceKind,
    col: gpui::Hsla,
) {
    let q = |w: &mut gpui::Window, dx: f32, dy: f32, bw: f32, bh: f32, c: gpui::Hsla| {
        w.paint_quad(fill(
            Bounds {
                origin: point(ox + px(x + dx - bw * 0.5), oy + px(y + dy - bh * 0.5)),
                size: size(px(bw), px(bh)),
            },
            c,
        ));
    };
    let white: gpui::Hsla = rgb(0xFFFFFF).into();
    let dark: gpui::Hsla = rgb(0x0D0D12).into();

    // Soft ambient halo
    q(win, 0.0, 0.0, 74.0 * scale, 64.0 * scale, col.opacity(0.16));

    match kind {
        DeviceKind::Laptop => {
            // Lid / bezel
            q(win, 0.0, -5.0 * scale, 54.0 * scale, 36.0 * scale, col);
            // Screen panel
            q(win, 0.0, -5.0 * scale, 46.0 * scale, 28.0 * scale, dark);
            // Screen glow bar
            q(win, 0.0, -8.0 * scale, 26.0 * scale, 4.0 * scale, col);
            q(win, -4.0 * scale, 0.0, 18.0 * scale, 3.0 * scale, white.opacity(0.65));
            // Camera dot
            q(win, 0.0, -21.0 * scale, 3.0 * scale, 3.0 * scale, white.opacity(0.8));
            // Keyboard base
            q(win, 0.0, 16.0 * scale, 68.0 * scale, 6.0 * scale, col);
            q(win, 0.0, 15.0 * scale, 18.0 * scale, 2.0 * scale, dark.opacity(0.6));
        }
        DeviceKind::Server => {
            // Tall rack chassis
            q(win, 0.0, 0.0, 48.0 * scale, 58.0 * scale, col);
            q(win, 0.0, 0.0, 40.0 * scale, 50.0 * scale, dark);
            // 3 stacked blade units + status LEDs
            for i in [-1.0_f32, 0.0, 1.0] {
                let by = i * 14.0 * scale;
                q(win, 0.0, by, 34.0 * scale, 10.0 * scale, col.opacity(0.45));
                q(win, -11.0 * scale, by, 4.0 * scale, 4.0 * scale, white);
                q(win, 7.0 * scale, by, 14.0 * scale, 2.5 * scale, col);
            }
        }
        DeviceKind::Phone => {
            // Sleek rounded body
            q(win, 0.0, 0.0, 30.0 * scale, 54.0 * scale, col);
            q(win, 0.0, 0.0, 24.0 * scale, 46.0 * scale, dark);
            // Dynamic Island notch
            q(win, 0.0, -19.0 * scale, 9.0 * scale, 3.0 * scale, col);
            // Screen progress line
            q(win, 0.0, -2.0 * scale, 15.0 * scale, 4.0 * scale, col);
            // Home indicator
            q(win, 0.0, 19.0 * scale, 10.0 * scale, 2.0 * scale, white.opacity(0.8));
        }
        DeviceKind::Desktop => {
            // Monitor + stand + base
            q(win, 0.0, -6.0 * scale, 56.0 * scale, 36.0 * scale, col);
            q(win, 0.0, -6.0 * scale, 48.0 * scale, 28.0 * scale, dark);
            q(win, 0.0, -6.0 * scale, 28.0 * scale, 4.0 * scale, col);
            q(win, 0.0, 16.0 * scale, 10.0 * scale, 10.0 * scale, col);
            q(win, 0.0, 22.0 * scale, 30.0 * scale, 4.0 * scale, col);
        }
    }
}

/// 60 FPS animated stage for Reels 01, 02, 04–08 using real hardware Device Models!
fn paint_reel_motion(
    bounds: Bounds<Pixels>,
    reel_idx: usize,
    beat: usize,
    bp: f32,
    t: f32,
    window: &mut gpui::Window,
) {
    let w = (bounds.size.width / px(1.0)).max(240.0);
    let h = (bounds.size.height / px(1.0)).max(180.0);
    let ox = bounds.origin.x;
    let oy = bounds.origin.y;
    let cx = w * 0.5;
    let cy = h * 0.44;
    let white: gpui::Hsla = rgb(0xFFFFFF).into();
    let red: gpui::Hsla = rgb(0xFA243C).into();
    let blue: gpui::Hsla = rgb(0x0A84FF).into();
    let purple: gpui::Hsla = rgb(0xBF5AF2).into();
    let teal: gpui::Hsla = rgb(0x40C8E0).into();
    let amber: gpui::Hsla = rgb(0xFF9F0A).into();
    let green: gpui::Hsla = rgb(0x30D158).into();
    let dim: gpui::Hsla = rgba(0xFFFFFF22).into();

    let box_at = |win: &mut gpui::Window, x: f32, y: f32, bw: f32, bh: f32, col: gpui::Hsla| {
        if bw <= 0.5 || bh <= 0.5 {
            return;
        }
        win.paint_quad(fill(
            Bounds {
                origin: point(ox + px(x - bw * 0.5), oy + px(y - bh * 0.5)),
                size: size(px(bw), px(bh)),
            },
            col,
        ));
    };
    let ring = |win: &mut gpui::Window, x: f32, y: f32, r: f32, dot_r: f32, segs: usize, col: gpui::Hsla| {
        for i in 0..segs {
            let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
            box_at(win, x + a.cos() * r, y + a.sin() * r, dot_r, dot_r, col);
        }
    };
    let fly = |win: &mut gpui::Window, x1: f32, y1: f32, x2: f32, y2: f32, prog: f32, r: f32, col: gpui::Hsla| {
        let f = prog.rem_euclid(1.0);
        let x = x1 + (x2 - x1) * f;
        let y = y1 + (y2 - y1) * f - (f * std::f32::consts::PI).sin() * 14.0;
        box_at(win, x, y, r * 2.4, r * 2.4, col.opacity(0.32));
        box_at(win, x, y, r * 1.4, r * 1.4, col);
        box_at(win, x, y, r * 0.55, r * 0.55, white);
    };
    let line_dots = |win: &mut gpui::Window, x1: f32, y1: f32, x2: f32, y2: f32, col: gpui::Hsla| {
        for i in 0..=24 {
            let f = i as f32 / 24.0;
            box_at(win, x1 + (x2 - x1) * f, y1 + (y2 - y1) * f, 2.2, 2.2, col);
        }
    };

    let e = ease_out_back(bp.min(1.0));
    let ec = ease_out_cubic(bp.min(1.0));

    match reel_idx {
        // REEL 1: Creator Server -> huge file -> slices -> SHA fingerprints -> magnet link
        0 => match beat {
            0 => {
                paint_device(window, ox, oy, w * 0.25, cy, 1.05, DeviceKind::Server, green);
                let s = 92.0 * e + (t * 4.0).sin() * 3.0;
                box_at(window, w * 0.58, cy, s, s * 1.15, red);
                box_at(window, w * 0.58, cy - 18.0, s * 0.56, 7.0, white.opacity(0.85));
                box_at(window, w * 0.58, cy, s * 0.42, 7.0, white.opacity(0.55));
            }
            1 => {
                let gap = 12.0 + ec * 24.0;
                for i in 0..6 {
                    let col = [red, blue, teal, amber, purple, green][i];
                    let x = cx + ((i % 3) as f32 - 1.0) * (54.0 + gap);
                    let y = cy + ((i / 3) as f32 - 0.5) * (46.0 + gap * 0.8) + (t * 6.0 + i as f32).sin() * 4.0;
                    box_at(window, x, y, 50.0, 38.0, col);
                }
                box_at(window, cx - 140.0 + ec * 280.0, cy, 4.0, 150.0, white);
            }
            2 => {
                for i in 0..6 {
                    let col = [red, blue, teal, amber, purple, green][i];
                    let x = cx + ((i % 3) as f32 - 1.0) * 82.0;
                    let y = cy + ((i / 3) as f32 - 0.5) * 66.0;
                    box_at(window, x, y, 52.0, 38.0, col.opacity(0.85));
                    let stamp = ease_out_back(((bp - i as f32 * 0.09) * 2.4).clamp(0.0, 1.0));
                    box_at(window, x, y, 22.0 * stamp, 22.0 * stamp, white);
                    box_at(window, x, y, 10.0 * stamp, 10.0 * stamp, col);
                }
            }
            _ => {
                for i in 0..6 {
                    let ang = (i as f32 / 6.0) * std::f32::consts::TAU + t * 2.2;
                    let r = (1.0 - ec) * 140.0;
                    let col = [red, blue, teal, amber, purple, green][i];
                    box_at(window, cx + ang.cos() * r, cy + ang.sin() * r, 22.0, 22.0, col);
                }
                paint_device(window, ox, oy, cx, cy, 1.0 + ec * 0.2, DeviceKind::Server, red);
            }
        },

        // REEL 2: Laptop blasts discovery pings -> Phone/Desktop/Server peers appear!
        1 => {
            if beat == 0 {
                ring(window, cx, cy, 48.0 + (t * 30.0) % 45.0, 4.0, 24, blue.opacity(0.45));
                paint_device(window, ox, oy, cx, cy, 1.1, DeviceKind::Laptop, red);
            } else if beat == 1 {
                for i in 0..4 {
                    let rad = ((t * 95.0 + i as f32 * 45.0) % 180.0) + 18.0;
                    let fade = (1.0 - rad / 198.0).max(0.0);
                    ring(window, cx, cy, rad, 5.0, 32, [blue, purple, teal, amber][i].opacity(fade * 0.9));
                }
                paint_device(window, ox, oy, cx, cy, 1.05, DeviceKind::Laptop, red);
            } else {
                let peers = [
                    (w * 0.18, h * 0.25, DeviceKind::Server, green),
                    (w * 0.82, h * 0.25, DeviceKind::Desktop, green),
                    (w * 0.18, h * 0.65, DeviceKind::Phone, teal),
                    (w * 0.82, h * 0.65, DeviceKind::Laptop, green),
                    (cx, h * 0.16, DeviceKind::Server, green),
                ];
                for (i, (px_i, py_i, kind, col)) in peers.into_iter().enumerate() {
                    let x = cx + (px_i - cx) * e;
                    let y = cy + (py_i - cy) * e;
                    line_dots(window, cx, cy, x, y, dim);
                    fly(window, x, y, cx, cy, t * 0.9 + i as f32 * 0.2, 5.5, col);
                    paint_device(window, ox, oy, x, y, 0.72, kind, col);
                }
                paint_device(window, ox, oy, cx, cy, 0.95, DeviceKind::Laptop, red);
            }
        }

        // REEL 4: Server -> 16 KiB pipelined blocks -> Laptop!
        3 => match beat {
            0 => {
                let s = 72.0 + ec * 78.0;
                box_at(window, cx, cy, s, s * 0.65, teal);
            }
            1 => {
                for i in 0..8 {
                    let x = cx + ((i % 4) as f32 - 1.5) * (36.0 + ec * 14.0);
                    let y = cy + ((i / 4) as f32 - 0.5) * (34.0 + ec * 14.0);
                    box_at(window, x, y, 28.0, 26.0, teal);
                }
            }
            2 => {
                paint_device(window, ox, oy, w * 0.18, cy, 1.0, DeviceKind::Server, green);
                paint_device(window, ox, oy, w * 0.82, cy, 1.0, DeviceKind::Laptop, blue);
                for k in 0..7 {
                    fly(window, w * 0.74, cy - 16.0, w * 0.26, cy - 16.0, t * 1.6 + k as f32 * 0.14, 5.5, amber);
                }
            }
            _ => {
                paint_device(window, ox, oy, w * 0.18, cy, 1.0, DeviceKind::Server, green);
                paint_device(window, ox, oy, w * 0.82, cy, 1.0, DeviceKind::Laptop, blue);
                for k in 0..10 {
                    fly(window, w * 0.26, cy + ((k % 3) as f32 - 1.0) * 14.0, w * 0.74, cy + ((k % 3) as f32 - 1.0) * 14.0, t * 2.2 + k as f32 * 0.10, 7.0, teal);
                }
            }
        },

        // REEL 5: Server feeds Laptop & Phone, then Laptop (Peer 1) uploads straight to Phone (Peer 2)!
        4 => {
            let sx = cx;
            let sy = h * 0.22;
            let p1x = w * 0.22;
            let p1y = h * 0.62;
            let p2x = w * 0.78;
            let p2y = h * 0.62;
            line_dots(window, sx, sy, p1x, p1y, dim);
            paint_device(window, ox, oy, sx, sy, 0.9, DeviceKind::Server, green);
            paint_device(window, ox, oy, p1x, p1y, 0.9, DeviceKind::Laptop, if beat >= 3 { amber } else { blue });
            if beat >= 1 {
                let x = p2x + (1.0 - (if beat == 1 { e } else { 1.0 })) * 150.0;
                line_dots(window, sx, sy, x, p2y, dim);
                paint_device(window, ox, oy, x, p2y, 0.9, DeviceKind::Phone, blue);
            }
            if beat >= 2 {
                fly(window, sx, sy, p2x, p2y, t * 1.4, 7.5, green);
                fly(window, sx, sy, p1x, p1y, t * 1.4 + 0.5, 6.0, green);
            }
            if beat >= 3 {
                line_dots(window, p1x, p1y, p2x, p2y, amber.opacity(0.65));
                fly(window, p1x, p1y, p2x, p2y, t * 1.7, 8.5, amber);
                fly(window, p1x, p1y, p2x, p2y, t * 1.7 + 0.45, 8.5, amber);
                ring(window, p1x, p1y, 44.0 + (t * 24.0) % 24.0, 4.0, 22, amber.opacity(0.6));
            }
        }

        // REEL 6: Living Swarm mesh of Servers, Laptops, Phones & Desktops!
        5 => {
            let pts = [
                (cx, h * 0.16, DeviceKind::Server, green),
                (w * 0.19, h * 0.36, DeviceKind::Laptop, amber),
                (w * 0.81, h * 0.36, DeviceKind::Desktop, blue),
                (w * 0.25, h * 0.66, DeviceKind::Phone, teal),
                (w * 0.75, h * 0.66, DeviceKind::Laptop, if beat >= 3 { red } else { purple }),
            ];
            for i in 0..pts.len() {
                for j in (i + 1)..pts.len() {
                    line_dots(window, pts[i].0, pts[i].1, pts[j].0, pts[j].1, dim);
                    fly(window, pts[i].0, pts[i].1, pts[j].0, pts[j].1, t * 0.9 + (i + j) as f32 * 0.23, 4.5, pts[i].3);
                }
            }
            for (i, (x, y, kind, col)) in pts.into_iter().enumerate() {
                let focus = (beat == 1 && i == 1) || (beat == 2 && i == 0) || (beat >= 3 && i == 4);
                let sc = if focus { 0.95 + (t * 6.0).sin() * 0.06 } else { 0.68 };
                if focus {
                    ring(window, x, y, 42.0 + (t * 32.0) % 28.0, 4.5, 22, col.opacity(0.75));
                }
                paint_device(window, ox, oy, x, y, sc, kind, col);
            }
            if beat >= 4 {
                fly(window, pts[0].0, pts[0].1, pts[4].0, pts[4].1, t * 2.4, 9.5, amber);
            }
        }

        // REEL 7: SHA Hash Scanner
        6 => {
            box_at(window, cx, cy, 12.0, 150.0, purple.opacity(0.85));
            box_at(window, cx, cy + (t * 5.0).sin() * 56.0, 48.0, 8.0, white);
            if beat <= 1 {
                let px_cur = w * 0.16 + ec * (w * 0.34);
                box_at(window, px_cur, cy, 56.0, 56.0, teal);
            } else if beat == 2 || beat == 3 {
                let px_cur = cx + ec * (w * 0.28);
                ring(window, px_cur, cy, 34.0 + ec * 55.0, 5.0, 22, green.opacity(1.0 - ec * 0.6));
                box_at(window, px_cur, cy, 62.0, 62.0, green);
                box_at(window, px_cur, cy, 24.0, 24.0, white);
            } else {
                let shake = (t * 52.0).sin() * 8.0;
                for k in 0..8 {
                    let ang = (k as f32 / 8.0) * std::f32::consts::TAU;
                    let dist = if beat == 4 { 0.0 } else { ec * 95.0 };
                    box_at(window, cx + w * 0.16 + shake + ang.cos() * dist, cy + ang.sin() * dist, if beat == 4 { 46.0 } else { 18.0 }, if beat == 4 { 46.0 } else { 18.0 }, red);
                }
            }
        }

        // REEL 8: Pieces drop out-of-order straight into disk slots -> complete file!
        7 => {
            let n = 8usize;
            let sw = (w * 0.78) / n as f32;
            let start_x = w * 0.11;
            let by = cy + 28.0;
            let order = [5usize, 1, 7, 0, 3, 6, 2, 4];
            let filled = if beat >= 3 { n } else { ((bp + beat as f32) * 3.0).floor().min(n as f32) as usize };
            for i in 0..n {
                box_at(window, start_x + (i as f32 + 0.5) * sw, by, sw - 5.0, 44.0, dim);
            }
            for k in 0..filled {
                box_at(window, start_x + (order[k] as f32 + 0.5) * sw, by, sw - 5.0, 44.0, green);
            }
            if filled < n && beat < 3 {
                let tx = start_x + (order[filled] as f32 + 0.5) * sw;
                let fall = (t * 2.5).fract();
                box_at(window, tx, h * 0.12 + (by - h * 0.12) * ease_out_back(fall), sw - 8.0, 38.0, amber);
            }
            if beat >= 3 {
                box_at(window, cx, by, w * 0.78 + 20.0, 62.0, green.opacity(0.28));
                box_at(window, cx, by, w * 0.78, 46.0, green);
            }
        }

        // REEL 9: Traditional 1-server bottleneck vs multi-source parallel torrent blast!
        8 => {
            if beat <= 1 {
                // Single choked red server struggling to feed 3 queued devices slowly
                let sx = w * 0.22;
                paint_device(window, ox, oy, sx, cy, 1.05, DeviceKind::Server, red);
                let clients = [(w * 0.76, h * 0.24, DeviceKind::Laptop), (w * 0.76, cy, DeviceKind::Phone), (w * 0.76, h * 0.64, DeviceKind::Desktop)];
                for (i, (kx, ky, kind)) in clients.into_iter().enumerate() {
                    line_dots(window, sx, cy, kx, ky, red.opacity(0.45));
                    fly(window, sx, cy, kx, ky, t * 0.35 + i as f32 * 0.33, 5.0, red);
                    paint_device(window, ox, oy, kx, ky, 0.72, kind, rgba(0xFFFFFF66).into());
                }
                ring(window, sx, cy, 42.0 + (t * 18.0) % 24.0, 4.0, 18, red.opacity(0.7));
            } else {
                // Torrent: 4 sources blasting simultaneously straight into YOUR laptop!
                let you_x = w * 0.78;
                let sources = [
                    (w * 0.20, h * 0.18, DeviceKind::Server, green),
                    (w * 0.16, h * 0.36, DeviceKind::Desktop, blue),
                    (w * 0.20, h * 0.56, DeviceKind::Laptop, teal),
                    (w * 0.30, h * 0.72, DeviceKind::Phone, amber),
                ];
                for (i, (sx, sy, kind, col)) in sources.into_iter().enumerate() {
                    line_dots(window, sx, sy, you_x, cy, col.opacity(0.45));
                    fly(window, sx, sy, you_x, cy, t * 1.9 + i as f32 * 0.18, 7.0, col);
                    fly(window, sx, sy, you_x, cy, t * 1.9 + 0.5 + i as f32 * 0.18, 7.0, col);
                    paint_device(window, ox, oy, sx, sy, 0.72, kind, col);
                }
                ring(window, you_x, cy, 42.0 + (t * 38.0) % 30.0, 5.0, 24, green.opacity(0.8));
                paint_device(window, ox, oy, you_x, cy, 1.05, DeviceKind::Laptop, green);
            }
        }

        // REEL 10: Give & Take reciprocity -> 0 seeders DEAD torrent -> Seeder keeps swarm alive!
        _ => match beat {
            0 | 1 => {
                let lx = w * 0.24;
                let rx = w * 0.76;
                line_dots(window, lx, cy, rx, cy, dim);
                // Mutual give & take arrows accelerating!
                let spd = if beat == 0 { 1.0 } else { 2.0 };
                fly(window, lx, cy - 12.0, rx, cy - 12.0, t * spd, 7.5, amber);
                fly(window, rx, cy + 12.0, lx, cy + 12.0, t * spd + 0.5, 7.5, green);
                paint_device(window, ox, oy, lx, cy, 0.98, DeviceKind::Laptop, amber);
                paint_device(window, ox, oy, rx, cy, 0.98, DeviceKind::Desktop, green);
            }
            2 => {
                // Everyone leaves -> 0 seeders = DEAD red offline nodes!
                let shake = (t * 32.0).sin() * 4.0;
                paint_device(window, ox, oy, w * 0.22, h * 0.30, 0.75, DeviceKind::Server, rgba(0xFF453A55).into());
                paint_device(window, ox, oy, w * 0.78, h * 0.30, 0.75, DeviceKind::Desktop, rgba(0xFF453A55).into());
                paint_device(window, ox, oy, cx + shake, h * 0.58, 1.0, DeviceKind::Phone, red);
                ring(window, cx + shake, h * 0.58, 44.0 + (t * 14.0) % 16.0, 4.0, 14, red.opacity(0.65));
            }
            _ => {
                // Loyal Seeder stays online -> newcomer Phone downloads happily at full green health!
                let sx = w * 0.24;
                let px_n = w * 0.76;
                line_dots(window, sx, cy, px_n, cy, green.opacity(0.55));
                fly(window, sx, cy, px_n, cy, t * 1.8, 8.5, green);
                fly(window, sx, cy, px_n, cy, t * 1.8 + 0.45, 8.5, green);
                ring(window, sx, cy, 44.0 + (t * 28.0) % 26.0, 4.5, 24, green.opacity(0.75));
                paint_device(window, ox, oy, sx, cy, 1.05, DeviceKind::Server, green);
                paint_device(window, ox, oy, px_n, cy, 0.95, DeviceKind::Phone, teal);
            }
        },
    }
}

/// Classic networking 2-vertical-line TCP-style Sequence Diagram for `Reel 03 · Handshake`!
fn render_handshake_two_line_diagram(beat: usize, bp: f32, t: f32) -> impl IntoElement {
    let steps: [(&str, bool, bool, u32); 5] = [
        ("1. TCP SYN / uTP Connect  ──────────▶", true, false, 0x0A84FF),
        ("2. HANDSHAKE (68B) · infohash  ◀────▶", true, true, 0xBF5AF2),
        ("◀──────────  3. BITFIELD (owned pieces)", false, false, 0x40C8E0),
        ("4. INTERESTED  ──────────────────▶", true, false, 0xFF9F0A),
        ("◀────────────────  5. UNCHOKE ✓ (Go!)", false, false, 0x30D158),
    ];

    let active_step = match beat {
        0 => 99,
        1 => 0,
        2 => 1,
        3 => 2,
        4 => 3,
        _ => 4,
    };

    let mut ladder = div().flex_1().flex().flex_col().justify_between().py_2();
    for (i, (label, fwd, bi, col)) in steps.into_iter().enumerate() {
        let reached = active_step != 99 && i <= active_step;
        let is_now = active_step == i;
        let accent: gpui::Hsla = rgb(col).into();
        let shift = if is_now {
            let p = ease_out_cubic(bp);
            px(if fwd { -18.0 + p * 18.0 } else { 18.0 - p * 18.0 })
        } else {
            px(0.0)
        };
        let pulse_op = if is_now {
            0.85 + (t * 8.0).sin().abs() * 0.15
        } else if reached {
            0.78
        } else {
            0.22
        };

        ladder = ladder.child(
            div()
                .w_full()
                .flex()
                .items_center()
                .justify_center()
                .opacity(pulse_op)
                .pl(if fwd || bi { shift.max(px(0.)) } else { px(0.) })
                .child(
                    div()
                        .px_3()
                        .py_1()
                        .rounded_full()
                        .bg(if is_now {
                            gpui::Hsla::from(rgba((col << 8) | 0x36))
                        } else if reached {
                            gpui::Hsla::from(rgba((col << 8) | 0x1A))
                        } else {
                            gpui::Hsla::from(rgba(0xFFFFFF0E))
                        })
                        .border_1()
                        .border_color(if reached {
                            accent
                        } else {
                            gpui::Hsla::from(rgba(0xFFFFFF22))
                        })
                        .text_xs()
                        .font_weight(if is_now {
                            gpui::FontWeight::EXTRA_BOLD
                        } else {
                            gpui::FontWeight::BOLD
                        })
                        .text_color(if reached {
                            accent
                        } else {
                            gpui::Hsla::from(rgba(0xFFFFFF66))
                        })
                        .child(label),
                ),
        );
    }

    div()
        .size_full()
        .px_8()
        .pt(px(56.))
        .pb_20()
        .flex()
        .flex_col()
        .gap_2()
        // Top device headers aligned cleanly over the two vertical lifelines!
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .w(px(140.))
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_1()
                        .child(
                            div()
                                .px_3()
                                .py_1()
                                .rounded_lg()
                                .bg(rgba(0x0A84FF2E))
                                .border_1()
                                .border_color(rgb(0x0A84FF))
                                .text_xs()
                                .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                .text_color(rgb(0x0A84FF))
                                .child("YOU · Laptop"),
                        ),
                )
                .child(
                    div()
                        .w(px(140.))
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_1()
                        .child(
                            div()
                                .px_3()
                                .py_1()
                                .rounded_lg()
                                .bg(if active_step >= 4 {
                                    gpui::Hsla::from(rgba(0x30D1582E))
                                } else {
                                    gpui::Hsla::from(rgba(0xBF5AF22E))
                                })
                                .border_1()
                                .border_color(if active_step >= 4 {
                                    rgb(0x30D158)
                                } else {
                                    rgb(0xBF5AF2)
                                })
                                .text_xs()
                                .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                .text_color(if active_step >= 4 {
                                    rgb(0x30D158)
                                } else {
                                    rgb(0xBF5AF2)
                                })
                                .child("PEER · Server"),
                        ),
                ),
        )
        // Two classic vertical TCP lifelines with live animated sequence arrows between them!
        .child(
            div()
                .flex_1()
                .w_full()
                .flex()
                .items_stretch()
                .child(
                    div()
                        .w(px(140.))
                        .flex()
                        .justify_center()
                        .child(div().w(px(3.)).h_full().rounded_full().bg(rgba(0x0A84FF88))),
                )
                .child(ladder)
                .child(
                    div()
                        .w(px(140.))
                        .flex()
                        .justify_center()
                        .child(
                            div().w(px(3.)).h_full().rounded_full().bg(if active_step >= 4 {
                                gpui::Hsla::from(rgba(0x30D15888))
                            } else {
                                gpui::Hsla::from(rgba(0xBF5AF288))
                            }),
                        ),
                ),
        )
}

pub fn render_reel_stage(
    reel_idx: usize,
    elapsed: f32,
    anim_t: f32,
    _p: MusicPalette,
) -> impl IntoElement {
    let reel = &CHAPTERS[reel_idx.min(CHAPTERS.len() - 1)];
    let (beat_idx, beat_prog, caption) = active_beat(reel_idx, elapsed);
    let accent: gpui::Hsla = rgb(reel.color).into();
    let frac = (elapsed / reel.duration_secs.max(0.5)).clamp(0.0, 1.0);

    let mut story_bars = div().w_full().flex().gap_1();
    for i in 0..CHAPTERS.len() {
        let fill_w = if i < reel_idx {
            1.0
        } else if i == reel_idx {
            frac
        } else {
            0.0
        };
        story_bars = story_bars.child(
            div()
                .flex_1()
                .h(px(3.))
                .rounded_full()
                .bg(rgba(0xFFFFFF33))
                .overflow_hidden()
                .child(div().h_full().w(gpui::relative(fill_w)).bg(rgb(0xFFFFFF))),
        );
    }

    let pop = ease_out_cubic((beat_prog * 5.0).clamp(0.0, 1.0));
    let lift_pad = px((1.0 - pop) * 14.0);

    let stage_visual = if reel_idx == 2 {
        render_handshake_two_line_diagram(beat_idx, beat_prog, anim_t).into_any_element()
    } else {
        canvas(
            move |_, _, _| {},
            move |bounds, _, window, _| {
                paint_reel_motion(bounds, reel_idx, beat_idx, beat_prog, anim_t, window);
            },
        )
        .size_full()
        .into_any_element()
    };

    div()
        .w_full()
        .h(px(420.))
        .rounded_2xl()
        .overflow_hidden()
        .relative()
        .bg(linear_gradient(
            155.0,
            linear_color_stop(rgb(0x16161C), 0.0),
            linear_color_stop(rgb(0x050507), 1.0),
        ))
        .border_1()
        .border_color(rgba(0xFFFFFF18))
        .child(stage_visual)
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .p_4()
                .flex()
                .flex_col()
                .gap_2()
                .child(story_bars)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .px_3()
                                .py_1()
                                .rounded_full()
                                .bg(rgba(0x00000066))
                                .border_1()
                                .border_color(accent.opacity(0.6))
                                .text_xs()
                                .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                .text_color(accent)
                                .child(reel.label),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(rgba(0xFFFFFF99))
                                .child(format!("{:.0}s / {:.0}s", elapsed.min(reel.duration_secs), reel.duration_secs)),
                        ),
                ),
        )
        .child(
            div()
                .absolute()
                .bottom_0()
                .left_0()
                .right_0()
                .px_6()
                .pb_5()
                .pt(lift_pad)
                .flex()
                .flex_col()
                .items_center()
                .child(
                    div()
                        .px_5()
                        .py_2()
                        .rounded_2xl()
                        .bg(rgba(0x00000099))
                        .border_1()
                        .border_color(accent.opacity(0.55))
                        .text_xl()
                        .font_weight(gpui::FontWeight::EXTRA_BOLD)
                        .text_color(rgb(0xFFFFFF))
                        .opacity(0.35 + pop * 0.65)
                        .child(caption),
                ),
        )
}

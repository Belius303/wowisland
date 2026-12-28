//! Crisp custom vector icons rendered via Direct2D paths (24×24 normalized viewBox).
//! Tailored to match Smooth's soft glass aesthetic while making every Top Island tab and AI card unmistakable.

use smooth_compose::{PathCmd, Painter};
use smooth_core::color::{rgb, Color};
use smooth_core::{rect, Rect};

struct Svg {
    ox: f32,
    oy: f32,
    k: f32,
}

impl Svg {
    fn fit(r: Rect, size: f32) -> Self {
        let s = size.min(r.w).min(r.h);
        Self { ox: r.cx() - s / 2.0, oy: r.cy() - s / 2.0, k: s / 24.0 }
    }
    fn x(&self, v: f32) -> f32 {
        self.ox + v * self.k
    }
    fn y(&self, v: f32) -> f32 {
        self.oy + v * self.k
    }
    fn m(&self, x: f32, y: f32) -> PathCmd {
        PathCmd::Move(self.x(x), self.y(y))
    }
    fn l(&self, x: f32, y: f32) -> PathCmd {
        PathCmd::Line(self.x(x), self.y(y))
    }
    fn c(&self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) -> PathCmd {
        PathCmd::Cubic(self.x(x1), self.y(y1), self.x(x2), self.y(y2), self.x(x), self.y(y))
    }
    fn sw(&self, w: f32) -> f32 {
        (w * self.k).max(1.0)
    }
}

/// Beamed double musical note.
pub fn music(p: &Painter, r: Rect, size: f32, col: Color) {
    let s = Svg::fit(r, size);
    p.circle(s.x(6.8), s.y(17.5), 2.9 * s.k, col);
    p.circle(s.x(17.2), s.y(15.5), 2.9 * s.k, col);
    let stems = [
        s.m(9.1, 17.2),
        s.l(9.1, 6.2),
        s.l(19.5, 4.0),
        s.l(19.5, 15.2),
    ];
    p.stroke_path(&stems, s.sw(2.0), col);
    let beam = [
        s.m(9.1, 6.4),
        s.l(19.5, 4.2),
        s.l(19.5, 7.2),
        s.l(9.1, 9.4),
        PathCmd::Close,
    ];
    p.fill_path(&beam, col);
}

/// Rounded notification bell + clapper.
pub fn bell(p: &Painter, r: Rect, size: f32, col: Color, filled: bool) {
    let s = Svg::fit(r, size);
    let body = [
        s.m(12.0, 3.0),
        s.c(8.3, 3.0, 6.0, 5.7, 6.0, 9.3),
        s.c(6.0, 13.0, 4.9, 14.9, 3.8, 16.3),
        s.c(3.5, 16.7, 3.8, 17.4, 4.4, 17.4),
        s.l(19.6, 17.4),
        s.c(20.2, 17.4, 20.5, 16.7, 20.2, 16.3),
        s.c(19.1, 14.9, 18.0, 13.0, 18.0, 9.3),
        s.c(18.0, 5.7, 15.7, 3.0, 12.0, 3.0),
        PathCmd::Close,
    ];
    if filled {
        p.fill_path(&body, col);
    } else {
        p.stroke_path(&body, s.sw(1.85), col);
    }
    p.circle(s.x(12.0), s.y(19.8), 1.9 * s.k, col);
}

/// Down arrow into a rounded open tray.
pub fn download(p: &Painter, r: Rect, size: f32, col: Color) {
    let s = Svg::fit(r, size);
    p.stroke_path(&[s.m(12.0, 3.8), s.l(12.0, 14.6)], s.sw(2.0), col);
    p.stroke_path(&[s.m(7.6, 10.7), s.l(12.0, 15.1), s.l(16.4, 10.7)], s.sw(2.0), col);
    let tray = [
        s.m(4.2, 15.5),
        s.l(4.2, 17.8),
        s.c(4.2, 19.2, 5.3, 20.2, 6.7, 20.2),
        s.l(17.3, 20.2),
        s.c(18.7, 20.2, 19.8, 19.2, 19.8, 17.8),
        s.l(19.8, 15.5),
    ];
    p.stroke_path(&tray, s.sw(2.0), col);
}

/// Authentic Discord Clyde silhouette with inner eyes punched in `eye_col`.
pub fn discord(p: &Painter, r: Rect, size: f32, col: Color, eye_col: Color) {
    let s = Svg::fit(r, size);
    let clyde = [
        s.m(19.2, 5.8),
        s.c(17.8, 5.1, 16.3, 4.7, 14.7, 4.4),
        s.c(14.5, 4.8, 14.3, 5.3, 14.1, 5.7),
        s.c(12.7, 5.5, 11.3, 5.5, 9.9, 5.7),
        s.c(9.7, 5.3, 9.5, 4.8, 9.3, 4.4),
        s.c(7.7, 4.7, 6.2, 5.1, 4.8, 5.8),
        s.c(2.1, 9.8, 1.4, 13.7, 1.8, 17.5),
        s.c(3.6, 18.8, 5.4, 19.6, 7.2, 20.1),
        s.c(7.6, 19.5, 8.0, 18.9, 8.3, 18.2),
        s.c(7.7, 18.0, 7.1, 17.7, 6.5, 17.3),
        s.c(6.7, 17.2, 6.8, 17.1, 6.9, 16.9),
        s.c(10.2, 18.4, 13.8, 18.4, 17.1, 16.9),
        s.c(17.2, 17.1, 17.3, 17.2, 17.5, 17.3),
        s.c(16.9, 17.7, 16.3, 18.0, 15.7, 18.2),
        s.c(16.0, 18.9, 16.4, 19.5, 16.8, 20.1),
        s.c(18.6, 19.6, 20.4, 18.8, 22.2, 17.5),
        s.c(22.7, 13.1, 21.5, 9.2, 19.2, 5.8),
        PathCmd::Close,
    ];
    p.fill_path(&clyde, col);
    // Two iconic eyes.
    p.circle(s.x(8.7), s.y(13.0), 1.9 * s.k, eye_col);
    p.circle(s.x(15.3), s.y(13.0), 1.9 * s.k, eye_col);
}

/// Sleek 4-point AI sparkle star (representing Claude & Gemini).
pub fn ai_sparkle(p: &Painter, r: Rect, size: f32, col: Color) {
    let s = Svg::fit(r, size);
    let big = [
        s.m(10.5, 3.0),
        s.c(10.9, 8.2, 13.0, 10.3, 18.2, 10.7),
        s.c(13.0, 11.1, 10.9, 13.2, 10.5, 18.4),
        s.c(10.1, 13.2, 8.0, 11.1, 2.8, 10.7),
        s.c(8.0, 10.3, 10.1, 8.2, 10.5, 3.0),
        PathCmd::Close,
    ];
    p.fill_path(&big, col);
    let small = [
        s.m(18.3, 13.6),
        s.c(18.5, 16.1, 19.4, 17.0, 21.8, 17.2),
        s.c(19.4, 17.4, 18.5, 18.3, 18.3, 20.8),
        s.c(18.1, 18.3, 17.2, 17.4, 14.8, 17.2),
        s.c(17.2, 17.0, 18.1, 16.1, 18.3, 13.6),
        PathCmd::Close,
    ];
    p.fill_path(&small, col);
}

/// Classic game controller silhouette with D-pad and two buttons.
pub fn gamepad(p: &Painter, r: Rect, size: f32, col: Color, detail_col: Color) {
    let s = Svg::fit(r, size);
    let body = [
        s.m(7.0, 7.0),
        s.l(17.0, 7.0),
        s.c(19.8, 7.0, 21.2, 9.6, 21.5, 13.0),
        s.c(21.7, 15.8, 20.7, 18.5, 18.8, 18.5),
        s.c(17.4, 18.5, 16.4, 17.1, 15.4, 15.8),
        s.l(8.6, 15.8),
        s.c(7.6, 17.1, 6.6, 18.5, 5.2, 18.5),
        s.c(3.3, 18.5, 2.3, 15.8, 2.5, 13.0),
        s.c(2.8, 9.6, 4.2, 7.0, 7.0, 7.0),
        PathCmd::Close,
    ];
    p.fill_path(&body, col);
    // D-pad
    p.stroke_path(&[s.m(6.4, 11.7), s.l(10.0, 11.7)], s.sw(1.5), detail_col);
    p.stroke_path(&[s.m(8.2, 9.9), s.l(8.2, 13.5)], s.sw(1.5), detail_col);
    // Action buttons
    p.circle(s.x(15.2), s.y(12.6), 1.0 * s.k, detail_col);
    p.circle(s.x(17.5), s.y(10.8), 1.0 * s.k, detail_col);
}

/// Crossed sword emblem for active League of Legends coaching.
pub fn lol_sword(p: &Painter, r: Rect, size: f32, col: Color) {
    let s = Svg::fit(r, size);
    let blade = [
        s.m(19.2, 3.6),
        s.l(19.6, 7.2),
        s.l(10.8, 16.0),
        s.l(7.8, 13.0),
        s.l(16.6, 4.2),
        PathCmd::Close,
    ];
    p.fill_path(&blade, col);
    p.stroke_path(&[s.m(5.8, 11.8), s.l(12.2, 18.2)], s.sw(2.1), col);
    p.stroke_path(&[s.m(8.5, 15.5), s.l(4.5, 19.5)], s.sw(2.3), col);
}

/// Sleek smartphone icon with Dynamic Island pill and optional live battery level bar.
pub fn devices(p: &Painter, r: Rect, size: f32, col: Color, battery: Option<u8>, charging: bool) {
    let s = Svg::fit(r, size);
    let body = rect(s.x(6.2), s.y(2.5), 11.6 * s.k, 19.0 * s.k);
    p.stroke(body, 2.8 * s.k, s.sw(1.8), col);
    // Tiny top notch / Dynamic Island
    p.fill(rect(s.x(9.9), s.y(4.5), 4.2 * s.k, 1.3 * s.k), 0.7 * s.k, col);
    // Home bar
    p.fill(rect(s.x(9.5), s.y(19.2), 5.0 * s.k, 1.1 * s.k), 0.6 * s.k, col.alpha(0.75));
    // Live battery fill inside phone screen when connected
    if let Some(b) = battery {
        let frac = (b as f32 / 100.0).clamp(0.08, 1.0);
        let fill_col = if charging {
            rgb(0x4ade80)
        } else if b <= 20 {
            rgb(0xf87171)
        } else {
            rgb(0x34d399)
        };
        let max_h = 9.0 * s.k;
        let h = max_h * frac;
        p.fill(rect(s.x(8.6), s.y(17.4) - h, 6.8 * s.k, h), 1.4 * s.k, fill_col.alpha(0.85));
    }
}

/// Warm 8-ray starburst mark for Claude cards.
pub fn claude_mark(p: &Painter, r: Rect, size: f32, col: Color) {
    let s = Svg::fit(r, size);
    let cx = s.x(12.0);
    let cy = s.y(12.0);
    for i in 0..8 {
        let ang = i as f32 * std::f32::consts::FRAC_PI_4;
        let (sn, cs) = ang.sin_cos();
        let inner = 2.0 * s.k;
        let outer = (if i % 2 == 0 { 9.2 } else { 7.6 }) * s.k;
        p.stroke_path(
            &[PathCmd::Move(cx + cs * inner, cy + sn * inner), PathCmd::Line(cx + cs * outer, cy + sn * outer)],
            s.sw(2.2),
            col,
        );
    }
    p.circle(cx, cy, 2.5 * s.k, col);
}

/// Crisp 4-point Gemini star mark for Gemini cards.
pub fn gemini_mark(p: &Painter, r: Rect, size: f32, col: Color) {
    let s = Svg::fit(r, size);
    let star = [
        s.m(12.0, 2.0),
        s.c(12.5, 8.6, 15.4, 11.5, 22.0, 12.0),
        s.c(15.4, 12.5, 12.5, 15.4, 12.0, 22.0),
        s.c(11.5, 15.4, 8.6, 12.5, 2.0, 12.0),
        s.c(8.6, 11.5, 11.5, 8.6, 12.0, 2.0),
        PathCmd::Close,
    ];
    p.fill_path(&star, col);
}

/// Compact cycle chevrons (left or right).
pub fn chevron(p: &Painter, r: Rect, size: f32, left: bool, col: Color) {
    let s = Svg::fit(r, size);
    let cmds = if left {
        [s.m(14.5, 6.0), s.l(8.5, 12.0), s.l(14.5, 18.0)]
    } else {
        [s.m(9.5, 6.0), s.l(15.5, 12.0), s.l(9.5, 18.0)]
    };
    p.stroke_path(&cmds, s.sw(2.2), col);
}

/// Minimalist shield silhouette (Mullvad / VPN).
pub fn shield(p: &Painter, r: Rect, size: f32, col: Color) {
    let s = Svg::fit(r, size);
    let cmds = [
        s.m(12.0, 2.8),
        s.l(19.5, 5.8),
        s.l(19.5, 11.6),
        s.c(19.5, 16.4, 16.2, 19.7, 12.0, 21.2),
        s.c(7.8, 19.7, 4.5, 16.4, 4.5, 11.6),
        s.l(4.5, 5.8),
        PathCmd::Close,
    ];
    p.stroke_path(&cmds, s.sw(1.9), col);
}

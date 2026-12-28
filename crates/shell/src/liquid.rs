//! Glass worked out from the wallpaper: its edges are a lens that bends what is behind it and splits its colours a
//! little. A picture is made once for each place and size of the bar, so at rest it costs nothing.
use smooth_core::config::Material;
use smooth_core::Rect;
use smooth_platform::image::Pixels;
use std::cell::RefCell;
use std::sync::Arc;

/// What the wallpaper looks like near the edge of the screen where the bar is, in physical pixels.
pub struct Strip {
    pub px: Pixels,
    /// How far down the screen it begins.
    pub y: f32,
    /// Blurred versions, by radius. The two of the last glass are kept.
    soft: RefCell<Vec<(usize, Arc<Pixels>)>>,
}

/// How the glass is cut.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cut {
    /// On the screen, in physical pixels.
    pub r: Rect,
    pub radius: f32,
    /// Pixels in a unit of the interface.
    pub k: f32,
    pub material: Material,
    pub tint: f32,
    pub blur: f32,
    pub refraction: f32,
    pub rim: f32,
    pub edges: Edges,
}
/// The edges that are to be seen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edges {
    All,
    Top,
    Bottom,
    None,
}

type V3 = [f32; 3];

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn mix(a: V3, b: V3, t: f32) -> V3 {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}
fn luma(c: V3) -> f32 {
    c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722
}
fn vivid(c: V3, saturation: f32, bright: f32) -> V3 {
    let l = luma(c);
    c.map(|v| ((l + (v - l) * saturation) * bright).clamp(0.0, 1.0))
}
fn unit(v: V3) -> V3 {
    let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    v.map(|x| x / n)
}
/// Which way light that falls straight down goes on below a surface with this normal.
fn bend(n: V3, eta: f32) -> (f32, f32) {
    let k = 1.0 - eta * eta * (1.0 - n[2] * n[2]);
    if k < 0.0 {
        return (0.0, 0.0);
    }
    let by = -eta * -n[2] - k.sqrt();
    let z = -eta + by * n[2];
    let deep = (-z).max(0.25);
    (by * n[0] / deep, by * n[1] / deep)
}
/// The box blur that is as wide as a lens blur of this radius.
fn passes(radius: f32) -> usize {
    let s = radius * 0.47;
    (((1.0 + 4.0 * s * s).sqrt() - 1.0) / 2.0).round() as usize
}

impl Strip {
    pub fn new(px: Pixels, y: f32) -> Strip {
        Strip { px, y, soft: RefCell::default() }
    }
    fn soft(&self, radius: usize) -> Arc<Pixels> {
        if let Some(s) = self.soft.borrow().iter().find(|s| s.0 == radius) {
            return s.1.clone();
        }
        let mut p = self.px.clone();
        p.blur(radius);
        let p = Arc::new(p);
        let mut all = self.soft.borrow_mut();
        if all.len() > 1 {
            all.remove(0);
        }
        all.push((radius, p.clone()));
        p
    }
}

/// One colour between the pixels, out of 1.
fn at(p: &Pixels, x: f32, y: f32) -> V3 {
    let (x, y) = ((x - 0.5).clamp(0.0, p.w as f32 - 1.0), (y - 0.5).clamp(0.0, p.h as f32 - 1.0));
    let (x0, y0) = (x as usize, y as usize);
    let (x1, y1) = ((x0 + 1).min(p.w as usize - 1), (y0 + 1).min(p.h as usize - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let get = |x: usize, y: usize| &p.bgra[(y * p.w as usize + x) * 4..][..3];
    let (a, b, c, d) = (get(x0, y0), get(x1, y0), get(x0, y1), get(x1, y1));
    std::array::from_fn(|i| {
        let i = 2 - i;
        let top = a[i] as f32 * (1.0 - fx) + b[i] as f32 * fx;
        let low = c[i] as f32 * (1.0 - fx) + d[i] as f32 * fx;
        (top * (1.0 - fy) + low * fy) / 255.0
    })
}

/// Light through the material: what is left of the colours behind it. `y` goes from 0 at the top to 1 at the bottom.
fn through(m: Material, c: V3, tint: f32, y: f32) -> V3 {
    let raw = luma(c);
    match m {
        Material::Liquid | Material::Clear => {
            // On something very bright the white writing needs a veil.
            let c = mix(vivid(c, 1.66, 1.04), [0.06, 0.07, 0.10], smooth(0.42, 0.90, raw) * 0.34);
            let tone = mix([0.88, 0.92, 0.98], [0.10, 0.11, 0.15], (0.45 + smooth(0.38, 0.85, raw) * 0.48).clamp(0.0, 0.92));
            mix(c, tone, (tint * (0.95 - 0.40 * y)).clamp(0.0, 0.72))
        }
        Material::Light => {
            let more = smooth(0.55, 0.08, raw) * 0.24;
            mix(vivid(c, 1.45, 1.05), [0.975, 0.98, 0.995], (0.48 + more + tint * 0.46).clamp(0.48, 0.92))
        }
        Material::Frost => {
            let base = mix([0.14, 0.15, 0.19], [0.09, 0.10, 0.13], y);
            mix(vivid(c, 1.58, 0.98), base, (0.26 + smooth(0.40, 0.88, raw) * 0.32 + tint * 0.52).clamp(0.24, 0.86))
        }
        Material::Dark => mix(vivid(c, 1.32, 0.90), [0.05, 0.055, 0.072], (0.58 + tint * 0.40).clamp(0.56, 0.94)),
    }
}

/// The glass as a picture, `r.w`×`r.h` pixels. The corners are not cut away.
pub fn bake(s: &Strip, c: &Cut) -> Pixels {
    let (w, h) = (c.r.w.max(1.0) as usize, c.r.h.max(1.0) as usize);
    let (hw, hh) = (w as f32 / 2.0, h as f32 / 2.0);
    let blur = c.blur
        + match c.material {
            Material::Liquid | Material::Clear => 0.0,
            Material::Light => 9.0,
            Material::Frost => 16.0,
            Material::Dark => 20.0,
        };
    let (sharp, soft) = (s.soft(passes(blur * 0.55 * c.k)), s.soft(passes(blur * c.k)));
    let flat = c.edges == Edges::None;
    let lens = !flat && c.refraction > 0.005 && matches!(c.material, Material::Liquid | Material::Light);
    let thick = if c.material == Material::Light { 24.0 } else { 34.0 } * c.refraction * c.k;
    let bevel = (c.r.h * 0.46).clamp(8.0 * c.k, 22.0 * c.k);
    let round = c.radius.max(1.0).min(hw).min(hh);
    let (ox, oy) = (c.r.x, c.r.y - s.y);
    let (l1, l2) = (unit([-0.38, -0.82, 0.42]), unit([0.45, 0.78, 0.42]));
    let (h1, h2) = (unit([l1[0], l1[1], l1[2] + 1.0]), unit([l2[0], l2[1], l2[2] + 1.0]));
    let rim = c.rim * if c.material == Material::Light { 0.85 } else { 1.0 };

    let mut out = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            // How far inside this is, and which way the nearest edge lies.
            let (dx, dy) = (px - hw, py - hh);
            let (qx, qy) = (dx.abs() - hw + round, dy.abs() - hh + round);
            let deep = match c.edges {
                Edges::Top => py,
                Edges::Bottom => h as f32 - py,
                _ => (round - qx.max(0.0).hypot(qy.max(0.0)) - qx.max(qy).min(0.0)).max(0.0),
            };
            let t = if flat { 1.0 } else { (deep / bevel).min(1.0) };
            let (wx, hy) = (ox + px, oy + py);
            let mut light = [0.0; 3];
            let glass = if t >= 0.995 {
                at(&soft, wx, hy)
            } else {
                let out = match (qx > 0.0, qy > 0.0) {
                    _ if c.edges == Edges::Top => (0.0, -1.0),
                    _ if c.edges == Edges::Bottom => (0.0, 1.0),
                    (true, true) => {
                        let n = qx.hypot(qy).max(1e-4);
                        (qx / n * dx.signum(), qy / n * dy.signum())
                    }
                    _ if qx > qy => (dx.signum(), 0.0),
                    _ => (0.0, dy.signum()),
                };
                // A dome: steep at the edge, flat towards the middle.
                let e = 1.0 - t;
                let slope = e * e * (1.85 - 0.85 * e) / (1.0 - 0.82 * e * e).max(0.08).sqrt() * if lens { 1.15 } else { 0.45 };
                let n = unit([out.0 * slope, out.1 * slope, 1.0]);
                if rim > 0.0 {
                    let fresnel = 0.04 + 0.96 * (1.0 - n[2].clamp(0.0, 1.0)).powf(4.2);
                    let dot = |h: V3| (n[0] * h[0] + n[1] * h[1] + n[2] * h[2]).max(0.0);
                    let line = smooth(2.4, 0.2, deep / c.k);
                    let (top, low) = (smooth(0.65, -0.75, out.1), smooth(-0.35, 0.9, out.1));
                    let v = fresnel * (0.28 * top + 0.12 * low + 0.06) + dot(h1).powi(28) * 0.42 + dot(h2).powi(20) * 0.16 + line * (0.48 * top + 0.18 * low);
                    let prism = if lens { fresnel * line * c.refraction * 0.18 } else { 0.0 };
                    light = [v + prism * (0.18 * top + low), v + prism * (0.45 * top + 0.65 * low), v + prism * (top + 0.35 * low)].map(|v| v * rim);
                }
                let near = smooth(0.0, 0.7, t);
                let see = |dx: f32, dy: f32| mix(at(&sharp, wx + dx, hy + dy), at(&soft, wx + dx, hy + dy), near);
                if lens {
                    // Red, green and blue are not bent alike.
                    let [r, g, b] = [1.0 / 1.44, 1.0 / 1.50, 1.0 / 1.57].map(|eta| {
                        let (x, y) = bend(n, eta);
                        see(x * thick, y * thick)
                    });
                    [r[0], g[1], b[2]]
                } else {
                    see(0.0, 0.0)
                }
            };
            let v = through(c.material, glass, c.tint, py / h as f32);
            for i in [2, 1, 0] {
                out.push(((v[i] + light[i]).clamp(0.0, 1.0) * 255.0).round() as u8);
            }
            out.push(255);
        }
    }
    Pixels { w: w as u32, h: h as u32, bgra: out }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::rect;

    /// Left half dark, right half bright.
    fn strip() -> Strip {
        let (w, h) = (400u32, 100u32);
        let bgra = (0..w * h).flat_map(|i| if i % w < w / 2 { [40, 20, 10, 255] } else { [250, 240, 230, 255] }).collect();
        Strip::new(Pixels { w, h, bgra }, 900.0)
    }
    fn cut() -> Cut {
        Cut { r: rect(20.0, 920.0, 360.0, 52.0), radius: 22.0, k: 1.0, material: Material::Liquid, tint: 0.15, blur: 3.0, refraction: 0.72, rim: 0.7, edges: Edges::All }
    }
    fn pixel(p: &Pixels, x: u32, y: u32) -> [u8; 3] {
        p.bgra[((y * p.w + x) * 4) as usize..][..3].try_into().unwrap()
    }

    #[test]
    fn white_writing_stays_readable_on_a_bright_wallpaper() {
        let s = strip();
        for (material, tint) in [(Material::Liquid, 0.15), (Material::Frost, 0.15), (Material::Dark, 0.15), (Material::Liquid, 0.6)] {
            let p = bake(&s, &Cut { material, tint, ..cut() });
            assert_eq!((p.w, p.h, p.bgra.len()), (360, 52, 360 * 52 * 4));
            let [b, g, r] = pixel(&p, 300, 26).map(|v| v as f32 / 255.0);
            assert!(luma([r, g, b]) < 0.80, "{material:?} {tint}: {}", luma([r, g, b]));
        }
        let p = bake(&s, &Cut { material: Material::Light, ..cut() });
        let [b, g, r] = pixel(&p, 60, 26).map(|v| v as f32 / 255.0);
        assert!(luma([r, g, b]) > 0.5, "dark writing on light glass");
    }
    #[test]
    fn only_the_edges_bend_and_shine() {
        let s = strip();
        let (lens, flat) = (bake(&s, &cut()), bake(&s, &Cut { edges: Edges::None, ..cut() }));
        assert_eq!(pixel(&lens, 100, 26), pixel(&flat, 100, 26));
        assert_ne!(pixel(&lens, 100, 0), pixel(&flat, 100, 0));
        // Without refraction and light the edges are like the rest.
        let plain = bake(&s, &Cut { refraction: 0.0, rim: 0.0, blur: 0.0, ..cut() });
        let flat = bake(&s, &Cut { edges: Edges::None, blur: 0.0, ..cut() });
        assert!(plain.bgra == flat.bgra);
    }
    #[test]
    fn it_may_reach_past_the_picture() {
        let s = strip();
        let p = bake(&s, &Cut { r: rect(-50.0, 990.0, 600.0, 52.0), ..cut() });
        assert_eq!(p.w, 600);
    }
}

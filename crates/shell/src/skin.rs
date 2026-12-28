//! What each kind of surface is made of. The island at the top is black, whatever is behind it; the bar is of the
//! material chosen for it, with a capsule under each group; the settings look like those of a phone; everything else
//! is a dark or a light card.
use crate::liquid::{Cut, Edges};
use crate::state::{CompactActivity, Pill, State, TopTab, TopTransientKind, What};
use smooth_compose::Skin;
use smooth_core::color::{readable, rgb, Blend, Color, Palette};
use smooth_core::config::{Edge, Island, Material, Shape};
use smooth_core::Rect;

const NONE: Color = Color { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };
const TOP_LEFT: (f32, f32) = (0.0, 0.0);
fn white(a: f32) -> Color {
    Color::WHITE.alpha(a)
}
fn black(a: f32) -> Color {
    Color::BLACK.alpha(a)
}

/// The bar turned into a card: a message needs a ground of its own.
fn told(st: &State, i: Island) -> bool {
    i == Island::Pill && st.pill() == Pill::Toast
}

pub fn palette(st: &State, w: &What) -> Palette {
    match w {
        What::TopIsland | What::TopBubble => top(st),
        What::Island(i) if !told(st, *i) => bar(st),
        What::Settings(_) | What::Welcome(_) => settings(st),
        _ => st.pal,
    }
}

pub fn skin(st: &State, w: &What) -> Skin {
    let p = palette(st, w);
    match w {
        What::TopIsland => island(st),
        What::TopBubble => Skin { tint: Blend::plain(Color::BLACK), ..island(st) },
        What::Island(i) if told(st, *i) => Skin::card(&p),
        What::Island(Island::Apps | Island::Status) if st.cfg.bar.joined() => bare(),
        What::Island(_) if st.cfg.bar.joined() => capsule(st),
        What::Island(_) => glass(st),
        What::Settings(_) | What::Welcome(_) => Skin { clear: false, saturation: 1.0, solid: p.solid, tint: Blend::plain(p.solid), rim: Blend::plain(p.rim), shadow: 1.0 },
        _ => Skin::card(&p),
    }
}

/// Nothing to be seen: what is on it draws its own ground.
fn bare() -> Skin {
    Skin { clear: false, saturation: 1.0, solid: NONE, tint: Blend::plain(NONE), rim: Blend::plain(NONE), shadow: 0.0 }
}

// The island at the top.

fn top(st: &State) -> Palette {
    let accent = st.top_album_accent().map_or(st.ink, readable);
    Palette {
        dark: true,
        text: Color::WHITE,
        dim: white(0.62),
        faint: white(0.40),
        card: white(0.075),
        track: white(0.14),
        well: white(0.09),
        raised: white(0.20),
        glow: white(0.10),
        line: white(0.08),
        accent,
        on_accent: Palette::on(accent),
        tint: (Color::BLACK, Color::BLACK),
        solid: Color::BLACK,
        rim: white(0.16),
        good: rgb(0x30d158),
        warn: rgb(0xff9f0a),
        bad: rgb(0xff453a),
    }
}

/// Whether the colour of the music or of who writes is seen on the island, and how much of it.
fn glow(st: &State) -> f32 {
    let w = &st.wow;
    let song = st.cfg.look.album_colour && !st.media.order.is_empty();
    if w.top_expanded {
        return if song && (w.top_tab == TopTab::Music || w.top_tab == TopTab::Home && st.anything_plays()) { 0.58 } else { 0.0 };
    }
    if w.secret.is_some() {
        return 0.0;
    }
    match w.telling() {
        Some(t) if matches!(t.kind, TopTransientKind::Notif { .. } | TopTransientKind::Mail { .. }) => 0.34,
        Some(_) => 0.0,
        None if song && st.active_compact().is_some_and(CompactActivity::media) => 0.58,
        None => 0.0,
    }
}
/// Black, with the colour of the music or of who writes coming in from the left.
fn island(st: &State) -> Skin {
    let much = glow(st);
    let tint = match st.top_album_accent().filter(|_| much > 0.0) {
        Some(c) => {
            let (h, s, _) = hsl(c);
            let (near, deep) = (of_hsl(h, s, 0.42), of_hsl(h, s * 0.85, 0.16));
            let on = |t: f32| deep.mix(Color::BLACK, (t / 0.88).min(1.0)).mix(near, much * (1.0 - t / 0.7).max(0.0));
            Blend::new(&[0.0, 0.22, 0.45, 0.68, 0.9].map(|t| (t, on(t))), TOP_LEFT, (1.0, 0.6))
        }
        None => Blend::plain(Color::BLACK),
    };
    let open = st.wow.top_expanded || st.wow.telling().is_some();
    Skin { clear: false, saturation: 1.0, solid: Color::BLACK, tint, rim: Blend::down(white(if open { 0.20 } else { 0.16 }), white(0.07)), shadow: if open { 1.0 } else { 0.5 } }
}

fn hsl(c: Color) -> (f32, f32, f32) {
    let (hi, lo) = (c.r.max(c.g).max(c.b), c.r.min(c.g).min(c.b));
    let (l, d) = ((hi + lo) / 2.0, hi - lo);
    if d < 1e-4 {
        return (0.0, 0.0, l);
    }
    let h = if hi == c.r {
        (c.g - c.b) / d + 6.0
    } else if hi == c.g {
        (c.b - c.r) / d + 2.0
    } else {
        (c.r - c.g) / d + 4.0
    };
    (h.rem_euclid(6.0), d / (1.0 - (2.0 * l - 1.0).abs()).max(1e-4), l)
}
/// `h` goes from 0 to 6.
fn of_hsl(h: f32, s: f32, l: f32) -> Color {
    let part = |n: f32| {
        let k = (n + h * 2.0) % 12.0;
        l - s.min(1.0) * l.min(1.0 - l) * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    };
    Color { r: part(0.0), g: part(8.0), b: part(4.0), a: 1.0 }
}

// The bar.

fn bar(st: &State) -> Palette {
    let b = &st.cfg.bar;
    let light = b.material == Material::Light;
    let p = Palette::new(!light, st.ink, 1.0);
    let ink = rgb(0x12141c);
    match b.material {
        Material::Light => Palette { dim: ink.alpha(0.74), faint: ink.alpha(0.52), card: white(0.54), track: black(0.15), raised: white(0.96), glow: white(0.55), ..p },
        Material::Clear => Palette { dim: white(0.84), faint: white(0.62), card: rgb(0x101116).alpha(0.36), track: white(0.26), raised: white(0.24), glow: white(0.14), ..p },
        _ => Palette { dim: white(0.76), faint: white(0.50), card: white(0.09), track: white(0.20), raised: white(0.24), glow: white(0.14), ..p },
    }
}

/// The ground of a group on the bar, and the light on its edge.
pub fn cap(st: &State) -> (Color, Blend) {
    let b = &st.cfg.bar;
    if !b.caps {
        return (NONE, Blend::plain(NONE));
    }
    let fill = match b.material {
        Material::Liquid => rgb(0x12141a).alpha(0.26),
        Material::Clear => rgb(0x101116).alpha(0.40),
        Material::Frost => white(0.09),
        Material::Dark => white(0.085),
        Material::Light => white(0.54),
    };
    let edge = if b.material == Material::Light {
        [(0.0, white(0.9)), (0.45, black(0.10)), (1.0, black(0.12))].to_vec()
    } else {
        vec![(0.0, white(b.rim * 0.5)), (0.4, white(0.04)), (0.6, white(0.03)), (1.0, white(b.rim * 0.22))]
    };
    (fill, Blend::new(&edge, TOP_LEFT, (0.35, 1.0)))
}
fn capsule(st: &State) -> Skin {
    let (fill, rim) = cap(st);
    Skin { clear: false, saturation: 1.0, solid: NONE, tint: Blend::plain(fill), rim, shadow: 0.0 }
}
/// The corners of the groups on the bar follow those of the bar itself.
pub fn cap_radius(st: &State) -> f32 {
    let b = &st.cfg.bar;
    if b.joined() {
        (b.radius - 7.0).max(8.0)
    } else {
        b.radius.max(8.0)
    }
}

/// The bar itself, or each of its groups when they are apart.
pub fn glass(st: &State) -> Skin {
    let b = &st.cfg.bar;
    let t = b.tint;
    let of = |c: u32, a: f32| rgb(c).alpha(a.min(1.0));
    let (tint, solid, saturation) = match b.material {
        Material::Liquid => (Blend::down(of(0x161820, 0.12 + t * 0.45), of(0x0e1016, 0.18 + t * 0.35)), rgb(0x24262e), 1.7),
        Material::Clear => (Blend::plain(if b.joined() { NONE } else { of(0x101116, 0.36) }), NONE, 1.0),
        Material::Frost => (Blend::down(of(0x242630, 0.32 + t * 0.55), of(0x161820, 0.42 + t * 0.55)), rgb(0x2a2c36), 1.65),
        Material::Dark => (Blend::plain(of(0x0b0c10, 0.62 + t * 0.55)), rgb(0x0d0e12), 1.35),
        Material::Light => (Blend::plain(of(0xf8f9fe, 0.62 + t * 0.45)), rgb(0xf0f1f6), 1.45),
    };
    let rim = match b.material {
        Material::Clear => Blend::plain(NONE),
        // From side to side of the screen there is only one edge to see.
        _ if b.shape == Shape::Full => {
            let line = [(0.0, white(b.rim * 0.4)), (0.12, NONE)];
            if b.edge == Edge::Bottom { Blend::new(&line, TOP_LEFT, (0.0, 1.0)) } else { Blend::new(&line, (0.0, 1.0), TOP_LEFT) }
        }
        Material::Light => Blend::new(&[(0.0, white(b.rim * 0.95)), (0.35, black(0.08 + b.rim * 0.06)), (0.7, black(0.10 + b.rim * 0.06)), (1.0, white(b.rim * 0.7))], TOP_LEFT, (1.0, 1.0)),
        _ => Blend::new(&[(0.0, white(b.rim * 0.85)), (0.18, white(b.rim * 0.2)), (0.45, white(b.rim * 0.06)), (0.62, white(b.rim * 0.06)), (1.0, white(b.rim * 0.42))], TOP_LEFT, (1.0, 1.0)),
    };
    let clear = b.material != Material::Clear;
    Skin { clear, saturation, solid, tint, rim, shadow: if b.shadow && clear { 0.8 } else { 0.0 } }
}

/// How the glass of the bar is cut, for a place on the screen in physical pixels.
pub fn cut(st: &State, r: Rect, radius: f32, k: f32, flat: bool) -> Cut {
    let b = &st.cfg.bar;
    let edges = match (b.shape, b.edge) {
        _ if flat => Edges::None,
        (Shape::Full, Edge::Bottom) => Edges::Top,
        (Shape::Full, Edge::Top) => Edges::Bottom,
        _ => Edges::All,
    };
    Cut { r, radius, k, material: b.material, tint: b.tint, blur: b.blur, refraction: b.refraction, rim: b.rim, edges }
}

// The settings.

fn settings(st: &State) -> Palette {
    if st.pal.dark {
        let soft = rgb(0xebebf5);
        Palette {
            dark: true,
            text: rgb(0xf5f5f7),
            dim: soft.alpha(0.62),
            faint: soft.alpha(0.40),
            card: rgb(0x26262a),
            track: white(0.12),
            well: white(0.08),
            raised: rgb(0x636366),
            glow: white(0.05),
            line: white(0.08),
            accent: rgb(0x0a84ff),
            on_accent: Color::WHITE,
            tint: (rgb(0x1c1c1e), rgb(0x1c1c1e)),
            solid: rgb(0x1c1c1e),
            rim: white(0.13),
            good: rgb(0x30d158),
            warn: rgb(0xff9f0a),
            bad: rgb(0xff453a),
        }
    } else {
        let soft = rgb(0x3c3c43);
        Palette {
            dark: false,
            text: rgb(0x1d1d1f),
            dim: soft.alpha(0.74),
            faint: soft.alpha(0.52),
            card: Color::WHITE,
            track: black(0.10),
            well: black(0.06),
            raised: Color::WHITE,
            glow: black(0.045),
            line: black(0.09),
            accent: rgb(0x007aff),
            on_accent: Color::WHITE,
            tint: (rgb(0xf2f2f7), rgb(0xf2f2f7)),
            solid: rgb(0xf2f2f7),
            rim: black(0.10),
            good: rgb(0x1f9d44),
            warn: rgb(0xb45309),
            bad: rgb(0xd92d20),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(dark: bool) -> State {
        let look = smooth_platform::util::SystemLook { dark, transparency: true, animations: true, h24: true, polish: false, french: false, accent: None };
        let mut st = State::new(Default::default(), look);
        st.pal = Palette::new(dark, st.ink, 0.9);
        st
    }
    #[test]
    fn colours_survive_the_way_there_and_back() {
        for c in [0xff375f, 0x30d158, 0x0a84ff, 0xffd60a, 0x808080, 0x102030] {
            let c = rgb(c);
            let (h, s, l) = hsl(c);
            let d = of_hsl(h, s, l);
            assert!((c.r - d.r).abs() + (c.g - d.g).abs() + (c.b - d.b).abs() < 0.01, "{c:?} {d:?}");
        }
    }
    #[test]
    fn the_island_is_black_in_every_theme() {
        for dark in [true, false] {
            let st = state(dark);
            let (p, k) = (palette(&st, &What::TopIsland), skin(&st, &What::TopIsland));
            assert_eq!((p.text, p.solid, k.clear), (Color::WHITE, Color::BLACK, false));
            assert!(k.tint.stops.iter().all(|s| s.1 == Color::BLACK));
        }
    }
    #[test]
    fn the_material_says_which_writing_the_bar_has() {
        for dark in [true, false] {
            let mut st = state(dark);
            for m in Material::ALL {
                st.cfg.bar.material = *m;
                let p = palette(&st, &What::Island(Island::Memory));
                assert_eq!(p.dark, *m != Material::Light);
            }
            assert_eq!(palette(&st, &What::Home).dark, dark);
        }
    }
    #[test]
    fn groups_lie_on_the_bar_or_are_glass_themselves() {
        let mut st = state(true);
        let of = |st: &State, i: Island| skin(st, &What::Island(i));
        for shape in [Shape::Pill, Shape::Float, Shape::Full] {
            st.cfg.bar.shape = shape;
            assert!(!of(&st, Island::Memory).clear && of(&st, Island::Memory).shadow == 0.0);
            assert!(!of(&st, Island::Apps).tint.seen(), "the apps draw their own ground");
        }
        st.cfg.bar.shape = Shape::Islands;
        assert!(of(&st, Island::Memory).clear && of(&st, Island::Apps).clear);
        assert_eq!(of(&st, Island::Apps), glass(&st));
    }
}

//! Where the islands of one screen go.
use crate::state::State;
use crate::ui::Ctx;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::{Edge, Island, Shape};
use smooth_core::layout::{fit_apps, grow, row, Item, Placed};
use smooth_core::{rect, Rect};
use std::cmp::Ordering;

/// Between groups that are apart.
const GAP: f32 = 8.0;
/// What opens stays this far from the edges of the screen.
pub const MARGIN: f32 = 8.0;
/// Between groups on one bar, and between them and its long sides.
const INSET: f32 = 5.0;
/// Between them and its ends.
const PAD: f32 = 7.0;

fn gap(st: &State) -> f32 {
    if st.cfg.bar.joined() {
        INSET
    } else {
        GAP
    }
}
/// Between the bar and the edge of the screen it is at.
pub fn margin(st: &State) -> f32 {
    match st.cfg.bar.shape {
        Shape::Full => 0.0,
        Shape::Pill | Shape::Float => 6.0,
        Shape::Islands => 8.0,
    }
}
/// How thick the bar is.
pub fn thick(st: &State) -> f32 {
    bar::H + if st.cfg.bar.joined() { 2.0 * INSET } else { 0.0 }
}
/// The strip kept free for the bar.
pub fn strip(st: &State) -> f32 {
    thick(st) + 2.0 * margin(st) - if st.cfg.bar.joined() { 0.0 } else { 4.0 }
}
/// The corners of the bar.
pub fn radius(st: &State) -> f32 {
    if st.cfg.bar.shape == Shape::Full {
        0.0
    } else {
        st.cfg.bar.radius
    }
}
/// Between the ends of the bar and those of the screen.
fn ends(st: &State) -> f32 {
    if st.cfg.bar.shape == Shape::Full {
        0.0
    } else {
        MARGIN
    }
}

/// A bar from side to side: what comes before the apps at its left end, what comes after them at its right end, and
/// the apps in the middle of the screen, as far as the others leave it to them.
fn spread(items: &[Item<Island>], width: f32, side: f32) -> Vec<Placed<Island>> {
    let at = items.iter().position(|i| i.kind == Island::Apps).unwrap_or(items.len());
    let (before, rest) = items.split_at(at);
    let after = rest.get(1..).unwrap_or(&[]);
    let mut out = vec![];
    let mut run = |list: &[Item<Island>], mut x: f32| {
        for i in list {
            out.push(Placed { kind: i.kind, x, w: i.w });
            x += i.w + INSET;
        }
        x
    };
    let left = run(before, side);
    let right = width - side - after.iter().map(|i| i.w + INSET).sum::<f32>() + if after.is_empty() { 0.0 } else { INSET };
    if let Some(a) = rest.first() {
        let last = right - a.w - if after.is_empty() { 0.0 } else { INSET };
        run(&rest[..1], ((width - a.w) / 2.0).min(last).max(left).round());
    }
    run(after, right);
    out
}

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps`.
/// `grown`: an island that has turned into a panel of that size; the others make room for it.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    let order = &st.cfg.bar.order;
    let mid = order.iter().position(|i| *i == Island::Pill).unwrap_or(0);
    let mut items: Vec<_> = order.iter().map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { bar::size(st, sh, *ctx, *i).0 } }).collect();
    // Keep the user's position in the order even when all favourite apps are closed.
    items.retain(|i| i.kind != Island::Tray || i.w > 0.0);
    let gap = gap(st);
    let side = ends(st) + if st.cfg.bar.joined() { PAD } else { 0.0 };
    // The apps take what the others leave.
    let n = st.tasks_on(ctx.monitor).len();
    loop {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + gap).sum();
        let (least, room) = (bar::APPS_LEAST, ctx.w - side * 2.0 - others);
        ctx.apps = fit_apps(n, bar::SLOT, least, room);
        if ctx.apps >= n.min(4) && room >= least {
            break;
        }
        // Too tight: apps matter more than the widgets, and those furthest from the pill go first.
        let far = |i: &Item<Island>| order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid);
        let Some(out) = items.iter().filter(|i| !i.kind.fixed()).max_by_key(|i| far(i)).map(|i| i.kind) else { break };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = bar::size(st, sh, *ctx, Island::Apps).0;
    }
    let mut placed = match st.cfg.bar.shape {
        Shape::Float | Shape::Full => spread(&items, ctx.w, side),
        Shape::Pill | Shape::Islands => row(&items, ctx.w, gap),
    };
    if let Some((i, s)) = grown {
        // A panel stays over its island, and one from the side opens away from the pill.
        let at = order.iter().position(|o| *o == i).unwrap_or(mid);
        let hold = match at.cmp(&mid) {
            Ordering::Less => 1.0,
            Ordering::Equal => 0.5,
            Ordering::Greater => 0.0,
        };
        placed = grow(&placed, i, s.0, hold, ctx.w, gap, MARGIN);
    }
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let off = margin(st) + (thick(st) - bar::H) / 2.0;
    let place = |p: Placed<Island>| {
        let h = match grown {
            Some((i, s)) if i == p.kind => s.1,
            _ if p.kind == Island::Pill => bar::pill_height(st),
            _ => bar::H,
        };
        // What is taller grows away from the edge.
        (p.kind, rect(p.x, if bottom { ctx.h - off - h } else { off }, p.w, h))
    };
    placed.into_iter().map(place).collect()
}

/// The bar under these groups, if they lie on one. `alone`: only the pill is out.
pub fn slab(st: &State, ctx: Ctx, places: &[(Island, Rect)], alone: bool) -> Option<Rect> {
    if !st.cfg.bar.joined() || places.is_empty() {
        return None;
    }
    if alone {
        return places.iter().find(|p| p.0 == Island::Pill).map(|p| p.1.inset(-PAD, -INSET));
    }
    let (a, b) = match st.cfg.bar.shape {
        Shape::Pill | Shape::Islands => places.iter().fold((f32::MAX, 0.0f32), |a, p| (a.0.min(p.1.x - PAD), a.1.max(p.1.right() + PAD))),
        Shape::Float | Shape::Full => (ends(st), ctx.w - ends(st)),
    };
    let y = if st.cfg.bar.edge == Edge::Bottom { ctx.h - margin(st) - thick(st) } else { margin(st) };
    Some(rect(a, y, b - a, thick(st)))
}

/// Keep the whole row clear, even when a notification makes the pill taller.
pub fn popover(st: &State, ctx: Ctx, from: Rect, size: (f32, f32)) -> Rect {
    let gap = if st.cfg.bar.magnify { 16.0 } else { 10.0 };
    let inset = margin(st) + thick(st).max((thick(st) - bar::H) / 2.0 + bar::pill_height(st)) + gap;
    let w = size.0.min((ctx.w - 2.0 * MARGIN).max(1.0));
    let h = size.1.min((ctx.h - inset - MARGIN).max(1.0));
    let x = (from.cx() - w / 2.0).clamp(MARGIN, (ctx.w - w - MARGIN).max(MARGIN));
    let y = if st.cfg.bar.edge == Edge::Bottom { ctx.h - inset - h } else { inset };
    rect(x, y, w, h)
}

/// A panel of size `s` that floats next to `from`, away from the edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let x = (from.cx() - s.0 / 2.0).clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN));
    let inner = margin(st) + thick(st);
    let y = if st.cfg.bar.edge == Edge::Bottom { from.y.min(ctx.h - inner) - gap - s.1 } else { from.bottom().max(inner) + gap };
    rect(x, y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let strip = strip(st);
    if if bottom { y > ctx.h - strip } else { y < strip } {
        return above(st, ctx, rect(x, if bottom { ctx.h - strip } else { strip }, 0.0, 0.0), s, 4.0);
    }
    let top = if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y };
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), top.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, french: false, accent: None };
        (Ctx { apps: 0, monitor: 0, w, h }, State::new(Default::default(), look))
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    #[test]
    fn tray_only_takes_space_for_visible_pins() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let original = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        let mut icon = smooth_platform::tray::Icon::default();
        icon.pin_key = "app:chat:1".into();
        icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.tray.push(icon);
        let shown = islands(&st, &sh, &mut ctx, None);
        assert!(shown.iter().any(|(i, r)| *i == Island::Tray && r.w > 0.0));
        st.tray[0].hidden = true;
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        st.tray[0].hidden = false;
        assert_eq!(islands(&st, &sh, &mut ctx, None), shown);
        for i in 2..=30 {
            let mut other = st.tray[0].clone();
            other.pin_key = format!("app:chat:{i}");
            st.cfg.bar.toggle_tray_pin(&other.pin_key);
            st.tray.push(other);
        }
        let width = bar::size(&st, &sh, ctx, Island::Tray).0;
        assert!(width > 42.0 && width <= ctx.w * 0.2);
    }

    #[test]
    fn neighbours_make_room_for_an_open_panel() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0)))] {
                let (mut ctx, mut st) = screen(w, h);
                st.cfg.bar.shape = Shape::Islands;
                let v = islands(&st, &sh, &mut ctx, grown);
                assert!(v.iter().any(|i| i.0 == Island::Pill));
                if let Some((i, s)) = grown {
                    let r = v.iter().find(|x| x.0 == i).unwrap().1;
                    assert_eq!((r.w, r.h), s);
                }
                for (i, r) in &v {
                    assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                }
            }
        }
    }
    #[test]
    fn popovers_clear_the_bar_on_both_edges() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (800.0, 600.0), (540.0, 960.0)] {
            let (mut ctx, mut st) = screen(w, h);
            for (edge, shape) in [Edge::Bottom, Edge::Top].into_iter().flat_map(|e| Shape::ALL.iter().map(move |s| (e, *s))) {
                (st.cfg.bar.edge, st.cfg.bar.shape) = (edge, shape);
                let row = islands(&st, &sh, &mut ctx, None);
                for (_, from) in &row {
                    for size in [(640.0, 740.0), (800.0, 478.0), (384.0, 500.0)] {
                        let r = popover(&st, ctx, *from, size);
                        assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{r:?} on {w}x{h}");
                        for (_, island) in &row {
                            match edge {
                                Edge::Bottom => assert!(r.bottom() + 10.0 <= island.y),
                                Edge::Top => assert!(r.y >= island.bottom() + 10.0),
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn start_and_search_share_an_anchor() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.magnify = false;
        let button = rect(902.0, 1033.0, 36.0, 32.0);
        for shape in Shape::ALL {
            st.cfg.bar.shape = *shape;
            for size in [(640.0, 615.0), (800.0, 478.0)] {
                let r = popover(&st, ctx, button, size);
                assert_eq!((r.w, r.h), size);
                assert_eq!(r.cx(), button.cx());
                assert_eq!(r.bottom(), ctx.h - margin(&st) - thick(&st) - 10.0);
            }
        }
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        st.cfg.bar.order = Island::ALL.to_vec();
        for w in [1920.0, 1366.0, 1080.0, 800.0] {
            let mut ctx = screen(w, 900.0).0;
            let v = islands(&st, &sh, &mut ctx, None);
            for must in [Island::Pill, Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            let (first, last) = (v[0].1, v[v.len() - 1].1);
            assert!(first.x >= MARGIN && (first.x - (w - last.right())).abs() <= 1.0, "{first:?} {last:?} on {w}");
        }
    }
    #[test]
    fn the_groups_lie_on_the_bar() {
        let sh = shared();
        for (shape, w) in Shape::ALL.iter().flat_map(|s| [1920.0, 1366.0].map(|w| (*s, w))) {
            let (mut ctx, mut st) = screen(w, 1080.0);
            st.cfg.bar.shape = shape;
            let v = islands(&st, &sh, &mut ctx, None);
            assert!(v.windows(2).all(|p| p[0].1.right() + 4.9 <= p[1].1.x), "{shape:?} {w}: {v:?}");
            let slab = slab(&st, ctx, &v, false);
            assert_eq!(slab.is_none(), shape == Shape::Islands);
            let Some(r) = slab else { continue };
            assert!(v.iter().all(|i| i.1.x >= r.x + 5.0 && i.1.right() <= r.right() - 5.0 && i.1.y == r.y + 5.0 && i.1.bottom() == r.bottom() - 5.0), "{shape:?} {w}: {r:?} {v:?}");
            assert!(r.x >= 0.0 && r.right() <= w && r.bottom() <= ctx.h);
            assert_eq!(r.w == w, shape == Shape::Full);
        }
    }
    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (ctx, st) = screen(1366.0, 768.0);
        for x in [0.0, 700.0, 1366.0] {
            let r = above(&st, ctx, rect(x, 720.0, 40.0, 40.0), (400.0, 600.0), 10.0);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() < 720.0);
            let r = at(&st, ctx, x, 767.0, (200.0, 300.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h);
        }
    }
}

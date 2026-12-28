//! The first run: three short questions and nothing else.
use crate::state::*;
use crate::ui::*;
use smooth_core::config::{Edge, Theme};
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub const SIZE: (f32, f32) = (520.0, 400.0);

pub fn draw(ui: &mut Ui, step: u8) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(34.0, 30.0);
    let mut foot = a.cut_bottom(40.0);
    for i in 0..3u8 {
        let on = i == step;
        ui.p.fill(rect(foot.x + i as f32 * 14.0 + if i > step { 14.0 } else { 0.0 }, foot.cy() - 3.5, if on { 21.0 } else { 7.0 }, 7.0), 3.5, if on { c.accent } else { c.track });
    }
    let next = foot.cut_right(140.0);
    match step {
        0 => {
            mark(ui, rect(a.x, a.y, 44.0, 44.0));
            a.cut_top(62.0);
            ui.text(&format!("{} {}", tr("This is"), smooth_core::APP), a.cut_top(36.0), 26.0, 600, c.text);
            a.cut_top(6.0);
            let h = ui.para(tr("A floating bar instead of the taskbar, and one pill in the middle that turns into whatever you need: music, search, notes, a timer."), a, 14.0, c.dim);
            a.cut_top(h + 20.0);
            for (gl, t) in [
                (g::KEYBOARD, tr("The Windows key opens Start and search")),
                (g::SHIELD, tr("No account, no tracking, everything stays on this PC")),
                (g::RESTART, tr("Quit at any time and your taskbar comes back")),
            ] {
                let mut r = a.cut_top(30.0);
                ui.p.icon(gl, r.cut_left(20.0), 15.0, c.accent);
                r.cut_left(12.0);
                ui.text(t, r, 13.5, 400, c.text);
            }
            ui.button(next, None, tr("Continue"), Kind::Primary, Act::Open(What::Welcome(1)));
        }
        1 => {
            head(ui, &mut a, tr("How should it look?"), tr("You can change all of this later in settings."));
            ui.text(tr("Theme"), a.cut_top(26.0), 12.5, 600, c.dim);
            let t = st.cfg.look.theme;
            let set = |t: Theme| Act::Set(Rc::new(move |c| c.look.theme = t));
            ui.segments(
                a.cut_top(42.0),
                &[(tr("Dark").into(), t == Theme::Dark, set(Theme::Dark)), (tr("Light").into(), t == Theme::Light, set(Theme::Light)), (tr("Like Windows").into(), t == Theme::Auto, set(Theme::Auto))],
            );
            a.cut_top(14.0);
            ui.text(tr("Place on the screen"), a.cut_top(26.0), 12.5, 600, c.dim);
            let e = st.cfg.bar.edge;
            let set = |e: Edge| Act::Set(Rc::new(move |c| c.bar.edge = e));
            ui.segments(a.cut_top(42.0), &[(tr("Bottom").into(), e == Edge::Bottom, set(Edge::Bottom)), (tr("Top").into(), e == Edge::Top, set(Edge::Top))]);
            ui.button(foot.cut_right(110.0).inset(6.0, 0.0), None, tr("Back"), Kind::Quiet, Act::Open(What::Welcome(0)));
            ui.button(next, None, tr("Continue"), Kind::Primary, Act::Open(What::Welcome(2)));
        }
        _ => {
            head(ui, &mut a, tr("How deep should it go?"), tr("Everything here can be undone with one click."));
            let g = &st.cfg.general;
            type Row<'a> = (&'a str, &'a str, bool, Act);
            let rows: [Row; 3] = [
                (tr("Replace the taskbar"), tr("The Windows taskbar hides while this runs"), g.replace_taskbar, Act::Set(Rc::new(|c| c.general.replace_taskbar ^= true))),
                (tr("Windows key and Alt+Tab"), tr("Open Start and the window switcher from here"), g.win_key && g.alt_tab, {
                    let on = !(g.win_key && g.alt_tab);
                    Act::Set(Rc::new(move |c| (c.general.win_key, c.general.alt_tab) = (on, on)))
                }),
                (tr("Start with Windows"), tr("Be there right after signing in"), st.autostart, Act::Autostart(!st.autostart)),
            ];
            for (t, s, on, act) in rows {
                let r = a.cut_top(60.0).inset(0.0, 4.0);
                ui.card(r);
                let pad = 16.0;
                let q = r.inset(pad, 0.0);
                ui.text(t, rect(q.x, q.y + 7.0, q.w - 60.0, 20.0), 13.5, 600, c.text);
                ui.text(s, rect(q.x, q.y + 27.0, q.w - 60.0, 18.0), 12.0, 400, c.dim);
                ui.toggle(r, pad, 16.0, on, t, act);
            }
            ui.button(foot.cut_right(110.0).inset(6.0, 0.0), None, tr("Back"), Kind::Quiet, Act::Open(What::Welcome(1)));
            ui.button(next, None, tr("Start"), Kind::Primary, Act::Close);
        }
    }
}
fn head(ui: &mut Ui, a: &mut Rect, title: &str, sub: &str) {
    ui.text(title, a.cut_top(36.0), 24.0, 600, ui.c.text);
    ui.text(sub, a.cut_top(24.0), 13.5, 400, ui.c.dim);
    a.cut_top(18.0);
}
/// The mark of the app, as on its icon: the island on a coloured ground, with a cover and a wave.
pub fn mark(ui: &Ui, r: Rect) {
    use smooth_core::color::{rgb, Blend, Color};
    let k = r.h / 40.0;
    let p = &ui.p;
    p.fill_blend(r, 9.6 * k, &Blend::new(&[(0.0, rgb(0x4f7cff)), (0.48, rgb(0x9b4dff)), (1.0, rgb(0xff5c8a))], (0.1, 0.0), (0.9, 1.0)));
    p.stroke(r.inset(0.4, 0.4), 9.4 * k, 0.8, Color::WHITE.alpha(0.18));
    let pill = r.center(31.0 * k, 11.5 * k);
    p.fill(pill, pill.h / 2.0, Color::BLACK);
    let art = rect(pill.x + 3.4 * k, pill.cy() - 3.2 * k, 6.4 * k, 6.4 * k);
    p.fill_blend(art, 1.8 * k, &Blend::new(&[(0.0, rgb(0xffd166)), (0.5, rgb(0xff7a59)), (1.0, rgb(0xff3d7f))], (0.0, 0.0), (1.0, 1.0)));
    for (i, h) in [2.6, 6.8, 4.8, 2.0].into_iter().enumerate() {
        let x = pill.right() - 11.4 * k + i as f32 * 2.2 * k;
        p.fill(rect(x, pill.cy() - h * k / 2.0, 1.4 * k, h * k), 0.7 * k, rgb(0x5ee6b0));
    }
}

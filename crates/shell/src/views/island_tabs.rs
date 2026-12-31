//! The open Dynamic Island: the tab, and under it a row of round buttons with the time at its end.
//!
//! A tab is a stack of blocks. Each knows its height and how to draw itself, so the island is
//! always exactly as high as what is in it.
use super::bar::{degrees, sky_glyph, utc};
use super::home::ago;
use super::island::*;
use super::glyphs;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::{Align, TextStyle};
use smooth_core::color::{rgb, Color};
use smooth_core::date::{countdown, minutes, span};
use smooth_core::i18n::{capital, long_date, tr};
use smooth_core::media::Kind as MediaKind;
use smooth_core::usage::Plan;
use smooth_core::{rect, Rect};
use smooth_platform::notify::Note;
use wowisland_wow::grab::Job;
use wowisland_wow::lol::Coach;

const W: f32 = 436.0;
const SIDE: f32 = 20.0;
const TOP: f32 = 18.0;
const BOTTOM: f32 = 15.0;
/// The round buttons, and the space over them.
const TABS: f32 = 32.0;
const OVER: f32 = 14.0;
const INNER: f32 = W - SIDE * 2.0;
/// The gap between two cards.
const GAP: f32 = 7.0;
const MOST: f32 = 640.0;
const PLAYER: f32 = 152.0;

// ------------------------------------------------------------------ blocks

type Draw<'a> = Box<dyn Fn(&mut Ui, Rect) + 'a>;

#[derive(Default)]
struct Stack<'a>(Vec<(f32, Draw<'a>)>);

impl<'a> Stack<'a> {
    fn add(&mut self, h: f32, draw: impl Fn(&mut Ui, Rect) + 'a) {
        self.0.push((h, Box::new(draw)));
    }
    fn height(&self) -> f32 {
        self.0.iter().map(|b| b.0).sum()
    }
    fn draw(&self, ui: &mut Ui, mut a: Rect) {
        for (h, draw) in &self.0 {
            let r = a.cut_top(*h);
            draw(ui, r);
        }
    }
    /// What the whole tab is about: a mark, a name, how much of it there is, and what to do with it.
    fn head(&mut self, lead: impl Fn(&mut Ui, Rect) + 'a, name: impl Into<String>, note: impl Into<String>, acts: Vec<(&'static str, Act)>) {
        let (name, note) = (name.into(), note.into());
        self.add(26.0 + 11.0, move |ui, r| {
            let mut r = rect(r.x, r.y, r.w, 26.0);
            lead(ui, r.cut_left(24.0).center(22.0, 22.0));
            r.cut_left(9.0);
            for (label, act) in acts.iter().rev() {
                tag(ui, &mut r, label, act.clone());
            }
            ui.text(&name, r, 15.0, 650, ui.c.text);
            r.cut_left(ui.p.measure(&name, 15.0, 650).ceil() + 9.0);
            ui.text(&note, rect(r.x, r.y + 1.0, r.w, r.h), 12.0, 400, ui.c.faint);
        });
    }
    /// What the cards under it are about, and one thing to do with all of them.
    fn title(&mut self, name: impl Into<String>, more: Option<(&'static str, Act)>) {
        let name = name.into().to_uppercase();
        let h = if more.is_some() { 32.0 } else { 25.0 };
        self.add(h, move |ui, r| {
            let mut r = rect(r.x + 2.0, r.y + 2.0, r.w - 2.0, h - 7.0);
            if let Some((label, act)) = &more {
                tag(ui, &mut r, label, act.clone());
            }
            ui.text(&name, r, 11.0, 600, ui.c.faint);
        });
    }
    /// A card with a picture, two lines and whatever `trail` puts at the right.
    fn row(&mut self, title: impl Into<String>, sub: impl Into<String>, act: Option<Act>, lead: impl Fn(&mut Ui, Rect) + 'a, trail: impl Fn(&mut Ui, &mut Rect) + 'a) {
        let (title, sub) = (title.into(), sub.into());
        self.add(50.0 + GAP, move |ui, r| {
            let r = rect(r.x, r.y, r.w, 50.0);
            ui.p.fill(r, 16.0, ui.c.card);
            if let Some(a) = &act {
                ui.spot(r, &title, 16.0, a.clone());
            }
            let mut q = r.inset(9.0, 0.0);
            lead(ui, q.cut_left(34.0).center(34.0, 34.0));
            q.cut_left(11.0);
            trail(ui, &mut q);
            two(ui, q, &title, &sub);
        });
    }
}

/// A tab: what stays at the top, what scrolls, what stays at the bottom.
#[derive(Default)]
struct Face<'a> {
    top: Stack<'a>,
    body: Stack<'a>,
    foot: Stack<'a>,
}

fn face<'a>(st: &'a State, sh: &Shared) -> Face<'a> {
    let mut f = Face::default();
    if st.wow.secret.is_some() {
        f.top.add(64.0 + 8.0, secret);
    }
    match st.wow.top_tab {
        TopTab::Home => home_tab(st, &mut f),
        TopTab::Music => music_tab(st, &mut f),
        TopTab::Alerts => alerts_tab(st, sh, &mut f),
        TopTab::Tools => tools_tab(st, sh, &mut f),
        TopTab::Discord => discord_tab(st, &mut f),
        TopTab::Claude => ai_tab(st, sh, &mut f),
        TopTab::Games => games_tab(st, sh, &mut f),
        TopTab::Devices => devices_tab(st, &mut f),
    }
    f
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx) -> (f32, f32) {
    let f = face(st, sh);
    // The last card brings a gap that the buttons already have over them.
    let h = TOP + f.top.height() + f.body.height() + f.foot.height() - if f.foot.0.is_empty() { GAP } else { 0.0 } + OVER + TABS + BOTTOM;
    (W, h.min(MOST).min(ctx.h - 90.0))
}

pub fn draw(ui: &mut Ui) {
    let f = face(ui.st, ui.p.shared());
    let mut a = ui.p.area().inset(SIDE, 0.0);
    a.cut_top(TOP);
    a.cut_bottom(BOTTOM);
    let row = a.cut_bottom(TABS);
    a.cut_bottom(OVER);
    f.top.draw(ui, a.cut_top(f.top.height()));
    if f.foot.0.is_empty() {
        a.h += GAP;
    } else {
        f.foot.draw(ui, a.cut_bottom(f.foot.height()));
    }
    let h = f.body.height();
    if h > 0.0 {
        ui.out.body = Some((a, h.max(a.h)));
    }
    tabs(ui, row);
}

pub fn body(ui: &mut Ui) {
    let f = face(ui.st, ui.p.shared());
    f.body.draw(ui, ui.p.area());
}

// ------------------------------------------------------------------ pieces

fn tab_name(t: TopTab) -> &'static str {
    match t {
        TopTab::Home => tr("Home"),
        TopTab::Music => tr("Music"),
        TopTab::Alerts => tr("Alerts"),
        TopTab::Tools => tr("Tools"),
        TopTab::Discord => "Discord",
        TopTab::Claude => tr("AI"),
        TopTab::Games => tr("Games"),
        TopTab::Devices => tr("Devices"),
    }
}

/// The colour of a tab, and the lighter one of its mark on it.
fn tone(t: TopTab) -> (Color, Color) {
    let (a, b) = match t {
        TopTab::Music => (0xff375f, 0xff7a95),
        TopTab::Discord => (BLURPLE, 0xa3abff),
        TopTab::Claude => (CLAUDE, 0xe8a184),
        TopTab::Games => (0x8b5cf6, 0xc0a6ff),
        TopTab::Devices => (0x14b8a6, 0x5eead4),
        TopTab::Home | TopTab::Alerts | TopTab::Tools => (BLUE, 0x64b5ff),
    };
    (rgb(a), rgb(b))
}

fn tabs(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let w = &st.wow;
    let time = st.clock(minutes(st.now));
    let wide = ui.p.measure(&time, 13.0, 600).ceil() + 1.0;
    let t = a.cut_right(wide);
    ui.right(&time, t, 13.0, 600, c.dim);
    ui.spot(rect(t.x - 5.0, t.cy() - 13.0, t.w + 10.0, 26.0), tr("Close"), 13.0, Act::Wow(WowAct::TopExpand(false))).tip = Some(tr("Close").into());
    a.cut_right(7.0);
    let pin = a.cut_right(24.0).center(24.0, 24.0);
    if w.top_pinned {
        ui.p.circle(pin.cx(), pin.cy(), 12.0, rgb(BLUE).alpha(0.30));
    }
    ui.p.icon(g::PIN, pin, 12.0, if w.top_pinned { rgb(0x64b5ff) } else { c.faint });
    let s = ui.spot(pin, tr("Keep it open"), 12.0, Act::Wow(WowAct::TopPin));
    s.role = Role::Toggle(w.top_pinned);
    s.tip = Some(tr("Keep it open").into());

    for t in TopTab::ALL {
        let on = w.top_tab == t;
        let name = tab_name(t);
        let r = a.cut_left(TABS).center(TABS, TABS);
        a.cut_left(4.0);
        let (ground, mark) = tone(t);
        ui.p.fill(r, TABS / 2.0, if on { ground.alpha(0.32) } else { c.well });
        let col = if on || matches!(t, TopTab::Tools | TopTab::Claude) { mark } else { c.text.alpha(0.92) };
        match t {
            TopTab::Home => ui.p.icon(g::HOME, r, 15.0, col),
            TopTab::Music => glyphs::music(ui.p, r, 16.0, col),
            TopTab::Alerts => glyphs::bell(ui.p, r, 16.0, col, on),
            TopTab::Tools => glyphs::download(ui.p, r, 16.0, col),
            TopTab::Discord => glyphs::discord(ui.p, r, 17.0, col, c.solid),
            TopTab::Claude => glyphs::ai_sparkle(ui.p, r, 16.5, col),
            TopTab::Games if w.lol.is_some() => glyphs::lol_sword(ui.p, r, 16.0, col),
            TopTab::Games => glyphs::gamepad(ui.p, r, 17.0, col, c.solid),
            TopTab::Devices => glyphs::devices(ui.p, r, 16.5, col, w.iphone.battery, w.iphone.charging),
        }
        let n = st.unread() + w.mails.len();
        let dot = match t {
            TopTab::Alerts if n > 0 && !on => {
                let s = if n > 9 { "9+".into() } else { n.to_string() };
                let b = rect(r.right() - 12.0, r.y - 4.0, if n > 9 { 20.0 } else { 16.0 }, 16.0);
                ui.p.fill(b, 8.0, rgb(0xff3b30));
                ui.center(&s, b, 10.0, 700, Color::WHITE);
                None
            }
            TopTab::Music => song(st).filter(|s| s.playing).map(|s| s.tint.unwrap_or(c.accent)),
            TopTab::Tools => (!w.downloads.is_empty() || w.grab_jobs.iter().any(running)).then_some(rgb(BLUE)),
            TopTab::Discord => w.discord.channel.as_ref().map(|_| rgb(GREEN)),
            TopTab::Claude => w.claude_streaming.then_some(rgb(CLAUDE)),
            TopTab::Games => (w.lol.is_some() || w.games.running.is_some()).then_some(rgb(ORANGE)),
            _ => None,
        };
        if let Some(col) = dot.filter(|_| !on) {
            ui.p.circle(r.right() - 4.5, r.y + 4.5, 5.5, c.solid);
            ui.p.circle(r.right() - 4.5, r.y + 4.5, 3.5, col);
        }
        let s = ui.spot(r, name, TABS / 2.0, Act::Wow(WowAct::TopTab(t)));
        s.role = Role::Radio(on);
        s.tip = Some(name.into());
    }
    let r = a.cut_left(TABS);
    ui.p.fill(r, TABS / 2.0, c.well);
    ui.p.icon(g::SETTINGS, r, 15.0, c.text.alpha(0.92));
    ui.spot(r, tr("Settings"), TABS / 2.0, Act::Open(What::Settings(Page::TopIsland))).tip = Some(tr("Settings").into());
}

fn two(ui: &Ui, q: Rect, title: &str, sub: &str) {
    if sub.is_empty() {
        return ui.text(title, q, 13.5, 600, ui.c.text);
    }
    ui.text(title, rect(q.x, q.cy() - 18.0, q.w, 19.0), 13.5, 600, ui.c.text);
    ui.text(sub, rect(q.x, q.cy() + 1.0, q.w, 17.0), 12.0, 400, ui.c.dim);
}
/// A button at the right end of `q`, as wide as its words.
fn small(ui: &mut Ui, q: &mut Rect, glyph: Option<char>, label: &str, kind: Kind, act: Act) {
    let w = ui.p.measure(label, 13.0, 600).ceil() + if glyph.is_some() { 48.0 } else { 28.0 };
    ui.button(q.cut_right(w).center(w, 30.0), glyph, label, kind, act);
    q.cut_right(8.0);
}
/// A small word to press at the right end of `q`.
fn tag(ui: &mut Ui, q: &mut Rect, label: &str, act: Act) {
    let w = ui.p.measure(label, 12.0, 600).ceil() + 22.0;
    let b = q.cut_right(w).center(w, 25.0);
    ui.p.fill(b, 12.5, ui.c.well);
    ui.center(label, b, 12.0, 600, ui.c.text.alpha(0.86));
    ui.spot(b, label, 12.5, act);
    q.cut_right(7.0);
}
/// A round button at the right end of `q`.
fn round(ui: &mut Ui, q: &mut Rect, glyph: char, label: &str, act: Act) {
    ui.icon_button(q.cut_right(30.0).center(28.0, 28.0), glyph, label, act).tip = Some(label.into());
    q.cut_right(2.0);
}
fn thin(ui: &mut Ui, r: Rect, v: f32, col: Color, label: &str, slide: Option<Slide>) {
    let v = v.clamp(0.0, 1.0);
    let line = r.center(r.w, 16.0);
    let bar = line.center(line.w, 5.0);
    ui.p.fill(bar, 2.5, ui.c.track);
    ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(5.0), 5.0), 2.5, col);
    if let Some(s) = slide {
        let s = ui.spot(line, label, 0.0, Act::Slide(s));
        s.role = Role::Slider;
        s.glow = None;
        s.value = v;
    }
}
fn wrapped(ui: &Ui, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
    ui.p.text(s, r, TextStyle { size, weight, align: Align::Left, color, wrap: true });
}
fn text_height(sh: &Shared, s: &str, size: f32, w: f32) -> f32 {
    sh.measure(s, size, 400, Some(w)).1.ceil()
}
fn str_of<'a>(v: &'a serde_json::Value, key: &str) -> &'a str {
    v.get(key).and_then(|v| v.as_str()).unwrap_or("")
}
fn running(j: &Job) -> bool {
    matches!(j.status.as_str(), "running" | "queued" | "post")
}
/// Two that exclude each other or belong side by side, over the whole width.
fn pair(ui: &mut Ui, r: Rect, n: usize) -> Vec<Rect> {
    let _ = ui;
    r.columns(n, 8.0)
}

/// A login code that came while the island was open.
fn secret(ui: &mut Ui, r: Rect) {
    let Some((s, _)) = &ui.st.wow.secret else { return };
    let c = ui.c;
    let col = rgb(if s.code.is_some() { GREEN } else { BLUE });
    let r = rect(r.x, r.y, r.w, 64.0);
    ui.p.fill(r, 16.0, col.alpha(0.16));
    let mut q = r.inset(12.0, 0.0);
    tile(ui, Mark::G(if s.code.is_some() { g::KEY } else { g::LINK }), q.cut_left(40.0).center(40.0, 40.0), col);
    q.cut_left(12.0);
    round(ui, &mut q, g::CLOSE, tr("Dismiss"), Act::Wow(WowAct::DismissSecret));
    match (&s.code, &s.link) {
        (Some(code), _) => {
            small(ui, &mut q, Some(if s.copied { g::CHECK } else { g::COPY }), if s.copied { tr("Copied") } else { tr("Copy") }, Kind::Normal, Act::Copy(code.clone()));
            ui.text(&s.from, rect(q.x, r.y + 10.0, q.w, 16.0), 12.0, 400, c.dim);
            ui.text(&super::bar::spaced(code), rect(q.x, r.y + 25.0, q.w, 30.0), 22.0, 600, c.text);
        }
        (_, Some(link)) => {
            small(ui, &mut q, Some(g::GLOBE), tr("Open"), Kind::Normal, Act::Url(link.clone()));
            two(ui, q, &s.from, &s.subject);
        }
        _ => {}
    }
}

// ------------------------------------------------------------------ home

fn home_tab<'a>(st: &'a State, f: &mut Face<'a>) {
    let w = &st.wow;
    let playing = song(st).is_some_and(|s| s.playing);
    if playing {
        // The music takes the place of the clock, whose time is at the end of the buttons as well.
        f.top.add(PLAYER, player);
        if w.lyrics.as_ref().is_some_and(|l| l.synced) && w.lyric_line.is_some() {
            f.top.add(44.0, |ui, r| {
                let (w, c) = (&ui.st.wow, ui.c);
                let (Some(l), Some(at)) = (&w.lyrics, w.lyric_idx) else { return };
                let line = |k: usize| l.lines.get(k).map_or("", |l| l.text.trim());
                ui.text(if line(at).is_empty() { "♪" } else { line(at) }, rect(r.x, r.y, r.w, 20.0), 14.0, 650, c.text);
                ui.text(line(at + 1), rect(r.x, r.y + 20.0, r.w, 17.0), 12.5, 400, c.faint);
            });
        }
        f.top.add(30.0 + 8.0, volume);
    } else {
        f.top.add(60.0, |ui, r| {
            let (st, c) = (ui.st, ui.c);
            let time = st.clock(minutes(st.now));
            let mut r = rect(r.x + 1.0, r.y - 2.0, r.w - 1.0, 50.0);
            let wide = ui.p.measure(&time, 40.0, 300).ceil();
            ui.text(&time, r.cut_left(wide + 2.0), 40.0, 300, c.text);
            r.cut_left(10.0);
            let low = rect(r.x, r.y + 17.0, r.w, 24.0);
            if let Some(k) = &st.weather {
                let t = degrees(st, k.temp);
                ui.right(&t, low, 15.0, 600, c.text);
                let wide = ui.p.measure(&t, 15.0, 600).ceil();
                ui.p.text(sky_glyph(k.sky, k.day), rect(low.right() - wide - 32.0, low.y, 26.0, 24.0), Ui::style(16.0, 400, c.text, Align::Right));
            }
            ui.text(&capital(&long_date(st.today())), rect(low.x, low.y, low.w - 72.0, low.h), 14.0, 400, c.dim);
        });
    }
    let towns = if playing { 0 } else { st.cfg.top_island.world_clocks.len().min(4) };
    if towns > 0 {
        f.top.add(48.0 + GAP + 1.0, move |ui, r| {
            let (st, c) = (ui.st, ui.c);
            let here = (st.now - utc(st)) / 60;
            for (k, r) in st.cfg.top_island.world_clocks.iter().zip(rect(r.x, r.y, r.w, 48.0).columns(towns, GAP)) {
                ui.p.fill(r, 16.0, c.card);
                let mut q = r.inset(12.0, 0.0);
                let t = utc(st) + k.offset_min as i64 * 60;
                let time = st.clock(minutes(t));
                ui.right(&time, q.cut_right(ui.p.measure(&time, 15.0, 600).ceil() + 1.0), 15.0, 600, c.text);
                let far = k.offset_min as i64 - (here as f64 / 15.0).round() as i64 * 15;
                let far = match (far / 60, far % 60) {
                    (0, 0) => tr("Same time").to_string(),
                    (h, 0) => format!("{h:+} h"),
                    (h, m) => format!("{h:+} h {:02}", m.abs()),
                };
                two(ui, q, &k.name, &far);
            }
        });
    }

    let n = st.unread() + w.mails.len();
    if n > 0 {
        let who = st.notes.first().map(|n| format!("{} · {}", n.app, n.title)).or(w.mails.first().map(|m| format!("Gmail · {}", m.1))).unwrap_or_default();
        let title = if n == 1 { tr("1 notification").into() } else { format!("{n} {}", tr("notifications")) };
        f.body.row(
            title,
            who,
            Some(Act::Wow(WowAct::TopTab(TopTab::Alerts))),
            |ui, r| match ui.st.notes.first() {
                Some(n) => ui.sender(n, r),
                None => tile(ui, Mark::G(g::MAIL), r, rgb(GMAIL)),
            },
            chevron,
        );
    }
    if playing {
        also(st, f, 2);
    } else {
        for (n, k) in st.media.order.iter().copied().take(2).enumerate() {
            f.body.add(ROW + GAP, move |ui, r| row(ui, rect(r.x, r.y, r.w, ROW), k, (n == 0).then_some(Act::Wow(WowAct::TopTab(TopTab::Music)))));
        }
    }
    if let Some(t) = &st.timer {
        f.body.row(
            countdown(t.left().as_secs_f32().ceil() as i64),
            if t.focus { tr("Focus: alerts are quiet") } else { tr("Timer") },
            None,
            |ui, r| {
                if let Some(t) = &ui.st.timer {
                    ui.p.ring(r.cx(), r.cy(), 13.0, 3.4, t.left().as_secs_f32() / t.total.max(1) as f32, ui.c.accent, ui.c.track);
                }
            },
            |ui, q| {
                let paused = ui.st.timer.as_ref().is_some_and(|t| t.paused.is_some());
                round(ui, q, g::CLOSE, tr("End"), Act::TimerStop);
                round(ui, q, if paused { g::PLAY } else { g::PAUSE }, if paused { tr("Resume") } else { tr("Pause") }, Act::TimerPause);
            },
        );
    }
    for j in w.grab_jobs.iter().filter(|j| running(j)).take(2) {
        job(&mut f.body, j, Some(Act::Wow(WowAct::TopTab(TopTab::Tools))));
    }
    if let Some(ch) = &w.discord.channel {
        let sub = if ch.guild.is_empty() { "Discord".into() } else { ch.guild.clone() };
        f.body.row(&ch.name, sub, Some(Act::Wow(WowAct::TopTab(TopTab::Discord))), |ui, r| tile(ui, Mark::Discord, r, rgb(BLURPLE)), |ui, q| {
            let m = &ui.st.wow.discord.members;
            for m in m.iter().take(4).rev() {
                let r = q.cut_right(21.0);
                avatar(ui, rect(r.x - 5.0, r.cy() - 13.0, 26.0, 26.0), &m.name, &m.avatar, m.speaking.then(|| rgb(GREEN)));
            }
            q.cut_right(10.0);
        });
    }
    if let Some(x) = &w.lol {
        let sub = match &x.opp {
            Some(o) => format!("vs {o} · {}", x.role),
            None => x.role.clone(),
        };
        f.body.row(&x.champ, sub, Some(Act::Wow(WowAct::TopTab(TopTab::Games))), |ui, r| champion(ui, ui.st.wow.lol.as_ref().map_or("", |x| &x.champ_icon), r), chevron);
    } else if let Some(x) = &w.games.running {
        f.body.row(&x.name, since(st, x.since), Some(Act::Wow(WowAct::TopTab(TopTab::Games))), |ui, r| game(ui, ui.st.wow.games.running.as_ref(), r), chevron);
    }
    if let Some((start, end, title, place, _)) = st.agenda(st.today()).into_iter().find(|e| e.1.max(e.0 + 60) > st.now) {
        let when = if end - start >= 86400 { tr("All day").into() } else { st.clock(minutes(start)) };
        f.body.row(title, if place.is_empty() { when } else { format!("{when} · {place}") }, Some(Act::Open(What::Calendar)), |ui, r| tile(ui, Mark::G(g::CALENDAR), r, rgb(RED)), chevron);
    }
    if w.iphone.connected {
        phone(&mut f.body, st, Some(Act::Wow(WowAct::TopTab(TopTab::Devices))));
    }

    f.foot.add(5.0 + 34.0, |ui, mut r| {
        r.cut_top(5.0);
        let (st, c) = (ui.st, ui.c);
        let quiet = st.sound.mic_muted == Some(true);
        let focus = st.timer.as_ref().is_some_and(|t| t.focus);
        let all = [
            (g::CAMERA, tr("Screenshot"), Act::Wow(WowAct::ShotRegion), None),
            (g::FOCUS, tr("Focus"), if focus { Act::TimerStop } else { Act::Focus }, focus.then_some(c.accent)),
            (g::MIC, if quiet { tr("Mic off") } else { tr("Mic on") }, Act::Wow(WowAct::MicMuteToggle), quiet.then(|| rgb(RED))),
        ];
        for ((gl, label, act, on), r) in all.into_iter().zip(r.columns(3, GAP)) {
            wide(ui, r, gl, label, on, act);
        }
    });
}
/// A button as wide as its place: the glyph beside its name.
fn wide(ui: &mut Ui, r: Rect, glyph: char, label: &str, on: Option<Color>, act: Act) {
    let c = ui.c;
    ui.p.fill(r, r.h / 2.0, on.map_or(c.card, |k| k.alpha(0.24)));
    let ink = on.map_or(c.text.alpha(0.92), |k| ink(ui, k));
    let w = (ui.p.measure(label, 12.5, 600).ceil() + 23.0).min(r.w - 16.0);
    let mut q = r.center(w, r.h);
    ui.p.icon(glyph, q.cut_left(16.0), 14.0, ink);
    q.cut_left(6.0);
    ui.text(label, rect(q.x, q.y, q.w + 1.0, q.h), 12.5, 600, ink);
    ui.spot(r, label, r.h / 2.0, act).role = if on.is_some() { Role::Toggle(true) } else { Role::Button };
}
/// A big button: the glyph over its name.
fn press(ui: &mut Ui, r: Rect, glyph: char, label: &str, on: Option<Color>, act: Act) {
    let c = ui.c;
    ui.p.fill(r, 14.0, on.map_or(c.card, |k| k.alpha(0.22)));
    let ink = on.map_or(c.text, |k| ink(ui, k));
    ui.p.icon(glyph, rect(r.x, r.y + 9.0, r.w, 18.0), 16.0, ink);
    ui.center(label, rect(r.x + 4.0, r.y + 30.0, r.w - 8.0, 16.0), 11.5, 600, if on.is_some() { ink } else { c.dim });
    ui.spot(r, label, 14.0, act).role = if on.is_some() { Role::Toggle(true) } else { Role::Button };
}
fn chevron(ui: &mut Ui, q: &mut Rect) {
    glyphs::chevron(ui.p, q.cut_right(18.0), 10.0, false, ui.c.faint);
    q.cut_right(6.0);
}

// ------------------------------------------------------------------ music

pub fn session<'a>(st: &'a State, app: &str) -> Option<&'a smooth_platform::audio::Session> {
    if let Some(exe) = st.player_exe(app) {
        if let Some(s) = st.sound.sessions.iter().find(|s| s.exe.eq_ignore_ascii_case(exe)) {
            return Some(s);
        }
    }
    let needle = app.to_lowercase();
    let name = st.app_name(app).to_lowercase();
    st.sound.sessions.iter().find(|s| {
        let stem = smooth_platform::util::file_stem(&s.exe).to_lowercase();
        !stem.is_empty()
            && (needle.contains(&stem)
                || name.contains(&stem)
                || ["spotifast", "spotify", "chrome", "firefox"].iter().any(|k| needle.contains(k) && stem.contains(k))
                || needle.contains("edge") && stem.contains("msedge"))
    })
}
/// Whatever else plays, in rows under the first.
fn also<'a>(st: &'a State, f: &mut Face<'a>, most: usize) {
    let Some(first) = st.media.order.first() else { return };
    let all = others(st, *first, most);
    for (n, k) in all.iter().copied().enumerate() {
        let last = n + 1 == all.len();
        f.top.add(ROW + if last { 10.0 } else { 6.0 }, move |ui, r| row(ui, rect(r.x, r.y, r.w, ROW), k, None));
    }
}
fn spotify(st: &State) -> Option<&wowisland_wow::spotify::State> {
    st.wow.spotify.as_ref().filter(|_| song(st).is_some_and(|s| s.app.to_lowercase().contains("spotif")) && wowisland_wow::spotify::is_connected())
}

fn music_tab<'a>(st: &'a State, f: &mut Face<'a>) {
    let w = &st.wow;
    if song(st).is_some() {
        f.top.add(PLAYER, player);
        also(st, f, 3);
    } else {
        f.top.add(112.0 + 8.0, |ui, r| {
            let r = rect(r.x, r.y, r.w, 112.0);
            ui.p.fill(r, 18.0, ui.c.card);
            ui.empty(r, g::PLAY, tr("Nothing playing"), tr("Start a song anywhere, it shows up here"));
        });
    }
    f.top.add(30.0 + 10.0, volume);
    f.top.add(32.0 + 10.0, |ui, r| {
        let w = &ui.st.wow;
        let now = if w.music_mixer_open { 2 } else { u8::from(w.local_music_view) };
        let first = if song(ui.st).is_none_or(|s| s.kind == MediaKind::Music) { tr("Lyrics") } else { tr("Now playing") };
        let all: Vec<_> = [first, tr("My music"), tr("Mixer")].iter().zip(0u8..).map(|(l, n)| (l.to_string(), n == now, if n == now { Act::None } else { Act::Wow(WowAct::MusicView(n)) })).collect();
        ui.segments(rect(r.x, r.y, r.w, 32.0), &all);
    });
    if w.music_mixer_open {
        return mixer(st, f);
    }
    if w.local_music_view {
        f.top.add(34.0 + 8.0, |ui, r| {
            let mut r = rect(r.x, r.y, r.w, 34.0);
            tag(ui, &mut r, tr("Folder"), Act::Wow(WowAct::LocalOpenFolder));
            ui.field(r, Field::MusicFilter, tr("Filter…"), Some(g::SEARCH), 12.5);
        });
        let q = st.draft(Field::MusicFilter).trim().to_lowercase();
        let found: Vec<_> = w.player_tracks.iter().enumerate().filter(|(_, t)| q.is_empty() || format!("{} {} {}", t.title, t.artist, t.album).to_lowercase().contains(&q)).take(80).collect();
        if found.is_empty() {
            f.body.add(110.0, |ui, r| ui.empty(r, g::FOLDER, tr("Nothing here yet"), tr("Put songs in the folder, or download some")));
        }
        for (i, t) in found {
            let on = w.local_live.as_ref().is_some_and(|l| l.track_id == t.id);
            f.body.add(46.0, move |ui, r| {
                let c = ui.c;
                let r = rect(r.x, r.y, r.w, 44.0);
                let tint = ink(ui, song(ui.st).and_then(|s| s.tint).unwrap_or(c.accent));
                if on {
                    ui.p.fill(r, 12.0, tint.alpha(0.16));
                }
                ui.spot(r, &t.title, 12.0, Act::Wow(WowAct::LocalPlay(i)));
                let mut q = r.inset(7.0, 0.0);
                let p = q.cut_left(34.0).center(34.0, 34.0);
                if !pic(ui, &format!("localcov:{}", t.id), p, 9.0) {
                    ui.p.fill(p, 9.0, c.track);
                    glyphs::music(ui.p, p, 15.0, if on { tint } else { c.dim });
                }
                q.cut_left(10.0);
                ui.icon_button(q.cut_right(28.0).center(26.0, 26.0), g::DELETE, tr("Delete"), Act::Wow(WowAct::LocalDelete(t.id.clone())));
                ui.right(&countdown(t.duration as i64), q.cut_right(46.0), 11.5, 400, c.faint);
                q.cut_right(8.0);
                ui.text(&t.title, rect(q.x, q.cy() - 17.0, q.w, 18.0), 13.0, 600, if on { tint } else { c.text });
                ui.text(if t.artist.is_empty() { &t.album } else { &t.artist }, rect(q.x, q.cy(), q.w, 16.0), 11.5, 400, c.dim);
            });
        }
        return;
    }
    if song(st).is_some_and(|s| s.kind != MediaKind::Music) {
        // Nobody sings in a broadcast or a video.
        return;
    }
    match w.lyrics.as_ref().filter(|l| !l.lines.is_empty() && song(st).is_some()) {
        Some(l) if l.synced => {
            // The line that is sung stands third, so what comes next is always in view.
            f.body.add(l.lines.len().min(7) as f32 * 28.0 + 6.0, |ui, r| {
                let (st, c) = (ui.st, ui.c);
                let Some(l) = &st.wow.lyrics else { return };
                let at = st.wow.lyric_idx;
                let from = at.unwrap_or(0).saturating_sub(2).min(l.lines.len().saturating_sub(7));
                for (k, line) in l.lines.iter().enumerate().skip(from).take(7) {
                    let q = rect(r.x + 1.0, r.y + (k - from) as f32 * 28.0, r.w - 2.0, 28.0);
                    let text = if line.text.trim().is_empty() { "♪" } else { &line.text };
                    if at == Some(k) {
                        let fit = (q.w / ui.p.measure(text, 17.0, 700).max(1.0)).min(1.0);
                        ui.text(text, q, (17.0 * fit).max(13.0), 700, c.text);
                    } else {
                        ui.text(text, q, 14.0, 600, if at.is_some_and(|a| k < a) { c.faint } else { c.dim });
                    }
                }
            });
        }
        Some(l) => {
            for line in &l.lines {
                f.body.add(24.0, |ui, r| ui.text(&line.text, r.inset(6.0, 0.0), 13.5, 400, ui.c.text));
            }
        }
        None => f.body.add(96.0, |ui, r| ui.empty(r, g::TEXT, tr("No lyrics found"), tr("They appear by themselves when the song has some"))),
    }
    f.foot.add(34.0, |ui, r| {
        let on = ui.st.cfg.top_island.lyrics_compact;
        let r = rect(r.x, r.y + 4.0, r.w, 30.0);
        ui.text(tr("Lyrics in the closed island"), r, 12.5, 400, ui.c.dim);
        ui.toggle(r, 0.0, 10.0, on, tr("Lyrics in the closed island"), Act::Set(std::rc::Rc::new(|c| c.top_island.lyrics_compact ^= true)));
    });
}

fn player(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(s) = song(st) else { return };
    let tint = s.tint.filter(|_| st.cfg.look.album_colour).unwrap_or(c.accent);
    let mut a = rect(r.x, r.y, r.w, PLAYER);
    let mut top = a.cut_top(62.0);
    let art = top.cut_left(62.0);
    if s.live() {
        // Whoever broadcasts is known by a round picture with a red ring.
        ui.p.stroke(art.inset(1.0, 1.0), 30.0, 2.4, if s.playing { rgb(RED) } else { c.track });
        cover(ui, &s, art.inset(5.0, 5.0), 26.0);
    } else {
        cover(ui, &s, art, 14.0);
    }
    top.cut_left(14.0);
    let bars = top.cut_right(30.0);
    wave(ui, bars.center(28.0, 20.0), s.playing, tint);
    top.cut_right(12.0);
    let app = s.place_and_kind(st);
    if s.artist.is_empty() {
        ui.text(s.title, rect(top.x, top.y + 11.0, top.w, 21.0), 15.5, 650, c.text);
        ui.text(&app.to_uppercase(), rect(top.x, top.y + 34.0, top.w, 15.0), 10.5, 600, c.faint);
    } else {
        ui.text(s.title, rect(top.x, top.y + 1.0, top.w, 21.0), 15.5, 650, c.text);
        ui.text(s.artist, rect(top.x, top.y + 22.0, top.w, 19.0), 13.5, 400, c.dim);
        ui.text(&app.to_uppercase(), rect(top.x, top.y + 43.0, top.w, 15.0), 10.5, 600, c.faint);
    }

    a.cut_top(9.0);
    let line = a.cut_top(16.0);
    let times = a.cut_top(14.0);
    if s.duration > 0.0 {
        thin(ui, line, (s.now / s.duration) as f32, c.text.alpha(0.92), tr("Position"), s.can_seek.then_some(if s.own() { Slide::LocalSeek } else { Slide::Seek }));
        ui.text(&countdown(s.now as i64), times, 10.5, 400, c.dim);
        ui.right(&format!("−{}", countdown((s.duration - s.now).max(0.0) as i64)), times, 10.5, 400, c.dim);
    } else if s.live() {
        thin(ui, line, 1.0, if s.playing { rgb(RED) } else { c.dim }, tr("Live"), None);
        let mut end = rect(times.x, times.y, times.w, times.h + 3.0);
        badge(ui, end.cut_right(badge_width(ui.p.shared())), s.playing);
    }
    a.cut_top(2.0);
    let mut keys = a.cut_top(44.0);
    let modes = if s.own() {
        let l = st.wow.local_live.as_ref();
        Some((l.is_some_and(|l| l.shuffle), l.map_or(0, |l| l.repeat), Act::Wow(WowAct::LocalControl("shuffle")), Act::Wow(WowAct::LocalControl("repeat"))))
    } else {
        spotify(st).map(|x| {
            let (on, rep) = (x.shuffle.unwrap_or(false), x.repeat.as_deref());
            let (n, next) = match rep {
                Some("context") => (1, "track"),
                Some("track") => (2, "off"),
                _ => (0, "context"),
            };
            (on, n, Act::Wow(WowAct::SpotifyMode(Some(!on), None)), Act::Wow(WowAct::SpotifyMode(None, Some(next))))
        })
    };
    if let Some((shuffle, repeat, a, b)) = modes {
        let (left, right) = (keys.cut_left(38.0).center(34.0, 34.0), keys.cut_right(38.0).center(34.0, 34.0));
        for (r, gl, on, label, act) in [(left, g::SHUFFLE, shuffle, tr("Shuffle"), a), (right, g::REPEAT, repeat > 0, tr("Repeat"), b)] {
            ui.p.icon(gl, r, 15.0, if on { c.text } else { c.dim });
            if on {
                ui.p.circle(r.cx(), r.bottom() - 1.0, 2.0, ink(ui, tint));
            }
            if repeat == 2 && gl == g::REPEAT {
                ui.center("1", rect(r.right() - 11.0, r.y + 1.0, 10.0, 12.0), 9.0, 700, c.text);
            }
            ui.spot(r, label, 17.0, act).role = Role::Toggle(on);
        }
    }
    let (prev, play, next) = (s.prev(), Some(s.toggle()), s.next());
    let mid = rect(r.cx(), keys.y, 0.0, keys.h);
    for (x, size, glyph, label, act) in [(-66.0, 18.0, g::PREV, tr("Previous"), prev), (0.0, 25.0, if s.playing { g::PAUSE } else { g::PLAY }, if s.playing { tr("Pause") } else { tr("Play") }, play), (66.0, 18.0, g::NEXT, tr("Next"), next)] {
        if s.live() && act.is_none() {
            continue;
        }
        let q = mid.offset(x, 0.0).center(44.0, 44.0);
        ui.p.icon(glyph, q, size, if act.is_some() { c.text } else { c.faint });
        if let Some(a) = act {
            ui.spot(q, label, 22.0, a);
        }
    }
}

/// How loud what plays is, between a small and a big speaker.
fn volume(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut r = rect(r.x, r.y, r.w, 30.0);
    let own = st.local_music_active();
    let app = song(st).filter(|_| !own).and_then(|s| session(st, s.app));
    // Spotify's own volume, the one its slider shows; what Windows makes of an app comes after that, and only if there is no other.
    let itself = spotify(st).filter(|s| !own && s.supports_volume).and_then(|s| s.volume);
    let (level, muted, slide, mute, label) = match (itself, app) {
        _ if own => (st.wow.local_volume as f32 / 100.0, false, Slide::LocalVolume, None, tr("My music").to_string()),
        (Some(v), s) => (v as f32 / 100.0, s.is_some_and(|s| s.muted), Slide::SpotifyVolume, s.map(|s| Act::MuteApp(s.exe.clone(), !s.muted)), "Spotify".into()),
        (None, Some(s)) => (s.volume, s.muted, Slide::App(s.exe.clone()), Some(Act::MuteApp(s.exe.clone(), !s.muted)), st.app_name(&s.exe)),
        (None, None) => (st.sound.volume, st.sound.muted, Slide::Volume, Some(Act::Mute), tr("Volume").into()),
    };
    let i = r.cut_left(30.0).center(28.0, 28.0);
    let gl = if muted { g::MUTE } else { g::VOLUME[0] };
    match mute {
        Some(a) => {
            ui.p.icon(gl, i, 14.0, if muted { rgb(RED) } else { c.dim });
            ui.spot(i, tr("Mute"), 14.0, a).role = Role::Toggle(muted);
        }
        None => ui.p.icon(gl, i, 14.0, c.dim),
    }
    r.cut_left(4.0);
    let v = if muted { 0.0 } else { level };
    ui.right(&percent(v), r.cut_right(38.0), 11.5, 600, c.dim);
    ui.p.icon(g::VOLUME[3], r.cut_right(24.0), 14.0, c.dim);
    r.cut_right(8.0);
    thin(ui, r, v, c.text.alpha(0.92), &label, Some(slide));
}
fn percent(v: f32) -> String {
    format!("{} %", (v * 100.0).round())
}
fn speaker(v: f32, muted: bool) -> char {
    match (v * 100.0) as u32 {
        _ if muted => g::MUTE,
        0 => g::VOLUME[0],
        1..=33 => g::VOLUME[1],
        34..=66 => g::VOLUME[2],
        _ => g::VOLUME[3],
    }
}
/// Where the sound comes out and what makes it.
fn mixer<'a>(st: &'a State, f: &mut Face<'a>) {
    f.body.title(tr("Audio output"), None);
    for d in st.sound.devices.iter().take(5) {
        let on = d.id == st.sound.device;
        f.body.add(38.0, move |ui, r| {
            let (st, c) = (ui.st, ui.c);
            let mut q = rect(r.x, r.y, r.w, 36.0);
            if !on {
                ui.spot(q, &d.name, 12.0, Act::Output(d.id.clone()));
            }
            ui.p.icon(if d.headphones { g::HEADPHONES } else { g::SPEAKER }, q.cut_left(26.0), 16.0, if on { c.text } else { c.dim });
            q.cut_left(8.0);
            if !on {
                return ui.text(&d.name, q, 13.0, 400, c.dim);
            }
            let words = q.cut_left(138.0);
            ui.text(&d.name, rect(words.x, words.cy() - 16.0, words.w, 17.0), 13.0, 600, c.text);
            ui.text(tr("by default"), rect(words.x, words.cy() + 1.0, words.w, 14.0), 11.0, 400, rgb(0x64b5ff));
            level(ui, q, st.sound.volume, st.sound.muted, true, &d.name, Slide::Volume, Act::Mute);
        });
    }
    f.body.add(6.0, |_, _| {});
    f.body.title(tr("Apps"), None);
    if st.sound.sessions.is_empty() {
        f.body.add(40.0, |ui, r| ui.text(tr("No app is making sound"), r, 12.5, 400, ui.c.dim));
    }
    for s in st.sound.sessions.iter().take(12) {
        f.body.add(38.0, move |ui, r| {
            let (st, c) = (ui.st, ui.c);
            let mut q = rect(r.x, r.y, r.w, 36.0);
            let name = if s.exe.is_empty() { tr("System sounds").into() } else { st.app_name(&s.exe) };
            let i = q.cut_left(26.0).center(24.0, 24.0);
            if s.exe.is_empty() {
                ui.p.icon(g::SPEAKER, i, 16.0, c.dim);
            } else {
                ui.picture(&IconRef::App(s.exe.clone()), i);
            }
            q.cut_left(8.0);
            ui.text(&name, q.cut_left(138.0), 13.0, 600, if s.playing { c.text } else { c.dim });
            level(ui, q, s.volume, s.muted, s.playing, &name, Slide::App(s.exe.clone()), Act::MuteApp(s.exe.clone(), !s.muted));
        });
    }
}
/// A slider, its value and what silences it.
fn level(ui: &mut Ui, mut q: Rect, v: f32, muted: bool, playing: bool, name: &str, slide: Slide, mute: Act) {
    let c = ui.c;
    q.cut_left(10.0);
    let b = q.cut_right(28.0).center(28.0, 28.0);
    ui.p.icon(speaker(v, muted), b, 14.0, if muted { rgb(RED) } else { c.dim });
    ui.spot(b, tr("Mute"), 14.0, mute).role = Role::Toggle(muted);
    ui.right(&percent(v), q.cut_right(44.0), 12.0, 400, c.dim);
    q.cut_right(8.0);
    thin(ui, q, v, c.text.alpha(if muted || !playing { 0.40 } else { 0.92 }), name, Some(slide));
}

// ------------------------------------------------------------------ alerts

/// Where the words of a notification begin.
const INDENT: f32 = 46.0;

fn alerts_tab<'a>(st: &'a State, sh: &Shared, f: &mut Face<'a>) {
    let w = &st.wow;
    let n = st.unread() + w.mails.len();
    if st.notes_denied {
        f.body.add(120.0, |ui, r| {
            ui.empty(rect(r.x, r.y, r.w, r.h - 36.0), g::BELL, tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"));
            ui.button(rect(r.cx() - 85.0, r.bottom() - 38.0, 170.0, 32.0), None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-notifications".into()));
        });
    }
    if n == 0 {
        if !st.notes_denied {
            f.body.add(150.0, |ui, r| ui.empty(r, g::BELL, tr("No notifications"), tr("Enjoy the quiet")));
        }
    } else {
        let acts = if st.notes.is_empty() { vec![] } else { vec![(tr("Clear everything"), Act::NotesClear)] };
        f.top.head(|ui, r| glyphs::bell(ui.p, r, 18.0, rgb(0x64b5ff), true), tr("Notifications"), n.to_string(), acts);
    }
    if !w.mails.is_empty() {
        let rows = w.mails.iter().take(12).map(|(account, from, subject, snippet)| {
            let body = if subject.is_empty() { one_line(snippet) } else { format!("{} — {}", one_line(subject), one_line(snippet)) };
            Entry { title: one_line(from), body, at: None, open: Act::Url(format!("https://mail.google.com/mail/u/{account}/#inbox")), close: None, note: None }
        });
        group(sh, &mut f.body, "Gmail".into(), false, Some(Act::Wow(WowAct::ClearMails)), rows.collect(), |ui, r| {
            tile(ui, Mark::G(g::MAIL), r, rgb(GMAIL));
            Some(rgb(GMAIL))
        });
    }
    // One card for each app, in the order in which they wrote last.
    let mut apps: Vec<Vec<&Note>> = vec![];
    for n in st.notes.iter().take(60) {
        match apps.iter_mut().find(|a| a[0].app == n.app && a[0].aumid == n.aumid) {
            Some(a) => a.push(n),
            None => apps.push(vec![n]),
        }
    }
    for a in apps {
        let first = a[0];
        let phone = wowisland_wow::phone_apps::is_phone(&first.aumid);
        let rows = a.iter().take(6).map(|n| {
            let (title, body) = if n.title == n.app && !n.body.is_empty() { (&n.body, "") } else { (&n.title, n.body.as_str()) };
            Entry { title: one_line(title), body: one_line(body), at: Some(n.at), open: Act::NoteOpen(n.id), close: Some(Act::NoteDismiss(n.id)), note: Some(n) }
        });
        group(sh, &mut f.body, first.app.clone(), phone, None, rows.collect(), move |ui, r| {
            let key = ui.st.note_icon(first);
            ui.picture(&if first.aumid.is_empty() { IconRef::Glyph(g::BELL) } else { IconRef::App(key.clone()) }, r);
            ui.st.tint(&key)
        });
    }
    for s in &w.gmail_statuses {
        f.body.add(24.0, |ui, r| {
            ui.p.circle(r.x + 10.0, r.cy(), 3.5, rgb(if s.ok { GREEN } else { RED }));
            let text = if s.ok { s.account.clone() } else { format!("{} — {}", s.account, s.message) };
            ui.text(&text, rect(r.x + 22.0, r.y, r.w - 26.0, r.h), 12.0, 400, if s.ok { ui.c.faint } else { ui.c.dim });
        });
    }
}

struct Entry<'a> {
    title: String,
    body: String,
    at: Option<i64>,
    open: Act,
    close: Option<Act>,
    note: Option<&'a Note>,
}
/// Everything one app has to say, in one card. `icon` draws its logo and says its colour.
fn group<'a>(sh: &Shared, s: &mut Stack<'a>, app: String, phone: bool, clear: Option<Act>, rows: Vec<Entry<'a>>, icon: impl Fn(&mut Ui, Rect) -> Option<Color> + 'a) {
    let wide = INNER - INDENT - 14.0;
    let heights: Vec<f32> = rows.iter().map(|e| 26.0 + lines(sh, &e.body, 12.5, wide) * 16.5 + 6.0).collect();
    let h = 36.0 + heights.iter().sum::<f32>() + 5.0;
    s.add(h + GAP, move |ui, r| {
        let c = ui.c;
        let r = rect(r.x, r.y, r.w, h);
        ui.p.fill(r, 16.0, c.card);
        let mut a = r;
        let top = a.cut_top(36.0);
        let col = icon(ui, rect(top.x + 12.0, top.y + 9.0, 22.0, 22.0)).unwrap_or(c.text);
        let mut q = rect(top.x + INDENT, top.y + 9.0, top.w - INDENT - 8.0, 22.0);
        if let Some(act) = &clear {
            ui.icon_button(q.cut_right(26.0).center(24.0, 24.0), g::CLOSE, tr("Clear"), act.clone());
        }
        let who = app.to_uppercase();
        let name = ui.p.measure(&who, 11.0, 700).ceil() + 1.0;
        ui.text(&who, q, 11.0, 700, ink(ui, col));
        if phone && name + 70.0 < q.w {
            ui.text("· IPHONE", rect(q.x + name + 4.0, q.y, 66.0, q.h), 11.0, 600, c.faint);
        }
        for (n, (e, h)) in rows.iter().zip(&heights).enumerate() {
            let r = a.cut_top(*h);
            if n > 0 {
                ui.p.fill(rect(r.x + INDENT, r.y - 0.5, r.w - INDENT, 1.0), 0.0, c.line);
            }
            ui.spot(rect(r.x + 5.0, r.y, r.w - 10.0, r.h), &format!("{app}: {}. {}", e.title, e.body), 12.0, e.open.clone());
            if let Some(b) = e.note.and_then(|n| n.face.as_ref()).and_then(|f| ui.st.icon(&format!("{}{}", crate::icons::FACE, f.path))) {
                ui.p.image(&b, rect(r.x + 10.0, r.y + 6.0, 26.0, 26.0), 13.0, 1.0);
            }
            let mut q = rect(r.x + INDENT, r.y + 5.0, r.w - INDENT - 10.0, 20.0);
            if let Some(act) = &e.close {
                let b = q.cut_right(24.0).center(22.0, 22.0);
                ui.p.icon(g::CLOSE, b, 10.0, c.faint);
                ui.spot(b, tr("Dismiss"), 11.0, act.clone());
            }
            if let Some(at) = e.at {
                let when = ago(ui.st, at);
                ui.right(&when, q.cut_right(ui.p.measure(&when, 11.5, 400).ceil() + 1.0), 11.5, 400, c.faint);
                q.cut_right(8.0);
            }
            ui.text(&e.title, q, 13.5, 600, c.text);
            if !e.body.is_empty() {
                wrapped(ui, &e.body, rect(r.x + INDENT, r.y + 25.0, wide, r.h - 29.0), 12.5, 400, c.dim);
            }
        }
    });
}

// ------------------------------------------------------------------ tools

/// How far a download is, or what became of it.
fn progress(j: &Job) -> String {
    let join = |v: Vec<String>| v.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
    match j.status.as_str() {
        "queued" => join(vec![j.label.clone(), tr("Waiting").into()]),
        "post" => join(vec![j.label.clone(), tr("Converting…").into()]),
        "running" => join(vec![
            j.pct.map_or(String::new(), |p| percent(p as f32)),
            if j.speed > 0 { format!("{}/s", bytes(j.speed)) } else { String::new() },
            j.eta.map_or(String::new(), |s| countdown(s as i64)),
            j.label.clone(),
        ]),
        "done" => join(vec![tr("Done").into(), j.label.clone(), if j.bytes > 0 { bytes(j.bytes) } else { String::new() }]),
        "error" => j.error.clone().unwrap_or_else(|| tr("The download failed").into()),
        _ => join(vec![tr("Stopped").into(), j.label.clone()]),
    }
}
fn job<'a>(s: &mut Stack<'a>, j: &'a Job, act: Option<Act>) {
    let title = if j.title.is_empty() { &j.url } else { &j.title };
    let act = act.or(if j.status == "done" { Some(Act::Wow(WowAct::GrabOpen(j.id))) } else { None });
    let music = j.kind == "audio";
    s.row(
        title,
        progress(j),
        act,
        move |ui, r| {
            if !pic(ui, j.thumb.as_deref().unwrap_or(""), r, 9.0) {
                tile(ui, if music { Mark::Music } else { Mark::Download }, r, rgb(if j.status == "error" { RED } else { BLUE }));
            }
        },
        move |ui, q| {
            let a = |a| Act::Wow(a);
            match j.status.as_str() {
                "running" | "queued" | "post" => {
                    round(ui, q, g::STOP, tr("Cancel"), a(WowAct::GrabCancel(j.id)));
                    if let Some(p) = j.pct {
                        let r = q.cut_right(30.0);
                        ui.p.ring(r.cx(), r.cy(), 9.0, 3.0, (p as f32).clamp(0.02, 1.0), rgb(BLUE), ui.c.track);
                    }
                }
                "done" => {
                    round(ui, q, g::DELETE, tr("Delete"), a(WowAct::GrabRemove(j.id)));
                    round(ui, q, g::CAST, tr("Send to the phone"), a(WowAct::GrabPhoneSend(j.id)));
                    if music {
                        round(ui, q, g::ADD, tr("Add to my music"), a(WowAct::GrabMusicAdd(j.id)));
                    }
                }
                "error" | "stopped" => {
                    round(ui, q, g::DELETE, tr("Delete"), a(WowAct::GrabRemove(j.id)));
                    round(ui, q, g::RESTART, tr("Try again"), a(WowAct::GrabRetry(j.id)));
                }
                _ => {}
            }
            q.cut_right(6.0);
        },
    );
}

fn tools_tab<'a>(st: &'a State, sh: &Shared, f: &mut Face<'a>) {
    let w = &st.wow;
    let gr = &w.grab;
    let ready = w.grab_setup.get("ready").and_then(|v| v.as_bool()).unwrap_or(false);
    let lead = |ui: &mut Ui, r: Rect| {
        ui.p.circle(r.cx(), r.cy(), 11.0, rgb(BLUE));
        glyphs::download(ui.p, r, 13.0, Color::WHITE);
    };
    f.top.head(lead, tr("Download"), "", vec![if ready { (tr("Folder"), Act::Wow(WowAct::GrabOpenDir)) } else { (tr("Install tools"), Act::Wow(WowAct::GrabInstall)) }]);
    f.top.add(38.0 + 9.0, |ui, r| {
        let mut r = rect(r.x, r.y, r.w, 38.0);
        let c = ui.c;
        ui.p.fill(r, 19.0, c.card);
        ui.p.stroke(r, 19.0, 1.5, rgb(BLUE).alpha(if ui.st.field == Some(Field::GrabUrl) { 1.0 } else { 0.55 }));
        let typed = !ui.st.draft(Field::GrabUrl).trim().is_empty();
        let (label, act) = if typed { (tr("Download"), WowAct::GrabStart("video")) } else { (tr("Paste"), WowAct::GrabPasteAndStart("video")) };
        r.cut_right(5.0);
        let wide = ui.p.measure(label, 13.0, 600).ceil() + 26.0;
        ui.button(r.cut_right(wide).center(wide, 28.0), None, label, Kind::Primary, Act::Wow(act));
        r.cut_right(6.0);
        let s = ui.spot(r, tr("YouTube, TikTok, X, Instagram link…"), 19.0, Act::Field(Field::GrabUrl));
        s.role = Role::Field;
        s.glow = None;
        r.cut_left(13.0);
        ui.p.icon(g::LINK, r.cut_left(16.0), 14.0, c.dim);
        r.cut_left(8.0);
        ui.edit(r, Field::GrabUrl, tr("YouTube, TikTok, X, Instagram link…"), 13.0);
    });
    if gr.probing {
        f.body.add(48.0 + GAP, |ui, r| {
            let r = rect(r.x, r.y, r.w, 48.0);
            ui.card(r);
            ui.center(tr("Looking at the link…"), r, 13.0, 600, ui.c.dim);
        });
    } else if let Some(e) = &gr.err {
        let h = text_height(sh, e, 12.5, INNER - 60.0).min(68.0) + 22.0;
        f.body.add(h + GAP, move |ui, r| {
            let r = rect(r.x, r.y, r.w, h);
            ui.p.fill(r, 14.0, rgb(RED).alpha(0.16));
            ui.icon_button(rect(r.right() - 36.0, r.y + 7.0, 28.0, 28.0), g::CLOSE, tr("Close"), Act::Wow(WowAct::GrabDismissProbe));
            wrapped(ui, e, rect(r.x + 14.0, r.y + 11.0, r.w - 60.0, h - 20.0), 12.5, 400, ui.c.text);
        });
    } else if let Some(d) = &gr.info {
        probe(&mut f.body, st, d);
    }
    f.body.add(34.0 + GAP, |ui, r| {
        let all = [(g::CAMERA, tr("Screenshot"), WowAct::ShotRegion), (g::SCREEN, tr("Whole screen"), WowAct::ShotFull)];
        for ((gl, label, act), r) in all.into_iter().zip(rect(r.x, r.y, r.w, 34.0).columns(2, GAP)) {
            wide(ui, r, gl, label, None, Act::Wow(act));
        }
    });
    if w.ocr_busy || w.ocr_text.is_some() || w.ocr_qr.is_some() {
        let text = w.ocr_qr.as_deref().or(w.ocr_text.as_deref()).unwrap_or("");
        let h = if w.ocr_busy { 48.0 } else { 40.0 + text_height(sh, text, 12.5, INNER - 28.0).clamp(18.0, 110.0) + 10.0 };
        f.body.add(h + GAP, move |ui, r| {
            let c = ui.c;
            let r = rect(r.x, r.y, r.w, h);
            ui.card(r);
            if ui.st.wow.ocr_busy {
                return ui.center(tr("Reading the picture…"), r, 13.0, 600, c.dim);
            }
            let qr = ui.st.wow.ocr_qr.is_some();
            let mut q = rect(r.x + 14.0, r.y + 6.0, r.w - 20.0, 30.0);
            round(ui, &mut q, g::CLOSE, tr("Close"), Act::Wow(WowAct::ClearOcr));
            round(ui, &mut q, g::COPY, tr("Copy"), Act::Copy(text.into()));
            if qr && text.starts_with("http") {
                round(ui, &mut q, g::GLOBE, tr("Open"), Act::Url(text.into()));
            }
            ui.text(if qr { tr("QR code") } else { tr("Text in the picture") }, q, 12.5, 600, c.dim);
            wrapped(ui, text, rect(r.x + 14.0, r.y + 38.0, r.w - 28.0, h - 46.0), 12.5, 400, c.text);
        });
    }
    if !w.grab_jobs.is_empty() || !w.downloads.is_empty() {
        let over = w.grab_jobs.iter().any(|j| !running(j));
        f.body.title(tr("Downloads"), over.then_some((tr("Clear"), Act::Wow(WowAct::GrabClearDone))));
    }
    for d in &w.downloads {
        let sub = if d.speed > 0 { format!("{} · {}/s", bytes(d.size), bytes(d.speed)) } else { bytes(d.size) };
        f.body.row(&d.name, sub, None, |ui, r| tile(ui, Mark::G(g::GLOBE), r, rgb(BLUE)), |_, _| {});
    }
    for j in w.grab_jobs.iter().rev().take(12) {
        job(&mut f.body, j, None);
    }
    f.body.title(tr("Send to the phone"), Some((tr("Look again"), Act::Wow(WowAct::LocalSendScan))));
    if let Some(s) = &w.localsend_status {
        f.body.add(24.0, |ui, r| ui.text(s, r.inset(4.0, 0.0), 12.5, 600, ink(ui, rgb(GREEN))));
    }
    if w.localsend_devices.is_empty() {
        f.body.add(44.0 + GAP, |ui, r| {
            let r = rect(r.x, r.y, r.w, 44.0);
            ui.p.fill(r, 16.0, ui.c.card);
            ui.center(tr("Open LocalSend on the phone, on the same Wi-Fi"), r, 12.5, 400, ui.c.dim);
        });
    }
    for (i, d) in w.localsend_devices.iter().enumerate() {
        f.body.row(&d.alias, &d.model, None, |ui, r| tile(ui, Mark::G(g::CAST), r, rgb(0x14b8a6)), move |ui, q| {
            small(ui, q, None, tr("Send files"), Kind::Normal, Act::Wow(WowAct::LocalSendPickAndSend(i)));
        });
    }
}

/// What was found behind a link, and what to take of it.
fn probe<'a>(s: &mut Stack<'a>, st: &'a State, d: &'a serde_json::Value) {
    let gr = &st.wow.grab;
    let (mix, list) = (!d["mix"].is_null(), !d["list"].is_null());
    let video = gr.kind == "video";
    let trim = gr.kind != "text" && d["playlist"].is_null();
    let extra = |on: bool, h: f32| if on { h } else { 0.0 };
    let h = 24.0 + 46.0 + 10.0 + extra(list, 42.0) + extra(mix, 42.0) + 34.0 + 8.0 + extra(video, 42.0) + extra(trim && gr.cut_on, 42.0) + 34.0;
    s.add(h + GAP + 2.0, move |ui, r| {
        let c = ui.c;
        let r = rect(r.x, r.y, r.w, h);
        ui.p.fill(r, 18.0, c.card);
        let mut q = r.inset(12.0, 12.0);
        let mut head = q.cut_top(46.0);
        ui.icon_button(rect(head.right() - 26.0, head.y - 2.0, 28.0, 28.0), g::CLOSE, tr("Close"), Act::Wow(WowAct::GrabDismissProbe));
        head.cut_right(32.0);
        let i = head.cut_left(80.0);
        if !pic(ui, str_of(d, "thumb"), i, 9.0) {
            ui.p.fill(i, 9.0, c.track);
            glyphs::download(ui.p, i, 18.0, c.dim);
        }
        head.cut_left(12.0);
        let what = if let Some(n) = d["playlist"].as_u64() {
            format!("Playlist · {n}")
        } else if d["is_gif"].as_bool().unwrap_or(false) {
            "GIF".into()
        } else {
            d["duration"].as_f64().filter(|x| *x > 0.0).map_or(String::new(), |s| countdown(s as i64))
        };
        let by = str_of(d, "author");
        let sub = if what.is_empty() || by.is_empty() { format!("{what}{by}") } else { format!("{by} · {what}") };
        two(ui, head, if str_of(d, "title").is_empty() { tr("Video") } else { str_of(d, "title") }, &sub);
        q.cut_top(10.0);

        let gr = &ui.st.wow.grab;
        let act = |on: bool, a: WowAct| if on { Act::None } else { Act::Wow(a) };
        let line = |ui: &mut Ui, q: &mut Rect, items: &[(String, bool, Act)]| {
            ui.segments(q.cut_top(34.0), items);
            q.cut_top(8.0);
        };
        if list {
            let n = d["list"]["count"].as_u64().unwrap_or(0);
            line(ui, &mut q, &[(tr("This one").into(), !gr.list_all, act(!gr.list_all, WowAct::GrabToggleListAll)), (format!("{} ({n})", tr("Whole playlist")), gr.list_all, act(gr.list_all, WowAct::GrabToggleListAll))]);
        }
        if mix {
            let all: Vec<_> = [0u32, 10, 25, 50, 100].map(|n| (if n == 0 { tr("This one").into() } else { format!("Mix {n}") }, gr.mix_n == n, Act::Wow(WowAct::GrabSetMix(n)))).into();
            line(ui, &mut q, &all);
        }
        let kinds: Vec<_> = [("video", tr("Video")), ("audio", "MP3"), ("gif", "GIF"), ("text", tr("Text"))].map(|(k, l)| (l.to_string(), gr.kind == k, Act::Wow(WowAct::GrabSetKind(k.into())))).into();
        line(ui, &mut q, &kinds);
        if video {
            let all: Vec<_> = [0u32, 1080, 720, 480].map(|n| (if n == 0 { "Max".into() } else { format!("{n}p") }, gr.fmt == n, Act::Wow(WowAct::GrabSetFmt(n)))).into();
            line(ui, &mut q, &all);
        }
        if trim && gr.cut_on {
            let cols = pair(ui, q.cut_top(34.0), 2);
            q.cut_top(8.0);
            ui.field(cols[0], Field::GrabCutStart, tr("Start (0:10)"), None, 12.5);
            ui.field(cols[1], Field::GrabCutEnd, tr("End (1:00)"), None, 12.5);
        }
        let mut foot = q.cut_top(34.0);
        if trim {
            let w = ui.p.measure(tr("Trim"), 13.0, 600).ceil() + 30.0;
            ui.button(foot.cut_left(w), None, tr("Trim"), Kind::Normal, Act::Wow(WowAct::GrabToggleCut)).role = Role::Toggle(gr.cut_on);
            foot.cut_left(8.0);
        }
        ui.button(foot, Some(g::DOWNLOAD), tr("Download"), Kind::Primary, Act::Wow(WowAct::GrabRunProbed));
    });
}

// ------------------------------------------------------------------ discord

fn discord_tab<'a>(st: &'a State, f: &mut Face<'a>) {
    let d = &st.wow.discord;
    let Some(ch) = d.channel.as_ref().filter(|_| d.linked) else {
        let linked = d.linked;
        f.body.add(if linked { 150.0 } else { 176.0 }, move |ui, r| {
            let a = r.center(r.w - 40.0, if linked { 104.0 } else { 146.0 });
            tile(ui, Mark::Discord, rect(a.cx() - 23.0, a.y, 46.0, 46.0), rgb(BLURPLE));
            let (title, sub) = if linked { (tr("Not in a voice channel"), tr("Join one and everybody shows up here")) } else { (tr("Discord is not linked"), tr("See who speaks, mute and hang up from here")) };
            ui.center(title, rect(a.x, a.y + 56.0, a.w, 20.0), 14.0, 600, ui.c.text);
            ui.center(sub, rect(a.x, a.y + 77.0, a.w, 18.0), 12.5, 400, ui.c.dim);
            if !linked {
                ui.button(rect(a.cx() - 80.0, a.y + 108.0, 160.0, 34.0), None, tr("Connect"), Kind::Primary, Act::Open(What::Settings(Page::Accounts)));
            }
        });
        return;
    };
    let n = d.members.len();
    let people = if n == 1 { tr("1 person").to_string() } else { format!("{n} {}", tr("people")) };
    f.top.row(&ch.name, if ch.guild.is_empty() { people } else { format!("{} · {people}", ch.guild) }, None, |ui, r| tile(ui, Mark::Discord, r, rgb(BLURPLE)), |_, _| {});
    f.top.add(54.0 + 10.0, |ui, r| {
        let d = &ui.st.wow.discord;
        let red = rgb(RED);
        let all = [
            (g::MIC, if d.mute { tr("Mic off") } else { tr("Mic on") }, d.mute.then_some(red), "mute"),
            (g::HEADPHONES, if d.deaf { tr("Sound off") } else { tr("Sound on") }, d.deaf.then_some(red), "deaf"),
            (g::CLOSE, tr("Hang up"), None, "leave"),
        ];
        for ((gl, label, on, act), r) in all.into_iter().zip(rect(r.x, r.y, r.w, 54.0).columns(3, GAP)) {
            press(ui, r, gl, label, on, Act::Wow(WowAct::DiscordAction(act)));
        }
    });
    for m in &d.members {
        f.body.add(46.0, |ui, r| {
            let c = ui.c;
            let r = rect(r.x, r.y, r.w, 44.0);
            if m.speaking {
                ui.p.fill(r, 14.0, rgb(GREEN).alpha(0.13));
            }
            let mut q = r.inset(9.0, 0.0);
            avatar(ui, q.cut_left(32.0).center(32.0, 32.0), &m.name, &m.avatar, m.speaking.then(|| rgb(GREEN)));
            q.cut_left(12.0);
            for (on, gl) in [(m.deaf, g::HEADPHONES), (m.mute, g::MIC)] {
                if on {
                    ui.p.icon(gl, q.cut_right(24.0), 14.0, ink(ui, rgb(RED)));
                }
            }
            if m.speaking {
                ui.right(tr("Speaking"), q.cut_right(80.0), 12.0, 600, ink(ui, rgb(GREEN)));
            }
            ui.text(&m.name, q, 13.5, 600, if m.mute || m.deaf { c.dim } else { c.text });
        });
    }
}

// ------------------------------------------------------------------ AI

fn account(s: &mut Stack, st: &State, p: &Plan) {
    let col = match p.maker.as_str() {
        "Claude" => CLAUDE,
        "Gemini" => GEMINI,
        _ => 0x10a37f,
    };
    let now = utc(st);
    let rows: Vec<(String, f32, String)> = p
        .windows
        .iter()
        .take(4)
        .map(|w| {
            let label = if !w.label.is_empty() {
                w.label.clone()
            } else if w.length >= 86400 {
                format!("{} {}", w.length / 86400, tr("d"))
            } else {
                format!("{} h", w.length / 3600)
            };
            // Whatever was used is given back once the time is over.
            let over = w.resets_at > 0 && w.resets_at <= now;
            (label, if over { 0.0 } else { w.used }, if w.resets_at > now { span(w.resets_at - now) } else { String::new() })
        })
        .collect();
    let (name, maker) = (p.name.clone(), p.maker.clone());
    let h = 38.0 + rows.len() as f32 * 24.0 + 6.0;
    s.add(h + GAP, move |ui, r| {
        let c = ui.c;
        let r = rect(r.x, r.y, r.w, h);
        ui.p.fill(r, 16.0, c.card);
        let mut a = rect(r.x + 12.0, r.y + 8.0, r.w - 26.0, r.h - 8.0);
        let mut head = a.cut_top(28.0);
        let i = head.cut_left(22.0).center(22.0, 22.0);
        match maker.as_str() {
            "Claude" => glyphs::claude_mark(ui.p, i, 18.0, rgb(CLAUDE)),
            "Gemini" => glyphs::gemini_mark(ui.p, i, 18.0, rgb(GEMINI)),
            _ => glyphs::ai_sparkle(ui.p, i, 17.0, ink(ui, rgb(col))),
        }
        head.cut_left(10.0);
        if maker != name {
            ui.right(&maker, head.cut_right(70.0), 12.0, 400, c.faint);
        }
        ui.text(&name, head, 13.5, 600, c.text);
        for (label, used, left) in &rows {
            let mut q = a.cut_top(24.0);
            ui.text(label, q.cut_left(74.0), 12.0, 400, c.dim);
            ui.right(left, q.cut_right(78.0), 11.5, 400, c.faint);
            let tone = if *used >= 90.0 { rgb(RED) } else if *used >= 75.0 { rgb(ORANGE) } else { rgb(col) };
            ui.right(&percent(used / 100.0), q.cut_right(46.0), 12.0, 600, if *used >= 75.0 { ink(ui, tone) } else { c.text });
            q.cut_right(10.0);
            let bar = q.center(q.w, 5.0);
            ui.p.fill(bar, 2.5, c.track);
            if *used > 0.0 {
                ui.p.fill(rect(bar.x, bar.y, (bar.w * (used / 100.0).min(1.0)).max(5.0), 5.0), 2.5, tone);
            }
        }
    });
}

/// Sign in to a Claude account again.
pub fn relogin(id: &str) -> Act {
    Act::Wow(if id == "main" { WowAct::ClaudeLogin } else { WowAct::ClaudeRelogin(id.into()) })
}

fn ai_tab<'a>(st: &'a State, sh: &Shared, f: &mut Face<'a>) {
    let w = &st.wow;
    let chat = !w.claude_messages.is_empty();
    let lapsed = st.lapsed();
    if st.accounts.is_empty() && lapsed.is_empty() {
        f.body.add(if chat { 70.0 } else { 150.0 }, |ui, r| ui.empty(r, g::CODE, tr("No AI account yet"), tr("Add one to see what is left of its limits")));
    }
    if !st.accounts.is_empty() || !lapsed.is_empty() || chat {
        f.body.head(|ui, r| glyphs::ai_sparkle(ui.p, r, 19.0, rgb(0xe8a184)), tr("AI limits"), "", vec![(tr("Accounts…"), Act::Open(What::Settings(Page::Ai)))]);
    }
    for p in &st.accounts {
        account(&mut f.body, st, p);
    }
    for (id, name) in lapsed.iter().cloned() {
        f.body.add(54.0 + GAP, move |ui, r| {
            let r = rect(r.x, r.y, r.w, 54.0);
            ui.p.fill(r, 16.0, ui.c.card);
            let mut q = r.inset(12.0, 0.0);
            glyphs::claude_mark(ui.p, q.cut_left(24.0).center(24.0, 24.0), 19.0, rgb(CLAUDE));
            q.cut_left(10.0);
            small(ui, &mut q, None, tr("Reconnect"), Kind::Primary, relogin(&id));
            two(ui, q, &name, tr("The sign-in has run out"));
        });
    }
    if st.accounts.is_empty() && lapsed.is_empty() {
        f.body.add(40.0, |ui, r| {
            let r = r.center(300.0, 34.0);
            for ((label, act), r) in [("Claude", WowAct::ClaudeAddAccount), ("Gemini", WowAct::GeminiAddAccount)].into_iter().zip(pair(ui, r, 2)) {
                ui.button(r, Some(g::ADD), label, Kind::Normal, Act::Wow(act));
            }
        });
    }
    if chat {
        let model = str_of(&w.claude_status, "model");
        f.body.title(if model.is_empty() { "Claude Code" } else { model }, Some((tr("New chat"), Act::Wow(WowAct::ClaudeReset))));
    }
    for m in &w.claude_messages {
        let most = INNER * if m.user { 0.8 } else { 1.0 } - 26.0;
        let wide = sh.measure(&m.text, 13.0, 400, None).0.ceil().min(most) + 1.0;
        let h = text_height(sh, &m.text, 13.0, most + 1.0) + 18.0;
        f.body.add(h + GAP, move |ui, r| {
            let c = ui.c;
            let w = if m.user { wide + 26.0 } else { r.w };
            let b = rect(if m.user { r.right() - w } else { r.x }, r.y, w, h);
            ui.p.fill(b, 15.0, if m.user { c.accent.alpha(0.24) } else { c.card });
            wrapped(ui, &m.text, rect(b.x + 13.0, b.y + 9.0, b.w - 25.0, b.h - 17.0), 13.0, 400, c.text);
        });
    }
    f.foot.add(44.0, |ui, r| {
        let mut r = rect(r.x, r.y + 8.0, r.w, 36.0);
        let busy = ui.st.wow.claude_streaming;
        let (label, act) = if busy { (tr("Stop"), WowAct::ClaudeStop) } else { (tr("Send"), WowAct::ClaudeSend) };
        let wide = ui.p.measure(label, 13.0, 600).ceil() + 30.0;
        ui.button(r.cut_right(wide), None, label, if busy { Kind::Normal } else { Kind::Primary }, Act::Wow(act));
        r.cut_right(8.0);
        ui.field(r, Field::ClaudePrompt, tr("Ask Claude Code…"), Some(g::CODE), 12.5);
    });
}

// ------------------------------------------------------------------ games

fn champion(ui: &mut Ui, url: &str, r: Rect) {
    if !pic(ui, url, r, r.h * 0.27) {
        tile(ui, Mark::Sword, r, rgb(0xc89b3c));
    }
}
fn game(ui: &mut Ui, x: Option<&wowisland_wow::games::Game>, r: Rect) {
    if !x.and_then(|x| x.icon.as_ref()).is_some_and(|i| pic(ui, i, r, r.h * 0.23)) {
        tile(ui, Mark::Pad, r, rgb(0x8b5cf6));
    }
}
/// A short word on a tinted ground. Returns its width.
fn chip(ui: &Ui, x: f32, cy: f32, s: &str, col: Color) -> f32 {
    let w = ui.p.measure(s, 11.5, 600).ceil() + 16.0;
    let r = rect(x, cy - 10.0, w, 20.0);
    ui.p.fill(r, 10.0, col.alpha(0.18));
    ui.center(s, r, 11.5, 600, ink(ui, col));
    w
}

fn games_tab<'a>(st: &'a State, sh: &Shared, f: &mut Face<'a>) {
    if let Some(x) = &st.wow.lol {
        return coach(x, sh, f);
    }
    let gs = &st.wow.games;
    if let Some(x) = &gs.running {
        let sub = format!("{} {}", tr("Playing for"), since(st, x.since));
        f.body.row(&x.name, sub, None, |ui, r| game(ui, ui.st.wow.games.running.as_ref(), r), |ui, q| {
            if ui.st.wow.game_locked {
                ui.p.icon(g::LOCK, q.cut_right(28.0), 14.0, ui.c.dim);
            }
        });
        if st.wow.game_locked {
            f.body.add(26.0, |ui, r| ui.center(tr("The island stays closed while you play"), r, 12.0, 400, ui.c.faint));
        }
    }
    match &gs.last {
        Some(x) if gs.running.is_none() => {
            let when = format!("{} · {}", tr("Last played"), ago(st, x.last / 1000));
            f.body.row(&x.name, when, None, |ui, r| game(ui, ui.st.wow.games.last.as_ref(), r), |ui, q| {
                small(ui, q, Some(g::PLAY), tr("Launch"), Kind::Primary, Act::Wow(WowAct::GameLaunch(x.key.clone())));
            });
        }
        None if gs.running.is_none() => f.body.add(150.0, |ui, r| ui.empty(r, g::APPS, tr("No game yet"), tr("Start one: it is recognised by itself"))),
        _ => {}
    }
}

fn coach<'a>(x: &'a Coach, sh: &Shared, f: &mut Face<'a>) {
    let draft = x.draft.as_ref();
    f.top.add(72.0 + 8.0, move |ui, r| {
        let c = ui.c;
        let r = rect(r.x, r.y, r.w, 72.0);
        ui.p.fill_gradient(r, 18.0, &[(0.0, rgb(0xc89b3c).alpha(0.24)), (1.0, rgb(0xc89b3c).alpha(0.06))], true);
        let mut q = r.inset(12.0, 0.0);
        champion(ui, &x.champ_icon, q.cut_left(48.0).center(48.0, 48.0));
        q.cut_left(12.0);
        if let Some(o) = &x.opp {
            champion(ui, x.opp_icon.as_deref().unwrap_or(""), q.cut_right(36.0).center(36.0, 36.0));
            q.cut_right(8.0);
            let w = ui.p.measure(o, 12.5, 600).ceil().min(110.0);
            ui.right(&format!("vs {o}"), q.cut_right(w + 22.0), 12.5, 600, c.dim);
            q.cut_right(8.0);
        }
        ui.text(&x.champ, rect(q.x, r.y + 13.0, q.w, 22.0), 16.0, 700, c.text);
        let mut at = q.x;
        let wr = x.wr.map(|w| (format!("{w} %"), rgb(if w >= 50 { GREEN } else { RED })));
        for (s, col) in [Some((x.role.clone(), c.dim)), wr, x.style.clone().map(|s| (s, rgb(ORANGE))), x.skill_max.clone().map(|s| (s, rgb(BLUE)))].into_iter().flatten() {
            if s.is_empty() || at + ui.p.measure(&s, 11.5, 600) + 16.0 > q.right() + 2.0 {
                continue;
            }
            at += chip(ui, at, r.y + 48.0, &s, col.alpha(1.0)) + 5.0;
        }
    });
    if let Some(d) = draft {
        let turn = match d.turn.as_str() {
            "pick_turn" => tr("Your turn to pick"),
            "ban_turn" => tr("Your turn to ban"),
            "locked" => tr("Locked in"),
            _ => tr("Champion select"),
        };
        let runes = d.runes.as_ref().map(|r| format!("{} · {} / {}", r.keystone, r.primary, r.secondary)).unwrap_or_default();
        let left = d.time_left;
        let done = d.runes.as_ref().is_some_and(|r| r.applied);
        f.body.row(
            if left > 0 { format!("{turn} · {left} s") } else { turn.to_string() },
            runes,
            None,
            |ui, r| tile(ui, Mark::G(g::BOLT), r, rgb(0xc89b3c)),
            move |ui, q| {
                if done {
                    small(ui, q, Some(g::CHECK), tr("Runes applied"), Kind::Normal, Act::Wow(WowAct::LolApplyRunes));
                } else {
                    small(ui, q, None, tr("Apply runes"), Kind::Primary, Act::Wow(WowAct::LolApplyRunes));
                }
            },
        );
        if !d.picks.is_empty() {
            f.body.title(tr("Good picks"), None);
        }
        for p in d.picks.iter().take(4) {
            f.body.row(&p.name, p.reasons.join(" · "), None, |ui, r| champion(ui, &p.icon, r), |ui, q| {
                ui.right(&format!("{} %", p.wr), q.cut_right(52.0), 14.0, 600, ink(ui, rgb(if p.wr >= 50 { GREEN } else { ORANGE })));
                q.cut_right(8.0);
            });
        }
        for n in &d.comp_notes {
            let h = text_height(sh, n, 12.5, INNER - 12.0) + 6.0;
            f.body.add(h, |ui, r| wrapped(ui, n, r.inset(6.0, 2.0), 12.5, 400, ui.c.dim));
        }
    }
    if let Some(n) = &x.next {
        let left = x.missing.unwrap_or(0).max(0);
        let sub = x.buyable_comp.as_ref().map(|b| format!("{} {b}", tr("Meanwhile:"))).or(n.reason.clone()).unwrap_or_else(|| tr("Next item").into());
        f.body.row(&n.name, sub, None, |ui, r| item(ui, &n.icon, r), move |ui, q| {
            let (s, col) = if left == 0 { (tr("Buy it").to_string(), rgb(GREEN)) } else { (format!("{left} {}", tr("gold")), rgb(ORANGE)) };
            let w = ui.p.measure(&s, 13.5, 600).ceil() + 2.0;
            ui.right(&s, q.cut_right(w), 13.5, 600, ink(ui, col));
            q.cut_right(10.0);
        });
    }
    if !x.build.is_empty() {
        f.body.add(62.0 + GAP, |ui, r| {
            let c = ui.c;
            let r = rect(r.x, r.y, r.w, 62.0);
            ui.p.fill(r, 16.0, c.card);
            for (it, q) in x.build.iter().take(7).zip(r.inset(10.0, 0.0).columns(x.build.len().clamp(6, 7), 6.0)) {
                let i = q.center(42.0, 42.0);
                item(ui, &it.icon, i);
                if it.owned {
                    ui.p.stroke(i, 10.0, 2.0, rgb(GREEN));
                    let b = rect(i.right() - 11.0, i.bottom() - 11.0, 16.0, 16.0);
                    ui.p.circle(b.cx(), b.cy(), 8.0, rgb(GREEN));
                    ui.p.icon(g::CHECK, b, 9.0, Color::WHITE);
                }
                let tip = it.reason.as_ref().map_or(it.name.clone(), |w| format!("{} · {w}", it.name));
                let s = ui.spot(i, &it.name, 10.0, Act::None);
                s.tip = Some(tip);
            }
        });
    }
    if !x.objectives.is_empty() {
        f.body.add(34.0 + GAP, |ui, r| {
            let c = ui.c;
            for (o, r) in x.objectives.iter().take(4).zip(rect(r.x, r.y, r.w, 34.0).columns(x.objectives.len().min(4), GAP)) {
                ui.p.fill(r, 12.0, if o.up { rgb(GREEN).alpha(0.16) } else { c.card });
                let q = r.inset(11.0, 0.0);
                let t = if o.up { tr("Up").to_string() } else { countdown(o.secs as i64) };
                ui.right(&t, q, 12.5, 600, if o.up { ink(ui, rgb(GREEN)) } else { c.text });
                let w = ui.p.measure(&t, 12.5, 600) + 6.0;
                ui.text(&o.name, rect(q.x, q.y, q.w - w, q.h), 12.0, 400, c.dim);
            }
        });
    }
    if let (Some(ad), Some(ap)) = (x.enemy_ad_pct, x.enemy_ap_pct) {
        f.body.add(30.0 + GAP, move |ui, r| {
            let c = ui.c;
            let mut q = rect(r.x + 4.0, r.y, r.w - 8.0, 30.0);
            ui.text(&format!("AD {ad} %"), q.cut_left(64.0), 12.0, 600, ink(ui, rgb(ORANGE)));
            ui.right(&format!("AP {ap} %"), q.cut_right(64.0), 12.0, 600, ink(ui, rgb(BLUE)));
            let bar = q.center(q.w, 6.0);
            ui.p.fill(bar, 3.0, if ap > 0 { rgb(BLUE) } else { c.track });
            if ad > 0 {
                ui.p.fill(rect(bar.x, bar.y, bar.w * (ad as f32 / (ad + ap).max(1) as f32), 6.0), 3.0, rgb(ORANGE));
            }
        });
    }
    if !x.tips.is_empty() {
        f.body.title(tr("What to do now"), None);
    }
    for t in x.tips.iter().take(6) {
        let h = (text_height(sh, &t.text, 13.0, INNER - 52.0) + 18.0).max(38.0);
        f.body.add(h + GAP, move |ui, r| {
            let r = rect(r.x, r.y, r.w, h);
            let (gl, col) = match t.kind {
                "danger" => (g::SHIELD, RED),
                "item" => (g::STASH, ORANGE),
                "obj" => (g::PLACE, 0x8b5cf6),
                "lane" => (g::BOLT, GREEN),
                _ => (g::INFO, BLUE),
            };
            ui.p.fill(r, 14.0, if t.kind == "danger" { rgb(RED).alpha(0.14) } else { ui.c.card });
            ui.p.icon(gl, rect(r.x + 8.0, r.y, 28.0, r.h), 15.0, ink(ui, rgb(col)));
            let th = h - 18.0;
            let th = text_height(ui.p.shared(), &t.text, 13.0, r.w - 52.0).min(th);
            wrapped(ui, &t.text, rect(r.x + 42.0, r.cy() - th / 2.0, r.w - 52.0, th + 1.0), 13.0, 400, ui.c.text);
        });
    }
    if x.loading && x.build.is_empty() && x.tips.is_empty() {
        f.body.add(60.0, |ui, r| ui.center(tr("Loading the numbers of this match…"), r, 12.5, 400, ui.c.dim));
    }
}
fn item(ui: &mut Ui, url: &str, r: Rect) {
    if !pic(ui, url, r, r.h * 0.24) {
        ui.p.fill(r, r.h * 0.24, ui.c.track);
    }
}

// ------------------------------------------------------------------ devices

fn phone<'a>(s: &mut Stack<'a>, st: &'a State, act: Option<Act>) {
    let ip = &st.wow.iphone;
    let via = match ip.via.as_str() {
        "bluetooth+usb" => "Bluetooth · USB",
        "bluetooth" => "Bluetooth",
        "wifi" => "Wi-Fi",
        _ => "USB",
    };
    let sub = match &ip.error {
        Some(e) => e.clone(),
        None if !ip.connected => tr("Not connected").into(),
        None if ip.full => format!("{via} · {}", tr("Fully charged")),
        None if ip.charging => format!("{via} · {}", tr("Charging")),
        None => via.into(),
    };
    s.row(
        if ip.name.is_empty() { "iPhone" } else { &ip.name },
        sub,
        act,
        |ui, r| {
            let ip = &ui.st.wow.iphone;
            let col = if ip.connected { charge_color(ip.battery, ip.charging) } else { ui.c.dim };
            glyphs::devices(ui.p, r, 24.0, col, ip.battery, ip.charging);
        },
        |ui, q| {
            let ip = &ui.st.wow.iphone;
            if let Some(b) = ip.battery.filter(|_| ip.connected) {
                battery(ui, q.cut_right(32.0).center(30.0, 14.0), b, charge_color(Some(b), ip.charging));
                q.cut_right(6.0);
                ui.right(&format!("{b} %"), q.cut_right(46.0), 14.0, 600, ui.c.text);
                q.cut_right(8.0);
            }
        },
    );
}

fn devices_tab<'a>(st: &'a State, f: &mut Face<'a>) {
    let w = &st.wow;
    phone(&mut f.top, st, None);
    f.top.add(34.0 + 8.0, |ui, r| {
        let broken = ui.st.wow.iphone.error_kind.as_deref() == Some("service");
        let mut all = vec![(g::LINK, tr("Phone Link"), Act::Wow(WowAct::IphoneOpenPhoneLink)), (g::SETTINGS, tr("Set up"), Act::Open(What::Settings(Page::Phone)))];
        if broken {
            all.push((g::RESTART, tr("Repair"), Act::Wow(WowAct::IphoneRepair)));
        }
        let cells = pair(ui, rect(r.x, r.y, r.w, 34.0), all.len());
        for ((gl, label, act), r) in all.into_iter().zip(cells) {
            ui.button(r, Some(gl), label, Kind::Normal, act);
        }
    });
    let near: Vec<_> = st.net.devices.iter().filter(|d| d.connected).collect();
    if !near.is_empty() {
        f.body.title("Bluetooth", None);
    }
    for d in near.into_iter().take(5) {
        f.body.row(&d.name, tr("Connected"), None, |ui, r| tile(ui, Mark::G(g::BLUETOOTH), r, rgb(BLUE)), |ui, q| {
            if let Some(b) = d.battery {
                battery(ui, q.cut_right(32.0).center(30.0, 14.0), b as u8, charge_color(Some(b as u8), false));
                q.cut_right(6.0);
                ui.right(&format!("{b} %"), q.cut_right(46.0), 14.0, 600, ui.c.text);
                q.cut_right(8.0);
            }
        });
    }
    let mv = &w.mullvad;
    if !mv.get("installed").and_then(|v| v.as_bool()).unwrap_or(false) {
        return;
    }
    f.body.title("Mullvad VPN", None);
    let on = str_of(mv, "state") == "connected";
    let place = ["city", "country"].map(|k| str_of(mv, k)).into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
    let ip = str_of(mv, "ip");
    let sub = [place.as_str(), ip].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
    f.body.row(
        if on { tr("Protected") } else { tr("Not protected") },
        sub,
        None,
        move |ui, r| tile(ui, Mark::Shield, r, rgb(if on { GREEN } else { 0x8e8e93 })),
        move |ui, q| small(ui, q, None, if on { tr("Disconnect") } else { tr("Connect") }, if on { Kind::Normal } else { Kind::Primary }, Act::Wow(WowAct::MullvadToggle)),
    );
    if w.mullvad_relays.is_empty() {
        return;
    }
    let q = st.draft(Field::MullvadFilter).trim().to_lowercase();
    let here = str_of(mv, "country");
    let found: Vec<_> = w.mullvad_relays.iter().filter(|r| q.is_empty() || str_of(r, "name").to_lowercase().contains(&q) || str_of(r, "code").to_lowercase().contains(&q)).take(60).collect();
    // Two countries next to each other: the list is long.
    for two in found.chunks(2) {
        let two = two.to_vec();
        f.body.add(36.0 + GAP, move |ui, r| {
            let c = ui.c;
            for (k, r) in two.iter().zip(rect(r.x, r.y, r.w, 36.0).columns(2, GAP)) {
                let (name, code) = (str_of(k, "name"), str_of(k, "code"));
                let sel = on && name == here;
                ui.p.fill(r, 12.0, if sel { rgb(GREEN).alpha(0.16) } else { c.card });
                let mut q = r.inset(12.0, 0.0);
                ui.right(&code.to_uppercase(), q.cut_right(28.0), 11.5, 600, if sel { ink(ui, rgb(GREEN)) } else { c.faint });
                ui.text(name, q, 13.0, 600, c.text);
                ui.spot(r, name, 12.0, Act::Wow(WowAct::MullvadSetLocation(code.into(), None))).role = Role::Radio(sel);
            }
        });
    }
    f.foot.add(44.0, |ui, r| ui.field(rect(r.x, r.y + 8.0, r.w, 36.0), Field::MullvadFilter, tr("Filter countries…"), Some(g::SEARCH), 12.5));
}

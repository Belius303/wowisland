//! The Dynamic Island at the top of the screen. It has three faces:
//! - the pill, which shows one of the things that are going on (`Pill`);
//! - a card, when something happens: a notification, a login code, a finished download (`draw_card`);
//! - the open island with its tabs (`island_tabs`).
//!
//! What a face measures and what it draws come from the same description, so they cannot disagree.

pub(super) use super::playing::*;
use super::{glyphs, island_tabs};
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::{Align, TextStyle};
use smooth_core::color::{rgb, Color};
use smooth_core::date::{countdown, minutes};
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};

pub(super) const GREEN: u32 = 0x30d158;
pub(super) const RED: u32 = 0xff453a;
pub(super) const ORANGE: u32 = 0xff9f0a;
pub(super) const BLUE: u32 = 0x0a84ff;
pub(super) const BLURPLE: u32 = 0x5865f2;
pub(super) const CLAUDE: u32 = 0xd97757;
pub(super) const GEMINI: u32 = 0x4285f4;
pub(super) const GMAIL: u32 = 0xea4335;

/// Height of the pill with something in it, and without.
pub const PILL: f32 = 34.0;
const IDLE: f32 = 30.0;
/// Where the pill's text begins to be cut.
const PILL_MAX: f32 = 440.0;
/// Room for the arrows at both ends.
const ARROW: f32 = 22.0;

/// What the island shows now, by name: another one takes its place with a cross-fade.
pub fn saying(st: &State) -> String {
    if let Some((s, _)) = &st.wow.secret {
        return format!("secret{}{}", s.code.as_deref().unwrap_or_default(), s.link.as_deref().unwrap_or_default());
    }
    if let Some(t) = st.wow.telling() {
        return format!("say{}", t.seq);
    }
    match st.active_compact() {
        Some(a) => told(st, a),
        None => "idle".into(),
    }
}
/// The same for the bubble next to it.
pub fn whispering(st: &State) -> String {
    st.second_compact().map_or(String::new(), |a| told(st, a))
}
fn told(st: &State, a: CompactActivity) -> String {
    if a.media() {
        // It stays the same when the first and the second change places in what is told, not in what is shown.
        return format!("song{}", playing(st, a).map_or("", |s| s.title));
    }
    format!("{a:?}")
}
/// What plays, of the two that the closed island can tell about.
fn playing(st: &State, a: CompactActivity) -> Option<Song<'_>> {
    song_of(st, *st.media.order.get(usize::from(a == CompactActivity::Media2))?)
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx) -> (f32, f32) {
    if st.wow.top_expanded {
        return island_tabs::size(st, sh, ctx);
    }
    if let Some(s) = card_size(st, sh) {
        return s;
    }
    match st.active_compact().and_then(|a| pill(st, a)) {
        Some(p) => (p.width(sh, arrows(st)).min(ctx.w - 120.0), PILL),
        None => (idle_width(st, sh), IDLE),
    }
}

pub fn draw(ui: &mut Ui) {
    if ui.st.wow.top_expanded {
        island_tabs::draw(ui)
    } else if ui.st.wow.secret.is_some() {
        draw_secret(ui)
    } else if ui.st.wow.telling().is_some() {
        draw_card(ui)
    } else if let Some(p) = ui.st.active_compact().and_then(|a| pill(ui.st, a)) {
        draw_pill(ui, p)
    } else {
        draw_idle(ui)
    }
}

pub fn body(ui: &mut Ui) {
    island_tabs::body(ui)
}

// ------------------------------------------------------------------ marks

/// A small picture that stands for something.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Mark {
    G(char),
    Music,
    Download,
    Discord,
    Pad,
    Sword,
    Shield,
}
/// `back` is what the mark lies on: some have holes in them.
pub(super) fn mark(ui: &Ui, m: Mark, r: Rect, size: f32, col: Color, back: Color) {
    match m {
        Mark::G(gl) => ui.p.icon(gl, r, size * 0.92, col),
        Mark::Music => glyphs::music(ui.p, r, size, col),
        Mark::Download => glyphs::download(ui.p, r, size, col),
        Mark::Discord => glyphs::discord(ui.p, r, size, col, back),
        Mark::Pad => glyphs::gamepad(ui.p, r, size, col, back),
        Mark::Sword => glyphs::lol_sword(ui.p, r, size, col),
        Mark::Shield => glyphs::shield(ui.p, r, size, col),
    }
}
/// The mark in white on a tile of its colour, like the icon of an app.
pub(super) fn tile(ui: &Ui, m: Mark, r: Rect, col: Color) {
    ui.p.fill(r, r.h * 0.27, col);
    mark(ui, m, r, r.h * 0.56, Color::WHITE, col);
}
/// A picture from the web, a data address or a file, under the key it is loaded by.
pub(super) fn pic_key(s: &str) -> String {
    if s.starts_with("http") {
        format!("url:{s}")
    } else {
        s.to_string()
    }
}
/// A picture cut to shape, or a mark until it is there. Returns whether it was.
pub(super) fn pic(ui: &Ui, key: &str, r: Rect, radius: f32) -> bool {
    match (!key.is_empty()).then(|| ui.st.icon(&pic_key(key))).flatten() {
        Some(b) => {
            ui.p.image(&b, r, radius, 1.0);
            true
        }
        None => false,
    }
}
pub(super) fn avatar(ui: &Ui, r: Rect, name: &str, url: &str, ring: Option<Color>) {
    let mut inner = r;
    if let Some(col) = ring {
        ui.p.stroke(r, r.h / 2.0, 2.0, col);
        inner = r.inset(3.0, 3.0);
    }
    if !pic(ui, url, inner, inner.w / 2.0) {
        let hue = name.bytes().fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
        let pal = [0x5865f2, 0x3b82f6, 0x8b5cf6, 0xdb2777, 0x0f9f6e, 0xd97706];
        ui.p.circle(inner.cx(), inner.cy(), inner.w / 2.0, rgb(pal[hue as usize % pal.len()]));
        ui.center(&name.chars().next().unwrap_or('?').to_uppercase().to_string(), inner, inner.h * 0.46, 600, Color::WHITE);
    }
}
/// A battery lying on its side.
pub(super) fn battery(ui: &Ui, r: Rect, level: u8, col: Color) {
    let b = rect(r.x, r.y, r.w - 3.5, r.h);
    ui.p.stroke(b, r.h * 0.32, 1.4, ui.c.faint);
    ui.p.fill(rect(b.right() + 1.5, r.cy() - r.h * 0.17, 2.0, r.h * 0.34), 1.0, ui.c.faint);
    let i = b.inset(2.6, 2.6);
    ui.p.fill(rect(i.x, i.y, (i.w * level.min(100) as f32 / 100.0).max(i.h * 0.5), i.h), r.h * 0.18, col);
}
/// Five bars that move with the music.
pub(super) fn wave(ui: &mut Ui, r: Rect, playing: bool, col: Color) {
    if playing {
        ui.out.wave = Some((r, col));
    } else {
        let gap = r.w / 5.0;
        for i in 0..5 {
            ui.p.fill(rect(r.x + gap * i as f32 + gap * 0.2, r.cy() - 1.5, gap * 0.6, 3.0), 1.5, ui.c.faint);
        }
    }
}
/// A colour to write in: light enough on dark glass, dark enough on light.
pub(super) fn ink(ui: &Ui, col: Color) -> Color {
    let mut col = col;
    if ui.c.dark {
        return smooth_core::color::readable(col);
    }
    for _ in 0..20 {
        if col.contrast(Color::WHITE) >= 4.5 {
            break;
        }
        col = col.mix(Color::BLACK, 0.06);
    }
    col
}
pub(super) fn charge_color(level: Option<u8>, charging: bool) -> Color {
    rgb(if !charging && level.unwrap_or(100) <= 20 { RED } else { GREEN })
}

// ------------------------------------------------------------------ the pill

enum Lead<'a> {
    Cover(Song<'a>),
    Face(&'a str, &'a str),
    Tile(Mark, u32),
    Pic(String, Mark, u32),
    Ring(f32),
    Phone(u8, bool),
}
enum Trail {
    None,
    Wave(bool, Option<Color>),
    /// It is a broadcast.
    Live(bool),
    Text(String, Option<u32>),
    Glyph(char),
    /// How much of it is done.
    Ring(f32, u32),
    Battery(u8, bool),
}
struct Pill<'a> {
    lead: Lead<'a>,
    text: String,
    weight: u16,
    trail: Trail,
    /// So wide at least, so that it does not jump about with every word.
    min: f32,
}

/// The widest digits, so that nothing moves while they count.
fn still(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect()
}

const TEXT: f32 = 13.0;
const GAP: f32 = 10.0;
const LEAD: f32 = 23.0;
/// Between the round end and what stands there.
const END: f32 = 6.0;

impl Pill<'_> {
    fn trail_width(&self, sh: &Shared) -> f32 {
        match &self.trail {
            Trail::None => 0.0,
            Trail::Wave(..) => 26.0,
            Trail::Live(_) => badge_width(sh),
            Trail::Text(t, _) => sh.measure(&still(t), TEXT, 600, None).0.ceil() + 1.0,
            Trail::Glyph(_) => 14.0,
            Trail::Ring(..) => 20.0,
            Trail::Battery(..) => 28.0,
        }
    }
    fn ends(arrows: bool) -> f32 {
        if arrows {
            ARROW
        } else {
            END
        }
    }
    fn width(&self, sh: &Shared, arrows: bool) -> f32 {
        let trail = match self.trail_width(sh) {
            0.0 => 0.0,
            w => w + GAP,
        };
        // Text at the very end needs more room to the round edge than a picture does.
        let end = Self::ends(arrows) * 2.0 + if arrows { 0.0 } else { 6.0 };
        let text = sh.measure(&self.text, TEXT, self.weight, None).0.ceil() + 1.0;
        (end + LEAD + GAP + text + trail).clamp(self.min, PILL_MAX)
    }
}

fn arrows(st: &State) -> bool {
    st.compact_activities().len() > 1 && !st.wow.game_locked
}

/// How long ago, in minutes and hours.
pub(super) fn since(st: &State, ms: i64) -> String {
    let m = ((super::bar::utc(st) - ms / 1000) / 60).max(0);
    if m < 60 {
        format!("{m} min")
    } else {
        format!("{} h {:02}", m / 60, m % 60)
    }
}

fn pill(st: &State, a: CompactActivity) -> Option<Pill<'_>> {
    let w = &st.wow;
    let some = |lead, text: String, trail| Some(Pill { lead, text, weight: 600, trail, min: 0.0 });
    match a {
        CompactActivity::Media | CompactActivity::Media2 | CompactActivity::MediaPaused => {
            let s = playing(st, a)?;
            let line = w.lyric_line.as_deref().map(str::trim).filter(|l| a != CompactActivity::Media2 && st.cfg.top_island.lyrics_compact && s.playing && !l.is_empty());
            let min = if line.is_some() { 268.0 } else { 0.0 };
            let text = match line {
                Some(l) => l.to_string(),
                None => s.line(),
            };
            let trail = if s.live() { Trail::Live(s.playing) } else { Trail::Wave(s.playing, s.tint) };
            Some(Pill { lead: Lead::Cover(s), text, weight: 600, trail, min })
        }
        CompactActivity::Discord => {
            let d = &w.discord;
            let speaker = d.members.iter().find(|m| m.speaking && m.id != d.me).or(d.members.iter().find(|m| m.speaking));
            let room = d.channel.as_ref().map_or("Discord", |c| if c.name.is_empty() { "Discord" } else { &c.name });
            let trail = if d.deaf {
                Trail::Glyph(g::HEADPHONES)
            } else if d.mute {
                Trail::Glyph(g::MIC)
            } else {
                Trail::Text(d.members.len().to_string(), None)
            };
            match speaker {
                Some(m) => some(Lead::Face(&m.name, &m.avatar), m.name.clone(), trail),
                None => some(Lead::Tile(Mark::Discord, BLURPLE), room.into(), trail),
            }
        }
        CompactActivity::Game => {
            if let Some(c) = &w.lol {
                let lead = Lead::Pic(c.champ_icon.clone(), Mark::Sword, 0xc89b3c);
                return match (&c.next, &c.opp) {
                    (Some(n), _) if c.phase != "champ_select" => {
                        let left = c.missing.unwrap_or(0).max(0);
                        some(lead, n.name.clone(), Trail::Text(if left == 0 { tr("Buy it").into() } else { format!("{left} {}", tr("gold")) }, Some(if left == 0 { GREEN } else { ORANGE })))
                    }
                    (_, Some(o)) => some(lead, format!("{} vs {o}", c.champ), Trail::Text(c.role.clone(), None)),
                    _ => some(lead, c.champ.clone(), Trail::Text(c.role.clone(), None)),
                };
            }
            let game = w.games.running.as_ref()?;
            let trail = if w.game_locked { Trail::Glyph(g::LOCK) } else { Trail::Text(since(st, game.since), None) };
            some(Lead::Pic(game.icon.clone().unwrap_or_default(), Mark::Pad, 0x8b5cf6), game.name.clone(), trail)
        }
        CompactActivity::Download => {
            if let Some(j) = w.grab_jobs.iter().find(|j| matches!(j.status.as_str(), "running" | "post" | "queued")) {
                let name = if j.title.is_empty() { &j.label } else { &j.title };
                let trail = match j.pct {
                    Some(p) => Trail::Ring(p as f32, BLUE),
                    None => Trail::None,
                };
                return some(Lead::Tile(Mark::Download, BLUE), name.clone(), trail);
            }
            if let Some(d) = w.downloads.first() {
                return some(Lead::Tile(Mark::Download, BLUE), d.name.clone(), Trail::Text(bytes(d.size), None));
            }
            some(Lead::Tile(Mark::G(g::CAST), 0x14b8a6), w.localsend_status.clone()?, Trail::None)
        }
        CompactActivity::Phone => {
            let ip = &w.iphone;
            let level = ip.battery.unwrap_or(0);
            let name = if ip.name.is_empty() { "iPhone".into() } else { ip.name.clone() };
            some(Lead::Phone(level, ip.charging), format!("{name}  {level} %"), Trail::Battery(level, ip.charging))
        }
        CompactActivity::Timer => {
            let t = st.timer.as_ref()?;
            let left = t.left().as_secs_f32();
            // Digits of the same width keep the pill still while it counts.
            let what = if t.paused.is_some() { tr("Paused") } else if t.focus { tr("Focus") } else { tr("Timer") };
            Some(Pill { lead: Lead::Ring(left / t.total.max(1) as f32), text: what.into(), weight: 600, trail: Trail::Text(countdown(left.ceil() as i64), None), min: 0.0 })
        }
    }
}

fn draw_pill(ui: &mut Ui, p: Pill) {
    let (st, c) = (ui.st, ui.c);
    let a = ui.p.area();
    let mut q = a;
    let turn = arrows(st);
    let ends = Pill::ends(turn);
    let (left, right) = (q.cut_left(ends), q.cut_right(ends));
    if turn {
        for (r, back) in [(left, true), (right, false)] {
            let at = r.offset(if back { 2.5 } else { -2.5 }, 0.0);
            glyphs::chevron(ui.p, at, 9.0, back, c.faint);
            ui.spot(r, if back { tr("Previous") } else { tr("Next") }, a.h / 2.0, Act::Wow(WowAct::CompactCycle(if back { -1 } else { 1 }))).glow = None;
        }
    }
    ui.spot(if turn { q } else { a }, tr("Dynamic Island"), a.h / 2.0, Act::Wow(WowAct::TopExpand(true))).glow = None;

    let lead = q.cut_left(LEAD).center(LEAD, LEAD);
    q.cut_left(GAP);
    let accent = st.top_album_accent().unwrap_or(c.accent);
    match &p.lead {
        Lead::Cover(s) => cover(ui, s, lead, if s.live() { LEAD / 2.0 } else { 6.5 }),
        Lead::Face(name, url) => avatar(ui, lead, name, url, Some(rgb(GREEN))),
        Lead::Tile(m, col) => tile(ui, *m, lead, rgb(*col)),
        Lead::Pic(key, m, col) => {
            if !pic(ui, key, lead, 7.0) {
                tile(ui, *m, lead, rgb(*col));
            }
        }
        Lead::Ring(v) => ui.p.ring(lead.cx(), lead.cy(), 9.0, 3.0, *v, c.accent, c.track),
        Lead::Phone(level, charging) => glyphs::devices(ui.p, lead, 20.0, charge_color(Some(*level), *charging), Some(*level), *charging),
    }
    let w = p.trail_width(ui.p.shared());
    if w > 0.0 {
        let mut t = q.cut_right(w + if turn { 0.0 } else { 6.0 });
        t.w = w;
        q.cut_right(GAP);
        match &p.trail {
            Trail::None => {}
            Trail::Wave(on, tint) => wave(ui, t.center(24.0, 16.0), *on, tint.unwrap_or(accent)),
            Trail::Live(on) => badge(ui, t, *on),
            Trail::Text(s, col) => ui.right(s, rect(t.x - 4.0, t.y, t.w + 4.0, t.h), TEXT, 600, col.map_or(c.dim, |col| ink(ui, rgb(col)))),
            Trail::Glyph(gl) => ui.p.icon(*gl, t, 13.0, ink(ui, rgb(RED))),
            Trail::Ring(v, col) => ui.p.ring(t.cx(), t.cy(), 8.0, 2.8, v.clamp(0.02, 1.0), rgb(*col), c.track),
            Trail::Battery(level, charging) => battery(ui, t.center(26.0, 12.0), *level, charge_color(Some(*level), *charging)),
        }
    } else if !turn {
        q.cut_right(6.0);
    }
    let need = ui.p.measure(&p.text, TEXT, p.weight);
    let style = TextStyle { size: TEXT, weight: p.weight, align: if need > q.w { Align::Left } else { Align::Center }, color: c.text, wrap: false };
    if need > q.w + 0.5 && st.cfg.look.marquee {
        ui.out.marquee = Some((q, p.text.clone(), style));
    } else {
        ui.p.text(&p.text, rect(q.x, q.y, q.w + 1.0, q.h), style);
    }
}

// ------------------------------------------------------------------ the bubble

/// The second thing that goes on, in a round island of its own. A click changes the two.
pub fn draw_bubble(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let a = ui.p.area();
    let Some((what, p)) = st.second_compact().and_then(|a| Some((a, pill(st, a)?))) else { return };
    let name = match &p.lead {
        Lead::Cover(s) => format!("{} · {}", s.line(), s.place_and_kind(st)),
        _ => p.text.clone(),
    };
    let spot = ui.spot(a, &name, a.h / 2.0, Act::Wow(WowAct::CompactShow(what)));
    (spot.glow, spot.tip) = (None, Some(name.clone()));
    let r = a.center(24.0, 24.0);
    let around = |col: Color| ui.p.stroke(r.inset(-2.0, -2.0), 14.0, 1.8, col);
    match &p.lead {
        Lead::Cover(s) => {
            if s.playing {
                around(if s.live() { rgb(RED) } else { ink(ui, s.tint.unwrap_or(c.accent)) });
            }
            cover(ui, s, r, 12.0);
        }
        Lead::Face(name, url) => avatar(ui, r.inset(-1.5, -1.5), name, url, Some(rgb(GREEN))),
        Lead::Tile(m, col) => round_mark(ui, *m, r, *col),
        Lead::Pic(key, m, col) => {
            if !pic(ui, key, r, 12.0) {
                round_mark(ui, *m, r, *col);
            }
        }
        Lead::Ring(v) => ui.p.ring(r.cx(), r.cy(), 10.0, 3.0, *v, c.accent, c.track),
        Lead::Phone(level, charging) => {
            let col = charge_color(Some(*level), *charging);
            ui.p.ring(r.cx(), r.cy(), 11.5, 2.4, *level as f32 / 100.0, col, c.track);
            ui.center(&level.to_string(), r, if *level > 99 { 8.5 } else { 10.0 }, 700, c.text);
        }
    }
    if let Trail::Ring(v, col) = &p.trail {
        ui.p.ring(r.cx(), r.cy(), 14.0, 1.8, v.clamp(0.02, 1.0), rgb(*col).mix(Color::WHITE, 0.25), c.track);
    }
}
fn round_mark(ui: &Ui, m: Mark, r: Rect, col: u32) {
    ui.p.circle(r.cx(), r.cy(), r.w / 2.0, rgb(col));
    mark(ui, m, r, r.h * 0.56, Color::WHITE, rgb(col));
}

// ------------------------------------------------------------------ nothing going on

/// Pictures of whoever has written last, without repeating them.
fn waiting(st: &State) -> Vec<String> {
    let mut v: Vec<String> = vec![];
    for n in st.notes.iter().filter(|n| !n.aumid.is_empty()) {
        let k = st.note_icon(n);
        if !v.contains(&k) {
            v.push(k);
        }
        if v.len() == 3 {
            break;
        }
    }
    v
}
/// 18 wide, lying over each other by 6.
fn stack_width(n: usize) -> f32 {
    if n == 0 {
        0.0
    } else {
        18.0 + (n - 1) as f32 * 12.0
    }
}
fn count(n: usize) -> String {
    if n > 99 {
        "99+".into()
    } else {
        n.to_string()
    }
}
fn idle_width(st: &State, sh: &Shared) -> f32 {
    let time = sh.measure(&st.clock(minutes(st.now)), 13.0, 600, None).0.ceil();
    let n = st.unread();
    if n == 0 {
        return (time + 48.0).max(124.0);
    }
    14.0 + time + 14.0 + stack_width(waiting(st).len()) + 6.0 + sh.measure(&count(n), 12.0, 600, None).0.ceil() + 14.0
}
fn draw_idle(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let a = ui.p.area();
    ui.spot(a, tr("Dynamic Island"), a.h / 2.0, Act::Wow(WowAct::TopExpand(true))).glow = None;
    let time = st.clock(minutes(st.now));
    let n = st.unread();
    if n == 0 {
        return ui.center(&time, a, 13.0, 600, c.text);
    }
    let mut q = a.inset(14.0, 0.0);
    let num = count(n);
    let w = ui.p.measure(&num, 12.0, 600).ceil();
    ui.right(&num, q.cut_right(w + 1.0), 12.0, 600, c.dim);
    q.cut_right(5.0);
    let icons = waiting(st);
    let s = q.cut_right(stack_width(icons.len()));
    for (i, k) in icons.iter().enumerate().rev() {
        ui.picture(&IconRef::App(k.clone()), rect(s.x + i as f32 * 12.0, s.cy() - 9.0, 18.0, 18.0));
    }
    ui.text(&time, q, 13.0, 600, c.text);
}

// ------------------------------------------------------------------ something happened

const CARD_PAD: f32 = 15.0;
const ICON: f32 = 46.0;
const NOTE_W: f32 = 400.0;
/// A card with one line of text, two of them, or three.
const CARDS: [f32; 3] = [66.0, 74.0, 90.0];
/// Where the words of a card begin.
const WORDS: f32 = CARD_PAD + ICON + 13.0;

/// The parts of a card with an icon: who, what and the rest.
struct Words {
    who: String,
    /// Whether it came from the phone.
    phone: bool,
    title: String,
    body: String,
}
pub(super) fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}
fn words(k: &TopTransientKind) -> Option<Words> {
    match k {
        TopTransientKind::Notif { note, phone } => {
            // One that has only one text says who sent it in its title.
            let (title, body) = if note.title == note.app && !note.body.is_empty() { (&note.body, "") } else { (&note.title, note.body.as_str()) };
            Some(Words { who: note.app.clone(), phone: *phone, title: one_line(title), body: one_line(body) })
        }
        TopTransientKind::Mail { from, subject, snippet, .. } => {
            let body = if subject.is_empty() { one_line(snippet) } else if snippet.is_empty() { one_line(subject) } else { format!("{} — {}", one_line(subject), one_line(snippet)) };
            Some(Words { who: "Gmail".into(), phone: false, title: one_line(from), body })
        }
        _ => None,
    }
}
pub(super) fn lines(sh: &Shared, s: &str, size: f32, w: f32) -> f32 {
    if s.is_empty() {
        0.0
    } else {
        let one = sh.measure("Ag", size, 400, None).1;
        (sh.measure(s, size, 400, Some(w)).1 / one).round().clamp(1.0, 2.0)
    }
}

fn card_size(st: &State, sh: &Shared) -> Option<(f32, f32)> {
    if let Some((s, _)) = &st.wow.secret {
        return Some((if s.code.is_some() { 364.0 } else { 400.0 }, 86.0));
    }
    let t = st.wow.telling()?;
    if let Some(w) = words(&t.kind) {
        let n = lines(sh, &w.body, 13.0, NOTE_W - WORDS - 18.0);
        return Some((NOTE_W, CARDS[n as usize]));
    }
    let wide = |s: &str, size, weight| sh.measure(s, size, weight, None).0.ceil();
    Some(match &t.kind {
        TopTransientKind::Charge { name, .. } => (wide(name, 14.5, 650).max(wide(tr("Fully charged"), 12.5, 500)) + 192.0, 62.0),
        TopTransientKind::GrabOffer { host, music, .. } => {
            ((wide(host, 14.0, 600).max(wide(tr("Link copied"), 11.5, 600)) + CARD_PAD * 2.0 + 36.0 + 24.0 + offer_width(sh, *music)).max(320.0), 64.0)
        }
        TopTransientKind::DiscordPresence { name, joined, .. } => (END + LEAD + GAP + wide(&presence(name, *joined), TEXT, 600) + 17.0, PILL),
        TopTransientKind::Done { .. } => (400.0, 72.0),
        TopTransientKind::Toast { title, body, .. } if body.is_empty() => ((END + LEAD + GAP + wide(title, TEXT, 600) + 17.0).min(PILL_MAX), PILL),
        _ => (380.0, 64.0),
    })
}
fn presence(name: &str, joined: bool) -> String {
    format!("{name} {}", if joined { tr("joined") } else { tr("left") })
}
fn offer_width(sh: &Shared, music: bool) -> f32 {
    sh.measure(if music { "MP3" } else { tr("Download") }, 13.0, 600, None).0.ceil() + 30.0
}

/// Who it is from and since when, in the first line of a card.
fn head(ui: &Ui, r: Rect, who: &str, col: Color, more: &str, right: &str) {
    let w = ui.p.measure(right, 11.5, 400).ceil();
    ui.right(right, r, 11.5, 400, ui.c.faint);
    let room = r.w - w - 10.0;
    let who = who.to_uppercase();
    let name = ui.p.measure(&who, 11.0, 700).ceil().min(room);
    ui.text(&who, rect(r.x, r.y, name + 1.0, r.h), 11.0, 700, ink(ui, col));
    if !more.is_empty() && room - name > 40.0 {
        ui.text(more, rect(r.x + name + 1.0, r.y, room - name, r.h), 11.0, 600, ui.c.faint);
    }
}

fn draw_card(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = st.wow.telling() else { return };
    let a = ui.p.area();
    let s = ui.spot(a, tr("Dynamic Island"), 28.0_f32.min(a.h / 2.0), Act::Wow(WowAct::ClickTransient));
    s.glow = None;
    s.alt = Act::Wow(WowAct::DismissTransient);
    let more = st.wow.transients.len().saturating_sub(1);
    let accent = st.top_album_accent().unwrap_or(c.accent);

    if let Some(w) = words(&t.kind) {
        ui.out.spots[0].label = format!("{}: {}. {}", w.who, w.title, w.body);
        let icon = rect(CARD_PAD, a.cy() - ICON / 2.0, ICON, ICON);
        match &t.kind {
            TopTransientKind::Notif { note, .. } => ui.sender(note, icon),
            _ => tile(ui, Mark::G(g::MAIL), icon, rgb(GMAIL)),
        }
        let q = rect(WORDS, 0.0, a.w - WORDS - 18.0, a.h);
        let when = if more > 0 { format!("{}  +{more}", tr("now")) } else { tr("now").into() };
        // The words stand in the middle, however many there are.
        let y = if w.body.is_empty() { a.cy() - 18.5 } else { 11.0 };
        head(ui, rect(q.x, y, q.w, 15.0), &w.who, accent, if w.phone { " · IPHONE" } else { "" }, &when);
        ui.text(&w.title, rect(q.x, y + 16.0, q.w, 20.0), 14.5, 650, c.text);
        if !w.body.is_empty() {
            ui.p.text(&w.body, rect(q.x, y + 36.0, q.w, a.h - y - 36.0 - 8.0), TextStyle { size: 13.0, weight: 400, align: Align::Left, color: c.dim, wrap: true });
        }
        return;
    }
    match &t.kind {
        TopTransientKind::Charge { name, battery: level, charging, full } => {
            let col = charge_color(*level, *charging);
            let mut q = a.inset(22.0, 0.0);
            let low = !*charging && level.is_some_and(|l| l <= 20);
            if let Some(level) = *level {
                let b = q.cut_right(38.0).center(38.0, 18.0);
                battery(ui, b, level, col);
                if *charging {
                    ui.p.icon(g::BOLT, rect(b.x, b.y, b.w - 3.5, b.h), 12.0, Color::WHITE);
                }
                q.cut_right(12.0);
                let pct = format!("{level} %");
                ui.right(&pct, q.cut_right(ui.p.measure(&pct, 25.0, 600).ceil() + 1.0), 25.0, 600, ink(ui, col));
                q.cut_right(14.0);
            }
            let state = if *full {
                tr("Fully charged")
            } else if *charging {
                tr("Charging")
            } else if low {
                tr("Low battery")
            } else {
                tr("Connected")
            };
            ui.text(name, rect(q.x, q.cy() - 19.0, q.w, 20.0), 14.5, 650, c.text);
            ui.text(state, rect(q.x, q.cy() + 1.0, q.w, 17.0), 12.5, 500, ink(ui, col));
        }
        TopTransientKind::GrabOffer { host, music, .. } => {
            let mut q = a.inset(CARD_PAD, 0.0);
            tile(ui, if *music { Mark::Music } else { Mark::Download }, q.cut_left(36.0).center(36.0, 36.0), rgb(BLUE));
            q.cut_left(12.0);
            let w = offer_width(ui.p.shared(), *music);
            let b = q.cut_right(w).center(w, 32.0);
            ui.p.fill(b, 16.0, rgb(BLUE));
            ui.center(if *music { "MP3" } else { tr("Download") }, b, 13.0, 600, Color::WHITE);
            q.cut_right(12.0);
            ui.text(tr("Link copied"), rect(q.x, q.cy() - 18.0, q.w, 16.0), 11.5, 600, c.dim);
            ui.text(host, rect(q.x, q.cy() - 2.0, q.w, 20.0), 14.0, 600, c.text);
        }
        TopTransientKind::DiscordPresence { name, avatar: url, joined } => {
            let mut q = a;
            q.cut_left(END);
            avatar(ui, q.cut_left(LEAD).center(LEAD, LEAD), name, url, Some(if *joined { rgb(GREEN) } else { c.faint }));
            q.cut_left(GAP);
            ui.text(&presence(name, *joined), q, TEXT, 600, c.text);
        }
        TopTransientKind::Done { title, sub, path, thumb, music } => {
            let mut q = a.inset(CARD_PAD, 0.0);
            let seen = !thumb.is_empty() && st.icon(&pic_key(thumb)).is_some();
            let i = if seen { q.cut_left(if *music { 44.0 } else { 74.0 }) } else { q.cut_left(44.0) };
            let i = i.center(i.w, 44.0);
            if !pic(ui, thumb, i, 10.0) {
                tile(ui, if *music { Mark::Music } else { Mark::G(g::CHECK) }, i, rgb(GREEN));
            }
            q.cut_left(12.0);
            let b = q.cut_right(34.0).center(34.0, 34.0);
            ui.p.circle(b.cx(), b.cy(), 17.0, c.track);
            ui.icon_button(b, g::FOLDER, tr("Show in folder"), Act::Reveal(path.clone()));
            q.cut_right(12.0);
            head(ui, rect(q.x, q.cy() - 27.0, q.w, 15.0), tr("Downloaded"), rgb(GREEN), "", "");
            ui.text(title, rect(q.x, q.cy() - 11.0, q.w, 19.0), 13.5, 600, c.text);
            ui.text(sub, rect(q.x, q.cy() + 8.0, q.w, 16.0), 12.0, 400, c.dim);
        }
        TopTransientKind::Toast { title, body, glyph, bad } => {
            let col = if *bad { rgb(RED) } else { c.accent };
            if body.is_empty() {
                let mut q = a;
                q.cut_left(END);
                let i = q.cut_left(LEAD).center(LEAD, LEAD);
                ui.p.circle(i.cx(), i.cy(), LEAD / 2.0, col.alpha(0.22));
                ui.p.icon(*glyph, i, 12.0, ink(ui, col));
                q.cut_left(GAP);
                q.cut_right(14.0);
                return ui.text(title, q, TEXT, 600, c.text);
            }
            let mut q = a.inset(CARD_PAD, 0.0);
            tile(ui, Mark::G(*glyph), q.cut_left(36.0).center(36.0, 36.0), col);
            q.cut_left(12.0);
            ui.text(title, rect(q.x, q.cy() - 19.0, q.w, 20.0), 14.0, 600, c.text);
            ui.text(&one_line(body), rect(q.x, q.cy() + 1.0, q.w, 17.0), 12.5, 400, c.dim);
        }
        _ => {}
    }
}

/// A login code or link: one click takes it.
fn draw_secret(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some((s, _)) = &st.wow.secret else { return };
    let a = ui.p.area();
    let act = match (&s.code, &s.link) {
        (Some(code), _) => Act::Copy(code.clone()),
        (_, Some(l)) => Act::Url(l.clone()),
        _ => Act::Wow(WowAct::DismissSecret),
    };
    let sp = ui.spot(a, tr("Login code"), 28.0, act);
    sp.glow = None;
    sp.alt = Act::Wow(WowAct::DismissSecret);
    let mut q = a.inset(CARD_PAD + 3.0, 0.0);
    let col = rgb(if s.code.is_some() { GREEN } else { BLUE });
    let i = q.cut_left(42.0).center(42.0, 42.0);
    ui.p.fill(i, 12.0, c.card);
    if matches!(s.source, wowisland_wow::alerts::Source::Gmail) {
        ui.p.icon(g::MAIL, i, 20.0, rgb(GMAIL));
    } else {
        ui.p.icon(if s.code.is_some() { g::KEY } else { g::LINK }, i, 20.0, c.text);
    }
    q.cut_left(14.0);
    let done = s.code.is_some() && s.copied;
    let (glyph, label) = if s.code.is_none() {
        (g::GLOBE, tr("Open"))
    } else if done {
        (g::CHECK, tr("Copied"))
    } else {
        (g::COPY, tr("Copy"))
    };
    let w = ui.p.measure(label, 11.5, 600).ceil().max(34.0) + 4.0;
    let b = q.cut_right(w);
    let on = done || s.code.is_none();
    ui.p.circle(b.cx(), b.cy() - 8.5, 16.0, if on { col.alpha(0.24) } else { c.track });
    ui.p.icon(glyph, rect(b.cx() - 16.0, b.cy() - 24.5, 32.0, 32.0), 14.0, if on { ink(ui, col) } else { c.text });
    ui.center(label, rect(b.x - 6.0, b.cy() + 10.5, b.w + 12.0, 16.0), 11.5, 600, if on { ink(ui, col) } else { c.dim });
    q.cut_right(12.0);
    match &s.code {
        Some(code) => {
            ui.text(&format!("{} · {}", tr("Login code"), s.from), rect(q.x, a.cy() - 28.0, q.w, 17.0), 12.5, 400, c.dim);
            // The digits stand apart, as far as there is room for it.
            let n = code.chars().count().max(1) as f32;
            let (size, digits) = (31.0, code.chars());
            let step = ((q.w - 2.0) / n).min(ui.p.measure("0", size, 600) + 4.0);
            for (k, d) in digits.enumerate() {
                ui.center(&d.to_string(), rect(q.x + k as f32 * step - 3.0, a.cy() - 12.0, step + 4.0, 40.0), size.min(step * 1.6), 600, c.text);
            }
        }
        None => {
            ui.text(tr("Verification link"), rect(q.x, a.cy() - 27.0, q.w, 16.0), 12.0, 400, c.dim);
            ui.text(&s.from, rect(q.x, a.cy() - 11.0, q.w, 20.0), 14.5, 650, c.text);
            ui.text(&s.subject, rect(q.x, a.cy() + 9.0, q.w, 17.0), 12.5, 400, c.dim);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::top_island_should_hover_expand;
    use smooth_compose::Gfx;
    use smooth_core::config::Config;
    use smooth_platform as os;
    use std::time::{Duration, Instant};

    fn test_state() -> State {
        let mut cfg = Config::default();
        cfg.top_island.hover_expand = true;
        State::new(cfg, os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, french: true, accent: None })
    }

    struct Sent<T>(T);
    unsafe impl<T> Send for Sent<T> {}
    type Job = Box<dyn FnOnce(&Gfx) + Send>;

    /// The program paints on one thread that lives as long as it does, and so do its tests. A thread of
    /// their own for each, with a queue and a compositor that end side by side, can bring Windows down.
    fn on_the_painting_thread<T>(f: impl FnOnce(&Gfx) -> T) -> T {
        use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
        use std::sync::{mpsc, Mutex, OnceLock};
        use windows::Win32::System::WinRT::*;
        static JOBS: OnceLock<Mutex<mpsc::Sender<Job>>> = OnceLock::new();
        let jobs = JOBS.get_or_init(|| {
            let (tx, rx) = mpsc::channel::<Job>();
            std::thread::spawn(move || {
                let _ = unsafe { RoInitialize(RO_INIT_SINGLETHREADED) };
                let how = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
                let _queue = unsafe { CreateDispatcherQueueController(how) }.expect("DispatcherQueue");
                let gfx = Gfx::new().expect("Direct2D Gfx");
                rx.iter().for_each(|job| job(&gfx));
            });
            Mutex::new(tx)
        });
        let (done, wait) = mpsc::channel();
        let f = Sent(f);
        let job: Box<dyn FnOnce(&Gfx) + Send + '_> = Box::new(move |gfx| {
            let f = f;
            let _ = done.send(Sent(catch_unwind(AssertUnwindSafe(|| (f.0)(gfx)))));
        });
        // Whatever it borrows outlives it: this thread waits right here until the job is done.
        let job: Job = unsafe { std::mem::transmute(job) };
        jobs.lock().unwrap().send(job).unwrap();
        wait.recv().expect("the painting thread").0.unwrap_or_else(|p| resume_unwind(p))
    }

    fn spots_for(st: &State) -> (f32, f32, Vec<Spot>) {
        on_the_painting_thread(|gfx| {
            let ctx = Ctx { apps: 4, monitor: 1, w: 1920.0, h: 1080.0 };
            let (w, h) = size(st, &gfx.shared, ctx);
            let mut out = Out::default();
            let _ = gfx.offscreen(w.ceil() as u32, h.ceil() as u32, 1.0, |p| {
                let mut ui = Ui::new(p, st, ctx, crate::skin::palette(st, &What::TopIsland));
                draw(&mut ui);
                out = ui.out;
            });
            (w, h, out.spots)
        })
    }
    fn say(st: &mut State, kind: TopTransientKind) {
        st.wow.tell(kind, Duration::from_secs(6));
        st.wow.go_on(Instant::now(), false);
    }

    #[test]
    fn compact_arrows_never_trigger_hover_expand_and_are_disjoint() {
        let mut st = test_state();
        st.wow.discord.channel = Some(wowisland_wow::discord::Channel { id: "1".into(), name: "Vocal".into(), guild: "Dev".into(), kind: 2 });
        st.wow.iphone = wowisland_wow::iphone::PhoneState { connected: true, name: "iPhone".into(), battery: Some(88), charging: true, via: "bluetooth+usb".into(), ..Default::default() };
        assert!(st.compact_activities().len() >= 2);

        let (w, _h, spots) = spots_for(&st);
        let prev = spots.iter().find(|s| matches!(s.act, Act::Wow(WowAct::CompactCycle(-1)))).expect("left arrow spot");
        let next = spots.iter().find(|s| matches!(s.act, Act::Wow(WowAct::CompactCycle(1)))).expect("right arrow spot");
        let center = spots.iter().find(|s| matches!(s.act, Act::Wow(WowAct::TopExpand(true)))).expect("center expand spot");

        // Full-edge hit targets with zero dead margin.
        assert_eq!(prev.r.x, 0.0, "left arrow must start at x=0");
        assert!((next.r.right() - w).abs() < 1.01, "right arrow must reach right edge");

        // Strictly disjoint from center expand hit area.
        assert!(prev.r.right() <= center.r.x + 0.01, "left arrow overlaps center");
        assert!(center.r.right() <= next.r.x + 0.01, "right arrow overlaps center");

        // Hover guard: arrows NEVER expand; center DOES expand.
        assert!(!top_island_should_hover_expand(&st, Some(&prev.act)));
        assert!(!top_island_should_hover_expand(&st, Some(&next.act)));
        assert!(!top_island_should_hover_expand(&st, None));
        assert!(top_island_should_hover_expand(&st, Some(&center.act)));
    }

    #[test]
    fn grab_offer_transient_blocks_hover_expand_and_supports_click_and_right_click() {
        let mut st = test_state();
        say(&mut st, TopTransientKind::GrabOffer { url: "https://www.youtube.com/watch?v=abc".into(), host: "youtube.com".into(), music: false });
        let (_w, _h, spots) = spots_for(&st);
        let banner = spots.iter().find(|s| matches!(s.act, Act::Wow(WowAct::ClickTransient))).expect("grab offer spot");
        assert!(matches!(banner.alt, Act::Wow(WowAct::DismissTransient)), "right-click must dismiss transient");
        assert!(!top_island_should_hover_expand(&st, Some(&banner.act)), "hovering GrabOffer must never expand island");
        assert!(!top_island_should_hover_expand(&st, Some(&Act::Wow(WowAct::TopExpand(true)))), "active transient blocks hover expand");
    }

    #[test]
    fn a_notification_of_the_phone_names_its_app_and_grows_with_its_text() {
        let mut st = test_state();
        let mut note = os::notify::Note {
            id: 7,
            app: "WhatsApp".into(),
            aumid: "Microsoft.YourPhone_8wekyb3d8bbwe!YourPhoneNotifications_net.whatsapp.WhatsApp".into(),
            title: "Leo".into(),
            body: "Hello".into(),
            at: 0,
            face: None,
            link: None,
        };
        say(&mut st, TopTransientKind::Notif { note: note.clone(), phone: true });
        let (w, h, spots) = spots_for(&st);
        assert_eq!((w, h), (NOTE_W, CARDS[1]));
        assert!(spots[0].label.starts_with("WhatsApp: Leo"), "{}", spots[0].label);
        // The logo is asked for by the app of the phone, not by one of this PC.
        assert!(st.wanted.borrow().contains("phone:net.whatsapp.WhatsApp|WhatsApp"));
        note.body = "word ".repeat(40);
        say(&mut st, TopTransientKind::Notif { note, phone: true });
        assert_eq!(spots_for(&st).1, CARDS[2]);
    }

    #[test]
    fn secret_otp_banner_blocks_hover_expand_and_copies_on_click() {
        let mut st = test_state();
        st.wow.secret = Some((
            wowisland_wow::alerts::SecretEvent {
                source: wowisland_wow::alerts::Source::Gmail,
                from: "GitHub".into(),
                subject: "Code".into(),
                code: Some("123456".into()),
                link: None,
                copied: false,
            },
            Instant::now() + Duration::from_secs(30),
        ));
        let (_w, _h, spots) = spots_for(&st);
        let body = spots.first().expect("secret spot");
        assert!(matches!(&body.act, Act::Copy(code) if code == "123456"), "clicking OTP banner must copy code directly");
        assert!(matches!(body.alt, Act::Wow(WowAct::DismissSecret)), "right-click must dismiss secret");
        assert!(!top_island_should_hover_expand(&st, Some(&body.act)));
    }

    #[test]
    fn every_tab_fits_the_screen_and_can_be_reached() {
        let mut st = test_state();
        st.wow.top_expanded = true;
        for tab in TopTab::ALL {
            st.wow.top_tab = tab;
            let (w, h, spots) = spots_for(&st);
            assert!(w <= 500.0 && h <= 980.0, "{tab:?}: {w} × {h}");
            for t in TopTab::ALL {
                let s = spots.iter().find(|s| matches!(s.act, Act::Wow(WowAct::TopTab(x)) if x == t)).expect("a button for each tab");
                assert!(s.r.right() <= w - 60.0, "{t:?} is under the buttons of {tab:?}");
            }
        }
    }

    #[test]
    fn compact_activity_to_tab_and_recent_grab_memory() {
        assert_eq!(CompactActivity::Media.to_tab(), TopTab::Music);
        assert_eq!(CompactActivity::MediaPaused.to_tab(), TopTab::Music);
        assert_eq!(CompactActivity::Discord.to_tab(), TopTab::Discord);
        assert_eq!(CompactActivity::Download.to_tab(), TopTab::Tools);
        assert_eq!(CompactActivity::Game.to_tab(), TopTab::Games);
        assert_eq!(CompactActivity::Phone.to_tab(), TopTab::Devices);
        assert_eq!(CompactActivity::Timer.to_tab(), TopTab::Home);

        let mut st = test_state();
        let url = "https://www.youtube.com/watch?v=test123".to_string();
        assert!(st.fresh_recent_grab_url().is_none());
        st.wow.last_grab_url = Some((url.clone(), Instant::now()));
        assert_eq!(st.fresh_recent_grab_url().as_deref(), Some(url.as_str()));
        st.wow.grab.used.insert(url.clone());
        assert!(st.fresh_recent_grab_url().is_none(), "used URL must not re-offer");
        st.wow.grab.used.clear();
        st.wow.last_grab_url = Some((url, Instant::now() - Duration::from_secs(121)));
        assert!(st.fresh_recent_grab_url().is_none(), "expired URL must not re-offer");
    }
}

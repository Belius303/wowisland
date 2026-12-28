//! Settings. Pages in groups at the side, each with a coloured tile; on a page, boxes with rows in them.
//! Every change applies at once.
use super::bar::{limit, utc};
use super::glyphs;
use super::welcome::mark;
use crate::state::*;
use crate::ui::*;
use smooth_core::color::{rgb, Blend, Color};
use smooth_core::config::*;
use smooth_core::date::minutes;
use smooth_core::i18n::{plural, tr};
use smooth_core::release::Version;
use smooth_core::usage::seats;
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub const W: f32 = 912.0;
pub const H: f32 = 676.0;
const SIDE: f32 = 236.0;
const PAD: f32 = 14.0;
/// The corners of a box.
const BOX: f32 = 12.0;
/// Room for the mark that says how far the page is scrolled.
const GUTTER: f32 = 12.0;

/// The pages as they stand at the side. `About` is the card above them.
const GROUPS: [&[Page]; 4] = [
    &[Page::General, Page::Look, Page::Bar, Page::TopIsland],
    &[Page::Phone, Page::Alerts, Page::Accounts, Page::Ai, Page::Feeds],
    &[Page::Home, Page::Search, Page::Keys],
    &[Page::Privacy],
];

struct About {
    name: &'static str,
    /// What the page is for.
    sub: &'static str,
    glyph: char,
    from: u32,
    to: u32,
}
fn page(p: Page) -> About {
    let (name, sub, glyph, from, to) = match p {
        Page::General => (tr("General"), tr("Language, size, clock and starting with Windows."), g::SETTINGS, 0x98989f, 0x6c6c72),
        Page::Look => (tr("Appearance"), tr("Theme, accent colour, typeface and motion."), g::BRUSH, 0xff7eb0, 0xe0246e),
        Page::Bar => (tr("Taskbar"), tr("Its material, its shape and what is on it."), g::APPS, 0x5cc8ff, 0x1a7fe8),
        Page::TopIsland => (tr("Dynamic Island"), tr("The black island at the top of the screen."), g::BOLT, 0x48484f, 0x1c1c20),
        Page::Phone => (tr("iPhone"), tr("Battery, notifications and files to and from the phone."), g::PHONE, 0x6e7b8c, 0x45505e),
        Page::Home => (tr("Home panel"), tr("What a click on the middle of the bar opens."), g::HOME, 0x7f89ff, 0x4f5bd5),
        Page::Search => (tr("Start and search"), tr("What the Windows key opens and finds."), g::SEARCH, 0xffc24d, 0xf08a00),
        Page::Alerts => (tr("Notifications"), tr("What may interrupt, and for how long."), g::BELL, 0xff5f57, 0xe0352b),
        Page::Keys => (tr("Shortcuts"), tr("Keys taken over from Windows, and all the others."), g::KEYBOARD, 0x8e8e93, 0x545458),
        Page::Ai => (tr("AI limits"), tr("Claude, Gemini, Codex and T3 Code: how much is left."), g::BOLT, 0xf0915f, 0xd0603a),
        Page::Feeds => (tr("Weather and calendars"), tr("The town, calendars and GitHub."), g::SUN, 0x3ed6c4, 0x12998a),
        Page::Accounts => (tr("Accounts"), tr("Gmail, Spotify and Discord, linked to the island."), g::PERSON, 0xb17cff, 0x7d3ff0),
        Page::Privacy => (tr("Privacy"), tr("What stays on this PC, and what goes online."), g::SHIELD, 0x2fe06d, 0x14a346),
        Page::About => (smooth_core::APP, tr("Version, updates and leaving the program."), g::INFO, 0x5aa9ff, 0x0a6cdc),
    };
    About { name, sub, glyph, from, to }
}

fn tile(ui: &Ui, r: Rect, p: Page) {
    if p == Page::About {
        return mark(ui, r);
    }
    let a = page(p);
    let q = r.h * 0.26;
    ui.p.fill_blend(r, q, &Blend::down(rgb(a.from), rgb(a.to)));
    ui.p.stroke(r.inset(0.4, 0.4), q, 0.8, Color::WHITE.alpha(0.18));
    match p {
        Page::TopIsland => {
            let s = r.center(r.w * 0.62, r.h * 0.26);
            ui.p.fill(s, s.h / 2.0, Color::WHITE);
            ui.p.circle(s.right() - s.h * 0.55, s.cy(), s.h * 0.2, rgb(0x1c1c20));
        }
        Page::Ai => glyphs::ai_sparkle(ui.p, r, r.h * 0.68, Color::WHITE),
        _ => ui.p.icon(a.glyph, r, r.h * 0.58, Color::WHITE),
    }
}

/// A word at the right of a page's name.
fn state(st: &State, p: Page) -> String {
    match p {
        Page::Phone => st.wow.iphone.battery.filter(|_| st.wow.iphone.connected).map_or(String::new(), |b| format!("{b} %")),
        Page::Alerts if st.cfg.alerts.do_not_disturb => tr("Quiet").into(),
        Page::Accounts => {
            let n = st.wow.gmail_statuses.len() + st.wow.discord.linked as usize + st.wow.spotify.is_some() as usize;
            if n > 0 { n.to_string() } else { String::new() }
        }
        _ => String::new(),
    }
}

/// Small letters without accents, so that everything is found however it is typed.
fn plain(s: &str) -> String {
    s.chars().map(smooth_core::search::fold).collect()
}
fn sought(st: &State) -> String {
    plain(st.draft(Field::Find).trim())
}

pub fn draw(ui: &mut Ui, p: Page) {
    let c = ui.c;
    let mut a = ui.p.area();
    let side = a.cut_left(SIDE);
    ui.p.clip(side);
    ui.p.fill(rect(side.x, side.y, side.w + 40.0, side.h), 16.0, if c.dark { rgb(0x161618) } else { rgb(0xe9e9ee) });
    ui.p.unclip();
    ui.p.fill(rect(side.right() - 1.0, side.y, 1.0, side.h), 0.0, c.line);

    let mut nav = side.inset(10.0, 0.0);
    nav.cut_top(14.0);
    let find = nav.cut_top(30.0).inset(2.0, 0.0);
    input(ui, find, Field::Find, tr("Search"), Some(g::SEARCH));
    nav.cut_top(8.0);
    let seeking = !sought(ui.st).is_empty();
    // The program itself, as the first card.
    let me = nav.cut_top(58.0);
    let on = p == Page::About && !seeking;
    if on {
        ui.p.fill(me, 9.0, c.track.alpha(c.track.a * 0.7));
    }
    let mut q = me.inset(8.0, 9.0);
    mark(ui, q.cut_left(40.0));
    q.cut_left(11.0);
    ui.text(smooth_core::APP, rect(q.x, q.y + 1.0, q.w, 20.0), 14.0, 650, c.text);
    let new = ui.st.update.newer().is_some();
    let sub = if new { tr("A new version is here").to_string() } else { format!("{} {}", tr("Version"), Version::own()) };
    ui.text(&sub, rect(q.x, q.y + 20.0, q.w, 18.0), 12.0, if new { 500 } else { 400 }, if new { c.accent } else { c.dim });
    ui.spot(me, smooth_core::APP, 9.0, Act::Open(What::Settings(Page::About))).role = Role::Radio(on);
    nav.cut_top(4.0);

    let count = GROUPS.iter().map(|x| x.len()).sum::<usize>() as f32;
    let h = ((nav.h - 14.0 - 13.0 * (GROUPS.len() - 1) as f32) / count).min(32.0);
    for (i, group) in GROUPS.iter().enumerate() {
        if i > 0 {
            let line = nav.cut_top(13.0);
            ui.p.fill(rect(line.x + 8.0, line.cy(), line.w - 16.0, 1.0), 0.0, c.line);
        }
        for &x in *group {
            let r = nav.cut_top(h);
            let on = x == p && !seeking;
            if on {
                ui.p.fill(r, 7.0, c.accent);
            }
            let name = page(x).name;
            let mut q = r.inset(8.0, 0.0);
            tile(ui, q.cut_left(22.0).center(22.0, 22.0), x);
            q.cut_left(9.0);
            let word = state(ui.st, x);
            ui.right(&word, q, 12.0, 400, if on { Color::WHITE.alpha(0.85) } else { c.faint });
            if !word.is_empty() {
                q.cut_right(ui.p.measure(&word, 12.0, 400) + 8.0);
            }
            ui.text(name, q, 13.5, 400, if on { Color::WHITE } else { c.text });
            ui.spot(r, name, 7.0, Act::Open(What::Settings(x))).role = Role::Radio(on);
        }
    }

    let mut head = a.cut_top(44.0);
    ui.center(tr("Settings"), head, 13.0, 600, c.dim);
    ui.icon_button(head.cut_right(46.0).center(28.0, 28.0), g::CLOSE, tr("Close"), Act::Close);
    let a = rect(a.x + 26.0, a.y, a.w - 26.0 - 14.0, a.h);
    // Measure the page by laying it out without painting.
    let h = plan(ui, p, rect(0.0, 0.0, a.w - GUTTER, 1e5)).1;
    ui.out.body = Some((a, h));
}

/// The boxes of a page and how tall it is.
fn plan(ui: &mut Ui, p: Page, a: Rect) -> (Vec<Rect>, f32) {
    let mut l = List::new(ui, a, true);
    lay(&mut l, p);
    (l.boxes, a.h - l.a.h)
}

pub fn body(ui: &mut Ui, p: Page) {
    let mut a = ui.p.area();
    a.w -= GUTTER;
    let c = ui.c;
    for b in plan(ui, p, rect(a.x, a.y, a.w, 1e5)).0 {
        ui.p.fill(b, BOX, c.card);
        ui.p.stroke(b.inset(0.5, 0.5), BOX - 0.5, 1.0, c.line);
    }
    lay(&mut List::new(ui, a, false), p);
}

fn lay(l: &mut List, p: Page) {
    let q = sought(l.ui.st);
    if q.is_empty() {
        l.hero(p);
        rows(l, p);
    } else {
        results(l, &q);
    }
    l.a.cut_top(30.0);
}

/// The rows of all pages that have to do with what was typed.
fn results(l: &mut List, q: &str) {
    let mut all = vec![];
    for p in GROUPS.iter().flat_map(|x| x.iter().copied()).chain([Page::About]) {
        let mut of = List::new(l.ui, rect(0.0, 0.0, 600.0, 1e5), true);
        of.found = Some(vec![]);
        rows(&mut of, p);
        let name = page(p).name;
        let fits = |s: &str| plain(s).contains(q);
        let found = of.found.unwrap_or_default();
        if fits(name) {
            all.push((p, name.to_string(), page(p).sub.to_string()));
        }
        all.extend(found.into_iter().filter(|(t, s)| fits(t) || fits(s)).map(|(t, _)| (p, t, name.to_string())));
    }
    l.section(tr("Results"));
    if all.is_empty() {
        let r = l.cell(110.0);
        if !l.dry {
            l.ui.empty(r, g::SEARCH, tr("Nothing found"), tr("Try another word."));
        }
    }
    for (p, title, sub) in all.into_iter().take(40) {
        let r = l.cell(50.0);
        if l.dry {
            continue;
        }
        let c = l.ui.c;
        let mut q = r.inset(PAD, 0.0);
        tile(l.ui, q.cut_left(24.0).center(24.0, 24.0), p);
        q.cut_left(12.0);
        l.ui.p.icon(g::RIGHT, q.cut_right(14.0), 11.0, c.faint);
        l.ui.text(&title, rect(q.x, r.cy() - 19.0, q.w - 10.0, 19.0), 13.5, 500, c.text);
        l.ui.text(&sub, rect(q.x, r.cy(), q.w - 10.0, 18.0), 12.0, 400, c.dim);
        l.ui.spot(r.inset(3.0, 3.0), &title, 9.0, Act::Open(What::Settings(p))).detail = sub;
    }
}

struct List<'u, 'a, 'p> {
    ui: &'u mut Ui<'a, 'p>,
    a: Rect,
    dry: bool,
    /// The last box still takes rows.
    open: bool,
    boxes: Vec<Rect>,
    /// Room at the left of a row for a picture.
    lead: f32,
    /// Titles and what is said about them, when only those are asked for.
    found: Option<Vec<(String, String)>>,
}

type Pick<'x> = (&'x str, bool, Change);

impl<'u, 'a, 'p> List<'u, 'a, 'p> {
    fn new(ui: &'u mut Ui<'a, 'p>, a: Rect, dry: bool) -> Self {
        List { ui, a, dry, open: false, boxes: vec![], lead: 0.0, found: None }
    }
    /// Part of a box, right under the one before.
    fn more(&mut self, h: f32) -> Rect {
        let r = self.a.cut_top(h);
        if !self.open {
            self.open = true;
            self.boxes.push(rect(r.x, r.y, r.w, 0.0));
        }
        if let Some(b) = self.boxes.last_mut() {
            b.h += h;
        }
        r
    }
    /// The next row of a box, with a line above it.
    fn cell(&mut self, h: f32) -> Rect {
        let first = !self.open;
        let r = self.more(h);
        if !first && !self.dry {
            self.ui.p.fill(rect(r.x + PAD, r.y, r.w - PAD, 1.0), 0.0, self.ui.c.line);
        }
        r
    }
    fn hero(&mut self, p: Page) {
        self.a.cut_top(6.0);
        let r = self.cell(88.0);
        self.open = false;
        if self.dry {
            return;
        }
        let (c, x) = (self.ui.c, page(p));
        let mut q = r.inset(18.0, 0.0);
        tile(self.ui, q.cut_left(54.0).center(54.0, 54.0), p);
        q.cut_left(16.0);
        self.ui.text(x.name, rect(q.x, r.cy() - 25.0, q.w, 27.0), 19.0, 650, c.text);
        self.ui.text(x.sub, rect(q.x, r.cy() + 3.0, q.w, 20.0), 13.0, 400, c.dim);
    }
    fn section(&mut self, s: &str) {
        self.open = false;
        self.a.cut_top(20.0);
        let r = self.a.cut_top(18.0);
        self.a.cut_top(7.0);
        if !self.dry {
            self.ui.text(s, r.inset(12.0, 0.0), 12.5, 600, self.ui.c.dim);
        }
    }
    /// Title and explanation. Returns the row, to put something into its right side.
    fn row(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        self.tall(title, sub, ctl, 0.0).map(|r| r.0)
    }
    /// A row with room of its own under the title. Returns the row and that room.
    fn tall(&mut self, title: &str, sub: &str, ctl: f32, under: f32) -> Option<(Rect, Rect)> {
        if let Some(f) = &mut self.found {
            f.push((title.into(), sub.into()));
            return None;
        }
        let w = self.a.w - 2.0 * PAD - self.lead - if ctl > 0.0 { ctl + 16.0 } else { 0.0 };
        let below = if sub.is_empty() { 0.0 } else { self.ui.p.shared().measure(sub, 12.5, 400, Some(w)).1.ceil() };
        let words = 19.0 + if sub.is_empty() { 0.0 } else { 1.0 + below };
        let h = if under > 0.0 { 11.0 + words + 9.0 + under + 13.0 } else { (words + 18.0).max(46.0) };
        let r = self.cell(h);
        if self.dry {
            return None;
        }
        let c = self.ui.c;
        let x = r.x + PAD + self.lead;
        let y = if under > 0.0 { r.y + 11.0 } else { r.cy() - words / 2.0 };
        self.ui.text(title, rect(x, y, w, 19.0), 13.5, 500, c.text);
        if !sub.is_empty() {
            self.ui.para(sub, rect(x, y + 20.0, w, below), 12.5, c.dim);
        }
        Some((r, rect(r.x + PAD, y + words + 9.0, r.w - 2.0 * PAD, under)))
    }
    fn toggle(&mut self, title: &str, sub: &str, on: bool, f: fn(&mut Config)) {
        self.switch(title, sub, on, Act::Set(Rc::new(f)));
    }
    fn switch(&mut self, title: &str, sub: &str, on: bool, act: Act) {
        if let Some(r) = self.row(title, sub, 40.0) {
            self.ui.toggle(r.inset(3.0, 3.0), PAD - 3.0, 9.0, on, title, act);
        }
    }
    fn pick(&mut self, title: &str, sub: &str, items: &[Pick]) {
        let n = items.len() as f32;
        let one = items.iter().map(|i| self.ui.p.measure(i.0, 12.5, 500)).fold(0.0, f32::max).ceil() + 24.0;
        let w = one * n + 2.0 * (n + 1.0);
        let all = self.a.w - 2.0 * PAD;
        let r = if w > all * 0.62 {
            // Too many for the side of the row.
            self.tall(title, sub, 0.0, 28.0).map(|r| r.1)
        } else {
            self.row(title, sub, w).map(|r| rect(r.right() - PAD - w, r.cy() - 14.0, w, 28.0))
        };
        let Some(r) = r else { return };
        let c = self.ui.c;
        self.ui.p.fill(r, 8.0, c.well);
        for ((label, on, f), cell) in items.iter().zip(r.inset(2.0, 2.0).columns(items.len(), 2.0)) {
            if *on {
                self.ui.p.fill(cell.offset(0.0, 0.8), 6.5, Color::BLACK.alpha(0.16));
                self.ui.p.fill(cell, 6.5, c.raised);
            }
            self.ui.center(label, cell.inset(3.0, 0.0), 12.5, 500, if *on { c.text } else { c.dim });
            let s = self.ui.spot(cell, label, 6.5, Act::Set(f.clone()));
            // Whoever cannot see the row hears which one it is.
            (s.role, s.detail) = (Role::Radio(*on), title.into());
        }
    }
    /// A slider with its value beside it.
    fn range(&mut self, title: &str, sub: &str, value: f32, shown: &str, slide: Slide) {
        let Some(r) = self.row(title, sub, 250.0) else { return };
        let c = self.ui.c;
        let end = r.right() - PAD;
        self.ui.right(shown, rect(end - 52.0, r.y, 52.0, r.h), 12.5, 400, c.dim);
        let q = rect(end - 60.0 - 190.0, r.cy() - 11.0, 190.0, 22.0);
        let v = value.clamp(0.0, 1.0);
        self.ui.p.fill(q.center(q.w, 4.0), 2.0, c.track);
        self.ui.p.fill(rect(q.x, q.cy() - 2.0, q.w * v, 4.0), 2.0, c.accent);
        let x = q.x + 10.0 + (q.w - 20.0) * v;
        self.ui.p.circle(x, q.cy() + 0.8, 10.4, Color::BLACK.alpha(0.24));
        self.ui.p.circle(x, q.cy(), 10.0, Color::WHITE);
        let s = self.ui.spot(q, title, 11.0, Act::Slide(slide));
        (s.role, s.glow, s.value) = (Role::Slider, None, v);
    }
    /// Pictures to choose from, side by side.
    fn gallery(&mut self, title: &str, sub: &str, items: &[Pick], draw: impl Fn(&mut Ui, Rect, usize)) {
        const PIC: f32 = 64.0;
        let Some((_, a)) = self.tall(title, sub, 0.0, PIC + 24.0) else { return };
        let c = self.ui.c;
        for (i, (cell, (label, on, f))) in a.columns(items.len(), 12.0).into_iter().zip(items).enumerate() {
            let pic = rect(cell.x, cell.y, cell.w, PIC);
            draw(self.ui, pic, i);
            if *on {
                self.ui.p.stroke(pic.inset(-2.5, -2.5), 11.5, 2.0, c.accent);
            } else {
                self.ui.p.stroke(pic.inset(0.5, 0.5), 8.5, 1.0, c.line);
            }
            self.ui.center(label, rect(cell.x - 5.0, pic.bottom() + 5.0, cell.w + 10.0, 19.0), 12.5, if *on { 600 } else { 400 }, if *on { c.text } else { c.dim });
            let s = self.ui.spot(cell.inset(-4.0, -4.0), label, 12.0, Act::Set(f.clone()));
            (s.role, s.detail) = (Role::Radio(*on), title.into());
        }
    }
    fn press(&mut self, title: &str, sub: &str, label: &str, kind: Kind, act: Act) {
        let w = self.ui.p.measure(label, 13.0, 500).ceil() + 26.0;
        if let Some(r) = self.row(title, sub, w) {
            let detail = [title, sub].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>().join(", ");
            press(self.ui, rect(r.right() - PAD - w, r.cy() - 14.0, w, 28.0), label, kind, act).detail = detail;
        }
    }
    fn button(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        self.press(title, sub, label, Kind::Normal, act);
    }
    fn primary(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        self.press(title, sub, label, Kind::Primary, act);
    }
    fn danger(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        self.press(title, sub, label, Kind::Danger, act);
    }
    /// An account: its first letter in a circle, and a dot that says how it is.
    fn who(&mut self, name: &str, sub: &str, ok: Option<bool>, label: &str, kind: Kind, act: Act) {
        self.lead = 44.0;
        let y = self.a.y;
        self.press(name, sub, label, kind, act);
        self.lead = 0.0;
        if self.dry || self.found.is_some() {
            return;
        }
        let r = rect(self.a.x + PAD, y, 32.0, self.a.y - y).center(32.0, 32.0);
        let hue = name.bytes().fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32)) as usize;
        let (from, to) = [(0xea4335, 0xfbbc05), (0x5e5ce6, 0xbf5af2), (0x0a84ff, 0x64d2ff), (0x14a346, 0x7cf29a), (0xd0603a, 0xf0b15f)][hue % 5];
        self.ui.p.fill_blend(r, 16.0, &Blend::new(&[(0.0, rgb(from)), (1.0, rgb(to))], (0.1, 0.0), (0.9, 1.0)));
        let l: String = name.chars().next().unwrap_or('?').to_uppercase().collect();
        self.ui.center(&l, r, 14.0, 700, Color::WHITE);
        if let Some(ok) = ok {
            self.ui.p.circle(r.right() - 3.5, r.bottom() - 3.5, 5.5, self.ui.c.card);
            self.ui.p.circle(r.right() - 3.5, r.bottom() - 3.5, 3.7, if ok { self.ui.c.good } else { self.ui.c.bad });
        }
    }
    /// The last row of a box: one more of what is in it.
    fn add(&mut self, label: &str, sub: &str, act: Act) {
        if let Some(f) = &mut self.found {
            return f.push((label.into(), sub.into()));
        }
        let r = self.cell(48.0);
        if self.dry {
            return;
        }
        let c = self.ui.c;
        let mut q = r.inset(PAD, 0.0);
        let dot = q.cut_left(32.0).center(30.0, 30.0);
        self.ui.p.fill(dot, 15.0, c.accent.alpha(0.15));
        self.ui.p.icon(g::ADD, dot, 13.0, c.accent);
        q.cut_left(12.0);
        self.ui.text(label, q, 13.5, 500, c.accent);
        self.ui.right(sub, q, 12.0, 400, c.faint);
        self.ui.spot(r.inset(3.0, 3.0), label, 9.0, act);
    }
    /// Something to know, with a word at the right that is green, red or grey.
    fn info(&mut self, title: &str, sub: &str, word: &str, ok: Option<bool>) {
        let w = if word.is_empty() { 0.0 } else { self.ui.p.measure(word, 12.0, 500).ceil() + 18.0 };
        let Some(r) = self.row(title, sub, w) else { return };
        if word.is_empty() {
            return;
        }
        let c = self.ui.c;
        let (bg, fg) = match ok {
            Some(true) => (c.good.alpha(0.15), c.good),
            Some(false) => (c.bad.alpha(0.15), c.bad),
            None => (c.well, c.dim),
        };
        let q = rect(r.right() - PAD - w, r.cy() - 11.0, w, 22.0);
        self.ui.p.fill(q, 11.0, bg);
        self.ui.center(word, q, 12.0, 500, fg);
    }
    fn field(&mut self, title: &str, sub: &str, f: Field, hint: &str) {
        let w = (self.a.w * 0.40).min(250.0);
        if let Some(r) = self.row(title, sub, w) {
            input(self.ui, rect(r.right() - PAD - w, r.cy() - 15.0, w, 30.0), f, hint, None);
            if let Some(s) = self.ui.out.spots.last_mut() {
                s.detail = title.into();
            }
        }
    }
    /// A few words under a box.
    fn note(&mut self, s: &str) {
        if self.found.is_some() {
            return;
        }
        self.open = false;
        let w = self.a.w - 2.0 * PAD;
        let h = self.ui.p.shared().measure(s, 12.0, 400, Some(w)).1.ceil();
        let r = self.a.cut_top(8.0 + h + 12.0);
        if !self.dry {
            self.ui.para(s, rect(r.x + PAD, r.y + 8.0, w, h), 12.0, self.ui.c.faint);
        }
    }
    /// Something that is in the way.
    fn warn(&mut self, s: &str) {
        if self.found.is_some() {
            return;
        }
        self.open = false;
        let w = self.a.w - 24.0 - 28.0;
        let h = self.ui.p.shared().measure(s, 12.5, 500, Some(w)).1.ceil();
        let r = self.a.cut_top(h + 20.0);
        self.a.cut_top(12.0);
        if self.dry {
            return;
        }
        let c = self.ui.c;
        self.ui.p.fill(r, 10.0, c.warn.alpha(0.10));
        self.ui.p.stroke(r.inset(0.5, 0.5), 9.5, 1.0, c.warn.alpha(0.28));
        let dot = rect(r.x + 12.0, r.y + 10.0, 18.0, 18.0);
        self.ui.p.circle(dot.cx(), dot.cy(), 9.0, c.warn);
        self.ui.center("!", dot, 12.0, 800, if c.dark { Color::BLACK } else { Color::WHITE });
        self.ui.para(s, rect(r.x + 40.0, r.y + 10.0, w, h), 12.5, if c.dark { rgb(0xffd28a) } else { c.warn });
    }
    /// How to do something, folded away until it is asked for.
    fn guide(&mut self, title: &str, steps: &[&str]) {
        if let Some(f) = &mut self.found {
            return f.push((title.into(), String::new()));
        }
        let open = self.ui.st.unfolded.contains(title);
        let r = self.cell(42.0);
        let c = self.ui.c;
        if !self.dry {
            let mut q = r.inset(PAD, 0.0);
            self.ui.p.icon(if open { g::DOWN } else { g::RIGHT }, q.cut_right(14.0), 11.0, c.accent);
            self.ui.text(title, q, 13.5, 500, c.accent);
            self.ui.spot(r.inset(3.0, 3.0), title, 9.0, Act::Fold(title.into())).role = Role::Toggle(open);
        }
        if !open {
            return;
        }
        let w = self.a.w - 2.0 * PAD - 22.0;
        for (i, s) in steps.iter().enumerate() {
            let h = self.ui.p.shared().measure(s, 12.5, 400, Some(w)).1.ceil();
            let r = self.more(h + 7.0);
            if !self.dry {
                self.ui.text(&format!("{}.", i + 1), rect(r.x + PAD, r.y, 20.0, 18.0), 12.5, 600, c.dim);
                self.ui.para(s, rect(r.x + PAD + 22.0, r.y, w, h), 12.5, c.dim);
            }
        }
        self.more(7.0);
    }
}

/// A button on a row.
fn press<'x>(ui: &'x mut Ui, r: Rect, label: &str, kind: Kind, act: Act) -> &'x mut Spot {
    let c = ui.c;
    let (bg, fg) = match kind {
        Kind::Primary => (c.accent, Color::WHITE),
        Kind::Normal => (c.track, c.text),
        Kind::Danger => (c.bad.alpha(0.13), c.bad),
        Kind::Quiet => (c.track.alpha(0.0), c.dim),
    };
    ui.p.fill(r, 7.5, bg);
    ui.center(label, r.inset(6.0, 0.0), 13.0, 500, fg);
    ui.spot(r, label, 7.5, act)
}
fn input(ui: &mut Ui, r: Rect, f: Field, hint: &str, glyph: Option<char>) {
    let c = ui.c;
    let on = ui.st.field == Some(f);
    if on {
        ui.p.stroke(r.inset(-1.5, -1.5), 9.5, 3.0, c.accent.alpha(0.28));
    }
    ui.p.fill(r, 8.0, c.well);
    ui.p.stroke(r.inset(0.5, 0.5), 7.5, 1.0, if on { c.accent } else { c.line });
    let mut a = r.inset(10.0, 0.0);
    if let Some(gl) = glyph {
        ui.p.icon(gl, a.cut_left(14.0), 12.5, c.faint);
        a.cut_left(8.0);
    }
    let s = ui.spot(r, hint, 8.0, Act::Field(f));
    (s.role, s.glow) = (Role::Field, None);
    ui.edit(a, f, hint, 13.0);
}

/// A small screen with a bar at its foot.
fn scene(ui: &mut Ui, r: Rect, shape: Shape, m: Material) {
    ui.p.fill_blend(r, 9.0, &Blend::new(&[(0.0, rgb(0x1b3a7a)), (0.55, rgb(0x7a2f8f)), (1.0, rgb(0xe0783a))], (0.0, 0.0), (1.0, 1.0)));
    let h = 18.0;
    let bar = match shape {
        Shape::Full => rect(r.x, r.bottom() - h, r.w, h),
        Shape::Float => rect(r.x + 6.0, r.bottom() - h - 6.0, r.w - 12.0, h),
        Shape::Pill | Shape::Islands => rect(r.x, r.bottom() - h - 7.0, r.w, h).center((r.w * 0.76).min(96.0), h),
    };
    let (fill, cap, ink) = match m {
        Material::Liquid => (Color::WHITE.alpha(0.20), Color::BLACK.alpha(0.24), Color::WHITE),
        Material::Clear => (Color::WHITE.alpha(0.0), Color::BLACK.alpha(0.42), Color::WHITE),
        Material::Frost => (rgb(0x3a3c4a).alpha(0.80), Color::WHITE.alpha(0.13), Color::WHITE),
        Material::Dark => (rgb(0x0b0c10).alpha(0.94), Color::WHITE.alpha(0.12), Color::WHITE),
        Material::Light => (rgb(0xf5f6fb).alpha(0.94), Color::BLACK.alpha(0.08), rgb(0x12141c)),
    };
    let rim = Blend::new(&[(0.0, Color::WHITE.alpha(0.85)), (0.4, Color::WHITE.alpha(0.12)), (0.65, Color::WHITE.alpha(0.10)), (1.0, Color::WHITE.alpha(0.55))], (0.0, 0.0), (1.0, 1.0));
    let glass = |ui: &Ui, r: Rect, q: f32| {
        ui.p.fill(r, q, fill);
        if m == Material::Liquid {
            ui.p.stroke_blend(r.inset(0.5, 0.5), q, 1.0, &rim);
        }
    };
    match shape {
        Shape::Islands => {}
        Shape::Full => {
            ui.p.clip(bar);
            glass(ui, rect(r.x, bar.y, r.w, bar.h), 0.0);
            ui.p.unclip();
        }
        _ => glass(ui, bar, 6.0),
    }
    // The groups on it: a gauge, the apps, the clock.
    let gap = if shape == Shape::Islands { 5.0 } else { 3.0 };
    let q = if shape == Shape::Islands { bar } else { bar.inset(3.0, 3.0) };
    let (l, e) = ((q.w * 0.2).min(18.0), (q.w * 0.26).min(24.0));
    let mid = rect(q.x + l + gap, q.y, q.w - l - e - 2.0 * gap, q.h);
    for x in [rect(q.x, q.y, l, q.h), mid, rect(q.right() - e, q.y, e, q.h)] {
        if shape == Shape::Islands {
            glass(ui, x, 6.0);
        } else {
            ui.p.fill(x, 4.0, cap);
        }
    }
    ui.p.ring(q.x + l / 2.0, q.cy(), 3.0, 1.4, 0.65, ink, ink.alpha(0.3));
    ui.p.fill(rect(q.right() - e, q.y, e, q.h).center(e * 0.56, 2.6), 1.3, ink.alpha(0.9));
    let icons = [0x0a84ff, 0x30d158, 0xff9f0a, 0xff375f];
    let n = (((mid.w - 4.0) / 8.5) as usize).clamp(1, icons.len());
    let from = mid.cx() - (n as f32 * 8.5 - 2.5) / 2.0;
    for (i, col) in icons.into_iter().take(n).enumerate() {
        ui.p.fill(rect(from + i as f32 * 8.5, mid.cy() - 3.0, 6.0, 6.0), 1.8, rgb(col));
    }
}

macro_rules! picks {
    ($cur:expr, $a:ident . $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, Rc::new(|c: &mut Config| c.$a.$b = $val) as Change)),+]
    };
}

pub fn island_name(i: Island) -> &'static str {
    match i {
        Island::Status => tr("Clock and status"),
        Island::Tray => tr("Tray icons"),
        Island::Pill => tr("Pill"),
        Island::Apps => tr("Apps"),
        Island::Memory => tr("Memory"),
        Island::Cpu => tr("Processor"),
        Island::Disk => tr("Disks"),
        Island::Network => tr("Network"),
        Island::Ai => tr("AI limits"),
        Island::Github => "GitHub",
        Island::ScreenTime => tr("Screen time"),
        Island::Wallpaper => tr("Wallpaper"),
        Island::Mullvad => tr("Mullvad VPN"),
        Island::Phone => tr("iPhone"),
        Island::WorldClock => tr("World clocks"),
        Island::Progress => tr("Progress"),
        Island::Trash => tr("Recycle Bin"),
        Island::Desktop => tr("Show desktop"),
    }
}

fn rows(l: &mut List, p: Page) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    match p {
        Page::General => {
            l.section(tr("Basics"));
            l.pick(tr("Language"), "", picks!(cfg.general.language, general.language; tr("Automatic") => Lang::Auto, "Français" => Lang::Fr, "English" => Lang::En, "Polski" => Lang::Pl));
            l.field(tr("What to call you"), "", Field::Name, st.user.split(' ').next().unwrap_or(""));
            l.pick(tr("Size"), "", picks!(cfg.general.size, general.size; tr("Small") => Size::Small, tr("Normal") => Size::Normal, tr("Large") => Size::Large, tr("Larger") => Size::Larger));
            l.pick(tr("Clock"), "", picks!(cfg.general.clock, general.clock; tr("Automatic") => Clock::Auto, "24 h" => Clock::H24, "12 h" => Clock::H12));
            l.toggle(tr("Week starts on Monday"), "", cfg.general.week_starts_monday, |c| c.general.week_starts_monday ^= true);
            l.section("Windows");
            l.switch(tr("Start with Windows"), "", st.autostart, Act::Autostart(!st.autostart));
            l.toggle(tr("Replace the taskbar"), tr("The Windows taskbar hides while this runs"), cfg.general.replace_taskbar, |c| c.general.replace_taskbar ^= true);
            l.toggle(tr("Step aside for games"), tr("Hides everything and lets go of the keyboard while a game is full screen"), cfg.games.step_aside, |c| c.games.step_aside ^= true);
        }
        Page::Look => {
            l.section(tr("Theme"));
            l.pick(tr("Colours"), "", picks!(cfg.look.theme, look.theme; tr("Dark") => Theme::Dark, tr("Light") => Theme::Light, tr("Like Windows") => Theme::Auto));
            accent(l);
            l.field(tr("Typeface"), tr("Name of an installed font; empty for the system one"), Field::Font, "Segoe UI");
            l.section(tr("Panels and menus"));
            l.range(tr("Solidity"), tr("How much of what is behind shows through"), (cfg.look.tint - 0.3) / 0.7, &percent(cfg.look.tint), Slide::Tint);
            l.pick(
                tr("Behind the glass"),
                tr("The wallpaper is bent at the edges and costs less; live also shows the windows"),
                picks!(cfg.look.glass, look.glass; tr("Wallpaper") => Glass::Wallpaper, tr("Live") => Glass::Live, tr("Solid") => Glass::Solid),
            );
            l.section(tr("Motion"));
            l.pick(tr("Character"), "", picks!(cfg.look.style, look.style; tr("Springy") => MotionStyle::Springy, tr("Calm") => MotionStyle::Calm));
            l.pick(tr("Speed"), "", picks!(cfg.look.speed, look.speed; tr("Relaxed") => MotionSpeed::Relaxed, tr("Normal") => MotionSpeed::Normal, tr("Snappy") => MotionSpeed::Snappy));
            l.toggle(tr("Scroll long titles"), "", cfg.look.marquee, |c| c.look.marquee ^= true);
            l.toggle(tr("Colour from the album cover"), tr("On the island, while music plays"), cfg.look.album_colour, |c| c.look.album_colour ^= true);
            if !st.look.animations {
                l.note(tr("Animation effects are switched off in Windows, so everything appears at once here too."));
            }
        }
        Page::Bar => {
            let b = &cfg.bar;
            l.section(tr("Material"));
            const MADE: [Material; 5] = [Material::Liquid, Material::Clear, Material::Frost, Material::Dark, Material::Light];
            let names = [tr("Liquid glass"), tr("Transparent"), tr("Frosted glass"), tr("Dark"), tr("Light")];
            let items: Vec<Pick> = MADE.into_iter().zip(names).map(|(m, n)| (n, b.material == m, Rc::new(move |c: &mut Config| c.bar.material = m) as Change)).collect();
            let shape = b.shape;
            l.gallery(tr("The bar is made of"), "", &items, |ui, r, i| scene(ui, r, shape, MADE[i]));
            if b.material != Material::Clear {
                l.range(tr("Tint"), "", b.tint, &percent(b.tint), Slide::BarTint);
                l.range(tr("Blur"), "", b.blur / Bar::BLUR_MAX, &format!("{:.0} px", b.blur), Slide::BarBlur);
            }
            if b.material == Material::Liquid {
                l.range(tr("Refraction at the edges"), "", b.refraction, &percent(b.refraction), Slide::BarBend);
            }
            if b.material != Material::Clear {
                l.range(tr("Light on the outline"), "", b.rim, &percent(b.rim), Slide::BarRim);
            }
            if b.material == Material::Liquid && cfg.look.glass != Glass::Wallpaper {
                l.button(tr("The edges only bend the wallpaper"), tr("At the moment the glass shows what is behind it live"), tr("Use the wallpaper"), Act::Set(Rc::new(|c| c.look.glass = Glass::Wallpaper)));
            }

            l.section(tr("Shape"));
            const FORMS: [Shape; 4] = [Shape::Pill, Shape::Float, Shape::Full, Shape::Islands];
            let names = [tr("Central island"), tr("Floating"), tr("Full width"), tr("Separate islands")];
            let items: Vec<Pick> = FORMS.into_iter().zip(names).map(|(m, n)| (n, b.shape == m, Rc::new(move |c: &mut Config| c.bar.shape = m) as Change)).collect();
            let made = b.material;
            l.gallery(tr("On the screen"), "", &items, |ui, r, i| scene(ui, r, FORMS[i], made));
            if b.shape != Shape::Full {
                l.range(tr("Rounding"), "", b.radius / Bar::RADIUS_MAX, &format!("{:.0} px", b.radius), Slide::BarRadius);
            }
            l.toggle(tr("Shadow"), "", b.shadow, |c| c.bar.shadow ^= true);
            if b.joined() {
                l.toggle(tr("Capsules"), tr("A ground of its own under each group"), b.caps, |c| c.bar.caps ^= true);
            } else {
                l.toggle(tr("Floating panels"), tr("Open panels without moving the icons on the bar"), b.floating_panels, |c| c.bar.floating_panels ^= true);
            }

            l.section(tr("Colours and icons"));
            accent(l);
            logos(l);
            l.pick(tr("Mark of an open app"), "", picks!(cfg.bar.indicator, bar.indicator; tr("Pill") => Indicator::Pill, tr("Dot") => Indicator::Dot, tr("None") => Indicator::Hidden));
            l.range(tr("App icon size"), "", (b.icon_size - Bar::ICON_SIZE_MIN) / (Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN), &format!("{:.0} px", b.icon_size), Slide::IconSize);
            l.toggle(tr("Magnify icons"), "", b.magnify, |c| c.bar.magnify ^= true);
            l.toggle(tr("Show names while pointing"), "", b.labels, |c| c.bar.labels ^= true);

            l.section(tr("Position"));
            l.pick(tr("Place on the screen"), "", picks!(cfg.bar.edge, bar.edge; tr("Bottom") => Edge::Bottom, tr("Top") => Edge::Top));
            l.toggle(tr("On every screen"), "", b.all_screens, |c| c.bar.all_screens ^= true);
            if b.all_screens {
                l.pick(
                    tr("Open apps"),
                    tr("On the bar of each screen"),
                    picks!(cfg.bar.apps_on, bar.apps_on; tr("All") => AppsOn::Everywhere, tr("All on main") => AppsOn::MainAndOwn, tr("Only its own") => AppsOn::Own),
                );
            }
            l.pick(
                tr("Hide by itself"),
                tr("Touch the edge of the screen to bring it back"),
                picks!(cfg.bar.hide, bar.hide; tr("Never") => Hide::Never, tr("When in the way") => Hide::Covered, tr("Always") => Hide::Always),
            );
            match b.hide {
                Hide::Never => l.toggle(tr("Keep space for the bar"), tr("Maximised windows end above it"), b.reserve_space, |c| c.bar.reserve_space ^= true),
                Hide::Covered => l.note(tr("The bar leaves while a window reaches it. The pill still comes out for notifications, codes and the volume.")),
                Hide::Always => l.note(tr("The pill still comes out for notifications, codes and the volume.")),
            }

            l.section(tr("On the bar"));
            for i in Island::ALL.iter().copied().filter(|i| !i.fixed() && *i != Island::Tray) {
                let on = b.order.contains(&i);
                l.switch(island_name(i), "", on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != i) } else { c.bar.order.push(i) })));
            }
            l.button(tr("Tray icons"), "", tr("Choose"), Act::Open(What::Quick(Quick::Tray)));
            l.note(tr("Drag islands along the bar to arrange them."));
            if b.order.contains(&Island::Disk) {
                l.pick(tr("On the disk island"), "", picks!(cfg.bar.disk, bar.disk; tr("Free space") => DiskShows::Free, tr("Activity") => DiskShows::Activity));
            }
            l.toggle(tr("Show CPU temperature"), "", b.show_cpu_temp, |c| c.bar.show_cpu_temp ^= true);

            l.section(tr("Apps"));
            l.toggle(tr("Sync Windows pins"), "", b.sync_windows_pins, |c| c.bar.sync_windows_pins ^= true);
            l.toggle(tr("Middle-click to close an app"), tr("Closes all its windows instead of opening a new one"), b.middle_click_closes, |c| c.bar.middle_click_closes ^= true);
            for id in &b.hidden_apps {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Hidden from the bar"), tr("Show again"), Act::Set(Rc::new(move |c| c.bar.hidden_apps.retain(|x| *x != k))));
            }
        }
        Page::TopIsland => {
            l.section(tr("Dynamic Island"));
            l.toggle(tr("Enabled"), "", cfg.top_island.enabled, |c| c.top_island.enabled ^= true);
            l.toggle(tr("Expand on hover"), "", cfg.top_island.hover_expand, |c| c.top_island.hover_expand ^= true);
            l.toggle(tr("Lock hover in games"), tr("Prevent accidental hovers during League or full-screen games"), cfg.top_island.game_hover_lock, |c| c.top_island.game_hover_lock ^= true);
            l.toggle(tr("Hide in fullscreen"), "", cfg.top_island.hide_in_fullscreen, |c| c.top_island.hide_in_fullscreen ^= true);
            l.section(tr("Music"));
            l.toggle(tr("Lyrics in compact pill"), "", cfg.top_island.lyrics_compact, |c| c.top_island.lyrics_compact ^= true);
            l.section(tr("Notifications"));
            l.toggle(tr("Auto-copy OTP codes"), "", cfg.top_island.auto_copy_otp, |c| c.top_island.auto_copy_otp ^= true);
            l.toggle(tr("Clear OTP clipboard after 90 s"), "", cfg.top_island.clear_otp_clipboard, |c| c.top_island.clear_otp_clipboard ^= true);
            l.toggle(tr("Show all Gmail messages"), "", cfg.top_island.show_all_mails, |c| c.top_island.show_all_mails ^= true);
            l.toggle(tr("Notification chime"), "", cfg.top_island.chime, |c| c.top_island.chime ^= true);
            l.toggle(tr("Island-only Windows notifications"), "", cfg.top_island.island_only_notifs, |c| c.top_island.island_only_notifs ^= true);
        }
        Page::Phone => {
            let ip = &st.wow.iphone;
            let diag = st.wow.iphone_diag.as_ref();
            l.section(tr("Status"));
            let via_label = match ip.via.as_str() {
                "bluetooth+usb" => "Bluetooth · USB",
                "bluetooth" => "Bluetooth LE",
                "wifi" => "Wi-Fi",
                "usb" => "USB",
                _ => "",
            };
            let title = if ip.connected {
                format!("{} · {}", if ip.name.is_empty() { "iPhone" } else { &ip.name }, ip.battery.map(|b| format!("{b}%")).unwrap_or_else(|| "—".into()))
            } else {
                format!("iPhone · {}", tr("Not connected"))
            };
            let sub = if let Some(e) = &ip.error {
                e.clone()
            } else if ip.connected && ip.full {
                format!("{via_label} · {}", tr("Charged"))
            } else if ip.connected && ip.charging {
                format!("{via_label} · {}", tr("Charging"))
            } else if ip.connected {
                via_label.to_string()
            } else {
                tr("Connect via USB or Bluetooth LE").to_string()
            };
            l.button(&title, &sub, tr("Refresh"), Act::Wow(WowAct::IphoneRefreshDiag));

            l.section(tr("Notifications"));
            if let Some(d) = diag {
                let pl_sub = if !d.phone_link_installed {
                    tr("Not installed")
                } else if d.phone_link_ever_notified {
                    tr("Active — notifications received")
                } else if d.phone_link_running {
                    tr("Running")
                } else {
                    tr("Installed but closed")
                };
                if d.phone_link_installed {
                    l.button(tr("Phone Link"), pl_sub, tr("Open"), Act::Wow(WowAct::IphoneOpenPhoneLink));
                } else {
                    l.button(tr("Phone Link"), pl_sub, "Microsoft Store", Act::Url("ms-windows-store://pdp/?productid=9NMPJ99VJBWV".into()));
                }
            } else {
                l.button(tr("Phone Link"), tr("Relays iPhone notifications to Windows"), tr("Open"), Act::Wow(WowAct::IphoneOpenPhoneLink));
            }
            l.button(tr("Windows banners"), tr("Hide banners only so the island still reads phone notifications"), tr("Open settings"), Act::Url("ms-settings:notifications".into()));

            l.section(tr("Battery (Bluetooth & USB)"));
            if let Some(d) = diag {
                let ble_sub = if d.bluetooth_connected {
                    match d.bluetooth_battery {
                        Some(b) => format!("{} · {b}%", d.bluetooth_name),
                        None => d.bluetooth_name.clone(),
                    }
                } else {
                    tr("Not connected").to_string()
                };
                l.info("Bluetooth LE", &ble_sub, if d.bluetooth_connected { tr("Connected") } else { "" }, Some(true));
                if d.apple_devices_installed {
                    l.info(tr("Apple Devices"), "", tr("Installed"), Some(true));
                } else {
                    l.button(tr("Apple Devices"), tr("Not installed"), "Microsoft Store", Act::Url("ms-windows-store://pdp/?productid=9NP83LWLPZ9K".into()));
                }
                let svc_sub = match d.service.as_str() {
                    "running" => tr("Running"),
                    "stopped" => tr("Stopped"),
                    _ => tr("Missing"),
                };
                if d.service == "running" {
                    l.info("Apple USB (usbmuxd)", "", svc_sub, Some(true));
                } else {
                    l.button("Apple USB (usbmuxd)", svc_sub, tr("Repair service"), Act::Wow(WowAct::IphoneRepair));
                }
                l.info(tr("Plugged in via USB"), "", if d.usb_present { tr("Yes") } else { tr("No") }, d.usb_present.then_some(true));
            } else {
                l.button(tr("Apple Devices"), tr("Reads exact USB battery and charging state"), "Microsoft Store", Act::Url("ms-windows-store://pdp/?productid=9NP83LWLPZ9K".into()));
                l.button("Apple USB (usbmuxd)", tr("Repair Apple Mobile Device service"), tr("Repair service"), Act::Wow(WowAct::IphoneRepair));
            }
            l.guide(
                tr("How to set up iPhone (battery and notifications)"),
                &[
                    tr("Battery (Bluetooth): pair your iPhone in Windows Bluetooth settings — WowIsland reads Bluetooth LE battery automatically."),
                    tr("Battery (USB): install Apple Devices (Microsoft Store), plug the iPhone in via USB and tap Trust."),
                    tr("Notifications: install Phone Link (Microsoft Store), pair your iPhone (QR code + Link to Windows app) and enable launch at sign-in."),
                    tr("On iPhone: Settings -> Bluetooth -> your PC -> (i), enable Show Notifications and Share System Notifications."),
                    tr("Island-only: in Windows Notifications settings, open Phone Link and uncheck Show notification banners only (keep notifications ON)."),
                ],
            );

            l.section(tr("Send to phone (LocalSend)"));
            l.button("LocalSend", tr("Free open-source Wi-Fi transfer; the island speaks LocalSend natively"), tr("Download LocalSend"), Act::Url("https://localsend.org/download".into()));
            l.guide(
                tr("How to send files to your phone"),
                &[
                    tr("Install LocalSend on your phone (App Store / Play Store). Nothing else is needed on the PC."),
                    tr("Keep your phone and PC on the same local network (Wi-Fi or Ethernet on the same router) and open LocalSend on the phone."),
                    tr("In Downloads on the island, click LocalSend next to any file and pick your phone once (remembered automatically)."),
                ],
            );
        }
        Page::Accounts => {
            l.section("Gmail");
            for gs in &st.wow.gmail_statuses {
                l.who(&gs.account, &gs.message, Some(gs.ok), tr("Remove"), Kind::Danger, Act::Wow(WowAct::GmailRemove(gs.account.clone())));
            }
            l.field("Gmail", "email@gmail.com", Field::GmailEmail, "you@gmail.com");
            l.field(tr("Password"), tr("An app password from Google, not your own"), Field::GmailPass, "xxxx xxxx xxxx xxxx");
            l.button(tr("App Password"), "myaccount.google.com/apppasswords", tr("Open"), Act::Url("https://myaccount.google.com/apppasswords".into()));
            l.primary(tr("Add this account"), tr("It is tried out first"), tr("Connect"), Act::Wow(WowAct::GmailAdd));
            l.guide(
                tr("How to connect Gmail (IMAP IDLE)"),
                &[
                    tr("Enable 2-Step Verification on your Google account, then create a 16-character App Password."),
                    tr("Enter your Gmail address and App Password above, then click Connect (stored encrypted with Windows DPAPI)."),
                ],
            );

            l.section("Spotify");
            let sp_on = wowisland_wow::spotify::is_connected();
            l.field("Client ID", "Spotify Developer App", Field::SpotifyClient, "client_id");
            l.press("Spotify", if sp_on { tr("Connected") } else { tr("Not connected") }, if sp_on { tr("Disconnect") } else { tr("Connect") }, if sp_on { Kind::Danger } else { Kind::Primary }, if sp_on { Act::Wow(WowAct::SpotifyDisconnect) } else { Act::Wow(WowAct::SpotifyConnect) });
            l.button(tr("Developer Portal"), "developer.spotify.com/dashboard", tr("Open"), Act::Url("https://developer.spotify.com/dashboard".into()));
            l.guide(
                tr("How to connect Spotify"),
                &[
                    tr("Create an app in the Spotify Developer Dashboard (check Web API) or reuse an existing one (e.g. Spotifast)."),
                    tr("Add Redirect URI: http://127.0.0.1:8990/callback and save."),
                    tr("Paste the Client ID above and click Connect Spotify to control Spotify volume directly from the island."),
                ],
            );

            l.section("Discord");
            let dc_on = st.wow.discord.linked;
            l.field("Client ID", "Discord Developer App", Field::DiscordClient, "123456789012345678");
            l.field("Client Secret", tr("Kept encrypted on this PC"), Field::DiscordSecret, "secret");
            l.press("Discord", if dc_on { tr("Connected") } else { tr("Not connected") }, if dc_on { tr("Disconnect") } else { tr("Connect") }, if dc_on { Kind::Danger } else { Kind::Primary }, if dc_on { Act::Wow(WowAct::DiscordDisconnect) } else { Act::Wow(WowAct::DiscordConnect) });
            l.button(tr("Developer Portal"), "discord.com/developers/applications", tr("Open"), Act::Url("https://discord.com/developers/applications".into()));
            l.guide(
                tr("How to connect Discord Voice"),
                &[
                    tr("Create an application on the Discord Developer Portal and copy its Application ID (Client ID) and Client Secret."),
                    tr("In OAuth2 -> Redirects, add http://127.0.0.1:8991/callback and save, then paste both values above and click Connect."),
                ],
            );

            l.section(tr("Elsewhere"));
            l.button("Claude Code & Gemini", tr("Manage Claude & Gemini quotas"), tr("AI limits"), Act::Open(What::Settings(Page::Ai)));
            l.button("iPhone", tr("Setup guides & live status"), tr("Open"), Act::Open(What::Settings(Page::Phone)));
        }
        Page::Home => {
            l.section(tr("What the pill opens"));
            l.toggle(tr("Music"), "", cfg.home.media, |c| c.home.media ^= true);
            l.toggle(tr("Timer and focus"), "", cfg.home.timer, |c| c.home.timer ^= true);
            l.toggle(tr("Stash"), tr("Remembers what you copied"), cfg.home.stash, |c| c.home.stash ^= true);
            l.toggle(tr("To do"), "", cfg.home.todo, |c| c.home.todo ^= true);
            l.toggle(tr("Notifications"), "", cfg.home.notifications, |c| c.home.notifications ^= true);
            l.toggle(tr("Calendar"), "", cfg.home.calendar, |c| c.home.calendar ^= true);
            l.section(tr("Focus"));
            l.pick(tr("Length"), "", picks!(cfg.home.focus_minutes, home.focus_minutes; "15" => 15, "25" => 25, "45" => 45, "60" => 60, "90" => 90));
        }
        Page::Search => {
            l.section(tr("Search"));
            l.pick(
                tr("Search the web with"),
                "",
                picks!(cfg.search.engine, search.engine; "Google" => Engine::Google, "DuckDuckGo" => Engine::DuckDuckGo, "Bing" => Engine::Bing, "Brave" => Engine::Brave),
            );
            l.toggle(tr("Find files"), tr("Uses the index Windows already keeps"), cfg.search.files, |c| c.search.files ^= true);
            l.section(tr("Start"));
            l.toggle(tr("Show recent files"), "", cfg.search.recent, |c| c.search.recent ^= true);
            l.toggle(tr("Show all apps"), tr("Without them only the pinned ones; search still finds everything"), cfg.search.all_apps, |c| c.search.all_apps ^= true);
            l.section(tr("Good to know"));
            l.note(tr("Type a sum to calculate it, “timer 10” to start a timer, “yt”, “gh”, “wiki” or “maps” and a few words to search there."));
        }
        Page::Alerts => {
            l.section(tr("Notifications"));
            l.toggle(tr("Do not disturb"), tr("New ones wait quietly in the home panel"), cfg.alerts.do_not_disturb, |c| c.alerts.do_not_disturb ^= true);
            l.toggle(tr("Show in the pill"), "", cfg.alerts.in_pill, |c| c.alerts.in_pill ^= true);
            l.pick(tr("For how long"), "", picks!(cfg.alerts.seconds, alerts.seconds; "4 s" => 4, "6 s" => 6, "10 s" => 10, "20 s" => 20));
            l.toggle(tr("Offer login codes"), tr("A code from a message is one click from the clipboard"), cfg.alerts.codes, |c| c.alerts.codes ^= true);
            l.toggle(tr("Screenshots"), tr("They wait in the pill for a moment, to be dragged where you need them"), cfg.alerts.shots, |c| c.alerts.shots ^= true);
            l.section("T3 Code");
            l.pick(
                tr("Agents"),
                if st.found.t3.is_some() { tr("The pill tells, a click opens the thread") } else { tr("T3 Code is not on this computer") },
                picks!(cfg.alerts.agents, alerts.agents; tr("Off") => Agents::Off, tr("When needed") => Agents::Needed, tr("Also when done") => Agents::All),
            );
            l.section(tr("From other programs"));
            for id in &cfg.alerts.muted {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Muted"), tr("Unmute"), Act::Set(Rc::new(move |c| c.alerts.muted.retain(|x| *x != k))));
            }
            if st.notes_denied {
                l.warn(tr("Windows does not let the island read notifications, so none can appear."));
                l.primary(tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"), tr("Open settings"), Act::Url("ms-settings:privacy-notifications".into()));
            }
            l.button(tr("Windows shows its own banners too"), tr("You can switch them off there"), tr("Open settings"), Act::Url("ms-settings:notifications".into()));
        }
        Page::Keys => {
            l.section(tr("Taken over from Windows"));
            l.toggle(tr("Windows key"), tr("Start, Win+1–9, Win+A, Win+B, Win+S"), cfg.general.win_key, |c| c.general.win_key ^= true);
            l.toggle("Alt+Tab", tr("Live window switcher; type to filter, Del closes"), cfg.general.alt_tab, |c| c.general.alt_tab ^= true);
            l.toggle(tr("Volume keys"), tr("The pill shows the volume instead of the Windows bubble"), cfg.general.media_keys, |c| c.general.media_keys ^= true);
            l.toggle(
                "Win+V",
                if cfg.feeds.clipboard { tr("What you copied, with pictures and a search") } else { tr("Needs “Remember what I copy”, under Privacy") },
                cfg.general.clips_key,
                |c| c.general.clips_key ^= true,
            );
            l.section(tr("All shortcuts"));
            for (k, t) in [
                ("Win", tr("Start and search")),
                ("Win + 1…9", tr("Open or switch to an app on the bar")),
                ("Win + Shift + 1…9", tr("New window of that app")),
                ("Win + A", tr("Quick settings")),
                ("Win + B", tr("Apps in the background")),
                ("Win + V", tr("What you copied")),
                ("Alt + Tab", tr("Switch windows")),
                ("Ctrl + ↵", tr("Open a result as administrator")),
                ("Esc", tr("Close")),
            ] {
                l.info(t, "", k, None);
            }
            l.note(tr("While a window that runs as administrator is in front, Windows keeps these keys to itself."));
        }
        Page::Ai => {
            l.section("Claude Code");
            if let Some(accs) = st.wow.claude_accounts.as_array() {
                for acc in accs.iter().filter(|x| x.get("same_as").is_none()) {
                    let id = acc.get("id").and_then(|v| v.as_str()).unwrap_or("main").to_string();
                    let label = acc
                        .get("name")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.is_empty())
                        .or_else(|| acc.get("label").and_then(|v| v.as_str()).filter(|s| !s.is_empty()))
                        .or_else(|| acc.get("email").and_then(|v| v.as_str()))
                        .unwrap_or(&id);
                    let usage_txt = acc
                        .get("usage")
                        .and_then(|v| v.as_array())
                        .map(|arr| {
                            arr.iter()
                                .take(2)
                                .filter_map(|w| {
                                    let p = w.get("pct").or_else(|| w.get("utilization")).and_then(|x| x.as_f64())?;
                                    let k = match w.get("key").and_then(|x| x.as_str()).unwrap_or("") {
                                        "five_hour" => "5 h",
                                        "seven_day" => tr("7 d"),
                                        other => other,
                                    };
                                    Some(format!("{k} : {p:.0} %"))
                                })
                                .collect::<Vec<_>>()
                                .join(" · ")
                        })
                        .filter(|s| !s.is_empty());
                    let Some(usage_txt) = usage_txt else {
                        l.who(label, tr("The sign-in has run out"), Some(false), tr("Reconnect"), Kind::Primary, super::island_tabs::relogin(&id));
                        if id != "main" {
                            l.danger(&tr("Forget {}").replace("{}", label), "", tr("Remove"), Act::Wow(WowAct::ClaudeRemoveAccount(id.clone())));
                        }
                        continue;
                    };
                    if id == "main" {
                        l.who(label, &usage_txt, None, tr("Reconnect"), Kind::Normal, Act::Wow(WowAct::ClaudeLogin));
                    } else {
                        l.who(label, &usage_txt, None, tr("Remove"), Kind::Danger, Act::Wow(WowAct::ClaudeRemoveAccount(id.clone())));
                    }
                }
            }
            l.add(tr("Add an account"), "", Act::Wow(WowAct::ClaudeAddAccount));
            l.field(tr("Folder"), tr("Where Claude works; Enter keeps it"), Field::ClaudeDir, "Documents");

            l.section("Gemini");
            if let Some(accs) = st.wow.gemini_accounts.as_array() {
                for acc in accs.iter().filter(|x| x.get("same_as").is_none()) {
                    let id = acc.get("id").and_then(|v| v.as_str()).unwrap_or("main").to_string();
                    let label = acc
                        .get("name")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.is_empty())
                        .or_else(|| acc.get("label").and_then(|v| v.as_str()).filter(|s| !s.is_empty()))
                        .or_else(|| acc.get("email").and_then(|v| v.as_str()))
                        .unwrap_or(&id);
                    let usage_txt = acc
                        .get("usage")
                        .and_then(|v| v.as_array())
                        .map(|arr| {
                            arr.iter()
                                .take(2)
                                .filter_map(|w| {
                                    let p = w.get("pct").or_else(|| w.get("utilization")).and_then(|x| x.as_f64())?;
                                    let k = w.get("label").or_else(|| w.get("key")).and_then(|x| x.as_str()).unwrap_or("Gemini");
                                    Some(format!("{k} : {p:.0} %"))
                                })
                                .collect::<Vec<_>>()
                                .join(" · ")
                        })
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| acc.get("tier").and_then(|v| v.as_str()).unwrap_or("Gemini").to_string());
                    l.who(label, &usage_txt, None, tr("Remove"), Kind::Danger, Act::Wow(WowAct::GeminiRemoveAccount(id.clone())));
                }
            }
            l.add(tr("Add an account"), "", Act::Wow(WowAct::GeminiAddAccount));
            l.field("Google Client ID", tr("Optional OAuth (without Gemini CLI)"), Field::GeminiClient, "123.apps.googleusercontent.com");
            l.field("Google Client Secret", tr("Kept encrypted on this PC"), Field::GeminiSecret, "GOCSPX-…");
            l.button("OAuth Google", "", tr("Save"), Act::Wow(WowAct::GeminiSaveOAuth));
            l.guide(
                tr("How to connect Gemini (multi-account)"),
                &[
                    tr("Option 1 (recommended): install Gemini CLI and run gemini once per account — WowIsland reads ~/.gemini/oauth_creds.json and extra GEMINI_CLI_HOME folders automatically."),
                    tr("Option 2 (without CLI): create a Desktop OAuth client in Google Cloud Console, enter Client ID / Secret above, save and click Add account."),
                ],
            );

            l.section(tr("Other sources"));
            match st.found.t3 {
                Some(n) => {
                    let sub = format!("{} {}", tr("Found:"), plural(n as u64, "account with limits", "accounts with limits", ["konto z limitami", "konta z limitami", "kont z limitami"]));
                    l.toggle("T3 Code", &sub, cfg.ai.t3, |c| c.ai.t3 ^= true)
                }
                None => {
                    l.info("T3 Code", tr("Not on this PC. It knows the limits of all accounts you use in it"), "", None);
                }
            }
            l.toggle("Codex", tr("Reads what it writes down on this PC"), cfg.ai.codex, |c| c.ai.codex ^= true);
            for (i, s) in cfg.ai.sources.iter().enumerate() {
                let name = if s.starts_with("https://") { short_url(s) } else { smooth_platform::util::file_stem(s) };
                let sub = match st.found.own.get(i) {
                    Some(0) => tr("No limits in there").to_string(),
                    Some(n) => plural(*n as u64, "account with limits", "accounts with limits", ["konto z limitami", "konta z limitami", "kont z limitami"]),
                    None => String::new(),
                };
                let gone = s.clone();
                l.danger(&name, &sub, tr("Remove"), Act::Set(Rc::new(move |c| c.ai.sources.retain(|x| *x != gone))));
            }
            l.field(tr("Something else"), tr("A JSON file or an https:// address"), Field::Limits, "C:\\…\\limits.json");
            l.button(tr("Example of such a file"), tr("Any program or script can write one"), tr("Copy"), Act::Copy(EXAMPLE.into()));
            if !st.accounts.is_empty() {
                l.section(tr("Accounts"));
                for (p, seat) in st.accounts.iter().zip(seats(&cfg.ai, &st.accounts)) {
                    let used = p.main(cfg.ai.number, utc(st)).map_or(String::new(), |w| limit(&cfg.ai, w.used));
                    let sub = if p.maker == p.name { used } else { format!("{}, {used}", p.maker) };
                    let to = |s: Seat| -> Change {
                        let id = p.id.clone();
                        Rc::new(move |c: &mut Config| {
                            c.ai.accounts.insert(id.clone(), s);
                        })
                    };
                    l.pick(&p.name, &sub, &[(tr("On the bar"), Seat::Bar), (tr("In the panel"), Seat::Panel), (tr("Hidden"), Seat::Hidden)].map(|(n, s)| (n, seat == s, to(s))));
                }
            }
            l.section(tr("On the bar"));
            l.pick(
                tr("How much to show"),
                tr("A click always shows everything"),
                picks!(cfg.ai.detail, ai.detail; tr("Only rings") => Detail::Rings, tr("Numbers") => Detail::Numbers, tr("Names too") => Detail::Names),
            );
            l.pick(tr("Numbers and rings show"), "", picks!(cfg.ai.count, ai.count; tr("What is left") => Count::Left, tr("What is used") => Count::Used));
            l.pick(tr("Which limit"), "", picks!(cfg.ai.number, ai.number; tr("The most used") => Number::Fullest, tr("Session") => Number::Session, tr("Week") => Number::Week));
            let on = cfg.bar.order.contains(&Island::Ai);
            l.switch(tr("Show this island"), "", on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != Island::Ai) } else { c.bar.order.push(Island::Ai) })));
            l.section(tr("Notifications"));
            l.toggle(tr("Tell me about my limits"), tr("When one is nearly used up, and when it is back"), cfg.ai.warn, |c| c.ai.warn ^= true);
        }
        Page::Feeds => {
            l.section(tr("Weather"));
            match &cfg.weather.town {
                Some(t) => l.danger(&t.name, &t.region, tr("Remove"), Act::Set(Rc::new(|c| c.weather.town = None))),
                None => {
                    l.field(tr("Town"), tr("Weather comes from Open-Meteo once you choose one"), Field::Town, tr("Search for a town"));
                    for t in st.towns.iter().take(6) {
                        l.button(&t.name, &t.region, tr("Choose"), Act::Town(t.clone()));
                    }
                }
            }
            l.pick(tr("Units"), "", picks!(cfg.weather.units, weather.units; "°C" => Units::Celsius, "°F" => Units::Fahrenheit));
            l.section(tr("Calendars"));
            for (i, u) in cfg.feeds.calendars.iter().enumerate() {
                l.danger(
                    &short_url(u),
                    tr("Refreshes every half hour"),
                    tr("Remove"),
                    Act::Set(Rc::new(move |c| {
                        if i < c.feeds.calendars.len() {
                            c.feeds.calendars.remove(i);
                        }
                    })),
                );
            }
            l.field(tr("Add a calendar"), tr("Private .ics address from Google, Outlook or Apple"), Field::Calendar, "https://…");
            l.section("GitHub");
            l.field(tr("User name"), tr("Shows public contributions of this user"), Field::Github, "octocat");
        }
        Page::Privacy => {
            l.section(tr("What stays here"));
            l.note(tr("There is no account and no tracking. Notes, codes, clipboard and screen time live in one folder on this PC and are never sent anywhere."));
            l.toggle(tr("Remember what I copy"), tr("Passwords from password managers are always skipped"), cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
            l.section(tr("What goes online"));
            l.note(tr("GitHub is asked for new versions, unless you switch that off. The rest only if you switch it on: weather (Open-Meteo), calendars at the addresses you add, public contributions from GitHub. Web searches open in your browser."));
            l.button(tr("Your data"), "", tr("Open folder"), Act::Url(smooth_platform::util::data_dir().to_string_lossy().into_owned()));
        }
        Page::About => {
            l.section(tr("Version"));
            let u = &st.update;
            let title = format!("{} {}", tr("Version"), Version::own());
            let last = || u.looked.map_or(String::new(), |t| format!("{} {}", tr("looked at"), st.clock(minutes(t))));
            match (&u.stage, u.newer()) {
                (Stage::Fetching(_) | Stage::Ready, _) => l.info(&title, tr("Fetching the new version"), "", None),
                (_, Some(r)) => l.primary(&title, &tr("WowIsland {} is here").replace("{}", &r.version.to_string()), tr("See what is new"), Act::Open(What::Update)),
                (Stage::Looking, _) => l.info(&title, tr("Looking for a new version…"), "", None),
                (Stage::Failed(e), _) => l.button(&title, e, tr("Look again"), Act::LookForUpdate),
                (Stage::Rest, None) if u.looked.is_some() => l.button(&title, &format!("{} · {}", tr("This is the newest version"), last()), tr("Look again"), Act::LookForUpdate),
                (Stage::Rest, None) => l.button(&title, "", tr("Look for a new one"), Act::LookForUpdate),
            }
            l.toggle(tr("Look for new versions"), tr("Asks GitHub a few times a day; nothing is installed by itself"), cfg.general.updates, |c| c.general.updates ^= true);
            l.note(tr("Free software under the GPL 3.0 licence. An independent project, not connected with Microsoft."));
            l.section(tr("The program"));
            l.danger(tr("Quit"), tr("The Windows taskbar comes back at once"), tr("Quit"), Act::Quit);
        }
    }
}

/// Limits from anywhere, in the format of `usage::own`.
const EXAMPLE: &str = r#"{"name": "Budget", "windows": [{"label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200}]}"#;

fn percent(v: f32) -> String {
    format!("{:.0} %", v * 100.0)
}

/// The colours to choose from: from the wallpaper, from Windows, ten that go well with glass, and any other.
fn accent(l: &mut List) {
    const D: f32 = 24.0;
    let Some((_, a)) = l.tall(tr("Accent"), "", 0.0, 30.0) else { return };
    let (st, c) = (l.ui.st, l.ui.c);
    let cur = &st.cfg.look.accent;
    let choices = ["", "windows", "#ff375f", "#ff453a", "#ff9f0a", "#ffd60a", "#30d158", "#64d2ff", "#0a84ff", "#5e5ce6", "#bf5af2", "#ffffff"];
    let own = 112.0;
    let step = ((a.w - own - 16.0 - D) / (choices.len() - 1) as f32).min(D + 11.0);
    for (i, hex) in choices.iter().enumerate() {
        let r = rect(a.x + i as f32 * step, a.cy() - D / 2.0, D, D);
        let windows = st.look.accent.map(|c| smooth_core::color::readable(rgb(c)));
        let col = if *hex == "windows" { windows } else { Color::parse(hex) }.unwrap_or(st.accent);
        l.ui.p.circle(r.cx(), r.cy(), D / 2.0, col);
        l.ui.p.stroke(r.inset(0.5, 0.5), D / 2.0, 1.0, if c.dark { Color::WHITE.alpha(0.16) } else { Color::BLACK.alpha(0.12) });
        let on = smooth_core::color::Palette::on(col);
        match *hex {
            "" => l.ui.p.icon(g::PICTURE, r, 11.5, on),
            "windows" => l.ui.p.icon(g::APPS, r, 11.5, on),
            _ => {}
        }
        if hex == cur {
            l.ui.p.ring(r.cx(), r.cy(), D / 2.0 + 3.5, 2.0, 1.0, c.text, c.text);
        }
        let v = hex.to_string();
        let name = match *hex {
            "" => tr("From the wallpaper"),
            "windows" => tr("As in Windows"),
            _ => hex,
        };
        let s = l.ui.spot(r.inset(-3.0, -3.0), name, D / 2.0 + 3.0, Act::Set(Rc::new(move |c| c.look.accent = v.clone())));
        (s.role, s.detail) = (Role::Radio(hex == cur), tr("Accent").into());
        if i < 2 {
            s.tip = Some(name.into());
        }
    }
    let other = !cur.is_empty() && !choices.contains(&cur.as_str());
    input(l.ui, rect(a.right() - own, a.y, own, 30.0), Field::Accent, if other { cur } else { "#rrggbb" }, None);
    if let Some(col) = Color::parse(cur).filter(|_| other) {
        l.ui.p.circle(a.right() - 15.0, a.cy(), 7.0, col);
    }
}

/// The four squares of Start, in all their colours.
fn logos(l: &mut List) {
    const D: f32 = 34.0;
    let n = StartLogo::ALL.len() as f32;
    let w = n * D + (n - 1.0) * 8.0;
    let Some(r) = l.row(tr("Start button"), "", w) else { return };
    let (cur, c) = (l.ui.st.cfg.bar.logo, l.ui.c);
    let on_bar = crate::skin::palette(l.ui.st, &What::Island(Island::Apps));
    for (i, &logo) in StartLogo::ALL.iter().enumerate() {
        let q = rect(r.right() - PAD - w + i as f32 * (D + 8.0), r.cy() - D / 2.0, D, D);
        l.ui.p.fill(q, 9.0, if on_bar.dark { rgb(0x101116) } else { rgb(0xe4e6ee) });
        l.ui.p.stroke(q.inset(0.5, 0.5), 8.5, 1.0, c.line);
        start_logo(l.ui.p, &on_bar, logo, q.center(17.0, 17.0));
        if logo == cur {
            l.ui.p.stroke(q.inset(-2.0, -2.0), 11.0, 2.0, c.accent);
        }
        let name = match logo {
            StartLogo::White => tr("White"),
            StartLogo::Blood => tr("Blood"),
            StartLogo::Blue => tr("Blue"),
            StartLogo::Accent => tr("Accent"),
            StartLogo::Colour => tr("Colours"),
        };
        let s = l.ui.spot(q, name, 9.0, Act::Set(Rc::new(move |c| c.bar.logo = logo)));
        (s.role, s.detail, s.tip) = (Role::Radio(logo == cur), tr("Start button").into(), Some(name.into()));
    }
}

fn short_url(u: &str) -> String {
    let host = u.split("//").nth(1).unwrap_or(u).split('/').next().unwrap_or(u);
    format!("{host}/…")
}

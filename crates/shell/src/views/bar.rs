//! The bar: the islands and the pill at rest.
use crate::skin;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::Align;
use smooth_core::agents::Phase;
use smooth_core::color::{rgb, Blend, Color, Palette};
use smooth_core::config::{Ai, Count, Detail, DiskShows, Indicator, Island};
use smooth_core::date::{countdown, minutes, span, Date};
use smooth_core::feeds::Sky;
use smooth_core::i18n::{month_short, plural, tr, weekday_short};
use smooth_core::media::Kind as MediaKind;
use smooth_core::{rect, Rect};

pub const H: f32 = 42.0;
pub const SLOT: f32 = 42.0;
/// Start, and what is around the apps.
pub const APPS_LEAST: f32 = SLOT + 13.0;
/// The sprite of the mark, among those of the apps.
const START: &str = "start:";
/// The picture of a screenshot in the pill.
const SHOT_H: f32 = 32.0;
const SHOT_GAP: f32 = 5.0;
pub const SHOT_ROUND: f32 = 10.0;
pub const CODE_SIZE: (f32, f32) = (400.0, 196.0);

/// Lays things out from left to right. Without a painter it only measures.
struct Flow<'u, 'a, 'p> {
    ui: Option<&'u mut Ui<'a, 'p>>,
    sh: &'u Shared,
    c: Palette,
    x: f32,
    h: f32,
}
impl<'a, 'p> Flow<'_, 'a, 'p> {
    fn add(&mut self, w: f32, f: impl FnOnce(&mut Ui<'a, 'p>, Rect)) {
        let r = rect(self.x, 0.0, w, self.h);
        if let Some(ui) = &mut self.ui {
            f(ui, r);
        }
        self.x += w;
    }
    fn gap(&mut self, w: f32) {
        self.x += w;
    }
    fn text(&mut self, s: &str, size: f32, weight: u16, col: Color) {
        self.sized(s, s, size, weight, col);
    }
    /// Text in the space `like` would take, so that the island does not twitch with every digit.
    fn sized(&mut self, s: &str, like: &str, size: f32, weight: u16, col: Color) {
        let w = self.sh.measure(s, size, weight, None).0.max(self.sh.measure(like, size, weight, None).0).ceil() + 1.0;
        self.add(w, |ui, r| ui.text(s, r, size, weight, col));
    }
    /// Two lines, the first of them stronger. `like`: what the first one may become.
    fn stack(&mut self, top: &str, like: &str, sub: &str) {
        let wide = |s: &str, size, weight| self.sh.measure(s, size, weight, None).0;
        let w = wide(top, 13.0, 600).max(wide(like, 13.0, 600)).max(wide(sub, 11.0, 400)).ceil() + 1.0;
        let c = self.c;
        self.add(w, |ui, r| two(ui, r, (top, c.text), (sub, c.dim)));
    }
    fn icon(&mut self, glyph: char, size: f32, col: Color) {
        self.add(size + 2.0, |ui, r| ui.p.icon(glyph, r, size, col));
    }
}

/// Two lines of text over each other in the height of the bar.
fn two(ui: &Ui, r: Rect, top: (&str, Color), sub: (&str, Color)) {
    ui.text(top.0, rect(r.x, 4.0, r.w, 18.0), 13.0, 600, top.1);
    ui.text(sub.0, rect(r.x, 21.0, r.w, 16.0), 11.0, 400, sub.1);
}
/// The ground of a group that has no surface of its own.
fn ground(ui: &Ui, r: Rect) {
    let ((fill, rim), q) = (skin::cap(ui.st), skin::cap_radius(ui.st).min(r.h / 2.0));
    ui.p.fill(r, q, fill);
    ui.p.stroke_blend(r, q, 1.0, &rim);
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, i: Island) -> (f32, f32) {
    let h = if i == Island::Pill { pill_height(st) } else { H };
    let mut f = Flow { ui: None, sh, c: st.pal, x: 0.0, h };
    island(&mut f, st, ctx, i);
    (f.x.ceil(), h)
}
pub fn pill_height(st: &State) -> f32 {
    match st.pill() {
        Pill::Toast => 62.0,
        _ => H,
    }
}
pub fn draw(ui: &mut Ui, i: Island) {
    let (st, ctx, c, h) = (ui.st, ui.ctx, ui.c, ui.p.area().h);
    let sh = ui.p.shared();
    if let Some(whole) = whole(st, i) {
        let a = ui.p.area();
        let s = ui.spot(a, &whole.0, super::radius(st, &What::Island(i), a.h), whole.1);
        s.alt = Act::Open(What::Menu(Menu::Bar));
        s.detail = detail(st, i);
        s.take = st.shot.map(|s| s.id).filter(|_| i == Island::Pill && st.pill() == Pill::Shot);
        // Without words on it, it says them when pointed at.
        s.tip = (i == Island::Ai && st.cfg.ai.detail == Detail::Rings).then(|| s.detail.clone());
    }
    island(&mut Flow { ui: Some(ui), sh, c, x: 0.0, h }, st, ctx, i);
}

/// What an island says, in words.
fn detail(st: &State, i: Island) -> String {
    let s = &st.stats;
    match i {
        Island::Memory if s.mem_total > 0 => format!("{}, {}", percent(s.mem_used as f32 / s.mem_total as f32), bytes(s.mem_used)),
        Island::Cpu => match s.cpu_temp {
            Some(t) if st.cfg.bar.show_cpu_temp => format!("{} · {:.0}°C", percent(s.cpu), t),
            _ => percent(s.cpu),
        },
        Island::Disk => s.disks.first().map_or(String::new(), |d| match st.cfg.bar.disk {
            DiskShows::Free => format!("{}: {} {}", d.letter, bytes(d.free), tr("free")),
            DiskShows::Activity => format!("{}: {} {}", d.letter, percent(d.busy), tr("active")),
        }),
        Island::Network => format!("{} {}, {} {}", tr("Download"), speed(s.down), tr("Upload"), speed(s.up)),
        Island::Ai => {
            let all: Vec<_> = on_bar(st).map(|(p, w)| format!("{} {}", p.name, percent(st.cfg.ai.shown(w.used / 100.0)))).collect();
            let what = if st.cfg.ai.count == Count::Left && !all.is_empty() { format!("{} ", tr("Left:")) } else { String::new() };
            what + &all.join(", ")
        }
        Island::ScreenTime => span(st.screen.total(Date::of(st.now))),
        _ => String::new(),
    }
}

/// Islands that are one big button: what they are called and what they open.
fn whole(st: &State, i: Island) -> Option<(String, Act)> {
    let w = |s: &'static str| Some((tr(s).to_string(), Act::Toggle(What::Widget(i))));
    match i {
        Island::Pill => Some(match st.pill() {
            Pill::Toast => {
                let t = st.toast.as_ref()?;
                (
                    format!("{}: {}. {}", t.note.app, t.note.title, t.note.body),
                    match &t.to {
                        To::Sender => Act::NoteOpen(t.note.id),
                        To::Thread(id) => Act::Agent(id.clone()),
                        To::Update => Act::Open(What::Update),
                    },
                )
            }
            Pill::Agents => match st.busy_agents()[..] {
                [a] => (format!("{}: {}", a.title, doing(a.phase)), Act::Agent(a.id.clone())),
                _ => ("T3 Code".into(), st.t3().map_or(Act::Toggle(What::Home), |a| Act::App(a.id.clone()))),
            },
            Pill::Shot => (tr("Screenshot").into(), Act::Open(What::Shot)),
            Pill::Code => (format!("{}: {}", tr("Copy"), st.code.as_ref()?.digits), Act::CopyCode),
            Pill::Media => (st.lead().map(|p| format!("{} – {}", p.track.title, p.track.artist))?, Act::Toggle(What::Home)),
            _ => (tr("Home").to_string(), Act::Toggle(What::Home)),
        }),
        Island::Memory => w("Memory"),
        Island::Cpu => w("Processor"),
        Island::Disk => w("Disks"),
        Island::Network => w("Network"),
        Island::Ai => w("AI limits"),
        Island::Github => w("GitHub"),
        Island::ScreenTime => w("Screen time"),
        Island::Wallpaper => w("Wallpaper"),
        Island::Mullvad => Some(("Mullvad VPN".into(), Act::Toggle(What::Quick(Quick::Mullvad)))),
        Island::Phone => Some(("iPhone".into(), Act::Wow(WowAct::TopTab(TopTab::Devices)))),
        Island::WorldClock => None,
        Island::Progress => None,
        Island::Trash => Some((tr("Recycle Bin").into(), Act::Url("shell:RecycleBinFolder".into()))),
        Island::Desktop => Some((tr("Show desktop").into(), Act::Url("shell:::{3080F90D-D7AD-11D9-BD98-0000947B0257}".into()))),
        Island::Status | Island::Apps | Island::Tray => None,
    }
}

/// The AI accounts on the bar, each with the limit that stands for it.
fn on_bar(st: &State) -> impl Iterator<Item = (&smooth_core::usage::Plan, smooth_core::usage::Window)> {
    let seats = smooth_core::usage::seats(&st.cfg.ai, &st.accounts);
    st.accounts.iter().zip(seats).filter(|x| x.1 == smooth_core::config::Seat::Bar).filter_map(|(p, _)| Some((p, p.main(st.cfg.ai.number, utc(st))?)))
}

pub fn percent(v: f32) -> String {
    format!("{}%", (v.clamp(0.0, 1.0) * 100.0).round() as u32)
}
pub fn load_color(c: &Palette, v: f32) -> Color {
    if v > 0.92 {
        c.bad
    } else if v > 0.8 {
        c.warn
    } else {
        c.text.alpha(0.92)
    }
}
/// The empty part next to it. That is all there is to see of a limit with nothing left, so it has to say so.
pub fn load_track(c: &Palette, v: f32) -> Color {
    if v > 0.8 {
        load_color(c, v).alpha(0.3)
    } else {
        c.track
    }
}
/// How far a limit is used, in words.
pub fn limit(ai: &Ai, used: f32) -> String {
    let p = percent(ai.shown(used / 100.0));
    match ai.count {
        Count::Left => tr("{} left").replace("{}", &p),
        Count::Used => p,
    }
}
pub fn speed(v: f64) -> String {
    format!("{}/s", bytes(v as u64))
}

/// How much of it is used, as a ring with the number inside.
fn gauge(f: &mut Flow, v: f32, usual: Color) {
    let c = f.c;
    f.gap(-3.0);
    f.add(32.0, |ui, r| {
        let col = if v > 0.8 { load_color(&c, v) } else { usual };
        ui.p.ring(r.cx(), r.cy(), 14.4, 3.0, v, col, c.track);
        let n = (v.clamp(0.0, 1.0) * 100.0).round() as u32;
        ui.center(&n.to_string(), r, if n > 99 { 9.0 } else { 11.0 }, 700, c.text);
    });
    f.gap(9.0);
}

pub fn sky_glyph(s: Sky, day: bool) -> &'static str {
    match s {
        Sky::Clear if day => "☀️",
        Sky::Clear => "🌙",
        Sky::Partly if day => "⛅",
        Sky::Partly | Sky::Cloudy => "☁️",
        Sky::Fog => "🌫️",
        Sky::Rain => "🌧️",
        Sky::Snow => "🌨️",
        Sky::Storm => "⛈️",
    }
}
pub fn degrees(st: &State, t: f32) -> String {
    let t = if st.cfg.weather.units == smooth_core::config::Units::Fahrenheit { t * 1.8 + 32.0 } else { t };
    format!("{}°", t.round() as i32)
}
pub fn net_glyph(st: &State) -> char {
    let n = &st.net;
    if n.name.is_empty() {
        g::OFFLINE
    } else if n.wireless {
        g::WIFI[n.bars.min(4) as usize]
    } else {
        g::ETHERNET
    }
}
pub fn volume_glyph(st: &State) -> char {
    let s = &st.sound;
    match (s.volume * 100.0) as u32 {
        _ if s.muted => g::MUTE,
        0 => g::VOLUME[0],
        1..=33 => g::VOLUME[1],
        34..=66 => g::VOLUME[2],
        _ => g::VOLUME[3],
    }
}
pub fn battery_glyph(b: &smooth_platform::power::Battery) -> char {
    let i = (b.percent as usize + 5) / 10;
    if b.plugged {
        g::CHARGING[i.min(10)]
    } else {
        g::BATTERY[i.min(10)]
    }
}

fn pinned_tray(st: &State) -> impl Iterator<Item = usize> + '_ {
    st.cfg.bar.tray_pins.iter().filter_map(|key| st.tray.iter().position(|t| t.available() && t.pin_key == *key))
}

fn tray(f: &mut Flow, st: &State, ctx: Ctx) {
    let pins: Vec<_> = pinned_tray(st).collect();
    if pins.is_empty() {
        return;
    }
    let slots = ((ctx.w * 0.18 / 32.0) as usize).max(2);
    let visible = if pins.len() > slots { slots - 1 } else { pins.len() };
    f.gap(5.0);
    for &i in &pins[..visible] {
        f.add(32.0, |ui, r| super::quick::tray_icon(ui, i, r.center(32.0, 32.0)));
    }
    if visible < pins.len() {
        f.add(36.0, |ui, r| {
            let q = r.center(36.0, 32.0);
            ui.center(&format!("+{}", pins.len() - visible), q, 12.0, 600, ui.c.dim);
            ui.spot(q, tr("In the background"), 11.0, Act::Open(What::Quick(Quick::Main)));
        });
    }
    f.gap(5.0);
}

fn island(f: &mut Flow, st: &State, ctx: Ctx, i: Island) {
    let c = f.c;
    let day = Date::of(st.now);
    match i {
        Island::Pill => return pill(f, st),
        Island::Apps => return apps(f, st, ctx),
        Island::Tray => return tray(f, st, ctx),
        Island::Status => {
            let joined = st.cfg.bar.joined();
            let pad = if joined { 12.0 } else { 9.0 };
            f.gap(if joined { 0.0 } else { 6.0 });
            let chunk = |f: &mut Flow, label: &str, detail: String, act: Act, draw: &mut dyn FnMut(&mut Flow)| {
                // What it stands on and the clickable area go under what is drawn, so measure it first.
                let mut m = Flow { ui: None, sh: f.sh, c, x: 0.0, h: f.h };
                draw(&mut m);
                if joined && f.x > 0.0 {
                    f.gap(5.0);
                }
                let r = rect(f.x, 0.0, m.x + 2.0 * pad, f.h);
                if let Some(ui) = &mut f.ui {
                    if joined {
                        ground(ui, r);
                    }
                    let (r, q) = if joined { (r, skin::cap_radius(st)) } else { (r.inset(0.0, 4.0), 16.0) };
                    let s = ui.spot(r, label, q, act);
                    s.alt = Act::Open(What::Menu(Menu::Bar));
                    s.detail = detail;
                }
                f.gap(pad);
                draw(f);
                f.gap(pad);
            };
            if let Some(w) = &st.weather {
                chunk(f, tr("Weather"), degrees(st, w.temp), Act::Toggle(What::Weather), &mut |f| {
                    f.text(sky_glyph(w.sky, w.day), 17.0, 400, c.text);
                    f.gap(6.0);
                    f.text(&degrees(st, w.temp), 14.0, 600, c.text);
                });
            }
            let now = format!("{}, {}", if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name }, percent(st.sound.volume));
            chunk(f, tr("Quick settings"), now, Act::Toggle(What::Quick(Quick::Main)), &mut |f| {
                if !st.in_use.microphone.is_empty() {
                    f.icon(g::MIC, 13.0, c.warn);
                    f.gap(7.0);
                }
                if !st.in_use.camera.is_empty() {
                    f.icon(g::CAMERA, 13.0, c.good);
                    f.gap(7.0);
                }
                f.icon(net_glyph(st), 15.0, if st.net.online { c.text } else { c.dim });
                f.gap(8.0);
                f.icon(volume_glyph(st), 15.0, if st.sound.muted { c.dim } else { c.text });
                if let Some(b) = &st.battery {
                    f.gap(8.0);
                    f.icon(battery_glyph(b), 17.0, if b.plugged { c.good } else if b.percent <= 15 { c.bad } else { c.text });
                    f.gap(3.0);
                    f.sized(&format!("{}%", b.percent), "88%", 12.5, 400, c.dim);
                }
            });
            let now = smooth_core::i18n::long_date(day) + ", " + &st.clock(minutes(st.now));
            chunk(f, tr("Calendar"), now, Act::Toggle(What::Calendar), &mut |f| {
                f.text(&day.d.to_string(), 19.0, 700, c.accent);
                f.gap(7.0);
                let (week, month) = (weekday_short(day.weekday()).trim_end_matches('.').to_string(), month_short(day.m));
                let w = f.sh.measure(&week, 11.0, 600, None).0.max(f.sh.measure(&month, 11.0, 400, None).0).ceil() + 1.0;
                f.add(w, |ui, r| {
                    ui.text(&week, rect(r.x, 6.0, r.w, 15.0), 11.0, 600, c.text);
                    ui.text(&month, rect(r.x, 20.0, r.w, 15.0), 11.0, 400, c.dim);
                });
                f.gap(12.0);
                f.sized(&st.clock(minutes(st.now)), &st.clock(20 * 60), 16.0, 600, c.text);
            });
            f.gap(if joined { 0.0 } else { 6.0 });
            return;
        }
        _ => {}
    }
    f.gap(12.0);
    match i {
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            gauge(f, v, rgb(if c.dark { 0x64d2ff } else { 0x007aff }));
            f.stack(&bytes(s.mem_used), &bytes(s.mem_total), tr("Memory"));
        }
        Island::Cpu => {
            let v = st.stats.cpu;
            gauge(f, v, c.text.alpha(0.92));
            if let Some(t) = st.stats.cpu_temp.filter(|_| st.cfg.bar.show_cpu_temp) {
                let w = f.sh.measure("88 °C", 13.0, 600, None).0.ceil() + 1.0;
                f.add(w, |ui, r| two(ui, r, (&format!("{t:.0} °C"), if t >= 85.0 { c.bad } else { c.text }), ("CPU", c.dim)));
                f.gap(9.0);
            }
            f.add(52.0, |ui, r| {
                let mut h: Vec<f32> = st.cpu.iter().copied().collect();
                while h.len() < 30 {
                    h.insert(0, 0.0);
                }
                ui.p.chart(rect(r.x, 11.0, r.w, r.h - 22.0), &h[h.len() - 30..], 1.6, load_color(&c, v), true);
            });
        }
        Island::Disk => {
            let d = st.stats.disks.first().cloned().unwrap_or_default();
            match st.cfg.bar.disk {
                DiskShows::Free => {
                    let v = if d.total > 0 { 1.0 - d.free as f32 / d.total as f32 } else { 0.0 };
                    gauge(f, v, c.good);
                    f.stack(&bytes(d.free), "", tr("free"));
                }
                DiskShows::Activity => {
                    gauge(f, d.busy, c.good);
                    f.stack(&format!("{}:", d.letter), "", tr("active"));
                }
            }
        }
        Island::Network => {
            let w = f.sh.measure("88.8 MB/s", 11.5, 600, None).0.ceil() + 1.0;
            f.add(16.0 + w, |ui, r| {
                for (glyph, v, y, col) in [('↓', st.stats.down, 5.0, c.good), ('↑', st.stats.up, 21.0, rgb(if c.dark { 0x64d2ff } else { 0x007aff }))] {
                    let mut line = rect(r.x, y, r.w, 16.0);
                    ui.text(&glyph.to_string(), line.cut_left(16.0), 12.5, 700, col);
                    ui.text(&speed(v), line, 11.5, 600, c.text);
                }
            });
        }
        Island::Ai => {
            let mut any = false;
            let cfg = &st.cfg.ai;
            if cfg.detail == Detail::Rings && on_bar(st).next().is_some() {
                // One small thing, quiet until a limit is nearly used up. The rest is a click away.
                f.x = (f.h - 24.0) / 2.0;
                f.add(24.0, |ui, r| {
                    for (i, (_, w)) in on_bar(st).take(3).enumerate() {
                        let v = w.used / 100.0;
                        ui.p.ring(r.cx(), r.cy(), 10.6 - 3.7 * i as f32, 2.3, cfg.shown(v), if v > 0.8 { load_color(&c, v) } else { c.dim }, load_track(&c, v));
                    }
                });
                f.x += (f.h - 24.0) / 2.0;
                return;
            }
            for (p, w) in on_bar(st) {
                let v = w.used / 100.0;
                let shown = cfg.shown(v);
                f.gap(if any { 12.0 } else { 0.0 });
                any = true;
                f.add(20.0, |ui, r| ui.p.ring(r.cx(), r.cy(), 8.5, 3.0, shown, load_color(&c, v), load_track(&c, v)));
                f.gap(7.0);
                if cfg.detail == Detail::Names {
                    f.stack(&percent(shown), "88%", &p.name);
                } else {
                    f.sized(&percent(shown), "88%", 13.0, 600, c.text);
                }
            }
            if !any {
                f.icon(g::BOLT, 14.0, c.dim);
                f.gap(7.0);
                f.text(tr("AI limits"), 12.5, 400, c.dim);
            }
        }
        Island::Github => {
            let today = st.github.iter().find(|d| d.0 == day).map_or(0, |d| d.2);
            f.stack(&today.to_string(), "", tr("today"));
            f.gap(10.0);
            for i in (0..7).rev() {
                let level = st.github.iter().find(|d| d.0 == day.add(-i)).map_or(0, |d| d.1);
                f.add(10.0, |ui, r| ui.p.fill(r.center(10.0, 10.0), 3.0, level_color(&c, level)));
                f.gap(if i > 0 { 3.0 } else { 0.0 });
            }
        }
        Island::ScreenTime => {
            for (id, _) in st.screen.top(day, 3) {
                f.add(20.0, |ui, r| ui.picture(&IconRef::App(id), r.center(20.0, 20.0)));
                f.gap(3.0);
            }
            f.gap(5.0);
            f.text(&span(st.screen.total(day)), 13.0, 600, c.text);
        }
        Island::Wallpaper => {
            f.x = 4.0;
            f.add(66.0, |ui, r| {
                let r = r.inset(0.0, 4.0);
                let q = (skin::cap_radius(st) - 4.0).min(r.h / 2.0);
                match &st.wallpaper {
                    Some(b) => ui.p.image(b, r, q, 1.0),
                    None => ui.p.fill(r, q, c.track),
                }
            });
            f.gap(4.0);
            return;
        }
        Island::Mullvad => {
            let on = st.wow.mullvad.get("state").and_then(|v| v.as_str()) == Some("connected");
            let col = if on { c.good } else { c.dim };
            f.icon(g::SHIELD, 14.5, col);
            f.gap(5.0);
            let txt = if on {
                st.wow.mullvad.get("country").and_then(|v| v.as_str()).unwrap_or("VPN")
            } else {
                "VPN"
            };
            f.text(txt, 12.5, 600, if on { c.text } else { c.dim });
        }
        Island::Phone => {
            let ip = &st.wow.iphone;
            if let Some(b) = ip.battery {
                let col = if ip.charging { c.good } else if b <= 20 { c.bad } else { c.text };
                f.add(16.0, |ui, r| crate::views::glyphs::devices(ui.p, r, 15.0, col, Some(b), ip.charging));
                f.gap(4.0);
                f.text(&format!("{b}%"), 12.5, 600, c.text);
            } else {
                f.add(16.0, |ui, r| crate::views::glyphs::devices(ui.p, r, 15.0, c.dim, None, false));
            }
        }
        Island::WorldClock => {
            let utc_now = smooth_platform::util::now();
            for (idx, wc) in st.cfg.top_island.world_clocks.iter().take(2).enumerate() {
                if idx > 0 {
                    f.gap(13.0);
                }
                let local_secs = utc_now + wc.offset_min as i64 * 60;
                let mins = minutes(local_secs);
                f.stack(&st.clock(mins), &st.clock(20 * 60), &wc.name);
            }
        }
        Island::Progress => {
            let d = Date::of(st.now);
            let day_frac = (minutes(st.now) as f32 / 1440.0).clamp(0.0, 1.0);
            let month_frac = (d.d as f32 / d.month_len().max(1) as f32).clamp(0.0, 1.0);
            let w = f.sh.measure(tr("Month"), 10.5, 600, None).0.max(f.sh.measure(tr("Day"), 10.5, 600, None).0).ceil() + 8.0;
            f.add(w + 56.0, |ui, r| {
                for (l, v, y, col) in [(tr("Day"), day_frac, 5.0, c.text.alpha(0.92)), (tr("Month"), month_frac, 21.0, c.accent)] {
                    let mut line = rect(r.x, y, r.w, 16.0);
                    ui.text(l, line.cut_left(w), 10.5, 600, c.dim);
                    let bar = rect(line.x, line.cy() - 2.0, line.w, 4.0);
                    ui.p.fill(bar, 2.0, c.track);
                    ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(4.0), 4.0), 2.0, col);
                }
            });
        }
        Island::Trash => {
            f.icon(g::DELETE, 16.0, c.text);
            f.gap(12.0);
            return;
        }
        Island::Desktop => {
            f.icon(g::SCREEN, 15.0, c.text);
            f.gap(12.0);
            return;
        }
        _ => {}
    }
    f.gap(12.0);
}

/// Seconds since 1970 in UTC; the state keeps local time.
pub fn utc(_: &State) -> i64 {
    smooth_platform::util::now()
}
pub fn level_color(c: &Palette, level: u8) -> Color {
    match level {
        0 => c.track,
        n => c.accent.alpha([0.35, 0.55, 0.78, 1.0][(n as usize - 1).min(3)]),
    }
}

fn apps(f: &mut Flow, st: &State, ctx: Ctx) {
    let c = f.c;
    let (icon, joined) = (st.cfg.bar.icon_size, st.cfg.bar.joined());
    f.gap(if joined { 0.0 } else { 5.0 });
    f.add(SLOT, |ui, r| {
        if joined {
            ground(ui, r);
        }
        let a = if joined { r } else { r.center(36.0, 32.0) };
        // The four squares fill their place, so they are drawn smaller than an icon.
        ui.out.sprites.push(Sprite { key: START.into(), r: a.center(icon * 0.86, icon * 0.86), draw: Drawn::Mark(st.cfg.bar.logo), magnify: true });
        let s = ui.spot(a, tr("Start"), if joined { skin::cap_radius(st) } else { 11.0 }, Act::Toggle(What::Start));
        s.alt = Act::Open(What::Menu(Menu::Power));
        s.pic = Some(START.into());
    });
    let tasks = st.tasks_on(ctx.monitor);
    let n = tasks.len().min(ctx.apps);
    if joined && !tasks.is_empty() {
        f.gap(5.0);
        let w = 8.0 + SLOT * (n + usize::from(n < tasks.len())) as f32;
        let r = rect(f.x, 0.0, w, f.h);
        if let Some(ui) = &mut f.ui {
            ground(ui, r);
        }
        f.gap(4.0);
    }
    // The tile of an app keeps its distance from the ground's round corners.
    let round = (skin::cap_radius(st) - 3.0).clamp(7.0, 13.0);
    for t in &tasks[..n] {
        f.add(SLOT, |ui, r| {
            let name = st.app_name(&t.id);
            let on = t.windows.contains(&st.active);
            let alert = st.alert(t);
            let open = if t.windows.is_empty() { String::new() } else { format!(", {}", plural(t.windows.len() as u64, "window", "windows", ["okno", "okna", "okien"])) };
            let tile = r.center(38.0, 34.0);
            if alert {
                ui.p.fill(tile, round, c.warn.alpha(0.32));
            } else if on {
                ui.p.fill(tile, round, c.raised);
                ui.p.stroke_blend(tile, round, 1.0, &Blend::down(Color::WHITE.alpha(if c.dark { 0.22 } else { 0.0 }), Color::WHITE.alpha(0.03)));
            }
            let s = ui.spot(tile, &format!("{name}{open}"), round, Act::App(t.id.clone()));
            s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
            s.tip = Some(name.clone());
            s.drag = Some(t.id.clone());
            s.pic = s.drag.clone();
            let icon = rect(r.cx() - icon / 2.0, r.cy() - icon / 2.0 - 1.0, icon, icon);
            let key = st.cfg.bar.icons.get(&t.id).unwrap_or(&t.id);
            let draw = match ui.st.icon(key) {
                Some(b) => Drawn::Icon(b, 1.0),
                None => Drawn::Letter(name),
            };
            ui.out.sprites.push(Sprite { key: t.id.clone(), r: icon, draw, magnify: true });
            if !t.windows.is_empty() && (st.cfg.bar.indicator != Indicator::Hidden || alert) {
                let w = if st.cfg.bar.indicator == Indicator::Dot {
                    4.0
                } else if on || alert {
                    16.0
                } else if t.windows.len() > 1 {
                    9.0
                } else {
                    4.0
                };
                let col = if alert {
                    c.warn
                } else if on {
                    c.accent
                } else {
                    c.dim
                };
                ui.out.sprites.push(Sprite { key: format!("dot:{}", t.id), r: rect(r.cx() - w / 2.0, r.bottom() - 5.0, w, 3.4), draw: Drawn::Dot(col), magnify: false });
            }
        });
    }
    if n < tasks.len() {
        f.add(SLOT, |ui, r| {
            let alert = tasks[n..].iter().any(|t| st.alert(t));
            ui.p.icon(g::MORE, r, 16.0, if alert { c.warn } else { c.dim });
            ui.spot(r.center(38.0, 34.0), tr("More apps"), round, Act::Toggle(What::Widget(Island::Apps)));
        });
    }
    f.gap(if joined && tasks.is_empty() { 0.0 } else if joined { 4.0 } else { 5.0 });
}

/// What an agent is up to.
pub fn doing(p: Phase) -> &'static str {
    match p {
        Phase::Question => tr("Waiting for your answer"),
        Phase::Approval => tr("Waiting for your permission"),
        Phase::Failed => tr("Stopped by an error"),
        Phase::Done => tr("Finished"),
        Phase::Working | Phase::Idle => tr("At work"),
    }
}
pub fn greeting(st: &State) -> String {
    let hello = match minutes(st.now) / 60 {
        5..=11 => tr("Good morning"),
        12..=17 => tr("Good afternoon"),
        18..=22 => tr("Good evening"),
        _ => tr("Good night"),
    };
    let name = if st.cfg.general.name.is_empty() { st.user.split(' ').next().unwrap_or("") } else { &st.cfg.general.name };
    if name.is_empty() {
        hello.into()
    } else {
        format!("{hello}, {name}")
    }
}
/// The colour of the album cover, if that is wanted and there is one.
pub fn music_color(st: &State) -> Color {
    st.lead().and_then(|p| p.cover.as_ref()?.2).filter(|_| st.cfg.look.album_colour).unwrap_or(st.pal.accent)
}

/// Where the picture of a screenshot sits in the pill.
pub fn shot_place(st: &State) -> Option<Rect> {
    let p = st.stash.get(st.shot?.id)?.picture?;
    let w = (SHOT_H * p.w as f32 / p.h.max(1) as f32).clamp(SHOT_H, 64.0).round();
    Some(rect(SHOT_GAP, (H - SHOT_H) / 2.0, w, SHOT_H))
}

fn pill(f: &mut Flow, st: &State) {
    let c = f.c;
    match st.pill() {
        Pill::Idle => {
            f.gap(18.0);
            f.add(8.0, |ui, r| ui.p.circle(r.cx(), r.cy(), 3.5, c.accent));
            f.gap(9.0);
            f.text(&greeting(st), 13.5, 600, c.text);
            f.gap(20.0);
        }
        Pill::Agents => {
            let list = st.busy_agents();
            let Some(a) = list.first() else { return };
            let waits = a.phase.waits();
            f.gap(11.0);
            f.add(26.0, |ui, r| match st.t3() {
                Some(a) => ui.picture(&IconRef::App(a.id.clone()), r.center(26.0, 26.0)),
                None => ui.p.icon(g::CODE, r, 16.0, c.dim),
            });
            f.gap(10.0);
            let n = list.len() as u64;
            let title = match n {
                1 => a.title.clone(),
                _ if waits => plural(n, "agent waits for you", "agents wait for you", ["agent czeka na Ciebie", "agenci czekają na Ciebie", "agentów czeka na Ciebie"]),
                _ => plural(n, "agent at work", "agents at work", ["agent pracuje", "agenci pracują", "agentów pracuje"]),
            };
            let w = f.sh.measure(&title, 13.0, 600, None).0.ceil() + 2.0;
            f.add(w.clamp(60.0, 230.0), |ui, r| {
                if n > 1 {
                    return ui.text(&title, r, 13.0, 600, if waits { c.warn } else { c.text });
                }
                ui.text(&title, rect(r.x, 4.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(doing(a.phase), rect(r.x, 21.0, r.w, 16.0), 11.5, 400, if waits { c.warn } else { c.dim });
            });
            f.gap(18.0);
        }
        Pill::Media => {
            let Some((p, s)) = st.lead().and_then(|p| Some((p, super::playing::song_of(st, p.track.key)?))) else { return };
            // Of a broadcast it matters who it is; what it is called today is often only a row of signs.
            let (title, under) = match s.kind {
                MediaKind::Live if !s.artist.is_empty() => (s.artist.to_string(), s.place_and_kind(st)),
                MediaKind::Music if !s.artist.is_empty() => (s.title.to_string(), s.artist.to_string()),
                MediaKind::Video if !s.artist.is_empty() => (s.title.to_string(), format!("{} · {}", s.artist, s.place(st))),
                MediaKind::Music => (s.title.to_string(), String::new()),
                _ => (s.title.to_string(), s.place_and_kind(st)),
            };
            let live = s.live();
            f.gap(5.0);
            f.add(32.0, |ui, r| {
                let r = r.center(32.0, 32.0);
                match &p.cover {
                    Some(k) => ui.p.image(&k.1, r, if live { 16.0 } else { (skin::cap_radius(st) - 5.0).clamp(6.0, 12.0) }, 1.0),
                    None => ui.picture(&IconRef::App(st.player_app(&p.track.app)), r),
                }
            });
            f.gap(10.0);
            let w = f.sh.measure(&title, 13.0, 600, None).0.max(f.sh.measure(&under, 11.5, 400, None).0).ceil() + 2.0;
            let shown = w.clamp(60.0, 210.0);
            f.add(shown, |ui, r| {
                let full = ui.p.measure(&title, 13.0, 600);
                let (first, second) = if under.is_empty() { (r, None) } else { (rect(r.x, 4.0, r.w, 18.0), Some(rect(r.x, 21.0, r.w, 16.0))) };
                let style = Ui::style(13.0, 600, c.text, Align::Left);
                if full > r.w && st.cfg.look.marquee && st.look.animations {
                    ui.out.marquee = Some((first, title.clone(), style));
                } else {
                    ui.p.text(&title, first, style);
                }
                if let Some(a) = second {
                    ui.text(&under, a, 11.5, 400, c.dim);
                }
            });
            f.gap(14.0);
            f.add(26.0, |ui, r| ui.out.wave = Some((r.center(26.0, 20.0), music_color(st))));
            f.gap(16.0);
        }
        Pill::Timer => {
            let Some(t) = &st.timer else { return };
            let left = t.left().as_secs_f32();
            f.gap(10.0);
            f.add(28.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 12.0, 3.0, left / t.total.max(1) as f32, c.accent, c.track);
                ui.p.icon(if t.focus { g::FOCUS } else { g::TIMER }, r, 11.0, c.dim);
            });
            f.gap(10.0);
            f.sized(&countdown(left.ceil() as i64), &countdown(t.total), 15.0, 600, c.text);
            f.gap(8.0);
            f.text(
                if t.paused.is_some() {
                    tr("Paused")
                } else if t.focus {
                    tr("Focus")
                } else {
                    tr("Timer")
                },
                12.5,
                400,
                c.dim,
            );
            f.gap(10.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
                ui.icon_button(r, gl, l, Act::TimerPause);
            });
            f.gap(8.0);
        }
        Pill::Toast => {
            let Some(Toast { note: n, .. }) = &st.toast else { return };
            f.gap(16.0);
            f.add(32.0, |ui, r| match smooth_core::color::Color::parse(&n.body) {
                _ if !n.aumid.is_empty() || n.face.is_some() => ui.sender(n, r.center(34.0, 34.0)),
                Some(picked) => ui.p.fill(r.center(30.0, 30.0), 9.0, picked),
                None if n.app == smooth_core::APP => super::welcome::mark(ui, r.center(26.0, 26.0)),
                None => ui.p.icon(g::BELL, r, 20.0, c.dim),
            });
            f.gap(13.0);
            let body = n.body.replace('\n', " · ");
            let w = f.sh.measure(&n.title, 13.5, 600, None).0.max(f.sh.measure(&body, 12.5, 400, None).0).clamp(150.0, 330.0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(if n.title.is_empty() { &n.app } else { &n.title }, rect(r.x, 11.0, r.w, 20.0), 13.5, 600, c.text);
                ui.text(if body.is_empty() { &n.app } else { &body }, rect(r.x, 31.0, r.w, 18.0), 12.5, 400, c.dim);
            });
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                ui.icon_button(r.center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
            });
            f.gap(12.0);
        }
        Pill::Shot => {
            let Some((shot, item, place)) = st.shot.and_then(|s| Some((s, st.stash.get(s.id)?, shot_place(st)?))) else { return };
            f.gap(SHOT_GAP);
            f.add(place.w, |ui, r| {
                let r = r.center(place.w, place.h);
                match item.face().and_then(|p| st.icon(&format!("{}{p}", crate::icons::BIG))) {
                    Some(b) if !shot.away => {
                        ui.p.image(&b, r, SHOT_ROUND, 1.0);
                        ui.p.stroke(r, SHOT_ROUND, 1.0, c.line);
                    }
                    // Its place, until it is there.
                    _ => ui.p.fill(r, SHOT_ROUND, c.track),
                }
            });
            f.gap(11.0);
            let (title, sub) = (tr("Screenshot"), tr("Drag it anywhere"));
            let w = f.sh.measure(title, 13.0, 600, None).0.max(f.sh.measure(sub, 11.5, 400, None).0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(title, rect(r.x, 4.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(sub, rect(r.x, 21.0, r.w, 16.0), 11.5, 400, c.dim);
            });
            f.gap(20.0);
        }
        Pill::Code => {
            let Some(k) = &st.code else { return };
            f.gap(18.0);
            f.icon(g::KEY, 14.0, c.dim);
            f.gap(9.0);
            f.text(&spaced(&k.digits), 16.0, 600, c.text);
            f.gap(10.0);
            f.icon(if k.copied { g::CHECK } else { g::COPY }, 14.0, if k.copied { c.good } else { c.dim });
            f.gap(18.0);
        }
        Pill::Volume => {
            let v = if st.sound.muted { 0.0 } else { st.sound.volume };
            f.gap(16.0);
            f.icon(volume_glyph(st), 16.0, c.text);
            f.gap(12.0);
            f.add(130.0, |ui, r| {
                let b = rect(r.x, r.cy() - 3.0, r.w, 6.0);
                ui.p.fill(b, 3.0, c.track);
                ui.p.fill(rect(b.x, b.y, (b.w * v).max(if v > 0.0 { 6.0 } else { 0.0 }), b.h), 3.0, c.text);
            });
            f.gap(12.0);
            f.sized(&percent(v), "100%", 13.0, 600, c.text);
            f.gap(16.0);
        }
        Pill::Next(i) => {
            let e = &st.events[i];
            let min = (e.start - st.now + 59) / 60;
            f.gap(16.0);
            f.icon(g::CALENDAR, 15.0, c.accent);
            f.gap(10.0);
            let w = f.sh.measure(&e.title, 13.0, 600, None).0.min(210.0).ceil() + 1.0;
            f.add(w, |ui, r| ui.text(&e.title, r, 13.0, 600, c.text));
            f.gap(8.0);
            f.text(&if min > 0 { format!("{} {min} min", tr("in")) } else { tr("now").to_string() }, 12.5, 400, c.dim);
            f.gap(18.0);
        }
    }
}

/// `482913` → `482 913`.
pub fn spaced(d: &str) -> String {
    let n = d.chars().count();
    if n < 5 || d.contains(['-', ' ']) {
        return d.into();
    }
    d.chars().take(n / 2).chain([' ']).chain(d.chars().skip(n / 2)).collect()
}

/// A one-time code from a notification.
pub fn code(ui: &mut Ui) {
    let Some(k) = &ui.st.code else { return };
    let c = ui.c;
    let mut a = ui.p.area().inset(22.0, 20.0);
    let mut head = a.cut_top(22.0);
    ui.icon_button(head.cut_right(24.0), g::CLOSE, tr("Close"), Act::Close);
    ui.p.icon(g::KEY, head.cut_left(18.0), 14.0, c.dim);
    head.cut_left(8.0);
    ui.text(&format!("{} {}", tr("Code from"), k.from), head, 13.0, 400, c.dim);
    a.cut_top(16.0);
    let row = a.cut_top(60.0);
    let n = k.digits.chars().count();
    let half = if n >= 5 { n / 2 } else { n };
    let (w, gap, mid) = (((row.w - 16.0) / n as f32 - 6.0).min(48.0), 6.0, 14.0);
    let total = n as f32 * w + (n as f32 - 1.0) * gap + if half < n { mid - gap } else { 0.0 };
    let mut x = row.cx() - total / 2.0;
    for (i, ch) in k.digits.chars().enumerate() {
        let r = rect(x, row.y, w, row.h);
        ui.p.fill(r, 13.0, if k.copied { c.good.alpha(0.22) } else { c.card });
        ui.center(&ch.to_string(), r, 28.0, 600, if k.copied { c.good } else { c.text });
        x += w + if i + 1 == half { mid } else { gap };
    }
    let b = a.cut_bottom(38.0);
    let (gl, l) = if k.copied { (g::CHECK, tr("Copied")) } else { (g::COPY, tr("Copy")) };
    ui.button(b, Some(gl), l, if k.copied { Kind::Normal } else { Kind::Primary }, Act::CopyCode);
}

#[cfg(test)]
mod tests {
    #[test]
    fn codes_are_split_in_half() {
        assert_eq!(super::spaced("482913"), "482 913");
        assert_eq!(super::spaced("1234"), "1234");
        assert_eq!(super::spaced("AB-12-CD"), "AB-12-CD");
    }
}

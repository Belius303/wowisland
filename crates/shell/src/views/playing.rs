//! How something that plays is told about: a song, a video or a broadcast, from an app, a site or our own player.
use super::island::{mark, Mark, RED};
use crate::playing::OWN;
use crate::state::*;
use crate::ui::*;
use smooth_compose::Bitmap;
use smooth_core::color::{rgb, Color};
use smooth_core::i18n::tr;
use smooth_core::media::{Kind as MediaKind, Site};
use smooth_core::{rect, Rect};
use smooth_platform::media::{Button, Cmd};
use std::rc::Rc;

pub struct Song<'a> {
    pub key: u64,
    pub title: &'a str,
    pub artist: &'a str,
    pub app: &'a str,
    pub kind: MediaKind,
    pub site: Option<Site>,
    pub playing: bool,
    pub now: f64,
    /// 0 for a broadcast.
    pub duration: f64,
    pub cover: Option<&'a Rc<Bitmap>>,
    pub tint: Option<Color>,
    pub can_prev: bool,
    pub can_next: bool,
    pub can_seek: bool,
}

/// One of those that play, by its key.
pub fn song_of(st: &State, key: u64) -> Option<Song<'_>> {
    if key == OWN {
        let l = st.wow.local_live.as_ref()?;
        let c = st.wow.local_cover.as_ref();
        return Some(Song {
            key,
            title: &l.title,
            artist: if l.artist.is_empty() { &l.album } else { &l.artist },
            app: "",
            kind: MediaKind::Music,
            site: None,
            playing: l.playing,
            now: l.now(),
            duration: l.duration,
            cover: c.map(|c| &c.1),
            tint: c.and_then(|c| c.2),
            can_prev: true,
            can_next: true,
            can_seek: true,
        });
    }
    let p = st.media.heard(key)?;
    let t = &p.track;
    Some(Song {
        key,
        title: &t.title,
        artist: t.artist.strip_suffix(" - Topic").unwrap_or(&t.artist),
        app: &t.app,
        kind: p.kind,
        site: p.site,
        playing: t.playing,
        now: t.now(),
        duration: t.duration,
        cover: p.cover.as_ref().map(|c| &c.1),
        tint: p.cover.as_ref().and_then(|c| c.2),
        can_prev: t.can_prev,
        can_next: t.can_next,
        can_seek: t.can_seek,
    })
}
/// What stands in front.
pub fn song(st: &State) -> Option<Song<'_>> {
    song_of(st, *st.media.order.first()?)
}

impl Song<'_> {
    pub fn own(&self) -> bool {
        self.key == OWN
    }
    pub fn live(&self) -> bool {
        self.kind == MediaKind::Live
    }
    fn act(&self, own: &'static str, button: Button) -> Act {
        if self.own() {
            Act::Wow(WowAct::LocalControl(own))
        } else {
            Act::Media(Cmd::Press(self.key, button))
        }
    }
    pub fn prev(&self) -> Option<Act> {
        self.can_prev.then(|| self.act("prev", Button::Previous))
    }
    pub fn toggle(&self) -> Act {
        self.act("play_pause", if self.playing { Button::Pause } else { Button::Play })
    }
    pub fn next(&self) -> Option<Act> {
        self.can_next.then(|| self.act("next", Button::Next))
    }
    /// The site or the app.
    pub fn place(&self, st: &State) -> String {
        match self.site {
            _ if self.own() => tr("My music").into(),
            Some(s) => s.name().into(),
            None => st.player_name(self.app),
        }
    }
    /// The same with what it is, where that is not clear: `YouTube · Video`.
    pub fn place_and_kind(&self, st: &State) -> String {
        let place = self.place(st);
        let kind = match self.kind {
            MediaKind::Live => tr("Live"),
            MediaKind::Video => tr("Video"),
            MediaKind::Music if self.site.is_some_and(|s| !s.music()) => tr("Music"),
            MediaKind::Music => return place,
        };
        format!("{place} · {kind}")
    }
    /// The one line there is room for: who it is that broadcasts, or what the song or the video is called.
    pub fn line(&self) -> String {
        match self.kind {
            MediaKind::Live if !self.artist.is_empty() => self.artist.into(),
            MediaKind::Music if !self.artist.is_empty() => format!("{} — {}", self.title, self.artist),
            _ => self.title.into(),
        }
    }
}

pub fn cover(ui: &Ui, s: &Song, r: Rect, radius: f32) {
    match s.cover {
        Some(b) => ui.p.image(b, r, radius, 1.0),
        None => {
            ui.p.fill(r, radius, ui.c.track);
            match s.kind {
                MediaKind::Music => mark(ui, Mark::Music, r, r.h * 0.5, ui.c.dim, ui.c.solid),
                _ => ui.p.icon(g::PLAY, r, r.h * 0.4, ui.c.dim),
            }
        }
    }
}

pub const BADGE: f32 = 17.0;
/// How wide the word for a broadcast is.
pub fn badge_width(sh: &smooth_compose::painter::Shared) -> f32 {
    sh.measure(&tr("LIVE").to_uppercase(), 9.5, 700, None).0.ceil() + 13.0
}
/// The red word that everyone knows from broadcasts; grey when it is paused.
pub fn badge(ui: &Ui, r: Rect, on: bool) {
    let r = r.center(badge_width(ui.p.shared()), BADGE);
    ui.p.fill(r, 5.5, if on { rgb(RED) } else { ui.c.track });
    ui.center(&tr("LIVE").to_uppercase(), r, 9.5, 700, if on { Color::WHITE } else { ui.c.dim });
}

pub const ROW: f32 = 46.0;
/// One of those that play, in a line. A click puts it in front, or does `act`.
pub fn row(ui: &mut Ui, r: Rect, key: u64, act: Option<Act>) {
    let (st, c) = (ui.st, ui.c);
    let Some(s) = song_of(st, key) else { return };
    ui.p.fill(r, 14.0, c.card);
    let what = s.place_and_kind(st);
    ui.spot(r, &format!("{}: {}", what, s.line()), 14.0, act.unwrap_or(Act::Wow(WowAct::Follow(key))));
    let mut q = r.inset(8.0, 0.0);
    cover(ui, &s, q.cut_left(30.0).center(30.0, 30.0), if s.live() { 15.0 } else { 7.5 });
    q.cut_left(10.0);
    let button = |ui: &mut Ui, q: &mut Rect, glyph: char, label: &str, act: Act| {
        ui.icon_button(q.cut_right(30.0).center(28.0, 28.0), glyph, label, act).tip = Some(label.into());
    };
    if let Some(a) = s.next() {
        button(ui, &mut q, g::NEXT, tr("Next"), a);
    }
    button(ui, &mut q, if s.playing { g::PAUSE } else { g::PLAY }, if s.playing { tr("Pause") } else { tr("Play") }, s.toggle());
    q.cut_right(6.0);
    if s.live() {
        badge(ui, q.cut_right(badge_width(ui.p.shared())), s.playing);
        q.cut_right(8.0);
    } else if s.playing {
        still_wave(ui, q.cut_right(16.0).center(14.0, 12.0), s.tint.unwrap_or(c.accent));
        q.cut_right(8.0);
    }
    let (first, second) = match s.kind {
        MediaKind::Live if !s.artist.is_empty() => (s.artist, format!("{} · {}", s.place(st), s.title)),
        _ if s.artist.is_empty() => (s.title, what),
        _ => (s.title, format!("{} · {}", s.artist, if s.kind == MediaKind::Video { what } else { s.place(st) })),
    };
    ui.text(first, rect(q.x, q.cy() - 16.5, q.w, 17.0), 13.0, 600, if s.playing { c.text } else { c.dim });
    ui.text(&second, rect(q.x, q.cy() + 0.5, q.w, 15.0), 11.5, 400, c.dim);
}
/// Only one wave moves with the sound; the others say that something plays there too.
fn still_wave(ui: &Ui, r: Rect, col: Color) {
    let col = super::island::ink(ui, col);
    for (i, h) in [0.5, 1.0, 0.68, 0.36].into_iter().enumerate() {
        let w = r.w / 4.0;
        ui.p.fill(rect(r.x + w * i as f32 + w * 0.15, r.cy() - r.h * h / 2.0, w * 0.66, r.h * h), w * 0.33, col);
    }
}
/// The others that belong in a list under the first one: all that make a sound, and a few that are paused.
pub fn others(st: &State, first: u64, most: usize) -> Vec<u64> {
    st.media.order.iter().copied().filter(|k| *k != first).take(most).collect()
}

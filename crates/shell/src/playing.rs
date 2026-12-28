//! What plays, all of it side by side: songs in apps, broadcasts and videos in the browser, and our own player.
use crate::state::State;
use smooth_compose::Bitmap;
use smooth_core::color::Color;
use smooth_core::media::{about, browser, opaque, Facts, Kind, Offer, Site, Stage};
use smooth_core::tasks::media_owner;
use smooth_platform::image::Pixels;
use smooth_platform::media::Track;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

pub type Picture = (Arc<Pixels>, Rc<Bitmap>, Option<Color>);

/// Our own player has this key. Those of the others begin at 1.
pub const OWN: u64 = 0;

/// Something that an app or a site plays.
#[derive(Clone)]
pub struct Playing {
    pub track: Track,
    pub kind: Kind,
    pub site: Option<Site>,
    pub cover: Option<Picture>,
    /// Words were found for it.
    sung: bool,
}
impl Playing {
    fn facts(&self) -> Facts<'_> {
        let t = &self.track;
        Facts {
            app: &t.app,
            browser: browser(&t.app),
            site: self.site,
            title: &t.title,
            artist: &t.artist,
            album: &t.album,
            duration: t.duration,
            endless: t.endless,
            video: t.video,
            wide: t.cover.as_ref().is_some_and(|c| c.w * 5 > c.h * 6),
            sung: self.sung,
        }
    }
    /// Whether to look for its words.
    pub fn may_be_sung(&self) -> bool {
        self.facts().may_be_sung()
    }
}

/// What was found out about something, for the time when its tab is no longer in view.
struct Known {
    app: String,
    title: String,
    artist: String,
    site: Option<Site>,
    sung: bool,
}
impl Known {
    fn is(&self, t: &Track) -> bool {
        (&self.app, &self.title, &self.artist) == (&t.app, &t.title, &t.artist)
    }
}

pub struct Media {
    /// Everything that apps and sites play.
    pub all: Vec<Playing>,
    /// The keys of all that plays: what stands in front first, then whatever makes a sound, then what is paused.
    pub order: Vec<u64>,
    stage: Stage,
    known: VecDeque<Known>,
    born: Instant,
}
impl Default for Media {
    fn default() -> Self {
        Media { all: vec![], order: vec![], stage: Stage::default(), known: VecDeque::new(), born: Instant::now() }
    }
}
impl Media {
    /// Windows has told what plays now.
    pub fn hear(&mut self, now: Vec<Track>) {
        let old = std::mem::take(&mut self.all);
        for track in now {
            let was = old.iter().find(|p| p.track.key == track.key);
            let cover = track.cover.as_ref().map(|p| {
                let same = old.iter().filter_map(|o| o.cover.as_ref()).find(|c| Arc::ptr_eq(&c.0, p)).cloned();
                same.unwrap_or_else(|| (p.clone(), Bitmap::new(p.w, p.h, p.bgra.clone()), smooth_core::color::accent(&p.rgba())))
            });
            let known = self.known.iter().find(|k| k.is(&track));
            // The next video of a site is on that site too, until its window says otherwise.
            let site = known.map_or_else(|| was.and_then(|w| w.site).filter(|s| browser(&track.app) && (!s.streams() || track.endless)), |k| k.site);
            let mut p = Playing { sung: known.is_some_and(|k| k.sung), kind: Kind::Music, site, cover, track };
            p.kind = p.facts().kind();
            self.all.push(p);
        }
    }
    fn learn(&mut self, key: u64, f: impl FnOnce(&mut Known)) -> bool {
        let Some(p) = self.all.iter_mut().find(|p| p.track.key == key) else { return false };
        let t = &p.track;
        let mut k = match self.known.iter().position(|k| k.is(t)).and_then(|i| self.known.remove(i)) {
            Some(k) => k,
            None => Known { app: t.app.clone(), title: t.title.clone(), artist: t.artist.clone(), site: p.site, sung: p.sung },
        };
        f(&mut k);
        let was = (p.kind, p.site);
        (p.site, p.sung) = (k.site, k.sung);
        p.kind = p.facts().kind();
        let new = was != (p.kind, p.site);
        self.known.push_front(k);
        self.known.truncate(60);
        new
    }
    /// Words were found for it. Returns whether that makes it something else.
    pub fn sung(&mut self, key: u64) -> bool {
        self.learn(key, |k| k.sung = true)
    }
    /// Find out by the titles of the browser windows on which sites things play. Returns whether anything is new.
    pub fn look<'a>(&mut self, windows: impl Iterator<Item = &'a str> + Clone) -> bool {
        let mut found = vec![];
        for p in self.all.iter().filter(|p| browser(&p.track.app)) {
            let t = &p.track;
            // A window that is called the same goes before one that only names who plays.
            let best = windows.clone().map(|w| (about(w, &t.title, &t.artist), w)).filter(|(sure, w)| *sure == 2 || *sure == 1 && Site::of_title(w).is_some()).max_by_key(|(sure, w)| (*sure, Site::of_title(w).is_some()));
            if let Some((_, w)) = best {
                found.push((t.key, Site::of_title(w)));
            }
        }
        found.into_iter().fold(false, |new, (key, site)| self.learn(key, |k| k.site = site) || new)
    }
    /// Something plays in a browser and nobody knows where.
    pub fn in_doubt(&self) -> bool {
        self.all.iter().any(|p| p.track.playing && p.site.is_none() && browser(&p.track.app) && !self.known.iter().any(|k| k.is(&p.track)))
    }
    pub fn heard(&self, key: u64) -> Option<&Playing> {
        self.all.iter().find(|p| p.track.key == key)
    }
    /// Names that stay the same when a player comes back.
    fn names(&self) -> Vec<String> {
        self.all.iter().enumerate().map(|(i, p)| format!("{}#{}", p.track.app, self.all[..i].iter().filter(|o| o.track.app == p.track.app).count())).collect()
    }
}

impl State {
    /// Put what plays in order. Returns in how many seconds the order may change by itself.
    pub fn arrange(&mut self) -> Option<f64> {
        let names = self.media.names();
        let (mut keys, mut offers) = (vec![], vec![]);
        if let Some(l) = &self.wow.local_live {
            keys.push(OWN);
            offers.push(Offer { id: "", playing: l.playing, music: true, current: false });
        }
        for (p, id) in self.media.all.iter().zip(&names) {
            keys.push(p.track.key);
            offers.push(Offer { id, playing: p.track.playing, music: p.kind == Kind::Music, current: p.track.current });
        }
        let now = self.media.born.elapsed().as_secs_f64();
        let (front, again) = self.media.stage.front(&offers, now);
        let mut rest: Vec<usize> = (0..keys.len()).filter(|i| Some(*i) != front).collect();
        rest.sort_by_key(|i| (!offers[*i].playing, !offers[*i].music));
        self.media.order = front.into_iter().chain(rest).map(|i| keys[i]).collect();
        again
    }
    /// The user wants this one in front.
    pub fn follow(&mut self, key: u64) {
        let names = self.media.names();
        let id = if key == OWN { Some("") } else { self.media.all.iter().zip(&names).find(|(p, _)| p.track.key == key).map(|(_, n)| n.as_str()) };
        if let Some(id) = id {
            self.media.stage.choose(id, self.media.born.elapsed().as_secs_f64());
        }
    }
    /// The first that is not our own.
    pub fn lead(&self) -> Option<&Playing> {
        self.media.order.iter().find_map(|k| self.media.heard(*k))
    }
    pub fn lead_mut(&mut self) -> Option<&mut Playing> {
        let key = self.lead()?.track.key;
        self.media.all.iter_mut().find(|p| p.track.key == key)
    }
    pub fn sounds(&self, key: u64) -> bool {
        if key == OWN {
            self.wow.local_live.as_ref().is_some_and(|l| l.playing)
        } else {
            self.media.heard(key).is_some_and(|p| p.track.playing)
        }
    }
    pub fn anything_plays(&self) -> bool {
        self.media.order.iter().any(|k| self.sounds(*k))
    }
    /// Where what stands in front is, in seconds, and whether it goes on.
    pub fn front_at(&self) -> Option<(f64, bool)> {
        match *self.media.order.first()? {
            OWN => self.wow.local_live.as_ref().map(|l| (l.now(), l.playing)),
            k => self.media.heard(k).map(|p| (p.track.now(), p.track.playing)),
        }
    }
    /// The colour of a cover.
    pub fn colour_of(&self, key: u64) -> Option<Color> {
        if key == OWN {
            self.wow.local_cover.as_ref().and_then(|c| c.2)
        } else {
            self.media.heard(key)?.cover.as_ref()?.2
        }
    }
    /// The app a player belongs to, as the bar knows it. Browsers tell Windows only a number.
    pub fn player_app(&self, app: &str) -> String {
        let windows = self.wins.iter().filter_map(|w| Some((self.owner.get(&w.hwnd)?.as_str(), w.aumid.as_str(), w.exe.as_str())));
        if let Some(id) = media_owner(app, windows) {
            return id.into();
        }
        if opaque(app) {
            // One made of Firefox. If there is only one of them, it is that.
            let named = |exe: &str| ["chrome", "msedge", "brave", "opera", "vivaldi"].iter().any(|c| exe.to_lowercase().contains(c));
            let all: Vec<_> = self.wins.iter().filter(|w| browser(&w.exe) && !named(&w.exe)).filter_map(|w| self.owner.get(&w.hwnd)).collect();
            if let Some(first) = all.first().filter(|f| all.iter().all(|o| o == *f)) {
                return first.to_string();
            }
        }
        app.into()
    }
    /// The program behind a player, for its volume.
    pub fn player_exe(&self, app: &str) -> Option<&str> {
        let id = self.player_app(app);
        self.wins.iter().find(|w| self.owner.get(&w.hwnd).is_some_and(|o| *o == id) && !w.exe.is_empty()).map(|w| w.exe.as_str())
    }
    pub fn player_name(&self, app: &str) -> String {
        let id = self.player_app(app);
        if opaque(&id) {
            return smooth_core::i18n::tr("Browser").into();
        }
        self.app_name(&id)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::state::{CompactActivity, LocalLive};

    pub fn track(key: u64, app: &str, title: &str, artist: &str, duration: f64) -> Track {
        Track {
            key,
            app: app.into(),
            title: title.into(),
            artist: artist.into(),
            album: String::new(),
            cover: None,
            playing: true,
            position: 30.0,
            duration,
            at: Instant::now(),
            can_next: false,
            can_prev: false,
            can_seek: duration > 0.0,
            endless: duration <= 0.0,
            video: false,
            current: false,
        }
    }
    fn state() -> State {
        State::new(Default::default(), smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, french: false, accent: None })
    }
    const ZEN: &str = "F0DC299D809B9700";
    fn stream() -> Track {
        Track { current: true, ..track(2, ZEN, "BONJOUUUUR 😊 | !Appli !LT #265", "MasterSnakou", 0.0) }
    }
    fn song() -> Track {
        track(1, "spotifast.exe", "Sur ma route", "Black M", 252.0)
    }

    #[test]
    fn a_song_and_a_broadcast_are_both_there() {
        let mut st = state();
        st.media.hear(vec![song(), stream()]);
        assert_eq!(st.arrange(), None);
        assert_eq!(st.media.order, [1, 2], "the song first, though Windows looks at the browser");
        assert_eq!(st.media.all.iter().map(|p| p.kind).collect::<Vec<_>>(), [Kind::Music, Kind::Live]);
        assert_eq!(st.compact_activities(), [CompactActivity::Media, CompactActivity::Media2]);
        // The song ends: after a moment the broadcast is what plays, and there is no second one.
        st.media.hear(vec![Track { playing: false, ..song() }, stream()]);
        assert!(st.arrange().is_some_and(|s| s > 5.0));
        assert_eq!(st.media.order, [1, 2]);
        assert_eq!(st.compact_activities(), [CompactActivity::Media, CompactActivity::Media2]);
    }
    #[test]
    fn one_can_be_chosen() {
        let mut st = state();
        st.media.hear(vec![song(), stream()]);
        st.arrange();
        st.follow(2);
        st.arrange();
        assert_eq!(st.media.order, [2, 1]);
        assert_eq!(st.lead().unwrap().track.key, 2);
        // Windows gives the same players new numbers.
        st.media.hear(vec![Track { key: 7, ..song() }, Track { key: 8, ..stream() }]);
        st.arrange();
        assert_eq!(st.media.order, [8, 7]);
    }
    #[test]
    fn our_own_player_stands_among_them() {
        let mut st = state();
        let live = |playing| LocalLive { track_id: "a".into(), title: "A".into(), artist: "B".into(), album: String::new(), playing, position: 0.0, duration: 200.0, at: Instant::now(), shuffle: false, repeat: 0 };
        st.wow.local_live = Some(live(true));
        st.media.hear(vec![stream()]);
        st.arrange();
        assert!(st.local_music_active() && st.anything_plays());
        assert_eq!(st.media.order, [OWN, 2]);
        assert_eq!(st.lead().unwrap().track.key, 2);
        st.wow.local_live = None;
        st.arrange();
        assert!(!st.local_music_active());
        assert_eq!(st.media.order, [2]);
    }
    #[test]
    fn windows_tell_the_site_and_it_is_remembered() {
        let mut st = state();
        let video = || track(3, ZEN, "Une journée normale", "Squeezie", 900.0);
        st.media.hear(vec![video(), song()]);
        assert!(st.media.in_doubt());
        assert!(st.media.look(["Spotifast", "Une journée normale - YouTube — Zen Browser"].into_iter()));
        assert_eq!((st.media.all[0].site, st.media.all[0].kind), (Some(Site::YouTube), Kind::Video));
        assert!(!st.media.in_doubt());
        // Another tab in front: nothing new, and nothing forgotten.
        assert!(!st.media.look(["Spotifast", "Some article — Zen Browser"].into_iter()));
        st.media.hear(vec![stream()]);
        assert!(st.media.look(["MasterSnakou - Twitch — Zen Browser"].into_iter()));
        st.media.hear(vec![video()]);
        assert_eq!(st.media.all[0].site, Some(Site::YouTube));
        // The one after it, before its window is looked at.
        st.media.hear(vec![track(3, ZEN, "Une autre", "Squeezie", 700.0)]);
        assert_eq!(st.media.all[0].site, Some(Site::YouTube));
        assert!(st.media.in_doubt() || st.media.all[0].site.is_some());
    }
    #[test]
    fn found_words_make_a_song_of_a_video() {
        let mut st = state();
        st.media.hear(vec![track(3, ZEN, "Black M - Sur ma route", "Une chaîne", 254.0)]);
        st.media.look(["Black M - Sur ma route - YouTube"].into_iter());
        assert_eq!(st.media.all[0].kind, Kind::Video);
        assert!(st.media.all[0].may_be_sung());
        assert!(st.media.sung(3));
        assert_eq!(st.media.all[0].kind, Kind::Music);
    }
}

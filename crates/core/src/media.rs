//! What kind of thing plays, which site it plays on, and which of several is told about first.
//!
//! Windows says who plays and what it is called, but calls everything a browser plays "music". The rest is
//! found out here: a broadcast has no end, the window with the tab names the site, and songs look like songs.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Music,
    Video,
    /// A broadcast that goes on now.
    Live,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Site {
    YouTube,
    YouTubeMusic,
    Twitch,
    Kick,
    Spotify,
    SoundCloud,
    Deezer,
    AppleMusic,
    Tidal,
    Qobuz,
    AmazonMusic,
    Bandcamp,
    Netflix,
    PrimeVideo,
    DisneyPlus,
    Crunchyroll,
    Dailymotion,
    Vimeo,
    TikTok,
    Instagram,
    Facebook,
    X,
    Reddit,
}
/// The names as they stand in the title of a page.
const SITES: [(Site, &str); 23] = [
    (Site::YouTube, "YouTube"),
    (Site::YouTubeMusic, "YouTube Music"),
    (Site::Twitch, "Twitch"),
    (Site::Kick, "Kick"),
    (Site::Spotify, "Spotify"),
    (Site::SoundCloud, "SoundCloud"),
    (Site::Deezer, "Deezer"),
    (Site::AppleMusic, "Apple Music"),
    (Site::Tidal, "TIDAL"),
    (Site::Qobuz, "Qobuz"),
    (Site::AmazonMusic, "Amazon Music"),
    (Site::Bandcamp, "Bandcamp"),
    (Site::Netflix, "Netflix"),
    (Site::PrimeVideo, "Prime Video"),
    (Site::DisneyPlus, "Disney+"),
    (Site::Crunchyroll, "Crunchyroll"),
    (Site::Dailymotion, "Dailymotion"),
    (Site::Vimeo, "Vimeo"),
    (Site::TikTok, "TikTok"),
    (Site::Instagram, "Instagram"),
    (Site::Facebook, "Facebook"),
    (Site::X, "X"),
    (Site::Reddit, "Reddit"),
];
impl Site {
    pub fn name(self) -> &'static str {
        SITES.iter().find(|s| s.0 == self).map_or("", |s| s.1)
    }
    /// Only songs are played there.
    pub fn music(self) -> bool {
        matches!(self, Site::YouTubeMusic | Site::Spotify | Site::SoundCloud | Site::Deezer | Site::AppleMusic | Site::Tidal | Site::Qobuz | Site::AmazonMusic | Site::Bandcamp)
    }
    /// Made for broadcasts; what has an end there is a recording of one.
    pub fn streams(self) -> bool {
        matches!(self, Site::Twitch | Site::Kick)
    }
    /// The site a window shows, by its title: `MasterSnakou - Twitch — Zen Browser`. The name has to stand on its own,
    /// or at the end of `… on Twitch`: a video *about* a site is not on it.
    pub fn of_title(title: &str) -> Option<Site> {
        let mut parts: Vec<&str> = title.split([' ', '\u{a0}']).collect();
        let mut found = None;
        while !parts.is_empty() {
            let cut = parts.iter().position(|w| matches!(*w, "-" | "–" | "—" | "|" | "•" | "·" | "/")).unwrap_or(parts.len());
            let part = parts[..cut].join(" ");
            let part = part.trim();
            // `(3) YouTube`: how much is new there.
            let bare = part.strip_prefix('(').and_then(|p| p.split_once(") ")).filter(|p| p.0.chars().all(|c| c.is_ascii_digit() || c == '+')).map_or(part, |p| p.1);
            for (site, name) in SITES {
                let ends = |s: &str| ["on ", "sur ", "na "].iter().any(|w| s.to_lowercase().ends_with(&format!(" {w}{}", name.to_lowercase())));
                if bare.eq_ignore_ascii_case(name) || name.len() > 1 && ends(bare) || site == Site::PrimeVideo && bare.starts_with("Prime Video:") {
                    found = Some(site);
                }
            }
            parts.drain(..(cut + 1).min(parts.len()));
        }
        found
    }
}

/// Letters and digits only, so that other signs between them do not matter.
fn plain(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}
/// How surely a window is the one with this in it: 2 if it is called the same, 1 if it only names who plays.
pub fn about(window: &str, title: &str, artist: &str) -> u8 {
    let (w, t, a) = (plain(window), plain(title), plain(artist));
    // Long names are cut off in some titles.
    let start: String = t.chars().take(40).collect();
    if start.chars().count() >= 3 && w.contains(&start) {
        2
    } else {
        u8::from(a.chars().count() >= 3 && w.contains(&a))
    }
}

fn stem(app: &str) -> String {
    let s = app.rsplit(['\\', '/']).next().unwrap_or(app).to_lowercase();
    s.strip_suffix(".exe").map(str::to_string).unwrap_or(s)
}
/// Whether an app shows web pages, by its program or by the id it goes by. Firefox and what is made of it go by
/// sixteen signs that mean nothing.
pub fn browser(app: &str) -> bool {
    const NAMES: [&str; 17] =
        ["chrome", "msedge", "firefox", "zen", "brave", "opera", "opera_gx", "vivaldi", "arc", "floorp", "librewolf", "waterfox", "chromium", "thorium", "helium", "dia", "duckduckgo"];
    let s = stem(app);
    let first = s.split(['.', '!', '_', '-', ' ']).next().unwrap_or("");
    NAMES.contains(&s.as_str()) || NAMES.contains(&first) || s == "microsoftedge" || opaque(app)
}
/// An id that says nothing to anyone.
pub fn opaque(app: &str) -> bool {
    app.len() >= 14 && app.chars().all(|c| c.is_ascii_hexdigit())
}
/// Apps that play nothing but songs.
pub fn music_app(app: &str) -> bool {
    const NAMES: [&str; 22] = [
        "spotif", "applemusic", "apple music", "cider", "itunes", "deezer", "tidal", "qobuz", "youtube-music", "youtubemusic", "youtube music", "ytmdesktop", "pear-desktop", "soundcloud", "amazonmusic", "amazon music", "plexamp",
        "foobar", "musicbee", "aimp", "winamp", "strawberry",
    ];
    let a = app.to_lowercase();
    NAMES.iter().any(|n| a.contains(n))
}

/// What is known about something that plays.
#[derive(Clone, Copy, Debug, Default)]
pub struct Facts<'a> {
    pub app: &'a str,
    pub browser: bool,
    pub site: Option<Site>,
    pub title: &'a str,
    pub artist: &'a str,
    pub album: &'a str,
    pub duration: f64,
    /// It plays and has no end.
    pub endless: bool,
    /// The app itself says that it is a video.
    pub video: bool,
    /// The picture is one of a film rather than a cover.
    pub wide: bool,
    /// Words were found for it, so it is sung.
    pub sung: bool,
}
impl Facts<'_> {
    fn long_as_a_song(&self) -> bool {
        (40.0..=960.0).contains(&self.duration)
    }
    /// `Artist - Title`
    fn dashed(&self) -> bool {
        [" - ", " – ", " — "].iter().any(|d| self.title.contains(d))
    }
    /// Named the way songs are where all kinds of videos are.
    fn like_a_song(&self) -> bool {
        const MARKS: [&str; 20] = [
            "official video", "official music", "official audio", "official lyric", "official visual", "music video", "lyric video", "lyrics", "paroles", "clip officiel", "clip official", "audio officiel", "vidéoclip", "videoclip",
            "(audio", "[audio", "visualizer", "visualiser", "teledysk", "(prod",
        ];
        let (t, a) = (self.title.to_lowercase(), self.artist.to_lowercase());
        let marked = MARKS.iter().any(|m| t.contains(m)) || self.dashed() && [" ft.", " ft ", " feat"].iter().any(|m| t.contains(m));
        self.long_as_a_song() && (!self.album.is_empty() || a.ends_with(" - topic") || a.ends_with("vevo") || marked)
    }
    /// Whether it is worth looking for its words.
    pub fn may_be_sung(&self) -> bool {
        match self.kind() {
            Kind::Music => (25.0..=1500.0).contains(&self.duration),
            Kind::Video => self.browser && self.site.is_none_or(|s| s == Site::YouTube) && self.long_as_a_song() && self.dashed(),
            Kind::Live => false,
        }
    }
    pub fn kind(&self) -> Kind {
        if music_app(self.app) {
            return Kind::Music;
        }
        let web = self.browser || self.site.is_some() || self.app.to_lowercase().contains("twitch");
        match self.site {
            Some(s) if s.streams() => return if self.duration > 0.0 { Kind::Video } else { Kind::Live },
            Some(s) if s.music() && !self.endless => return Kind::Music,
            _ if web && self.endless => return Kind::Live,
            _ => {}
        }
        let song = if self.video {
            false
        } else if !web {
            !self.artist.is_empty() || !self.album.is_empty()
        } else {
            // A site that is not known shows a square cover for a song.
            self.sung || self.like_a_song() || self.site.is_none() && !self.wide && !self.artist.is_empty() && self.long_as_a_song()
        };
        if song {
            Kind::Music
        } else {
            Kind::Video
        }
    }
}

/// Something that can be told about.
#[derive(Clone, Copy, Debug)]
pub struct Offer<'a> {
    pub id: &'a str,
    pub playing: bool,
    pub music: bool,
    /// The one Windows sends the media keys to.
    pub current: bool,
}
/// Which of all that plays stands in front. A song goes before a broadcast or a video; what is in front stays there,
/// also over the silence between two songs; and whatever was chosen by hand stays until it has been quiet for a while.
#[derive(Clone, Debug, Default)]
pub struct Stage {
    /// Who, and when it was last heard, in seconds.
    chosen: Option<(String, f64)>,
    front: Option<(String, f64)>,
}
impl Stage {
    /// For so long after it stopped something still stands in front of what plays.
    const PAUSE: f64 = 6.0;
    const CHOSEN: f64 = 15.0;

    pub fn choose(&mut self, id: &str, now: f64) {
        self.chosen = Some((id.into(), now));
    }
    /// The place in the list of what goes to the front, and in how many seconds that may change by itself.
    pub fn front(&mut self, all: &[Offer], now: f64) -> (Option<usize>, Option<f64>) {
        let find = |id: &str| all.iter().position(|o| o.id == id);
        for who in [&mut self.chosen, &mut self.front] {
            if let Some((id, at)) = who {
                if find(id).is_some_and(|i| all[i].playing) {
                    *at = now;
                }
            }
        }
        let any = all.iter().any(|o| o.playing);
        let holds = |who: &Option<(String, f64)>, time: f64| who.as_ref().and_then(|(id, at)| Some((find(id)?, now - at))).filter(|(i, quiet)| all[*i].playing || !any || *quiet < time);
        let chosen = holds(&self.chosen, Self::CHOSEN);
        if chosen.is_none() {
            self.chosen = None;
        }
        let songs = all.iter().any(|o| o.playing && o.music);
        let kept = holds(&self.front, Self::PAUSE).filter(|(i, _)| all[*i].music || !songs);
        let first = |f: &dyn Fn(&Offer) -> bool| all.iter().position(|o| f(o) && o.current).or_else(|| all.iter().position(f));
        let front = chosen.or(kept).map(|k| k.0).or_else(|| first(&|o| o.playing && o.music)).or_else(|| first(&|o| o.playing)).or_else(|| first(&|_| true));
        let again = match (chosen, kept) {
            (Some((i, quiet)), _) if any && !all[i].playing => Some(Self::CHOSEN - quiet),
            (None, Some((i, quiet))) if any && !all[i].playing => Some(Self::PAUSE - quiet),
            _ => None,
        };
        if let Some(i) = front {
            if self.front.as_ref().is_none_or(|f| f.0 != all[i].id) {
                self.front = Some((all[i].id.into(), now));
            }
        }
        (front, again)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ZEN: &str = "F0DC299D809B9700";

    #[test]
    fn the_title_of_a_window_names_the_site() {
        let of = Site::of_title;
        assert_eq!(of("MasterSnakou - Twitch — Zen Browser"), Some(Site::Twitch));
        assert_eq!(of("(12) Black M - Sur ma route (Clip officiel) - YouTube — Mozilla Firefox"), Some(Site::YouTube));
        assert_eq!(of("(3) YouTube - Google Chrome"), Some(Site::YouTube));
        assert_eq!(of("Sur ma route | YouTube Music - Google Chrome"), Some(Site::YouTubeMusic));
        assert_eq!(of("Best of - MasterSnakou sur Twitch — Zen Browser"), Some(Site::Twitch));
        assert_eq!(of("xqc Stream - Watch Live on Kick"), Some(Site::Kick));
        assert_eq!(of("Prime Video: The Boys - Microsoft Edge"), Some(Site::PrimeVideo));
        // About a site, not on it.
        assert_eq!(of("Why Twitch is dying - Some blog — Zen Browser"), None);
        assert_eq!(of("How I got banned on Twitch - YouTube — Zen Browser"), Some(Site::YouTube));
        assert_eq!(of(""), None);
        assert!(SITES.iter().all(|s| of(&format!("Something - {} — Zen Browser", s.1)) == Some(s.0)));
    }
    #[test]
    fn a_window_is_known_by_what_plays_in_it() {
        let w = "Black M - Sur ma route (Clip officiel) - YouTube — Zen Browser";
        assert_eq!(about(w, "Black M – Sur ma route (Clip officiel)", "Black M"), 2);
        assert_eq!(about(w, "Another one", "Black M"), 1);
        assert_eq!(about(w, "Another one", "Someone"), 0);
        assert_eq!(about(w, "", ""), 0);
        assert_eq!(about("MasterSnakou - Twitch — Zen Browser", "BONJOUUUUR 😊 | !Appli !LT #265", "MasterSnakou"), 1);
    }
    #[test]
    fn browsers_and_players() {
        for b in [ZEN, "308046B0AF4A39CB", "Chrome", "MSEdge", r"C:\Program Files\Zen Browser\zen.exe", "firefox.exe", "Brave.ABC123", "Opera_GX"] {
            assert!(browser(b), "{b}");
        }
        for b in ["spotifast.exe", "vlc.exe", "Zenith.exe", "Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic", ""] {
            assert!(!browser(b), "{b}");
        }
        assert!(music_app("spotifast.exe") && music_app("Spotify.exe") && !music_app("vlc.exe") && !music_app(ZEN));
    }
    #[test]
    fn broadcasts_videos_and_songs_are_told_apart() {
        let web = Facts { app: ZEN, browser: true, ..Default::default() };
        // As seen from Zen: a broadcast on Twitch, with the page in view and without.
        let live = Facts { title: "BONJOUUUUR 😊 | !Appli !LT #265", artist: "MasterSnakou", endless: true, ..web };
        assert_eq!(live.kind(), Kind::Live);
        assert_eq!(Facts { site: Some(Site::Twitch), ..live }.kind(), Kind::Live);
        assert_eq!(Facts { site: Some(Site::Twitch), endless: false, ..live }.kind(), Kind::Live, "just begun");
        assert_eq!(Facts { site: Some(Site::Twitch), endless: false, duration: 9000.0, ..live }.kind(), Kind::Video, "a recording");
        assert_eq!(Facts { site: Some(Site::YouTube), ..live }.kind(), Kind::Live);

        let tube = Facts { site: Some(Site::YouTube), duration: 254.0, wide: true, ..web };
        assert_eq!(Facts { title: "Black M - Sur ma route (Clip officiel)", artist: "BlackMVEVO", ..tube }.kind(), Kind::Music);
        assert_eq!(Facts { title: "Sur ma route", artist: "Black M - Topic", ..tube }.kind(), Kind::Music);
        let vlog = Facts { title: "J'ai testé 24 h dans une cabane - épisode 3", artist: "Squeezie", ..tube };
        assert_eq!(vlog.kind(), Kind::Video);
        assert!(vlog.may_be_sung());
        assert_eq!(Facts { sung: true, ..vlog }.kind(), Kind::Music);
        assert!(!Facts { title: "Une journée normale", ..vlog }.may_be_sung(), "its name is nobody's business");
        assert_eq!(Facts { title: "Paroles et paroles", artist: "x", duration: 4000.0, ..tube }.kind(), Kind::Video);

        assert_eq!(Facts { site: Some(Site::YouTubeMusic), title: "a", ..web }.kind(), Kind::Music);
        assert_eq!(Facts { title: "a", artist: "b", duration: 200.0, ..web }.kind(), Kind::Music, "a square cover on some page");
        assert_eq!(Facts { title: "a", artist: "b", duration: 200.0, wide: true, ..web }.kind(), Kind::Video);
        assert_eq!(Facts { site: Some(Site::Netflix), title: "a", duration: 2400.0, ..web }.kind(), Kind::Video);
    }
    #[test]
    fn apps_play_songs_unless_they_say_otherwise() {
        let f = Facts { title: "Sur ma route", artist: "Black M", album: "Les yeux plus gros que le monde", duration: 252.0, ..Default::default() };
        assert_eq!(Facts { app: "spotifast.exe", ..f }.kind(), Kind::Music);
        assert_eq!(Facts { app: "spotifast.exe", duration: 0.0, endless: true, ..f }.kind(), Kind::Music);
        assert_eq!(Facts { app: "player.exe", ..f }.kind(), Kind::Music);
        assert_eq!(Facts { app: "player.exe", endless: true, duration: 0.0, ..f }.kind(), Kind::Music, "it does not tell how long");
        assert_eq!(Facts { app: "player.exe", video: true, ..f }.kind(), Kind::Video);
        assert_eq!(Facts { app: "vlc.exe", title: "film.mkv", duration: 5400.0, ..Default::default() }.kind(), Kind::Video);
    }

    fn offer(id: &str, playing: bool, music: bool, current: bool) -> Offer<'_> {
        Offer { id, playing, music, current }
    }
    #[test]
    fn a_song_goes_before_a_broadcast() {
        let mut s = Stage::default();
        let live = offer("zen", true, false, true);
        assert_eq!(s.front(&[live], 0.0).0, Some(0));
        // Spotifast begins while Windows still looks at the browser.
        assert_eq!(s.front(&[offer("spotifast", true, true, false), live], 1.0).0, Some(0));
        // Between two songs it stays, for a moment.
        let quiet = [offer("spotifast", false, true, false), live];
        assert_eq!(s.front(&quiet, 3.0), (Some(0), Some(4.0)));
        assert_eq!(s.front(&quiet, 7.5), (Some(1), None));
        assert_eq!(s.front(&[offer("spotifast", true, true, false), live], 9.0).0, Some(0));
        // Everything is quiet: whoever was heard last stays.
        assert_eq!(s.front(&[offer("spotifast", false, true, false), offer("zen", false, false, true)], 900.0), (Some(0), None));
        assert_eq!(s.front(&[], 901.0).0, None);
    }
    #[test]
    fn two_songs_do_not_take_turns() {
        let mut s = Stage::default();
        let (a, b) = (|c| offer("a", true, true, c), |c| offer("b", true, true, c));
        assert_eq!(s.front(&[a(false), b(true)], 0.0).0, Some(1));
        assert_eq!(s.front(&[a(true), b(false)], 1.0).0, Some(1));
    }
    #[test]
    fn what_was_chosen_stays_in_front() {
        let mut s = Stage::default();
        let song = offer("spotifast", true, true, true);
        let live = |on| offer("zen", on, false, false);
        assert_eq!(s.front(&[song, live(true)], 0.0).0, Some(0));
        s.choose("zen", 1.0);
        assert_eq!(s.front(&[song, live(true)], 1.0).0, Some(1));
        assert_eq!(s.front(&[song, live(true)], 600.0).0, Some(1));
        assert_eq!(s.front(&[song, live(false)], 605.0), (Some(1), Some(10.0)));
        assert_eq!(s.front(&[song, live(false)], 616.0).0, Some(0));
        // Gone and back again: the choice is forgotten.
        assert_eq!(s.front(&[song, live(true)], 620.0).0, Some(0));
    }
}

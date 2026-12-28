//! What is playing, in every app that plays something, all of them at once.
use crate::image::{self, Pixels};
use crate::Post;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::*;
use windows::Media::MediaPlaybackType;
use windows::Storage::Streams::*;

type Session = GlobalSystemMediaTransportControlsSession;
type Manager = GlobalSystemMediaTransportControlsSessionManager;

#[derive(Clone, Debug)]
pub struct Track {
    /// For the commands. A player that comes back has another one.
    pub key: u64,
    pub app: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub cover: Option<Arc<Pixels>>,
    pub playing: bool,
    /// Seconds at the moment `at`.
    pub position: f64,
    /// 0 if it is not known or there is none.
    pub duration: f64,
    pub at: Instant,
    pub can_next: bool,
    pub can_prev: bool,
    pub can_seek: bool,
    /// It goes on without an end.
    pub endless: bool,
    /// The app calls it a video.
    pub video: bool,
    /// The one Windows sends the media keys to.
    pub current: bool,
}
impl Track {
    pub fn now(&self) -> f64 {
        let p = self.position + if self.playing { self.at.elapsed().as_secs_f64() } else { 0.0 };
        if self.duration > 0.0 {
            p.min(self.duration)
        } else {
            p
        }
    }
}
impl PartialEq for Track {
    fn eq(&self, o: &Self) -> bool {
        let same_cover = match (&self.cover, &o.cover) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (a, b) => a.is_none() && b.is_none(),
        };
        same_cover
            && (self.key, &self.app, &self.title, &self.artist, &self.album) == (o.key, &o.app, &o.title, &o.artist, &o.album)
            && (self.playing, self.duration, self.can_next, self.can_prev, self.can_seek) == (o.playing, o.duration, o.can_next, o.can_prev, o.can_seek)
            && (self.endless, self.video, self.current) == (o.endless, o.video, o.current)
            && (self.now() - o.now()).abs() < 1.5
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cmd {
    /// Sessions came or went; look again.
    Sessions,
    /// Something about one of them changed.
    Changed,
    /// Title or cover changed.
    Song(u64),
    Press(u64, Button),
    Seek(u64, f64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Button {
    Previous,
    Play,
    Pause,
    Next,
}

/// Window previews need only the transport state.
#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    pub key: u64,
    pub app: String,
    pub playing: bool,
    pub can_play_pause: bool,
    pub can_prev: bool,
    pub can_next: bool,
}

const TICKS: f64 = 1e7;
/// No song and no film is as long as this; a player that has to name some end for a broadcast names a later one.
const DAY: f64 = 86400.0;
/// So often the cover is looked at again after a new title, once a second: many apps change the title first.
const AGAIN: u8 = 5;

fn cover(r: &IRandomAccessStreamReference) -> Option<Pixels> {
    let s = r.OpenReadAsync().ok()?.join().ok()?;
    let n = s.Size().ok()?;
    if n == 0 || n > 20_000_000 {
        return None;
    }
    let rd = DataReader::CreateDataReader(&s.GetInputStreamAt(0).ok()?).ok()?;
    rd.LoadAsync(n as u32).ok()?.join().ok()?;
    let mut b = vec![0u8; n as usize];
    rd.ReadBytes(&mut b).ok()?;
    image::decode(&b, 400).ok()
}

#[derive(Clone, Default)]
struct Song {
    title: String,
    artist: String,
    album: String,
    video: bool,
    cover: Option<Arc<Pixels>>,
}

/// One app that plays, followed until it goes.
struct Watch {
    key: u64,
    app: String,
    session: Session,
    tokens: [i64; 3],
    song: Song,
    /// How often its cover is still to be looked at, and since when this title plays.
    again: u8,
    since: Instant,
}
impl Watch {
    fn new(key: u64, session: Session, tx: &Sender<Cmd>) -> Result<Watch> {
        let app = session.SourceAppUserModelId()?.to_string();
        let send = |c: Cmd| {
            let tx = tx.clone();
            move || {
                let _ = tx.send(c);
                Ok(())
            }
        };
        let (a, b, c) = (send(Cmd::Song(key)), send(Cmd::Changed), send(Cmd::Changed));
        let tokens = [
            session.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| a()))?,
            session.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| b()))?,
            session.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| c()))?,
        ];
        Ok(Watch { key, app, session, tokens, song: Song::default(), again: 0, since: Instant::now() })
    }

    /// Read its title and cover.
    fn listen(&mut self) {
        let Ok(p) = self.session.TryGetMediaPropertiesAsync().and_then(|a| a.join()) else { return };
        let text = |t: Result<HSTRING>| t.map(|t| t.to_string()).unwrap_or_default();
        let (title, artist, album) = (text(p.Title()), text(p.Artist()), text(p.AlbumTitle()));
        let other = (&title, &artist, &album) != (&self.song.title, &self.song.artist, &self.song.album);
        if other {
            (self.again, self.since) = (AGAIN, Instant::now());
        }
        let new = p.Thumbnail().ok().and_then(|t| cover(&t));
        // Keep the same picture object when nothing changed, so nothing is redrawn. One that is not there yet leaves
        // the old one for the moment.
        let cover = match new {
            Some(n) if self.song.cover.as_deref() != Some(&n) => Some(Arc::new(n)),
            None if self.again == 0 => None,
            _ => self.song.cover.take(),
        };
        let video = p.PlaybackType().and_then(|v| v.Value()).is_ok_and(|v| v == MediaPlaybackType::Video);
        self.song = Song { title, artist, album, video, cover };
    }

    fn read(&self, current: bool) -> Result<Track> {
        let s = &self.session;
        let i = s.GetPlaybackInfo()?;
        let c = i.Controls()?;
        let t = s.GetTimelineProperties()?;
        let playing = i.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
        let end = (t.EndTime()?.Duration as f64 - t.StartTime()?.Duration as f64) / TICKS;
        let told = t.Position()?.Duration as f64 / TICKS;
        // The position is as old as its timestamp says.
        let stamp = t.LastUpdatedTime()?.UniversalTime as f64 / TICKS - 11_644_473_600.0;
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
        let age = if playing && stamp > 1e9 { (now - stamp).clamp(0.0, 6.0 * 3600.0) } else { 0.0 };
        // At first nobody knows how long a song is. One that has got somewhere without an end has none.
        let endless = end > DAY || end <= 0.0 && (told > 0.0 || playing && self.since.elapsed().as_secs() >= AGAIN as u64);
        let duration = if endless { 0.0 } else { end.max(0.0) };
        Ok(Track {
            key: self.key,
            app: self.app.clone(),
            title: self.song.title.clone(),
            artist: self.song.artist.clone(),
            album: self.song.album.clone(),
            cover: self.song.cover.clone(),
            playing,
            position: (told + age).max(0.0),
            duration,
            at: Instant::now(),
            can_next: c.IsNextEnabled()?,
            can_prev: c.IsPreviousEnabled()?,
            can_seek: c.IsPlaybackPositionEnabled()? && duration > 0.0,
            endless,
            video: self.song.video,
            current,
        })
    }
    fn state(&self) -> Result<Player> {
        let info = self.session.GetPlaybackInfo()?;
        let c = info.Controls()?;
        let playing = info.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
        Ok(Player {
            key: self.key,
            app: self.app.clone(),
            playing,
            can_play_pause: c.IsPlayPauseToggleEnabled()? || if playing { c.IsPauseEnabled()? } else { c.IsPlayEnabled()? },
            can_prev: c.IsPreviousEnabled()?,
            can_next: c.IsNextEnabled()?,
        })
    }

    fn press(&self, button: Button) -> Result<()> {
        let s = &self.session;
        let info = s.GetPlaybackInfo()?;
        let c = info.Controls()?;
        let playing = info.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
        match button {
            Button::Previous if c.IsPreviousEnabled()? => {
                s.TrySkipPreviousAsync()?;
            }
            Button::Next if c.IsNextEnabled()? => {
                s.TrySkipNextAsync()?;
            }
            Button::Pause if playing && c.IsPauseEnabled()? => {
                s.TryPauseAsync()?;
            }
            Button::Play if !playing && c.IsPlayEnabled()? => {
                s.TryPlayAsync()?;
            }
            Button::Play | Button::Pause if playing == (button == Button::Pause) && c.IsPlayPauseToggleEnabled()? => {
                s.TryTogglePlayPauseAsync()?;
            }
            _ => {}
        }
        Ok(())
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        let _ = self.session.RemoveMediaPropertiesChanged(self.tokens[0]);
        let _ = self.session.RemovePlaybackInfoChanged(self.tokens[1]);
        let _ = self.session.RemoveTimelinePropertiesChanged(self.tokens[2]);
    }
}

/// Our own player is known without asking Windows, which is late to hear of a new song.
fn own(app: &str) -> bool {
    let a = app.to_lowercase();
    let me = std::env::current_exe().map(|p| crate::util::file_stem(&p.to_string_lossy()).to_lowercase()).unwrap_or_default();
    a.contains("wowisland") || a.contains("dynamic-island") || !me.is_empty() && a.contains(&me)
}

pub fn start(post: Post<Vec<Track>>, post_players: Post<Vec<Player>>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let tell = tx.clone();
    crate::util::thread("media", move || {
        let Ok(m) = Manager::RequestAsync().and_then(|a| a.join()) else { return };
        let send = tell.clone();
        let _ = m.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
            let _ = send.send(Cmd::Sessions);
            Ok(())
        }));
        let send = tell.clone();
        let _ = m.SessionsChanged(&TypedEventHandler::new(move |_, _| {
            let _ = send.send(Cmd::Sessions);
            Ok(())
        }));
        let mut all: Vec<Watch> = vec![];
        let (mut last, mut players) = (vec![], vec![]);
        let mut sequence = 0;
        let mut cmd = Some(Cmd::Sessions);
        loop {
            match cmd {
                Some(Cmd::Sessions) => {
                    let mut old = std::mem::take(&mut all);
                    for s in m.GetSessions().map(|v| v.into_iter().collect::<Vec<_>>()).unwrap_or_default() {
                        if let Some(i) = old.iter().position(|w| w.session == s) {
                            all.push(old.remove(i));
                            continue;
                        }
                        // A stale click must never control a replacement session, so that one has another key.
                        sequence += 1;
                        let Ok(mut w) = Watch::new(sequence, s, &tell) else { continue };
                        if own(&w.app) {
                            continue;
                        }
                        // The same app under another object: its picture need not be sent again.
                        if let Some(o) = old.iter().find(|o| o.app == w.app) {
                            (w.song, w.again, w.since) = (o.song.clone(), o.again, o.since);
                        }
                        w.listen();
                        all.push(w);
                    }
                }
                Some(Cmd::Song(key)) => {
                    if let Some(w) = all.iter_mut().find(|w| w.key == key) {
                        w.listen();
                    }
                }
                Some(Cmd::Press(key, button)) => {
                    if let Some(w) = all.iter().find(|w| w.key == key) {
                        let _ = w.press(button);
                    }
                }
                Some(Cmd::Seek(key, t)) => {
                    if let Some(w) = all.iter().find(|w| w.key == key) {
                        let _ = w.session.TryChangePlaybackPositionAsync((t * TICKS) as i64);
                    }
                }
                Some(Cmd::Changed) => {}
                None => {
                    for w in all.iter_mut().filter(|w| w.again > 0) {
                        w.again -= 1;
                        w.listen();
                    }
                }
            }
            let next: Vec<_> = all.iter().filter_map(|w| w.state().ok()).collect();
            if players != next {
                players = next;
                post_players(players.clone());
            }
            let current = m.GetCurrentSession().and_then(|s| s.SourceAppUserModelId()).map(|h| h.to_string()).unwrap_or_default();
            let now: Vec<_> = all.iter().filter_map(|w| w.read(w.app == current).ok()).filter(|t| !t.title.is_empty()).collect();
            if now != last {
                last = now.clone();
                post(now);
            }
            // Players announce every change several times over.
            let first = if all.iter().any(|w| w.again > 0) {
                match rx.recv_timeout(Duration::from_secs(1)) {
                    Err(RecvTimeoutError::Disconnected) => break,
                    r => r.ok(),
                }
            } else {
                match rx.recv() {
                    Ok(c) => Some(c),
                    Err(_) => break,
                }
            };
            cmd = first;
            while cmd == Some(Cmd::Changed) {
                match rx.try_recv() {
                    Ok(c) => cmd = Some(c),
                    Err(_) => break,
                }
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;
    /// What the island makes of what plays right now.
    #[test]
    #[ignore]
    fn what_is_told() {
        let (tx, rx) = channel();
        let cmd = start(Arc::new(move |v| drop(tx.send(v))), Arc::new(|_| {}));
        while let Ok(v) = rx.recv_timeout(Duration::from_secs(7)) {
            println!("--");
            for t in v {
                println!(
                    "{} {} {:?} by {:?} on {:?}: {} {:.0}/{:.0} endless {} video {} current {} cover {:?}",
                    t.key, t.app, t.title, t.artist, t.album, if t.playing { "plays" } else { "rests" }, t.now(), t.duration, t.endless, t.video, t.current, t.cover.map(|c| (c.w, c.h))
                );
            }
        }
        drop(cmd);
    }
    /// What every app says it plays right now.
    #[test]
    #[ignore]
    fn what_plays() {
        let m = Manager::RequestAsync().unwrap().join().unwrap();
        let current = m.GetCurrentSession().and_then(|s| s.SourceAppUserModelId()).map(|h| h.to_string()).unwrap_or_default();
        println!("current: {current}");
        for s in m.GetSessions().unwrap() {
            let (i, t) = (s.GetPlaybackInfo().unwrap(), s.GetTimelineProperties().unwrap());
            let c = i.Controls().unwrap();
            println!("== {} status {:?} type {:?}", s.SourceAppUserModelId().unwrap(), i.PlaybackStatus().unwrap(), i.PlaybackType().and_then(|v| v.Value()));
            println!(
                "   start {} end {} max {} at {} stamp {}",
                t.StartTime().unwrap().Duration as f64 / TICKS,
                t.EndTime().unwrap().Duration as f64 / TICKS,
                t.MaxSeekTime().unwrap().Duration as f64 / TICKS,
                t.Position().unwrap().Duration as f64 / TICKS,
                t.LastUpdatedTime().unwrap().UniversalTime as f64 / TICKS - 11_644_473_600.0
            );
            println!("   next {:?} prev {:?} seek {:?} toggle {:?} pause {:?}", c.IsNextEnabled(), c.IsPreviousEnabled(), c.IsPlaybackPositionEnabled(), c.IsPlayPauseToggleEnabled(), c.IsPauseEnabled());
            match s.TryGetMediaPropertiesAsync().and_then(|a| a.join()) {
                Ok(p) => {
                    println!("   title {:?} artist {:?} album {:?} album artist {:?} subtitle {:?} track {:?}", p.Title(), p.Artist(), p.AlbumTitle(), p.AlbumArtist(), p.Subtitle(), p.TrackNumber());
                    println!("   type {:?} genres {:?}", p.PlaybackType().and_then(|v| v.Value()), p.Genres().map(|g| g.into_iter().map(|h| h.to_string()).collect::<Vec<_>>()));
                    println!("   cover {:?}", p.Thumbnail().ok().and_then(|t| cover(&t)).map(|c| (c.w, c.h)));
                }
                Err(e) => println!("   no properties: {e}"),
            }
        }
    }
}

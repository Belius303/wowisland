//! What is behind the glass: the picture of Windows, or a wallpaper that moves. That one is watched on a thread of its
//! own, which also works out the glass of the bar anew for each picture. Nobody looks: nothing is watched.
use crate::jobs::{Link, Msg};
use crate::liquid::{bake, Cut, Strip};
use smooth_platform::image::Pixels;
use smooth_platform::live::{Area, Camera, Shot, Stage};
use smooth_platform::util::thread;
use smooth_platform::wallpaper;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The time between two pictures.
const EVERY: Duration = Duration::from_millis(50);
/// Between two looks at the parts that are blurred so much that nobody sees them move.
const SLOWLY: Duration = Duration::from_millis(2000);
/// How often to look for a moving wallpaper that comes or goes.
const LOOK: Duration = Duration::from_millis(1500);
/// One that is gone may come back at once: its program stops it for whatever is full screen.
const GRACE: Duration = Duration::from_secs(4);
/// How long to wait for the first picture before taking the one of Windows.
const FIRST: Duration = Duration::from_millis(1500);
/// How different the whole picture must be to choose its colour again, out of 255.
const OTHER: u32 = 26;

/// What the glass needs a picture for.
#[derive(Clone, Default, PartialEq)]
pub struct Ask {
    /// The screen the colour is taken from.
    pub main: Area,
    /// The screens with glass made of the wallpaper.
    pub screens: Vec<(isize, Area)>,
    /// The bar is at the top, and this much of the screen is what it may need to see.
    pub top: bool,
    pub reach: f32,
}
impl Ask {
    /// The part near the edge where the bar is.
    fn band(&self, a: Area) -> Area {
        let tall = ((a.3 as f32 * self.reach) as i32).clamp(1, a.3.max(1));
        (a.0, if self.top { a.1 } else { a.1 + a.3 - tall }, a.2, tall)
    }
}

/// What a moving wallpaper looks like now, on one screen.
pub struct View {
    pub screen: isize,
    pub strip: Strip,
    /// The glass of the bar, and how it is cut.
    pub lens: Option<(Cut, Pixels)>,
    /// The whole screen, small and blurred. Not every time.
    pub soft: Option<Pixels>,
}

enum Word {
    Ask(Ask),
    /// The camera has a new picture.
    Frame,
    /// Somebody looks again, or no more.
    Eyes,
}

/// The screens where glass can be seen, and how the bar there is cut.
type Eyes = HashMap<isize, Option<Cut>>;

pub struct Scenery {
    tx: Sender<Word>,
    eyes: Arc<Mutex<Eyes>>,
    /// The last views are still on their way to the screen.
    busy: Arc<AtomicBool>,
}

impl Scenery {
    pub fn start(link: &Link) -> Scenery {
        let (tx, rx) = channel();
        let (eyes, busy) = (Arc::new(Mutex::new(Eyes::new())), Arc::new(AtomicBool::new(false)));
        let w = Watcher {
            link: link.clone(),
            tx: tx.clone(),
            eyes: eyes.clone(),
            busy: busy.clone(),
            ask: None,
            stage: None,
            camera: None,
            gone: None,
            fresh: None,
            looked: None,
            opened: Instant::now(),
            taken: Instant::now(),
            slow: Instant::now(),
            blind: None,
            last: HashMap::new(),
            whole: None,
        };
        thread("scenery", move || w.run(rx));
        Scenery { tx, eyes, busy }
    }
    /// Bring the pictures and the colour of the wallpaper, and keep them right from now on.
    pub fn ask(&self, a: Ask) {
        let _ = self.tx.send(Word::Ask(a));
    }
    /// Tell where glass can be seen now.
    pub fn eyes(&self, now: Eyes) {
        let mut eyes = self.eyes.lock().unwrap();
        let woke = eyes.is_empty() != now.is_empty();
        *eyes = now;
        drop(eyes);
        if woke {
            let _ = self.tx.send(Word::Eyes);
        }
    }
    /// The views have been shown; the next ones may come.
    pub fn shown(&self) {
        self.busy.store(false, SeqCst);
    }
}

struct Watcher {
    link: Link,
    tx: Sender<Word>,
    eyes: Arc<Mutex<Eyes>>,
    busy: Arc<AtomicBool>,
    ask: Option<Ask>,
    stage: Option<Stage>,
    camera: Option<Camera>,
    /// Since when the stage is missed.
    gone: Option<Instant>,
    /// Everything is to be sent, and since when.
    fresh: Option<Instant>,
    looked: Option<Instant>,
    opened: Instant,
    taken: Instant,
    slow: Instant,
    /// No camera before this time, after one has failed.
    blind: Option<Instant>,
    /// What was seen last, by screen.
    last: HashMap<isize, Pixels>,
    /// The main screen when its colour was taken, very small.
    whole: Option<Pixels>,
}

fn tiny(p: &Pixels) -> Pixels {
    p.shrink(16, 9)
}
/// How far two pictures of the same size are from each other, 0–255.
fn apart(a: &Pixels, b: &Pixels) -> u32 {
    if a.bgra.len() != b.bgra.len() || a.bgra.is_empty() {
        return 255;
    }
    a.bgra.iter().zip(&b.bgra).map(|(a, b)| a.abs_diff(*b) as u32).sum::<u32>() / (a.bgra.len() as u32 / 4 * 3)
}
/// The picture of Windows on a screen.
fn still(a: Area) -> wallpaper::Picture {
    wallpaper::current(a.0 + a.2 / 2, a.1 + a.3 / 2)
}
/// The size of the picture that is blurred for panels.
fn eighth(a: Area) -> (u32, u32) {
    ((a.2 as u32 / 8).max(1), (a.3 as u32 / 8).max(1))
}

impl Watcher {
    fn run(mut self, rx: Receiver<Word>) {
        loop {
            let watching = !self.eyes.lock().unwrap().is_empty();
            // Without anyone who looks there is nothing to do but to wait for a word.
            let nap = match (self.fresh.is_some(), watching) {
                (true, _) => Duration::from_millis(100),
                (_, true) => LOOK,
                _ => Duration::from_secs(3600),
            };
            let mut frame = false;
            let mut word = match rx.recv_timeout(nap) {
                Ok(w) => Some(w),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            };
            while let Some(w) = word {
                match w {
                    Word::Ask(a) => {
                        self.ask = Some(a);
                        self.fresh = Some(Instant::now());
                        self.looked = None;
                    }
                    Word::Frame => frame = true,
                    Word::Eyes => self.looked = None,
                }
                word = rx.try_recv().ok();
            }
            self.go_on(frame);
        }
    }

    fn go_on(&mut self, frame: bool) {
        let Some(ask) = self.ask.clone() else { return };
        let eyes = self.eyes.lock().unwrap().clone();
        if self.fresh.is_none() && eyes.is_empty() {
            (self.camera, self.gone) = (None, None);
            return;
        }
        if self.looked.is_none_or(|t| t.elapsed() >= LOOK) {
            self.looked = Some(Instant::now());
            self.look();
        }
        let live = |a: Area| self.live(a);
        let moving = ask.screens.iter().any(|s| live(s.1) && eyes.contains_key(&s.0));
        let wanted = moving || self.fresh.is_some() && (live(ask.main) || ask.screens.iter().any(|s| live(s.1)));
        // A wallpaper that has paused sends nothing more, but a new camera always begins with a picture.
        if !wanted || self.fresh.is_some_and(|since| self.opened < since) {
            self.camera = None;
        }
        if wanted && self.camera.is_none() && self.blind.is_none_or(|t| t <= Instant::now()) {
            self.open();
        }
        if let Some(since) = self.fresh {
            // Without a camera, or when none opens for long, the picture of Windows has to do.
            let hopeless = !wanted || self.blind.is_some_and(|t| t > Instant::now() + FIRST);
            if !(frame && self.see(&ask, &eyes, true)) && (hopeless || since.elapsed() > FIRST) {
                self.fresh = None;
                self.send_all(&ask, None);
            }
        } else if frame && moving && !self.busy.load(SeqCst) {
            // Where Windows does not keep the pace, the picture waits in the only buffer until its time.
            if self.camera.as_ref().is_some_and(|c| !c.paced) {
                std::thread::sleep(EVERY.saturating_sub(self.taken.elapsed()));
            }
            self.see(&ask, &eyes, false);
        } else if frame && moving {
            // The screen is behind. Leaving the picture where it is would mean that no other is announced.
            std::thread::sleep(Duration::from_millis(5));
            let _ = self.tx.send(Word::Frame);
        }
    }

    /// Is it something else than the picture of Windows that fills this screen?
    fn live(&self, a: Area) -> bool {
        self.stage.as_ref().is_some_and(|s| s.fills(a))
    }
    /// Has a program that draws the wallpaper come, gone, or moved?
    fn look(&mut self) {
        let now = Stage::find();
        if now == self.stage {
            self.gone = None;
            return;
        }
        if now.is_none() && self.gone.get_or_insert_with(Instant::now).elapsed() < GRACE {
            return;
        }
        self.gone = None;
        self.camera = None;
        self.blind = None;
        self.stage = now;
        self.fresh = Some(Instant::now());
    }
    fn open(&mut self) {
        let Some(stage) = &self.stage else { return };
        let tx = self.tx.clone();
        self.last.clear();
        self.opened = Instant::now();
        match Camera::open(stage, EVERY, move || {
            let _ = tx.send(Word::Frame);
        }) {
            Ok(c) => self.camera = Some(c),
            Err(_) => self.blind = Some(Instant::now() + Duration::from_secs(60)),
        }
    }

    /// Take a picture and send what is new in it. Returns whether there was one.
    fn see(&mut self, ask: &Ask, eyes: &Eyes, all: bool) -> bool {
        let Some(camera) = self.camera.take() else { return false };
        self.taken = Instant::now();
        let seen = match camera.take() {
            Ok(Some(shot)) => {
                if all {
                    self.fresh = None;
                    self.send_all(ask, Some(&shot));
                    Ok(true)
                } else {
                    self.send_views(ask, eyes, &shot).map(|()| true)
                }
            }
            Ok(None) => Ok(false),
            Err(e) => Err(e),
        };
        match seen {
            Ok(yes) => {
                self.camera = Some(camera);
                yes
            }
            Err(_) => {
                // The screens changed. A new one opens soon, at the size they have then.
                self.blind = Some(Instant::now() + Duration::from_millis(500));
                self.looked = None;
                false
            }
        }
    }

    /// The pictures for all glass, and the colour. `shot`: what moves, for the screens where something does.
    fn send_all(&mut self, ask: &Ask, shot: Option<&Shot>) {
        let live = |a: Area| shot.filter(|_| self.live(a));
        let shrunk = |a: Area, w: u32, h: u32| live(a).and_then(|s| s.small(a, w, h).ok()).unwrap_or_else(|| wallpaper::pixels(&still(a), w, h));
        let small = shrunk(ask.main, 320, 180);
        let accent = smooth_core::color::accent(&small.rgba());
        let glass = ask
            .screens
            .iter()
            .map(|&(id, a)| {
                let (w, h) = eighth(a);
                let mut soft = shrunk(a, w, h);
                soft.blur(9);
                let b = ask.band(a);
                let from = (b.1 - a.1) as u32;
                let px = live(a).and_then(|s| s.part(b).ok()).unwrap_or_else(|| wallpaper::band(&still(a), a.2.max(1) as u32, a.3.max(1) as u32, from, b.3 as u32));
                (id, soft, Strip::new(px, from as f32))
            })
            .collect();
        self.whole = live(ask.main).map(|_| tiny(&small));
        self.slow = Instant::now();
        self.last.clear();
        self.link.send(Msg::Wallpaper(small, accent, glass));
    }

    /// The glass that somebody can see.
    fn send_views(&mut self, ask: &Ask, eyes: &Eyes, shot: &Shot) -> smooth_platform::Result<()> {
        let slowly = self.slow.elapsed() >= SLOWLY;
        let (mut views, mut whole) = (vec![], None);
        for &(id, a) in &ask.screens {
            let Some(cut) = eyes.get(&id).filter(|_| self.live(a)) else { continue };
            let band = ask.band(a);
            let px = shot.part(band)?;
            let soft = if slowly {
                let (w, h) = eighth(a);
                let mut p = shot.small(a, w, h)?;
                if a == ask.main {
                    whole = Some(tiny(&p));
                }
                p.blur(9);
                Some(p)
            } else {
                None
            };
            // Only another screen has moved, or something far from the bar.
            let same = self.last.get(&id) == Some(&px);
            if same && soft.is_none() {
                continue;
            }
            self.last.insert(id, px.clone());
            let strip = Strip::new(px, (band.1 - a.1) as f32);
            let lens = cut.filter(|_| !same).map(|c| (c, bake(&strip, &c)));
            views.push(View { screen: id, strip, lens, soft });
        }
        if slowly {
            self.slow = Instant::now();
            // Another wallpaper has another colour. One that only moves keeps the one it has.
            if self.live(ask.main) {
                let now = whole.map_or_else(|| shot.small(ask.main, 16, 9), Ok)?;
                if self.whole.as_ref().is_none_or(|was| apart(was, &now) > OTHER) {
                    self.fresh = Some(Instant::now());
                }
            }
        }
        if !views.is_empty() {
            self.busy.store(true, SeqCst);
            self.link.send(Msg::Scenery(views));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_band_lies_at_the_edge_of_the_bar() {
        let mut a = Ask { main: (0, 0, 2560, 1440), screens: vec![], top: false, reach: 0.1 };
        assert_eq!(a.band((2560, 365, 1920, 1080)), (2560, 365 + 972, 1920, 108));
        a.top = true;
        assert_eq!(a.band((2560, 365, 1920, 1080)), (2560, 365, 1920, 108));
    }
    #[test]
    fn a_petal_is_not_another_wallpaper() {
        let p = |v: u8| Pixels { w: 16, h: 9, bgra: [v, v, v, 255].repeat(16 * 9) };
        let (night, day) = (p(30), p(200));
        let mut petal = night.clone();
        petal.bgra[..32].fill(255);
        assert!(apart(&night, &petal) < OTHER);
        assert!(apart(&night, &day) > OTHER);
        assert_eq!(apart(&night, &Pixels { w: 1, h: 1, bgra: vec![0; 4] }), 255);
    }
}

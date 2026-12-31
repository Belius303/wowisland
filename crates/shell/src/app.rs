//! The program: one thread that waits, hears what happened, changes the state and repaints
//! what the change touched. Between events it sleeps.
use crate::icons::FACE;
use crate::jobs::{self, Link, Loader, Msg};
use crate::overlay::{in_the_middle, Overlay, Panel, Scene, Shown, Side, Slot};
use crate::scenery::{Ask, Scenery};
use crate::state::*;
use crate::surface::{Place, Poke, LEAP};
use crate::update::Answer;
use crate::views::topic;
use crate::win::{self, Call, Ev};
use smooth_compose::{Bitmap, Gfx};
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, Config, Edge, Glass, Hide, Island, Lang, MotionSpeed, MotionStyle, Seat, Theme};
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::release::{Memory, News, Version};
use smooth_core::stash::StashKind;
use smooth_core::store::{self, KeptTimer};
use smooth_core::tray_menu::{self, Foreground, MenuFocus};
use smooth_core::usage::{self, Turn};
use smooth_core::{rect, Rect};
use smooth_motion::{Motion, Speed, Style};
use smooth_platform as os;
use wowisland_wow::phone_apps;
use smooth_platform::{audio, keys, media, net, notify, power, taskbar, tray, util, wins};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Things that happen at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    Minute,
    Second,
    Stats,
    /// Something the pill shows has run out.
    Pill,
    Windows,
    /// Is anything covering a screen?
    Look,
    Cover,
    Tip,
    /// The pointer left a preview.
    Unhover,
    /// Nothing has come of what was started.
    Passing,
    /// Put what was chosen where the user was writing.
    Paste,
    /// The picture of a screenshot reaches the pill.
    Land,
    /// What is being dragged hangs straight again.
    Level,
    Reveal,
    /// Is the window on the pointer still wanted there?
    Haul,
    /// Icons of what is being started hop again.
    Hop,
    Switcher,
    Apps,
    Files,
    Towns,
    Rescan,
    Weather,
    Calendars,
    Github,
    Limits,
    Agents,
    /// Is there a new version?
    Update,
    /// What an update has left behind can go.
    Clean,
    Save,
    Restyle,
    Display,
    Trim,
    /// The second click of a double click on a tray icon did not come.
    TrayClick,
    /// Give a tray app time to take focus or finish exiting.
    TrayMenu,
    /// Top Dynamic Island hover expand/collapse & live workers.
    TopExpand,
    TopCollapse,
    Lyrics,
    /// Something else that plays may come to the front.
    Front,
    /// On which site does it play?
    Sites,
    Pulse,
    Mullvad,
    /// How loud is Spotify?
    Spotify,
}

struct TrayMenu {
    window: isize,
    pid: u32,
    input: isize,
    focus: MenuFocus,
}

/// After this many failures the taskbar comes back while we keep trying.
const GIVE_BACK: u32 = 3;
/// How long a login code is offered.
const CODE: Duration = Duration::from_secs(45);
/// How long the Top Island shows it, which has other things to say.
const SECRET: Duration = Duration::from_secs(14);
/// How often to look for a new version, in milliseconds.
const LOOK: u64 = 6 * 60 * 60_000;

/// What must be written to disk.
#[derive(Default)]
pub struct Unsaved {
    pub config: bool,
    pub todos: bool,
    pub own: bool,
    pub stash: bool,
    pub screen: bool,
}

/// Something is being started. Until its window comes, the keyboard stays where it was, and that may be
/// with us. Windows lets the new window have it only sometimes: not after the next key, and that is
/// already the release of Enter; and not if a program hands the work to a copy that is running, as browsers do.
struct Passing {
    /// Who had the keyboard at the start, and who gets it back if nothing comes.
    holder: isize,
    before: isize,
    /// The windows that were open then.
    known: Vec<isize>,
}

pub struct Services {
    pub audio: Sender<audio::Cmd>,
    pub media: Sender<media::Cmd>,
    pub net: Sender<net::Cmd>,
    pub notes: Sender<notify::Cmd>,
    pub light: Sender<power::Cmd>,
    pub stats: Sender<Option<bool>>,
    pub clips: Sender<()>,
    pub loader: Loader,
    pub scenery: Scenery,
}

/// How it was started.
#[derive(Clone, Copy, Default)]
pub struct Run {
    /// Beside the Windows taskbar: no keys taken, nothing hidden.
    pub trial: bool,
    /// Never take the keyboard; for automatic checks.
    pub hands_off: bool,
    /// Only on these screens: the first is bit 0. None of them means whatever the settings say.
    pub screens: u32,
}

pub struct App {
    pub gfx: Rc<Gfx>,
    pub st: State,
    pub motion: Motion,
    pub run: Run,
    pub link: Link,
    rx: Receiver<Msg>,
    host: isize,
    pub to: Services,
    pub screens: Vec<Overlay>,
    pub shown: Shown,
    pub dirty: u32,
    timers: Vec<(Tick, Instant)>,
    pub unsaved: Unsaved,
    lister: wins::Lister,
    /// By screen: the blurred wallpaper, and the part behind the bar as it is.
    walls: HashMap<isize, (Rc<Bitmap>, Rc<crate::liquid::Strip>)>,
    /// How full each limit was at the last look: account, limit, length.
    used_up: HashMap<(String, String, i64), f32>,
    /// When T3 Code last wrote something.
    agents_at: Option<(u64, std::time::SystemTime)>,
    // The pointer and the keyboard.
    pub hover: Option<(isize, Slot, Option<Place>)>,
    /// Where it is, on which input window.
    pub pointer: Option<(isize, f32, f32)>,
    /// Where the last event had it, on the desktop.
    pub last: (i32, i32),
    /// Cursor position when the switcher opened; hover selection waits until it moves.
    pub switch_cursor: Option<(i32, i32)>,
    /// Parts of a wheel step not used yet.
    pub turned: i32,
    pub grab: crate::input::Grab,
    pub focus_tray: bool,
    pub focus: Option<(isize, Slot, Place)>,
    /// What the place with the focus is called.
    pub focus_name: String,
    /// The panel was opened by pointing, so it leaves with the pointer and never takes the keyboard.
    pub soft: bool,
    /// Whose keyboard it was before a panel took it.
    before: isize,
    active: bool,
    tray_menu: Option<TrayMenu>,
    passing: Option<Passing>,
    // The world outside.
    /// Screens covered by something that is full screen, and those where a window reaches the bar.
    pub covered: Vec<isize>,
    reached: Vec<isize>,
    /// The screen where the pointer called the bar back.
    pub revealed: Option<isize>,
    pub game: bool,
    visible: bool,
    listening: bool,
    used: (String, i64),
    /// The last notification shown, and when.
    said: (String, Instant),
    /// How many times in a row the screens could not be set up.
    failed: u32,
    pub tray_click: Option<(usize, Instant)>,
    /// Apps being started, how many windows each had before, and how many hops are left.
    starting: Vec<(String, usize, u32)>,
    pub switch_all: Vec<isize>,
    // What was copied; see `clips`.
    pub pasting: Option<crate::clips::Pasting>,
    pub flight: Option<crate::clips::Flight>,
    pub shots: smooth_core::stash::ShotOffers,
    /// The last version of a screenshot that is being drawn on.
    pub sketch: Option<u64>,
    /// What is being dragged into another program.
    pub taking: Option<crate::clips::Taking>,
    /// Bring what is selected into view after the next painting.
    pub reveal: bool,
    apps_at: Option<Instant>,
    /// How long to wait before each further look at them, the next one last.
    apps_again: Vec<u64>,
    /// About updates, from one run to the next.
    memory: Memory,
    /// The pins the order of the apps was made for.
    pins_were: Vec<String>,
    quit: bool,
}

pub fn file(name: &str) -> PathBuf {
    util::data_dir().join(name)
}

impl App {
    pub fn new(run: Run) -> Result<App> {
        let _ = std::fs::create_dir_all(util::data_dir());
        let mut cfg = Config::load(&file("config.toml"));
        if !cfg.look.adopted {
            // Whoever comes from version 0.2 finds the bar the way it was.
            let old = std::fs::read_to_string(file("config.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(serde_json::Value::Null);
            cfg.adopt(&old);
            let _ = cfg.save(&file("config.toml"));
        }
        let look = util::system_look();
        win::register()?;
        let host = win::host()?;
        let (link, rx) = Link::new(host);
        let gfx = Gfx::new()?;
        gfx.shared.set_family(&cfg.look.font);
        let mut st = State::new(cfg, look);
        st.user = util::user_name();
        st.todos = store::load(&file("todos.json"));
        st.own = store::load(&file("events.json"));
        st.stash = store::load(&file("stash.json"));
        st.screen = store::load(&file("screen.json"));
        st.battery = power::battery();
        st.claude_ready = crate::install::claude_ready();
        st.autostart = crate::install::autostart();
        let to = Services {
            audio: audio::start(link.post(Msg::Sound)),
            media: media::start(link.post(Msg::Playing), link.post(Msg::Players)),
            net: net::start(link.post(Msg::Net)),
            notes: notify::start(link.post(Msg::Notes)),
            light: power::brightness(link.post(Msg::Screens)),
            stats: jobs::stats(&link),
            clips: jobs::clips(&link),
            loader: Loader::new(&link),
            scenery: Scenery::start(&link),
        };
        let mut a = App {
            gfx,
            st,
            motion: Motion::default(),
            run,
            link,
            rx,
            host,
            to,
            screens: vec![],
            shown: Shown::default(),
            dirty: topic::ALL,
            timers: vec![],
            unsaved: Unsaved::default(),
            lister: wins::Lister::default(),
            walls: HashMap::new(),
            used_up: HashMap::new(),
            agents_at: None,
            hover: None,
            pointer: None,
            last: (0, 0),
            switch_cursor: None,
            turned: 0,
            grab: crate::input::Grab::None,
            focus_tray: false,
            focus: None,
            focus_name: String::new(),
            soft: false,
            before: 0,
            passing: None,
            active: false,
            tray_menu: None,
            covered: vec![],
            reached: vec![],
            revealed: None,
            game: false,
            visible: true,
            listening: false,
            used: (String::new(), util::now()),
            said: (String::new(), Instant::now()),
            failed: 0,
            tray_click: None,
            starting: vec![],
            switch_all: vec![],
            pasting: None,
            flight: None,
            shots: Default::default(),
            sketch: None,
            taking: None,
            reveal: false,
            apps_at: None,
            apps_again: vec![],
            memory: store::load(&crate::update::memory_file()),
            pins_were: vec![],
            quit: false,
        };
        a.tidy();
        a.look();
        // Wire WowIsland native backend crate into the shell event loop.
        {
            let sink_link = a.link.clone();
            wowisland_wow::init(std::sync::Arc::new(move |ev| sink_link.send(Msg::Wow(ev))));
            wowisland_wow::set_clipboard_ignore(std::sync::Arc::new(jobs::ignore_clip));
            a.sync_wow_config();
            a.st.wow.grab_setup = wowisland_wow::grab::status();
            a.st.wow.claude_status = wowisland_wow::claude::status();
            a.st.wow.gmail_statuses = wowisland_wow::gmail::statuses();
            a.st.wow.grab_jobs = wowisland_wow::grab::jobs();
            a.st.wow.games = wowisland_wow::games::state();
            a.st.wow.iphone = wowisland_wow::iphone::last();
            a.st.wow.discord = wowisland_wow::discord::state();
            a.st.wow.lol = wowisland_wow::lol::state();
            a.st.wow.local_volume = wowisland_wow::player::volume();
        }
        a.windows();
        a.build()?;
        a.take_over();
        // Everything else arrives while the bar is already there.
        wins::watch(a.link.post(Msg::Windows));
        os::privacy::watch(a.link.post(Msg::InUse));
        os::apps::watch(a.link.post(|()| Msg::AppsChanged));
        if !run.hands_off {
            wowisland_wow::gmail::restart();
            wowisland_wow::games::start();
            wowisland_wow::lol::start();
            wowisland_wow::iphone::start();
            wowisland_wow::discord::start();
            wowisland_wow::downloads::start();
            wowisland_wow::grab::init();
            wowisland_wow::player::init();
            wowisland_wow::winnotif::start();
            util::thread("winnotif-init", || wowisland_wow::winnotif::sync(false));
            if a.st.cfg.bar.sync_windows_pins {
                os::apps::watch_pins(a.link.post(Msg::PinsSynced));
            }
            if !run.trial {
                crate::guard::start_pulse();
                a.after(Tick::Pulse, 2000);
            }
        }
        a.refresh_apps();
        a.wallpaper();
        a.power();
        jobs::load_local_tracks(&a.link);
        jobs::refresh_local_live(&a.link, None);
        if wowisland_wow::spotify::is_connected() {
            jobs::refresh_spotify(&a.link);
        }
        let now = Instant::now();
        for t in [Tick::Minute, Tick::Weather, Tick::Calendars, Tick::Github, Tick::Limits, Tick::Agents, Tick::Look] {
            a.at(t, now);
        }
        a.after(Tick::Mullvad, 500);
        a.arrived();
        if !a.st.cfg.general.welcomed && !run.hands_off {
            a.open(What::Welcome(0), None, None);
        }
        Ok(a)
    }

    fn sync_wow_config(&self) {
        let ti = &self.st.cfg.top_island;
        let _ = wowisland_wow::config::update(|c| {
            c.auto_copy_otp = ti.auto_copy_otp;
            c.clear_otp_clipboard = ti.clear_otp_clipboard;
            c.show_all_mails = ti.show_all_mails;
            c.notif_island_only = ti.island_only_notifs;
            c.hide_in_fullscreen = ti.hide_in_fullscreen;
            c.lyrics_compact = ti.lyrics_compact;
        });
    }

    // Time.

    /// Do this at `when`; an earlier appointment is kept.
    pub fn at(&mut self, t: Tick, when: Instant) {
        match self.timers.iter_mut().find(|x| x.0 == t) {
            Some(x) => x.1 = x.1.min(when),
            None => self.timers.push((t, when)),
        }
    }
    pub fn after(&mut self, t: Tick, ms: u64) {
        self.at(t, Instant::now() + Duration::from_millis(ms));
    }
    /// Do this `ms` from now, however often it was asked for before.
    pub fn later(&mut self, t: Tick, ms: u64) {
        self.cancel(t);
        self.after(t, ms);
    }
    pub fn cancel(&mut self, t: Tick) {
        self.timers.retain(|x| x.0 != t);
    }
    pub fn waiting(&self, t: Tick) -> bool {
        self.timers.iter().any(|x| x.0 == t)
    }

    pub fn main_loop(&mut self) {
        while !self.quit {
            let next = self.settle();
            // The compositor sends what was changed from inside `GetMessageW`. Waiting in any
            // other way, however similar, leaves its changes lying around until something else happens.
            unsafe {
                let mut m = MSG::default();
                let due = next.is_some_and(|t| t <= Instant::now());
                if !due {
                    let ms = next.map_or(60_000, |t| t.saturating_duration_since(Instant::now()).as_millis().min(60_000) as u32 + 1);
                    SetTimer(Some(util::hwnd(self.host)), 1, ms, None);
                    if !GetMessageW(&mut m, None, 0, 0).as_bool() {
                        self.quit = true;
                    }
                    // Without this the key that wakes us up types nothing.
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    if m.message == WM_QUIT {
                        self.quit = true;
                    }
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
            while let Some(e) = win::next() {
                self.event(e);
            }
            self.link.awake();
            while let Ok(m) = self.rx.try_recv() {
                self.message(m);
            }
            let now = Instant::now();
            let due: Vec<Tick> = self.timers.iter().filter(|t| t.1 <= now).map(|t| t.0).collect();
            for t in due {
                self.cancel(t);
                self.tick(t);
            }
        }
        self.leave();
    }

    /// Repaint what changed and find out when something happens next.
    fn settle(&mut self) -> Option<Instant> {
        let held = matches!(self.hover, Some((_, Slot::TopIsland, _)));
        let (moved, said) = self.st.wow.go_on(Instant::now(), held);
        if moved {
            self.dirty |= topic::TOP;
        }
        if self.dirty != 0 {
            self.aside();
            let dirty = std::mem::take(&mut self.dirty);
            self.refresh(dirty);
        }
        let now = Instant::now();
        let mut next = None::<Instant>;
        for s in &mut self.screens {
            if let Some(t) = s.tick(now) {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        }
        self.timers.iter().map(|t| t.1).chain(next).chain(said).min()
    }

    fn refresh(&mut self, dirty: u32) {
        let mut failed = false;
        for s in &mut self.screens {
            failed |= s.refresh(&self.st, self.motion, &self.shown, dirty).is_err();
        }
        // The graphics device can be taken away at any time: a driver update, a crash, sleep.
        if failed && self.gfx.recover() {
            self.restyle();
            for s in &mut self.screens {
                let _ = s.refresh(&self.st, self.motion, &self.shown, topic::ALL);
            }
        }
        let wanted: Vec<String> = self.st.wanted.borrow_mut().drain().collect();
        self.take_off();
        if std::mem::take(&mut self.reveal) {
            if let Some((n, slot)) = self.front() {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
                    let what = s.what.clone();
                    s.page.reveal(cx, &what)
                });
            }
        }
        if !wanted.is_empty() {
            self.thin_out();
        }
        for k in wanted {
            // Remember that it is on its way, or it would be asked for with every repaint.
            if self.st.icons.borrow_mut().insert(k.clone(), None).is_none() {
                self.to.loader.load(k);
            }
        }
        self.check_focus();
        self.demand();
        crate::uia::publish(self);
    }

    /// Start and stop whatever costs something, depending on what is on show.
    fn demand(&mut self) {
        let bar = self.visible && !self.game && self.screens.iter().any(|s| s.side == Side::Here);
        let widget = match self.shown.panel.as_ref().map(|p| &p.what) {
            Some(What::Widget(i)) => Some(*i),
            _ => None,
        };
        let measured = |i: &Island| matches!(i, Island::Memory | Island::Cpu | Island::Disk | Island::Network);
        let stats = widget.is_some_and(|i| measured(&i)) || bar && self.st.cfg.bar.order.iter().any(measured);
        if stats && !self.waiting(Tick::Stats) {
            // Real numbers as soon as possible: the processor's load needs two looks.
            self.after(
                Tick::Stats,
                if self.st.cpu.len() < 2 {
                    250
                } else if widget.is_some() {
                    1000
                } else {
                    2000
                },
            );
        } else if !stats {
            self.cancel(Tick::Stats);
        }
        // A wallpaper that moves is watched for glass that can be seen, and for nothing else.
        let glass = self.visible && !self.game && !self.solid() && self.wallpaper_glass();
        let open = |s: &Overlay| [&self.shown.panel, &self.shown.menu].into_iter().flatten().any(|p| p.monitor == s.m.id);
        self.to.scenery.eyes(self.screens.iter().filter(|s| glass && (s.side.shows(Island::Pill) || open(s))).map(|s| (s.m.id, s.cut())).collect());
        // The second hand: a running timer, or a song that is being looked at.
        let home = self.shown.panel.as_ref().is_some_and(|p| p.what == What::Home);
        let playing = self.st.anything_plays();
        let running = self.st.timer.as_ref().filter(|t| t.paused.is_none()).map(|t| t.left());
        if let Some(left) = running {
            let ms = left.subsec_millis() as u64 + 2;
            self.after(Tick::Second, if ms > 990 || left.is_zero() { 1 } else { ms });
        } else if (home || self.st.wow.top_expanded) && playing {
            self.after(Tick::Second, 1000);
        }
        // How loud Spotify is can change elsewhere, too.
        if self.spotify_shown() && !self.waiting(Tick::Spotify) {
            self.after(Tick::Spotify, 0);
        }
        // When does what the pill shows run out?
        let now = Instant::now();
        let ends = [self.st.volume_until, self.st.toast.as_ref().map(|t| t.until), self.st.code.as_ref().map(|c| c.until), self.st.shot.map(|s| s.until)];
        if let Some(t) = ends.into_iter().flatten().filter(|t| *t > now).min() {
            self.cancel(Tick::Pill);
            self.at(Tick::Pill, t);
        }
        let dance = self.visible && !self.game && playing && !self.motion.reduced && self.screens.iter().any(|s| s.has_wave());
        if dance != self.listening {
            self.listening = dance;
            if dance {
                audio::listen(self.link.post(Msg::Levels));
            } else {
                audio::stop_listening();
                for s in &self.screens {
                    s.levels(&[0.0; 5], Duration::from_millis(250));
                }
            }
        }
    }

    /// Whether somebody looks at the player while Spotify plays, and it can be asked.
    fn spotify_shown(&self) -> bool {
        let w = &self.st.wow;
        w.top_expanded && w.top_tab == TopTab::Music && w.spotify.as_ref().is_some_and(|s| s.connected) && self.st.lead().is_some_and(|p| p.track.app.to_lowercase().contains("spotif"))
    }

    fn tick(&mut self, t: Tick) {
        match t {
            Tick::Minute => {
                self.st.now = util::local_now();
                self.dirty |= topic::CLOCK | topic::AGENDA;
                self.power();
                self.screen_time();
                self.after(Tick::Minute, (60 - self.st.now.rem_euclid(60)) as u64 * 1000 + 20);
            }
            Tick::Second => {
                if self.st.timer.as_ref().is_some_and(|t| t.paused.is_none() && t.left().is_zero()) {
                    self.timer_done();
                }
                self.dirty |= topic::TIMER | if self.shown.panel.as_ref().is_some_and(|p| p.what == What::Home) { topic::MEDIA } else { 0 } | if self.st.wow.top_expanded { topic::TOP } else { 0 };
            }
            Tick::Stats => {
                let top = match self.shown.panel.as_ref().map(|p| &p.what) {
                    Some(What::Widget(Island::Memory)) => Some(true),
                    Some(What::Widget(Island::Cpu)) => Some(false),
                    _ => None,
                };
                let _ = self.to.stats.send(top);
            }
            Tick::Pill => {
                let now = Instant::now();
                if self.st.toast.as_ref().is_some_and(|t| t.until <= now) {
                    self.st.toast = None;
                }
                if self.st.code.as_ref().is_some_and(|c| c.until <= now) {
                    self.st.code = None;
                    if self.soft && self.panel() == Some(&What::Code) {
                        self.close(false);
                    }
                }
                self.shot_expires();
                self.dirty |= topic::PILL | topic::NOTES;
            }
            Tick::Paste => self.go_on_pasting(),
            Tick::Land => self.land(),
            Tick::Level => self.level(),
            Tick::Windows => {
                self.windows();
                self.look_around();
            }
            Tick::Passing => {
                if let Some(p) = self.passing.take() {
                    let ours = self.screens.iter().any(|s| s.input == p.holder);
                    if ours && wins::foreground() == p.holder && self.shown.panel.is_none() && wins::exists(p.before) {
                        wins::activate(p.before);
                    }
                }
            }
            Tick::Haul => self.haul(),
            Tick::Look => {
                self.look_around();
                self.after(Tick::Look, 2000);
            }
            Tick::Cover => taskbar::cover(),
            Tick::Tip => self.show_tip(),
            Tick::Unhover => {
                if self.soft {
                    self.close(false);
                }
            }
            Tick::Reveal => {
                if let Some(s) = self.screens.iter().find(|s| s.side != Side::Here && !self.covered.contains(&s.m.id) && self.at_edge(s)) {
                    self.revealed = Some(s.m.id);
                    self.look_around();
                }
            }
            Tick::Hop => self.hop(),
            Tick::Switcher => self.open_switcher(),
            Tick::Apps => {
                self.apps_at = None;
                self.refresh_apps();
                if let Some(ms) = self.apps_again.pop() {
                    self.after(Tick::Apps, ms);
                }
            }
            Tick::Files => {
                let q = self.st.draft(Field::Search).trim().to_string();
                if self.st.cfg.search.files && q.chars().count() >= 2 {
                    jobs::files(&self.link, q);
                }
            }
            Tick::Towns => {
                let q = self.st.draft(Field::Town).trim().to_string();
                if q.chars().count() >= 2 {
                    jobs::towns(&self.link, &q);
                }
            }
            Tick::Rescan => {
                if matches!(self.panel(), Some(What::Quick(Quick::Wifi | Quick::Bluetooth))) {
                    let _ = self.to.net.send(net::Cmd::Scan);
                    self.after(Tick::Rescan, 10_000);
                }
            }
            Tick::Weather => {
                if let Some(t) = &self.st.cfg.weather.town {
                    jobs::weather(&self.link, t);
                    self.after(Tick::Weather, 30 * 60_000);
                }
            }
            Tick::Calendars => {
                let urls = self.st.cfg.feeds.calendars.clone();
                if !urls.is_empty() {
                    jobs::calendars(&self.link, urls);
                    self.after(Tick::Calendars, 30 * 60_000);
                }
            }
            Tick::Github => {
                if !self.st.cfg.feeds.github.is_empty() {
                    jobs::github(&self.link, &self.st.cfg.feeds.github);
                    self.after(Tick::Github, 60 * 60_000);
                }
            }
            Tick::Limits => {
                jobs::limits(&self.link, &self.st.cfg.ai);
                self.after(Tick::Limits, if self.st.cfg.bar.order.contains(&Island::Ai) { 60_000 } else { 600_000 });
            }
            Tick::Agents if self.st.cfg.alerts.agents != Agents::Off => {
                let now = smooth_platform::agents::root().and_then(|r| smooth_platform::agents::stamp(&r));
                if now != self.agents_at {
                    self.agents_at = now;
                    jobs::agents(&self.link);
                }
                self.after(Tick::Agents, 2000);
            }
            Tick::Agents => {
                (self.agents_at, self.st.agents) = (None, None);
                self.dirty |= topic::APPS | topic::PILL;
            }
            Tick::Update => {
                if self.st.cfg.general.updates && !self.st.update.busy() {
                    crate::update::look(&self.link);
                    self.after(Tick::Update, LOOK);
                }
            }
            Tick::Clean if self.st.update.busy() => {}
            Tick::Clean => crate::update::clean(),
            Tick::Save => self.save(),
            Tick::Restyle => self.restyle(),
            Tick::Display => self.rebuild(),
            Tick::Trim => {
                if self.shown.panel.is_none() {
                    self.thin_out();
                    self.gfx.trim();
                    util::give_back();
                }
            }
            Tick::TrayClick => self.tray_click = None,
            Tick::TrayMenu => self.tray_foreground(true),
            Tick::TopExpand => {
                let hovered_act = self
                    .hover
                    .filter(|(_, s, _)| *s == Slot::TopIsland)
                    .and_then(|(w, s, p)| self.screens[self.index(w)?].spot(s, p?).map(|(sp, _)| sp.act.clone()));
                if crate::input::top_island_should_hover_expand(&self.st, hovered_act.as_ref()) {
                    self.wow_act(WowAct::TopExpand(true), self.keyboard());
                }
            }
            Tick::TopCollapse => {
                if !self.st.wow.top_pinned
                    && !matches!(self.hover, Some((_, Slot::TopIsland, _)))
                    && !matches!(self.st.field, Some(Field::ClaudePrompt | Field::GrabUrl | Field::MusicFilter | Field::GrabCutStart | Field::GrabCutEnd))
                {
                    self.st.wow.top_expanded = false;
                    self.dirty |= topic::TOP;
                }
            }
            Tick::Lyrics => {
                if let Some((pos, playing)) = self.st.front_at() {
                    if let Some(lyr) = &self.st.wow.lyrics {
                        let cur = wowisland_wow::lyrics::current_line(lyr, pos);
                        let new_idx = cur.map(|x| x.0);
                        if new_idx != self.st.wow.lyric_idx {
                            self.st.wow.lyric_idx = new_idx;
                            self.st.wow.lyric_line = cur.map(|x| x.1.to_string());
                            self.dirty |= topic::TOP | topic::WOW;
                        }
                    }
                    if playing {
                        self.after(Tick::Lyrics, 200);
                    }
                }
            }
            Tick::Front => self.arranged(),
            Tick::Sites => {
                self.windows();
                if self.st.media.in_doubt() {
                    // Its tab may come into view later.
                    self.after(Tick::Sites, 5000);
                }
            }
            Tick::Pulse => {
                crate::guard::heartbeat();
                // Keep local player live position & track transitions fresh while playing.
                if self.st.wow.local_live.as_ref().is_some_and(|l| l.playing) {
                    let cov = self.st.wow.local_cover.as_ref().map(|c| c.0.clone());
                    jobs::refresh_local_live(&self.link, cov);
                }
                self.after(Tick::Pulse, 1500);
            }
            Tick::Spotify if self.spotify_shown() => {
                jobs::refresh_spotify(&self.link);
                self.after(Tick::Spotify, 5000);
            }
            Tick::Spotify => {}
            Tick::Mullvad => {
                jobs::refresh_mullvad(&self.link, false);
                self.after(Tick::Mullvad, 60_000);
            }
        }
    }

    // What the system says.

    fn event(&mut self, e: Ev) {
        match e {
            Ev::Active(h, on) => {
                if !self.screens.iter().any(|s| s.input == h) {
                    return;
                }
                self.active = on;
                if self.tray_menu.is_some() {
                    self.tray_foreground(false);
                    return;
                }
                // Clicking anywhere else closes what is open.
                if !on && !self.soft && self.shown.panel.is_some() && !matches!(self.panel(), Some(What::Switcher | What::Welcome(_))) {
                    self.close(false);
                } else if !on {
                    self.close_menu();
                }
                if !on {
                    if matches!(self.st.field, Some(Field::ClaudePrompt | Field::GrabUrl | Field::MusicFilter | Field::GrabCutStart | Field::GrabCutEnd)) {
                        self.set_field(None);
                    }
                    if self.st.wow.top_expanded && !self.st.wow.top_pinned {
                        self.later(Tick::TopCollapse, 150);
                    }
                }
            }
            Ev::Shell(code, h) => self.shell(code, h),
            Ev::Clipboard => {
                if self.st.cfg.feeds.clipboard {
                    let _ = self.to.clips.send(());
                }
            }
            Ev::Settings(what) => {
                // SPI_SETDESKWALLPAPER
                if what == 0x14 {
                    self.wallpaper();
                }
                let look = util::system_look();
                if look != self.st.look {
                    self.st.look = look;
                    self.look();
                    self.restyle();
                    self.wallpaper();
                }
                self.after(Tick::Display, 400);
            }
            Ev::Display => self.after(Tick::Display, 400),
            Ev::Resumed => {
                self.after(Tick::Display, 800);
                self.after(Tick::Minute, 0);
                for t in [Tick::Weather, Tick::Calendars, Tick::Github] {
                    self.later(t, 8000);
                }
                let _ = self.to.net.send(net::Cmd::Refresh);
            }
            Ev::Visible(on) => {
                self.screen_time();
                self.visible = on;
                self.dirty |= topic::CLOCK;
            }
            Ev::Power => self.power(),
            Ev::Explorer => {
                // A new taskbar knows nothing about the old one, nor about our strips.
                if !self.run.trial {
                    taskbar::cover_again();
                }
                for s in &mut self.screens {
                    s.forget_strip();
                }
                self.reserve();
                self.after(Tick::Cover, 1500);
            }
            Ev::Ending => {
                self.screen_time();
                self.save();
            }
            Ev::Call(Call::Quit) => self.quit(),
            Ev::Call(Call::Show) => self.open(What::Settings(Page::General), None, None),
            Ev::Drop(h, files, text) => self.dropped(h, files, text),
            Ev::Drag(h, at) => self.dragged(h, at),
            Ev::Ask(h, n, a) => self.asked(h, n, a),
            e => self.input(e),
        }
    }

    fn shell(&mut self, code: u32, h: isize) {
        const ACTIVATED: [u32; 2] = [4, 0x8004];
        const FLASH: u32 = 0x8006;
        if code == FLASH && self.pass_to(h) {
            return;
        }
        if code == FLASH {
            if h != self.st.active && self.st.attention.insert(h) {
                self.dirty |= topic::APPS;
                if let Some(id) = self.st.owner.get(&h).cloned() {
                    self.poke(&id, Poke::Hop(LEAP));
                }
            }
            return;
        }
        if ACTIVATED.contains(&code) {
            self.activated();
            for s in &self.screens {
                // A tray app's own popup must be free to appear over Quick settings.
                if !self.tray_menu.as_ref().is_some_and(|menu| menu.input == s.input) {
                    s.raise();
                }
            }
        }
        self.after(Tick::Windows, 40);
    }
    /// Something is about to be started: its window is to have the keyboard.
    pub fn expect(&mut self) {
        let known = self.st.wins.iter().filter(|w| !w.minimized).map(|w| w.hwnd).collect();
        let holder = wins::foreground();
        self.passing = Some(Passing { holder, before: self.before, known });
        // Started from the bar, the keyboard is with another program, where somebody may go on typing.
        let ours = self.screens.iter().any(|s| s.input == holder);
        self.later(Tick::Passing, if ours { 15_000 } else { 5000 });
        wins::let_forward();
    }
    /// This is the window that was started, or one that wants to come forward and may not.
    fn pass_to(&mut self, h: isize) -> bool {
        let Some(p) = self.passing.take() else { return false };
        self.cancel(Tick::Passing);
        // Somebody else has the keyboard by now, most likely the right one.
        let still = wins::foreground() == p.holder && h != p.holder;
        if still {
            wins::activate(h);
        }
        still
    }
    /// Let the icon of an app feel something, wherever it can be seen.
    pub fn poke(&mut self, id: &str, p: Poke) {
        for s in self.screens.iter_mut().filter(|s| s.side == Side::Here) {
            let _ = s.with(&self.st, self.motion, Slot::Bar(Island::Apps), |cx, s| s.page.poke(cx, id, p));
        }
    }
    /// The icon hops until the app has a new window, or it takes too long.
    pub fn starts(&mut self, id: &str) {
        let had = self.open_windows(id);
        self.starting.retain(|s| s.0 != id);
        // An app that is open already may only come to the front.
        self.starting.push((id.into(), had, if had > 0 { 2 } else { 8 }));
        self.later(Tick::Hop, 0);
    }
    fn open_windows(&self, id: &str) -> usize {
        self.st.tasks.iter().find(|t| t.id == id).map_or(0, |t| t.windows.len())
    }
    fn hop(&mut self) {
        let mut list = std::mem::take(&mut self.starting);
        list.retain_mut(|(id, had, left)| {
            let on = *left > 0 && self.open_windows(id) <= *had;
            if on {
                *left -= 1;
                self.poke(id, Poke::Hop(LEAP));
            }
            on
        });
        self.starting = list;
        let time = self.motion.hop();
        if !self.starting.is_empty() && !time.is_zero() {
            self.after(Tick::Hop, time.as_millis() as u64 + 40);
        }
    }
    /// Another window came to the front.
    fn activated(&mut self) {
        let h = wins::root_owner(wins::foreground());
        if self.screens.iter().any(|s| s.input == h) || h == 0 {
            return;
        }
        if self.st.active != h {
            self.screen_time();
            self.st.active = h;
            self.st.attention.remove(&h);
            self.dirty |= topic::APPS;
        }
        self.used.0 = self.st.owner.get(&h).cloned().unwrap_or_default();
    }

    pub fn message(&mut self, m: Msg) {
        let st = &mut self.st;
        match m {
            Msg::Key(k) => self.key(k),
            Msg::Players(players) => {
                st.players = players;
                self.dirty |= topic::PLAYERS;
            }
            Msg::Playing(all) => {
                st.media.hear(all);
                if st.media.in_doubt() {
                    // The title of the window changes a moment later.
                    self.after(Tick::Sites, 250);
                }
                self.arranged();
                self.dirty |= topic::MEDIA | topic::TOP;
            }
            Msg::Levels(v) => {
                st.levels = v;
                for s in self.screens.iter().filter(|s| s.has_wave()) {
                    s.levels(&v, Duration::from_millis(60));
                }
            }
            Msg::Sound(s) => {
                // While a slider is being dragged it knows better.
                let mine = matches!(&self.grab, crate::input::Grab::Slide(Slide::Volume | Slide::App(_) | Slide::LocalVolume | Slide::SpotifyVolume, ..));
                if !mine && st.sound != s {
                    st.sound = s;
                    self.dirty |= topic::SOUND;
                }
            }
            Msg::Net(n) => {
                if st.net != n {
                    st.net = n;
                    self.dirty |= topic::NET;
                }
            }
            Msg::Screens(v) => {
                if !matches!(&self.grab, crate::input::Grab::Slide(Slide::Brightness(_), ..)) {
                    st.screens = v;
                    self.dirty |= topic::SOUND;
                }
            }
            Msg::InUse(v) => {
                st.in_use = v;
                self.dirty |= topic::PRIVACY;
            }
            Msg::Notes(e) => self.notes(e),
            Msg::Tray(e) => self.tray(e),
            Msg::Windows(wins::Change::List) => self.after(Tick::Windows, 40),
            Msg::Windows(wins::Change::Foreground) => self.tray_foreground(false),
            Msg::Windows(wins::Change::Moved) => self.after(Tick::Look, 60),
            Msg::Windows(wins::Change::Taskbar) => {
                if !self.run.trial {
                    taskbar::cover();
                    self.after(Tick::Cover, 300);
                }
            }
            Msg::Stats(s, top) => {
                st.cpu.push_back(s.cpu);
                st.traffic.push_back((s.down as f32, s.up as f32));
                while st.cpu.len() > 60 {
                    st.cpu.pop_front();
                }
                while st.traffic.len() > 60 {
                    st.traffic.pop_front();
                }
                st.stats = s;
                if let Some(t) = top {
                    st.top = t;
                }
                self.dirty |= topic::STATS;
            }
            Msg::Copied(c) => {
                let maybe_url = match &c.kind {
                    StashKind::Text(t) => Some(t.trim().to_string()),
                    _ => None,
                };
                self.copied(c);
                if let Some(u) = maybe_url {
                    if is_grab_url(&u) && !self.st.wow.grab.used.contains(&u) {
                        self.st.wow.last_grab_url = Some((u.clone(), Instant::now()));
                        if self.st.wow.top_expanded && self.st.wow.top_tab == TopTab::Tools {
                            self.wow_act(WowAct::GrabProbe(u), self.keyboard());
                        } else if self.st.cfg.top_island.enabled {
                            self.cancel(Tick::TopExpand);
                            let host = url_host(&u);
                            let music = host.contains("spotify") || host.contains("deezer");
                            self.st.wow.tell_now(TopTransientKind::GrabOffer { url: u, host, music }, Duration::from_secs(8));
                            self.dirty |= topic::TOP;
                        }
                    }
                }
            }
            Msg::Dragged => self.drag_on(),
            Msg::Taken(yes) => self.taken(yes),
            Msg::Icon(k, p) => {
                // Whatever is still in use will be asked for again.
                if st.icons.borrow().len() > 500 {
                    st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
                }
                st.icons.borrow_mut().insert(k, p.map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                self.dirty |= topic::ICONS;
            }
            Msg::Apps(v) => {
                if st.apps == v {
                    return;
                }
                let gone: Vec<String> = st.apps.iter().map(|a| a.id.clone()).filter(|id| !v.iter().any(|a| a.id == *id)).collect();
                if !gone.is_empty() {
                    let mut icons = st.icons.borrow_mut();
                    for id in &gone {
                        icons.remove(id);
                    }
                    self.dirty |= topic::ICONS;
                }
                st.apps = v;
                self.mend_pins();
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH;
            }
            Msg::AppsChanged => {
                self.apps_changed(1200);
            }
            Msg::Uninstalled(_, name, Err(e)) => self.say(&format!("{}: {name}", tr("That did not work")), &e),
            Msg::Uninstalled(id, name, Ok(())) => {
                st.apps.retain(|a| a.id != id);
                st.icons.borrow_mut().remove(&id);
                let start = st.cfg.bar.start_pins.clone().filter(|v| v.contains(&id));
                let bar = Some(st.pins().to_vec()).filter(|v| v.contains(&id));
                if start.is_some() || bar.is_some() {
                    let without = |v: Vec<String>| v.into_iter().filter(|p| *p != id).collect::<Vec<_>>();
                    let (start, bar) = (start.map(without), bar.map(without));
                    self.set(|c| {
                        c.bar.start_pins = start.or(c.bar.start_pins.take());
                        c.bar.pins = bar.or(c.bar.pins.take());
                    });
                }
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH | topic::ICONS;
                // Its shortcut may go a moment later, so rescan once it has settled.
                self.apps_changed(2000);
                self.say(&tr("{} is uninstalled").replace("{}", &name), "");
            }
            Msg::Pins(v) => {
                st.taskbar_pins = v.iter().map(|p| p.id.clone()).collect();
                st.shortcuts = v;
                self.mend_pins();
                self.windows();
            }
            Msg::Name(exe, name) => {
                st.names.insert(exe, name);
                self.dirty |= topic::APPS | topic::STATS;
            }
            Msg::Recent(v) => {
                st.recent = v;
                self.dirty |= topic::SEARCH;
            }
            Msg::Files(q, v) => {
                if st.draft(Field::Search).trim() == q {
                    st.results.retain(|h| !matches!(h.icon, IconRef::File(_)));
                    st.results.extend(v.iter().map(crate::search::file_hit));
                    crate::search::sort(&mut st.results);
                    self.dirty |= topic::SEARCH;
                }
            }
            Msg::Weather(w) => match w {
                Some(w) => {
                    st.weather = Some(w);
                    self.dirty |= topic::WEATHER;
                }
                // Perhaps there is no network yet.
                None => self.later(Tick::Weather, 60_000),
            },
            Msg::Towns(v) => {
                st.towns = v;
                self.dirty |= topic::VIEW;
            }
            Msg::Events(v) => {
                st.events = v;
                self.dirty |= topic::AGENDA;
            }
            Msg::Github(v) => {
                st.github = v;
                self.dirty |= topic::GITHUB;
            }
            Msg::Limits(accounts, found) => {
                if st.accounts != accounts || st.found != found {
                    (st.accounts, st.found) = (accounts, found);
                    self.dirty |= topic::LIMITS;
                }
                self.limits();
            }
            Msg::Release(a) => self.newest(a),
            Msg::Fetched(v) => {
                if st.update.busy() {
                    st.update.stage = Stage::Fetching(v);
                    self.dirty |= topic::UPDATE;
                }
            }
            Msg::Updated(Ok(())) => {
                st.update.stage = Stage::Ready;
                self.dirty |= topic::UPDATE;
                self.keep_timer();
                self.quit();
            }
            Msg::Updated(Err(e)) => {
                if self.panel() != Some(&What::Update) {
                    self.say(tr("That did not work"), &e);
                }
                self.st.update.stage = Stage::Failed(e);
                self.dirty |= topic::UPDATE;
            }
            Msg::Agents(now) => {
                if now != st.agents {
                    self.agents(now);
                }
            }
            Msg::Wallpaper(small, accent, blurred) => {
                st.wallpaper = Some(Bitmap::new(small.w, small.h, small.bgra));
                self.walls = blurred.into_iter().map(|(id, p, strip)| (id, (Bitmap::new(p.w, p.h, p.bgra), Rc::new(strip)))).collect();
                let accent = accent.unwrap_or(smooth_core::color::rgb(0x7aa2f7));
                let glass = !self.walls.is_empty();
                if accent != st.accent || glass {
                    st.accent = accent;
                    self.look();
                    self.restyle();
                }
                self.dirty |= topic::WALL;
            }
            Msg::Scenery(views) => {
                for v in views {
                    let Some(wall) = self.walls.get_mut(&v.screen) else { continue };
                    let soft = v.soft.map(|p| Bitmap::new(p.w, p.h, p.bgra));
                    wall.1 = Rc::new(v.strip);
                    if let Some(b) = &soft {
                        wall.0 = b.clone();
                    }
                    if let Some(s) = self.screens.iter_mut().find(|s| s.m.id == v.screen) {
                        let _ = s.scenery(&wall.1, v.lens, soft.as_deref());
                    }
                }
                self.to.scenery.shown();
            }
            Msg::Wallpapers(v) => {
                st.wallpapers = v;
                self.dirty |= topic::WALL;
            }
            Msg::ChosenIcon(id, path) => self.set(move |c| {
                c.bar.icons.insert(id.clone(), path.clone());
            }),
            Msg::Picked(p) => self.picked(p),
            Msg::Wow(ev) => self.wow_event(ev),
            Msg::PinsSynced(v) => {
                if st.cfg.bar.sync_windows_pins {
                    st.taskbar_pins = v.iter().map(|p| p.id.clone()).collect();
                    st.shortcuts = v;
                    self.mend_pins();
                    self.windows();
                }
            }
            Msg::Lyrics(k, mut res) => {
                if st.wow.lyrics_key == k {
                    let front = st.media.order.first().copied().unwrap_or(crate::playing::OWN);
                    let video = st.media.heard(front).is_some_and(|p| p.kind == smooth_core::media::Kind::Video);
                    let sung = res.as_ref().is_some_and(|r| r.synced && !r.lines.is_empty());
                    if video && !sung {
                        // Something else that is called alike.
                        res = None;
                    }
                    st.wow.lyrics = res;
                    let cur = st.wow.lyrics.as_ref().and_then(|l| wowisland_wow::lyrics::current_line(l, st.front_at()?.0));
                    let cur = cur.map(|x| (x.0, x.1.to_string()));
                    (st.wow.lyric_idx, st.wow.lyric_line) = (cur.as_ref().map(|x| x.0), cur.map(|x| x.1));
                    if video && sung {
                        st.media.sung(front);
                    }
                    self.arranged();
                    self.dirty |= topic::TOP | topic::WOW | topic::MEDIA;
                }
            }
            Msg::Spotify(mut s) => {
                let mine = matches!(&self.grab, crate::input::Grab::Slide(Slide::SpotifyVolume, ..)) || st.wow.spotify_turned.is_some_and(|t| t.elapsed() < Duration::from_secs(4));
                if let Some(old) = st.wow.spotify.as_ref().filter(|o| mine && o.device == s.device) {
                    s.volume = s.volume.and(old.volume);
                }
                s.supports_volume &= st.wow.spotify_deaf.as_ref() != Some(&s.device);
                st.wow.spotify = Some(s);
                self.dirty |= topic::WOW | topic::TOP;
            }
            Msg::SpotifyDeaf(why) => {
                if let Some(s) = &mut st.wow.spotify {
                    (s.volume, s.supports_volume) = (None, false);
                    st.wow.spotify_deaf = Some(s.device.clone());
                }
                st.wow.spotify_turned = None;
                self.dirty |= topic::WOW | topic::TOP;
                self.link.send(Msg::ToastMsg(why));
            }
            Msg::Mullvad(s, rel) => {
                st.wow.mullvad = s;
                if let Some(r) = rel {
                    st.wow.mullvad_relays = r;
                }
                self.dirty |= topic::WOW | topic::TOP | topic::VIEW;
            }
            Msg::LocalSendDevices(v) => {
                st.wow.localsend_devices = v;
                self.dirty |= topic::WOW | topic::TOP;
            }
            Msg::LocalSendStatus(s) => {
                st.wow.localsend_status = s;
                self.dirty |= topic::WOW | topic::TOP;
            }
            Msg::OcrResult(t, q) => {
                st.wow.ocr_busy = false;
                st.wow.ocr_text = t;
                st.wow.ocr_qr = q;
                self.dirty |= topic::WOW | topic::TOP;
            }
            Msg::ClaudeAccounts(v) => {
                st.wow.claude_accounts = v;
                self.dirty |= topic::WOW | topic::TOP | topic::LIMITS;
            }
            Msg::GeminiAccounts(v) => {
                st.wow.gemini_accounts = v;
                self.dirty |= topic::WOW | topic::TOP | topic::LIMITS;
            }
            Msg::LocalPlayerTracks(v) => {
                st.wow.player_tracks = v;
                self.dirty |= topic::WOW | topic::TOP;
            }
            Msg::LocalLive(live, cover_px) => {
                if let Some((id, px)) = cover_px {
                    let tint = smooth_core::color::accent(&px.rgba());
                    st.wow.local_cover = Some((id, Bitmap::new(px.w, px.h, px.bgra), tint));
                }
                if live.is_none() {
                    st.wow.local_cover = None;
                }
                st.wow.local_live = live;
                self.arranged();
                self.dirty |= topic::WOW | topic::TOP;
            }
            Msg::GrabProbed(seq, url, res) => {
                if seq == st.wow.grab.probe_seq {
                    st.wow.grab.probing = false;
                    match res {
                        Ok(d) => {
                            let is_gif = d["is_gif"].as_bool().unwrap_or(false);
                            let is_music = !d["music"].is_null() && d["music"] != serde_json::Value::Bool(false);
                            let has_mix_pl = !d["mix"].is_null() && !d["playlist"].is_null();
                            let has_list = !d["list"].is_null();
                            let first_h = d["videos"].as_array().and_then(|a| a.first()).and_then(|v| v["h"].as_u64()).unwrap_or(0) as u32;
                            st.wow.grab.fmt = first_h;
                            st.wow.grab.mix_n = if has_mix_pl {
                                let len = d["mix"]["entries"].as_array().map(|a| a.len() as u32).unwrap_or(25);
                                25.min(len.max(1))
                            } else {
                                0
                            };
                            st.wow.grab.list_all = has_list;
                            st.wow.grab.kind = if is_gif {
                                "gif".into()
                            } else if is_music || has_mix_pl {
                                "audio".into()
                            } else {
                                "video".into()
                            };
                            st.wow.grab.url = url;
                            st.wow.grab.info = Some(d);
                            st.wow.grab.err = None;
                        }
                        Err(e) => {
                            st.wow.grab.info = None;
                            st.wow.grab.err = Some(e);
                        }
                    }
                    self.dirty |= topic::WOW | topic::TOP;
                }
            }
            Msg::IphoneDiag(d) => {
                if !st.wow.iphone.connected && d.last.connected {
                    st.wow.iphone = d.last.clone();
                }
                st.wow.iphone_diag = Some(d);
                self.dirty |= topic::VIEW | topic::WOW | topic::TOP;
            }
            Msg::ToastMsg(msg) => {
                self.island_says(msg, String::new(), crate::ui::g::INFO, false);
            }
        }
    }

    fn wow_event(&mut self, ev: wowisland_wow::WowEvent) {
        use wowisland_wow::WowEvent;
        match ev {
            WowEvent::Secret(sec) => {
                if self.st.cfg.top_island.chime && !self.quiet() {
                    wowisland_wow::play_chime();
                }
                if let Some(code) = &sec.code {
                    self.st.code = Some(Code { digits: code.clone(), from: sec.from.clone(), copied: sec.copied, until: Instant::now() + CODE });
                    self.dirty |= topic::PILL;
                }
                self.st.wow.secret = Some((sec, Instant::now() + SECRET));
            }
            WowEvent::GmailStatus(gs) => {
                if let Some(x) = self.st.wow.gmail_statuses.iter_mut().find(|s| s.account.eq_ignore_ascii_case(&gs.account)) {
                    *x = gs;
                } else {
                    self.st.wow.gmail_statuses.push(gs);
                }
            }
            WowEvent::Mail(m) => {
                if self.st.cfg.top_island.chime && !self.quiet() {
                    wowisland_wow::play_chime();
                }
                if !self.quiet() && self.st.cfg.top_island.enabled {
                    let secs = Duration::from_secs(self.st.cfg.alerts.seconds as u64);
                    let kind = TopTransientKind::Mail { account: m.account.clone(), from: m.from.clone(), subject: m.subject.clone(), snippet: m.snippet.clone() };
                    self.st.wow.tell(kind, secs);
                }
                self.st.wow.mails.insert(0, (m.account, m.from, m.subject, m.snippet));
                self.st.wow.mails.truncate(20);
            }
            WowEvent::Downloads(v) => self.st.wow.downloads = v,
            WowEvent::DownloadDone(d) => {
                let done = TopTransientKind::Done { title: d.name, sub: crate::ui::bytes(d.size), path: d.path, thumb: d.thumb.unwrap_or_default(), music: false };
                self.st.wow.tell(done, Duration::from_secs(7));
            }
            WowEvent::GrabSetup(v) => self.st.wow.grab_setup = v,
            WowEvent::Grab(v) => self.st.wow.grab_jobs = v,
            WowEvent::GrabDone(j) => {
                match (j.status.as_str(), j.path) {
                    ("done", Some(path)) => {
                        let sub = if j.files > 1 { format!("{} · {} {}", j.label, j.files, tr("files")) } else { j.label };
                        let done = TopTransientKind::Done { title: j.title, sub, path, thumb: j.thumb.unwrap_or_default(), music: j.kind == "audio" };
                        self.st.wow.tell(done, Duration::from_secs(7));
                    }
                    ("error", _) => self.island_says(tr("The download failed").into(), j.error.unwrap_or(j.title), crate::ui::g::DOWNLOAD, true),
                    _ => {}
                }
                jobs::load_local_tracks(&self.link);
            }
            WowEvent::Discord(v) => {
                let prev_ch = self.st.wow.discord.channel.as_ref().map(|c| c.id.clone());
                let next_ch = v.channel.as_ref().map(|c| c.id.clone());
                if prev_ch.is_some() && prev_ch == next_ch && self.st.cfg.top_island.enabled {
                    let me = &v.me;
                    for m in &v.members {
                        if &m.id != me && !self.st.wow.discord.members.iter().any(|old| old.id == m.id) {
                            self.st.wow.tell(TopTransientKind::DiscordPresence { name: m.name.clone(), avatar: m.avatar.clone(), joined: true }, Duration::from_millis(2800));
                            break;
                        }
                    }
                    for old in &self.st.wow.discord.members.clone() {
                        if &old.id != me && !v.members.iter().any(|m| m.id == old.id) {
                            self.st.wow.tell(TopTransientKind::DiscordPresence { name: old.name.clone(), avatar: old.avatar.clone(), joined: false }, Duration::from_millis(2800));
                            break;
                        }
                    }
                }
                self.st.wow.discord = v;
            }
            WowEvent::Claude(v) => match v.get("t").or_else(|| v.get("type")).and_then(|t| t.as_str()) {
                Some("delta") => {
                    let txt = v.get("text").and_then(|t| t.as_str()).unwrap_or("");
                    if let Some(last) = self.st.wow.claude_messages.last_mut().filter(|m| !m.user) {
                        last.text.push_str(txt);
                    } else {
                        self.st.wow.claude_messages.push(ClaudeChatMsg { user: false, text: txt.to_string(), tool: None });
                    }
                }
                Some("tool") => {
                    let name = v.get("name").or_else(|| v.get("tool")).and_then(|t| t.as_str()).unwrap_or("");
                    let detail = v.get("detail").and_then(|t| t.as_str()).unwrap_or("");
                    let tool = (!name.is_empty()).then(|| if detail.is_empty() { name.to_string() } else { format!("{name}: {detail}") });
                    if let Some(last) = self.st.wow.claude_messages.last_mut().filter(|m| !m.user) {
                        last.tool = tool;
                    } else if tool.is_some() {
                        self.st.wow.claude_messages.push(ClaudeChatMsg { user: false, text: String::new(), tool });
                    }
                }
                Some("done") => {
                    self.st.wow.claude_streaming = false;
                    if let Some(err) = v.get("error").and_then(|t| t.as_str()).filter(|s| !s.is_empty()) {
                        self.st.wow.claude_messages.push(ClaudeChatMsg { user: false, text: err.to_string(), tool: None });
                    }
                }
                Some("error") => {
                    self.st.wow.claude_streaming = false;
                    let msg = v.get("message").and_then(|t| t.as_str()).unwrap_or("Error");
                    self.st.wow.claude_messages.push(ClaudeChatMsg { user: false, text: msg.to_string(), tool: None });
                }
                Some("rate") => {}
                Some("status") => self.st.wow.claude_status = v,
                _ => self.st.wow.claude_status = v,
            },
            WowEvent::Game(g) => self.st.wow.games = g,
            WowEvent::Lol(c) => self.st.wow.lol = c,
            WowEvent::Iphone(ip) => {
                let was = &self.st.wow.iphone;
                let notify = (!was.connected && ip.connected && ip.battery.is_some())
                    || (!was.charging && ip.charging && ip.battery.is_some())
                    || (!was.full && ip.full);
                if notify && self.st.cfg.top_island.enabled {
                    let name = if ip.name.is_empty() { "iPhone".into() } else { ip.name.clone() };
                    self.st.wow.tell(TopTransientKind::Charge { name, battery: ip.battery, charging: ip.charging, full: ip.full }, Duration::from_millis(4500));
                }
                self.st.wow.iphone = ip;
            }
            WowEvent::MusicNow(id) => self.st.wow.player_now = (!id.is_empty()).then_some(id),
            WowEvent::MediaPoke => {
                let cov = self.st.wow.local_cover.as_ref().map(|c| c.0.clone());
                jobs::refresh_local_live(&self.link, cov);
                self.dirty |= topic::MEDIA | topic::TOP;
            }
            WowEvent::Screenshot(_) | WowEvent::ShotInfo(_) | WowEvent::Log(_) => {}
        }
        self.dirty |= topic::WOW | topic::TOP;
    }

    // The desktop around.

    /// Everything about how it looks: language, colours, motion.
    pub fn look(&mut self) {
        let (cfg, sys) = (&self.st.cfg, self.st.look);
        smooth_core::i18n::set_lang(match cfg.general.language {
            Lang::Auto if sys.french => smooth_core::i18n::LangCode::Fr,
            Lang::Auto if sys.polish => smooth_core::i18n::LangCode::Pl,
            Lang::Auto => smooth_core::i18n::LangCode::En,
            Lang::En => smooth_core::i18n::LangCode::En,
            Lang::Fr => smooth_core::i18n::LangCode::Fr,
            Lang::Pl => smooth_core::i18n::LangCode::Pl,
        });
        let dark = match cfg.look.theme {
            Theme::Dark => true,
            Theme::Light => false,
            Theme::Auto => sys.dark,
        };
        let accent = match cfg.look.accent.as_str() {
            "windows" => sys.accent.map(|c| smooth_core::color::readable(smooth_core::color::rgb(c))),
            c => Color::parse(c),
        };
        let accent = accent.unwrap_or(self.st.accent);
        self.motion = Motion {
            style: if cfg.look.style == MotionStyle::Calm { Style::Calm } else { Style::Springy },
            speed: match cfg.look.speed {
                MotionSpeed::Relaxed => Speed::Relaxed,
                MotionSpeed::Normal => Speed::Normal,
                MotionSpeed::Snappy => Speed::Snappy,
            },
            reduced: !sys.animations,
        };
        self.st.ink = accent;
        self.st.pal = Palette::new(dark, accent, cfg.look.tint);
    }
    /// Without transparency in Windows there is nothing to blur.
    fn solid(&self) -> bool {
        !self.st.look.transparency || self.st.cfg.look.glass == Glass::Solid
    }
    fn wallpaper_glass(&self) -> bool {
        self.st.cfg.look.glass == Glass::Wallpaper || (self.st.cfg.look.glass == Glass::Live && !util::win11())
    }
    pub fn restyle(&mut self) {
        let solid = self.solid();
        let use_wall = self.wallpaper_glass();
        for s in &mut self.screens {
            let wall = self.walls.get(&s.m.id).filter(|_| use_wall);
            let _ = s.restyle(&self.st, self.motion, solid, wall);
        }
        self.dirty = topic::ALL;
    }
    pub fn wallpaper(&self) {
        let area = |s: &Overlay| (s.m.x, s.m.y, s.m.w, s.m.h);
        let screens = if self.wallpaper_glass() { self.screens.iter().map(|s| (s.m.id, area(s))).collect() } else { vec![] };
        let main = self.screens.first().map_or((0, 0, 1, 1), area);
        // The bar in its largest size, and what the edges of the glass can see beyond it.
        let reach = self.screens.iter().map(|s| 110.0 * s.scale / s.m.h.max(1) as f32).fold(0.0, f32::max);
        self.to.scenery.ask(Ask { main, screens, top: self.st.cfg.bar.edge == Edge::Top, reach });
    }

    fn monitors(&self) -> Vec<util::Monitor> {
        let all = util::monitors();
        match self.run.screens {
            0 if self.st.cfg.bar.all_screens => all,
            0 => all.into_iter().take(1).collect(),
            bits => all.into_iter().enumerate().filter(|(n, _)| bits >> n & 1 == 1).map(|m| m.1).collect(),
        }
    }
    fn build(&mut self) -> Result<()> {
        self.screens.clear();
        for m in self.monitors() {
            self.screens.push(Overlay::new(&self.gfx, &self.st, &m)?);
        }
        for s in &self.screens {
            crate::drop::accept(s.input);
        }
        self.st.monitor = self.screens.first().map_or(0, |s| s.m.id);
        self.st.main = self.st.monitor;
        let px = if self.screens.iter().any(|s| s.scale > 1.55) { 96 } else { 64 };
        if crate::icons::SIZE.swap(px, Relaxed) != px {
            self.st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
        }
        self.restyle();
        self.reserve();
        Ok(())
    }
    /// Screens came, went or changed size.
    fn rebuild(&mut self) {
        let same = {
            let now = self.monitors();
            now.len() == self.screens.len() && now.iter().zip(&self.screens).all(|(a, b)| *a == b.m)
        };
        if same {
            if self.gfx.recover() {
                self.restyle();
            }
            return;
        }
        self.start_over();
        let _ = self.to.light.send(power::Cmd::Refresh);
    }
    pub fn start_over(&mut self) {
        (self.shown, self.hover, self.pointer, self.focus, self.switch_cursor) = (Shown::default(), None, None, None, None);
        self.grab = crate::input::Grab::None;
        self.gfx.recover();
        if self.build().is_ok() {
            if self.failed >= GIVE_BACK {
                self.take_over();
            }
            self.failed = 0;
        } else {
            self.after(Tick::Display, 2000);
            self.failed += 1;
            if self.failed == GIVE_BACK && !self.run.trial {
                // Nothing to show, so nobody should have to do without the real one.
                keys::stop();
                tray::stop();
                taskbar::give_back(Duration::ZERO);
            }
        }
        self.wallpaper();
        self.look_around();
    }

    /// Hide the taskbar, take the keys: whatever the settings say.
    pub fn take_over(&mut self) {
        let g = &self.st.cfg.general;
        let on = !self.run.trial;
        keys::WIN.store(on && g.win_key, Relaxed);
        keys::ALT_TAB.store(on && g.alt_tab, Relaxed);
        keys::VOLUME.store(on && g.media_keys, Relaxed);
        // The list of Windows does the job when ours has nothing to show.
        let clips = g.clips_key && self.st.cfg.feeds.clipboard;
        keys::CLIPS.store(on && clips, Relaxed);
        if on && !self.game && (g.win_key || g.alt_tab || g.media_keys || clips) {
            keys::start(self.link.post(Msg::Key));
        } else {
            keys::stop();
        }
        if on && g.replace_taskbar {
            taskbar::hide();
            self.after(Tick::Cover, 500);
            // Better before there is a tray host of ours in between, but not at any price.
            taskbar::finish(Duration::from_millis(300));
            tray::start(self.link.post(Msg::Tray));
        } else if on {
            tray::stop();
            taskbar::give_back(Duration::ZERO);
            self.st.tray.clear();
        }
        self.reserve();
    }
    /// Keep maximised windows off the bar, or keep an eye on whether they reach it.
    fn reserve(&mut self) {
        let c = &self.st.cfg;
        wins::FOLLOW.store(c.bar.hide == Hide::Covered, Relaxed);
        let on = c.bar.reserve_space && c.bar.hide == Hide::Never && c.general.replace_taskbar && !self.run.trial;
        for s in &mut self.screens {
            s.reserve(&self.st, on);
        }
    }

    pub fn refresh_apps(&mut self) {
        if self.apps_at.is_none_or(|t| t.elapsed().as_secs() > 600) {
            self.apps_at = Some(Instant::now());
            jobs::apps(&self.link);
        }
    }
    /// Look at the apps again in `ms`, and twice more: Windows takes some seconds to put a new shortcut into its own
    /// list, or to drop one, and does not say when it has.
    fn apps_changed(&mut self, ms: u64) {
        self.apps_at = None;
        self.apps_again = vec![10_000, 4000];
        self.later(Tick::Apps, ms);
    }
    fn refresh_search(&mut self) {
        if self.panel() != Some(&What::Start) {
            return;
        }
        let q = self.st.draft(Field::Search).to_string();
        if q.trim().is_empty() {
            return;
        }
        self.st.results = crate::search::refresh(&self.st, &q, &self.st.results);
        self.st.selected = self.st.selected.min(self.st.results.len().saturating_sub(1));
    }

    /// Exchange pins that cannot be started for the apps they stand for.
    fn mend_pins(&mut self) {
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let mend = |v: &[String]| smooth_core::tasks::mend(v, &st.shortcuts, &apps);
        let (bar, start) = (st.cfg.bar.pins.as_deref().map(mend), st.cfg.bar.start_pins.as_deref().map(mend));
        st.taskbar_pins = mend(&st.taskbar_pins);
        self.set(|c| (c.bar.pins, c.bar.start_pins) = (bar, start));
    }

    /// What plays has changed: put it in order, and see to the words of what is in front now.
    pub fn arranged(&mut self) {
        let was = self.st.media.order.clone();
        self.cancel(Tick::Front);
        if let Some(s) = self.st.arrange() {
            self.after(Tick::Front, (s * 1000.0) as u64 + 50);
        }
        let st = &mut self.st;
        if st.media.order != was {
            self.dirty |= topic::MEDIA | topic::TOP;
        }
        if st.anything_plays() {
            st.wow.last_playing_at = Some(Instant::now());
        }
        let song = match st.media.order.first() {
            Some(&crate::playing::OWN) => st.wow.local_live.as_ref().map(|l| (format!("local:{}", l.track_id), &l.artist, &l.title, l.duration)),
            Some(k) => st.media.heard(*k).filter(|p| p.may_be_sung()).map(|p| (format!("{}—{}", p.track.artist, p.track.title), &p.track.artist, &p.track.title, p.track.duration)),
            None => None,
        };
        let key = song.as_ref().map_or("", |s| s.0.as_str());
        if key != st.wow.lyrics_key {
            let key = key.to_string();
            if let Some((_, artist, title, duration)) = song.filter(|s| !s.2.is_empty()) {
                jobs::fetch_lyrics(&self.link, key.clone(), artist.clone(), title.clone(), duration);
            }
            st.wow.lyrics_key = key;
            (st.wow.lyrics, st.wow.lyric_line, st.wow.lyric_idx) = (None, None, None);
        } else if st.wow.lyrics.is_some() && st.front_at().is_some_and(|f| f.1) {
            self.after(Tick::Lyrics, 200);
        }
    }

    /// Read the list of windows and match them with apps.
    pub fn windows(&mut self) {
        let list = self.lister.list();
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let mut owner = HashMap::new();
        for w in &list {
            let own = smooth_core::tasks::own_shortcut(&w.aumid, &st.shortcuts, &apps).map(str::to_string);
            let app = || smooth_core::tasks::match_app(&w.aumid, &w.exe, &apps).map(|i| st.apps[i].id.clone());
            let id = own.or_else(app).unwrap_or_else(|| {
                // A pinned program that is not in the app list goes by its path.
                if !w.exe.is_empty() {
                    w.exe.clone()
                } else {
                    w.aumid.clone()
                }
            });
            owner.insert(w.hwnd, id);
        }
        let pairs: Vec<(isize, String)> = list.iter().map(|w| (w.hwnd, owner[&w.hwnd].clone())).collect();
        let pins = st.pins().to_vec();
        if st.cfg.bar.pins.is_none() && self.pins_were != pins {
            // The taskbar's pins arrive after the first look at the windows, and again with better ids. An arrangement
            // of one's own is in the settings.
            smooth_core::tasks::pins_first(&mut st.order, &pins);
            self.pins_were.clone_from(&pins);
        }
        let tasks = smooth_core::tasks::arrange(&mut st.order, &pins, &pairs, &st.cfg.bar.hidden_apps);
        for id in owner.values() {
            if id.contains(":\\") && !st.apps.iter().any(|a| a.id == *id) && !st.names.contains_key(id) {
                st.names.insert(id.clone(), util::file_stem(id));
                jobs::describe(&self.link, id.clone());
            }
        }
        if tasks != st.tasks || list != st.wins {
            self.dirty |= topic::APPS;
        }
        st.attention.retain(|h| owner.contains_key(h));
        (st.wins, st.owner, st.tasks) = (list, owner, tasks);
        let pages = st.wins.iter().filter(|w| smooth_core::media::browser(&w.exe) || smooth_core::media::browser(&w.aumid)).map(|w| w.title.as_str());
        if st.media.look(pages) {
            self.arranged();
            self.dirty |= topic::MEDIA | topic::TOP;
        }
        self.activated();
        if let Some(p) = &self.passing {
            if let Some(h) = self.st.wins.iter().find(|w| !w.minimized && !p.known.contains(&w.hwnd)).map(|w| w.hwnd) {
                self.pass_to(h);
            }
        }
    }

    /// Step aside on screens where something covers everything; let go of the keys during games.
    pub fn look_around(&mut self) {
        let front = wins::foreground();
        let mut covered: Vec<isize> = vec![];
        self.reached.clear();
        for s in &self.screens {
            let reaches = |w: &wins::Win| !w.minimized && wins::reaches(w.hwnd, s.m.id, s.area(&self.st));
            if self.st.cfg.bar.hide == Hide::Covered && self.st.wins.iter().any(reaches) {
                self.reached.push(s.m.id);
            }
            // What is in front on that screen decides, not only what has the keyboard.
            let top = self.st.wins.iter().find(|w| w.monitor == s.m.id && !w.minimized).map(|w| w.hwnd);
            if [Some(front), top].into_iter().flatten().any(|h| wins::fullscreen(h) == Some(s.m.id)) {
                covered.push(s.m.id);
            }
        }
        let game = self.st.cfg.games.step_aside && !covered.is_empty() && {
            let exe = self.st.wins.iter().find(|w| w.hwnd == front).map(|w| w.exe.to_lowercase()).unwrap_or_default();
            let known = exe.contains("\\steamapps\\common\\") || self.st.cfg.games.exes.iter().any(|e| exe.ends_with(&e.to_lowercase())) || wins::listed_game(&exe);
            wins::fullscreen(front).is_some() && known || wins::game_running()
        };
        if game != self.game {
            self.game = game;
            if game {
                self.close(false);
                keys::stop();
            } else {
                self.take_over();
            }
            for s in &self.screens {
                s.vanish(game);
            }
            self.dirty |= topic::CLOCK;
        }
        if let Some(m) = self.revealed {
            // Shown by the pointer at the edge; hidden again once the pointer is elsewhere.
            let near = !covered.contains(&m) && self.screens.iter().any(|s| s.m.id == m && self.near(s));
            let busy = self.shown.panel.is_some() || self.shown.menu.is_some() || !matches!(self.grab, crate::input::Grab::None);
            if !near && !busy {
                self.revealed = None;
            } else {
                self.after(Tick::Look, 400);
            }
        }
        self.covered = covered;
        let locked = self.st.cfg.top_island.game_hover_lock && wowisland_wow::games::is_game_foreground(!self.covered.is_empty());
        if locked != self.st.wow.game_locked {
            self.st.wow.game_locked = locked;
            if locked {
                self.st.wow.top_expanded = false;
                self.st.wow.top_pinned = false;
            }
            self.dirty |= topic::TOP;
        }
        self.aside();
    }
    /// Show as much of the bar on each screen as is wanted there.
    pub fn aside(&mut self) {
        for n in 0..self.screens.len() {
            let id = self.screens[n].m.id;
            let full = self.covered.contains(&id);
            self.screens[n].keep_off(&self.st, full);
            let s = &self.screens[n];
            let away = full || self.st.cfg.bar.hide == Hide::Always || self.reached.contains(&id);
            // It does not leave from under the pointer, except for something that is full screen.
            if away && !full && s.side == Side::Here && self.revealed.is_none() && self.near(s) {
                self.revealed = Some(id);
                self.after(Tick::Look, 400);
            }
            let s = &self.screens[n];
            let panel = self.shown.panel.as_ref().filter(|p| p.monitor == id).map(|p| in_the_middle(&p.what));
            let cargo = self.shown.cargo.as_ref().is_some_and(|c| s.concerns(c)) || self.taking.as_ref().is_some_and(|t| s.touches(t.size, t.at));
            let menu = self.shown.menu.as_ref().is_some_and(|p| p.monitor == id);
            // A screenshot preview can float above the pill while the other islands stay hidden.
            let shot = panel.is_some() && self.panel() == Some(&What::Shot);
            // Nor does the pill, while it is pointed at.
            let pointed = s.side == Side::Pill && matches!(self.hover, Some((w, Slot::Bar(Island::Pill), _)) if w == s.input);
            let top_on = s.m.primary && self.st.cfg.top_island.enabled && !(full && self.st.cfg.top_island.hide_in_fullscreen);
            let side = Side::of(Scene {
                away,
                revealed: self.revealed == Some(id),
                used: panel == Some(false) && !shot || panel.is_none() && menu,
                middle: panel == Some(true) || cargo || self.shown.picker.as_ref().is_some_and(|p| p.monitor == id) || top_on,
                news: pointed || shot || self.news(full),
            });
            if s.side != side {
                let from = self.along(&self.screens[n]);
                self.screens[n].step_aside(&self.st, self.motion, side, from);
                self.dirty |= topic::CLOCK;
            }
            if pointed {
                self.after(Tick::Look, 400);
            }
        }
    }
    /// Has the pill something to say that is worth coming out for? Over a video only the volume is.
    fn news(&self, full: bool) -> bool {
        let (st, now) = (&self.st, Instant::now());
        let secs = Duration::from_secs(st.cfg.alerts.seconds as u64);
        // A code is offered for longer than anyone wants the pill in the way.
        let code = st.code.as_ref().is_some_and(|c| c.until > now && (c.copied || c.until - now + secs > CODE));
        let shot = st.shot.is_some_and(|s| s.until > now);
        st.volume_until.is_some_and(|t| t > now) || !full && (shot || st.toast.as_ref().is_some_and(|t| t.until > now) || code)
    }
    /// Where the pointer is on the desktop. Automatic checks only pretend to have one.
    pub fn pointer(&self) -> (i32, i32) {
        if self.run.hands_off {
            self.last
        } else {
            util::cursor()
        }
    }
    /// How far the pointer is from the edge the bar is at, if it is on that screen.
    pub fn depth(&self, s: &Overlay) -> Option<i32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then_some(if self.st.cfg.bar.edge == Edge::Bottom { s.m.y + s.m.h - y } else { y - s.m.y })
    }
    /// Where along the bar the pointer is, if it is on that screen.
    fn along(&self, s: &Overlay) -> Option<f32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then(|| s.point(x - s.m.x, 0).0)
    }
    pub fn at_edge(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) <= (6.0 * s.scale).max(4.0))
    }
    fn near(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) < 80.0 * s.scale)
    }

    fn power(&mut self) {
        let b = power::battery();
        if b != self.st.battery {
            self.st.battery = b;
            self.dirty |= topic::POWER;
        }
    }
    /// Give the time since the last look to the app that was in front, unless nobody was there.
    fn screen_time(&mut self) {
        let now = util::now();
        let secs = now - self.used.1;
        self.used.1 = now;
        if self.visible && (1..=300).contains(&secs) && util::idle_seconds() < 180 && !self.used.0.is_empty() {
            let id = self.used.0.clone();
            self.st.screen.add(self.st.today(), &id, secs);
            self.unsaved.screen = true;
            self.after(Tick::Save, 60_000);
            self.dirty |= topic::SCREEN;
        }
    }

    // Panels.

    pub fn panel(&self) -> Option<&What> {
        self.shown.panel.as_ref().map(|p| &p.what)
    }
    /// The screen to open something on when nobody said which.
    pub fn here(&self) -> isize {
        let (x, y) = util::cursor();
        let m = util::monitor_at(x, y);
        if self.screens.iter().any(|s| s.m.id == m) {
            m
        } else {
            self.st.monitor
        }
    }
    pub fn screen(&self, id: isize) -> Option<&Overlay> {
        self.screens.iter().find(|s| s.m.id == id)
    }

    /// Open a panel. `from`: what it belongs to; found out when not given.
    pub fn open(&mut self, what: What, monitor: Option<isize>, from: Option<Rect>) {
        self.clear_tray_menu();
        self.close_menu();
        self.cancel(Tick::Unhover);
        // A screen that has just lost its bar cannot show anything.
        let monitor = monitor.filter(|m| self.screen(*m).is_some()).unwrap_or_else(|| match &self.shown.panel {
            Some(p) => p.monitor,
            None => self.here(),
        });
        let island = match &what {
            What::Widget(i) => *i,
            What::Weather | What::Quick(_) | What::Calendar => Island::Status,
            What::Start | What::Windows(_) => Island::Apps,
            _ => Island::Pill,
        };
        let from = from.or_else(|| {
            let s = self.screen(monitor)?;
            let use_button = matches!(what, What::Start) || (crate::overlay::panel_owner(&what).is_some() && crate::overlay::grows_from(&self.st, &what).is_none());
            if !use_button {
                return s.island(island).or_else(|| s.island(Island::Pill));
            }
            // Keyboard shortcuts and deeper Quick settings pages use the same button as a click.
            let target = if matches!(what, What::Quick(_)) { &What::Quick(Quick::Main) } else { &what };
            let bar = s.surface(Slot::Bar(island)).or_else(|| s.surface(Slot::Bar(Island::Pill)))?;
            let button = bar.page.out.spots.iter().find(|b| matches!(&b.act, Act::Toggle(w) if w == target));
            Some(button.map_or(bar.rect, |b| b.r.offset(bar.rect.x, bar.rect.y)))
        });
        let fresh = self.panel() != Some(&what);
        let was = std::mem::take(&mut self.soft);
        self.shown.panel = Some(Panel { what: what.clone(), monitor, from: from.unwrap_or(rect(0.0, 0.0, 0.0, 0.0)) });
        self.passing = None;
        self.shown.tip = None;
        self.st.monitor = monitor;
        self.focus = None;
        self.set_field(None);
        if fresh {
            self.switch_cursor = matches!(what, What::Switcher).then(|| self.pointer());
        }
        if fresh || was {
            self.prepare(&what);
        }
        self.dirty |= topic::VIEW;
        if what != What::Switcher && !self.run.hands_off {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                let front = wins::foreground();
                if front != h {
                    if !self.screens.iter().any(|s| s.input == front) {
                        self.before = front;
                    }
                    win::focus(h);
                }
            }
        }
    }
    /// Open by pointing: no keyboard, and it leaves with the pointer.
    pub fn open_soft(&mut self, what: What, monitor: isize, from: Rect) {
        self.shown.panel = Some(Panel { what, monitor, from });
        self.shown.tip = None;
        self.soft = true;
        self.dirty |= topic::VIEW;
    }
    /// Have ready what a panel is going to show.
    fn prepare(&mut self, w: &What) {
        self.st.mixer = false;
        let watch = matches!(w, What::Quick(Quick::Sound));
        let _ = self.to.audio.send(audio::Cmd::Watch(watch));
        match w {
            What::Start => {
                self.st.drafts.insert(Field::Search, TextBox::default());
                (self.st.results, self.st.selected) = (vec![], 0);
                self.set_field(Some(Field::Search));
                self.refresh_apps();
                if self.st.cfg.search.recent {
                    jobs::recent(&self.link);
                }
            }
            What::Clips => self.open_clips(),
            What::Home | What::Calendar => {
                self.st.day = self.st.today();
                self.st.now = util::local_now();
            }
            What::Quick(q) => {
                self.st.mode = power::mode();
                self.st.plans = power::plans();
                let _ = self.to.light.send(power::Cmd::Refresh);
                match q {
                    Quick::Wifi | Quick::Bluetooth => {
                        self.forget_password();
                        self.after(Tick::Rescan, 0);
                    }
                    Quick::Main => {
                        let _ = self.to.net.send(net::Cmd::Refresh);
                    }
                    Quick::Mullvad => jobs::refresh_mullvad(&self.link, true),
                    _ => {}
                }
            }
            What::Update if self.st.update.release.is_none() => self.look_for_update(),
            What::Widget(Island::Wallpaper) => jobs::wallpapers(&self.link),
            What::Widget(Island::Ai) => self.after(Tick::Limits, 0),
            What::Widget(Island::ScreenTime) => {
                self.st.screen_day = 0;
                self.screen_time();
            }
            What::Widget(Island::Memory | Island::Cpu | Island::Disk | Island::Network) => {
                self.st.top.clear();
                self.later(Tick::Stats, 0);
            }
            What::Settings(Page::Phone) => {
                self.st.drafts.remove(&Field::Find);
                jobs::refresh_iphone_diag(&self.link);
            }
            What::Settings(Page::Ai) => {
                self.st.drafts.remove(&Field::Find);
                let wc = wowisland_wow::config::get();
                self.st.drafts.insert(Field::ClaudeDir, TextBox::new(&wc.claude_dir));
                self.st.drafts.insert(Field::GeminiClient, TextBox::new(&wc.gemini_client_id));
                self.st.claude_ready = crate::install::claude_ready();
                self.after(Tick::Limits, 0);
            }
            What::Settings(Page::Accounts) => {
                self.st.drafts.remove(&Field::Find);
                let wc = wowisland_wow::config::get();
                self.st.drafts.insert(Field::SpotifyClient, TextBox::new(&wc.spotify_client_id));
                self.st.drafts.insert(Field::DiscordClient, TextBox::new(&wc.discord_client_id));
                self.st.wow.gmail_statuses = wowisland_wow::gmail::statuses();
            }
            What::Settings(_) => {
                self.st.drafts.remove(&Field::Find);
                self.st.drafts.remove(&Field::Accent);
                let c = &self.st.cfg;
                for (f, t) in [(Field::Name, &c.general.name), (Field::Font, &c.look.font), (Field::Github, &c.feeds.github)] {
                    self.st.drafts.insert(f, TextBox::new(t));
                }
                self.st.autostart = crate::install::autostart();
                self.st.claude_ready = crate::install::claude_ready();
            }
            _ => {}
        }
    }
    /// Close what is open. `back`: return the keyboard to whoever had it.
    pub fn close(&mut self, back: bool) {
        self.clear_tray_menu();
        self.close_menu();
        self.shown.tip = None;
        let Some(p) = self.shown.panel.take() else { return };
        self.commit_field();
        self.set_field(None);
        self.forget_password();
        if matches!(p.what, What::Welcome(_)) && !self.st.cfg.general.welcomed {
            self.set(|c| c.general.welcomed = true);
        }
        let _ = self.to.audio.send(audio::Cmd::Watch(false));
        self.focus = None;
        self.soft = false;
        self.switch_cursor = None;
        self.dirty |= topic::VIEW;
        self.later(Tick::Trim, 5000);
        let mine = wins::foreground();
        if back && self.before != 0 && self.screens.iter().any(|s| s.input == mine) && wins::exists(self.before) {
            wins::activate(self.before);
        }
        self.before = 0;
    }
    pub fn forget_password(&mut self) {
        self.st.wifi_ask = None;
        self.st.drafts.remove(&Field::WifiPassword);
    }
    pub fn close_menu(&mut self) {
        if self.shown.menu.take().is_some() {
            self.focus = None;
            self.dirty |= topic::VIEW;
        }
    }
    pub fn open_menu(&mut self, what: What, monitor: isize, x: f32, y: f32) {
        self.clear_tray_menu();
        self.shown.tip = None;
        self.cancel(Tick::Tip);
        self.focus = None;
        self.shown.menu = Some(Panel { what, monitor, from: rect(x, y, 0.0, 0.0) });
        self.dirty |= topic::VIEW;
        if !self.run.hands_off {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                if wins::foreground() != h {
                    self.before = wins::foreground();
                    win::focus(h);
                }
            }
        }
    }
    /// Whether this is already open, in any of its variants.
    pub fn is_open(&self, w: &What, monitor: isize) -> bool {
        self.shown.panel.as_ref().is_some_and(|p| p.monitor == monitor && (p.what == *w || matches!((&p.what, w), (What::Quick(_), What::Quick(_)))))
    }

    // Things that happen to the user.

    fn notes(&mut self, e: notify::Event) {
        match e {
            notify::Event::Denied => self.st.notes_denied = true,
            notify::Event::All(mut v, new) => {
                self.st.notes_denied = false;
                for n in &mut v {
                    // Phone Link leaves the name of the app out at times, but never who it is.
                    if n.app == "iPhone" {
                        if let Some(name) = phone_apps::bundle(&n.aumid).and_then(phone_apps::name) {
                            if n.title == n.app {
                                n.title = name.into();
                            }
                            n.app = name.into();
                        }
                    }
                }
                // Phone Link soon takes its own back, read or not. Here they stay until they are dismissed.
                let day = util::now() - 24 * 3600;
                let kept: Vec<_> = self.st.notes.iter().filter(|n| phone_apps::is_phone(&n.aumid) && n.at > day && !v.iter().any(|x| x.id == n.id)).take(50).cloned().collect();
                v.extend(kept);
                v.sort_by_key(|n| std::cmp::Reverse(n.at));
                self.st.notes = v;
                // Pictures of people go when their messages do.
                let notes = &self.st.notes;
                self.st.icons.borrow_mut().retain(|k, _| k.strip_prefix(FACE).is_none_or(|p| notes.iter().any(|n| n.face.as_ref().is_some_and(|f| f.path == p))));
                let fresh: Vec<_> = self.st.notes.iter().filter(|n| new.contains(&n.id) && !self.st.cfg.alerts.muted.contains(&n.aumid)).cloned().collect();
                for n in fresh.into_iter().rev() {
                    self.toast(n);
                }
            }
        }
        self.dirty |= topic::NOTES;
    }
    pub fn quiet(&self) -> bool {
        self.st.cfg.alerts.do_not_disturb || self.st.timer.as_ref().is_some_and(|t| t.focus && t.paused.is_none())
    }
    /// Let the pill say something.
    pub fn toast(&mut self, n: notify::Note) {
        // The same thing said twice: by a program and by the phone, or as a balloon that Windows
        // turns into a notification.
        let text = format!("{}\n{}", n.title, n.body);
        let again = self.said.0 == text && self.said.1.elapsed() < Duration::from_secs(4);
        self.said = (text, Instant::now());
        if again || self.told_by_shot(&n.aumid) {
            return;
        }
        // The agents of T3 Code are told about by `agents`, which knows the thread.
        if self.st.cfg.alerts.agents != Agents::Off && self.st.t3().is_some_and(|a| a.id == self.st.sender(&n)) {
            return;
        }
        let secs = Duration::from_secs(self.st.cfg.alerts.seconds as u64);
        let is_phone = phone_apps::is_phone(&n.aumid);
        if is_phone {
            wowisland_wow::iphone::phone_notif_seen();
        }
        // The logo may have come with this very message.
        let icon = self.st.note_icon(&n);
        if matches!(self.st.icons.borrow().get(&icon), Some(None)) {
            self.st.icons.borrow_mut().remove(&icon);
        }
        if self.st.cfg.alerts.codes || self.st.cfg.top_island.auto_copy_otp {
            if let Some(found) = wowisland_wow::otp::analyze(&n.title, &n.body, &[]) {
                let from = if n.title.is_empty() { n.app.clone() } else { n.title.clone() };
                let (code, link) = match found {
                    wowisland_wow::otp::Found::Code(c) => (Some(c), None),
                    wowisland_wow::otp::Found::Link(l) => (None, Some(l)),
                };
                let mut copied = false;
                if let Some(ref c) = code {
                    self.keep(StashKind::Code { code: c.clone(), from: from.clone() });
                    if self.st.cfg.top_island.auto_copy_otp {
                        jobs::ignore_clip(c);
                        copied = self.copy(c);
                    }
                    self.st.code = Some(Code { digits: c.clone(), from: from.clone(), copied, until: Instant::now() + CODE });
                    self.dirty |= topic::PILL;
                }
                if self.st.cfg.top_island.chime && !self.quiet() {
                    wowisland_wow::play_chime();
                }
                self.st.wow.secret = Some((
                    wowisland_wow::alerts::SecretEvent {
                        source: if is_phone { wowisland_wow::alerts::Source::Phone } else { wowisland_wow::alerts::Source::Pc },
                        from,
                        subject: n.body.clone(),
                        code,
                        link,
                        copied,
                    },
                    Instant::now() + SECRET,
                ));
                self.dirty |= topic::TOP | topic::WOW;
                return;
            }
            if let Some(d) = smooth_core::codes::find(&format!("{}\n{}", n.title, n.body)) {
                let from = if n.title.is_empty() { n.app.clone() } else { n.title.clone() };
                self.keep(StashKind::Code { code: d.clone(), from: from.clone() });
                let mut copied = false;
                if self.st.cfg.top_island.auto_copy_otp {
                    jobs::ignore_clip(&d);
                    copied = self.copy(&d);
                }
                self.st.code = Some(Code { digits: d.clone(), from: from.clone(), copied, until: Instant::now() + CODE });
                self.st.wow.secret = Some((
                    wowisland_wow::alerts::SecretEvent {
                        source: if is_phone { wowisland_wow::alerts::Source::Phone } else { wowisland_wow::alerts::Source::Pc },
                        from,
                        subject: n.body.clone(),
                        code: Some(d),
                        link: None,
                        copied,
                    },
                    Instant::now() + SECRET,
                ));
                self.dirty |= topic::PILL | topic::TOP | topic::WOW;
                return;
            }
        }
        if !self.quiet() {
            if self.st.cfg.top_island.enabled {
                if self.st.cfg.top_island.chime {
                    wowisland_wow::play_chime();
                }
                self.st.wow.tell(TopTransientKind::Notif { note: n.clone(), phone: is_phone }, secs);
                self.dirty |= topic::TOP;
            }
            if self.st.cfg.alerts.in_pill {
                self.st.toast = Some(Toast { note: n, until: Instant::now() + secs, to: To::Sender });
                self.dirty |= topic::NOTES;
            }
        }
    }
    /// A message of our own in the Top Island.
    pub fn island_says(&mut self, title: String, body: String, glyph: char, bad: bool) {
        if !self.st.cfg.top_island.enabled {
            return self.say(&title, &body);
        }
        let stay = Duration::from_millis(if bad { 7000 } else { 3500 });
        self.st.wow.tell(TopTransientKind::Toast { title, body, glyph, bad }, stay);
        self.dirty |= topic::TOP;
    }
    /// A message of our own.
    pub fn say(&mut self, title: &str, body: &str) {
        let n = notify::Note { id: 0, app: smooth_core::APP.into(), aumid: String::new(), title: title.into(), body: body.into(), at: util::now(), face: None, link: None };
        self.st.toast = Some(Toast { note: n, until: Instant::now() + Duration::from_secs(self.st.cfg.alerts.seconds as u64), to: To::Sender });
        crate::uia::announce(self, &format!("{title} {body}"));
        self.dirty |= topic::NOTES;
    }
    /// Whether the tray icons are shown in a panel, which has the keyboard. On the bar they leave it where it is.
    fn tray_in_panel(&self) -> bool {
        self.panel() == Some(&What::Quick(Quick::Main))
    }
    /// A tray app can only take focus for its menu if the foreground app grants it. Until the menu is gone the bar stays
    /// below it.
    pub fn begin_tray_menu(&mut self, input: isize, window: isize, pid: u32) {
        if pid == 0 || self.run.hands_off {
            return;
        }
        let panel = self.tray_in_panel();
        if panel && wins::foreground() != input {
            win::focus(input);
        }
        self.tray_menu = Some(TrayMenu { window, pid, input, focus: MenuFocus::Waiting });
        // On the bar nothing waits to be closed, so a slow program may take its time.
        self.later(Tick::TrayMenu, if panel { 500 } else { 3000 });
    }

    pub fn resume_tray_input(&mut self, input: isize) {
        if !self.run.hands_off && self.tray_in_panel() && self.tray_menu.as_ref().is_some_and(|menu| menu.input == input) && wins::foreground() != input {
            win::focus(input);
        }
    }

    fn clear_tray_menu(&mut self) {
        self.tray_menu = None;
        self.cancel(Tick::TrayMenu);
    }

    fn tray_foreground(&mut self, settled: bool) {
        let Some(menu) = &mut self.tray_menu else { return };
        let front = wins::foreground();
        let foreground = if front == menu.input {
            Foreground::Panel
        } else if wins::pid(util::hwnd(front)) == menu.pid {
            Foreground::Owner
        } else {
            Foreground::Elsewhere
        };
        match menu.focus.change(foreground, settled, wins::exists(menu.window)) {
            tray_menu::Action::KeepWaiting => {}
            tray_menu::Action::TrackOwner => {
                menu.focus = MenuFocus::App;
                self.cancel(Tick::TrayMenu);
            }
            tray_menu::Action::WaitForExit => self.later(Tick::TrayMenu, 120),
            tray_menu::Action::Clear => self.clear_tray_menu(),
            tray_menu::Action::Close => self.close(false),
            tray_menu::Action::Restore => {
                let input = menu.input;
                self.clear_tray_menu();
                if self.tray_in_panel() {
                    win::focus(input);
                }
            }
        }
    }

    fn tray(&mut self, e: tray::Event) {
        match e {
            tray::Event::Icons(v) => {
                let mut icons = self.st.icons.borrow_mut();
                icons.retain(|k, _| !k.starts_with("tray:"));
                for (i, t) in v.iter().enumerate() {
                    let b = t.image.as_ref().map(|p| Bitmap::new(p.w, p.h, p.bgra.clone()));
                    icons.insert(format!("tray:{i}"), b);
                }
                drop(icons);
                self.st.tray = v;
                self.dirty |= topic::TRAY;
            }
            tray::Event::Balloon { hwnd, title, body } => {
                let exe = self.st.tray.iter().find(|i| i.hwnd == hwnd).and_then(|i| util::process_path(tray::owner_pid(i))).unwrap_or_default();
                let id = self.st.apps.iter().find(|a| a.target.eq_ignore_ascii_case(&exe)).map_or(exe, |a| a.id.clone());
                if !self.st.cfg.alerts.muted.contains(&id) {
                    let app = self.st.app_name(&id);
                    self.toast(notify::Note { id: 0, app, aumid: id, title, body, at: util::now(), face: None, link: None });
                }
            }
        }
    }
    /// Say when a limit is nearly used up, and when it is back.
    fn limits(&mut self) {
        let now = util::now();
        let seats = usage::seats(&self.st.cfg.ai, &self.st.accounts);
        let mut news = vec![];
        for (p, seat) in self.st.accounts.iter().zip(seats) {
            for w in &p.windows {
                let is = w.current(now);
                let was = self.used_up.insert((p.id.clone(), w.label.clone(), w.length), is.used);
                if let Some(t) = was.and_then(|was| usage::turn(was, is.used)).filter(|_| seat != Seat::Hidden) {
                    news.push((p.name.clone(), t, is));
                }
            }
        }
        if self.st.cfg.ai.warn && !self.quiet() {
            for (name, t, w) in news {
                let what = crate::views::widgets::window_name(&w);
                let limit = |used| crate::views::bar::limit(&self.st.cfg.ai, used);
                match t {
                    Turn::NearlyOut if w.resets_at > now => {
                        self.say(&format!("{name}: {}", tr("limit nearly used up")), &format!("{what}: {}, {} {}", limit(w.used), tr("resets in"), smooth_core::date::span(w.resets_at - now)))
                    }
                    Turn::NearlyOut => self.say(&format!("{name}: {}", tr("limit nearly used up")), &format!("{what}: {}", limit(w.used))),
                    Turn::Fresh => self.say(&format!("{name}: {}", tr("limit is back")), &what),
                }
            }
        }
    }
    /// Agents have moved on. What matters most is told, unless the user is looking at T3 Code anyway.
    fn agents(&mut self, now: Option<Vec<Agent>>) {
        let was = std::mem::replace(&mut self.st.agents, now);
        self.dirty |= topic::APPS | topic::PILL;
        let (Some(was), Some(now)) = (was, &self.st.agents) else { return };
        let mut news = smooth_core::agents::news(&was, now);
        news.retain(|a| a.phase.wanted(self.st.cfg.alerts.agents));
        let Some(a) = news.into_iter().max_by_key(|a| (a.phase.waits(), a.phase == Phase::Failed)).cloned() else { return };
        let app = self.st.t3().map_or(String::new(), |a| a.id.clone());
        let looking = !app.is_empty() && self.st.owner.get(&self.st.active) == Some(&app);
        if looking || self.quiet() {
            return;
        }
        let body = [crate::views::bar::doing(a.phase), a.project.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
        self.say(&a.title, &body);
        if let Some(t) = &mut self.st.toast {
            (t.note.app, t.note.aumid, t.to) = ("T3 Code".into(), app, To::Thread(a.id));
        }
    }
    // New versions.

    /// The first moments of this copy. If it is an update, or one that had to be taken back, that is worth a word.
    fn arrived(&mut self) {
        let kept = file("timer.json");
        if kept.exists() {
            let t: KeptTimer = store::load(&kept);
            let _ = std::fs::remove_file(kept);
            if let Some(ms) = t.now(util::now()) {
                let left = Duration::from_millis(ms as u64);
                self.st.timer = Some(Timer { total: t.total, ends: Instant::now() + left, paused: t.paused.then_some(left), focus: t.focus });
            }
        }
        let was = self.memory.clone();
        let own = Version::own();
        let news = self.memory.begin(own);
        if self.memory != was {
            crate::install::refresh();
            let _ = store::save(&crate::update::memory_file(), &self.memory);
        }
        // Whoever has just updated may ask at once what is new. Otherwise there is no hurry, and maybe no network yet.
        self.after(Tick::Update, if news == Some(News::Updated) { 1000 } else { 40_000 });
        // By then the old copy has seen that this one is well.
        self.after(Tick::Clean, 40_000);
        let own = own.to_string();
        match news {
            Some(News::Updated) => self.say_update(&tr("WowIsland is now {}").replace("{}", &own), tr("Click to see what is new")),
            Some(News::Failed(v)) => self.say_update(&tr("WowIsland {} did not start").replace("{}", &v), &tr("So this is {} again").replace("{}", &own)),
            None => {}
        }
    }
    /// A word about a version; a click on it shows more.
    fn say_update(&mut self, title: &str, body: &str) {
        self.say(title, body);
        if let Some(t) = &mut self.st.toast {
            t.to = To::Update;
            t.until += Duration::from_secs(6);
        }
    }
    pub fn look_for_update(&mut self) {
        if !self.st.update.busy() {
            self.st.update.stage = Stage::Looking;
            self.dirty |= topic::UPDATE;
            crate::update::look(&self.link);
        }
    }
    fn newest(&mut self, a: Answer) {
        let u = &mut self.st.update;
        if u.busy() {
            return;
        }
        let asked = u.stage == Stage::Looking;
        u.stage = Stage::Rest;
        match a {
            Answer::Newest(r) => (u.release, u.looked) = (Some(r), Some(util::local_now())),
            Answer::Nothing => u.looked = Some(util::local_now()),
            Answer::Silence => {
                if asked {
                    u.stage = Stage::Failed(tr("GitHub does not answer").into());
                }
                self.later(Tick::Update, 30 * 60_000);
            }
        }
        self.dirty |= topic::UPDATE;
        // Told once for each version, and not while somebody wants quiet. A later look tells it then.
        let Some(v) = self.st.update.newer().map(|r| r.version) else { return };
        let looking = asked || matches!(self.panel(), Some(What::Update));
        if (looking || !self.quiet() && !self.game) && self.memory.tell(v) {
            let _ = store::save(&crate::update::memory_file(), &self.memory);
            if looking {
                return;
            }
            self.say_update(&tr("WowIsland {} is here").replace("{}", &v.to_string()), tr("Click to see what is new"));
        }
    }
    /// A timer goes on in the next copy.
    fn keep_timer(&self) {
        if let Some(t) = &self.st.timer {
            let t = KeptTimer { total: t.total, left: t.left().as_millis() as i64, at: util::now(), paused: t.paused.is_some(), focus: t.focus };
            let _ = store::save(&file("timer.json"), &t);
        }
    }

    fn timer_done(&mut self) {
        let Some(t) = self.st.timer.take() else { return };
        unsafe {
            let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK);
        }
        let len = smooth_core::date::exact(t.total);
        self.say(if t.focus { tr("Focus is over") } else { tr("Time is up") }, &len);
        self.dirty |= topic::TIMER;
    }

    // Settings and files.

    /// Change the settings and do whatever follows from the change.
    pub fn set(&mut self, f: impl FnOnce(&mut Config)) {
        let was = self.st.cfg.clone();
        f(&mut self.st.cfg);
        self.st.cfg.repair();
        let now = self.st.cfg.clone();
        if was == now {
            return;
        }
        self.unsaved.config = true;
        self.after(Tick::Save, 400);
        if was.look != now.look || was.general.language != now.general.language {
            if was.look.font != now.look.font {
                self.gfx.shared.set_family(&now.look.font);
            }
            self.look();
            if was.look.glass != now.look.glass {
                self.wallpaper();
            }
            self.after(Tick::Restyle, 25);
        }
        if was.general.size != now.general.size || was.bar.edge != now.bar.edge || was.bar.shape != now.bar.shape || was.bar.all_screens != now.bar.all_screens {
            let open = self.shown.panel.clone();
            self.start_over();
            // Stay in the settings while trying things out.
            if let Some(p) = open {
                self.open(p.what, Some(p.monitor), None);
            }
        }
        let g = |c: &Config| {
            let g = &c.general;
            (g.replace_taskbar, g.win_key, g.alt_tab, g.media_keys, g.clips_key && c.feeds.clipboard, c.bar.reserve_space, c.bar.hide)
        };
        if g(&was) != g(&now) {
            self.take_over();
            self.look_around();
        }
        if !now.alerts.shots || !now.feeds.clipboard {
            self.drop_shot();
        }
        if was.weather.town != now.weather.town {
            self.st.weather = None;
            self.st.towns.clear();
            self.later(Tick::Weather, 0);
        }
        if was.feeds.calendars != now.feeds.calendars {
            self.st.events.clear();
            self.later(Tick::Calendars, 0);
        }
        if was.alerts.agents != now.alerts.agents {
            self.after(Tick::Agents, 0);
        }
        if was.ai != now.ai {
            self.after(Tick::Limits, 0);
        }
        if now.general.updates && !was.general.updates {
            self.look_for_update();
        }
        if was.feeds.github != now.feeds.github {
            self.st.github.clear();
            self.later(Tick::Github, 0);
        }
        if was.bar.pins != now.bar.pins || was.bar.hidden_apps != now.bar.hidden_apps {
            self.windows();
        }
        if was.bar.pins != now.bar.pins || was.bar.start_pins != now.bar.start_pins {
            crate::search::pins_changed(&mut self.st);
        }
        let drawn = |c: &Config| {
            let b = &c.bar;
            (b.icons.clone(), b.magnify, b.icon_size, b.material, [b.tint, b.blur, b.refraction, b.rim, b.radius], b.shadow, b.caps, b.indicator, b.logo)
        };
        if drawn(&was) != drawn(&now) {
            // Not with every step of a slider: the glass is worked out again each time.
            self.after(Tick::Restyle, 25);
        }
        if was.top_island != now.top_island {
            self.sync_wow_config();
            if was.top_island.island_only_notifs != now.top_island.island_only_notifs {
                util::thread("winnotif-sync", || wowisland_wow::winnotif::sync(false));
            }
        }
        self.dirty = topic::ALL;
    }

    pub fn save(&mut self) {
        let u = std::mem::take(&mut self.unsaved);
        let st = &self.st;
        let mut ok = true;
        if u.config {
            ok &= st.cfg.save(&file("config.toml")).is_ok();
        }
        if u.todos {
            ok &= store::save(&file("todos.json"), &st.todos).is_ok();
        }
        if u.own {
            ok &= store::save(&file("events.json"), &st.own).is_ok();
        }
        if u.stash {
            ok &= store::save(&file("stash.json"), &st.stash).is_ok();
        }
        if u.screen {
            ok &= store::save(&file("screen.json"), &st.screen).is_ok();
        }
        if !ok {
            // The disk may be full or busy; what is not written yet is not forgotten.
            self.unsaved = u;
            self.later(Tick::Save, 30_000);
        }
    }

    pub fn quit(&mut self) {
        self.quit = true;
    }
    fn leave(&mut self) {
        self.screen_time();
        self.save();
        audio::stop_listening();
        keys::stop();
        tray::stop();
        self.screens.clear();
        if !self.run.trial {
            taskbar::give_back(Duration::from_secs(2));
        }
    }

    // For the parts of the program that live in other files.

    pub fn link_host(&self) -> isize {
        self.host
    }
    /// Whose keyboard it was before a panel took it, or 0.
    pub fn before(&self) -> isize {
        self.before
    }
}

/// Exact media/download URL detector from `v0.2.1-tauri` (YouTube, TikTok, Instagram, X, Reddit, Twitch, Spotify, Deezer, etc.).
fn is_grab_url(raw: &str) -> bool {
    let u = raw.trim();
    if u.is_empty() || u.contains(char::is_whitespace) {
        return false;
    }
    let Some(rest) = u.strip_prefix("https://").or_else(|| u.strip_prefix("http://")) else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("").to_lowercase();
    const DOMAINS: &[&str] = &[
        "youtube.com", "youtu.be", "tiktok.com", "instagram.com", "x.com", "twitter.com", "reddit.com", "redd.it",
        "twitch.tv", "vimeo.com", "dailymotion.com", "dai.ly", "soundcloud.com", "bandcamp.com", "bsky.app",
        "facebook.com", "fb.watch", "kick.com", "threads.net", "threads.com", "streamable.com", "bilibili.com",
        "rumble.com", "mixcloud.com", "vk.com", "9gag.com", "imgur.com", "tumblr.com", "ted.com", "arte.tv",
        "france.tv", "tf1.fr", "6play.fr", "radiofrance.fr", "podcasts.apple.com", "odysee.com", "nicovideo.jp",
        "open.spotify.com", "spotify.link", "deezer.com", "deezer.page.link",
    ];
    DOMAINS.iter().any(|d| host == *d || host.ends_with(&format!(".{d}")))
}

fn url_host(raw: &str) -> String {
    let rest = raw.trim().strip_prefix("https://").or_else(|| raw.trim().strip_prefix("http://")).unwrap_or(raw);
    let host = rest.split(['/', '?', '#']).next().unwrap_or("").to_lowercase();
    for p in ["www.", "m.", "music.", "vm."] {
        if let Some(h) = host.strip_prefix(p) {
            return h.to_string();
        }
    }
    host
}

/// Start the interface and stay in it until the end.
pub fn start(run: Run) -> Result<()> {
    unsafe { RoInitialize(RO_INIT_SINGLETHREADED)? };
    // Animations need it for as long as the thread runs.
    let _queue =
        unsafe { CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })? };
    // For dragging things onto the bar.
    unsafe { windows::Win32::System::Ole::OleInitialize(None)? };
    App::new(run)?.main_loop();
    Ok(())
}

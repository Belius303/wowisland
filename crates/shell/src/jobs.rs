//! Work done away from the interface: files, network, pictures. Each job sends its result back.
use smooth_core::agents::Agent;
use smooth_core::color::Color;
use smooth_core::date::{self, Date};
use smooth_core::feeds::{self, Town, Weather};
use smooth_core::i18n::tr;
use smooth_core::ics::{self, Event};
use smooth_core::removal::Remove;
use smooth_core::stash::{is_shot, Picture, StashKind};
use smooth_core::usage::{self, Plan};
use smooth_platform as os;
use smooth_platform::image::Pixels;
use smooth_platform::util::{data_dir, hwnd, thread, to_local};
use smooth_platform::Post;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

/// Everything that arrives from other threads.
pub enum Msg {
    Key(os::keys::Key),
    Playing(Vec<os::media::Track>),
    Players(Vec<os::media::Player>),
    Levels([f32; os::audio::BANDS]),
    Sound(os::audio::Sound),
    Net(os::net::Net),
    Screens(Vec<os::power::Screen>),
    InUse(os::privacy::InUse),
    Notes(os::notify::Event),
    Tray(os::tray::Event),
    Windows(os::wins::Change),
    Stats(os::stats::Stats, Option<Vec<os::stats::Process>>),
    Copied(Copied),
    /// The pointer moves with something dragged out of the stash.
    Dragged,
    /// It has been let go; `true` when somebody took it.
    Taken(bool),
    Icon(String, Option<Pixels>),
    /// The id and the name of an app that is gone, or what went wrong.
    Uninstalled(String, String, Result<(), String>),
    Apps(Vec<os::apps::App>),
    /// Installed apps changed on this computer.
    AppsChanged,
    /// What is pinned to the Windows taskbar.
    Pins(Vec<smooth_core::tasks::Shortcut>),
    Name(String, String),
    Recent(Vec<(String, String)>),
    Files(String, Vec<os::files::Hit>),
    Weather(Option<Weather>),
    Towns(Vec<Town>),
    Events(Vec<Event>),
    Github(Vec<(Date, u8, u32)>),
    Limits(Vec<Plan>, Found),
    Release(crate::update::Answer),
    /// How much of the new version is here, 0–1.
    Fetched(f32),
    /// It is in place, or what went wrong.
    Updated(Result<(), String>),
    /// The threads of T3 Code, if they could be read.
    Agents(Option<Vec<Agent>>),
    /// A small picture of the desktop, its colour, and blurred ones for glass, by screen.
    Wallpaper(Pixels, Option<Color>, Vec<(isize, Pixels, crate::liquid::Strip)>),
    Wallpapers(Vec<String>),
    ChosenIcon(String, String),
    /// Colour under the pointer while picking; `true` when it was clicked.
    Picked(Option<(Color, i32, i32, bool)>),
    // WowIsland backend messages.
    Wow(wowisland_wow::WowEvent),
    PinsSynced(Vec<smooth_core::tasks::Shortcut>),
    Lyrics(String, Option<wowisland_wow::lyrics::LyricsResult>),
    Spotify(wowisland_wow::spotify::State),
    Mullvad(serde_json::Value, Option<Vec<serde_json::Value>>),
    LocalSendDevices(Vec<wowisland_wow::localsend::Device>),
    LocalSendStatus(Option<String>),
    OcrResult(Option<String>, Option<String>),
    ClaudeAccounts(serde_json::Value),
    GeminiAccounts(serde_json::Value),
    LocalPlayerTracks(Vec<wowisland_wow::player::Track>),
    LocalLive(Option<crate::state::LocalLive>, Option<(String, Pixels)>),
    GrabProbed(u64, String, Result<serde_json::Value, String>),
    IphoneDiag(wowisland_wow::iphone::Diag),
    ToastMsg(String),
}

/// A way back to the interface's thread, which it wakes up.
#[derive(Clone)]
pub struct Link {
    tx: Sender<Msg>,
    host: isize,
    woken: Arc<AtomicBool>,
}
impl Link {
    pub fn new(host: isize) -> (Link, Receiver<Msg>) {
        let (tx, rx) = channel();
        (Link { tx, host, woken: Default::default() }, rx)
    }
    pub fn send(&self, m: Msg) {
        let _ = self.tx.send(m);
        // One wake-up is enough for any number of messages.
        if !self.woken.swap(true, SeqCst) {
            unsafe {
                let _ = PostMessageW(Some(hwnd(self.host)), crate::win::WAKE, WPARAM(0), LPARAM(0));
            }
        }
    }
    /// Call before reading the messages.
    pub fn awake(&self) {
        self.woken.store(false, SeqCst);
    }
    pub fn post<T: 'static>(&self, wrap: fn(T) -> Msg) -> Post<T> {
        let me = Mutex::new(self.clone());
        Arc::new(move |v| me.lock().unwrap().send(wrap(v)))
    }
}

/// Loads pictures. Windows takes some 35 ms for one icon of a store app, hence several threads.
pub struct Loader(Sender<String>);
impl Loader {
    pub fn new(link: &Link) -> Loader {
        let (tx, rx) = channel::<String>();
        let rx = Arc::new(Mutex::new(rx));
        for _ in 0..4 {
            let (rx, link) = (rx.clone(), link.clone());
            thread("pictures", move || loop {
                let Ok(key) = rx.lock().unwrap().recv() else { return };
                let p = crate::icons::load(&key);
                link.send(Msg::Icon(key, p));
            });
        }
        Loader(tx)
    }
    pub fn load(&self, key: String) {
        let _ = self.0.send(key);
    }
}

pub struct Copied {
    pub kind: StashKind,
    pub picture: Option<Picture>,
    /// A small version of a screenshot, to show at once.
    pub small: Option<Pixels>,
}

/// OTP text just copied by WowIsland alerts, ignored by the shell clipboard stash for 5s.
static IGNORED_CLIP: Mutex<Option<(String, Instant)>> = Mutex::new(None);

pub fn ignore_clip(text: &str) {
    *IGNORED_CLIP.lock().unwrap() = Some((text.to_string(), Instant::now()));
}

/// Reads what was copied, when told that something was. Programs may take their time to hand it over,
/// and a big picture takes a while to save.
pub fn clips(link: &Link) -> Sender<()> {
    let (tx, rx) = channel::<()>();
    let link = link.clone();
    thread("clipboard", move || {
        let mut sequence = 0;
        while rx.recv().is_ok() {
            // Of several in a row only the last is still there.
            while rx.try_recv().is_ok() {}
            // What we copied ourselves is already where it belongs.
            if os::clipboard::owner() == link.host {
                continue;
            }
            // Asked first: the program may be gone once its picture has been read.
            let from = os::clipboard::owner_program().unwrap_or_default();
            let plain = |kind| Some(Copied { kind, picture: None, small: None });
            let c = os::clipboard::read_changed(0, &mut sequence).and_then(|c| match c {
                os::clipboard::Clip::Text(t) => {
                    let skip = IGNORED_CLIP.lock().unwrap().as_ref().is_some_and(|(s, at)| s == &t && at.elapsed() < Duration::from_secs(5));
                    if skip {
                        None
                    } else {
                        plain(StashKind::Text(t))
                    }
                }
                os::clipboard::Clip::Files(f) => plain(StashKind::Files(f)),
                os::clipboard::Clip::Image(p) => keep_picture(&p, None, &from),
                os::clipboard::Clip::Png(b) => keep_picture(&os::image::decode(&b, 0).ok()?, Some(&b), &from),
            });
            if let Some(c) = c {
                link.send(Msg::Copied(c));
            }
        }
    });
    tx
}
/// The longer side of a picture that is looked at closely.
pub const BIG: u32 = 720;
/// Save a picture that was copied. It gets a name that says something wherever it is dragged to, in a
/// folder of its own.
fn keep_picture(p: &Pixels, png: Option<&[u8]>, from: &str) -> Option<Copied> {
    let shot = is_shot(from, os::keys::since_snip());
    let dir = data_dir().join("stash");
    // The same picture gets the same name, so copying it twice keeps it once.
    let sum = p.bgra.as_chunks::<8>().0.iter().fold(p.w as u64 * 31 + p.h as u64, |h, c| (h.rotate_left(5) ^ u64::from_le_bytes(*c)).wrapping_mul(0x517c_c1b7_2722_0a95));
    let own = dir.join(format!("{sum:016x}"));
    // Versions before 0.4 had no folders.
    let old = own.with_extension("png");
    let there = || std::fs::read_dir(&own).ok()?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "png"));
    let path = match Some(old).filter(|o| o.exists()).or_else(there) {
        Some(p) => p,
        None => {
            std::fs::create_dir_all(&own).ok()?;
            let what = if shot { tr("Screenshot") } else { tr("Picture") };
            let path = own.join(format!("{what} {}.png", date::stamp(os::util::local_now())));
            match png {
                Some(b) => smooth_core::store::write_atomic(&path, b).ok()?,
                None => os::image::save_png(&path, p).ok()?,
            }
            path
        }
    };
    let k = (BIG as f32 / p.w.max(p.h) as f32).min(1.0);
    Some(Copied {
        picture: Some(Picture { w: p.w, h: p.h, bytes: path.metadata().map_or(0, |m| m.len()), shot }),
        small: shot.then(|| p.shrink((p.w as f32 * k) as u32, (p.h as f32 * k) as u32)),
        kind: StashKind::Image(path.to_string_lossy().into_owned()),
    })
}

/// Measures the computer when asked: `Some(true)` also lists what takes the most memory, `Some(false)` processor.
pub fn stats(link: &Link) -> Sender<Option<bool>> {
    let (tx, rx) = channel::<Option<bool>>();
    let link = link.clone();
    thread("stats", move || {
        let mut s = os::stats::Sampler::default();
        while let Ok(mut top) = rx.recv() {
            while let Ok(t) = rx.try_recv() {
                top = t;
            }
            let mut now = s.sample();
            now.cpu_temp = wowisland_wow::temp::get();
            link.send(Msg::Stats(now, top.map(|m| s.top(6, m))));
        }
    });
    tx
}

static APPS: AtomicU64 = AtomicU64::new(0);
pub fn apps(link: &Link) {
    let link = link.clone();
    let turn = APPS.fetch_add(1, SeqCst) + 1;
    thread("apps", move || {
        // Quick to read, so the bar does not wait for the list of apps to have its pins.
        link.send(Msg::Pins(os::apps::taskbar_pins()));
        let mut v = os::apps::installed();
        for g in os::apps::steam() {
            // Steam puts shortcuts of its own into the Start menu.
            if !v.iter().any(|a| a.name == g.name) {
                v.push(g);
            }
        }
        v.sort_by_key(|a| a.name.chars().flat_map(|c| smooth_core::search::fold(c).to_lowercase()).collect::<String>());
        // A newer scan has started in the meantime.
        if APPS.load(SeqCst) == turn {
            link.send(Msg::Apps(v));
        }
    });
}
/// Remove an app, and tell when it is gone. An uninstaller asks questions and starts others to do the
/// work, so what counts is the list of Windows. After ten minutes nobody waits any more.
pub fn uninstall(link: &Link, a: os::apps::App) {
    let link = link.clone();
    thread("uninstall", move || {
        let there = || match &a.remove {
            Remove::Entry(e) => os::apps::listed(e),
            Remove::Steam(_) => os::apps::steam().iter().any(|g| g.id == a.id),
            _ => false,
        };
        let done = match os::apps::uninstall(&a.remove) {
            Ok(false) => return,
            Ok(true) => {
                let mut turns = 0;
                while there() {
                    turns += 1;
                    if turns > 300 {
                        return;
                    }
                    std::thread::sleep(Duration::from_secs(2));
                }
                Ok(())
            }
            Err(e) => Err(e),
        };
        link.send(Msg::Uninstalled(a.id, a.name, done));
    });
}
pub fn describe(link: &Link, exe: String) {
    let link = link.clone();
    thread("name", move || {
        let name = os::wins::describe(&exe);
        link.send(Msg::Name(exe, name));
    });
}
pub fn recent(link: &Link) {
    let link = link.clone();
    thread("recent", move || link.send(Msg::Recent(os::apps::recent(6))));
}
pub fn wallpapers(link: &Link) {
    let link = link.clone();
    thread("wallpapers", move || link.send(Msg::Wallpapers(os::wallpaper::choices(60))));
}

static QUERY: AtomicU64 = AtomicU64::new(0);
pub fn files(link: &Link, query: String) {
    let link = link.clone();
    let turn = QUERY.fetch_add(1, SeqCst) + 1;
    thread("files", move || {
        const MAX: usize = 8;
        // Something else may be typed in the meantime.
        let current = || QUERY.load(SeqCst) == turn;
        let mut hits = os::files::search(&query, MAX).unwrap_or_default();
        if current() {
            link.send(Msg::Files(query.clone(), hits.clone()));
        }
        if hits.len() < MAX && current() {
            let more = os::files::elsewhere(&query, MAX - hits.len());
            if !more.is_empty() && current() {
                hits.extend(more);
                link.send(Msg::Files(query, hits));
            }
        }
    });
}

pub fn weather(link: &Link, t: &Town) {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.3}&longitude={:.3}&current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code,is_day&hourly=temperature_2m,weather_code,precipitation_probability&daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=7",
        t.lat, t.lon
    );
    let link = link.clone();
    thread("weather", move || link.send(Msg::Weather(os::web::get(&url).ok().and_then(|j| feeds::weather(&j)))));
}
pub fn towns(link: &Link, name: &str) {
    let lang = if smooth_core::i18n::french() {
        "fr"
    } else if smooth_core::i18n::polish() {
        "pl"
    } else {
        "en"
    };
    let url = format!("https://geocoding-api.open-meteo.com/v1/search?count=6&language={lang}&name={}", smooth_core::search::encode(name));
    let link = link.clone();
    thread("towns", move || link.send(Msg::Towns(os::web::get(&url).map(|j| feeds::towns(&j)).unwrap_or_default())));
}
/// Calendars from last year to next year; a calendar that cannot be fetched keeps its last copy.
pub fn calendars(link: &Link, urls: Vec<String>) {
    let link = link.clone();
    thread("calendars", move || {
        let today = Date::of(os::util::local_now());
        let dir = data_dir().join("calendars");
        let _ = std::fs::create_dir_all(&dir);
        let mut all = vec![];
        for u in &urls {
            let copy = dir.join(format!("{:016x}.ics", hash(u)));
            let text = match os::web::get(u) {
                Ok(t) if t.contains("BEGIN:VCALENDAR") => {
                    let _ = smooth_core::store::write_atomic(&copy, t.as_bytes());
                    t
                }
                _ => std::fs::read_to_string(&copy).unwrap_or_default(),
            };
            all.extend(ics::events(&text, today.add(-60), today.add(370), &to_local));
        }
        all.sort_by_key(|e| e.start);
        link.send(Msg::Events(all));
    });
}
fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}
pub fn github(link: &Link, user: &str) {
    if user.is_empty() || !user.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return;
    }
    let url = format!("https://github.com/users/{user}/contributions");
    let link = link.clone();
    thread("github", move || {
        if let Ok(t) = os::web::get(&url) {
            link.send(Msg::Github(feeds::contributions(&t)));
        }
    });
}

/// Where the status line command leaves what Claude Code told it.
pub fn claude_file() -> PathBuf {
    data_dir().join("claude.json")
}
fn parse_rfc3339_utc(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() < 19 {
        return None;
    }
    let num = |a, z| s.get(a..z)?.parse::<i64>().ok();
    let (y, m, d) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    let (hh, mm, ss) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
    // Howard Hinnant's civil-to-days algorithm.
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let mp = (if m > 2 { m - 3 } else { m + 9 }) as u64;
    let doy = (153 * mp + 2) / 5 + d as u64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe as i64 - 719_468;
    let mut ts = days * 86_400 + hh * 3600 + mm * 60 + ss;
    // Handle optional ±HH:MM offset after seconds/fractional seconds.
    if let Some(rest) = s.get(19..) {
        if let Some(pos) = rest.find(['+', '-']) {
            let sign = if rest.as_bytes()[pos] == b'+' { -1 } else { 1 };
            let off = &rest[pos + 1..];
            let oh = off.get(0..2).and_then(|x| x.parse::<i64>().ok()).unwrap_or(0);
            let om = off.get(3..5).and_then(|x| x.parse::<i64>().ok()).unwrap_or(0);
            ts += sign * (oh * 3600 + om * 60);
        }
    }
    Some(ts)
}

fn age(p: &std::path::Path) -> Option<i64> {
    Some(p.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64)
}
/// What the search for limits came upon.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// Accounts T3 Code knows; `None` when it is not on this PC.
    pub t3: Option<usize>,
    /// Accounts in each source of one's own.
    pub own: Vec<usize>,
}

/// Where T3 Code keeps the state of its providers, one file for each.
fn t3_files() -> Option<Vec<PathBuf>> {
    let dir = std::fs::read_dir(os::agents::root()?.join("caches")).ok()?;
    let mut v: Vec<_> = dir.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
    v.sort();
    Some(v)
}
pub fn agents(link: &Link) {
    let link = link.clone();
    thread("agents", move || {
        let rows = os::agents::root().and_then(|r| os::agents::read(&r));
        link.send(Msg::Agents(rows.map(|r| smooth_core::agents::agents(&r))));
    });
}
/// Reads the limits the tools left on this computer, and whatever else the settings name.
pub fn limits(link: &Link, cfg: &smooth_core::config::Ai) {
    let (link, cfg) = (link.clone(), cfg.clone());
    thread("limits", move || {
        let f = claude_file();
        let mut all: Vec<Plan> = std::fs::read_to_string(&f).ok().and_then(|t| usage::claude(&t, age(&f)?)).into_iter().collect();
        if cfg.codex {
            all.extend(codex());
        }
        let files = t3_files();
        let mut t3: Vec<Plan> = files.iter().flatten().filter_map(|f| usage::t3(&std::fs::read_to_string(f).ok()?)).collect();
        // It reads all accounts together, so one that stayed behind was removed there.
        let newest = t3.iter().map(|p| p.seen).max().unwrap_or(0);
        t3.retain(|p| p.seen > newest - 86400);
        let mut found = Found { t3: files.map(|_| t3.len()), own: vec![] };
        if cfg.t3 {
            all.extend(t3);
        }
        for s in &cfg.sources {
            let own = match s.starts_with("https://") {
                true => usage::own(&fetched(s), s, os::util::now()),
                false => std::fs::read_to_string(s).map(|t| usage::own(&t, s, age(s.as_ref()).unwrap_or(0))).unwrap_or_default(),
            };
            found.own.push(own.len());
            all.extend(own);
        }
        let wow_acc = wowisland_wow::claude::accounts_usage();
        link.send(Msg::ClaudeAccounts(wow_acc.clone()));
        let now_ts = os::util::now();
        if let Some(arr) = wow_acc.as_array() {
            for acc in arr {
                if acc.get("same_as").is_some() {
                    continue;
                }
                let windows = parse_wow_usage_windows(acc.get("usage"), false);
                if windows.is_empty() {
                    continue;
                }
                let id = acc.get("id").and_then(|v| v.as_str()).unwrap_or("main");
                let label = acc
                    .get("name")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .or_else(|| acc.get("email").and_then(|v| v.as_str()).and_then(|e| e.split('@').next()).filter(|s| !s.is_empty()))
                    .unwrap_or(if id == "main" { "Claude" } else { id });
                all.push(Plan { id: format!("wow-claude-{id}"), name: label.to_string(), maker: "Claude".into(), windows, seen: now_ts, spare: 0 });
            }
        }
        let gem_acc = wowisland_wow::gemini::accounts_usage();
        link.send(Msg::GeminiAccounts(gem_acc.clone()));
        if let Some(arr) = gem_acc.as_array() {
            for acc in arr {
                if acc.get("same_as").is_some() {
                    continue;
                }
                let windows = parse_wow_usage_windows(acc.get("usage"), true);
                if windows.is_empty() {
                    continue;
                }
                let id = acc.get("id").and_then(|v| v.as_str()).unwrap_or("main");
                let label = acc
                    .get("name")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .or_else(|| acc.get("email").and_then(|v| v.as_str()).and_then(|e| e.split('@').next()).filter(|s| !s.is_empty()))
                    .unwrap_or(if id == "main" { "Gemini" } else { id });
                all.push(Plan { id: format!("wow-gemini-{id}"), name: label.to_string(), maker: "Gemini".into(), windows, seen: now_ts, spare: 0 });
            }
        }
        all = usage::merge(all);
        // Claude, Gemini and Codex first, accounts of one service together.
        let maker: Vec<String> = all.iter().map(|p| p.maker.clone()).collect();
        all.sort_by_key(|p| match p.maker.as_str() {
            "Claude" => 0,
            "Gemini" => 1,
            "Codex" => 2,
            _ => 3 + maker.iter().position(|m| *m == p.maker).unwrap_or(0),
        });
        link.send(Msg::Limits(all, found));
    });
}
/// A page, asked for at most every five minutes.
fn fetched(url: &str) -> String {
    static KEPT: Mutex<Vec<(String, Instant, String)>> = Mutex::new(vec![]);
    let mut kept = KEPT.lock().unwrap();
    if let Some(k) = kept.iter().find(|k| k.0 == url && k.1.elapsed().as_secs() < 290) {
        return k.2.clone();
    }
    let text = os::web::get(url).unwrap_or_default();
    kept.retain(|k| k.0 != url);
    kept.push((url.into(), Instant::now(), text.clone()));
    text
}
fn codex() -> Option<Plan> {
    use std::io::{Read, Seek, SeekFrom};
    let root = PathBuf::from(std::env::var_os("USERPROFILE")?).join(r".codex\sessions");
    // Year, month, day: the newest folders are the last ones by name.
    let newest = |p: &PathBuf| {
        let mut v: Vec<PathBuf> = std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).collect();
        v.sort();
        v.reverse();
        v
    };
    let days = newest(&root).into_iter().take(2).flat_map(|y| newest(&y).into_iter().take(2)).flat_map(|m| newest(&m).into_iter().take(4));
    let mut files: Vec<_> = days.take(6).flat_map(|d| newest(&d)).filter_map(|f| Some((age(&f)?, f))).collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    files.iter().take(5).find_map(|(at, f)| {
        // The limits are repeated all the time, so the end of the file is enough.
        let mut f = std::fs::File::open(f).ok()?;
        let len = f.metadata().ok()?.len();
        f.seek(SeekFrom::Start(len.saturating_sub(512 << 10))).ok()?;
        let mut b = vec![];
        f.read_to_end(&mut b).ok()?;
        usage::codex(&String::from_utf8_lossy(&b), *at)
    })
}

/// `screens`: the ones that need a blurred picture, as id, x, y, width, height. `top`: the bar is at the top, and
/// `reach` of its screen what it may need to see.
pub fn wallpaper(link: &Link, main: (i32, i32), screens: Vec<(isize, i32, i32, i32, i32)>, top: bool, reach: f32) {
    let link = link.clone();
    thread("wallpaper", move || {
        let small = os::wallpaper::pixels(&os::wallpaper::current(main.0, main.1), 320, 180);
        let accent = smooth_core::color::accent(&small.rgba());
        let blurred = screens
            .into_iter()
            .map(|(id, x, y, w, h)| {
                let (picture, (w, h)) = (os::wallpaper::current(x + w / 2, y + h / 2), (w.max(1) as u32, h.max(1) as u32));
                let mut p = os::wallpaper::pixels(&picture, (w / 8).max(1), (h / 8).max(1));
                p.blur(9);
                let tall = ((h as f32 * reach) as u32).clamp(1, h);
                let from = if top { 0 } else { h - tall };
                (id, p, crate::liquid::Strip::new(os::wallpaper::band(&picture, w, h, from, tall), from as f32))
            })
            .collect();
        link.send(Msg::Wallpaper(small, accent, blurred));
    });
}

/// Let the user choose a picture for an app.
pub fn choose_icon(link: &Link, id: String) {
    let link = link.clone();
    thread("icon", move || {
        if let Some(p) = crate::pick::file() {
            link.send(Msg::ChosenIcon(id, p));
        }
    });
}

// WowIsland background jobs (never block the UI thread).

pub fn fetch_lyrics(link: &Link, key: String, artist: String, title: String, duration: f64) {
    let link = link.clone();
    thread("lyrics", move || {
        let res = wowisland_wow::lyrics::get(&artist, &title, "", duration);
        link.send(Msg::Lyrics(key, res));
    });
}

pub fn refresh_spotify(link: &Link) {
    let link = link.clone();
    thread("spotify-state", move || {
        link.send(Msg::Spotify(wowisland_wow::spotify::state()));
    });
}

pub fn refresh_mullvad(link: &Link, with_relays: bool) {
    let link = link.clone();
    thread("mullvad", move || {
        let st = wowisland_wow::mullvad::status();
        let rel = with_relays.then(|| wowisland_wow::mullvad::relays().ok()).flatten();
        link.send(Msg::Mullvad(st, rel));
    });
}

pub fn scan_localsend(link: &Link) {
    let link = link.clone();
    thread("localsend-scan", move || {
        link.send(Msg::LocalSendDevices(wowisland_wow::localsend::scan()));
    });
}

pub fn send_localsend_blocking(link: &Link, dev: wowisland_wow::localsend::Device, files: Vec<PathBuf>) {
    wowisland_wow::localsend::remember(&dev);
    link.send(Msg::LocalSendStatus(Some(format!("LocalSend → {}…", dev.alias))));
    let alias = dev.alias.clone();
    let res = wowisland_wow::localsend::send(&dev, &files, |step| {
        let txt = match step {
            wowisland_wow::localsend::Step::Waiting => format!("{}…", tr("Waiting")),
            wowisland_wow::localsend::Step::Sending(done, total) => {
                let pct = if total > 0 { (done as f64 / total as f64 * 100.0).round() as u32 } else { 0 };
                format!("{alias} · {pct}%")
            }
        };
        link.send(Msg::LocalSendStatus(Some(txt)));
        true
    });
    link.send(Msg::LocalSendStatus(None));
    match res {
        Ok(n) => link.send(Msg::ToastMsg(format!("LocalSend: {n} → {alias}"))),
        Err(e) => link.send(Msg::ToastMsg(format!("LocalSend: {e}"))),
    }
}

pub fn send_localsend(link: &Link, dev: wowisland_wow::localsend::Device, files: Vec<PathBuf>) {
    let link = link.clone();
    thread("localsend-send", move || send_localsend_blocking(&link, dev, files));
}

pub fn run_ocr_path(link: &Link, path: String) {
    let link = link.clone();
    thread("ocr-qr", move || {
        let out = match os::image::load(&path, 4096) {
            Ok(p) => {
                let rgba = p.rgba();
                wowisland_wow::ocr::analyze_rgba(p.w, p.h, &rgba)
            }
            Err(_) => (None, None),
        };
        link.send(Msg::OcrResult(out.0, out.1));
    });
}

pub fn load_local_tracks(link: &Link) {
    let link = link.clone();
    thread("local-tracks", move || {
        link.send(Msg::LocalPlayerTracks(wowisland_wow::player::library()));
    });
}

pub fn refresh_local_live(link: &Link, loaded_cover_id: Option<String>) {
    let link = link.clone();
    thread("local-live", move || {
        let Some(live) = wowisland_wow::player::live() else {
            link.send(Msg::LocalLive(None, None));
            return;
        };
        let cover = if loaded_cover_id.as_deref() != Some(live.track_id.as_str()) {
            wowisland_wow::player::art_200(&live.track_id)
                .and_then(|uri| wowisland_wow::decode_data_uri(&uri))
                .and_then(|b| os::image::decode(&b, 200).ok())
                .map(|px| (live.track_id.clone(), px))
        } else {
            None
        };
        let state = crate::state::LocalLive {
            track_id: live.track_id,
            title: live.title,
            artist: live.artist,
            album: live.album,
            playing: live.playing,
            position: live.position,
            duration: live.duration,
            at: Instant::now(),
            shuffle: live.shuffle,
            repeat: live.repeat,
        };
        link.send(Msg::LocalLive(Some(state), cover));
    });
}

pub fn probe_grab(link: &Link, seq: u64, url: String) {
    let link = link.clone();
    thread("grab-probe", move || {
        let res = wowisland_wow::grab::probe(&url);
        link.send(Msg::GrabProbed(seq, url, res));
    });
}

pub fn refresh_iphone_diag(link: &Link) {
    let link = link.clone();
    thread("iphone-diag", move || {
        link.send(Msg::IphoneDiag(wowisland_wow::iphone::diag()));
    });
}

/// Parses Claude (`[{"key":"five_hour","pct":42.0,"resets_at":...}]`) or Gemini (`[{"key":"pro","label":"Gemini Pro","pct":...}]`) usage arrays.
fn parse_wow_usage_windows(val: Option<&serde_json::Value>, is_gemini: bool) -> Vec<smooth_core::usage::Window> {
    let Some(v) = val else { return vec![] };
    let mut windows = vec![];
    if let Some(arr) = v.as_array() {
        for w in arr {
            let Some(used) = w.get("pct").or_else(|| w.get("utilization")).and_then(|x| x.as_f64()) else { continue };
            let key = w.get("key").and_then(|x| x.as_str()).unwrap_or("");
            let resets_at = w.get("resets_at").and_then(|x| x.as_str()).and_then(parse_rfc3339_utc).unwrap_or(0);
            let (label, length) = if is_gemini {
                let lbl = w.get("label").and_then(|x| x.as_str()).unwrap_or(key).to_string();
                (lbl, 86_400)
            } else {
                match key {
                    "five_hour" => (String::new(), 18_000),
                    "seven_day" => (String::new(), 604_800),
                    "seven_day_sonnet" => ("Sonnet".to_string(), 604_800),
                    "seven_day_opus" => ("Opus".to_string(), 604_800),
                    other => (other.to_string(), 604_800),
                }
            };
            windows.push(smooth_core::usage::Window { label, used: used.clamp(0.0, 100.0) as f32, resets_at, length });
        }
        return windows;
    }
    for (key, len) in [("five_hour", 18_000i64), ("seven_day", 604_800i64)] {
        if let Some(w) = v.get(key) {
            if let Some(used) = w.get("utilization").or_else(|| w.get("pct")).and_then(|x| x.as_f64()) {
                let resets_at = w.get("resets_at").and_then(|x| x.as_str()).and_then(parse_rfc3339_utc).unwrap_or(0);
                windows.push(smooth_core::usage::Window { label: String::new(), used: used.clamp(0.0, 100.0) as f32, resets_at, length: len });
            }
        }
    }
    windows
}

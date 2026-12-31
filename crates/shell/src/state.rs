//! Everything the interface can show, and everything it can ask for.
use smooth_compose::Bitmap;
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, AppsOn, Config, Island};
use smooth_core::date::Date;
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Town, Weather};
use smooth_core::ics::Event;
use smooth_core::release::{Release, Version};
use smooth_core::stash::{Sort, Stash};
use smooth_core::store::{OwnEvent, ScreenTime, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::Plan;
use smooth_platform as os;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Something that can be shown in a piece of glass.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Island(Island),
    TopIsland,
    /// The second thing that goes on, next to the island.
    TopBubble,
    Home,
    Calendar,
    Start,
    Code,
    /// What was copied, to choose from.
    Clips,
    /// The screenshot that was just taken.
    Shot,
    /// A new version, and what is new in it.
    Update,
    Switcher,
    Quick(Quick),
    Widget(Island),
    Weather,
    /// The windows of one app.
    Windows(String),
    /// One of them, taken from there by the pointer.
    Carried(isize),
    Menu(Menu),
    Tip(String),
    Settings(Page),
    Welcome(u8),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TopTab {
    /// The time and whatever is going on.
    #[default]
    Home,
    Music,
    Alerts,
    Tools,
    Discord,
    Claude,
    Games,
    Devices,
}
impl TopTab {
    pub const ALL: [TopTab; 8] = [TopTab::Home, TopTab::Music, TopTab::Alerts, TopTab::Tools, TopTab::Discord, TopTab::Claude, TopTab::Games, TopTab::Devices];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Main,
    Tray,
    Wifi,
    Bluetooth,
    Sound,
    Power,
    Mullvad,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    App(String),
    StartApp(String),
    /// Asks first: many uninstallers do not.
    Uninstall(String),
    File(String),
    Bar,
    Power,
    Stash(u64),
    /// A program that may have nothing but its icon in the notification area.
    Tray(Option<u32>, String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Look,
    Bar,
    TopIsland,
    Phone,
    Home,
    Search,
    Alerts,
    Keys,
    Ai,
    Feeds,
    Accounts,
    Privacy,
    About,
}
impl Page {
    pub const ALL: [Page; 14] = [
        Page::General,
        Page::Look,
        Page::Bar,
        Page::TopIsland,
        Page::Phone,
        Page::Alerts,
        Page::Accounts,
        Page::Ai,
        Page::Feeds,
        Page::Home,
        Page::Search,
        Page::Keys,
        Page::Privacy,
        Page::About,
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Stash,
    Todo,
    Notes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Search,
    Todo,
    Agenda,
    Timer,
    WifiPassword,
    Town,
    Github,
    Calendar,
    /// A file or address with limits.
    Limits,
    Name,
    Font,
    /// An accent of one's own, `#rrggbb`.
    Accent,
    /// The search in the settings.
    Find,
    Filter,
    /// The search in what was copied.
    Clips,
    MusicFilter,
    GrabCutStart,
    GrabCutEnd,
    ClaudePrompt,
    GrabUrl,
    MullvadFilter,
    GmailEmail,
    GmailPass,
    SpotifyClient,
    DiscordClient,
    DiscordSecret,
    ClaudeDir,
    GeminiClient,
    GeminiSecret,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    Volume,
    Brightness(isize),
    App(String),
    Seek,
    LocalSeek,
    LocalVolume,
    SpotifyVolume,
    Tint,
    IconSize,
    BarTint,
    BarBlur,
    /// How much the edges bend what is behind them.
    BarBend,
    BarRim,
    BarRadius,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    SignOut,
    Restart,
    ShutDown,
}

/// A change to the settings.
pub type Change = Rc<dyn Fn(&mut Config)>;

/// Activities shown on the compact Top Dynamic Island (user can cycle between them).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompactActivity {
    Download,
    Game,
    Discord,
    Media,
    /// Something else that plays at the same time.
    Media2,
    Timer,
    MediaPaused,
    Phone,
}
impl CompactActivity {
    pub fn media(self) -> bool {
        matches!(self, CompactActivity::Media | CompactActivity::Media2 | CompactActivity::MediaPaused)
    }
    pub fn to_tab(self) -> TopTab {
        match self {
            CompactActivity::Media | CompactActivity::Media2 | CompactActivity::MediaPaused => TopTab::Music,
            CompactActivity::Discord => TopTab::Discord,
            CompactActivity::Download => TopTab::Tools,
            CompactActivity::Game => TopTab::Games,
            CompactActivity::Phone => TopTab::Devices,
            CompactActivity::Timer => TopTab::Home,
        }
    }
}

/// Something the Top Island says for a moment.
#[derive(Clone, Debug)]
pub enum TopTransientKind {
    /// Another app wants the user, on this PC or on the iPhone.
    Notif { note: os::notify::Note, phone: bool },
    Mail { account: String, from: String, subject: String, snippet: String },
    /// A download is there.
    Done { title: String, sub: String, path: String, thumb: String, music: bool },
    Charge { name: String, battery: Option<u8>, charging: bool, full: bool },
    GrabOffer { url: String, host: String, music: bool },
    DiscordPresence { name: String, avatar: String, joined: bool },
    /// A word of our own.
    Toast { title: String, body: String, glyph: char, bad: bool },
}

#[derive(Clone, Debug)]
pub struct TopTransient {
    pub kind: TopTransientKind,
    /// How long it stays once it is on show.
    pub stay: Duration,
    /// When it goes; `None` while it waits for its turn.
    pub until: Option<Instant>,
    /// When it happened.
    pub told: Instant,
    /// Tells one from the next.
    pub seq: u64,
}
impl TopTransient {
    pub fn new(kind: TopTransientKind, stay: Duration) -> Self {
        static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        TopTransient { kind, stay, until: None, told: Instant::now(), seq: SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed) }
    }
}

/// So much can wait to be shown; what is older can be read among the notifications.
const WAITING: usize = 6;
/// What nobody got to see in this time is no news any more.
const STALE: Duration = Duration::from_secs(40);
/// How long something stays after the pointer has left it.
const LINGER: Duration = Duration::from_millis(2200);

impl WowState {
    /// Say something after what is waiting already. Another message in the same conversation takes the
    /// place of the one before.
    pub fn tell(&mut self, kind: TopTransientKind, stay: Duration) {
        let same = |a: &TopTransientKind| match (a, &kind) {
            (TopTransientKind::Notif { note: a, .. }, TopTransientKind::Notif { note: b, .. }) => a.aumid == b.aumid && a.app == b.app && a.title == b.title,
            (TopTransientKind::Charge { .. }, TopTransientKind::Charge { .. }) => true,
            (TopTransientKind::DiscordPresence { name: a, .. }, TopTransientKind::DiscordPresence { name: b, .. }) => a == b,
            _ => false,
        };
        let new = TopTransient::new(kind.clone(), stay);
        match self.transients.iter().position(|t| same(&t.kind)) {
            Some(i) => self.transients[i] = new,
            None => self.transients.push_back(new),
        }
        while self.transients.len() > WAITING {
            // The one on show stays.
            self.transients.remove(1);
        }
        self.make_room();
    }
    /// Say it at once: the user has just asked for it.
    pub fn tell_now(&mut self, kind: TopTransientKind, stay: Duration) {
        if let Some(t) = self.transients.front_mut() {
            t.until = None;
        }
        self.transients.push_front(TopTransient::new(kind, stay));
        self.transients.truncate(WAITING);
        self.make_room();
    }
    /// A code does not keep the others waiting for long.
    fn make_room(&mut self) {
        let soon = Instant::now() + Duration::from_secs(6);
        if let Some((_, until)) = &mut self.secret {
            *until = (*until).min(soon);
        }
    }
    /// What the island says instead of its everyday things.
    pub fn telling(&self) -> Option<&TopTransient> {
        self.transients.front().filter(|_| self.secret.is_none() && !self.top_expanded)
    }
    /// Go on to the next one when it is time. `held`: the pointer is on the island. Returns whether something
    /// else is on show now, and when to look again.
    pub fn go_on(&mut self, now: Instant, held: bool) -> (bool, Option<Instant>) {
        let mut changed = false;
        let let_go = std::mem::replace(&mut self.held, held) && !held;
        if let Some((_, until)) = &mut self.secret {
            if let_go {
                *until = (*until).max(now + LINGER);
            }
            if held || *until > now {
                return (false, (!held).then_some(*until));
            }
            self.secret = None;
            changed = true;
        }
        if self.top_expanded {
            // Whoever looks at the open island sees them in its list.
            let before = self.transients.len();
            self.transients.retain(|t| t.until.is_none() && now.saturating_duration_since(t.told) < t.stay);
            let next = self.transients.iter().map(|t| t.told + t.stay).min();
            return (changed || before != self.transients.len(), next);
        }
        loop {
            let many = self.transients.len() > 2;
            let Some(t) = self.transients.front_mut() else { return (changed, None) };
            match &mut t.until {
                None if now.saturating_duration_since(t.told) > STALE => {}
                None => {
                    let stay = if many { t.stay.min(Duration::from_millis(3500)) } else { t.stay };
                    t.until = Some(now + stay);
                    return (true, (!held).then_some(now + stay));
                }
                Some(until) => {
                    if let_go {
                        *until = (*until).max(now + LINGER);
                    }
                    if held || *until > now {
                        return (changed, (!held).then_some(*until));
                    }
                }
            }
            self.transients.pop_front();
            changed = true;
        }
    }
}

/// Live state of the built-in "Ma musique" player.
#[derive(Clone, Debug)]
pub struct LocalLive {
    pub track_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub playing: bool,
    pub position: f64,
    pub duration: f64,
    pub at: Instant,
    pub shuffle: bool,
    pub repeat: u8,
}
impl LocalLive {
    pub fn now(&self) -> f64 {
        let p = self.position + if self.playing { self.at.elapsed().as_secs_f64() } else { 0.0 };
        if self.duration > 0.0 {
            p.min(self.duration)
        } else {
            p
        }
    }
}

/// Interactive state for the `yt-dlp` / `ffmpeg` URL probe card.
#[derive(Clone, Debug)]
pub struct GrabUi {
    pub probing: bool,
    pub probe_seq: u64,
    pub url: String,
    pub info: Option<serde_json::Value>,
    pub err: Option<String>,
    pub kind: String,
    pub fmt: u32,
    pub mix_n: u32,
    pub list_all: bool,
    pub cut_on: bool,
    pub used: HashSet<String>,
}
impl Default for GrabUi {
    fn default() -> Self {
        Self {
            probing: false,
            probe_seq: 0,
            url: String::new(),
            info: None,
            err: None,
            kind: "video".into(),
            fmt: 0,
            mix_n: 0,
            list_all: false,
            cut_on: false,
            used: HashSet::new(),
        }
    }
}

/// Actions handled by the WowIsland native backend layer.
#[derive(Clone, Debug)]
pub enum WowAct {
    TopTab(TopTab),
    TopExpand(bool),
    TopPin,
    CompactCycle(i32),
    /// Show this in the closed island.
    CompactShow(CompactActivity),
    /// Put this one of all that play in front.
    Follow(u64),
    DismissTransient,
    ClickTransient,
    // Music / Local Player / Spotify
    /// 0: the words, 1: our own songs, 2: how loud everything is.
    MusicView(u8),
    LocalPlay(usize),
    LocalControl(&'static str),
    LocalDelete(String),
    LocalOpenFolder,
    SpotifyMode(Option<bool>, Option<&'static str>),
    SpotifyVolStep(i32),
    SpotifyConnect,
    SpotifyDisconnect,
    // Alerts / OTP / Gmail
    DismissSecret,
    ClearMails,
    GmailAdd,
    GmailTest,
    GmailRemove(String),
    // Tools: OCR / Grab / LocalSend
    ShotOcr(u64),
    ShotFull,
    ShotRegion,
    ClearOcr,
    GrabProbe(String),
    GrabSetKind(String),
    GrabSetFmt(u32),
    GrabSetMix(u32),
    GrabToggleListAll,
    GrabToggleCut,
    GrabRunProbed,
    GrabDismissProbe,
    GrabStart(&'static str),
    GrabPasteAndStart(&'static str),
    GrabInstall,
    GrabCancel(u32),
    GrabRetry(u32),
    GrabOpen(u32),
    GrabRemove(u32),
    GrabMusicAdd(u32),
    GrabSpotifyLike(u32),
    GrabPhoneSend(u32),
    GrabClearDone,
    GrabOpenDir,
    LocalSendScan,
    LocalSendPickAndSend(usize),
    // Discord
    DiscordAction(&'static str),
    DiscordConnect,
    DiscordDisconnect,
    // Claude Code & Accounts (Claude + Gemini)
    ClaudeSend,
    ClaudeStop,
    ClaudeReset,
    ClaudeLogin,
    ClaudeAddAccount,
    ClaudeRelogin(String),
    ClaudeRemoveAccount(String),
    ClaudeSaveDir,
    GeminiAddAccount,
    GeminiRelogin(String),
    GeminiRemoveAccount(String),
    GeminiSaveOAuth,
    // Games / LoL Coach
    LolApplyRunes,
    GameLaunch(String),
    // Devices: iPhone / Mullvad
    IphoneRepair,
    IphoneOpenPhoneLink,
    IphoneRefreshDiag,
    MullvadToggle,
    MullvadRefresh,
    MullvadSetLocation(String, Option<String>),
    // Quick Settings / Shell
    MicMuteToggle,
    DarkThemeToggle,
}

#[derive(Clone, Debug)]
pub struct ClaudeChatMsg {
    pub user: bool,
    pub text: String,
    pub tool: Option<String>,
}

/// Live state for all ported WowIsland modules rendered inside the Top Dynamic Island and shell panels.
#[derive(Clone)]
pub struct WowState {
    pub top_expanded: bool,
    pub top_pinned: bool,
    pub top_tab: TopTab,
    pub compact_pin: Option<CompactActivity>,
    pub transients: VecDeque<TopTransient>,
    /// The pointer is on the island, so what it says stays.
    pub held: bool,
    pub game_locked: bool,
    pub local_music_view: bool,
    pub music_mixer_open: bool,
    pub last_playing_at: Option<Instant>,
    // Lyrics
    pub lyrics_key: String,
    pub lyrics: Option<wowisland_wow::lyrics::LyricsResult>,
    pub lyric_line: Option<String>,
    pub lyric_idx: Option<usize>,
    // Spotify & local player
    pub spotify: Option<wowisland_wow::spotify::State>,
    /// When its volume was last changed here: Spotify takes a moment to say so itself.
    pub spotify_turned: Option<Instant>,
    /// The device whose volume Spotify would not change; Windows does it instead.
    pub spotify_deaf: Option<String>,
    pub player_tracks: Vec<wowisland_wow::player::Track>,
    pub player_now: Option<String>,
    pub local_live: Option<LocalLive>,
    pub local_cover: Option<(String, Rc<Bitmap>, Option<Color>)>,
    pub local_volume: u8,
    // Alerts / Gmail
    pub gmail_statuses: Vec<wowisland_wow::gmail::GmailStatus>,
    pub mails: Vec<(String, String, String, String)>,
    pub secret: Option<(wowisland_wow::alerts::SecretEvent, Instant)>,
    // Grab / browser downloads / LocalSend
    pub grab_setup: serde_json::Value,
    pub grab_jobs: Vec<wowisland_wow::grab::Job>,
    pub grab: GrabUi,
    /// Last copied media URL (kept for 120s so it is never lost when the banner fades).
    pub last_grab_url: Option<(String, Instant)>,
    pub downloads: Vec<wowisland_wow::downloads::Download>,
    pub localsend_devices: Vec<wowisland_wow::localsend::Device>,
    pub localsend_status: Option<String>,
    // OCR / QR
    pub ocr_text: Option<String>,
    pub ocr_qr: Option<String>,
    pub ocr_busy: bool,
    // Discord
    pub discord: wowisland_wow::discord::Voice,
    // Claude Code & multi-accounts (+ Gemini multi-accounts)
    pub claude_status: serde_json::Value,
    pub claude_messages: Vec<ClaudeChatMsg>,
    pub claude_streaming: bool,
    pub claude_accounts: serde_json::Value,
    pub gemini_accounts: serde_json::Value,
    // Games / LoL Coach
    pub games: wowisland_wow::games::GameState,
    pub lol: Option<wowisland_wow::lol::Coach>,
    // Devices
    pub iphone: wowisland_wow::iphone::PhoneState,
    pub iphone_diag: Option<wowisland_wow::iphone::Diag>,
    pub mullvad: serde_json::Value,
    pub mullvad_relays: Vec<serde_json::Value>,
    // Misc
    pub cpu_temp: Option<f32>,
}

impl Default for WowState {
    fn default() -> Self {
        Self {
            top_expanded: false,
            top_pinned: false,
            top_tab: TopTab::default(),
            compact_pin: None,
            transients: VecDeque::new(),
            held: false,
            game_locked: false,
            local_music_view: false,
            music_mixer_open: false,
            last_playing_at: None,
            lyrics_key: String::new(),
            lyrics: None,
            lyric_line: None,
            lyric_idx: None,
            spotify: None,
            spotify_turned: None,
            spotify_deaf: None,
            player_tracks: vec![],
            player_now: None,
            local_live: None,
            local_cover: None,
            local_volume: 100,
            gmail_statuses: vec![],
            mails: vec![],
            secret: None,
            grab_setup: serde_json::Value::Null,
            grab_jobs: vec![],
            grab: GrabUi::default(),
            last_grab_url: None,
            downloads: vec![],
            localsend_devices: vec![],
            localsend_status: None,
            ocr_text: None,
            ocr_qr: None,
            ocr_busy: false,
            discord: wowisland_wow::discord::Voice::default(),
            claude_status: serde_json::Value::Null,
            claude_messages: vec![],
            claude_streaming: false,
            claude_accounts: serde_json::Value::Null,
            gemini_accounts: serde_json::Value::Null,
            games: wowisland_wow::games::GameState::default(),
            lol: None,
            iphone: wowisland_wow::iphone::PhoneState::default(),
            iphone_diag: None,
            mullvad: serde_json::Value::Null,
            mullvad_relays: vec![],
            cpu_temp: None,
        }
    }
}

/// What happens when something is clicked.
#[derive(Clone)]
pub enum Act {
    None,
    Open(What),
    Toggle(What),
    Close,
    App(String),
    Windows(String),
    Launch(String),
    Admin(String),
    NewWindow(String),
    Pin(String),
    Unpin(String),
    StartPin(String, bool),
    Uninstall(String),
    HideApp(String),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String),
    EndProcess(u32),
    Window(isize),
    CloseWindow(isize),
    Media(os::media::Cmd),
    Timer(i64),
    Focus,
    TimerPause,
    TimerStop,
    Tab(Tab),
    /// Copy it and put it where the user was writing.
    Paste(u64),
    StashCopy(u64),
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    Sort(Sort),
    /// Draw on a picture.
    Edit(String),
    TodoDone(usize),
    TodoDelete(usize),
    NoteOpen(u32),
    /// Show a thread of T3 Code.
    Agent(String),
    NoteDismiss(u32),
    NotesClear,
    CopyCode,
    Day(Date),
    Month,
    /// Open or close the explanation with this title.
    Fold(String),
    EventDelete(usize),
    Field(Field),
    Submit(Field),
    Slide(Slide),
    Result(usize),
    Session(Session),
    Wifi(bool),
    Bluetooth(bool),
    Connect(String, bool),
    Disconnect,
    Output(String),
    Mixer,
    Mute,
    MuteApp(String, bool),
    Mode(os::power::Mode),
    Plan(u128),
    Tray(usize),
    TrayMenu(usize),
    Wallpaper(String),
    ScreenDay(i64),
    Url(String),
    Reveal(String),
    Copy(String),
    Town(Town),
    Set(Change),
    Autostart(bool),
    ClaudeSetup,
    /// Ask for a new version now.
    LookForUpdate,
    Update,
    ColorPicker,
    Quit,
    RestartExplorer,
    Wow(WowAct),
}

#[derive(Clone, Debug, PartialEq)]
pub enum IconRef {
    Glyph(char),
    App(String),
    File(String),
}

#[derive(Clone)]
pub struct Hit {
    pub title: String,
    pub sub: String,
    pub icon: IconRef,
    pub act: Act,
    pub kind: &'static str,
    /// Further things to do: glyph, name, action.
    pub more: Vec<(char, &'static str, Act)>,
    pub score: i32,
}

#[derive(Clone, Debug)]
pub struct Timer {
    pub total: i64,
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(Instant::now()))
    }
}

/// Something the pill says for a few seconds.
#[derive(Clone, Debug)]
pub struct Toast {
    pub note: os::notify::Note,
    pub until: Instant,
    /// Where a click leads.
    pub to: To,
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// Whoever sent it.
    Sender,
    /// A thread of T3 Code.
    Thread(String),
    Update,
}

/// What is known about new versions.
#[derive(Clone, Debug, Default)]
pub struct Update {
    /// The newest one, which may be the one that is running.
    pub release: Option<Release>,
    pub stage: Stage,
    /// When GitHub answered last, in local time.
    pub looked: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Looking,
    Fetching(f32),
    /// In place; this copy is about to end.
    Ready,
    Failed(String),
}
impl Update {
    /// A version newer than this one.
    pub fn newer(&self) -> Option<&Release> {
        self.release.as_ref().filter(|r| r.version > Version::own())
    }
    pub fn busy(&self) -> bool {
        matches!(self.stage, Stage::Fetching(_) | Stage::Ready)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub digits: String,
    pub from: String,
    pub copied: bool,
    pub until: Instant,
}

/// A screenshot the pill has on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub until: Instant,
    /// Its picture is still on the way there.
    pub away: bool,
}

/// What the pill is showing while closed; the first that applies.
#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    /// Agents that wait or work, when there is nothing else to tell.
    Agents,
    Volume,
    Toast,
    Shot,
    Code,
    Timer,
    Media,
    Next(usize),
    Idle,
}

pub struct State {
    pub cfg: Config,
    pub look: os::util::SystemLook,
    pub pal: Palette,
    /// Taken from the wallpaper.
    pub accent: Color,
    /// The accent that was chosen, before any ground makes it darker.
    pub ink: Color,
    /// Local time in seconds.
    pub now: i64,
    pub user: String,

    pub apps: Vec<os::apps::App>,
    pub wins: Vec<os::wins::Win>,
    /// Window → app id.
    pub owner: HashMap<isize, String>,
    pub names: HashMap<String, String>,
    pub active: isize,
    pub attention: HashSet<isize>,
    pub tasks: Vec<Task>,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    /// The same pins as Windows keeps them.
    pub shortcuts: Vec<smooth_core::tasks::Shortcut>,
    pub icons: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    pub wanted: RefCell<HashSet<String>>,
    /// The colour of each icon that was asked for.
    pub tints: RefCell<HashMap<String, Option<Color>>>,

    /// Everything that plays.
    pub media: crate::playing::Media,
    pub players: Vec<os::media::Player>,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    pub mixer: bool,
    pub net: os::net::Net,
    pub battery: Option<os::power::Battery>,
    pub screens: Vec<os::power::Screen>,
    pub mode: Option<os::power::Mode>,
    pub plans: Vec<os::power::Plan>,
    pub in_use: os::privacy::InUse,

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    pub traffic: VecDeque<(f32, f32)>,
    pub top: Vec<os::stats::Process>,

    pub notes: Vec<os::notify::Note>,
    pub notes_denied: bool,
    pub toast: Option<Toast>,
    /// The threads of T3 Code, once they are known.
    pub agents: Option<Vec<Agent>>,
    pub code: Option<Code>,
    pub shot: Option<Shot>,
    pub volume_until: Option<Instant>,
    pub tray: Vec<os::tray::Icon>,

    pub weather: Option<Weather>,
    pub towns: Vec<Town>,
    pub events: Vec<Event>,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    pub stash: Stash,
    pub screen: ScreenTime,
    pub accounts: Vec<Plan>,
    pub found: crate::jobs::Found,
    pub github: Vec<(Date, u8, u32)>,
    pub update: Update,
    pub wallpaper: Option<Rc<Bitmap>>,
    pub wallpapers: Vec<String>,
    pub recent: Vec<(String, String)>,
    pub timer: Option<Timer>,

    // The interface itself.
    pub tab: Tab,
    pub day: Date,
    pub month: bool,
    /// Titles of the explanations in the settings that are open.
    pub unfolded: std::collections::BTreeSet<String>,
    pub drafts: BTreeMap<Field, TextBox>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    /// What the list of copied things shows, and which part of them.
    pub clips: Vec<u64>,
    pub sort: Sort,
    /// Which of them, in search, in that list and in the switcher.
    pub selected: usize,
    pub screen_day: i64,
    pub wifi_ask: Option<String>,
    pub switch: Vec<isize>,
    pub monitor: isize,
    /// The main one of the screens with a bar.
    pub main: isize,
    pub claude_ready: bool,
    pub autostart: bool,
    pub wow: WowState,
}

impl State {
    pub fn new(cfg: Config, look: os::util::SystemLook) -> State {
        let accent = smooth_core::color::rgb(0x7aa2f7);
        let now = os::util::local_now();
        State {
            pal: Palette::new(true, accent, cfg.look.tint),
            cfg,
            look,
            accent,
            ink: accent,
            now,
            user: String::new(),
            apps: vec![],
            wins: vec![],
            owner: Default::default(),
            names: Default::default(),
            active: 0,
            attention: Default::default(),
            agents: None,
            tasks: vec![],
            order: vec![],
            taskbar_pins: vec![],
            shortcuts: vec![],
            icons: Default::default(),
            wanted: Default::default(),
            tints: Default::default(),
            media: Default::default(),
            players: vec![],
            levels: Default::default(),
            sound: Default::default(),
            mixer: false,
            net: Default::default(),
            battery: None,
            screens: vec![],
            mode: None,
            plans: vec![],
            in_use: Default::default(),
            stats: Default::default(),
            cpu: Default::default(),
            traffic: Default::default(),
            top: vec![],
            notes: vec![],
            notes_denied: false,
            toast: None,
            code: None,
            shot: None,
            volume_until: None,
            tray: vec![],
            weather: None,
            towns: vec![],
            events: vec![],
            own: vec![],
            todos: vec![],
            stash: Default::default(),
            screen: Default::default(),
            accounts: vec![],
            found: Default::default(),
            github: vec![],
            update: Update::default(),
            wallpaper: None,
            wallpapers: vec![],
            recent: vec![],
            timer: None,
            tab: Tab::Stash,
            day: Date::of(now),
            month: false,
            unfolded: Default::default(),
            drafts: Default::default(),
            field: None,
            results: vec![],
            clips: vec![],
            sort: Sort::All,
            selected: 0,
            screen_day: 0,
            wifi_ask: None,
            switch: vec![],
            monitor: 0,
            main: 0,
            claude_ready: false,
            autostart: false,
            wow: WowState::default(),
        }
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    pub fn h24(&self) -> bool {
        use smooth_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    /// Whether the Top Island should display the built-in "Ma musique" player as the active media source.
    pub fn local_music_active(&self) -> bool {
        self.media.order.first() == Some(&crate::playing::OWN)
    }
    /// Claude accounts whose sign-in has run out, id and name: nothing is known of their limits until one signs in again.
    pub fn lapsed(&self) -> Vec<(String, String)> {
        let text = |a: &serde_json::Value, k: &str| a[k].as_str().filter(|s| !s.is_empty()).map(String::from);
        let all = self.wow.claude_accounts.as_array().map(Vec::as_slice).unwrap_or_default();
        all.iter()
            .filter(|a| a.get("same_as").is_none() && a["usage"].as_array().is_none_or(|u| u.is_empty()))
            .map(|a| {
                let name = ["name", "label", "email"].iter().find_map(|k| text(a, k));
                (text(a, "id").unwrap_or_else(|| "main".into()), name.unwrap_or_else(|| "Claude".into()))
            })
            .collect()
    }
    /// Dynamic accent color for the Top Dynamic Island glass backdrop (transient accent or active album cover).
    pub fn top_album_accent(&self) -> Option<Color> {
        use smooth_core::color::rgb;
        if let Some((sec, _)) = &self.wow.secret {
            return Some(rgb(if sec.code.is_some() { 0x30d158 } else { 0x0a84ff }));
        }
        if let Some(tr) = self.wow.telling() {
            return match &tr.kind {
                TopTransientKind::Notif { note, .. } => self.tint(&self.note_icon(note)),
                TopTransientKind::Mail { .. } => Some(rgb(0xea4335)),
                TopTransientKind::Done { .. } => Some(rgb(0x30d158)),
                TopTransientKind::Toast { bad, .. } => bad.then(|| rgb(0xff453a)),
                TopTransientKind::Charge { charging, battery, .. } => Some(rgb(if !*charging && battery.unwrap_or(100) <= 20 { 0xff453a } else { 0x30d158 })),
                TopTransientKind::GrabOffer { .. } => Some(rgb(0x0a84ff)),
                TopTransientKind::DiscordPresence { .. } => Some(rgb(0x5865f2)),
            };
        }
        if !self.cfg.look.album_colour {
            return None;
        }
        // The second one of those that play has its own colour while it is on show.
        let second = !self.wow.top_expanded && self.active_compact() == Some(CompactActivity::Media2);
        let key = *self.media.order.get(usize::from(second))?;
        (self.sounds(key) || self.wow.top_expanded).then(|| self.colour_of(key)).flatten()
    }
    /// Ordered list of active compact activities (matching `v0.2.1-tauri`).
    pub fn compact_activities(&self) -> Vec<CompactActivity> {
        let w = &self.wow;
        let mut list = Vec::new();
        let has_dl = !w.downloads.is_empty()
            || w.grab_jobs.iter().any(|j| matches!(j.status.as_str(), "queued" | "running" | "post"))
            || w.localsend_status.is_some();
        if has_dl {
            list.push(CompactActivity::Download);
        }
        if w.games.running.is_some() || w.lol.is_some() {
            list.push(CompactActivity::Game);
        }
        if w.discord.channel.is_some() {
            list.push(CompactActivity::Discord);
        }
        let playing = self.anything_plays();
        let recently_played = w.last_playing_at.is_some_and(|t| t.elapsed() < Duration::from_secs(45));
        if playing {
            list.push(CompactActivity::Media);
            if self.media.order.get(1).is_some_and(|k| self.sounds(*k)) {
                list.push(CompactActivity::Media2);
            }
        }
        if self.timer.is_some() {
            list.push(CompactActivity::Timer);
        }
        if !self.media.order.is_empty() && !playing && (recently_played || w.local_live.is_some()) {
            list.push(CompactActivity::MediaPaused);
        }
        if w.iphone.connected && w.iphone.battery.is_some() {
            list.push(CompactActivity::Phone);
        }
        list
    }
    /// Currently displayed compact activity, respecting `compact_pin`.
    pub fn active_compact(&self) -> Option<CompactActivity> {
        let list = self.compact_activities();
        if let Some(pin) = self.wow.compact_pin {
            if list.contains(&pin) {
                return Some(pin);
            }
        }
        list.first().copied()
    }
    /// What goes on besides it, for the bubble next to the closed island: whatever else plays, or the next in the list.
    pub fn second_compact(&self) -> Option<CompactActivity> {
        let w = &self.wow;
        if w.top_expanded || w.game_locked || w.secret.is_some() || w.telling().is_some() {
            return None;
        }
        let (list, now) = (self.compact_activities(), self.active_compact()?);
        let mut rest = list.iter().copied().filter(|a| *a != now);
        rest.clone().find(|a| now.media() && a.media()).or_else(|| rest.next())
    }
    /// Returns the most recently copied media URL if it is fresh (<120s) and not already downloaded.
    pub fn fresh_recent_grab_url(&self) -> Option<String> {
        let (u, at) = self.wow.last_grab_url.as_ref()?;
        if at.elapsed() > Duration::from_secs(120) || self.wow.grab.used.contains(u) {
            return None;
        }
        Some(u.clone())
    }
    pub fn clock(&self, minutes: i64) -> String {
        smooth_core::date::clock(minutes, self.h24())
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }
    /// Which of the listed clips to begin with: the one copied last. Those kept for good stand above
    /// it. In a search the best is always the first.
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    /// The picture for an app or file, or nothing yet; a missing one is asked for.
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i.clone(),
            None => {
                self.wanted.borrow_mut().insert(key.to_string());
                None
            }
        }
    }
    /// The colour an icon is known by, once it is loaded.
    pub fn tint(&self, key: &str) -> Option<Color> {
        if let Some(c) = self.tints.borrow().get(key) {
            return *c;
        }
        let b = self.icon(key)?;
        let rgba: Vec<u8> = b.bgra.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
        let c = smooth_core::color::accent(&rgba);
        self.tints.borrow_mut().insert(key.into(), c);
        c
    }
    /// The key of the picture that stands for whoever sent a notification. Those of the iPhone are not on this PC.
    pub fn note_icon(&self, n: &os::notify::Note) -> String {
        if wowisland_wow::phone_apps::is_phone(&n.aumid) {
            wowisland_wow::phone_apps::icon_key(&n.aumid, &n.app)
        } else {
            self.sender(n)
        }
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        let (id, name) = (&n.aumid, &n.app);
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).clone()
    }
    pub fn app_name(&self, id: &str) -> String {
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    /// Whether the bar of a screen leaves out what is on the others.
    fn own_only(&self, monitor: isize) -> bool {
        let b = &self.cfg.bar;
        b.all_screens && (b.apps_on == AppsOn::Own || b.apps_on == AppsOn::MainAndOwn && monitor != self.main)
    }
    /// The app buttons of one screen.
    pub fn tasks_on(&self, monitor: isize) -> Vec<Task> {
        if !self.own_only(monitor) {
            return self.tasks.clone();
        }
        smooth_core::tasks::only(&self.tasks, monitor == self.main, |h| self.wins.iter().any(|w| w.hwnd == h && w.monitor == monitor))
    }
    /// The windows an app button of that screen stands for, front to back. If they are all elsewhere, those.
    pub fn windows_on(&self, id: &str, monitor: isize) -> Vec<&os::wins::Win> {
        let all: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).collect();
        let own: Vec<_> = all.iter().copied().filter(|w| w.monitor == monitor).collect();
        if own.is_empty() || !self.own_only(monitor) {
            all
        } else {
            own
        }
    }
    pub fn pill(&self) -> Pill {
        let now = Instant::now();
        let toast = self.toast.as_ref().map(|t| t.until).filter(|t| *t > now);
        let shot = self.shot.map(|s| s.until).filter(|t| *t > now);
        if self.volume_until.is_some_and(|t| t > now) {
            Pill::Volume
        } else if shot.is_some() && shot > toast {
            // Of these two whichever came last.
            Pill::Shot
        } else if toast.is_some() {
            Pill::Toast
        } else if self.code.as_ref().is_some_and(|c| c.until > now) {
            Pill::Code
        } else if self.timer.is_some() {
            Pill::Timer
        } else if self.lead().is_some_and(|p| p.track.playing) {
            Pill::Media
        } else if let Some(i) = self.next_event() {
            Pill::Next(i)
        } else if !self.busy_agents().is_empty() {
            Pill::Agents
        } else if self.lead().is_some() {
            Pill::Media
        } else {
            Pill::Idle
        }
    }
    /// T3 Code, if it is installed.
    pub fn t3(&self) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.name.starts_with("T3 Code"))
    }
    /// The agents that wait for the user, or else those at work, if that is of interest.
    pub fn busy_agents(&self) -> Vec<&Agent> {
        let all = || self.agents.iter().flatten();
        let waiting: Vec<_> = all().filter(|a| a.phase.waits()).collect();
        if waiting.is_empty() && self.cfg.alerts.agents == Agents::All {
            all().filter(|a| a.phase == Phase::Working).collect()
        } else {
            waiting
        }
    }
    /// Does a program want the user?
    pub fn alert(&self, t: &Task) -> bool {
        t.windows.iter().any(|w| self.attention.contains(w)) || !t.windows.is_empty() && self.t3().is_some_and(|a| a.id == t.id) && self.agents.iter().flatten().any(|a| a.phase.waits())
    }
    /// An event starting within the hour.
    fn next_event(&self) -> Option<usize> {
        self.events.iter().position(|e| !e.all_day && e.start >= self.now - 300 && e.start <= self.now + 3600)
    }
    /// Events of one day, own ones included, in order: start, end, title, place, index of an own event.
    pub fn agenda(&self, day: Date) -> Vec<(i64, i64, String, String, Option<usize>)> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let mut v: Vec<_> = self
            .events
            .iter()
            .filter(|e| e.start < b && e.end.max(e.start + 1) > a)
            .map(|e| (if e.all_day { a } else { e.start }, if e.all_day { b } else { e.end }, e.title.clone(), e.place.clone(), None))
            .collect();
        v.extend(self.own.iter().enumerate().filter(|(_, e)| e.start >= a && e.start < b).map(|(i, e)| (e.start, e.start, e.title.clone(), String::new(), Some(i))));
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)));
        v
    }
    pub fn unread(&self) -> usize {
        self.notes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(title: &str) -> TopTransientKind {
        TopTransientKind::Toast { title: title.into(), body: String::new(), glyph: ' ', bad: false }
    }
    fn on_show(w: &WowState) -> &str {
        match w.telling().map(|t| &t.kind) {
            Some(TopTransientKind::Toast { title, .. }) => title,
            _ => "",
        }
    }
    #[test]
    fn everything_said_gets_its_own_time() {
        let (mut w, t, s) = (WowState::default(), Instant::now(), Duration::from_secs(5));
        w.tell(word("a"), s);
        w.tell(word("b"), s);
        assert_eq!(w.go_on(t, false), (true, Some(t + s)));
        assert_eq!(on_show(&w), "a");
        // The second one starts to count only now.
        assert_eq!(w.go_on(t + s, false), (true, Some(t + s + s)));
        assert_eq!(on_show(&w), "b");
        assert_eq!(w.go_on(t + s + s, false), (true, None));
        assert_eq!(on_show(&w), "");
    }
    #[test]
    fn it_stays_under_the_pointer_and_a_little_longer() {
        let (mut w, t, s) = (WowState::default(), Instant::now(), Duration::from_secs(5));
        w.tell(word("a"), s);
        w.go_on(t, false);
        assert_eq!(w.go_on(t + s * 3, true), (false, None));
        assert_eq!(w.go_on(t + s * 3, false), (false, Some(t + s * 3 + LINGER)));
        assert!(w.go_on(t + s * 3 + LINGER, false).0);
    }
    #[test]
    fn a_conversation_does_not_queue_up_behind_itself() {
        let note = |id, title: &str, body: &str| TopTransientKind::Notif {
            note: os::notify::Note { id, app: "WhatsApp".into(), aumid: "wa".into(), title: title.into(), body: body.into(), at: 0, face: None, link: None },
            phone: true,
        };
        let mut w = WowState::default();
        w.tell(note(1, "Leo", "hey"), Duration::from_secs(5));
        w.tell(note(2, "Maya", "yo"), Duration::from_secs(5));
        w.tell(note(3, "Leo", "you there?"), Duration::from_secs(5));
        assert_eq!(w.transients.len(), 2);
        assert!(matches!(&w.transients[0].kind, TopTransientKind::Notif { note, .. } if note.id == 3));
    }

    #[test]
    fn a_second_screen_shows_what_is_on_it() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, french: false, accent: None });
        st.main = 1;
        for (hwnd, id, monitor) in [(10, "a", 1), (11, "a", 2), (12, "b", 1)] {
            st.wins.push(os::wins::Win { hwnd, title: "x".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: false, monitor });
            st.owner.insert(hwnd, id.into());
        }
        let task = |id: &str, windows: &[isize], pinned| Task { id: id.into(), windows: windows.to_vec(), pinned };
        st.tasks = vec![task("pin", &[], true), task("a", &[10, 11], false), task("b", &[12], false)];
        let shown = |st: &State, m| st.tasks_on(m).iter().map(|t| format!("{}{}", t.id, t.windows.len())).collect::<Vec<_>>().join(" ");
        let windows = |st: &State, id, m| st.windows_on(id, m).iter().map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "pin0 a2 b1".into()));
        st.cfg.bar.apps_on = AppsOn::MainAndOwn;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "a1".into()));
        assert_eq!((windows(&st, "a", 1), windows(&st, "a", 2)), (vec![10, 11], vec![11]));
        assert_eq!(windows(&st, "b", 2), [12], "better the one elsewhere than a second one");
        st.cfg.bar.apps_on = AppsOn::Own;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a1 b1".into(), "a1".into()));
        // With a single bar nothing may go missing.
        st.cfg.bar.all_screens = false;
        assert_eq!(shown(&st, 1), "pin0 a2 b1");
    }
    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, french: false, accent: None });
        let d = Date::new(2026, 12, 24);
        st.events = vec![Event { title: "Holiday".into(), place: String::new(), start: d.at(0), end: d.add(2).at(0), all_day: true }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert_eq!((v.len(), v[0].0, v[0].1), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
    }
}

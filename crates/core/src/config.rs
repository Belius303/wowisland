//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::Color;
use crate::feeds::Town;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(Edge { Bottom, Top });
choice!(
    /// Which open apps the bar of a screen shows, when there is one on every screen. `MainAndOwn`: all of them on the
    /// main one, elsewhere those with a window there. `Own`: on each those with a window there; pins stay on the main one.
    AppsOn { Everywhere, MainAndOwn, Own }
);
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// Which limit of an account stands for all of them.
    Number { Fullest, Session, Week }
);
choice!(
    /// What the numbers and rings of the AI limits stand for.
    Count { Left, Used }
);
choice!(
    /// How much of the AI limits the bar shows: only rings, one inside the other, or also words.
    Detail { Rings, Numbers, Names }
);
choice!(
    /// Which news of the agents in T3 Code the pill tells: none, only when one cannot go on alone, or also when one is done.
    Agents { Off, Needed, All }
);
choice!(
    /// Where an AI account is shown.
    Seat { Bar, Panel, Hidden }
);
choice!(
    /// What the disk island tells: the space that is left, or how busy the drive is.
    DiskShows { Free, Activity }
);
choice!(Glass { Live, Wallpaper, Solid });
choice!(
    /// One bar: as wide as what is on it, from side to side with a margin, or from edge to edge.
    /// `Islands`: no bar, every group is a piece of glass of its own.
    Shape { Pill, Float, Full, Islands }
);
choice!(
    /// What the bar is made of.
    Material { Liquid, Clear, Frost, Dark, Light }
);
choice!(
    /// What says that an app is running, and which one is in front.
    Indicator { Pill, Dot, Hidden }
);
choice!(
    /// The colours of the start button.
    StartLogo { White, Blood, Blue, Accent, Colour }
);
choice!(Theme { Dark, Light, Auto });
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
choice!(Lang { Auto, Fr, En, Pl });
choice!(Size { Normal, Small, Large, Larger });
choice!(Engine { Google, DuckDuckGo, Bing, Brave });

impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Bing => "Bing",
            Engine::Brave => "Brave",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Pill,
    Apps,
    Memory,
    Cpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Wallpaper,
    Tray,
    Mullvad,
    Phone,
    WorldClock,
    Progress,
    Trash,
    Desktop,
}

impl Island {
    pub const ALL: &'static [Island] = &[
        Island::Status,
        Island::Pill,
        Island::Apps,
        Island::Memory,
        Island::Cpu,
        Island::Disk,
        Island::Network,
        Island::Ai,
        Island::Github,
        Island::ScreenTime,
        Island::Wallpaper,
        Island::Tray,
        Island::Mullvad,
        Island::Phone,
        Island::WorldClock,
        Island::Progress,
        Island::Trash,
        Island::Desktop,
    ];
    /// The pill and the apps are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorldClock {
    pub name: String,
    /// Offset from UTC in minutes (e.g. -300 for New York EST, 540 for Tokyo).
    pub offset_min: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TopIsland {
    pub enabled: bool,
    pub hover_expand: bool,
    pub game_hover_lock: bool,
    pub lyrics_compact: bool,
    pub auto_copy_otp: bool,
    pub clear_otp_clipboard: bool,
    pub show_all_mails: bool,
    pub hide_in_fullscreen: bool,
    pub chime: bool,
    pub island_only_notifs: bool,
    pub world_clocks: Vec<WorldClock>,
}

impl Default for TopIsland {
    fn default() -> Self {
        Self {
            enabled: true,
            hover_expand: true,
            game_hover_lock: true,
            lyrics_compact: false,
            auto_copy_otp: true,
            clear_otp_clipboard: false,
            show_all_mails: true,
            hide_in_fullscreen: true,
            chime: true,
            island_only_notifs: false,
            world_clocks: vec![
                WorldClock { name: "New York".into(), offset_min: -300 },
                WorldClock { name: "Tokyo".into(), offset_min: 540 },
            ],
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub feeds: Feeds,
    pub ai: Ai,
    pub top_island: TopIsland,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    pub language: Lang,
    pub name: String,
    pub size: Size,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    pub clock: Clock,
    pub week_starts_monday: bool,
    pub welcomed: bool,
    /// Ask GitHub for new versions.
    pub updates: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub glass: Glass,
    /// How solid panels and menus are: 0.3 (clear) – 1 (solid).
    pub tint: f32,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    pub font: String,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub marquee: bool,
    pub album_colour: bool,
    /// The looks chosen in WowIsland 0.2 have been taken over.
    pub adopted: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    pub shape: Shape,
    pub material: Material,
    /// How much of its own colour the glass has, 0–1.
    pub tint: f32,
    /// In device-independent pixels.
    pub blur: f32,
    /// How strongly the edges bend what is behind them, 0–1.
    pub refraction: f32,
    /// The light on the outline, 0–1.
    pub rim: f32,
    pub radius: f32,
    pub shadow: bool,
    /// A ground of its own under each group.
    pub caps: bool,
    pub indicator: Indicator,
    pub logo: StartLogo,
    pub order: Vec<Island>,
    pub all_screens: bool,
    /// Only with a bar on every screen.
    pub apps_on: AppsOn,
    /// Open panels beside the bar without moving its islands.
    pub floating_panels: bool,
    pub hide: Hide,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    pub magnify: bool,
    pub middle_click_closes: bool,
    pub labels: bool,
    pub disk: DiskShows,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub start_pins: Option<Vec<String>>,
    /// Persistent notification icon identities, in the order they were pinned.
    pub tray_pins: Vec<String>,
    /// Live-sync pins from Windows taskbar (`User Pinned\TaskBar`).
    pub sync_windows_pins: bool,
    /// Show CPU temperature (°C) on the CPU island and widget when available.
    pub show_cpu_temp: bool,
}

impl Bar {
    pub fn toggle_tray_pin(&mut self, key: &str) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.tray_pins.retain(|k| k != key);
        } else {
            self.tray_pins.push(key.to_owned());
            if !self.order.contains(&Island::Tray) {
                let at = self.order.iter().position(|i| *i == Island::Status).unwrap_or(0);
                self.order.insert(at, Island::Tray);
            }
        }
    }
}

impl Bar {
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;
    pub const BLUR_MAX: f32 = 40.0;
    pub const RADIUS_MAX: f32 = 26.0;
    /// Whether the groups lie on one bar.
    pub fn joined(&self) -> bool {
        self.shape != Shape::Islands
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub focus_minutes: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    pub files: bool,
    pub recent: bool,
    /// Every app below the pins in Start; without it the search still finds them.
    pub all_apps: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    pub in_pill: bool,
    pub codes: bool,
    pub seconds: u32,
    pub agents: Agents,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    pub muted: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub exes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub clipboard: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what T3 Code knows.
    pub t3: bool,
    pub codex: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    pub count: Count,
    pub detail: Detail,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: Lang::Auto,
            name: String::new(),
            size: Size::Normal,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            media_keys: true,
            clips_key: true,
            clock: Clock::Auto,
            week_starts_monday: true,
            welcomed: false,
            updates: true,
        }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Auto,
            glass: Glass::Wallpaper,
            tint: 0.9,
            accent: "#ff375f".into(),
            font: String::new(),
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            marquee: true,
            album_colour: true,
            adopted: false,
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            edge: Edge::Bottom,
            shape: Shape::Pill,
            material: Material::Liquid,
            tint: 0.15,
            blur: 3.0,
            refraction: 0.72,
            rim: 0.7,
            radius: 22.0,
            shadow: true,
            caps: true,
            indicator: Indicator::Pill,
            logo: StartLogo::Blood,
            order: vec![Disk, Memory, Cpu, Status, Pill, Apps, Ai],
            all_screens: true,
            apps_on: AppsOn::Everywhere,
            floating_panels: false,
            hide: Hide::Never,
            reserve_space: true,
            icon_size: 26.0,
            magnify: true,
            middle_click_closes: false,
            labels: true,
            disk: DiskShows::Free,
            pins: None,
            hidden_apps: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
            tray_pins: vec![],
            sync_windows_pins: true,
            show_cpu_temp: true,
        }
    }
}
impl Default for Home {
    fn default() -> Self {
        Self { media: true, timer: true, stash: true, todo: true, notifications: true, calendar: true, focus_minutes: 25 }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self { engine: Engine::Google, files: true, recent: true, all_apps: true }
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self { do_not_disturb: false, in_pill: true, codes: true, seconds: 6, agents: Agents::Off, shots: true, muted: vec![] }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), calendars: vec![], clipboard: true }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self { t3: true, codex: true, sources: vec![], number: Number::Fullest, count: Count::Left, detail: Detail::Rings, warn: true, accounts: BTreeMap::new() }
    }
}
impl Ai {
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
impl Config {
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest.
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let mut one = toml::Table::new();
                one.insert(key.clone(), val.clone());
                if toml::Value::Table(one).try_into::<T>().is_ok() {
                    good.insert(key.clone(), val.clone());
                }
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
            top_island: section(&t, "top_island"),
        };
        c.repair();
        c
    }
    pub fn repair(&mut self) {
        let mut seen = std::collections::HashSet::new();
        self.bar.order.retain(|i| seen.insert(*i));
        for (must, at) in [(Island::Pill, self.bar.order.len() / 2), (Island::Status, 0), (Island::Apps, usize::MAX)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        let within = |v: &mut f32, least: f32, most: f32, usual: f32| *v = if v.is_finite() { v.clamp(least, most) } else { usual };
        within(&mut self.look.tint, 0.3, 1.0, 0.9);
        within(&mut self.bar.tint, 0.0, 1.0, 0.15);
        within(&mut self.bar.blur, 0.0, Bar::BLUR_MAX, 3.0);
        within(&mut self.bar.refraction, 0.0, 1.0, 0.72);
        within(&mut self.bar.rim, 0.0, 1.0, 0.7);
        within(&mut self.bar.radius, 0.0, Bar::RADIUS_MAX, 22.0);
        self.bar.icon_size = if self.bar.icon_size.is_finite() { self.bar.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
    }
    /// The looks of the bar as WowIsland 0.2 kept them (`bar_prefs` in its `config.json`). Happens once.
    pub fn adopt(&mut self, old: &serde_json::Value) {
        self.look.adopted = true;
        self.look.tint = Look::default().tint;
        let p = &old["bar_prefs"];
        if !p.is_object() {
            if self.look.accent.is_empty() {
                self.look.accent = Look::default().accent;
            }
            return;
        }
        let share = |k: &str, usual: f32| p[k].as_f64().map_or(usual, |v| v as f32 / 100.0);
        let size = |k: &str, usual: f32| p[k].as_f64().map_or(usual, |v| v as f32);
        let yes = |k: &str, usual: bool| p[k].as_bool().unwrap_or(usual);
        let b = &mut self.bar;
        b.shape = match p["shape"].as_str() {
            Some("full") => Shape::Full,
            Some("float") => Shape::Float,
            _ => Shape::Pill,
        };
        b.material = match p["style"].as_str() {
            Some("clear") => Material::Clear,
            Some("frost") => Material::Frost,
            Some("dark") => Material::Dark,
            Some("light") => Material::Light,
            _ => Material::Liquid,
        };
        (b.tint, b.refraction, b.rim) = (share("tint", b.tint), share("refraction", b.refraction), share("rim", b.rim));
        (b.blur, b.radius) = (size("blur", b.blur), size("radius", b.radius));
        (b.shadow, b.caps) = (yes("shadow", b.shadow), yes("caps", b.caps));
        // An icon at 100 % was two thirds as high as the capsules.
        b.icon_size = share("icon", 1.0) * 27.7;
        b.indicator = match p["indicator"].as_str() {
            Some("dot") => Indicator::Dot,
            Some("none") => Indicator::Hidden,
            _ => Indicator::Pill,
        };
        b.logo = match p["logo"].as_str() {
            Some("white") => StartLogo::White,
            Some("blue") => StartLogo::Blue,
            Some("accent") => StartLogo::Accent,
            Some("color" | "colour") => StartLogo::Colour,
            _ => StartLogo::Blood,
        };
        self.look.accent = p["accent"].as_str().filter(|a| Color::parse(a).is_some()).map_or(Look::default().accent, Into::into);
        self.repair();
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
        }
        Config::parse(&t)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        assert!(!Config::parse("[bar]\nall_screens = false").bar.floating_panels);
        c.bar.floating_panels = true;
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }

    #[test]
    fn tray_pins_keep_their_order_and_their_place_on_the_bar() {
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]");
        assert!(c.bar.tray_pins.is_empty() && !c.bar.order.contains(&Island::Tray));
        c.bar.toggle_tray_pin("app:chat:1");
        c.bar.toggle_tray_pin("guid:2222");
        assert_eq!(c.bar.tray_pins, ["app:chat:1", "guid:2222"]);
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Tray, Island::Status]));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.tray_pins, ["guid:2222"]);
        c.bar.order.rotate_left(1);
        c.bar.toggle_tray_pin("guid:2222");
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.order.last(), Some(&Island::Tray));
        assert_eq!(c.bar.order.iter().filter(|i| **i == Island::Tray).count(), 1);
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.9, "Ola", Size::Normal));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn the_looks_of_the_version_before_are_taken_over() {
        let mut c = Config::parse("[look]\ntint = 0.3\naccent = \"\"\n");
        assert!(!c.look.adopted);
        c.adopt(&serde_json::json!({ "bar_prefs": {
            "style": "frost", "shape": "float", "radius": 15, "accent": "#ff453a", "icon": 105, "tint": 20, "blur": 8, "refraction": 40, "rim": 0,
            "shadow": false, "caps": true, "indicator": "none", "logo": "white",
        }}));
        let b = &c.bar;
        assert_eq!((b.shape, b.material, b.radius, b.blur, b.rim, b.shadow, b.caps), (Shape::Float, Material::Frost, 15.0, 8.0, 0.0, false, true));
        assert_eq!((b.tint, b.refraction, b.icon_size, b.indicator, b.logo), (0.2, 0.4, 29.0, Indicator::Hidden, StartLogo::White));
        assert_eq!((c.look.accent.as_str(), c.look.tint, c.look.adopted), ("#ff453a", 0.9, true));
        // Without an older version, or with a file that says nothing, the usual looks stay.
        let mut fresh = Config::default();
        fresh.adopt(&serde_json::Value::Null);
        assert_eq!((fresh.bar, fresh.look.accent.as_str()), (Bar::default(), "#ff375f"));
        let mut odd = Config::default();
        odd.adopt(&serde_json::json!({ "bar_prefs": { "radius": 9000, "blur": "much", "accent": "red" } }));
        assert_eq!((odd.bar.radius, odd.bar.blur, odd.look.accent.as_str()), (Bar::RADIUS_MAX, 3.0, "#ff375f"));
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (1.0, "", 2));
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
    }
    #[test]
    fn top_island_and_new_islands_parse() {
        let c = Config::parse("[general]\nlanguage = \"fr\"\n[bar]\norder = [\"mullvad\", \"phone\", \"status\", \"pill\", \"apps\", \"trash\", \"desktop\"]\nsync_windows_pins = false\n[top_island]\nlyrics_compact = true\ngame_hover_lock = true\n");
        assert_eq!(c.general.language, Lang::Fr);
        assert!(!c.bar.sync_windows_pins);
        assert!(c.top_island.lyrics_compact);
        assert!(c.top_island.enabled);
        assert!(c.bar.order.contains(&Island::Mullvad));
        assert!(c.bar.order.contains(&Island::Trash));
    }
}

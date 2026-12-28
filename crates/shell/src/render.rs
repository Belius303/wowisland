//! Draws any view into a file, without touching the screen: `smooth --render home out.png`.
//! Used to look at the interface while working on it, and for the pictures in the docs.
use crate::state::*;
use crate::ui::*;
use crate::{layout, liquid, skin, views};
use smooth_compose::{Bitmap, Gfx, Painter, Skin};
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{rgb, Color, Palette};
use smooth_core::config::{Agents, Config, Island, Material};
use smooth_core::date::Date;
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Sky, Town, Weather};
use smooth_core::i18n::tr;
use smooth_core::ics::Event;
use smooth_core::release::{Note, Release, Version};
use smooth_core::removal::{Entry, Remove};
use smooth_core::stash::{Picture, Sort, StashKind};
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::{Plan, Window};
use smooth_core::{rect, Rect};
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;

/// What the people of the demonstration say, in the language of the picture.
fn or(en: &'static str, fr: &'static str) -> &'static str {
    if smooth_core::i18n::lang() == smooth_core::i18n::LangCode::Fr { fr } else { en }
}

/// `what out.png [light] [pl] [scale=1.5] [wall=picture.jpg] [accent=#rrggbb] [cfg=config.toml]`; with an accent the
/// picture is used as it is, so that several views can be put back into one scene.
pub fn run(args: &[String]) -> Result<()> {
    unsafe {
        RoInitialize(RO_INIT_SINGLETHREADED)?;
        let _queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?;
        let has = |f: &str| args.iter().any(|a| a == f);
        let val = |f: &str| args.iter().find_map(|a| a.strip_prefix(f)?.strip_prefix('='));
        smooth_core::i18n::set_lang(if has("fr") {
            smooth_core::i18n::LangCode::Fr
        } else if has("pl") {
            smooth_core::i18n::LangCode::Pl
        } else {
            smooth_core::i18n::LangCode::En
        });
        let gfx = Gfx::new()?;
        let scale: f32 = val("scale").and_then(|s| s.parse().ok()).unwrap_or(1.0);
        let mut st = demo(!has("light"), val("wall"), val("accent").and_then(Color::parse));
        if let Some(f) = val("cfg") {
            // The looks of that configuration, with what is shown here.
            let c = Config::load(std::path::Path::new(f));
            (st.cfg.look, st.cfg.bar) = (c.look, smooth_core::config::Bar { order: if c.bar.order.len() > 3 { c.bar.order } else { st.cfg.bar.order.clone() }, ..c.bar });
            st.ink = Color::parse(&st.cfg.look.accent).unwrap_or(st.accent);
            st.pal = Palette::new(!has("light"), st.ink, st.cfg.look.tint);
        }
        let name = args.first().map_or("bar", |s| s.as_str());
        if name == "layers" {
            let dir = std::path::PathBuf::from(args.get(1).map_or(".", |s| s.as_str()));
            let names: Vec<_> = args[2.min(args.len())..].iter().filter(|a| *a != "light" && *a != "pl" && *a != "fr" && !a.contains('=')).collect();
            // Sharp enough to be seen from up close.
            crate::icons::SIZE.store(256, std::sync::atomic::Ordering::Relaxed);
            let picture = |f: &str| val(f).and_then(|p| os::image::load(p, 512).ok()).map(|p| Bitmap::new(p.w, p.h, p.bgra));
            let mut icons = std::collections::HashMap::from([("Notes".to_string(), picture("icon"))]);
            icons.insert(format!("{}{}", crate::icons::FACE, val("face").unwrap_or("")), picture("face"));
            let staged = || {
                let mut st = demo(!has("light"), None, val("accent").and_then(Color::parse));
                st.notes[0].face = val("face").map(|f| smooth_core::toast::Face { path: f.into(), round: true });
                if let Some(p) = val("cover").and_then(|p| os::image::load(p, 640).ok()) {
                    let tint = smooth_core::color::accent(&p.rgba());
                    if let Some(l) = st.lead_mut() {
                        l.cover = Some((Arc::new(p.clone()), Bitmap::new(p.w, p.h, p.bgra), tint));
                    }
                }
                st
            };
            return layers(&gfx, staged, icons, &dir, &names, scale);
        }
        let Some(list) = pick(&mut st, name) else {
            eprintln!("unknown view: {name}");
            std::process::exit(2);
        };
        let out = args.get(1).cloned().unwrap_or("out.png".into());
        // The first pass finds out which pictures are needed.
        for _ in 0..2 {
            let (w, h, px) = paint(&gfx, &st, &list, scale)?;
            let wanted: Vec<String> = st.wanted.borrow_mut().drain().collect();
            for k in wanted {
                let i = crate::icons::load(&k).map(|p| Bitmap::new(p.w, p.h, p.bgra));
                st.icons.borrow_mut().insert(k, i);
            }
            os::image::save_png(std::path::Path::new(&out), &Pixels { w, h, bgra: px })?;
        }
        Ok(())
    }
}

/// Nothing going on in the Dynamic Island.
fn quiet(st: &mut State) {
    (st.media, st.timer) = (Default::default(), None);
    st.wow = WowState { mails: std::mem::take(&mut st.wow.mails), ..Default::default() };
}

fn pick(st: &mut State, name: &str) -> Option<Vec<What>> {
    let page = |s: &str| Page::ALL.into_iter().find(|p| format!("{p:?}").to_lowercase() == s);
    let island = |s: &str| Island::ALL.iter().copied().find(|i| format!("{i:?}").to_lowercase() == s);
    Some(vec![match name {
        "bar" => return Some(vec![]),
        "home" => What::Home,
        "month" => {
            st.month = true;
            st.tab = Tab::Todo;
            What::Home
        }
        "notes" => {
            st.tab = Tab::Notes;
            What::Home
        }
        "start" => What::Start,
        "search" => {
            st.drafts.insert(Field::Search, TextBox::new("no"));
            st.field = Some(Field::Search);
            st.results = crate::search::results(st, "no");
            What::Start
        }
        "code" => What::Code,
        "update" | "updating" | "updated" | "stuck" => {
            st.update = new_version(name != "updated");
            match name {
                "updating" => st.update.stage = Stage::Fetching(0.46),
                "stuck" => st.update.stage = Stage::Failed(tr("What arrived is not what was published").into()),
                _ => {}
            }
            What::Update
        }
        "clips" | "clips-pictures" | "clips-search" | "clips-empty" | "shot" | "pill-shot" => {
            copy(st);
            if name.ends_with("pictures") {
                st.sort = Sort::Pictures;
            }
            if name.ends_with("search") {
                st.drafts.insert(Field::Clips, TextBox::new("the"));
            }
            if name.ends_with("empty") {
                st.stash = Default::default();
            }
            st.field = Some(Field::Clips);
            st.clips = st.stash.find(st.draft(Field::Clips), st.sort);
            st.selected = st.newest();
            match name {
                "shot" => What::Shot,
                "pill-shot" => {
                    (st.media, st.code) = (Default::default(), None);
                    What::Island(Island::Pill)
                }
                _ => What::Clips,
            }
        }
        "about" => {
            st.update = new_version(true);
            What::Settings(Page::About)
        }
        "newer" => {
            st.update = new_version(true);
            What::Home
        }
        "switcher" => What::Switcher,
        "windows" => What::Windows("Notes".into()),
        "media-preview" | "media-paused" => {
            let id = "MSEdge";
            st.players.push(os::media::Player { key: 1, app: id.into(), playing: name == "media-preview", can_play_pause: true, can_prev: true, can_next: true });
            st.owner.insert(401, id.into());
            st.wins.push(os::wins::Win { hwnd: 401, title: "Northern Lights – The Quiet Hours".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: true, monitor: 1 });
            What::Windows(id.into())
        }
        "carried" => What::Carried(61),
        "quick" => What::Quick(Quick::Main),
        "mullvad" => What::Quick(Quick::Mullvad),
        "calendar" => What::Calendar,
        "top-island" => {
            st.wow.top_expanded = false;
            st.wow.secret = None;
            What::TopIsland
        }
        "top-compact-music" => {
            st.wow.top_expanded = false;
            st.wow.secret = None;
            st.cfg.top_island.lyrics_compact = true;
            st.wow.compact_pin = Some(CompactActivity::Media);
            What::TopIsland
        }
        "top-both" | "top-both-swapped" | "top-bubble" | "top-bubble-song" | "top-live" | "top-video" | "top-music-both" | "top-music-live" | "top-music-video" | "top-home-both" | "home-both" | "home-live" | "bar-live" | "bar-video" => {
            let (cover, now) = (st.media.all[0].track.cover.clone().unwrap(), Instant::now());
            let face = |hue: [u8; 3]| {
                let px = (0..128u32 * 128).flat_map(|i| {
                    let (x, y) = ((i % 128) as f32 - 64.0, (i / 128) as f32 - 64.0);
                    let on = x.hypot(y + 14.0) < 24.0 || x.hypot((y - 62.0) * 0.9) < 44.0;
                    if on { [245, 240, 235, 255] } else { [hue[0], hue[1], hue[2], 255] }
                });
                Some(Arc::new(Pixels { w: 128, h: 128, bgra: px.collect() }))
            };
            let web = "F0DC299D809B9700";
            let song = st.media.all[0].track.clone();
            let song = os::media::Track { app: "spotifast.exe".into(), cover: Some(cover), ..song };
            let live = os::media::Track { key: 2, app: web.into(), title: or("FINISHING THE GAME 😊 | !schedule #265", "ON FINIT LE JEU 😊 | !planning #265").into(), artist: "MayaPlays".into(), album: String::new(), cover: face([190, 90, 60]), duration: 0.0, endless: true, can_next: false, can_prev: false, can_seek: false, current: false, at: now, ..song.clone() };
            let video = os::media::Track { key: 3, app: web.into(), title: or("I built a cabin in 24 hours", "J'ai construit une cabane en 24 heures").into(), artist: "Leo Bricole".into(), album: String::new(), cover: face([60, 90, 200]), duration: 1480.0, position: 402.0, can_next: true, can_prev: false, can_seek: true, current: false, at: now, ..song.clone() };
            st.media.hear(match name {
                "top-live" | "top-music-live" | "home-live" | "bar-live" => vec![live],
                "top-video" | "top-music-video" | "bar-video" => vec![video, os::media::Track { playing: false, ..song }],
                "top-music-both" | "home-both" => vec![live, song, os::media::Track { playing: false, app: "chrome.exe".into(), ..video }],
                _ => vec![live, song],
            });
            st.media.look(["MayaPlays - Twitch — Zen Browser", or("I built a cabin in 24 hours - YouTube", "J'ai construit une cabane en 24 heures - YouTube")].into_iter());
            st.arrange();
            (st.wow.secret, st.wow.lol, st.wow.games, st.wow.discord) = (None, None, Default::default(), Default::default());
            (st.wow.grab_jobs, st.wow.downloads) = (vec![], vec![]);
            st.wow.compact_pin = Some(if name == "top-both-swapped" || name == "top-bubble-song" { CompactActivity::Media2 } else { CompactActivity::Media });
            st.wow.top_expanded = name.starts_with("top-music") || name.starts_with("top-home");
            st.wow.top_tab = if name.starts_with("top-home") { TopTab::Home } else { TopTab::Music };
            match name {
                "top-bubble" | "top-bubble-song" => What::TopBubble,
                "home-both" | "home-live" => What::Home,
                "bar-live" | "bar-video" => {
                    (st.toast, st.code, st.timer, st.shot) = (None, None, None, None);
                    What::Island(Island::Pill)
                }
                _ => What::TopIsland,
            }
        }
        "top-compact-discord" => {
            st.wow.top_expanded = false;
            st.wow.secret = None;
            st.wow.compact_pin = Some(CompactActivity::Discord);
            What::TopIsland
        }
        "top-idle" | "top-idle-notes" => {
            quiet(st);
            if name == "top-idle" {
                st.notes.clear();
                st.wow.mails.clear();
            }
            What::TopIsland
        }
        "top-timer" | "top-phone" | "top-game" | "top-lol-compact" | "top-download" => {
            let (lol, running, jobs) = (st.wow.lol.take(), st.wow.games.running.take(), std::mem::take(&mut st.wow.grab_jobs));
            quiet(st);
            match name {
                "top-timer" => st.timer = Some(Timer { total: 1500, ends: Instant::now() + Duration::from_secs(1104), paused: None, focus: true }),
                "top-phone" => st.wow.iphone = wowisland_wow::iphone::PhoneState { connected: true, name: or("Leo's iPhone", "iPhone de Leo").into(), battery: Some(64), via: "bluetooth".into(), ..Default::default() },
                "top-lol-compact" => st.wow.lol = lol,
                "top-download" => st.wow.grab_jobs = jobs,
                _ => {
                    let since = (os::util::now() - 4300) * 1000;
                    st.wow.games.running = running.or(Some(wowisland_wow::games::Game { key: "g".into(), name: "Hades II".into(), icon: None, cover: None, since, last: since }));
                }
            }
            What::TopIsland
        }
        "top-otp" | "top-otp-copied" | "top-link" => {
            if let Some((s, _)) = &mut st.wow.secret {
                s.copied = name == "top-otp-copied";
                if name == "top-link" {
                    (s.code, s.link) = (None, Some("https://example.com/verify".into()));
                }
            }
            What::TopIsland
        }
        "top-grab-offer" | "top-notif" | "top-notif-ios" | "top-notif-long" | "top-notif-one" | "top-mail" | "top-charge" | "top-charge-low" | "top-presence" | "top-done" | "top-toast" | "top-error" => {
            st.wow.secret = None;
            let ios = |app: &str, id: &str, title: &str, body: &str| TopTransientKind::Notif {
                note: os::notify::Note {
                    id: 900,
                    app: app.into(),
                    aumid: format!("Microsoft.YourPhone_8wekyb3d8bbwe!YourPhoneNotifications_{id}"),
                    title: title.into(),
                    body: body.into(),
                    at: os::util::now(),
                    face: None,
                    link: None,
                },
                phone: true,
            };
            let kind = match name {
                "top-grab-offer" => TopTransientKind::GrabOffer { url: "https://www.youtube.com/watch?v=demo".into(), host: "youtube.com".into(), music: false },
                "top-notif" => TopTransientKind::Notif { note: st.notes[0].clone(), phone: false },
                "top-notif-ios" => ios("WhatsApp", "net.whatsapp.WhatsApp", "Maya", or("Meet you outside the cinema at 8?", "On se retrouve devant le ciné à 20 h ?")),
                "top-notif-long" => ios("Instagram", "com.burbn.instagram", "leo.photos", or("Replied to your story: where is this place, the light is unreal, we have to go back there together this summer", "A répondu à ta story : c'est où cet endroit, la lumière est folle, il faut absolument qu'on y retourne ensemble cet été")),
                "top-notif-one" => ios("Discord", "com.hammerandchisel.discord", "Discord", or("Maya started a call in Dev", "Maya a commencé un appel dans Dev")),
                "top-mail" => TopTransientKind::Mail { account: "ada@gmail.com".into(), from: "Mullvad".into(), subject: or("Monthly invoice", "Facture mensuelle").into(), snippet: or("Thank you for renewing.", "Merci pour votre renouvellement.").into() },
                "top-charge" => TopTransientKind::Charge { name: or("Leo's iPhone", "iPhone de Leo").into(), battery: Some(82), charging: true, full: false },
                "top-charge-low" => TopTransientKind::Charge { name: or("Leo's iPhone", "iPhone de Leo").into(), battery: Some(12), charging: false, full: false },
                "top-presence" => TopTransientKind::DiscordPresence { name: "Maya".into(), avatar: String::new(), joined: true },
                "top-done" => TopTransientKind::Done { title: "Northern Lights 4K.mp4".into(), sub: "1080p · 184 MB".into(), path: r"C:\Windows\notepad.exe".into(), thumb: String::new(), music: false },
                "top-toast" => TopTransientKind::Toast { title: tr("Copied").into(), body: String::new(), glyph: crate::ui::g::CHECK, bad: false },
                _ => TopTransientKind::Toast { title: tr("The download failed").into(), body: "Video unavailable in your country".into(), glyph: crate::ui::g::DOWNLOAD, bad: true },
            };
            st.wow.top_expanded = false;
            st.wow.transients.clear();
            st.wow.tell(kind, Duration::from_secs(60));
            st.wow.go_on(Instant::now(), false);
            What::TopIsland
        }
        "top-grab-probe" => {
            st.wow.top_expanded = true;
            st.wow.secret = None;
            st.wow.top_tab = TopTab::Tools;
            st.wow.grab.url = "https://www.youtube.com/watch?v=demo&list=RDdemo".into();
            st.wow.grab.kind = "video".into();
            st.wow.grab.fmt = 1080;
            st.wow.grab.mix_n = 25;
            st.wow.grab.info = Some(serde_json::json!({
                "title": "Synthwave Radio - Beats to Code To",
                "author": "Lofi Studio",
                "duration": 248.0,
                "is_gif": false,
                "mix": { "id": "RDdemo" },
                "list": null,
                "playlist": null,
                "thumb": null
            }));
            What::TopIsland
        }
        "top-home" | "top-music" | "top-mixer" | "top-alerts" | "top-alerts-empty" | "top-tools" | "top-discord" | "top-discord-off" | "top-claude" | "top-lol" | "top-games" | "top-devices" => {
            st.wow.top_expanded = true;
            st.wow.secret = None;
            st.wow.top_tab = match name {
                "top-home" => TopTab::Home,
                "top-music" | "top-mixer" => TopTab::Music,
                "top-alerts" | "top-alerts-empty" => TopTab::Alerts,
                "top-tools" => TopTab::Tools,
                "top-discord" | "top-discord-off" => TopTab::Discord,
                "top-claude" => TopTab::Claude,
                "top-lol" | "top-games" => TopTab::Games,
                _ => TopTab::Devices,
            };
            st.wow.music_mixer_open = name == "top-mixer";
            match name {
                "top-alerts-empty" => {
                    st.notes.clear();
                    st.wow.mails.clear();
                }
                "top-discord-off" => st.wow.discord = Default::default(),
                "top-games" => {
                    st.wow.lol = None;
                    let at = (os::util::now() - 90000) * 1000;
                    st.wow.games = wowisland_wow::games::GameState { running: None, last: Some(wowisland_wow::games::Game { key: "g".into(), name: "Hades II".into(), icon: None, cover: None, since: at, last: at }) };
                }
                "top-alerts" | "top-home" => {
                    let now = os::util::now();
                    let ios = |id, app: &str, bundle: &str, title: &str, body: &str, ago| os::notify::Note {
                        id,
                        app: app.into(),
                        aumid: format!("Microsoft.YourPhone_8wekyb3d8bbwe!YourPhoneNotifications_{bundle}"),
                        title: title.into(),
                        body: body.into(),
                        at: now - ago,
                        face: None,
                        link: None,
                    };
                    st.notes.insert(0, ios(901, "WhatsApp", "net.whatsapp.WhatsApp", "Maya", or("Meet you outside the cinema at 8?", "On se retrouve devant le ciné à 20 h ?"), 20));
                    st.notes.insert(1, ios(902, "WhatsApp", "net.whatsapp.WhatsApp", "Leo", or("Got the seats, row F, sending them as soon as I am home", "J'ai les places, rangée F, je te les envoie dès que je suis rentré à la maison"), 400));
                    st.notes.insert(2, ios(903, "Instagram", "com.burbn.instagram", "leo.photos", or("Liked your photo", "A aimé ta photo"), 900));
                }
                _ => {}
            }
            What::TopIsland
        }
        "tray-quick" | "tray-pins" | "tray-bar" => {
            for (id, label) in [
                ("Microsoft.Windows.Explorer", "Explorer"),
                (r"C:\Windows\System32\notepad.exe", "Notepad"),
                (r"C:\Windows\System32\Taskmgr.exe", "Task Manager"),
                ("MSEdge", "Microsoft Edge"),
                (r"C:\Windows\System32\SnippingTool.exe", "Snipping Tool"),
                (r"C:\Windows\System32\mstsc.exe", "Remote Desktop"),
            ] {
                let Some(p) = crate::icons::load(id) else { continue };
                let i = st.tray.len();
                st.icons.borrow_mut().insert(format!("tray:{i}"), Some(Bitmap::new(p.w, p.h, p.bgra.clone())));
                let mut icon = os::tray::Icon::default();
                icon.tip = label.into();
                icon.pin_key = id.into();
                icon.image = Some(Arc::new(p));
                st.tray.push(icon);
                if matches!(i, 0 | 2 | 3) {
                    st.cfg.bar.toggle_tray_pin(id);
                }
            }
            match name {
                "tray-bar" => {
                    st.cfg.bar.order.retain(|i| !matches!(i, Island::Wallpaper | Island::Github | Island::Ai));
                    st.tasks.retain(|t| matches!(t.id.as_str(), "Microsoft.Windows.Explorer" | "MSEdge" | "Notes"));
                    st.code = None;
                    return Some(vec![]);
                }
                "tray-quick" => What::Quick(Quick::Main),
                _ => What::Quick(Quick::Tray),
            }
        }
        "wifi" => What::Quick(Quick::Wifi),
        "bluetooth" => What::Quick(Quick::Bluetooth),
        "mixer" | "mixer-empty" => {
            st.mixer = true;
            if name == "mixer-empty" {
                st.sound.sessions.clear();
            }
            What::Quick(Quick::Main)
        }
        "sound" => What::Quick(Quick::Sound),
        "power" => What::Quick(Quick::Power),
        "weather" => What::Weather,
        "menu" => What::Menu(Menu::App("Notes".into())),
        "menu-start" => What::Menu(Menu::StartApp("Notes".into())),
        "menu-uninstall" => What::Menu(Menu::Uninstall("Notes".into())),
        "tip" => What::Tip("Visual Studio Code".into()),
        "welcome0" => What::Welcome(0),
        "welcome1" => What::Welcome(1),
        "welcome2" => What::Welcome(2),
        "find" => {
            st.drafts.insert(Field::Find, TextBox::new("ic"));
            st.field = Some(Field::Find);
            What::Settings(Page::General)
        }
        "lapsed" | "top-lapsed" | "widget-lapsed" => {
            st.accounts.clear();
            st.wow.claude_messages.clear();
            st.wow.claude_accounts = serde_json::json!([{ "id": "main", "label": "Ada", "usage": null }, { "id": "compte2", "label": "Pro Work", "usage": null }]);
            (st.wow.top_expanded, st.wow.secret, st.wow.top_tab) = (true, None, TopTab::Claude);
            match name {
                "lapsed" => What::Settings(Page::Ai),
                "top-lapsed" => What::TopIsland,
                _ => What::Widget(Island::Ai),
            }
        }
        "guide" => {
            st.unfolded.insert(smooth_core::i18n::tr("How to connect Gmail (IMAP IDLE)").into());
            st.notes_denied = true;
            What::Settings(Page::Accounts)
        }
        _ => match name.split_once('-') {
            Some(("settings", p)) => What::Settings(page(p)?),
            Some(("widget", i)) => What::Widget(island(i)?),
            Some(("pill", mode)) => {
                if mode != "music" {
                    st.media = Default::default();
                }
                let soon = Instant::now() + Duration::from_secs(60);
                match mode {
                    "toast" => st.toast = st.notes.first().map(|n| Toast { note: n.clone(), until: soon, to: To::Sender }),
                    "agent" => st.agents = Some(vec![agent("Dark theme for the settings", Phase::Question)]),
                    "agents" => st.agents = Some(vec![agent("Dark theme for the settings", Phase::Working), agent("Release notes", Phase::Working)]),
                    "code" => {}
                    "volume" => st.volume_until = Some(soon),
                    "timer" => st.timer = Some(Timer { total: 1500, ends: Instant::now() + Duration::from_secs(1112), paused: None, focus: true }),
                    _ => {}
                }
                st.cfg.alerts.agents = Agents::All;
                if mode != "code" {
                    st.code = None;
                }
                if mode == "next" {
                    st.events[0].start = st.now + 720;
                }
                What::Island(Island::Pill)
            }
            _ => return None,
        },
    }])
}

/// Somebody has been copying for a while; the pictures are the ones Windows comes with.
fn copy(st: &mut State) {
    let utc = os::util::now();
    let mut put = |k, ago, p| {
        st.stash.push(k, utc - ago, p);
    };
    let mut at = 86400 * 3;
    for (i, name) in [
        "Screen\\img105",
        "Wallpaper\\ThemeB\\img25",
        "Wallpaper\\ThemeC\\img30",
        "Screen\\img104",
        "Wallpaper\\ThemeD\\img33",
        "Wallpaper\\ThemeA\\img21",
        "Wallpaper\\Windows\\img19",
        "Screen\\img101",
    ]
    .into_iter()
    .enumerate()
    {
        let path = format!("C:\\Windows\\Web\\{name}.jpg");
        if let Ok(Pixels { w, h, .. }) = os::image::load(&path, 4096) {
            let bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
            put(StashKind::Image(path), at, Some(Picture { w, h, bytes, shot: i % 2 == 1 }));
            at /= 3;
        }
    }
    put(StashKind::Text("#2f7cf6".into()), 400, None);
    put(
        StashKind::Text("The harbour office opens at eight. Bring the blue folder and both sets of keys, and ask for the tide table at the desk.\n\nThe boat leaves from the second pier.".into()),
        200,
        None,
    );
    put(StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), r"C:\Windows\win.ini".into()]), 120, None);
    put(StashKind::Text("https://www.rust-lang.org/learn".into()), 50, None);
    if let Some(i) = st.stash.items.iter().find(|i| i.shot()) {
        st.shot = Some(Shot { id: i.id, until: Instant::now() + Duration::from_secs(60), away: false });
    }
}

/// The parts of views, each in a file of its own and without the glass, for putting them together elsewhere.
/// `layers.json` says where everything goes. A view can have a value: `pill-volume:0.4`, `search:timer 10`.
fn layers(gfx: &Rc<Gfx>, demo: impl Fn() -> State, mut icons: std::collections::HashMap<String, Option<Rc<Bitmap>>>, dir: &std::path::Path, names: &[&String], scale: f32) -> Result<()> {
    let _ = std::fs::create_dir_all(dir);
    let sh = &gfx.shared;
    let four = |r: Rect| serde_json::json!([r.x, r.y, r.w, r.h]);
    let hex = |c: Color| serde_json::json!([c.r, c.g, c.b, c.a]);
    let mut all = serde_json::Map::new();
    for (n, full) in names.iter().enumerate() {
        let (name, value) = full.split_once(':').unwrap_or((full, ""));
        let mut st = demo();
        let Some(list) = pick(&mut st, name) else {
            eprintln!("unknown view: {name}");
            continue;
        };
        let number = value.parse::<f32>().ok();
        match (name, number) {
            ("pill-volume", Some(v)) => st.sound.volume = v,
            ("pill-timer", Some(v)) => st.timer = Some(Timer { total: 600, ends: Instant::now(), paused: None, focus: false }).map(|t| Timer { ends: t.ends + Duration::from_secs_f32(v), ..t }),
            ("switcher", Some(v)) => {
                st.selected = v as usize;
                st.switch.truncate(6);
            }
            ("search", _) if !value.is_empty() => {
                st.drafts.insert(Field::Search, TextBox::new(value));
                st.results = crate::search::results(&st, value);
                st.selected = 0;
            }
            _ => {}
        }
        let mut ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let whole = list.is_empty();
        let parts: Vec<(What, Rect)> = if whole {
            layout::islands(&st, sh, &mut ctx, None).into_iter().map(|(i, r)| (What::Island(i), r)).collect()
        } else {
            let s = views::size(&st, sh, ctx, &list[0]);
            vec![(list[0].clone(), rect(0.0, 0.0, s.0, s.1))]
        };
        for (what, r) in parts {
            let key = match &what {
                What::Island(i) if whole => format!("{full}/{}", format!("{i:?}").to_lowercase()),
                _ => full.to_string(),
            };
            let file = |k: &str| format!("{n}{}{k}.png", if whole { key.rsplit('/').next().unwrap_or("") } else { "" });
            let mut out = Out::default();
            // Twice: the first time finds out which pictures are needed.
            for _ in 0..2 {
                st.icons.borrow_mut().extend(icons.clone());
                let (w, h) = ((r.w * scale).ceil() as u32, (r.h * scale).ceil() as u32);
                let bgra = gfx.offscreen(w, h, scale, |p| {
                    p.inner(rect(0.0, 0.0, r.w, r.h), |p| {
                        let mut ui = Ui::new(p, &st, ctx, skin::palette(&st, &what));
                        views::draw(&mut ui, &what);
                        out = ui.out;
                    });
                    if let Some((a, h)) = out.body {
                        p.clip(a);
                        p.inner(rect(a.x, a.y, a.w, h), |p| views::body(&mut Ui::new(p, &st, ctx, skin::palette(&st, &what)), &what));
                        p.unclip();
                    }
                })?;
                os::image::save_png(&dir.join(file("")), &Pixels { w, h, bgra })?;
                for k in st.wanted.borrow_mut().drain() {
                    icons.entry(k.clone()).or_insert_with(|| crate::icons::load(&k).map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                }
            }
            let mut sprites = vec![];
            for (i, s) in out.sprites.iter().enumerate() {
                let (w, h) = ((s.r.w * scale * 1.5).ceil() as u32, (s.r.h * scale * 1.5).ceil() as u32);
                let bgra = gfx.offscreen(w, h, scale * 1.5, |p| draw_sprite(p, &skin::palette(&st, &what), &s.draw, p.area()))?;
                let name = file(&format!("-{i}"));
                os::image::save_png(&dir.join(&name), &Pixels { w, h, bgra })?;
                sprites.push(serde_json::json!({ "key": s.key, "at": four(s.r), "file": name }));
            }
            let view = serde_json::json!({
                "file": file(""), "at": four(r), "radius": views::radius(&st, &what, r.h), "sprites": sprites,
                "ring": out.ring.map(|(r, q)| serde_json::json!([r.x, r.y, r.w, r.h, q])),
                "wave": out.wave.map(|(r, c)| serde_json::json!({ "at": four(r), "colour": hex(c) })),
                "caret": out.caret.map(four),
                "windows": out.thumbs.iter().map(|(h, r)| serde_json::json!({ "id": h, "at": four(*r) })).collect::<Vec<_>>(),
                "spots": out.spots.iter().map(|s| serde_json::json!({ "name": s.label, "at": four(s.r) })).collect::<Vec<_>>(),
            });
            all.insert(key, view);
        }
        let p = &st.pal;
        all.insert("palette".into(), serde_json::json!({ "accent": hex(p.accent), "text": hex(p.text), "dim": hex(p.dim), "rim": hex(p.rim), "top": hex(p.tint.0), "bottom": hex(p.tint.1) }));
    }
    let _ = std::fs::write(dir.join("layers.json"), serde_json::Value::Object(all).to_string());
    Ok(())
}

fn new_version(newer: bool) -> Update {
    let own = Version::own();
    let item = |t: &str| Note::Item(t.into());
    let notes = vec![
        Note::Head("New".into()),
        item("WowIsland updates itself: the pill tells when there is a new version, one click brings it."),
        item("Windows can be moved to another screen by dragging their preview."),
        Note::Head("Better".into()),
        item("Alt+Tab lays windows out wider than tall."),
        item("Notifications show the picture of whoever wrote."),
    ];
    let version = if newer { Version(own.0, own.1 + 1, 0) } else { own };
    let release = Release { version, notes, url: String::new(), api: String::new(), size: 1, sum: String::new(), page: String::new() };
    Update { release: Some(release), stage: Stage::Rest, looked: Some(Date::new(2026, 5, 14).at(16 * 60)) }
}

fn agent(title: &str, phase: Phase) -> Agent {
    Agent { id: title.into(), title: title.into(), project: "Notes".into(), run: String::new(), phase }
}

fn glass(p: &mut Painter, k: &Skin, r: Rect, radius: f32) {
    for i in (1..=14).rev().filter(|_| k.shadow > 0.0) {
        let g = i as f32 * 1.6;
        p.fill(rect(r.x - g, r.y - g + 5.0, r.w + 2.0 * g, r.h + 2.0 * g), radius + g, Color::BLACK.alpha(0.018 * k.shadow));
    }
    p.fill_blend(r, radius, &k.tint);
    p.stroke_blend(r, radius, 1.0, &k.rim);
}

/// One view the way the compositor would show it.
pub fn view(p: &mut Painter, st: &State, ctx: Ctx, w: &What, r: Rect) -> Out {
    let mut out = Out::default();
    let pal = skin::palette(st, w);
    p.inner(r, |p| {
        let mut ui = Ui::new(p, st, ctx, pal);
        views::draw(&mut ui, w);
        out = ui.out;
        if let Some((r, q)) = out.ring {
            p.stroke(r, q, 2.0, pal.accent);
        }
        for s in &out.sprites {
            draw_sprite(p, &pal, &s.draw, s.r);
        }
        if let Some((r, c)) = out.wave {
            for i in 0..5 {
                let h = r.h * [0.45, 0.8, 1.0, 0.6, 0.3][i];
                p.fill(rect(r.x + i as f32 * r.w / 5.0 + 1.0, r.cy() - h / 2.0, r.w / 5.0 - 2.0, h), 1.7, c);
            }
        }
        if let Some((r, t, s)) = &out.marquee {
            p.text(t, *r, *s);
        }
        if let Some(r) = out.caret {
            p.fill(r, 0.8, pal.accent);
        }
        for (_, r) in &out.thumbs {
            p.fill_gradient(*r, 9.0, &[(0.0, rgb(0x2b3350)), (1.0, rgb(0x10131f))], false);
        }
        if let Some((r, h)) = out.body {
            p.clip(r);
            p.inner(rect(r.x, r.y, r.w, h), |p| {
                let mut ui = Ui::new(p, st, ctx, pal);
                views::body(&mut ui, w);
                let o = ui.out;
                if let Some((r, q)) = o.ring {
                    p.stroke(r, q, 2.0, pal.accent);
                }
                if let Some(c) = o.caret {
                    p.fill(c, 0.8, pal.accent);
                }
            });
            p.unclip();
        }
    });
    out
}
fn paint(gfx: &Rc<Gfx>, st: &State, list: &[What], scale: f32) -> Result<(u32, u32, Vec<u8>)> {
    let sh = &gfx.shared;
    let mut ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
    let (w, h) = match list.first() {
        None => (1920.0, 130.0),
        Some(x) => {
            let s = views::size(st, sh, ctx, x);
            (s.0 + 80.0, s.1 + 80.0)
        }
    };
    let (pw, ph) = ((w * scale) as u32, (h * scale) as u32);
    let px = gfx.offscreen(pw, ph, scale, |p| {
        match &st.wallpaper {
            Some(b) => p.image(b, p.area(), 0.0, 1.0),
            None => p.fill_gradient(p.area(), 0.0, &[(0.0, rgb(0x3a4a7a)), (1.0, rgb(0xb0688c))], true),
        }
        match list.first() {
            None => {
                let all = layout::islands(st, sh, &mut ctx, None);
                if let Some(r) = layout::slab(st, ctx, &all, false) {
                    let (r, q) = (r.offset(0.0, h - ctx.h), layout::radius(st).min(r.h / 2.0));
                    glass(p, &skin::glass(st), r, q);
                    if let Some(b) = st.wallpaper.as_ref().filter(|_| st.cfg.bar.material != Material::Clear) {
                        let strip = liquid::Strip::new(os::wallpaper::fill(&Pixels { w: b.w, h: b.h, bgra: b.bgra.clone() }, pw, ph), 0.0);
                        let g = liquid::bake(&strip, &skin::cut(st, crate::surface::px(r, scale), q * scale, scale, false));
                        p.image(&Bitmap::new(g.w, g.h, g.bgra), r, q, 1.0);
                        p.stroke_blend(r, q, 1.0, &skin::glass(st).rim);
                    }
                }
                for (i, r) in all {
                    let r = r.offset(0.0, h - ctx.h);
                    let what = What::Island(i);
                    glass(p, &skin::skin(st, &what), r, views::radius(st, &what, r.h));
                    view(p, st, ctx, &what, r);
                }
            }
            Some(x) => {
                let r = rect(40.0, 40.0, w - 80.0, h - 80.0);
                glass(p, &skin::skin(st, x), r, views::radius(st, x, r.h));
                view(p, st, ctx, x, r);
            }
        }
    })?;
    Ok((pw, ph, px))
}

/// A made-up day, so that every view has something to show.
fn demo(dark: bool, wall: Option<&str>, accent: Option<Color>) -> State {
    let mut cfg = Config::default();
    cfg.general.name = "Ada".into();
    cfg.bar.order = vec![Island::Wallpaper, Island::Github, Island::Cpu, Island::Memory, Island::Status, Island::Pill, Island::Apps, Island::Ai, Island::Disk];
    cfg.weather.town = Some(Town { name: "Kraków".into(), region: "Małopolskie, Polska".into(), lat: 50.0, lon: 20.0 });
    cfg.feeds.github = "ada".into();
    cfg.bar.hidden_apps = vec!["Hidden".into()];
    let mut st = State::new(cfg, os::util::SystemLook { dark, transparency: true, animations: true, h24: true, polish: false, french: false, accent: None });
    let day = Date::new(2026, 5, 14);
    (st.now, st.day) = (day.at(16 * 60 + 29), day);
    st.user = "Ada Nowak".into();
    let picture = match wall {
        Some(f) => os::image::load(f, if accent.is_some() { 4096 } else { 480 }).ok(),
        None => None,
    };
    if let (None, Some(a)) = (&picture, accent) {
        st.accent = a;
        st.cfg.bar.order.retain(|i| *i != Island::Wallpaper);
    }
    if let Some(mut p) = picture {
        match accent {
            Some(a) => {
                st.accent = a;
                st.cfg.bar.order.retain(|i| *i != Island::Wallpaper);
            }
            None => {
                st.accent = smooth_core::color::accent(&p.rgba()).unwrap_or(st.accent);
                p.blur(9);
            }
        }
        st.wallpaper = Some(Bitmap::new(p.w, p.h, p.bgra));
    }
    st.ink = Color::parse(&st.cfg.look.accent).unwrap_or(st.accent);
    st.pal = Palette::new(dark, st.ink, st.cfg.look.tint);
    let app = |id: &str, name: &str, t: &str| os::apps::App { id: id.into(), name: name.into(), target: t.into(), ..Default::default() };
    st.apps = vec![
        app("Microsoft.Windows.Explorer", "Explorer", ""),
        app("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Notepad", ""),
        app("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", "Calculator", ""),
        app("Microsoft.Paint_8wekyb3d8bbwe!App", "Paint", ""),
        app("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", "Terminal", ""),
        app("MSEdge", "Microsoft Edge", ""),
        app("Notes", "Notes", ""),
        app("windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel", "Settings", ""),
    ];
    let notes = &mut st.apps[6];
    (notes.target, notes.remove) = (r"C:\Program Files\Notes\notes.exe".into(), Remove::Entry(Entry { name: "Notes".into(), ..Default::default() }));
    let ids: Vec<String> = st.apps.iter().map(|a| a.id.clone()).collect();
    st.taskbar_pins = ids[..5].to_vec();
    st.tasks = ids
        .iter()
        .enumerate()
        .map(|(i, id)| Task { id: id.clone(), windows: if i % 2 == 0 { (0..1 + i as isize / 3).map(|k| (i * 10) as isize + k + 1).collect() } else { vec![] }, pinned: i < 5 })
        .collect();
    for t in &st.tasks {
        for w in &t.windows {
            st.owner.insert(*w, t.id.clone());
            let title = match w {
                1 => "Pictures",
                21 => "Calculator",
                41 => "cargo build",
                42 => "~/projects",
                61 => "Packing list",
                62 => "Recipes",
                _ => "Ideas for the garden",
            };
            st.wins.push(os::wins::Win { hwnd: *w, title: title.into(), aumid: t.id.clone(), exe: String::new(), pid: 1, minimized: w % 4 == 3, monitor: 1 });
        }
    }
    st.active = 21;
    st.attention.insert(61);
    st.switch = st.wins.iter().map(|w| w.hwnd).collect();
    st.selected = 1;
    let mut cover = vec![];
    for y in 0..96u32 {
        for x in 0..96u32 {
            let d = ((x as f32 - 60.0).hypot(y as f32 - 38.0) / 26.0).min(1.0);
            cover.extend_from_slice(&[(150.0 - 70.0 * d) as u8, (120.0 + 60.0 * (1.0 - d)) as u8, (240.0 - 60.0 * d - y as f32 * 0.6) as u8, 255]);
        }
    }
    let cover = Arc::new(Pixels { w: 96, h: 96, bgra: cover });
    let track = os::media::Track {
        key: 1,
        app: "MSEdge".into(),
        title: "Northern Lights".into(),
        artist: "The Quiet Hours".into(),
        album: "Aurora".into(),
        cover: Some(cover),
        playing: true,
        position: 83.0,
        duration: 214.0,
        at: Instant::now(),
        can_next: true,
        can_prev: true,
        can_seek: true,
        endless: false,
        video: false,
        current: true,
    };
    st.media.hear(vec![track]);
    st.arrange();
    let dev = |id: &str, name: &str, h| os::audio::Device { id: id.into(), name: name.into(), headphones: h };
    let ses = |exe: &str, volume, muted| os::audio::Session { exe: exe.into(), volume, muted, playing: true };
    st.sound = os::audio::Sound {
        volume: 0.62,
        muted: false,
        mic_muted: Some(false),
        device: "a".into(),
        devices: vec![dev("a", "Headphones", true), dev("b", "Desk speakers", false)],
        sessions: vec![ses(r"C:\Windows\explorer.exe", 0.8, false), ses(r"C:\Windows\notepad.exe", 0.4, true), ses("", 0.5, false)],
    };
    let wifi = |s: &str, signal, secure, known, connected| os::net::Wifi { ssid: s.into(), signal, secure, known, connected, profile: String::new() };
    let bt = |n: &str, connected, battery| os::net::Bluetooth { name: n.into(), connected, battery };
    st.net = os::net::Net {
        online: true,
        name: "Lighthouse".into(),
        wireless: true,
        bars: 3,
        wifi: Some(true),
        bluetooth: Some(true),
        networks: vec![wifi("Lighthouse", 90, true, true, true), wifi("Harbour Guest", 70, false, false, false), wifi("Library", 40, true, false, false)],
        blocked: false,
        failed: Some("Harbour Guest".into()),
        devices: vec![bt("Headphones", true, Some(80)), bt("Keyboard", false, None)],
    };
    st.wifi_ask = Some("Library".into());
    st.battery = Some(os::power::Battery { percent: 78, charging: false, plugged: false, saver: false, minutes: Some(312) });
    st.screens = vec![os::power::Screen { monitor: 1, level: 0.7 }];
    st.mode = Some(os::power::Mode::Balanced);
    st.plans = vec![os::power::Plan { id: 1, name: "Balanced".into(), active: true }, os::power::Plan { id: 2, name: "High performance".into(), active: false }];
    const GB: u64 = 1 << 30;
    let disk = |letter, label: &str, free, total, busy| os::stats::Disk { letter, label: label.into(), free: free * GB, total: total * GB, busy };
    st.stats = os::stats::Stats { cpu: 0.41, cpu_temp: Some(54.0), mem_used: 27 * GB, mem_total: 32 * GB, disks: vec![disk('C', "", 296, 953, 0.23), disk('D', "Games", 120, 1862, 0.04)], down: 1.4e6, up: 9.2e4 };
    st.cpu = (0..60).map(|i| 0.25 + 0.2 * (i as f32 * 0.35).sin().abs() + if i % 13 == 0 { 0.25 } else { 0.0 }).collect();
    st.traffic = (0..60).map(|i| (6e5 + 5e5 * (i as f32 * 0.3).sin(), 1e5 + 8e4 * (i as f32 * 0.5).cos())).collect();
    st.top = [("explorer", 0.12, 900), ("notepad", 0.06, 420), ("regedit", 0.02, 300), ("write", 0.01, 210), ("hh", 0.01, 120), ("splwow64", 0.0, 80)]
        .iter()
        .map(|p| os::stats::Process { exe: format!(r"C:\Windows\{}.exe", p.0), cpu: p.1, memory: p.2 << 20 })
        .collect();
    let utc = os::util::now();
    let note = |id, app: &str, aumid: &str, title: &str, body: &str, ago| os::notify::Note {
        id,
        app: app.into(),
        aumid: aumid.into(),
        title: title.into(),
        body: body.into(),
        at: utc - ago,
        face: None,
        link: None,
    };
    st.notes = vec![
        note(1, "Mail", "MSEdge", "Olek Kowal", "Are we still on for tomorrow? I can bring the prints.", 240),
        note(2, "Calendar", "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Design review", "Starts in 15 minutes in the small room", 3000),
    ];
    st.code = Some(Code { digits: "482913".into(), from: "Messages".into(), copied: false, until: Instant::now() + Duration::from_secs(60) });
    for (t, k) in [
        (500, StashKind::Text("https://www.rust-lang.org/learn".into())),
        (90, StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), "b".into()])),
        (40, StashKind::Text("Meet at the north entrance, 13:00".into())),
        (5, StashKind::Code { code: "482913".into(), from: "Messages".into() }),
    ] {
        st.stash.push(k, utc - t, None);
    }
    st.stash.items[1].pinned = true;
    st.todos = [("Send the invoice", false), ("Water the plants", false), ("Book train tickets", true)].iter().map(|t| Todo { text: t.0.into(), done: t.1, day }).collect();
    let ev = |t: &str, place: &str, d: i64, m: i64, len: i64| Event { title: t.into(), place: place.into(), start: day.add(d).at(m), end: day.add(d).at(m + len), all_day: false };
    st.events = vec![ev("Design review", "Small room", 0, 990, 45), ev("Dinner with Ola", "", 0, 1140, 90), ev("Dentist", "", 2, 600, 30), ev("Release day", "", 4, 540, 60)];
    st.own = vec![OwnEvent { title: "Call the bank".into(), start: day.at(17 * 60 + 30) }];
    st.weather = Some(Weather {
        temp: 17.0,
        feels: 15.4,
        wind: 14.0,
        humidity: 62.0,
        sky: Sky::Partly,
        day: true,
        hours: (0..24).map(|i| (((16 + i) % 24) as u8, 17.0 - i as f32 * 0.4, if i % 5 == 3 { Sky::Rain } else { Sky::Partly }, i as f32 * 7.0 % 60.0)).collect(),
        days: (0..7).map(|i| (day.add(i), 6.0 + i as f32, 15.0 + (i % 3) as f32 * 2.0, [Sky::Partly, Sky::Rain, Sky::Clear][i as usize % 3])).collect(),
    });
    let win = |label: &str, used, left, length| Window { label: label.into(), used, resets_at: utc + left, length };
    let plan = |id: &str, name: &str, maker: &str, windows, ago| Plan { id: id.into(), name: name.into(), maker: maker.into(), windows, seen: utc - ago, spare: 0 };
    st.accounts = vec![
        plan("wow-claude-main", "Perso (Max)", "Claude", vec![win("5 h", 42.0, 7200, 18000), win("7 j", 28.0, 4 * 86400, 7 * 86400)], 0),
        plan("wow-gemini-main", "Gemini Perso", "Gemini", vec![win("Pro", 18.0, 5400, 18000), win("Flash", 6.0, 5400, 18000)], 0),
        plan("codex", "Codex", "Codex", vec![win("", 81.0, 9000, 18000), win("", 61.0, 2 * 86400, 7 * 86400)], 4000),
    ];
    st.found = crate::jobs::Found { t3: Some(2), own: vec![] };
    st.github = (0..200).map(|i| (day.add(i - 199), [0, 2, 1, 3, 4, 0, 1][(i * i) as usize % 7], (i * i) as u32 % 7 * 2)).map(|(d, l, n)| (d, l, if l == 0 { 0 } else { n.max(1) })).collect();
    for d in 0..7 {
        for (i, a) in ids.iter().enumerate().take(5) {
            st.screen.add(day.add(-d), a, 900 * (5 - i as i64) + d * 700);
        }
    }
    st.recent = vec![("notepad.exe".into(), r"C:\Windows\notepad.exe".into()), ("win.ini".into(), r"C:\Windows\win.ini".into())];
    st.wallpapers = os::wallpaper::choices(12);
    st.towns = vec![];
    // Rich demo data for Top Dynamic Island & WowIsland views.
    st.wow.lyric_line = Some("Drifting under northern skies tonight".into());
    st.wow.lyrics = Some(wowisland_wow::lyrics::LyricsResult {
        synced: true,
        source: "lrclib".into(),
        lines: vec![
            wowisland_wow::lyrics::Line { t: 72.0, text: "Shadows fading on the quiet shore".into() },
            wowisland_wow::lyrics::Line { t: 80.0, text: "Drifting under northern skies tonight".into() },
            wowisland_wow::lyrics::Line { t: 88.0, text: "Every echo calls us back to light".into() },
        ],
    });
    st.wow.lyric_idx = Some(1);
    st.wow.secret = Some((
        wowisland_wow::alerts::SecretEvent {
            source: wowisland_wow::alerts::Source::Gmail,
            from: "GitHub".into(),
            subject: "Your sign-in code".into(),
            code: Some("482910".into()),
            link: None,
            copied: true,
        },
        Instant::now() + Duration::from_secs(60),
    ));
    st.wow.gmail_statuses = vec![wowisland_wow::gmail::GmailStatus { account: "ada@gmail.com".into(), ok: true, message: "IDLE actif".into() }];
    st.wow.mails = vec![
        ("ada@gmail.com".into(), "GitHub".into(), or("Login code", "Code de connexion").into(), or("Your verification code is 482910.", "Votre code de vérification est 482910.").into()),
        ("ada@gmail.com".into(), "Mullvad".into(), "Facture mensuelle".into(), "Merci pour votre renouvellement.".into()),
    ];
    st.wow.grab_setup = serde_json::json!({ "ready": true });
    let mut demo_job = wowisland_wow::grab::Job::default();
    demo_job.id = 1;
    demo_job.url = "https://example.com/video".into();
    demo_job.title = "Northern Lights 4K".into();
    demo_job.author = "Studio".into();
    demo_job.kind = "video".into();
    demo_job.label = "1080p".into();
    demo_job.status = "running".into();
    demo_job.pct = Some(0.64);
    demo_job.speed = 12_400_000;
    demo_job.eta = Some(8);
    st.wow.grab_jobs = vec![demo_job];
    st.wow.localsend_devices = vec![wowisland_wow::localsend::Device {
        alias: or("Leo's iPhone", "iPhone de Leo").into(),
        ip: "192.168.1.42".into(),
        port: 53317,
        https: true,
        fingerprint: "demo".into(),
        model: "iPhone 16 Pro".into(),
        kind: "mobile".into(),
    }];
    st.wow.discord = wowisland_wow::discord::Voice {
        linked: true,
        channel: Some(wowisland_wow::discord::Channel { id: "1".into(), name: "Vocal Squad".into(), guild: "Dev".into(), kind: 2 }),
        members: vec![
            wowisland_wow::discord::Member { id: "a".into(), name: "Leo".into(), avatar: String::new(), speaking: true, mute: false, deaf: false },
            wowisland_wow::discord::Member { id: "b".into(), name: "Maya".into(), avatar: String::new(), speaking: false, mute: true, deaf: false },
        ],
        mute: false,
        deaf: false,
        me: "a".into(),
        error: None,
    };
    st.wow.claude_status = serde_json::json!({ "model": "Claude Opus 4.6" });
    st.wow.claude_accounts = serde_json::json!([
        {
            "id": "main",
            "label": "Perso (Max)",
            "usage": [
                { "key": "five_hour", "pct": 42.0, "resets_at": "2026-12-26T20:00:00Z" },
                { "key": "seven_day", "pct": 28.0, "resets_at": "2026-12-30T00:00:00Z" }
            ]
        },
        {
            "id": "compte2",
            "label": "Pro Work",
            "usage": [
                { "key": "five_hour", "pct": 76.0, "resets_at": "2026-12-26T18:30:00Z" },
                { "key": "seven_day", "pct": 55.0, "resets_at": "2026-12-29T12:00:00Z" }
            ]
        }
    ]);
    st.wow.gemini_accounts = serde_json::json!([
        {
            "id": "gmain",
            "label": "Gemini Perso",
            "usage": [
                { "key": "pro", "label": "Gemini Pro", "pct": 18.0, "resets_at": "2026-12-26T21:00:00Z" },
                { "key": "flash", "label": "Gemini Flash", "pct": 6.0, "resets_at": "2026-12-26T21:00:00Z" }
            ]
        },
        {
            "id": "gwork",
            "label": "Gemini Work",
            "usage": [
                { "key": "pro", "label": "Gemini Pro", "pct": 54.0, "resets_at": "2026-12-26T22:00:00Z" }
            ]
        }
    ]);
    st.wow.claude_messages = vec![
        ClaudeChatMsg { user: true, text: or("Make the island paint faster.", "Optimise le rendu Direct2D de l'île.").into(), tool: None },
        ClaudeChatMsg { user: false, text: or("It now keeps its surface between two frames.", "Elle garde maintenant sa surface d'une image à l'autre.").into(), tool: None },
    ];
    let item = |id, name: &str, owned, reason: Option<&str>| wowisland_wow::lol::Item {
        id,
        name: name.into(),
        icon: String::new(),
        owned,
        reason: reason.map(str::to_string),
    };
    st.wow.lol = Some(wowisland_wow::lol::Coach {
        phase: "ingame".into(),
        champ: "Ahri".into(),
        champ_icon: String::new(),
        opp: Some("Syndra".into()),
        opp_icon: None,
        role: "Mid".into(),
        wr: Some(52),
        style: Some("Agressif".into()),
        skill_max: Some("Q > W > E".into()),
        build: vec![
            item(6657, or("Malignance", "Malignité"), true, None),
            item(3020, "Bottes de sorcier", true, None),
            item(4645, or("Shadowflame", "Flamme-ombre"), false, Some("Burst")),
            item(3089, "Coiffe de Rabadon", false, Some("Core")),
            item(3157, "Sablier de Zhonya", false, Some("Anti-Syndra")),
        ],
        next: Some(item(4645, or("Shadowflame", "Flamme-ombre"), false, Some("Burst"))),
        missing: Some(450),
        buyable_comp: Some("Alternateur Hextech".into()),
        enemy_ad_pct: Some(54),
        enemy_ap_pct: Some(46),
        objectives: vec![
            wowisland_wow::lol::ObjTimer { name: "Drake".into(), secs: 42, up: false },
            wowisland_wow::lol::ObjTimer { name: "Grubs".into(), secs: 0, up: true },
        ],
        draft: None,
        tips: vec![
            wowisland_wow::lol::Tip { text: "Push la wave avant 0:42 pour la prio Drake.".into(), kind: "obj", prio: 1 },
            wowisland_wow::lol::Tip { text: "Punish Syndra quand son E est en cooldown.".into(), kind: "lane", prio: 2 },
        ],
        hint: Some(or("All-in at level 6 once their E is used.", "All-in niveau 6 dès que son E est utilisé.").into()),
        loading: false,
    });
    st.wow.iphone = wowisland_wow::iphone::PhoneState {
        connected: true,
        name: or("Leo's iPhone", "iPhone de Leo").into(),
        battery: Some(84),
        charging: true,
        full: false,
        via: "bluetooth+usb".into(),
        error: None,
        error_kind: None,
    };
    st.wow.iphone_diag = Some(wowisland_wow::iphone::Diag {
        service: "running".into(),
        usb_present: true,
        apple_devices_installed: true,
        phone_link_installed: true,
        phone_link_running: true,
        phone_link_ever_notified: true,
        bluetooth_connected: true,
        bluetooth_name: or("Leo's iPhone", "iPhone de Leo").into(),
        bluetooth_battery: Some(84),
        last: st.wow.iphone.clone(),
    });
    st.wow.mullvad = serde_json::json!({ "installed": true, "state": "connected", "country": "France", "city": "Paris", "relay": "fr-par-wg-001" });
    st.wow.mullvad_relays = vec![
        serde_json::json!({ "name": "France", "code": "fr", "cities": [{ "code": "par", "name": "Paris" }] }),
        serde_json::json!({ "name": "Switzerland", "code": "ch", "cities": [{ "code": "zrh", "name": "Zurich" }] }),
        serde_json::json!({ "name": "Netherlands", "code": "nl", "cities": [{ "code": "ams", "name": "Amsterdam" }] }),
        serde_json::json!({ "name": "Sweden", "code": "se", "cities": [{ "code": "sto", "name": "Stockholm" }] }),
    ];
    st.stats.cpu_temp = Some(54.0);
    st
}

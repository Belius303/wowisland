//! Doing what was asked for.
use crate::app::{App, Tick};
use crate::jobs;
use crate::overlay::{grows_from, panel_owner, Slot};
use crate::state::*;
use crate::surface::{Poke, STEP};
use crate::views::topic;
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::removal::Remove;
use smooth_core::stash::StashKind;
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::{quickadd, Rect};
use smooth_platform::{apps, audio, clipboard, media, net, notify, power, taskbar, tray, util, wallpaper, wins};
use std::time::{Duration, Instant};

/// Parse `1:23` or `83` into seconds.
fn parse_time_secs(raw: &str) -> Option<f64> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    s.split(':').try_fold(0.0f64, |acc, part| part.trim().parse::<f64>().ok().map(|v| acc * 60.0 + v))
}

/// Where an action was started.
#[derive(Clone, Copy)]
pub struct At {
    pub monitor: isize,
    pub slot: Slot,
    pub from: Rect,
    pub x: f32,
    pub y: f32,
}

impl App {
    pub fn act(&mut self, a: Act, at: At) {
        // A menu is gone once something was chosen from it.
        if at.slot == Slot::Menu {
            self.close_menu();
        }
        match a {
            Act::None | Act::Slide(_) => {}
            Act::Open(What::Menu(m)) => {
                // A menu of the bar has nothing to do with the panel that is open next to it.
                if matches!(at.slot, Slot::Bar(i) if self.panel().is_some_and(|p| grows_from(&self.st, p) != Some(i))) {
                    self.close(false);
                }
                self.open_menu(What::Menu(m), at.monitor, at.x, at.y)
            }
            // It must not take the keyboard from whatever the screenshot is for.
            Act::Open(What::Shot) => self.open_soft(What::Shot, at.monitor, at.from),
            Act::Open(w) => {
                let from = matches!(w, What::Windows(_)).then_some(at.from);
                self.open(w, Some(at.monitor), from)
            }
            Act::Toggle(w) => {
                if self.is_open(&w, at.monitor) && !self.soft {
                    self.close(true)
                } else {
                    let from = (panel_owner(&w).is_some() && grows_from(&self.st, &w).is_none() || matches!(w, What::Start | What::Widget(smooth_core::config::Island::Apps))).then_some(at.from);
                    self.open(w, Some(at.monitor), from)
                }
            }
            Act::Close => self.close(true),

            Act::App(id) => self.app(&id, at.monitor),
            Act::Windows(id) => self.open(What::Windows(id), Some(at.monitor), Some(at.from)),
            Act::Launch(id) => self.launch(id, false),
            Act::Admin(id) => self.launch(id, true),
            Act::NewWindow(id) => self.launch(id, false),
            Act::Pin(id) => {
                let mut v = self.st.pins().to_vec();
                if !v.contains(&id) {
                    v.push(id);
                }
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::Unpin(id) => {
                let mut v = self.st.pins().to_vec();
                v.retain(|p| *p != id);
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::StartPin(id, on) => {
                let mut v = crate::views::start::pinned(&self.st);
                v.retain(|p| *p != id);
                if on {
                    v.push(id);
                }
                self.set(|c| c.bar.start_pins = Some(v));
            }
            Act::Uninstall(id) => {
                self.expect();
                self.close(false);
                if let Some(a) = self.st.app(&id).cloned() {
                    if matches!(a.remove, Remove::Package(_)) {
                        self.say(&tr("Uninstalling {}").replace("{}", &a.name), "");
                    }
                    jobs::uninstall(&self.link, a);
                }
            }
            Act::HideApp(id) => self.set(|c| c.bar.hidden_apps.push(id)),
            Act::ChooseIcon(id) => {
                self.close(false);
                jobs::choose_icon(&self.link, id);
            }
            Act::ResetIcon(id) => self.set(|c| {
                c.bar.icons.remove(&id);
            }),
            Act::CloseApp(id) => {
                for h in self.windows_of(&id, at.monitor) {
                    wins::close(h);
                }
            }
            Act::EndTask(id) => {
                let mut pids: Vec<u32> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd) == Some(&id)).map(|w| w.pid).collect();
                pids.sort_unstable();
                pids.dedup();
                let failed = pids.into_iter().filter(|p| !wins::end_task(*p)).count();
                if failed > 0 {
                    self.say(tr("Windows did not allow it"), &self.st.app_name(&id));
                }
            }
            Act::EndProcess(pid) => {
                if !wins::end_task(pid) {
                    self.say(tr("Windows did not allow it"), "");
                }
            }
            Act::Window(h) => {
                self.close(false);
                wins::activate(h);
            }
            Act::CloseWindow(h) => {
                wins::close(h);
                self.after(Tick::Windows, 200);
            }

            Act::Media(c) => {
                if let media::Cmd::Press(key, b @ (media::Button::Play | media::Button::Pause)) = c {
                    // Do not wait for the player to answer.
                    if let Some(p) = self.st.media.all.iter_mut().find(|p| p.track.key == key) {
                        let t = &mut p.track;
                        (t.position, t.at, t.playing) = (t.now(), Instant::now(), b == media::Button::Play);
                        self.arranged();
                        self.dirty |= topic::MEDIA | topic::TOP;
                    }
                }
                let _ = self.to.media.send(c);
            }
            Act::Timer(s) => self.timer(s, false),
            Act::Focus => self.timer(self.st.cfg.home.focus_minutes * 60, true),
            Act::TimerPause => {
                if let Some(t) = &mut self.st.timer {
                    match t.paused.take() {
                        Some(left) => t.ends = Instant::now() + left,
                        None => t.paused = Some(t.left()),
                    }
                }
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }
            Act::TimerStop => {
                self.st.timer = None;
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }

            Act::Tab(t) => {
                self.set_field(None);
                self.st.tab = t;
                self.dirty |= topic::VIEW;
            }
            Act::Paste(id) => self.paste(id),
            Act::StashCopy(id) => self.copy_item(id),
            Act::Sort(s) => self.sort_clips(s),
            Act::Edit(p) => self.draw_on(p),
            Act::StashPin(id) => {
                if let Some(i) = self.st.stash.items.iter_mut().find(|i| i.id == id) {
                    i.pinned ^= true;
                }
                self.forget_pictures(vec![]);
            }
            Act::StashDelete(id) => {
                let gone = self.st.stash.remove(id);
                self.forget_pictures(gone);
            }
            Act::StashClear => {
                let gone = self.st.stash.clear();
                self.forget_pictures(gone);
            }
            Act::TodoDone(i) => {
                if let Some(t) = self.st.todos.get_mut(i) {
                    t.done ^= true;
                }
                self.todos_changed();
            }
            Act::TodoDelete(i) => {
                if i < self.st.todos.len() {
                    self.st.todos.remove(i);
                }
                self.todos_changed();
            }
            Act::Agent(id) => {
                if self.st.toast.as_ref().is_some_and(|t| t.to == To::Thread(id.clone())) {
                    self.st.toast = None;
                    self.dirty |= topic::NOTES;
                }
                if let Some(link) = smooth_platform::agents::root().and_then(|r| smooth_platform::agents::link(&r, &id)) {
                    self.act(Act::Url(link), at);
                }
            }
            Act::NoteOpen(id) => {
                let note = self.st.notes.iter().find(|n| n.id == id).or(self.st.toast.as_ref().map(|t| &t.note)).cloned();
                self.dismiss(id);
                match note {
                    Some(notify::Note { link: Some(l), .. }) => self.act(Act::Url(l), at),
                    // The same app on this PC, or else Phone Link.
                    Some(n) if wowisland_wow::phone_apps::is_phone(&n.aumid) && self.st.sender(&n) == n.aumid => self.wow_act(WowAct::IphoneOpenPhoneLink, at),
                    Some(n) if !n.aumid.is_empty() => self.show(&self.st.sender(&n)),
                    _ => {}
                }
            }
            Act::NoteDismiss(id) => self.dismiss(id),
            Act::NotesClear => {
                let _ = self.to.notes.send(notify::Cmd::Clear);
                self.st.notes.clear();
                self.st.wow.transients.retain(|t| !matches!(t.kind, TopTransientKind::Notif { .. }));
                self.st.toast = None;
                self.dirty |= topic::NOTES | topic::TOP;
            }
            Act::CopyCode => {
                if let Some(c) = self.st.code.clone() {
                    if self.copy(&c.digits) {
                        self.st.code = Some(Code { copied: true, until: Instant::now() + Duration::from_millis(1800), ..c });
                        self.dirty |= topic::PILL;
                    }
                }
            }

            Act::Day(d) => {
                self.st.day = d;
                self.dirty |= topic::VIEW;
            }
            Act::Month => {
                self.st.month ^= true;
                self.dirty |= topic::VIEW;
            }
            Act::Fold(t) => {
                if !self.st.unfolded.remove(&t) {
                    self.st.unfolded.insert(t);
                }
                self.dirty |= topic::VIEW;
            }
            Act::EventDelete(i) => {
                if i < self.st.own.len() {
                    self.st.own.remove(i);
                }
                self.events_changed();
            }
            Act::Field(f) => self.set_field(Some(f)),
            Act::Submit(f) => self.submit(f),
            Act::Result(i) => {
                if let Some(h) = self.st.results.get(i).cloned() {
                    self.act(h.act, at);
                }
            }

            Act::Session(s) => {
                self.close(false);
                self.save();
                match s {
                    Session::Lock => util::session::lock(),
                    Session::Sleep => util::session::sleep(),
                    Session::SignOut => util::session::sign_out(),
                    Session::Restart => util::session::restart(),
                    Session::ShutDown => util::session::shut_down(),
                }
            }

            Act::Wifi(on) => {
                self.st.net.wifi = Some(on);
                let _ = self.to.net.send(net::Cmd::WifiPower(on));
                self.dirty |= topic::NET;
            }
            Act::Bluetooth(on) => {
                self.st.net.bluetooth = Some(on);
                let _ = self.to.net.send(net::Cmd::BluetoothPower(on));
                self.dirty |= topic::NET;
            }
            Act::Connect(ssid, ask) => {
                if ask {
                    self.st.drafts.insert(Field::WifiPassword, TextBox::default());
                    self.st.wifi_ask = Some(ssid);
                    self.set_field(Some(Field::WifiPassword));
                    self.dirty |= topic::VIEW;
                } else {
                    self.st.wifi_ask = None;
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, None));
                }
            }
            Act::Disconnect => {
                let _ = self.to.net.send(net::Cmd::Disconnect);
            }
            Act::Output(id) => {
                self.st.sound.device.clone_from(&id);
                let _ = self.to.audio.send(audio::Cmd::Device(id));
                self.dirty |= topic::SOUND;
            }
            Act::Mixer => {
                self.st.mixer ^= true;
                let _ = self.to.audio.send(audio::Cmd::Watch(self.st.mixer));
                self.dirty |= topic::SOUND;
            }
            Act::Mute => {
                self.st.sound.muted ^= true;
                let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                self.dirty |= topic::SOUND;
            }
            Act::MuteApp(exe, on) => {
                for s in self.st.sound.sessions.iter_mut().filter(|s| s.exe == exe) {
                    s.muted = on;
                }
                let _ = self.to.audio.send(audio::Cmd::SessionMute(exe, on));
                self.dirty |= topic::SOUND;
            }
            Act::Mode(m) => {
                power::set_mode(m);
                self.st.mode = power::mode();
                self.dirty |= topic::POWER;
            }
            Act::Plan(id) => {
                power::set_plan(id);
                self.st.plans = power::plans();
                self.st.mode = power::mode();
                self.dirty |= topic::POWER;
            }

            Act::Tray(i) => {
                let again = self.tray_click.take().is_some_and(|(k, t)| k == i && t.elapsed() < tray::double_click_time());
                if !again {
                    self.tray_click = Some((i, Instant::now()));
                    self.later(Tick::TrayClick, tray::double_click_time().as_millis() as u64);
                }
                self.tray_icon(i, at, if again { tray::Click::Double } else { tray::Click::Left });
            }
            Act::TrayMenu(i) => self.tray_icon(i, at, tray::Click::Right),

            Act::Wallpaper(p) => util::thread("set wallpaper", move || {
                wallpaper::set(&p);
            }),
            Act::ScreenDay(d) => {
                self.st.screen_day = d.clamp(-59, 0);
                self.dirty |= topic::VIEW | topic::SCREEN;
            }
            Act::Url(u) => {
                self.expect();
                self.close(false);
                let shot = u.starts_with("ms-screenclip:");
                util::thread("open", move || {
                    if shot {
                        // Our own panel should not be in the picture.
                        std::thread::sleep(Duration::from_millis(350));
                    }
                    util::open(&u);
                });
            }
            Act::Reveal(p) => {
                self.expect();
                self.close(false);
                util::thread("open", move || util::reveal(&p));
            }
            Act::Copy(t) => {
                if self.copy(&t) {
                    self.close(true);
                    self.say(tr("Copied"), &t);
                }
            }
            Act::Town(t) => {
                self.st.drafts.insert(Field::Town, TextBox::default());
                self.set_field(None);
                self.set(|c| c.weather.town = Some(t));
            }
            Act::Set(f) => self.set(|c| f(c)),
            Act::Autostart(on) => {
                if let Err(e) = crate::install::set_autostart(on) {
                    self.say(tr("That did not work"), &e.message());
                }
                self.st.autostart = crate::install::autostart();
                self.dirty |= topic::VIEW;
            }
            Act::ClaudeSetup => {
                match crate::install::claude_setup() {
                    Ok(()) => self.say("Claude Code", tr("Connected. The limits appear after its next answer.")),
                    Err(e) => self.say(tr("That did not work"), &e),
                }
                self.st.claude_ready = crate::install::claude_ready();
                self.dirty |= topic::VIEW | topic::LIMITS;
            }
            Act::LookForUpdate => self.look_for_update(),
            Act::Update => {
                if let (Some(r), false) = (self.st.update.newer().cloned(), self.st.update.busy()) {
                    self.st.update.stage = Stage::Fetching(0.0);
                    self.dirty |= topic::UPDATE;
                    crate::update::fetch(&self.link, r, self.run.trial);
                }
            }
            Act::ColorPicker => {
                self.close(false);
                crate::pick::colour(&self.link);
            }
            Act::Quit => self.quit(),
            Act::RestartExplorer => util::thread("explorer", || {
                let mut pids: Vec<u32> = taskbar::explorer_bars().into_iter().map(wins::pid).collect();
                pids.dedup();
                for p in pids {
                    wins::end(p);
                }
                // Windows usually starts it again by itself.
                std::thread::sleep(Duration::from_secs(3));
                if taskbar::explorer_bars().is_empty() {
                    util::run("explorer.exe", "", false);
                }
            }),
            Act::Wow(w) => self.wow_act(w, at),
        }
    }

    pub(crate) fn wow_act(&mut self, w: WowAct, _at: At) {
        let link = self.link.clone();
        match w {
            WowAct::TopTab(t) => {
                self.st.wow.top_tab = t;
                self.st.wow.top_expanded = true;
                self.dirty |= topic::TOP | topic::WOW;
                let watch_audio = t == TopTab::Music || self.st.wow.music_mixer_open || matches!(self.panel(), Some(What::Quick(Quick::Sound)));
                let _ = self.to.audio.send(audio::Cmd::Watch(watch_audio));
                match t {
                    TopTab::Tools => {
                        if self.st.wow.localsend_devices.is_empty() {
                            jobs::scan_localsend(&link);
                        }
                        if self.st.wow.grab.info.is_none() && !self.st.wow.grab.probing {
                            if let Some(u) = self.st.fresh_recent_grab_url() {
                                self.wow_act(WowAct::GrabProbe(u), _at);
                            }
                        }
                    }
                    TopTab::Devices => jobs::refresh_mullvad(&link, false),
                    TopTab::Music => {
                        if self.st.wow.player_tracks.is_empty() {
                            jobs::load_local_tracks(&link);
                        }
                        let cov = self.st.wow.local_cover.as_ref().map(|c| c.0.clone());
                        jobs::refresh_local_live(&link, cov);
                    }
                    TopTab::Claude => self.after(Tick::Limits, 0),
                    _ => {}
                }
            }
            WowAct::TopExpand(on) => {
                let was_open = self.st.wow.top_expanded;
                self.st.wow.top_expanded = on;
                if on {
                    if !was_open {
                        // It opens with what it has just shown.
                        if self.st.active_compact() == Some(CompactActivity::Media2) {
                            if let Some(k) = self.st.media.order.get(1).copied() {
                                self.wow_act(WowAct::Follow(k), _at);
                            }
                        }
                        self.st.wow.top_tab = self.st.active_compact().map_or(TopTab::Home, |a| a.to_tab());
                    }
                    match self.st.wow.top_tab {
                        TopTab::Music => {
                            let _ = self.to.audio.send(audio::Cmd::Watch(true));
                            if self.st.wow.player_tracks.is_empty() {
                                jobs::load_local_tracks(&link);
                            }
                            let cov = self.st.wow.local_cover.as_ref().map(|c| c.0.clone());
                            jobs::refresh_local_live(&link, cov);
                        }
                        TopTab::Tools => {
                            if self.st.wow.localsend_devices.is_empty() {
                                jobs::scan_localsend(&link);
                            }
                            if self.st.wow.grab.info.is_none() && !self.st.wow.grab.probing {
                                if let Some(u) = self.st.fresh_recent_grab_url() {
                                    self.wow_act(WowAct::GrabProbe(u), _at);
                                }
                            }
                        }
                        TopTab::Devices => jobs::refresh_mullvad(&link, false),
                        TopTab::Claude => self.after(Tick::Limits, 0),
                        _ => {}
                    }
                } else {
                    self.st.wow.top_pinned = false;
                    let keep_audio = self.st.mixer || matches!(self.panel(), Some(What::Quick(Quick::Sound)));
                    let _ = self.to.audio.send(audio::Cmd::Watch(keep_audio));
                    if matches!(self.st.field, Some(Field::ClaudePrompt | Field::GrabUrl | Field::MusicFilter | Field::GrabCutStart | Field::GrabCutEnd)) {
                        self.set_field(None);
                    }
                }
                self.dirty |= topic::TOP | topic::WOW;
            }
            WowAct::TopPin => {
                self.st.wow.top_pinned ^= true;
                if self.st.wow.top_pinned {
                    self.st.wow.top_expanded = true;
                }
                self.dirty |= topic::TOP;
            }
            WowAct::CompactCycle(dir) => {
                let list = self.st.compact_activities();
                if list.len() > 1 {
                    let cur = self.st.active_compact().unwrap_or(list[0]);
                    let idx = list.iter().position(|x| *x == cur).unwrap_or(0) as isize;
                    let next = (idx + dir as isize).rem_euclid(list.len() as isize) as usize;
                    self.st.wow.compact_pin = Some(list[next]);
                    self.dirty |= topic::TOP;
                }
            }
            WowAct::CompactShow(a) => {
                self.st.wow.compact_pin = Some(a);
                self.dirty |= topic::TOP;
            }
            WowAct::Follow(key) => {
                self.st.follow(key);
                if self.st.wow.compact_pin == Some(CompactActivity::Media2) {
                    self.st.wow.compact_pin = Some(CompactActivity::Media);
                }
                self.arranged();
                self.dirty |= topic::MEDIA | topic::TOP;
            }
            WowAct::DismissTransient => {
                self.st.wow.transients.pop_front();
                self.dirty |= topic::TOP;
            }
            WowAct::ClickTransient => {
                if let Some(tr) = self.st.wow.transients.pop_front() {
                    match tr.kind {
                        TopTransientKind::Notif { note, .. } => self.act(Act::NoteOpen(note.id), _at),
                        TopTransientKind::Mail { account, .. } => self.act(Act::Url(format!("https://mail.google.com/mail/u/{account}/#inbox")), _at),
                        TopTransientKind::Done { path, .. } => self.act(Act::Url(path), _at),
                        TopTransientKind::GrabOffer { url, .. } => {
                            self.st.wow.top_expanded = true;
                            self.st.wow.top_tab = TopTab::Tools;
                            self.st.drafts.insert(Field::GrabUrl, TextBox::new(&url));
                            self.dirty |= topic::EDIT | topic::TOP | topic::WOW;
                            self.wow_act(WowAct::GrabProbe(url), _at);
                        }
                        TopTransientKind::Charge { .. } => self.wow_act(WowAct::TopTab(TopTab::Devices), _at),
                        TopTransientKind::DiscordPresence { .. } => self.wow_act(WowAct::TopTab(TopTab::Discord), _at),
                        TopTransientKind::Toast { .. } => {}
                    }
                    self.dirty |= topic::TOP;
                }
            }
            WowAct::MusicView(n) => {
                (self.st.wow.local_music_view, self.st.wow.music_mixer_open) = (n == 1, n == 2);
                if n == 1 {
                    jobs::load_local_tracks(&link);
                }
                let watch = self.st.wow.music_mixer_open || self.st.wow.top_expanded && self.st.wow.top_tab == TopTab::Music || self.st.mixer || matches!(self.panel(), Some(What::Quick(Quick::Sound)));
                let _ = self.to.audio.send(audio::Cmd::Watch(watch));
                self.dirty |= topic::WOW | topic::TOP | topic::SOUND;
            }
            WowAct::LocalPlay(idx) => {
                let ids: Vec<String> = self.st.wow.player_tracks.iter().map(|t| t.id.clone()).collect();
                if idx < ids.len() {
                    util::thread("local-play", move || {
                        if let Err(e) = wowisland_wow::player::play(ids, idx, false) {
                            link.send(jobs::Msg::ToastMsg(e));
                        } else {
                            std::thread::sleep(Duration::from_millis(120));
                            jobs::refresh_local_live(&link, None);
                        }
                    });
                }
            }
            WowAct::LocalControl(cmd) => {
                let cov = self.st.wow.local_cover.as_ref().map(|c| c.0.clone());
                util::thread("local-ctl", move || {
                    if let Some(Err(e)) = wowisland_wow::player::control(cmd) {
                        link.send(jobs::Msg::ToastMsg(e));
                    }
                    std::thread::sleep(Duration::from_millis(80));
                    jobs::refresh_local_live(&link, cov);
                });
            }
            WowAct::LocalDelete(id) => {
                util::thread("local-del", move || {
                    if let Err(e) = wowisland_wow::player::delete(&id) {
                        link.send(jobs::Msg::ToastMsg(e));
                    }
                    jobs::load_local_tracks(&link);
                    jobs::refresh_local_live(&link, None);
                });
            }
            WowAct::LocalOpenFolder => {
                util::thread("local-dir", || {
                    let _ = wowisland_wow::player::open_folder();
                });
            }
            WowAct::SpotifyMode(shuf, rep) => {
                util::thread("spotify-mode", move || {
                    if let Err(e) = wowisland_wow::spotify::set_mode(shuf, rep) {
                        link.send(jobs::Msg::ToastMsg(e));
                    }
                    jobs::refresh_spotify(&link);
                });
            }
            WowAct::SpotifyVolStep(delta) => {
                let cur = self.st.wow.spotify.as_ref().and_then(|s| s.volume).unwrap_or(50) as i32;
                let next = (cur + delta).clamp(0, 100) as u8;
                util::thread("spotify-vol", move || {
                    if let Err(e) = wowisland_wow::spotify::set_volume(next) {
                        link.send(jobs::Msg::ToastMsg(e));
                    }
                    jobs::refresh_spotify(&link);
                });
            }
            WowAct::SpotifyConnect => {
                let id = self.st.draft(Field::SpotifyClient).trim().to_string();
                if !id.is_empty() {
                    let _ = wowisland_wow::config::update(|c| c.spotify_client_id = id.clone());
                }
                let id = if id.is_empty() { wowisland_wow::config::get().spotify_client_id } else { id };
                if id.is_empty() {
                    link.send(jobs::Msg::ToastMsg("Spotify: Client ID manquant".into()));
                    return;
                }
                util::thread("spotify-auth", move || {
                    match wowisland_wow::spotify::connect(&id) {
                        Ok(()) => link.send(jobs::Msg::ToastMsg("Spotify connecté".into())),
                        Err(e) => link.send(jobs::Msg::ToastMsg(format!("Spotify: {e}"))),
                    }
                    jobs::refresh_spotify(&link);
                });
            }
            WowAct::SpotifyDisconnect => {
                util::thread("spotify-disc", move || {
                    let _ = wowisland_wow::spotify::disconnect();
                    jobs::refresh_spotify(&link);
                });
            }
            WowAct::DismissSecret => {
                self.st.wow.secret = None;
                self.dirty |= topic::TOP | topic::WOW;
            }
            WowAct::ClearMails => {
                self.st.wow.mails.clear();
                self.dirty |= topic::WOW | topic::TOP;
            }
            WowAct::GmailAdd => {
                let email = self.st.draft(Field::GmailEmail).trim().to_string();
                let pass = self.st.draft(Field::GmailPass).trim().to_string();
                if email.is_empty() || pass.is_empty() {
                    link.send(jobs::Msg::ToastMsg("Gmail: email ou mot de passe vide".into()));
                    return;
                }
                match wowisland_wow::config::protect(&pass) {
                    Ok(password_enc) => {
                        let _ = wowisland_wow::config::update(|c| {
                            c.gmail.retain(|a| !a.email.eq_ignore_ascii_case(&email));
                            c.gmail.push(wowisland_wow::config::GmailAccount { email: email.clone(), password_enc });
                        });
                        self.st.drafts.insert(Field::GmailEmail, TextBox::default());
                        self.st.drafts.insert(Field::GmailPass, TextBox::default());
                        util::thread("gmail-restart", || wowisland_wow::gmail::restart());
                        link.send(jobs::Msg::ToastMsg(format!("Gmail: {email} ajouté")));
                        self.dirty |= topic::EDIT | topic::VIEW;
                    }
                    Err(e) => link.send(jobs::Msg::ToastMsg(format!("DPAPI: {e}"))),
                }
            }
            WowAct::GmailTest => {
                let email = self.st.draft(Field::GmailEmail).trim().to_string();
                let pass = self.st.draft(Field::GmailPass).trim().to_string();
                if email.is_empty() || pass.is_empty() {
                    link.send(jobs::Msg::ToastMsg("Gmail: email ou mot de passe vide".into()));
                    return;
                }
                util::thread("gmail-test", move || match wowisland_wow::gmail::test_login(&email, &pass) {
                    Ok(()) => link.send(jobs::Msg::ToastMsg(format!("Gmail OK ({email})"))),
                    Err(e) => link.send(jobs::Msg::ToastMsg(format!("Gmail: {e}"))),
                });
            }
            WowAct::GmailRemove(email) => {
                let _ = wowisland_wow::config::update(|c| c.gmail.retain(|a| !a.email.eq_ignore_ascii_case(&email)));
                self.st.wow.gmail_statuses.retain(|s| !s.account.eq_ignore_ascii_case(&email));
                util::thread("gmail-restart", || wowisland_wow::gmail::restart());
                self.dirty |= topic::VIEW | topic::WOW;
            }
            WowAct::ShotOcr(id) => {
                let path = self.st.stash.get(id).and_then(|i| match &i.kind {
                    StashKind::Image(p) => Some(p.clone()),
                    _ => None,
                });
                if let Some(p) = path {
                    if self.panel() == Some(&What::Shot) {
                        self.close(false);
                    }
                    self.st.wow.ocr_busy = true;
                    self.st.wow.ocr_text = None;
                    self.st.wow.ocr_qr = None;
                    self.st.wow.top_expanded = true;
                    self.st.wow.top_tab = TopTab::Tools;
                    self.dirty |= topic::TOP | topic::WOW;
                    jobs::run_ocr_path(&link, p);
                }
            }
            WowAct::ShotFull => {
                util::thread("shot-full", move || {
                    std::thread::sleep(Duration::from_millis(200));
                    if let Err(e) = wowisland_wow::screenshot::full() {
                        link.send(jobs::Msg::ToastMsg(e));
                    }
                });
            }
            WowAct::ShotRegion => {
                util::thread("shot-region", move || {
                    std::thread::sleep(Duration::from_millis(200));
                    if let Err(e) = wowisland_wow::screenshot::region() {
                        link.send(jobs::Msg::ToastMsg(e));
                    }
                });
            }
            WowAct::ClearOcr => {
                self.st.wow.ocr_text = None;
                self.st.wow.ocr_qr = None;
                self.st.wow.ocr_busy = false;
                self.dirty |= topic::WOW | topic::TOP;
            }
            WowAct::GrabProbe(url) => {
                let url = url.trim().to_string();
                if url.is_empty() {
                    return;
                }
                let g = &mut self.st.wow.grab;
                g.probe_seq += 1;
                let seq = g.probe_seq;
                g.url = url.clone();
                g.info = None;
                g.err = None;
                g.probing = true;
                g.cut_on = false;
                self.st.drafts.insert(Field::GrabUrl, TextBox::new(&url));
                self.dirty |= topic::EDIT | topic::WOW | topic::TOP;
                jobs::probe_grab(&link, seq, url);
            }
            WowAct::GrabSetKind(k) => {
                self.st.wow.grab.kind = k;
                self.dirty |= topic::WOW | topic::TOP;
            }
            WowAct::GrabSetFmt(h) => {
                self.st.wow.grab.fmt = h;
                self.dirty |= topic::WOW | topic::TOP;
            }
            WowAct::GrabSetMix(n) => {
                self.st.wow.grab.mix_n = n;
                if n > 0 {
                    self.st.wow.grab.kind = "audio".into();
                }
                self.dirty |= topic::WOW | topic::TOP;
            }
            WowAct::GrabToggleListAll => {
                self.st.wow.grab.list_all ^= true;
                self.dirty |= topic::WOW | topic::TOP;
            }
            WowAct::GrabToggleCut => {
                self.st.wow.grab.cut_on ^= true;
                self.dirty |= topic::WOW | topic::TOP;
            }
            WowAct::GrabDismissProbe => {
                self.st.wow.grab.info = None;
                self.st.wow.grab.err = None;
                self.st.wow.grab.probing = false;
                self.st.wow.grab.url.clear();
                self.dirty |= topic::WOW | topic::TOP;
            }
            WowAct::GrabRunProbed => {
                let Some(mut d) = self.st.wow.grab.info.clone() else { return };
                let cut_start = parse_time_secs(self.st.draft(Field::GrabCutStart));
                let cut_end = parse_time_secs(self.st.draft(Field::GrabCutEnd));
                let g = &mut self.st.wow.grab;
                // Compute effective target (playlist / YouTube mix / single item) matching v0.2.1-tauri::grEff().
                let mut playlist = !d["playlist"].is_null();
                if g.list_all && d.get("list").is_some_and(|l| !l.is_null()) {
                    if let Some(lu) = d["list"]["url"].as_str() {
                        d["url"] = serde_json::json!(lu);
                    }
                    if let Some(lt) = d["list"]["title"].as_str() {
                        d["title"] = serde_json::json!(lt);
                    }
                    let cnt = d["list"]["count"].as_u64().unwrap_or(0);
                    d["playlist"] = serde_json::json!(cnt);
                    playlist = true;
                } else if g.mix_n > 0 && d.get("mix").is_some_and(|m| !m.is_null()) {
                    let entries_len = d["mix"]["entries"].as_array().map(|a| a.len() as u32).unwrap_or(0);
                    let n = if entries_len > 0 { g.mix_n.min(entries_len) } else { g.mix_n };
                    if let Some(mu) = d["mix"]["url"].as_str() {
                        d["url"] = serde_json::json!(mu);
                    }
                    if let Some(mt) = d["mix"]["title"].as_str() {
                        d["title"] = serde_json::json!(mt);
                    }
                    d["playlist"] = serde_json::json!(n);
                    d["limit"] = serde_json::json!(n);
                    playlist = true;
                }
                let url = d["url"].as_str().unwrap_or(&g.url).to_string();
                let kind = g.kind.clone();
                let fmt = (kind == "video" && g.fmt > 0).then_some(g.fmt);
                let (start, end) = if g.cut_on && !playlist { (cut_start, cut_end) } else { (None, None) };
                g.used.insert(url.clone());
                if !g.url.is_empty() {
                    g.used.insert(g.url.clone());
                }
                g.info = None;
                g.url.clear();
                self.st.drafts.insert(Field::GrabUrl, TextBox::default());
                self.st.drafts.insert(Field::GrabCutStart, TextBox::default());
                self.st.drafts.insert(Field::GrabCutEnd, TextBox::default());
                self.dirty |= topic::EDIT | topic::WOW | topic::TOP;
                util::thread("grab-start", move || {
                    if let Err(e) = wowisland_wow::grab::start(url, kind, fmt, start, end, playlist, d) {
                        link.send(jobs::Msg::ToastMsg(e));
                    }
                });
            }
            WowAct::GrabStart(kind) => {
                let url = self.st.draft(Field::GrabUrl).trim().to_string();
                if url.is_empty() {
                    return;
                }
                self.st.wow.grab.kind = kind.into();
                self.wow_act(WowAct::GrabProbe(url), _at);
            }
            WowAct::GrabPasteAndStart(kind) => {
                if let Some(clipboard::Clip::Text(url)) = clipboard::read(self.link_host()) {
                    let url = url.trim().to_string();
                    if !url.is_empty() {
                        self.st.wow.grab.kind = kind.into();
                        self.wow_act(WowAct::GrabProbe(url), _at);
                        return;
                    }
                }
                link.send(jobs::Msg::ToastMsg(tr("Clipboard is empty").into()));
            }
            WowAct::GrabInstall => util::thread("grab-install", || wowisland_wow::grab::install()),
            WowAct::GrabCancel(id) => util::thread("grab-stop", move || wowisland_wow::grab::stop(id)),
            WowAct::GrabRetry(id) => util::thread("grab-retry", move || wowisland_wow::grab::retry(id)),
            WowAct::GrabOpen(id) => util::thread("grab-open", move || {
                let _ = wowisland_wow::grab::open(id);
            }),
            WowAct::GrabRemove(id) => util::thread("grab-rm", move || {
                if let Err(e) = wowisland_wow::grab::remove(id) {
                    link.send(jobs::Msg::ToastMsg(e));
                }
            }),
            WowAct::GrabMusicAdd(id) => util::thread("grab-mu", move || match wowisland_wow::grab::music_add(id) {
                Ok(_) => {
                    jobs::load_local_tracks(&link);
                    link.send(jobs::Msg::ToastMsg("Ajouté à Ma musique".into()));
                }
                Err(e) => link.send(jobs::Msg::ToastMsg(e)),
            }),
            WowAct::GrabSpotifyLike(id) => util::thread("grab-sp", move || match wowisland_wow::grab::spotify_like(id) {
                Ok(_) => link.send(jobs::Msg::ToastMsg("Ajouté à Spotify".into())),
                Err(e) => link.send(jobs::Msg::ToastMsg(e)),
            }),
            WowAct::GrabPhoneSend(id) => util::thread("grab-ph", move || {
                let dev = wowisland_wow::localsend::remembered();
                if let Err(e) = wowisland_wow::grab::phone_send(id, dev) {
                    link.send(jobs::Msg::ToastMsg(e));
                }
            }),
            WowAct::GrabClearDone => util::thread("grab-clear", || wowisland_wow::grab::clear()),
            WowAct::GrabOpenDir => util::thread("grab-dir", || {
                let _ = wowisland_wow::grab::open_dir();
            }),
            WowAct::LocalSendScan => jobs::scan_localsend(&link),
            WowAct::LocalSendPickAndSend(idx) => {
                if let Some(dev) = self.st.wow.localsend_devices.get(idx).cloned() {
                    util::thread("localsend-pick", move || {
                        let files = crate::pick::files();
                        if !files.is_empty() {
                            jobs::send_localsend_blocking(&link, dev, files);
                        }
                    });
                }
            }
            WowAct::DiscordAction(a) => {
                util::thread("discord-act", move || {
                    if let Err(e) = wowisland_wow::discord::action(a) {
                        link.send(jobs::Msg::ToastMsg(e));
                    }
                });
            }
            WowAct::DiscordConnect => {
                let id = self.st.draft(Field::DiscordClient).trim().to_string();
                let sec = self.st.draft(Field::DiscordSecret).trim().to_string();
                if id.is_empty() || sec.is_empty() {
                    link.send(jobs::Msg::ToastMsg("Discord: Client ID ou Secret manquant".into()));
                    return;
                }
                util::thread("discord-conn", move || match wowisland_wow::discord::connect(&id, &sec) {
                    Ok(()) => link.send(jobs::Msg::ToastMsg("Discord connecté".into())),
                    Err(e) => link.send(jobs::Msg::ToastMsg(format!("Discord: {e}"))),
                });
            }
            WowAct::DiscordDisconnect => {
                util::thread("discord-disc", || {
                    let _ = wowisland_wow::discord::disconnect();
                });
            }
            WowAct::ClaudeSend => {
                let prompt = self.st.draft(Field::ClaudePrompt).trim().to_string();
                if prompt.is_empty() {
                    return;
                }
                self.st.drafts.insert(Field::ClaudePrompt, TextBox::default());
                self.st.wow.claude_messages.push(ClaudeChatMsg { user: true, text: prompt.clone(), tool: None });
                self.st.wow.claude_streaming = true;
                self.dirty |= topic::EDIT | topic::WOW | topic::TOP;
                util::thread("claude-send", move || {
                    if let Err(e) = wowisland_wow::claude::send(prompt) {
                        link.send(jobs::Msg::Wow(wowisland_wow::WowEvent::Claude(serde_json::json!({ "type": "error", "message": e }))));
                    }
                });
            }
            WowAct::ClaudeStop => {
                wowisland_wow::claude::stop();
                self.st.wow.claude_streaming = false;
                self.dirty |= topic::WOW | topic::TOP;
            }
            WowAct::ClaudeReset => {
                wowisland_wow::claude::reset();
                self.st.wow.claude_messages.clear();
                self.st.wow.claude_streaming = false;
                self.dirty |= topic::WOW | topic::TOP;
            }
            WowAct::ClaudeLogin => util::thread("claude-login", move || {
                if let Err(e) = wowisland_wow::claude::login() {
                    link.send(jobs::Msg::ToastMsg(e));
                }
            }),
            WowAct::ClaudeAddAccount => util::thread("claude-add-acc", move || {
                match wowisland_wow::claude::add_account() {
                    Ok(()) => link.send(jobs::Msg::ClaudeAccounts(wowisland_wow::claude::accounts_usage())),
                    Err(e) => link.send(jobs::Msg::ToastMsg(e)),
                }
            }),
            WowAct::ClaudeRelogin(id) => util::thread("claude-relogin", move || {
                if let Err(e) = wowisland_wow::claude::relogin(&id) {
                    link.send(jobs::Msg::ToastMsg(e));
                }
            }),
            WowAct::ClaudeRemoveAccount(id) => {
                util::thread("claude-rm-acc", move || {
                    let _ = wowisland_wow::claude::remove_account(&id);
                    link.send(jobs::Msg::ClaudeAccounts(wowisland_wow::claude::accounts_usage()));
                });
                self.after(Tick::Limits, 1200);
            }
            WowAct::ClaudeSaveDir => {
                let dir = self.st.draft(Field::ClaudeDir).trim().to_string();
                let _ = wowisland_wow::config::update(|c| c.claude_dir = dir);
                wowisland_wow::claude::reset();
                self.st.wow.claude_status = wowisland_wow::claude::status();
                self.dirty |= topic::WOW | topic::VIEW;
            }
            WowAct::GeminiAddAccount => {
                util::thread("gemini-add-acc", move || match wowisland_wow::gemini::add_account() {
                    Ok(()) => link.send(jobs::Msg::GeminiAccounts(wowisland_wow::gemini::accounts_usage())),
                    Err(e) => link.send(jobs::Msg::ToastMsg(e)),
                });
                self.after(Tick::Limits, 1500);
            }
            WowAct::GeminiRelogin(id) => {
                util::thread("gemini-relogin", move || match wowisland_wow::gemini::relogin(&id) {
                    Ok(()) => link.send(jobs::Msg::GeminiAccounts(wowisland_wow::gemini::accounts_usage())),
                    Err(e) => link.send(jobs::Msg::ToastMsg(e)),
                });
                self.after(Tick::Limits, 1500);
            }
            WowAct::GeminiRemoveAccount(id) => {
                util::thread("gemini-rm-acc", move || {
                    let _ = wowisland_wow::gemini::remove_account(&id);
                    link.send(jobs::Msg::GeminiAccounts(wowisland_wow::gemini::accounts_usage()));
                });
                self.after(Tick::Limits, 1200);
            }
            WowAct::GeminiSaveOAuth => {
                let cid = self.st.draft(Field::GeminiClient).trim().to_string();
                let sec = self.st.draft(Field::GeminiSecret).trim().to_string();
                let sec_enc = if sec.is_empty() {
                    None
                } else {
                    match wowisland_wow::config::protect(&sec) {
                        Ok(enc) => Some(enc),
                        Err(e) => {
                            link.send(jobs::Msg::ToastMsg(format!("DPAPI: {e}")));
                            return;
                        }
                    }
                };
                let _ = wowisland_wow::config::update(|c| {
                    c.gemini_client_id = cid;
                    if let Some(enc) = sec_enc {
                        c.gemini_client_secret_enc = enc;
                    }
                });
                self.st.drafts.insert(Field::GeminiSecret, TextBox::default());
                link.send(jobs::Msg::ToastMsg("OAuth Google enregistré".into()));
                self.dirty |= topic::EDIT | topic::VIEW;
            }
            WowAct::LolApplyRunes => util::thread("lol-runes", move || match wowisland_wow::lol::request_apply_runes() {
                Ok(m) | Err(m) => link.send(jobs::Msg::ToastMsg(m)),
            }),
            WowAct::GameLaunch(key) => util::thread("game-launch", move || {
                if let Err(e) = wowisland_wow::games::launch(&key) {
                    link.send(jobs::Msg::ToastMsg(e));
                }
            }),
            WowAct::IphoneRepair => util::thread("iphone-repair", move || match wowisland_wow::iphone::repair_service() {
                Ok(()) => link.send(jobs::Msg::ToastMsg("Apple Mobile Device relancé".into())),
                Err(e) => link.send(jobs::Msg::ToastMsg(e)),
            }),
            WowAct::IphoneOpenPhoneLink => util::thread("iphone-link", move || {
                if let Err(e) = wowisland_wow::iphone::open_phone_link() {
                    link.send(jobs::Msg::ToastMsg(e));
                }
            }),
            WowAct::IphoneRefreshDiag => jobs::refresh_iphone_diag(&link),
            WowAct::MullvadToggle => {
                let on = self.st.wow.mullvad.get("state").and_then(|v| v.as_str()) == Some("connected");
                util::thread("mullvad-toggle", move || {
                    if let Err(e) = wowisland_wow::mullvad::connect(!on) {
                        link.send(jobs::Msg::ToastMsg(e));
                    }
                    let st = wowisland_wow::mullvad::status_fresh();
                    link.send(jobs::Msg::Mullvad(st, None));
                });
            }
            WowAct::MullvadRefresh => {
                wowisland_wow::mullvad::invalidate();
                jobs::refresh_mullvad(&link, true);
            }
            WowAct::MullvadSetLocation(cc, city) => {
                util::thread("mullvad-loc", move || {
                    if let Err(e) = wowisland_wow::mullvad::set_location(&cc, city.as_deref()) {
                        link.send(jobs::Msg::ToastMsg(e));
                    }
                    let st = wowisland_wow::mullvad::status_fresh();
                    link.send(jobs::Msg::Mullvad(st, None));
                });
            }
            WowAct::MicMuteToggle => {
                let next = !self.st.sound.mic_muted.unwrap_or(false);
                self.st.sound.mic_muted = Some(next);
                let _ = self.to.audio.send(audio::Cmd::MicMute(next));
                self.dirty |= topic::SOUND;
            }
            WowAct::DarkThemeToggle => {
                let dark = !self.st.pal.dark;
                self.set(|c| c.look.theme = if dark { smooth_core::config::Theme::Dark } else { smooth_core::config::Theme::Light });
                util::thread("dark-theme", move || {
                    power::set_dark_theme(dark);
                });
            }
        }
    }

    fn windows_of(&self, id: &str, monitor: isize) -> Vec<isize> {
        self.st.windows_on(id, monitor).iter().map(|w| w.hwnd).collect()
    }
    /// A click on an app: start it, bring it forward, put it away, or go to its next window.
    fn app(&mut self, id: &str, monitor: isize) {
        let w = self.windows_of(id, monitor);
        let front = w.iter().position(|h| *h == self.st.active);
        let away = front.is_some_and(|i| self.st.wins.iter().any(|x| x.hwnd == w[i] && x.minimized));
        let Some(first) = w.first().copied() else {
            return self.launch(id.to_string(), false);
        };
        match front.filter(|_| !away) {
            Some(i) if w.len() == 1 => {
                self.close(false);
                self.poke(id, Poke::Dip);
                wins::minimize(w[i]);
            }
            Some(_) => {
                self.close(false);
                self.poke(id, Poke::Hop(STEP));
                // The one at the very back comes next, so clicking again goes through all of them.
                wins::activate(*w.last().unwrap());
            }
            None => {
                self.close(false);
                self.poke(id, Poke::Hop(STEP));
                wins::activate(first);
            }
        }
    }
    /// A click on something an app said: bring it forward. Unlike a click on its icon, this never puts it away.
    fn show(&mut self, id: &str) {
        // On whatever screen it is.
        let all: Vec<isize> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd).is_some_and(|o| o == id)).map(|w| w.hwnd).collect();
        let Some(w) = smooth_core::tasks::to_show(&all, self.st.active) else {
            return self.launch(id.to_string(), false);
        };
        self.close(false);
        self.poke(id, Poke::Hop(STEP));
        wins::activate(w);
    }
    fn launch(&mut self, id: String, admin: bool) {
        self.expect();
        self.close(false);
        self.starts(&id);
        util::thread("launch", move || {
            apps::launch(&id, admin);
        });
    }
    fn timer(&mut self, secs: i64, focus: bool) {
        self.st.timer = Some(Timer { total: secs, ends: Instant::now() + Duration::from_secs(secs.max(1) as u64), paused: None, focus });
        self.cancel(Tick::Second);
        self.dirty |= topic::TIMER;
        if self.panel() == Some(&What::Start) {
            self.close(true);
        }
    }
    fn dismiss(&mut self, id: u32) {
        if id != 0 {
            let _ = self.to.notes.send(notify::Cmd::Remove(id));
            self.st.notes.retain(|n| n.id != id);
        }
        if self.st.toast.as_ref().is_some_and(|t| t.note.id == id) {
            self.st.toast = None;
        }
        self.st.wow.transients.retain(|t| !matches!(&t.kind, TopTransientKind::Notif { note, .. } if note.id == id && id != 0));
        self.dirty |= topic::NOTES | topic::TOP;
    }
    fn tray_icon(&mut self, i: usize, at: At, c: tray::Click) {
        // Keyboard users can have their pointer on an entirely different monitor.
        if let (Some(t), Some(screen)) = (self.st.tray.get(i).cloned(), self.screen(at.monitor)) {
            let x = screen.m.x + (at.x * screen.scale).round() as i32;
            let y = screen.m.y + (at.y * screen.scale).round() as i32;
            // Some programs open their menu with the left button too.
            if c == tray::Click::Right || self.shown.panel.is_none() {
                self.begin_tray_menu(screen.input, t.hwnd, tray::owner_pid(&t));
            }
            tray::click(&t, c, x, y);
        }
    }
    pub fn copy(&self, t: &str) -> bool {
        // Automatic checks leave the user's clipboard alone.
        if self.run.hands_off {
            return true;
        }
        clipboard::write(self.link_host(), &clipboard::Clip::Text(t.into()))
    }
    fn todos_changed(&mut self) {
        self.unsaved.todos = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::LISTS;
    }
    fn events_changed(&mut self) {
        self.unsaved.own = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::AGENDA;
    }

    /// Enter in a field, or the button next to it.
    pub fn submit(&mut self, f: Field) {
        let text = self.st.draft(f).trim().to_string();
        let clear = |a: &mut App| {
            a.st.drafts.insert(f, TextBox::default());
            a.dirty |= topic::EDIT;
        };
        match f {
            Field::Search | Field::Filter | Field::Clips => {}
            Field::Todo | Field::Agenda => {
                let today = self.st.today();
                let Some(e) = quickadd::parse(&text, today) else { return };
                // On another day's page a day has to be named only to mean a different one.
                let day = if f == Field::Agenda && e.day == today { self.st.day } else { e.day };
                match (f, e.minutes) {
                    (Field::Todo, None) => {
                        self.st.todos.push(Todo { text: e.title, done: false, day });
                        self.todos_changed();
                    }
                    (_, m) => {
                        self.st.own.push(OwnEvent { title: e.title, start: day.at(m.unwrap_or(0)) });
                        self.events_changed();
                        if f == Field::Todo {
                            self.st.day = day;
                        }
                    }
                }
                clear(self);
            }
            Field::Timer => {
                if let Some(s) = quickadd::duration(&text) {
                    clear(self);
                    self.set_field(None);
                    self.timer(s, false);
                }
            }
            Field::WifiPassword => {
                if let Some(ssid) = self.st.wifi_ask.take() {
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, Some(self.st.draft(f).to_string())));
                }
                clear(self);
                self.set_field(None);
                self.dirty |= topic::VIEW;
            }
            Field::Town => {
                if let Some(t) = self.st.towns.first().cloned() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| c.weather.town = Some(t));
                }
            }
            Field::Calendar => {
                let url = text.replacen("webcal://", "https://", 1);
                if url.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if url.starts_with("https://") {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.feeds.calendars.contains(&url) {
                            c.feeds.calendars.push(url)
                        }
                    });
                }
            }
            Field::Limits => {
                // Explorer copies paths in quotes.
                let from = text.trim().trim_matches('"').to_string();
                if from.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if from.starts_with("https://") || std::path::Path::new(&from).is_file() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.ai.sources.contains(&from) {
                            c.ai.sources.push(from)
                        }
                    });
                } else if !from.is_empty() {
                    self.say(tr("There is no such file"), &from);
                }
            }
            Field::Name | Field::Font | Field::Github => self.set_field(None),
            Field::Accent => {
                let hex = format!("#{}", text.trim().trim_start_matches('#').to_lowercase());
                if smooth_core::color::Color::parse(&hex).is_some() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| c.look.accent = hex);
                }
            }
            Field::Find => {}
            Field::ClaudePrompt => self.wow_act(WowAct::ClaudeSend, self.keyboard()),
            Field::GrabUrl => self.wow_act(WowAct::GrabProbe(self.st.draft(Field::GrabUrl).to_string()), self.keyboard()),
            Field::GrabCutStart | Field::GrabCutEnd => self.wow_act(WowAct::GrabRunProbed, self.keyboard()),
            Field::GmailPass => self.wow_act(WowAct::GmailAdd, self.keyboard()),
            Field::ClaudeDir => self.wow_act(WowAct::ClaudeSaveDir, self.keyboard()),
            Field::SpotifyClient => self.wow_act(WowAct::SpotifyConnect, self.keyboard()),
            Field::DiscordSecret => self.wow_act(WowAct::DiscordConnect, self.keyboard()),
            Field::GeminiClient | Field::GeminiSecret => self.wow_act(WowAct::GeminiSaveOAuth, self.keyboard()),
            Field::MullvadFilter | Field::GmailEmail | Field::DiscordClient | Field::MusicFilter => {}
        }
    }
    /// Fields that hold a setting take effect when they are left.
    pub fn commit_field(&mut self) {
        let Some(f) = self.st.field else { return };
        let t = self.st.draft(f).trim().to_string();
        match f {
            Field::Name => self.set(|c| c.general.name = t),
            Field::Font => self.set(|c| c.look.font = t),
            Field::Github => {
                // A pasted address of the profile is fine too.
                let name = t.trim_end_matches('/').rsplit(['/', '@']).next().unwrap_or("").to_string();
                self.set(|c| c.feeds.github = name)
            }
            _ => {}
        }
    }

    /// The colour under the pointer, and the click that takes it.
    pub fn picked(&mut self, p: Option<(smooth_core::color::Color, i32, i32, bool)>) {
        self.shown.picker = None;
        self.dirty |= topic::VIEW;
        let Some((c, x, y, taken)) = p else { return };
        let hex = c.hex();
        if taken {
            self.copy(&hex);
            self.keep(StashKind::Text(hex.clone()));
            self.say(tr("Copied"), &hex);
        } else {
            self.cursor_tip(hex, x, y);
        }
    }

    /// To-dos ticked off before today have done their duty.
    pub fn tidy(&mut self) {
        let today = self.st.today();
        self.st.todos.retain(|t| !(t.done && t.day < today));
        let old = self.st.now - 90 * 86400;
        self.st.own.retain(|e| e.start > old);
    }
}

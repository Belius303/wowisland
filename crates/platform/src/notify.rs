//! Notifications that other apps show (including iPhone via Phone Link / Mobile connecté).
use crate::sqlite::Db;
use crate::Post;
use smooth_core::toast::{face, link, places, Face};
use std::collections::{HashMap, HashSet};
use std::ffi::CStr;
use std::path::Path;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::Duration;
use windows::core::*;
use windows::UI::Notifications::Management::*;
use windows::UI::Notifications::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub id: u32,
    pub app: String,
    pub aumid: String,
    pub title: String,
    pub body: String,
    /// Seconds since 1970, UTC.
    pub at: i64,
    pub face: Option<Face>,
    /// Where a click leads, when the notification says so itself.
    pub link: Option<String>,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Windows does not let us read them.
    Denied,
    /// Everything there is, and which of it is new.
    All(Vec<Note>, Vec<u32>),
}
#[derive(Clone, Copy, Debug)]
pub enum Cmd {
    Look,
    Remove(u32),
    Clear,
}

fn is_phone_link(aumid: &str, app: &str) -> bool {
    let al = aumid.to_lowercase();
    let apl = app.to_lowercase();
    al.contains("yourphone") || apl.contains("phone link") || apl.contains("lien avec") || apl.contains("mobile connect")
}

/// What the texts of a notification mean: app, title and body. They are taken with their places, because Phone
/// Link sends `[iPhone app, sender, message]` and leaves the first one empty at times.
fn words(phone: bool, app: String, raw: Vec<String>) -> (String, String, String) {
    if phone {
        if let Some(p) = parse_phone_link_lines(&raw) {
            return p;
        }
    }
    let mut l: Vec<String> = raw.into_iter().filter(|t| !t.is_empty()).collect();
    let title = if l.is_empty() { String::new() } else { l.remove(0) };
    (if phone { "iPhone".into() } else { app }, title, l.join("\n"))
}
/// `None` when it says nothing next to the name of the app.
fn parse_phone_link_lines(raw: &[String]) -> Option<(String, String, String)> {
    let (app, rest) = raw.split_first()?;
    let app = if app.trim().is_empty() { "iPhone".to_string() } else { app.trim().to_string() };
    let rest: Vec<&str> = rest.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
    match rest[..] {
        [] => None,
        [one] => Some((app.clone(), app, one.to_string())),
        [title, ref body @ ..] => Some((app, title.to_string(), body.join("\n"))),
    }
}

/// Merge `wpndatabase.db` results (which carry contact face photos & click links) with live WinRT
/// `UserNotificationListener` fallback entries. Crucial when `ShowInActionCenter = 0` (island-only mode),
/// because Windows delivers those toasts in RAM without writing rows to `wpndatabase.db`.
fn merge_notes(db_notes: Vec<Note>, live_fallback: Vec<Note>) -> Vec<Note> {
    let mut out: Vec<Note> = db_notes.into_iter().filter(|n| !n.title.is_empty() || !n.body.is_empty()).collect();
    for live in live_fallback {
        if live.title.is_empty() && live.body.is_empty() {
            continue;
        }
        if !out.iter().any(|n| n.id == live.id) {
            out.push(live);
        }
    }
    out
}

/// Read them from the list that Windows itself keeps. The official way to the words of a notification brings
/// some builds of Windows 11 down, along with whoever asked, as soon as there are three of them. It also leaves
/// out the pictures. `None` when the list cannot be read or looks different than expected. `known` are those
/// from the last time.
fn read(ids: &[u32], known: &[Note]) -> Option<Vec<Note>> {
    const ONE: &CStr = c"SELECT n.Payload, h.PrimaryId, n.ArrivalTime FROM Notification n JOIN NotificationHandler h ON h.RecordId = n.HandlerId WHERE n.Id = ?1 ORDER BY n.ArrivalTime DESC LIMIT 1";
    let dir = std::env::var_os("LOCALAPPDATA")?;
    let db = Db::open(&Path::new(&dir).join(r"Microsoft\Windows\Notifications\wpndatabase.db"))?;
    let mut out = vec![];
    for id in ids {
        let Some([xml, sender, at]) = db.rows(ONE, *id as i64)?.pop().and_then(|r| <[String; 3]>::try_from(r).ok()) else { continue };
        let phone = is_phone_link(&sender, "");
        // The name of an iPhone app comes with each message, and it is not worth asking Windows for.
        let sent_by = if phone { String::new() } else { known.iter().find(|n| n.aumid == sender).map_or_else(|| crate::apps::sender_name(&sender), |n| n.app.clone()) };
        let (app, title, body) = words(phone, sent_by, places(&xml));
        out.push(Note {
            id: *id,
            app,
            aumid: sender,
            title,
            body,
            at: at.parse::<i64>().unwrap_or(0) / 10_000_000 - 11_644_473_600,
            face: face(&xml),
            link: link(&xml),
        });
    }
    Some(out)
}

/// The official WinRT way — used as per-ID fallback for live/transient toasts (e.g. Phone Link with
/// `ShowInActionCenter = 0` that never appear in `wpndatabase.db`).
fn ask(n: &UserNotification) -> Result<Note> {
    let info = n.AppInfo().ok();
    let app_name = info.as_ref().and_then(|i| i.DisplayInfo().ok()?.DisplayName().ok()).map(|s| s.to_string()).unwrap_or_default();
    let aumid = info.and_then(|i| i.AppUserModelId().ok()).map(|s| s.to_string()).unwrap_or_default();

    let visual = n.Notification()?.Visual()?;
    let raw: Vec<String> = if let Ok(binding) = KnownNotificationBindings::ToastGeneric().and_then(|k| visual.GetBinding(&k)) {
        let elems = binding.GetTextElements()?;
        (0..elems.Size().unwrap_or(0))
            .map(|i| elems.GetAt(i).and_then(|e| e.Text()).map(|t| t.to_string().trim().to_string()).unwrap_or_default())
            .collect()
    } else {
        let mut v = vec![];
        for b in visual.Bindings()? {
            for t in b.GetTextElements()? {
                v.push(t.Text()?.to_string().trim().to_string());
            }
        }
        v
    };

    let (app, title, body) = words(is_phone_link(&aumid, &app_name), app_name, raw);
    Ok(Note {
        id: n.Id()?,
        app,
        aumid,
        title,
        body,
        at: n.CreationTime()?.UniversalTime / 10_000_000 - 11_644_473_600,
        face: None,
        link: None,
    })
}

/// How often to look for the words of a notification before giving up on it.
const TRIES: u32 = 15;

pub fn start(post: Post<Event>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    crate::util::thread("notifications", move || {
        let Ok(mut l) = UserNotificationListener::Current() else { return post(Event::Denied) };
        let allowed = |s: Result<UserNotificationListenerAccessStatus>| s.is_ok_and(|s| s == UserNotificationListenerAccessStatus::Allowed);
        if !allowed(l.GetAccessStatus()) && !allowed(l.RequestAccessAsync().and_then(|a| a.join())) {
            post(Event::Denied);
        }
        let mut last: Vec<Note> = vec![];
        let mut looked: Vec<u32> = vec![];
        let mut seen: Option<HashSet<u32>> = None;
        // Those whose words were not there yet, and how often we looked. Windows lists some before it knows them.
        let mut blank: HashMap<u32, u32> = HashMap::new();
        let mut fails: u32 = 0;
        loop {
            // The change event only works for packaged apps, so ask again and again. Phone Link takes some of
            // its own back within a second.
            match rx.recv_timeout(Duration::from_millis(400)) {
                Ok(Cmd::Remove(id)) => {
                    let _ = l.RemoveNotification(id);
                }
                Ok(Cmd::Clear) => {
                    let _ = l.ClearNotifications();
                }
                Ok(Cmd::Look) | Err(RecvTimeoutError::Timeout) => {}
                Err(_) => break,
            }
            if !allowed(l.GetAccessStatus()) {
                continue;
            }
            let list = match l.GetNotificationsAsync(NotificationKinds::Toast).and_then(|a| a.join()) {
                Ok(v) => {
                    fails = 0;
                    v
                }
                Err(_) => {
                    fails += 1;
                    if fails % 5 == 0 {
                        if let Ok(new_l) = UserNotificationListener::Current() {
                            l = new_l;
                        }
                    }
                    continue;
                }
            };
            let items: Vec<(u32, UserNotification)> = (&list).into_iter().filter_map(|n| Some((n.Id().ok()?, n))).collect();
            let ids: Vec<u32> = items.iter().map(|(id, _)| *id).collect();
            if seen.is_some() && blank.is_empty() && ids.len() == looked.len() && ids.iter().all(|i| looked.contains(i)) {
                continue;
            }
            let db_notes = read(&ids, &last).unwrap_or_default();
            let db_ok_ids: HashSet<u32> = db_notes
                .iter()
                .filter(|n| !n.title.is_empty() || !n.body.is_empty())
                .map(|n| n.id)
                .collect();
            // Per-ID live fallback: catches iOS / Phone Link toasts delivered with ShowInActionCenter=0.
            let mut live_fallback = vec![];
            for (id, notif) in &items {
                if !db_ok_ids.contains(id) {
                    if let Ok(note) = ask(notif) {
                        live_fallback.push(note);
                    }
                }
            }
            let mut now = merge_notes(db_notes, live_fallback);
            now.sort_by_key(|n| std::cmp::Reverse(n.at));
            let now_ids: HashSet<u32> = now.iter().map(|n| n.id).collect();
            blank = ids.iter().filter(|i| !now_ids.contains(i)).map(|i| (*i, blank.get(i).map_or(1, |n| n + 1))).filter(|(_, n)| *n < TRIES).collect();
            // What was there before we started is not news. Something new is, once it can be read.
            let new = seen.as_ref().map_or(vec![], |s| now_ids.difference(s).copied().collect());
            match &mut seen {
                Some(s) => {
                    s.retain(|i| ids.contains(i));
                    s.extend(now_ids);
                }
                None => seen = Some(ids.iter().copied().collect()),
            }
            looked = ids;
            if now != last || !new.is_empty() {
                last = now.clone();
                post(Event::All(now, new));
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_phone_link_positional_lines() {
        let wa = vec!["WhatsApp".into(), "Maman".into(), "Tu arrives ?".into()];
        assert_eq!(parse_phone_link_lines(&wa), Some(("WhatsApp".into(), "Maman".into(), "Tu arrives ?".into())));

        let single = vec!["Messages".into(), "Votre code est 482910".into()];
        assert_eq!(parse_phone_link_lines(&single), Some(("Messages".into(), "Messages".into(), "Votre code est 482910".into())));

        let empty_app = vec!["".into(), "Leo".into(), "Salut".into()];
        assert_eq!(parse_phone_link_lines(&empty_app), Some(("iPhone".into(), "Leo".into(), "Salut".into())));

        assert!(parse_phone_link_lines(&["OnlyOne".into()]).is_none());
        let xml = "<toast><visual><binding><text></text><text>Leo</text><text>Salut</text></binding></visual></toast>";
        assert_eq!(words(true, String::new(), places(xml)), ("iPhone".into(), "Leo".into(), "Salut".into()));
        assert_eq!(words(false, "Discord".into(), places(xml)), ("Discord".into(), "Leo".into(), "Salut".into()));
    }

    #[test]
    fn merges_db_and_live_listener_fallback() {
        let db = vec![Note {
            id: 100,
            app: "Discord".into(),
            aumid: "com.squirrel.Discord.Discord".into(),
            title: "Alex".into(),
            body: "yo".into(),
            at: 10,
            face: Some(Face { path: "avatar.png".into(), round: true }),
            link: None,
        }];
        let live = vec![
            // Duplicate of DB entry without face -> must NOT overwrite DB entry!
            Note {
                id: 100,
                app: "Discord".into(),
                aumid: "com.squirrel.Discord.Discord".into(),
                title: "Alex".into(),
                body: "yo".into(),
                at: 10,
                face: None,
                link: None,
            },
            // iOS Phone Link toast missing from wpndatabase.db due to ShowInActionCenter=0 -> MUST be kept!
            Note {
                id: 9001,
                app: "WhatsApp".into(),
                aumid: "Microsoft.YourPhone_8wekyb3d8bbwe!YourPhoneNotifications_net.whatsapp.WhatsApp".into(),
                title: "Maman".into(),
                body: "Tu arrives ?".into(),
                at: 20,
                face: None,
                link: None,
            },
        ];
        let merged = merge_notes(db, live);
        assert_eq!(merged.len(), 2);
        assert!(merged.iter().find(|n| n.id == 100).unwrap().face.is_some());
        let ios = merged.iter().find(|n| n.id == 9001).unwrap();
        assert_eq!(ios.app, "WhatsApp");
        assert_eq!(ios.title, "Maman");
    }

    /// Who has notifications waiting, and where their words can be read. Prints none of the words.
    /// `WATCH=60 cargo test -p smooth-platform --lib where_the_words_are -- --ignored --nocapture`
    #[test]
    #[ignore = "looks at this very PC"]
    fn where_the_words_are() {
        let l = UserNotificationListener::Current().unwrap();
        let end = std::time::Instant::now() + Duration::from_secs(std::env::var("WATCH").ok().and_then(|s| s.parse().ok()).unwrap_or(0));
        let mut seen: HashSet<u32> = HashSet::new();
        let long = |n: &Note| (n.app.clone(), n.title.chars().count(), n.body.chars().count());
        loop {
            let v = l.GetNotificationsAsync(NotificationKinds::Toast).and_then(|a| a.join()).unwrap();
            let items: Vec<UserNotification> = (&v).into_iter().collect();
            let now: HashSet<u32> = items.iter().filter_map(|n| n.Id().ok()).collect();
            for gone in seen.difference(&now) {
                println!("GONE {gone}");
            }
            for n in &items {
                let id = n.Id().unwrap();
                if seen.contains(&id) {
                    continue;
                }
                let aumid = n.AppInfo().and_then(|i| i.AppUserModelId()).map(|s| s.to_string());
                let db = read(&[id], &[]).map(|v| v.iter().map(long).collect::<Vec<_>>());
                let asked = ask(n).map(|n| long(&n)).map_err(|e| e.to_string());
                println!("ID {id} from {aumid:?}\n   db    {db:?}\n   asked {asked:?}");
            }
            seen = now;
            if std::time::Instant::now() >= end {
                break;
            }
            std::thread::sleep(Duration::from_millis(300));
        }
    }

    #[test]
    fn listener_access_status() {
        let l = UserNotificationListener::Current().expect("UserNotificationListener");
        let status = l.GetAccessStatus().expect("GetAccessStatus");
        let count = l.GetNotificationsAsync(NotificationKinds::Toast).and_then(|a| a.join()).map(|v| v.Size().unwrap_or(0)).unwrap_or(0);
        println!("LISTENER status={status:?} toasts={count}");
    }
}

//! Les applis de l'iPhone derrière les notifications de Mobile connecté : leur identifiant, leur nom, leur logo.
//!
//! Mobile connecté donne à chaque appli son propre expéditeur Windows
//! (« Microsoft.YourPhone_…!YourPhoneNotifications_net.whatsapp.WhatsApp ») et garde les logos dans
//! `TempState\app_icons`. Ce qui n'y est pas encore vient de l'App Store (seul l'identifiant ou le nom de
//! l'appli est envoyé) et reste dans `phone_icons`.

use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Duration;

static MISSED: once_cell::sync::Lazy<parking_lot::Mutex<HashSet<String>>> = once_cell::sync::Lazy::new(Default::default);

/// Une notification relayée par Mobile connecté ?
pub fn is_phone(aumid: &str) -> bool {
    aumid.to_lowercase().contains("yourphone")
}
/// L'identifiant iOS de l'appli, lu dans l'expéditeur Windows.
pub fn bundle(aumid: &str) -> Option<&str> {
    const MARK: &str = "YourPhoneNotifications_";
    let b = &aumid[aumid.find(MARK)? + MARK.len()..];
    (b.contains('.') && b.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))).then_some(b)
}
/// Le nom d'une appli courante d'après son identifiant.
pub fn name(bundle: &str) -> Option<&'static str> {
    KNOWN.iter().find(|(_, b)| b.eq_ignore_ascii_case(bundle)).map(|(n, _)| *n)
}
/// Clé sous laquelle l'île demande le logo.
pub fn icon_key(aumid: &str, app: &str) -> String {
    format!("phone:{}|{app}", bundle(aumid).unwrap_or_default())
}

fn squash(app: &str) -> String {
    app.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Le logo (JPEG/PNG) pour une clé de [`icon_key`] sans son préfixe. Lent : fichiers, puis réseau.
pub fn icon(key: &str) -> Option<Vec<u8>> {
    let (bundle, app) = key.split_once('|').unwrap_or(("", key));
    let name = squash(app);
    let bundle = if bundle.is_empty() { KNOWN.iter().find(|(n, _)| squash(n) == name).map_or("", |(_, b)| *b) } else { bundle };
    from_phone_link(bundle, &name).or_else(|| from_store(bundle, app))
}

fn from_phone_link(bundle: &str, name: &str) -> Option<Vec<u8>> {
    let dir = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"Packages\Microsoft.YourPhone_8wekyb3d8bbwe\TempState\app_icons");
    let files: Vec<(String, PathBuf)> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|e| Some((e.file_name().to_string_lossy().to_lowercase().strip_prefix("app_icon_")?.to_string(), e.path())))
        .collect();
    std::fs::read(pick(&files, &bundle.to_lowercase(), name)?).ok()
}
/// « net.whatsapp.whatsapp_1.0.jpg » par identifiant exact, sinon par une partie qui est le nom même de l'appli.
fn pick<'a>(files: &'a [(String, PathBuf)], bundle: &str, name: &str) -> Option<&'a PathBuf> {
    let bare = |f: &str| f.trim_end_matches(".jpg").trim_end_matches(".png").trim_end_matches("1.0").trim_end_matches('_').to_string();
    if !bundle.is_empty() {
        return files.iter().find(|(f, _)| bare(f) == bundle).map(|f| &f.1);
    }
    files.iter().find(|(f, _)| name.len() >= 3 && bare(f).split('.').any(|part| part == name)).map(|f| &f.1)
}

fn from_store(bundle: &str, app: &str) -> Option<Vec<u8>> {
    let known = name(bundle);
    let key = match squash(app) {
        k if k.is_empty() || k == "iphone" => squash(known.unwrap_or(bundle)),
        k => k,
    };
    if key.is_empty() {
        return None;
    }
    let dir = crate::config::dir().join("phone_icons");
    let file = dir.join(format!("{key}.jpg"));
    if let Ok(b) = std::fs::read(&file) {
        return Some(b);
    }
    if let Some(b) = known.and_then(|n| std::fs::read(dir.join(format!("{}.jpg", squash(n)))).ok()) {
        return Some(b);
    }
    if MISSED.lock().contains(&key) {
        return None;
    }
    let found = fetch(bundle, app, &key);
    match &found {
        Some(b) => {
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(&file, b);
        }
        None => {
            MISSED.lock().insert(key);
        }
    }
    found
}

fn fetch(bundle: &str, app: &str, key: &str) -> Option<Vec<u8>> {
    use serde_json::Value;
    let agent = crate::http();
    let ask = |url: String| -> Vec<Value> {
        let v = agent.get(&url).timeout(Duration::from_secs(5)).call().ok().and_then(|r| r.into_json::<Value>().ok());
        v.and_then(|v| v.get("results").and_then(|r| r.as_array()).cloned()).unwrap_or_default()
    };
    let mut list = if bundle.is_empty() { vec![] } else { ask(format!("https://itunes.apple.com/lookup?bundleId={bundle}&country=fr")) };
    // Messages, Téléphone… ne sont pas sur l'App Store : une recherche par nom trouverait une autre appli.
    if list.is_empty() && !bundle.starts_with("com.apple.") && !app.is_empty() {
        let term: String = app.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '+' }).collect();
        list = ask(format!("https://itunes.apple.com/search?term={term}&entity=software&country=fr&limit=6"));
        let named = |r: &Value| squash(r.get("trackName").and_then(|v| v.as_str()).unwrap_or_default());
        let best = list.iter().position(|r| named(r) == key).or_else(|| list.iter().position(|r| named(r).starts_with(key)));
        list = best.map(|i| vec![list.swap_remove(i)]).unwrap_or_default();
    }
    let r = list.first()?;
    let art = r.get("artworkUrl512").or_else(|| r.get("artworkUrl100"))?.as_str()?.replace("512x512bb", "256x256bb");
    let mut b = Vec::new();
    let resp = agent.get(&art).timeout(Duration::from_secs(8)).call().ok()?;
    std::io::Read::read_to_end(&mut std::io::Read::take(resp.into_reader(), 2 << 20), &mut b).ok()?;
    (b.len() > 200).then_some(b)
}

/// Nom affiché → identifiant iOS. Quand un identifiant a plusieurs noms, le premier est celui qu'on montre.
const KNOWN: &[(&str, &str)] = &[
    ("Instagram", "com.burbn.instagram"),
    ("Snapchat", "com.toyopagroup.picaboo"),
    ("WhatsApp", "net.whatsapp.WhatsApp"),
    ("WhatsApp Business", "net.whatsapp.WhatsAppSMB"),
    ("Messages", "com.apple.MobileSMS"),
    ("iMessage", "com.apple.MobileSMS"),
    ("Téléphone", "com.apple.mobilephone"),
    ("Telephone", "com.apple.mobilephone"),
    ("Phone", "com.apple.mobilephone"),
    ("FaceTime", "com.apple.facetime"),
    ("Mail", "com.apple.mobilemail"),
    ("Réglages", "com.apple.Preferences"),
    ("TestFlight", "com.apple.TestFlight"),
    ("Discord", "com.hammerandchisel.discord"),
    ("Messenger", "com.facebook.Messenger"),
    ("Facebook", "com.facebook.Facebook"),
    ("Telegram", "ph.telegra.Telegraph"),
    ("TikTok", "com.zhiliaoapp.musically"),
    ("X", "com.atebits.Tweetie2"),
    ("Twitter", "com.atebits.Tweetie2"),
    ("Gmail", "com.google.Gmail"),
    ("YouTube", "com.google.ios.youtube"),
    ("Signal", "org.whispersystems.signal"),
    ("Twitch", "tv.twitch"),
    ("Spotify", "com.spotify.client"),
    ("Teams", "com.microsoft.skype.teams"),
    ("Outlook", "com.microsoft.Office.Outlook"),
    ("Reddit", "com.reddit.Reddit"),
    ("BeReal", "AlexisBarreyat.BeReal"),
    ("Threads", "com.burbn.barcelona"),
    ("LinkedIn", "com.linkedin.LinkedIn"),
    ("Netflix", "com.netflix.Netflix"),
    ("Uber Eats", "com.ubercab.UberEats"),
    ("Uber", "com.ubercab.UberClient"),
    ("inDrive", "ru.inDriver-ru"),
    ("Glovo", "com.glovo.glovo"),
    ("Revolut", "com.revolut.revolut"),
    ("Skrill", "com.skrill.ios.SkrillPayments"),
    ("Vinted", "fr.vinted"),
    ("leboncoin", "fr.leboncoin"),
    ("ChatGPT", "com.openai.chat"),
    ("Pinterest", "pinterest"),
    ("Tinder", "com.cardify.tinder"),
    ("Plato", "com.platoapp.Plato"),
    ("Steam", "com.valvesoftware.Steam"),
    ("Amazon", "com.amazon.Amazon"),
    ("PayPal", "com.yourcompany.PPClient"),
    ("Google Maps", "com.google.Maps"),
    ("Maps", "com.google.Maps"),
    ("Waze", "com.waze.iphone"),
    ("Duolingo", "com.duolingo.DuolingoMobile"),
    ("Chrome", "com.google.chrome.ios"),
    ("Skype", "com.skype.skype"),
    ("Airbnb", "com.airbnb.app"),
    ("Shazam", "com.shazam.Shazam"),
    ("Deezer", "com.deezer.Deezer"),
    ("Prime Video", "com.amazon.aiv.AIVApp"),
    ("Disney+", "com.disney.disneyplus"),
    ("Binance", "com.czzhao.binance"),
    ("Lydia", "com.lydia-app"),
    ("Photos", "com.apple.mobileslideshow"),
    ("Notes", "com.apple.mobilenotes"),
    ("App Store", "com.apple.AppStore"),
    ("Rappels", "com.apple.reminders"),
    ("Calendrier", "com.apple.mobilecal"),
    ("Horloge", "com.apple.mobiletimer"),
];

#[cfg(test)]
mod tests {
    use super::*;

    const WHATSAPP: &str = "Microsoft.YourPhone_8wekyb3d8bbwe!YourPhoneNotifications_net.whatsapp.WhatsApp";

    #[test]
    fn knows_the_app_from_its_windows_sender() {
        assert!(is_phone(WHATSAPP));
        assert_eq!(bundle(WHATSAPP), Some("net.whatsapp.WhatsApp"));
        assert_eq!(bundle(WHATSAPP).and_then(name), Some("WhatsApp"));
        assert_eq!(bundle("Microsoft.YourPhone_8wekyb3d8bbwe!YourPhoneNotifications_5739770d-940d-41d8-a066"), None);
        assert_eq!(bundle("Microsoft.YourPhone_8wekyb3d8bbwe!App"), None);
        assert_eq!(name("com.apple.mobilephone"), Some("Téléphone"));
        assert_eq!(icon_key(WHATSAPP, "WhatsApp"), "phone:net.whatsapp.WhatsApp|WhatsApp");
    }

    #[test]
    fn picks_the_right_logo() {
        let files: Vec<(String, PathBuf)> = ["com.google.gmail1.0.jpg", "com.google.gmail_1.0.jpg", "net.whatsapp.whatsappsmb_1.0.jpg", "net.whatsapp.whatsapp_1.0.jpg"].map(|f| (f.to_string(), PathBuf::from(f))).into();
        assert_eq!(pick(&files, "net.whatsapp.whatsapp", "whatsapp"), Some(&PathBuf::from("net.whatsapp.whatsapp_1.0.jpg")));
        assert_eq!(pick(&files, "com.google.gmail", ""), Some(&PathBuf::from("com.google.gmail1.0.jpg")));
        assert_eq!(pick(&files, "", "gmail"), Some(&PathBuf::from("com.google.gmail1.0.jpg")));
        assert_eq!(pick(&files, "com.burbn.instagram", "gmail"), None);
    }
}

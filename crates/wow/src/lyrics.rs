//! Paroles synchronisées multi-sources (LRCLIB + NetEase Cloud Music) avec nettoyage avancé
//! (YouTube Music, SoundCloud, Spotify, Apple Music, fichiers locaux, CJK, arabe, français…)
//! et cache disque persistant LRU (~/.dynamicisland/lyrics_cache.json).

use once_cell::sync::Lazy;
use parking_lot::Mutex;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::time::Duration;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Line {
    /// secondes (0.0 si non synchronisé)
    pub t: f64,
    pub text: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct LyricsResult {
    pub lines: Vec<Line>,
    /// true = horodatage LRC réel ; false = paroles brutes (affichage étendu uniquement)
    pub synced: bool,
    pub source: String,
}

#[derive(Serialize, Deserialize, Default)]
struct DiskCache {
    order: Vec<String>,
    items: HashMap<String, LyricsResult>,
}

const MAX_DISK_CACHE: usize = 250;

static MEM_CACHE: Lazy<Mutex<HashMap<String, Option<LyricsResult>>>> = Lazy::new(Default::default);
static DISK_LOADED: Lazy<Mutex<bool>> = Lazy::new(|| Mutex::new(false));
static DISK_CACHE: Lazy<Mutex<DiskCache>> = Lazy::new(Default::default);

static RE_INLINE_TAG: Lazy<Regex> = Lazy::new(|| Regex::new(r"<\d{1,3}:\d{2}(?:[.,]\d{1,3})?>").unwrap());
static RE_NOISE_BRACKETS: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\s*[\(\[【「（][^)\]】」）]*(?:official|video|audio|lyric|mv|m/v|hd|4k|hq|visualizer|visualiser|remaster|live|acoustic|explicit|clean|version|edit|radio|feat\.?|ft\.?|prod\.?|clip|paroles|sub|eng|fr|jp|kr|ar|topic|vevo)[^)\]】」）]*[\)\]】」）]").unwrap()
});
static RE_FEAT_TAIL: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\s+(?:feat\.?|ft\.?|featuring|with|prod\.?\s*by)\s+.+$").unwrap()
});
static RE_SPACES: Lazy<Regex> = Lazy::new(|| Regex::new(r"\s{2,}").unwrap());

fn cache_path() -> std::path::PathBuf {
    crate::config::dir().join("lyrics_cache.json")
}

fn ensure_disk_loaded() {
    let mut loaded = DISK_LOADED.lock();
    if *loaded {
        return;
    }
    *loaded = true;
    if let Ok(s) = std::fs::read_to_string(cache_path()) {
        if let Ok(dc) = serde_json::from_str::<DiskCache>(&s) {
            *DISK_CACHE.lock() = dc;
        }
    }
}

fn save_disk(key: &str, res: &LyricsResult) {
    let mut dc = DISK_CACHE.lock();
    dc.order.retain(|k| k != key);
    dc.order.push(key.to_string());
    dc.items.insert(key.to_string(), res.clone());
    while dc.order.len() > MAX_DISK_CACHE {
        let old = dc.order.remove(0);
        dc.items.remove(&old);
    }
    if let Ok(json) = serde_json::to_string(&*dc) {
        let p = cache_path();
        let tmp = p.with_extension("json.tmp");
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(&tmp, &p);
        }
    }
}

/// Return the active lyric line index and text for the given playback position (seconds).
pub fn current_line(res: &LyricsResult, pos_secs: f64) -> Option<(usize, &str)> {
    if !res.synced || res.lines.is_empty() {
        return None;
    }
    let mut best = None;
    for (i, l) in res.lines.iter().enumerate() {
        if l.t <= pos_secs + 0.15 {
            if !l.text.trim().is_empty() {
                best = Some((i, l.text.as_str()));
            }
        } else {
            break;
        }
    }
    best
}

pub fn get(artist: &str, title: &str, album: &str, duration: f64) -> Option<LyricsResult> {
    let key = format!("{}|{}", artist.trim().to_lowercase(), title.trim().to_lowercase());
    if let Some(v) = MEM_CACHE.lock().get(&key) {
        return v.clone();
    }
    ensure_disk_loaded();
    if let Some(v) = DISK_CACHE.lock().items.get(&key).cloned() {
        MEM_CACHE.lock().insert(key, Some(v.clone()));
        return Some(v);
    }

    let r = fetch(artist, title, album, duration);
    if let Some(ref found) = r {
        save_disk(&key, found);
    }
    let mut c = MEM_CACHE.lock();
    if c.len() > 300 {
        c.clear();
    }
    c.insert(key, r.clone());
    r
}

fn fetch(artist: &str, title: &str, album: &str, duration: f64) -> Option<LyricsResult> {
    let clean_a = clean_artist(artist);
    let clean_t = clean_title(title);

    // Construit les paires candidates (titre, artiste) : gère aussi « Artiste - Titre » venant de YouTube / SoundCloud
    let mut pairs: Vec<(String, String)> = Vec::new();
    let push_pair = |list: &mut Vec<(String, String)>, t: String, a: String| {
        let t = t.trim().to_string();
        let a = a.trim().to_string();
        if !t.is_empty() && !list.iter().any(|(et, ea)| et.eq_ignore_ascii_case(&t) && ea.eq_ignore_ascii_case(&a)) {
            list.push((t, a));
        }
    };

    if let Some((split_a, split_t)) = split_embedded_artist(title) {
        // Si le titre contient « Artiste - Chanson » et que l'artiste est vide ou ressemble à une chaîne YouTube générique
        if clean_a.is_empty() || is_generic_channel(artist) {
            push_pair(&mut pairs, clean_title(&split_t), clean_artist(&split_a));
        }
        push_pair(&mut pairs, clean_t.clone(), clean_a.clone());
        push_pair(&mut pairs, clean_title(&split_t), clean_artist(&split_a));
    } else {
        push_pair(&mut pairs, clean_t.clone(), clean_a.clone());
    }
    if title.trim() != clean_t || artist.trim() != clean_a {
        push_pair(&mut pairs, title.trim().to_string(), artist.trim().to_string());
    }

    // 1) LRCLIB correspondance exacte (/api/get)
    if duration > 0.0 {
        let dur_s = format!("{}", duration.round() as i64);
        if let Some(v) = lrclib_call("get", &[("track_name", title), ("artist_name", artist), ("album_name", album), ("duration", &dur_s)]) {
            if let Some(lines) = parse_lrc_field(&v) {
                return Some(LyricsResult { lines, synced: true, source: "lrclib".into() });
            }
            if v.get("instrumental").and_then(|x| x.as_bool()) == Some(true) {
                return None;
            }
        }
        if let Some((t0, a0)) = pairs.first() {
            if t0 != title || a0 != artist {
                if let Some(v) = lrclib_call("get", &[("track_name", t0), ("artist_name", a0), ("duration", &dur_s)]) {
                    if let Some(lines) = parse_lrc_field(&v) {
                        return Some(LyricsResult { lines, synced: true, source: "lrclib".into() });
                    }
                    if v.get("instrumental").and_then(|x| x.as_bool()) == Some(true) {
                        return None;
                    }
                }
            }
        }
    }

    let mut plain_fallback: Option<LyricsResult> = None;

    // 2) LRCLIB recherche structurée (track_name + artist_name) avec tolérance durée adaptée (jusqu'à 16 s pour MV/YouTube)
    for (t, a) in &pairs {
        if a.is_empty() {
            continue;
        }
        if let Some(Value::Array(list)) = lrclib_call("search", &[("track_name", t), ("artist_name", a)]) {
            if let Some(r) = pick_best_lrclib(&list, t, a, duration, true) {
                return Some(r);
            }
            if plain_fallback.is_none() {
                plain_fallback = pick_best_lrclib(&list, t, a, duration, false);
            }
        }
    }

    // 3) LRCLIB recherche libre (?q=...) : rattrape les titres inversés, romanisés ou venant du navigateur
    if let Some((t0, a0)) = pairs.first() {
        let q = if a0.is_empty() { t0.clone() } else { format!("{a0} {t0}") };
        if let Some(Value::Array(list)) = lrclib_call("search", &[("q", &q)]) {
            if let Some(r) = pick_best_lrclib(&list, t0, a0, duration, true) {
                return Some(r);
            }
            if plain_fallback.is_none() {
                plain_fallback = pick_best_lrclib(&list, t0, a0, duration, false);
            }
        }
    }

    // 4) NetEase Cloud Music : énorme catalogue LRC synchronisé (japonais / anime / coréen / arabe / français / mondial)
    for (t, a) in pairs.iter().take(2) {
        if let Some(r) = netease_fetch(t, a, duration) {
            return Some(r);
        }
    }

    // 5) Repli paroles non synchronisées (affichées proprement en vue étendue, jamais en compact)
    plain_fallback
}

fn pick_best_lrclib(list: &[Value], wanted_t: &str, wanted_a: &str, duration: f64, want_synced: bool) -> Option<LyricsResult> {
    let mut best: Option<(f64, Vec<Line>)> = None;
    for item in list {
        if item.get("instrumental").and_then(|x| x.as_bool()) == Some(true) {
            continue;
        }
        let lines = if want_synced {
            parse_lrc_field(item)?
        } else {
            parse_plain_field(item)?
        };
        let it_t = item.get("trackName").and_then(|x| x.as_str()).unwrap_or("");
        let it_a = item.get("artistName").and_then(|x| x.as_str()).unwrap_or("");
        let d = item.get("duration").and_then(|x| x.as_f64()).unwrap_or(0.0);

        let d_diff = if duration > 0.0 && d > 0.0 { (d - duration).abs() } else { 0.0 };
        // Tolérance stricte par défaut, élargie jusqu'à 16 s pour intros/outros YouTube Music
        if duration > 0.0 && d > 0.0 && d_diff > 16.0 {
            continue;
        }
        let sim_t = text_similarity(wanted_t, it_t);
        let sim_a = if wanted_a.is_empty() { 0.6 } else { text_similarity(wanted_a, it_a) };
        if sim_t < 0.35 || (!wanted_a.is_empty() && sim_a < 0.2 && sim_t < 0.75) {
            continue;
        }
        // Plus le score est élevé, meilleure est la correspondance
        let score = sim_t * 3.0 + sim_a * 2.0 - (d_diff * 0.12);
        if best.as_ref().is_none_or(|(bs, _)| score > *bs) {
            best = Some((score, lines));
        }
    }
    best.map(|(_, lines)| LyricsResult {
        lines,
        synced: want_synced,
        source: if want_synced { "lrclib".into() } else { "lrclib-plain".into() },
    })
}

fn lrclib_call(path: &str, q: &[(&str, &str)]) -> Option<Value> {
    let mut req = crate::http()
        .get(&format!("https://lrclib.net/api/{path}"))
        .timeout(Duration::from_secs(6));
    for (k, v) in q {
        if !v.is_empty() {
            req = req.query(k, v);
        }
    }
    req.call().ok()?.into_json().ok()
}

/// NetEase Cloud Music : recherche publique + récupération LRC synchronisé (très riche en J-Pop, K-Pop, Anime, Arabe, FR).
fn netease_fetch(title: &str, artist: &str, duration: f64) -> Option<LyricsResult> {
    let query = if artist.is_empty() { title.to_string() } else { format!("{title} {artist}") };
    let search: Value = crate::http()
        .get("https://music.163.com/api/search/get/web")
        .set("Referer", "https://music.163.com/")
        .query("s", &query)
        .query("type", "1")
        .query("limit", "6")
        .timeout(Duration::from_secs(6))
        .call()
        .ok()?
        .into_json()
        .ok()?;
    let songs = search.pointer("/result/songs")?.as_array()?;
    let mut best_id: Option<(f64, i64)> = None;
    for s in songs {
        let id = s.get("id").and_then(|x| x.as_i64())?;
        let name = s.get("name").and_then(|x| x.as_str()).unwrap_or("");
        let dur_s = s.get("duration").and_then(|x| x.as_f64()).unwrap_or(0.0) / 1000.0;
        let art = s
            .get("artists")
            .and_then(|x| x.as_array())
            .map(|arr| arr.iter().filter_map(|a| a.get("name").and_then(|n| n.as_str())).collect::<Vec<_>>().join(" "))
            .unwrap_or_default();
        let d_diff = if duration > 0.0 && dur_s > 0.0 { (dur_s - duration).abs() } else { 0.0 };
        if duration > 0.0 && dur_s > 0.0 && d_diff > 15.0 {
            continue;
        }
        let sim_t = text_similarity(title, name);
        let sim_a = if artist.is_empty() { 0.5 } else { text_similarity(artist, &art) };
        if sim_t < 0.4 || (!artist.is_empty() && sim_a < 0.25 && sim_t < 0.8) {
            continue;
        }
        let score = sim_t * 3.0 + sim_a * 2.0 - d_diff * 0.15;
        if best_id.as_ref().is_none_or(|(bs, _)| score > *bs) {
            best_id = Some((score, id));
        }
    }
    let (_, song_id) = best_id?;
    let lyr: Value = crate::http()
        .get("https://music.163.com/api/song/lyric")
        .set("Referer", "https://music.163.com/")
        .query("os", "pc")
        .query("id", &song_id.to_string())
        .query("lv", "-1")
        .timeout(Duration::from_secs(6))
        .call()
        .ok()?
        .into_json()
        .ok()?;
    let raw = lyr.pointer("/lrc/lyric")?.as_str()?;
    let lines = parse_lrc(raw)?;
    Some(LyricsResult { lines, synced: true, source: "netease".into() })
}

fn is_generic_channel(artist: &str) -> bool {
    let l = artist.to_lowercase();
    l.contains("vevo")
        || l.contains("records")
        || l.contains("music")
        || l.contains("lyrics")
        || l.contains("paroles")
        || l.contains("official")
        || l.contains("channel")
        || l.contains("youtube")
        || l.contains("soundcloud")
        || l.contains("colors")
        || l.contains("skyrock")
}

/// « Artist - Song Title » → Some(("Artist", "Song Title"))
fn split_embedded_artist(title: &str) -> Option<(String, String)> {
    for sep in [" - ", " – ", " — ", " ― "] {
        if let Some((a, b)) = title.split_once(sep) {
            let a = a.trim();
            let b = b.trim();
            if !a.is_empty() && !b.is_empty() && a.chars().count() <= 48 {
                return Some((a.to_string(), b.to_string()));
            }
        }
    }
    None
}

fn clean_artist(a: &str) -> String {
    let mut s = a.trim().to_string();
    for suffix in [" - Topic", " - topic", " VEVO", "VEVO", " Official", " Music"] {
        if let Some(stripped) = s.strip_suffix(suffix) {
            if !stripped.trim().is_empty() {
                s = stripped.trim().to_string();
            }
        }
    }
    // Premier artiste principal (gère aussi virgules japonaises « 、 » et « & »)
    let first = s
        .split([',', '&', ';', '、', '／'])
        .next()
        .unwrap_or(&s);
    let first = RE_FEAT_TAIL.replace(first, "");
    RE_SPACES.replace_all(first.trim(), " ").to_string()
}

/// Nettoie les suffixes YouTube/Spotify/CJK : « Señorita (Official Music Video) [HD] » → « Señorita »
fn clean_title(t: &str) -> String {
    let s = RE_NOISE_BRACKETS.replace_all(t, "");
    let s = RE_FEAT_TAIL.replace(&s, "");
    let mut s = s.trim().to_string();
    // Supprime les suffixes « - Remastered 2011 », « | Official Video », etc.
    for sep in [" | ", " // ", " - Remaster", " - Single", " - EP", " - Live", " - Acoustic", " - Radio Edit", " - Slowed", " - Sped Up"] {
        if let Some(i) = s.to_lowercase().find(&sep.to_lowercase()) {
            if i > 0 && s.is_char_boundary(i) {
                s.truncate(i);
            }
        }
    }
    // Supprime d'éventuels guillemets japonais/latins autour du titre entier
    let trimmed = s.trim().trim_matches(|c| matches!(c, '"' | '「' | '」' | '『' | '』'));
    let out = if trimmed.is_empty() { s.trim() } else { trimmed };
    RE_SPACES.replace_all(out, " ").to_string()
}

/// Similarité souple compatible Latin / Arabe / Japonais / Coréen / Chinois (0.0 .. 1.0).
fn text_similarity(a: &str, b: &str) -> f64 {
    let na = norm_cmp(a);
    let nb = norm_cmp(b);
    if na.is_empty() || nb.is_empty() {
        return 0.0;
    }
    if na == nb {
        return 1.0;
    }
    if na.contains(&nb) || nb.contains(&na) {
        let min_l = na.chars().count().min(nb.chars().count()) as f64;
        let max_l = na.chars().count().max(nb.chars().count()) as f64;
        return (min_l / max_l).max(0.75);
    }
    // Comparaison par bigrammes Unicode (marche très bien pour CJK, arabe et latin)
    let bigrams = |s: &str| -> Vec<(char, char)> {
        let cs: Vec<char> = s.chars().collect();
        if cs.len() < 2 {
            return cs.into_iter().map(|c| (c, ' ')).collect();
        }
        cs.windows(2).map(|w| (w[0], w[1])).collect()
    };
    let ba = bigrams(&na);
    let bb = bigrams(&nb);
    let mut hits = 0usize;
    let mut used = vec![false; bb.len()];
    for g in &ba {
        if let Some(idx) = bb.iter().enumerate().position(|(i, x)| !used[i] && x == g) {
            used[idx] = true;
            hits += 1;
        }
    }
    (2.0 * hits as f64) / (ba.len() + bb.len()).max(1) as f64
}

fn norm_cmp(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

fn parse_lrc_field(v: &Value) -> Option<Vec<Line>> {
    let raw = v.get("syncedLyrics")?.as_str()?;
    parse_lrc(raw)
}

fn parse_plain_field(v: &Value) -> Option<Vec<Line>> {
    let raw = v.get("plainLyrics")?.as_str()?;
    let lines: Vec<Line> = raw
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .map(|l| Line { t: 0.0, text: l.to_string() })
        .collect();
    if lines.len() >= 3 { Some(lines) } else { None }
}

fn parse_lrc(raw: &str) -> Option<Vec<Line>> {
    let mut out = vec![];
    let mut offset_sec = 0.0f64;

    for line in raw.lines() {
        let mut rest = line.trim();
        if rest.is_empty() {
            continue;
        }
        // Balise [offset:+/-ms]
        if let Some(inner) = rest.strip_prefix("[offset:").and_then(|s| s.strip_suffix(']')) {
            if let Ok(ms) = inner.trim().parse::<f64>() {
                offset_sec = ms / 1000.0;
            }
            continue;
        }
        let mut times = vec![];
        while let Some(stripped) = rest.strip_prefix('[') {
            let Some(end) = stripped.find(']') else { break };
            let tag = &stripped[..end];
            if let Some(t) = parse_time(tag) {
                times.push(t);
                rest = &stripped[end + 1..];
            } else {
                // Balise méta ([ar:...], [ti:...], [by:...]) → on ignore la ligne
                times.clear();
                break;
            }
        }
        if times.is_empty() {
            continue;
        }
        // Nettoie les timestamps mot-à-mot Enhanced LRC (<01:23.45>) qui apparaissaient bruts à l'écran
        let cleaned = RE_INLINE_TAG.replace_all(rest, "");
        let text = RE_SPACES.replace_all(cleaned.trim(), " ").to_string();
        // Filtre les crédits techniques NetEase à t <= 1s (« 作词 : ... », « 作曲 : ... »)
        if times.iter().all(|&t| t <= 1.5)
            && (text.starts_with("作词") || text.starts_with("作曲") || text.starts_with("编曲") || text.starts_with("制作人"))
        {
            continue;
        }
        for t in times {
            out.push(Line { t: (t - offset_sec).max(0.0), text: text.clone() });
        }
    }
    out.sort_by(|a, b| a.t.partial_cmp(&b.t).unwrap_or(std::cmp::Ordering::Equal));
    if out.iter().filter(|l| !l.text.is_empty()).count() < 2 {
        return None;
    }
    Some(out)
}

fn parse_time(s: &str) -> Option<f64> {
    let (m, rest) = s.split_once(':')?;
    let m: f64 = m.trim().parse().ok()?;
    let sec: f64 = rest.trim().replace(',', ".").parse().ok()?;
    if m < 0.0 || sec < 0.0 {
        return None;
    }
    Some(m * 60.0 + sec)
}

#[cfg(test)]
mod tests {
    #[test]
    fn clean_and_parse_enhanced() {
        assert_eq!(super::clean_title("YOASOBI - アイドル (Official Music Video)"), "YOASOBI - アイドル");
        assert_eq!(super::clean_artist("Ado - Topic"), "Ado");
        let lrc = "[00:01.00]<00:01.00>Hello <00:01.50>world\n[00:05.00]مرحبا بالعالم\n[00:09.00]夜に駆ける";
        let p = super::parse_lrc(lrc).unwrap();
        assert_eq!(p.len(), 3);
        assert_eq!(p[0].text, "Hello world");
        assert_eq!(p[1].text, "مرحبا بالعالم");
        assert_eq!(p[2].text, "夜に駆ける");
    }
}

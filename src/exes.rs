//! Index des programmes (.exe) des disques, pour la recherche de la barre : jeux hors Steam
//! (dossiers Jeux / Games / CRACKED…), programmes portables, outils dans Program Files…
//! Le menu Démarrer ne connaît que les applis qui y ont un raccourci ; ici on parcourt les disques
//! (profondeur limitée, dossiers système ignorés) sur un fil à part, et on garde l'index sur disque
//! pour qu'il soit prêt dès le démarrage suivant.

use crate::{config, games, log};
use once_cell::sync::Lazy;
use parking_lot::{Mutex, RwLock};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::{Duration, Instant, SystemTime};

#[derive(Clone, Serialize, Deserialize)]
struct Entry {
    /// nom affiché (« Hollow Knight » plutôt que « hollow_knight »)
    name: String,
    path: String,
    /// 2 : jeu connu de Windows, 1 : dans un dossier de jeux, 0 : ailleurs
    boost: u8,
    #[serde(skip)]
    key: String,
    #[serde(skip)]
    dir_key: String,
}

#[derive(Serialize, Deserialize, Default)]
struct Saved {
    /// secondes depuis 1970
    at: u64,
    list: Vec<Entry>,
}

#[derive(Clone, Serialize)]
pub struct Hit {
    pub name: String,
    pub path: String,
    /// dossier, pour distinguer deux programmes du même nom
    pub dir: String,
}

static INDEX: Lazy<RwLock<Vec<Entry>>> = Lazy::new(Default::default);
static BUILT_AT: Lazy<Mutex<Option<SystemTime>>> = Lazy::new(Default::default);
static LOADED: AtomicBool = AtomicBool::new(false);
static BUILDING: AtomicBool = AtomicBool::new(false);

/// Index refait au plus toutes les 6 heures (en arrière-plan, l'ancien reste utilisable).
const MAX_AGE: Duration = Duration::from_secs(6 * 3600);
/// Garde-fous : le parcours s'arrête au-delà.
const MAX_ENTRIES: usize = 40_000;
const MAX_TIME: Duration = Duration::from_secs(120);
const PER_DIR: usize = 25;

fn file() -> PathBuf {
    config::dir().join("exe-index.json")
}

/// minuscules, sans accents ni ponctuation : « Hollow_Knight » → « hollow knight »
fn norm(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut space = true;
    for c in s.chars() {
        let c = match c {
            'à' | 'â' | 'ä' | 'á' | 'À' | 'Â' | 'Ä' | 'Á' => 'a',
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
            'î' | 'ï' | 'í' | 'Î' | 'Ï' => 'i',
            'ô' | 'ö' | 'ó' | 'Ô' | 'Ö' => 'o',
            'ù' | 'û' | 'ü' | 'ú' | 'Ù' | 'Û' | 'Ü' => 'u',
            'ç' | 'Ç' => 'c',
            c => c,
        };
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
            space = false;
        } else if !space {
            out.push(' ');
            space = true;
        }
    }
    out.trim_end().to_string()
}

fn squash(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()
}

/// Même barème que la recherche de la barre (bar.js, score()).
fn score(n: &str, q: &str) -> i32 {
    if q.is_empty() || n.is_empty() {
        return 0;
    }
    if n == q {
        return 120;
    }
    if n.starts_with(q) {
        return 100 - (n.len() - q.len()).min(20) as i32 / 2;
    }
    let words: Vec<&str> = n.split(' ').filter(|w| !w.is_empty()).collect();
    if words.iter().any(|w| w.starts_with(q)) {
        return 80;
    }
    let sq = squash(q);
    if !sq.is_empty() && squash(n).starts_with(&sq) {
        return 75; // « hollowknight » / « hollow knight »
    }
    if q.len() >= 2 && words.iter().filter_map(|w| w.chars().next()).collect::<String>().starts_with(q) {
        return 65;
    }
    if let Some(i) = n.find(q) {
        return 50 - i.min(10) as i32;
    }
    0
}

/// Les `n` meilleurs programmes pour la recherche `q`.
pub fn find(q: &str, n: usize) -> Vec<Hit> {
    ensure();
    let q = norm(q);
    if q.is_empty() {
        return vec![];
    }
    let idx = INDEX.read();
    let mut scored: Vec<(i32, usize)> = idx
        .iter()
        .enumerate()
        .filter_map(|(i, e)| {
            let s = score(&e.key, &q).max(score(&e.dir_key, &q) * 9 / 10);
            (s > 0).then(|| (s + e.boost as i32 * 4, i))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| idx[a.1].path.len().cmp(&idx[b.1].path.len())));
    let mut seen = HashSet::new();
    scored
        .into_iter()
        .filter(|(_, i)| seen.insert(idx[*i].key.clone()))
        .take(n)
        .map(|(_, i)| {
            let e = &idx[i];
            let dir = Path::new(&e.path).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
            Hit { name: e.name.clone(), path: e.path.clone(), dir }
        })
        .collect()
}

/// Charge l'index enregistré, et le refait en arrière-plan s'il est trop vieux.
pub fn ensure() {
    if !LOADED.swap(true, SeqCst) {
        if let Ok(text) = std::fs::read_to_string(file()) {
            if let Ok(mut s) = serde_json::from_str::<Saved>(&text) {
                for e in &mut s.list {
                    keys(e);
                }
                *INDEX.write() = s.list;
                *BUILT_AT.lock() = Some(SystemTime::UNIX_EPOCH + Duration::from_secs(s.at));
            }
        }
    }
    let stale = BUILT_AT.lock().is_none_or(|t| t.elapsed().map(|d| d > MAX_AGE).unwrap_or(true));
    if stale && !BUILDING.swap(true, SeqCst) {
        let ok = std::thread::Builder::new()
            .name("exe-index".into())
            .spawn(|| {
                let t = Instant::now();
                let list = build();
                log(&format!("recherche : {} programmes indexés en {:.1} s", list.len(), t.elapsed().as_secs_f32()));
                let now = SystemTime::now();
                let saved = Saved { at: now.duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0), list };
                if let Ok(text) = serde_json::to_string(&saved) {
                    let tmp = file().with_extension("tmp");
                    if std::fs::write(&tmp, text).is_ok() {
                        let _ = std::fs::rename(&tmp, file());
                    }
                }
                *INDEX.write() = saved.list;
                *BUILT_AT.lock() = Some(now);
                BUILDING.store(false, SeqCst);
            })
            .is_ok();
        if !ok {
            BUILDING.store(false, SeqCst);
        }
    }
}

/// Au démarrage, une fois l'appli installée : index prêt avant la première recherche.
pub fn warm() {
    let _ = std::thread::Builder::new().name("exe-index-warm".into()).spawn(|| {
        std::thread::sleep(Duration::from_secs(40));
        ensure();
    });
}

fn keys(e: &mut Entry) {
    e.key = norm(&e.name);
    let p = Path::new(&e.path);
    // dossier qui porte le nom du programme : « D:\Jeux\Hades II\Ship\Hades2.exe » → « hades ii »
    e.dir_key = game_folder(p).map(|s| norm(&s)).unwrap_or_default();
}

/// Sous-dossiers techniques : le vrai nom du programme est au-dessus.
fn technical(dir: &str) -> bool {
    let d = dir.to_lowercase();
    matches!(
        d.as_str(),
        "bin" | "bin64" | "bin32" | "x64" | "x86" | "win64" | "win32" | "binaries" | "game" | "ship" | "release" | "app" | "client" | "program" | "exe" | "system" | "retail" | "_retail_" | "64bit" | "32bit"
    ) || d.starts_with("app-")
        || d.starts_with('v') && d[1..].chars().next().is_some_and(|c| c.is_ascii_digit())
}

/// Dossier « parlant » le plus proche du programme.
fn game_folder(p: &Path) -> Option<String> {
    let mut d = p.parent()?;
    for _ in 0..4 {
        let name = d.file_name()?.to_string_lossy().into_owned();
        if !technical(&name) {
            return Some(name);
        }
        d = d.parent()?;
    }
    None
}

/// « hollow_knight.exe » dans « Hollow Knight » → « Hollow Knight » ; « Game-Win64-Shipping » → nom du dossier.
fn display_name(p: &Path) -> String {
    let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let clean = stem.trim_end_matches("-Win64-Shipping").trim_end_matches("-WinGDK-Shipping").trim_end_matches("_Data").to_string();
    if let Some(folder) = game_folder(p) {
        let (a, b) = (squash(&clean), squash(&folder));
        // « HxD64 » dans « HxD », « Hades2 » dans « Hades II »
        let a2 = a.trim_end_matches(|c: char| c.is_ascii_digit());
        let close = |x: &str| !x.is_empty() && (x == b || (b.starts_with(x) && x.len() >= 4) || (x.starts_with(&b) && b.len() >= 4));
        if close(&a) || (a2 != a && a2.len() >= 3 && (a2 == b || b.starts_with(a2))) || clean != stem {
            return folder;
        }
    }
    clean
}

/// Dossiers jamais parcourus (système, outils de développement, caches…).
fn skip_dir(name: &str) -> bool {
    let n = name.to_lowercase();
    const SKIP: &[&str] = &[
        "windows", "$recycle.bin", "system volume information", "recovery", "perflogs", "programdata", "users", "windowsapps",
        "winsxs", "$windows.~bt", "$windows.~ws", "$winreagent", "config.msi", "msocache", "drivers", "driverstore", "node_modules",
        ".git", ".svn", ".hg", "__pycache__", "site-packages", ".cargo", ".rustup", "target", "obj", ".gradle", ".m2", ".nuget",
        "packages", "common files", "microsoft.net", "dotnet", "windows kits", "microsoft sdks", "reference assemblies", "msbuild",
        "windowspowershell", "windows defender", "windows defender advanced threat protection", "windows nt", "windows mail",
        "windows media player", "windows photo viewer", "windows sidebar", "windows security", "internet explorer", "_commonredist",
        "commonredist", "redist", "redistributables", "directx", "vcredist", "prerequisites", "__installer", "installer", "engine",
        "cache", "caches", "temp", "tmp", "logs", "crashpad", "crashreports", "locales", "lib", "libs", "include", "share", "plugins",
        "extensions", "electron", "jre", "jdk", "runtime", "runtimes", "mono", "monobleedingedge", "steamapps", "shadercache",
        "$sysreset", "onedrivetemp", "scripts", "python_embeded", "python_embedded", "venv", ".venv", "msys64", "cygwin64", "wsl", "docker", "virtualbox vms", "android", "sdk", "toolchains",
    ];
    SKIP.contains(&n.as_str()) || n.starts_with('$') || n.starts_with('.')
}

fn skip_exe(lower: &str) -> bool {
    games::is_helper(lower)
        || lower.starts_with("unins")
        || lower.starts_with("vc_")
        || lower.contains("subprocess")
        || lower.contains("renderer")
        || lower.contains("gpu-")
        || lower.ends_with(".vshost.exe")
        || matches!(lower, "7za.exe" | "ffmpeg.exe" | "ffprobe.exe" | "python.exe" | "pythonw.exe" | "node.exe" | "java.exe" | "javaw.exe" | "cmd.exe" | "conhost.exe" | "regsvr32.exe")
}

struct Walk {
    out: Vec<Entry>,
    seen: HashSet<String>,
    started: Instant,
    known: HashSet<String>,
}

impl Walk {
    fn full(&self) -> bool {
        self.out.len() >= MAX_ENTRIES || self.started.elapsed() > MAX_TIME
    }

    fn add(&mut self, p: &Path, boost: u8) {
        let path = p.to_string_lossy().into_owned();
        let low = path.to_lowercase();
        if !self.seen.insert(low.clone()) {
            return;
        }
        let boost = if self.known.contains(&low) { 2 } else { boost };
        let mut e = Entry { name: display_name(p), path, boost, key: String::new(), dir_key: String::new() };
        keys(&mut e);
        if !e.key.is_empty() {
            self.out.push(e);
        }
    }

    fn walk(&mut self, dir: &Path, depth: u32, boost: u8) {
        use std::os::windows::fs::MetadataExt;
        if self.full() {
            return;
        }
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        let mut subs = vec![];
        let mut exes = 0;
        for e in rd.flatten() {
            let Ok(md) = e.metadata() else { continue };
            // 0x400 : point d'analyse (jonction, lien) → jamais suivi ; 0x2/0x4 : caché / système
            let attrs = md.file_attributes();
            if attrs & 0x400 != 0 {
                continue;
            }
            let name = e.file_name().to_string_lossy().into_owned();
            if md.is_dir() {
                if depth > 0 && attrs & 0x6 == 0 && !skip_dir(&name) {
                    subs.push(e.path());
                }
            } else if name.len() > 4 && name[name.len() - 4..].eq_ignore_ascii_case(".exe") && exes < PER_DIR {
                if !skip_exe(&name.to_lowercase()) {
                    exes += 1;
                    self.add(&e.path(), boost);
                }
            }
        }
        for s in subs {
            self.walk(&s, depth - 1, boost);
        }
    }
}

fn fixed_drives() -> Vec<PathBuf> {
    use windows::core::HSTRING;
    use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| mask & (1 << i) != 0)
        .map(|i| format!("{}:\\", (b'A' + i) as char))
        .filter(|d| unsafe { GetDriveTypeW(&HSTRING::from(d.as_str())) } == 3) // DRIVE_FIXED
        .map(PathBuf::from)
        .collect()
}

fn build() -> Vec<Entry> {
    let known: HashSet<String> = games::game_config_store().into_iter().map(|(p, _)| p.to_lowercase()).collect();
    let mut w = Walk { out: vec![], seen: HashSet::new(), started: Instant::now(), known: known.clone() };
    let game_re = regex::Regex::new(
        r"(?i)^(jeux|games?|my games|cracked|steamlibrary|steam|epic|epic ?games|xbox|xboxgames|lol|riot|riot games|rockstar|rockstar games|ubisoft|gog|gog games|ea|ea games|battle\.net|blizzard|.*_steam)$",
    )
    .unwrap();

    // 1. jeux connus de Windows (Game Bar), où qu'ils soient
    for p in &known {
        let path = Path::new(p);
        if path.is_file() {
            // chemin d'origine (avec ses majuscules) : on le relit depuis le disque
            let real = std::fs::canonicalize(path)
                .map(|r| PathBuf::from(r.to_string_lossy().trim_start_matches(r"\\?\").to_string()))
                .unwrap_or_else(|_| path.to_path_buf());
            w.add(&real, 2);
        }
    }
    // 2. bibliothèques Steam (les jeux n'ont pas toujours de raccourci)
    for lib in games::steam_libraries() {
        let common = lib.join("steamapps").join("common");
        if let Ok(rd) = std::fs::read_dir(&common) {
            for g in rd.flatten() {
                w.walk(&g.path(), 3, 1);
            }
        }
    }
    // 3. dossiers de l'utilisateur
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    if let Some(local) = env("LOCALAPPDATA") {
        w.walk(&local.join("Programs"), 3, 0);
        w.walk(&local, 2, 0);
    }
    if let Some(roaming) = env("APPDATA") {
        w.walk(&roaming, 2, 0);
    }
    if let Some(home) = env("USERPROFILE") {
        for sub in ["Desktop", "Downloads", "Documents", "Games", "Jeux", "Apps", "Tools", "Programs"] {
            w.walk(&home.join(sub), 3, if sub == "Games" || sub == "Jeux" { 1 } else { 0 });
        }
    }
    // 4. disques : dossiers de jeux plus profond, le reste sur 4 niveaux
    let drives = fixed_drives();
    for d in &drives {
        let Ok(rd) = std::fs::read_dir(d) else { continue };
        for e in rd.flatten() {
            if !e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            let name = e.file_name().to_string_lossy().into_owned();
            if game_re.is_match(&name) {
                w.walk(&e.path(), 4, 1);
            }
        }
    }
    for d in &drives {
        let Ok(rd) = std::fs::read_dir(d) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let Ok(md) = e.metadata() else { continue };
            if md.is_dir() && !skip_dir(&name) && !game_re.is_match(&name) {
                w.walk(&e.path(), 3, 0);
            }
        }
    }
    if w.full() {
        log(&format!("recherche : index des programmes tronqué ({} entrées, {:.0} s)", w.out.len(), w.started.elapsed().as_secs_f32()));
    }
    w.out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(display_name(Path::new(r"D:\Jeux\Hollow Knight\hollow_knight.exe")), "Hollow Knight");
        assert_eq!(display_name(Path::new(r"D:\CRACKED\Hades II\Ship\Hades2.exe")), "Hades II");
        assert_eq!(display_name(Path::new(r"D:\Games\Satisfactory\FactoryGame\Binaries\Win64\FactoryGame-Win64-Shipping.exe")), "FactoryGame");
        assert_eq!(display_name(Path::new(r"C:\Program Files\Process Lasso\ProcessLasso.exe")), "Process Lasso");
        assert_eq!(display_name(Path::new(r"C:\Tools\HxD\HxD64.exe")), "HxD");
        assert_eq!(display_name(Path::new(r"C:\Program Files\7-Zip\7zFM.exe")), "7zFM");
        assert_eq!(norm("Hollow_Knight (Démo)"), "hollow knight demo");
        assert!(score("hollow knight", "hollowkn") > 0);
        assert!(score("process lasso", "lasso") >= 80);
    }

    #[test]
    #[ignore]
    fn index_live() {
        let t = Instant::now();
        let list = build();
        println!("{} programmes en {:?}", list.len(), t.elapsed());
        *INDEX.write() = list;
        LOADED.store(true, SeqCst);
        *BUILT_AT.lock() = Some(SystemTime::now());
        for q in ["norland", "vintage", "onimusha", "dawnwalker", "diablo", "neverness", "chop", "aseprite", "blender", "ddu", "comfy"] {
            let r: Vec<String> = find(q, 5).into_iter().map(|h| format!("{} [{}]", h.name, h.path)).collect();
            println!("{q} → {r:?}");
        }
    }
}

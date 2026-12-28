//! Mini-session Claude Code dans l'île : on lance la CLI `claude` installée sur le PC (le compte
//! Claude Code de l'utilisateur, aucune clé ici), en mode non interactif, et on relaie la réponse en
//! direct à l'interface. La conversation continue avec `--resume <session>`.
//! Mode « tout autorisé » (bypassPermissions) : Claude peut modifier des fichiers et lancer des commandes
//! sans demander, dans le dossier de travail choisi (Documents par défaut).
//!
//! Quotas : lus via l'API d'usage du compte Claude, avec le jeton que la CLI garde dans
//! ~/.claude/.credentials.json — lu en mémoire seulement, jamais affiché ni écrit ailleurs.

use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const NO_WINDOW: u32 = 0x0800_0000;

#[derive(Default)]
struct St {
    session: Option<String>,
    pid: Option<u32>,
    model: Option<String>,
    stopped: bool,
    /// quotas par compte (id → instant, valeur)
    usage: std::collections::HashMap<String, (Instant, Value)>,
}

static ST: Lazy<Mutex<St>> = Lazy::new(Default::default);

fn exe() -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    for dir in std::env::split_paths(&path) {
        for name in ["claude.exe", "claude.cmd"] {
            let p = dir.join(name);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    let home = PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default());
    [home.join(".local\\bin\\claude.exe"), home.join("AppData\\Roaming\\npm\\claude.cmd")].into_iter().find(|p| p.is_file())
}

/// Dossier où Claude travaille.
pub fn workdir() -> PathBuf {
    let c = crate::config::get().claude_dir;
    if !c.trim().is_empty() && std::path::Path::new(c.trim()).is_dir() {
        return PathBuf::from(c.trim());
    }
    let home = PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default());
    let docs = home.join("Documents");
    if docs.is_dir() { docs } else { home }
}

/// Commande `claude` avec un environnement propre : si l'île a été lancée depuis une session
/// Claude Code, ses variables (proxy, mode « simple »…) empêcheraient la CLI d'utiliser le compte.
fn cmd(exe: &PathBuf) -> Command {
    let mut c = Command::new(exe);
    for (k, _) in std::env::vars() {
        if (k.starts_with("CLAUDE") && k != "CLAUDE_CONFIG_DIR") || k == "ANTHROPIC_BASE_URL" {
            c.env_remove(k);
        }
    }
    c.creation_flags(NO_WINDOW);
    c
}

fn send_ev(v: Value) {
    crate::emit(crate::WowEvent::Claude(v));
}

/// État pour l'interface : CLI trouvée, connectée, dossier, modèle, session en cours.
pub fn status() -> Value {
    let Some(exe) = exe() else {
        return json!({ "installed": false });
    };
    let mut logged = false;
    let mut plan = Value::Null;
    if let Ok(out) = cmd(&exe).args(["auth", "status", "--json"]).stdin(Stdio::null()).output() {
        if let Ok(v) = serde_json::from_slice::<Value>(&out.stdout) {
            logged = v.get("loggedIn").and_then(|x| x.as_bool()).unwrap_or(false);
            plan = v.get("subscriptionType").cloned().unwrap_or(Value::Null);
        }
    }
    let st = ST.lock();
    json!({
        "installed": true,
        "logged_in": logged,
        "plan": plan,
        "dir": workdir().to_string_lossy(),
        "model": st.model,
        "running": st.pid.is_some(),
        "has_session": st.session.is_some(),
    })
}

/// Ouvre une console avec `claude auth login` (connexion dans le navigateur, faite par l'utilisateur).
pub fn login() -> Result<(), String> {
    let exe = exe().ok_or("Claude Code n'est pas installé")?;
    let mut c = Command::new("cmd");
    for (k, _) in std::env::vars() {
        if (k.starts_with("CLAUDE") && k != "CLAUDE_CONFIG_DIR") || k == "ANTHROPIC_BASE_URL" {
            c.env_remove(k);
        }
    }
    c.args(["/c", "start", "Claude Code - connexion", "cmd", "/k"]).arg(&exe).args(["auth", "login"]);
    c.creation_flags(NO_WINDOW).spawn().map(|_| ()).map_err(|e| e.to_string())
}

pub fn reset() {
    ST.lock().session = None;
}

pub fn stop() {
    let pid = {
        let mut st = ST.lock();
        st.stopped = true;
        st.pid
    };
    if let Some(pid) = pid {
        // /T : aussi les commandes lancées par Claude
        let _ = Command::new("taskkill").args(["/T", "/F", "/PID", &pid.to_string()]).creation_flags(NO_WINDOW).output();
    }
}

pub fn send(prompt: String) -> Result<(), String> {
    let prompt = prompt.trim().to_string();
    if prompt.is_empty() {
        return Err("Message vide".into());
    }
    let exe = exe().ok_or("Claude Code n'est pas installé sur ce PC")?;
    let session = {
        let st = ST.lock();
        if st.pid.is_some() {
            return Err("Claude répond déjà".into());
        }
        st.session.clone()
    };
    let mut c = cmd(&exe);
    c.args(["-p", "--output-format", "stream-json", "--verbose", "--include-partial-messages", "--permission-mode", "bypassPermissions"]);
    if let Some(s) = &session {
        c.args(["--resume", s]);
    }
    c.current_dir(workdir()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = c.spawn().map_err(|e| format!("Impossible de lancer Claude Code : {e}"))?;
    {
        let mut st = ST.lock();
        st.pid = Some(child.id());
        st.stopped = false;
    }
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(prompt.as_bytes());
    }
    std::thread::spawn(move || {
        let started = Instant::now();
        send_ev(json!({ "t": "start" }));
        let mut stderr = child.stderr.take();
        let err_thread = std::thread::spawn(move || {
            let mut s = String::new();
            if let Some(e) = stderr.as_mut() {
                let _ = e.read_to_string(&mut s);
            }
            s
        });
        let mut done = false;
        if let Some(out) = child.stdout.take() {
            for line in BufReader::new(out).lines() {
                let Ok(line) = line else { break };
                let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
                if handle(&v) {
                    done = true;
                }
            }
        }
        let _ = child.wait();
        let err = err_thread.join().unwrap_or_default();
        let stopped = {
            let mut st = ST.lock();
            st.pid = None;
            std::mem::take(&mut st.stopped)
        };
        if !done {
            let msg = if stopped {
                "Arrêté".to_string()
            } else {
                err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("Claude Code s'est arrêté").chars().take(200).collect()
            };
            send_ev(json!({ "t": "done", "error": msg, "stopped": stopped, "ms": started.elapsed().as_millis() as u64 }));
        }
        // quotas après chaque réponse
        ST.lock().usage.remove("main");
        if let Some(u) = usage() {
            send_ev(json!({ "t": "usage", "usage": u }));
        }
    });
    Ok(())
}

/// Traite une ligne du flux ; renvoie true sur le résultat final.
fn handle(v: &Value) -> bool {
    let t = v.get("type").and_then(|x| x.as_str()).unwrap_or("");
    match t {
        "system" if v.get("subtype").and_then(|x| x.as_str()) == Some("init") => {
            let model = v.get("model").and_then(|x| x.as_str()).map(String::from);
            {
                let mut st = ST.lock();
                if let Some(s) = v.get("session_id").and_then(|x| x.as_str()) {
                    st.session = Some(s.to_string());
                }
                if model.is_some() {
                    st.model = model.clone();
                }
            }
            send_ev(json!({ "t": "init", "model": model }));
        }
        "stream_event" => {
            let e = &v["event"];
            match e.get("type").and_then(|x| x.as_str()) {
                Some("content_block_start") if e["content_block"]["type"] == "text" && v["parent_tool_use_id"].is_null() => {
                    send_ev(json!({ "t": "block" }));
                }
                Some("content_block_delta") if e["delta"]["type"] == "text_delta" && v["parent_tool_use_id"].is_null() => {
                    if let Some(s) = e["delta"]["text"].as_str() {
                        send_ev(json!({ "t": "text", "s": s }));
                    }
                }
                _ => {}
            }
        }
        "assistant" => {
            if v.get("error").and_then(|x| x.as_str()) == Some("authentication_failed") {
                send_ev(json!({ "t": "login" }));
            }
            if let Some(m) = v["message"]["model"].as_str().filter(|m| m.starts_with("claude")) {
                let changed = ST.lock().model.as_deref() != Some(m);
                if changed {
                    ST.lock().model = Some(m.to_string());
                    send_ev(json!({ "t": "init", "model": m }));
                }
            }
            if !v["parent_tool_use_id"].is_null() {
                return false;
            }
            for c in v["message"]["content"].as_array().into_iter().flatten() {
                if c["type"] == "tool_use" {
                    let name = c["name"].as_str().unwrap_or("outil");
                    send_ev(json!({ "t": "tool", "name": name, "detail": tool_detail(&c["input"]) }));
                }
            }
        }
        "rate_limit_event" => {
            send_ev(json!({ "t": "rate", "info": v.get("rate_limit_info").cloned().unwrap_or(Value::Null) }));
        }
        "result" => {
            let is_err = v["is_error"].as_bool().unwrap_or(false);
            let text = v["result"].as_str().unwrap_or("");
            send_ev(
                json!({
                    "t": "done",
                    "error": if is_err { Value::String(text.chars().take(300).collect()) } else { Value::Null },
                    "login": is_err && text.contains("/login"),
                    "ms": v["duration_ms"].as_u64(),
                    "cost": v["total_cost_usd"].as_f64(),
                    "turns": v["num_turns"].as_u64(),
                }),
            );
            return true;
        }
        _ => {}
    }
    false
}

/// « npm run build », « src/main.rs »… : ce qu'on montre à côté du nom de l'outil.
fn tool_detail(input: &Value) -> String {
    for k in ["command", "file_path", "path", "pattern", "url", "query", "description", "prompt", "skill"] {
        if let Some(s) = input.get(k).and_then(|x| x.as_str()) {
            let s = s.lines().next().unwrap_or("").trim();
            let home = std::env::var("USERPROFILE").unwrap_or_default();
            let s = if !home.is_empty() { s.replace(&home, "~") } else { s.to_string() };
            return s.chars().take(90).collect();
        }
    }
    String::new()
}

/* ====================== comptes ====================== */
// Le compte « principal » est celui de la CLI (~/.claude). Les autres ont chacun leur dossier de config
// (CLAUDE_CONFIG_DIR) dans <données de l'île>/claude-accounts/<id> : la CLI y garde leur connexion à part.

fn main_dir() -> PathBuf {
    std::env::var("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default()).join(".claude"))
}

fn extra_root() -> PathBuf {
    crate::config::dir().join("claude-accounts")
}

/// (id, dossier de config) de chaque compte, le principal en premier.
fn accounts() -> Vec<(String, PathBuf)> {
    let mut v = vec![("main".to_string(), main_dir())];
    if let Ok(rd) = std::fs::read_dir(extra_root()) {
        let mut extra: Vec<_> = rd
            .flatten()
            .filter(|e| e.path().join(".credentials.json").is_file())
            .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
            .collect();
        extra.sort();
        v.extend(extra);
    }
    v
}

/// `claude` qui travaille sur le compte `id` (variable CLAUDE_CONFIG_DIR pour les comptes ajoutés).
fn cmd_for(exe: &PathBuf, id: &str, dir: &PathBuf) -> Command {
    let mut c = cmd(exe);
    if id != "main" {
        c.env("CLAUDE_CONFIG_DIR", dir);
    }
    c
}

/// E-mail et nom lus dans le .claude.json de la CLI (jamais de jeton).
fn identity(id: &str, dir: &PathBuf) -> (String, String) {
    let f = if id == "main" && std::env::var_os("CLAUDE_CONFIG_DIR").is_none() {
        PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default()).join(".claude.json")
    } else {
        dir.join(".claude.json")
    };
    let v: Value = std::fs::read_to_string(f).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
    let a = &v["oauthAccount"];
    let s = |k: &str| a.get(k).and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
    (s("emailAddress"), s("displayName"))
}

/// Compte réellement associé au jeton (le .claude.json de la CLI peut être en retard sur la connexion) :
/// (uuid, e-mail, nom), demandé au serveur et gardé 1 h par jeton. Le jeton ne sort pas de la mémoire.
fn profile(dir: &PathBuf) -> Option<(String, String, String)> {
    static CACHE: Lazy<Mutex<std::collections::HashMap<u64, (Instant, (String, String, String))>>> = Lazy::new(Default::default);
    let creds: Value = serde_json::from_str(&std::fs::read_to_string(dir.join(".credentials.json")).ok()?).ok()?;
    let token = creds["claudeAiOauth"]["accessToken"].as_str()?.to_string();
    let key = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        token.hash(&mut h);
        h.finish()
    };
    if let Some((at, v)) = CACHE.lock().get(&key) {
        if at.elapsed() < Duration::from_secs(3600) {
            return Some(v.clone());
        }
    }
    let r: Value = crate::http()
        .get("https://api.anthropic.com/api/oauth/profile")
        .set("Authorization", &format!("Bearer {token}"))
        .set("anthropic-beta", "oauth-2025-04-20")
        .timeout(Duration::from_secs(8))
        .call()
        .ok()?
        .into_json()
        .ok()?;
    let a = &r["account"];
    let s = |k: &str| a.get(k).and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
    let uuid = s("uuid");
    if uuid.is_empty() {
        return None;
    }
    let v = (uuid, s("email"), if s("display_name").is_empty() { s("full_name") } else { s("display_name") });
    CACHE.lock().insert(key, (Instant::now(), v.clone()));
    Some(v)
}

/// Tous les comptes avec leurs quotas, pour le widget de la barre (interrogés en parallèle).
/// Deux entrées connectées au même compte : la seconde est marquée `same_as` (l'interface la met de côté).
pub fn accounts_usage() -> Value {
    let handles: Vec<_> = accounts()
        .into_iter()
        .map(|(id, dir)| {
            std::thread::spawn(move || {
                let plan: Value = std::fs::read_to_string(dir.join(".credentials.json"))
                    .ok()
                    .and_then(|t| serde_json::from_str::<Value>(&t).ok())
                    .and_then(|v| v["claudeAiOauth"]["subscriptionType"].as_str().map(|s| Value::from(s.to_string())))
                    .unwrap_or(Value::Null);
                let usage = usage_of(&id, &dir); // renouvelle le jeton s'il a expiré
                let (uuid, email, name) = match profile(&dir) {
                    Some(p) => p,
                    None => {
                        let (e, n) = identity(&id, &dir);
                        (String::new(), e, n)
                    }
                };
                json!({ "id": id, "uuid": uuid, "email": email, "name": name, "plan": plan, "usage": usage })
            })
        })
        .collect();
    let mut out: Vec<Value> = handles.into_iter().filter_map(|h| h.join().ok()).collect();
    let mut seen: Vec<(String, String)> = vec![];
    for a in out.iter_mut() {
        let uuid = a["uuid"].as_str().unwrap_or("").to_string();
        if uuid.is_empty() {
            continue;
        }
        if let Some((_, first)) = seen.iter().find(|(u, _)| *u == uuid) {
            a["same_as"] = Value::from(first.clone());
        } else {
            seen.push((uuid, a["id"].as_str().unwrap_or("").to_string()));
        }
    }
    Value::Array(out)
}

/// Ouvre une console de connexion pour un nouveau compte (la connexion se fait dans le navigateur, par l'utilisateur).
pub fn add_account() -> Result<(), String> {
    let root = extra_root();
    let mut n = 2;
    while root.join(format!("compte{n}")).join(".credentials.json").is_file() {
        n += 1;
    }
    login_into(&root.join(format!("compte{n}")))
}

/// Reconnecte un compte déjà enregistré (par ex. connecté par erreur au même compte qu'un autre).
pub fn relogin(id: &str) -> Result<(), String> {
    if id == "main" {
        return login();
    }
    if id.is_empty() || id.contains(['/', '\\', '.', ':']) {
        return Err("compte introuvable".into());
    }
    let dir = extra_root().join(id);
    if !dir.is_dir() {
        return Err("compte introuvable".into());
    }
    ST.lock().usage.remove(id);
    login_into(&dir)
}

fn login_into(dir: &PathBuf) -> Result<(), String> {
    let exe = exe().ok_or("Claude Code n'est pas installé")?;
    let dir = dir.clone();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut c = Command::new("cmd");
    for (k, _) in std::env::vars() {
        if k.starts_with("CLAUDE") || k == "ANTHROPIC_BASE_URL" {
            c.env_remove(k);
        }
    }
    c.env("CLAUDE_CONFIG_DIR", &dir);
    c.args(["/c", "start", "Claude Code - autre compte", "cmd", "/k"]).arg(&exe).args(["auth", "login"]);
    crate::log(&format!("claude : connexion d'un autre compte ({})", dir.display()));
    c.creation_flags(NO_WINDOW).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Oublie un compte ajouté (le principal reste celui de la CLI).
pub fn remove_account(id: &str) -> Result<(), String> {
    if id == "main" || id.is_empty() || id.contains(['/', '\\', '.', ':']) {
        return Err("compte introuvable".into());
    }
    let dir = extra_root().join(id);
    if !dir.is_dir() {
        return Err("compte introuvable".into());
    }
    ST.lock().usage.remove(id);
    crate::log(&format!("claude : compte « {id} » retiré"));
    std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())
}

/// Quotas du compte principal (l'île).
pub fn usage() -> Option<Value> {
    usage_of("main", &main_dir())
}

/// Quotas d'un compte (fenêtre de 5 h, semaine…). Gardés 60 s.
fn usage_of(id: &str, dir: &PathBuf) -> Option<Value> {
    if let Some((at, v)) = ST.lock().usage.get(id) {
        if at.elapsed() < Duration::from_secs(60) {
            return Some(v.clone());
        }
    }
    // en cas d'échec, on garde les derniers chiffres connus (moins d'une heure) plutôt que de tout cacher
    let stale = || ST.lock().usage.get(id).filter(|(at, _)| at.elapsed() < Duration::from_secs(3600)).map(|(_, v)| v.clone());
    let read = || -> Option<(String, f64)> {
        let creds: Value = serde_json::from_str(&std::fs::read_to_string(dir.join(".credentials.json")).ok()?).ok()?;
        let oauth = creds.get("claudeAiOauth")?;
        Some((oauth.get("accessToken")?.as_str()?.to_string(), oauth.get("expiresAt").and_then(|x| x.as_f64()).unwrap_or(0.0)))
    };
    let now = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as f64).unwrap_or(0.0);
    let Some((mut token, exp)) = read() else { return stale() };
    if exp > 0.0 && exp < now() + 60_000.0 {
        // Jeton expiré (la CLI ne le renouvelle que quand on s'en sert) : `claude auth status` le renouvelle
        // sans rien consommer. On relit ensuite le fichier ; le jeton ne quitte jamais la mémoire.
        if !refresh_cli_token(id, dir) {
            return stale();
        }
        match read() {
            Some((t, e)) if e == 0.0 || e > now() => {
                crate::log(&format!("claude : jeton de « {id} » renouvelé"));
                token = t
            }
            _ => {
                // La CLI répond sans erreur mais n'a rien renouvelé : il faut se reconnecter.
                crate::log(&format!("claude : connexion de « {id} » expirée, à refaire"));
                return stale();
            }
        }
    }
    let r: Value = match crate::http()
        .get("https://api.anthropic.com/api/oauth/usage")
        .set("Authorization", &format!("Bearer {token}"))
        .set("anthropic-beta", "oauth-2025-04-20")
        .timeout(Duration::from_secs(8))
        .call()
        .map_err(|e| crate::log(&format!("claude : quotas indisponibles pour « {id} » ({})", short_err(&e))))
        .ok()
        .and_then(|r| r.into_json().ok())
    {
        Some(r) => r,
        None => return stale(),
    };
    let mut out = vec![];
    if let Some(o) = r.as_object() {
        for (k, v) in o {
            let Some(u) = v.get("utilization").and_then(|x| x.as_f64()) else { continue };
            out.push(json!({ "key": k, "pct": u, "resets_at": v.get("resets_at").cloned().unwrap_or(Value::Null) }));
        }
    }
    let v = Value::Array(out);
    ST.lock().usage.insert(id.to_string(), (Instant::now(), v.clone()));
    Some(v)
}

/// Fait renouveler le jeton par la CLI (au plus une fois toutes les 5 min par compte). La sortie est ignorée.
fn refresh_cli_token(id: &str, dir: &PathBuf) -> bool {
    static LAST: Lazy<Mutex<std::collections::HashMap<String, Instant>>> = Lazy::new(Default::default);
    {
        let mut l = LAST.lock();
        if l.get(id).map(|t| t.elapsed() < Duration::from_secs(300)).unwrap_or(false) {
            return false;
        }
        l.insert(id.to_string(), Instant::now());
    }
    let Some(exe) = exe() else { return false };
    let ok = cmd_for(&exe, id, dir).args(["auth", "status", "--json"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false);
    if !ok {
        crate::log(&format!("claude : jeton de « {id} » impossible à renouveler"));
    }
    ok
}

fn short_err(e: &ureq::Error) -> String {
    match e {
        ureq::Error::Status(code, _) => format!("HTTP {code}"),
        ureq::Error::Transport(t) => t.kind().to_string(),
    }
}

#[cfg(test)]
mod tests_accounts {
    /// Quotas de chaque compte enregistré (aucun jeton affiché).
    #[test]
    #[ignore]
    fn accounts_live() {
        for a in super::accounts_usage().as_array().unwrap() {
            let mail = a["email"].as_str().unwrap_or("");
            let n = a["name"].as_str().unwrap_or("");
            println!("{} {}… nom:{} uuid:{} same_as:{} {}", a["id"], &mail[..2.min(mail.len())], n.chars().take(1).collect::<String>(), a["uuid"], a["same_as"], a["usage"]);
        }
    }
}

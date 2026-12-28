//! Suivi des quotas Gemini multi-comptes (Gemini CLI `oauth_creds.json` + comptes OAuth Google dédiés).
//!
//! Comptes pris en charge :
//! - Compte principal : `%USERPROFILE%\.gemini\oauth_creds.json` (Gemini CLI) ou `%USERPROFILE%\.dynamicisland\gemini-accounts\main\account.json`.
//! - Comptes supplémentaires : `%USERPROFILE%\.dynamicisland\gemini-accounts\<id>\` contenant soit
//!   `account.json` (flux OAuth2 PKCE intégré, jetons chiffrés DPAPI), soit `.gemini\oauth_creds.json`
//!   (créé via `GEMINI_CLI_HOME=<dir> gemini`).

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use ring::digest;
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const LOAD_CODE_ASSIST: &str = "https://cloudcode-pa.googleapis.com/v1internal:loadCodeAssist";
const RETRIEVE_QUOTA: &str = "https://cloudcode-pa.googleapis.com/v1internal:retrieveUserQuota";
const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const USERINFO_URL: &str = "https://www.googleapis.com/oauth2/v2/userinfo";
const AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const SCOPES: &str = "https://www.googleapis.com/auth/cloud-platform https://www.googleapis.com/auth/userinfo.email https://www.googleapis.com/auth/userinfo.profile";

#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
struct SavedAccount {
    email: String,
    name: String,
    project_id: String,
    tier: String,
    access_token_enc: String,
    refresh_token_enc: String,
    expires_at_ms: i64,
}

#[derive(Default)]
struct Cache {
    usage: HashMap<String, (Instant, Value)>,
}

static CACHE: Lazy<Mutex<Cache>> = Lazy::new(Default::default);

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn accounts_root() -> PathBuf {
    crate::config::dir().join("gemini-accounts")
}

fn cli_main_creds() -> PathBuf {
    PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default()).join(".gemini").join("oauth_creds.json")
}

fn extra_creds_file(dir: &Path) -> Option<PathBuf> {
    let a = dir.join("account.json");
    if a.is_file() {
        return Some(a);
    }
    let b = dir.join(".gemini").join("oauth_creds.json");
    if b.is_file() {
        return Some(b);
    }
    let c = dir.join("oauth_creds.json");
    if c.is_file() {
        return Some(c);
    }
    None
}

/// Liste des comptes détectés : `(id, chemin_dossier, chemin_credentials)`.
fn accounts() -> Vec<(String, PathBuf, PathBuf)> {
    let mut out = vec![];
    let main_saved = accounts_root().join("main").join("account.json");
    let main_cli = cli_main_creds();
    if main_saved.is_file() {
        out.push(("main".to_string(), accounts_root().join("main"), main_saved));
    } else if main_cli.is_file() {
        let dir = main_cli.parent().unwrap_or_else(|| Path::new(".")).to_path_buf();
        out.push(("main".to_string(), dir, main_cli));
    }
    if let Ok(rd) = std::fs::read_dir(accounts_root()) {
        let mut extras = vec![];
        for e in rd.flatten() {
            let id = e.file_name().to_string_lossy().into_owned();
            if id == "main" || !e.path().is_dir() {
                continue;
            }
            if let Some(f) = extra_creds_file(&e.path()) {
                extras.push((id, e.path(), f));
            }
        }
        extras.sort_by(|a, b| a.0.cmp(&b.0));
        out.extend(extras);
    }
    out
}

fn read_account_tokens(cred_path: &Path) -> Option<(String, String, i64, String, String, String, String)> {
    let raw = std::fs::read_to_string(cred_path).ok()?;
    let v: Value = serde_json::from_str(&raw).ok()?;
    if cred_path.file_name().and_then(|n| n.to_str()) == Some("account.json") {
        let s: SavedAccount = serde_json::from_value(v).ok()?;
        let access = if s.access_token_enc.is_empty() { String::new() } else { crate::config::unprotect(&s.access_token_enc).unwrap_or_default() };
        let refresh = if s.refresh_token_enc.is_empty() { String::new() } else { crate::config::unprotect(&s.refresh_token_enc).unwrap_or_default() };
        return Some((access, refresh, s.expires_at_ms, s.email, s.name, s.project_id, s.tier));
    }
    // Format Gemini CLI `oauth_creds.json`.
    let access = v["access_token"].as_str().unwrap_or("").to_string();
    let refresh = v["refresh_token"].as_str().unwrap_or("").to_string();
    let exp = v["expiry_date"].as_f64().map(|x| x as i64).unwrap_or(0);
    let (email, name) = decode_id_token_profile(v["id_token"].as_str().unwrap_or(""));
    Some((access, refresh, exp, email, name, String::new(), String::new()))
}

fn decode_id_token_profile(id_token: &str) -> (String, String) {
    let Some(payload) = id_token.split('.').nth(1) else { return (String::new(), String::new()) };
    let Ok(bytes) = URL_SAFE_NO_PAD.decode(payload.trim_end_matches('=')) else { return (String::new(), String::new()) };
    let Ok(v) = serde_json::from_slice::<Value>(&bytes) else { return (String::new(), String::new()) };
    let email = v["email"].as_str().unwrap_or("").to_string();
    let name = v["name"].as_str().unwrap_or("").to_string();
    (email, name)
}

fn refresh_google_token(refresh_token: &str) -> Option<(String, i64)> {
    let cfg = crate::config::get();
    let client_id = cfg.gemini_client_id.trim();
    if client_id.is_empty() || refresh_token.is_empty() {
        return None;
    }
    let secret = if cfg.gemini_client_secret_enc.is_empty() {
        String::new()
    } else {
        crate::config::unprotect(&cfg.gemini_client_secret_enc).unwrap_or_default()
    };
    let mut form: Vec<(&str, &str)> = vec![
        ("client_id", client_id),
        ("refresh_token", refresh_token),
        ("grant_type", "refresh_token"),
    ];
    if !secret.is_empty() {
        form.push(("client_secret", &secret));
    }
    let r: Value = crate::http().post(TOKEN_URL).timeout(Duration::from_secs(10)).send_form(&form).ok()?.into_json().ok()?;
    let access = r["access_token"].as_str()?.to_string();
    let expires_in = r["expires_in"].as_i64().unwrap_or(3600);
    Some((access, now_ms() + expires_in * 1000))
}

fn persist_refreshed_account(cred_path: &Path, access: &str, expires_at_ms: i64, email: &str, name: &str, project_id: &str, tier: &str) {
    if cred_path.file_name().and_then(|n| n.to_str()) != Some("account.json") {
        return;
    }
    let Ok(raw) = std::fs::read_to_string(cred_path) else { return };
    let Ok(mut saved) = serde_json::from_str::<SavedAccount>(&raw) else { return };
    if let Ok(enc) = crate::config::protect(access) {
        saved.access_token_enc = enc;
    }
    saved.expires_at_ms = expires_at_ms;
    if !email.is_empty() {
        saved.email = email.to_string();
    }
    if !name.is_empty() {
        saved.name = name.to_string();
    }
    if !project_id.is_empty() {
        saved.project_id = project_id.to_string();
    }
    if !tier.is_empty() {
        saved.tier = tier.to_string();
    }
    if let Ok(s) = serde_json::to_string_pretty(&saved) {
        let _ = std::fs::write(cred_path, s);
    }
}

fn fetch_userinfo(token: &str) -> (String, String) {
    let Ok(resp) = crate::http().get(USERINFO_URL).set("Authorization", &format!("Bearer {token}")).timeout(Duration::from_secs(8)).call() else {
        return (String::new(), String::new());
    };
    let Ok(v) = resp.into_json::<Value>() else { return (String::new(), String::new()) };
    (v["email"].as_str().unwrap_or("").to_string(), v["name"].as_str().unwrap_or("").to_string())
}

fn load_code_assist(token: &str) -> (String, String) {
    let body = json!({
        "metadata": {
            "ideType": "IDE_UNSPECIFIED",
            "platform": "PLATFORM_UNSPECIFIED",
            "pluginType": "GEMINI"
        }
    });
    let Ok(resp) = crate::http()
        .post(LOAD_CODE_ASSIST)
        .set("Authorization", &format!("Bearer {token}"))
        .set("Content-Type", "application/json")
        .timeout(Duration::from_secs(8))
        .send_json(body)
    else {
        return (String::new(), String::new());
    };
    let Ok(v) = resp.into_json::<Value>() else { return (String::new(), String::new()) };
    let project = v["cloudaicompanionProject"].as_str().unwrap_or("").to_string();
    let tier = v
        .pointer("/paidTier/name")
        .or_else(|| v.pointer("/currentTier/name"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    (project, tier)
}

/// Parse `retrieveUserQuota` response `buckets` into concise Pro / Flash / model usage entries.
pub fn parse_quota_buckets(v: &Value) -> Vec<Value> {
    let Some(buckets) = v["buckets"].as_array() else { return vec![] };
    // Group by logical family so we show clean bars (Gemini Pro, Gemini Flash) instead of 10 duplicates.
    let mut best: HashMap<String, (String, f64, String)> = HashMap::new();
    for b in buckets {
        let model = b["modelId"].as_str().unwrap_or("").to_lowercase();
        if model.is_empty() {
            continue;
        }
        let rem = b["remainingFraction"].as_f64().unwrap_or(1.0).clamp(0.0, 1.0);
        let used = ((1.0 - rem) * 100.0).clamp(0.0, 100.0);
        let reset = b["resetTime"].as_str().unwrap_or("").to_string();
        let (key, label) = if model.contains("pro") {
            ("pro".to_string(), "Gemini Pro".to_string())
        } else if model.contains("flash") {
            ("flash".to_string(), "Gemini Flash".to_string())
        } else {
            (model.clone(), b["modelId"].as_str().unwrap_or("Gemini").to_string())
        };
        match best.get_mut(&key) {
            Some(entry) if used > entry.1 => {
                entry.1 = used;
                if !reset.is_empty() {
                    entry.2 = reset;
                }
            }
            Some(entry) if entry.2.is_empty() && !reset.is_empty() => entry.2 = reset,
            Some(_) => {}
            None => {
                best.insert(key, (label, used, reset));
            }
        }
    }
    let mut keys: Vec<String> = best.keys().cloned().collect();
    keys.sort_by_key(|k| match k.as_str() {
        "pro" => 0,
        "flash" => 1,
        _ => 2,
    });
    keys.into_iter()
        .filter_map(|k| {
            let (label, pct, reset) = best.remove(&k)?;
            Some(json!({ "key": k, "label": label, "pct": pct, "resets_at": if reset.is_empty() { Value::Null } else { Value::String(reset) } }))
        })
        .collect()
}

fn usage_of(id: &str, cred_path: &Path) -> (String, String, String, Option<Value>) {
    let stale = || CACHE.lock().usage.get(id).filter(|(at, _)| at.elapsed() < Duration::from_secs(3600)).map(|(_, v)| v.clone());
    let Some((mut access, refresh, exp_ms, mut email, mut name, mut project, mut tier)) = read_account_tokens(cred_path) else {
        return (String::new(), String::new(), String::new(), stale());
    };
    if access.is_empty() || (exp_ms > 0 && exp_ms < now_ms() + 60_000) {
        if let Some((fresh, new_exp)) = refresh_google_token(&refresh) {
            access = fresh;
            persist_refreshed_account(cred_path, &access, new_exp, &email, &name, &project, &tier);
        } else if access.is_empty() {
            return (email, name, tier, stale());
        }
    }
    if let Some((at, v)) = CACHE.lock().usage.get(id) {
        if at.elapsed() < Duration::from_secs(60) {
            return (email, name, tier, Some(v.clone()));
        }
    }
    if email.is_empty() {
        let (e, n) = fetch_userinfo(&access);
        if !e.is_empty() {
            email = e;
        }
        if !n.is_empty() {
            name = n;
        }
    }
    let (p, t) = load_code_assist(&access);
    if !p.is_empty() {
        project = p;
    }
    if !t.is_empty() {
        tier = t;
    }
    persist_refreshed_account(cred_path, &access, exp_ms, &email, &name, &project, &tier);

    let body = if project.is_empty() { json!({}) } else { json!({ "project": project }) };
    let resp = crate::http()
        .post(RETRIEVE_QUOTA)
        .set("Authorization", &format!("Bearer {access}"))
        .set("Content-Type", "application/json")
        .timeout(Duration::from_secs(8))
        .send_json(body);
    let parsed = match resp {
        Ok(r) => r.into_json::<Value>().ok().map(|v| Value::Array(parse_quota_buckets(&v))),
        Err(e) => {
            let msg = match e {
                ureq::Error::Status(code, _) => format!("HTTP {code}"),
                ureq::Error::Transport(t) => t.kind().to_string(),
            };
            crate::log(&format!("gemini : quotas indisponibles pour « {id} » ({msg})"));
            None
        }
    };
    if let Some(v) = parsed {
        CACHE.lock().usage.insert(id.to_string(), (Instant::now(), v.clone()));
        (email, name, tier, Some(v))
    } else {
        (email, name, tier, stale())
    }
}

/// Tous les comptes Gemini avec leurs quotas (interrogés en parallèle, même format que `claude::accounts_usage`).
pub fn accounts_usage() -> Value {
    let handles: Vec<_> = accounts()
        .into_iter()
        .map(|(id, _dir, cred)| {
            std::thread::spawn(move || {
                let (email, name, tier, usage) = usage_of(&id, &cred);
                json!({
                    "id": id,
                    "email": email,
                    "name": name,
                    "tier": tier,
                    "usage": usage,
                })
            })
        })
        .collect();
    let mut out: Vec<Value> = handles.into_iter().filter_map(|h| h.join().ok()).collect();
    let mut seen: Vec<(String, String)> = vec![];
    for a in out.iter_mut() {
        let email = a["email"].as_str().unwrap_or("").trim().to_lowercase();
        if email.is_empty() {
            continue;
        }
        if let Some((_, first)) = seen.iter().find(|(e, _)| *e == email) {
            a["same_as"] = Value::from(first.clone());
        } else {
            seen.push((email, a["id"].as_str().unwrap_or("").to_string()));
        }
    }
    Value::Array(out)
}

fn find_in_path(name: &str) -> Option<PathBuf> {
    let path_env = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_env) {
        let p = dir.join(name);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

fn next_account_id() -> String {
    let root = accounts_root();
    if !root.join("main").join("account.json").is_file() && !cli_main_creds().is_file() {
        return "main".to_string();
    }
    let mut n = 2;
    while extra_creds_file(&root.join(format!("compte{n}"))).is_some() {
        n += 1;
    }
    format!("compte{n}")
}

fn urlencode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn pkce_oauth(id: &str) -> Result<(), String> {
    let cfg = crate::config::get();
    let client_id = cfg.gemini_client_id.trim().to_string();
    if client_id.is_empty() {
        return Err("Client ID OAuth Google manquant".into());
    }
    let secret = if cfg.gemini_client_secret_enc.is_empty() {
        String::new()
    } else {
        crate::config::unprotect(&cfg.gemini_client_secret_enc).unwrap_or_default()
    };
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let redirect = format!("http://127.0.0.1:{port}/oauth2callback");

    let mut raw_ver = [0u8; 32];
    let mut raw_state = [0u8; 16];
    let rng = SystemRandom::new();
    rng.fill(&mut raw_ver).map_err(|_| "rng failed")?;
    rng.fill(&mut raw_state).map_err(|_| "rng failed")?;
    let verifier = URL_SAFE_NO_PAD.encode(raw_ver);
    let challenge = URL_SAFE_NO_PAD.encode(digest::digest(&digest::SHA256, verifier.as_bytes()).as_ref());
    let state = URL_SAFE_NO_PAD.encode(raw_state);

    let url = format!(
        "{AUTH_URL}?client_id={}&redirect_uri={}&response_type=code&scope={}&access_type=offline&prompt=consent&code_challenge={challenge}&code_challenge_method=S256&state={state}",
        urlencode(&client_id),
        urlencode(&redirect),
        urlencode(SCOPES),
    );
    crate::shell_open(&url)?;

    let deadline = Instant::now() + Duration::from_secs(180);
    let code = loop {
        if Instant::now() > deadline {
            return Err("Délai de connexion Google dépassé".into());
        }
        match listener.accept() {
            Ok((mut stream, _)) => {
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let first = req.lines().next().unwrap_or("");
                let target = first.split_whitespace().nth(1).unwrap_or("");
                let qs = target.split_once('?').map(|x| x.1).unwrap_or("");
                let mut found_code = None;
                let mut found_state = None;
                for pair in qs.split('&') {
                    if let Some((k, v)) = pair.split_once('=') {
                        if k == "code" {
                            found_code = Some(v.to_string());
                        } else if k == "state" {
                            found_state = Some(v.to_string());
                        }
                    }
                }
                let ok = found_code.is_some() && found_state.as_deref() == Some(state.as_str());
                let body = if ok {
                    "<html><body style='font-family:sans-serif;text-align:center;padding:60px'><h2>Compte Gemini connecté !</h2><p>Tu peux fermer cet onglet.</p></body></html>"
                } else {
                    "<html><body style='font-family:sans-serif;text-align:center;padding:60px'><h2>Connexion annulée</h2></body></html>"
                };
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                let _ = stream.write_all(resp.as_bytes());
                if ok {
                    break found_code.unwrap();
                }
                return Err("Connexion Google refusée ou état invalide".into());
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(80)),
            Err(e) => return Err(e.to_string()),
        }
    };

    let mut form: Vec<(&str, &str)> = vec![
        ("client_id", &client_id),
        ("code", &code),
        ("code_verifier", &verifier),
        ("grant_type", "authorization_code"),
        ("redirect_uri", &redirect),
    ];
    if !secret.is_empty() {
        form.push(("client_secret", &secret));
    }
    let tok: Value = crate::http().post(TOKEN_URL).timeout(Duration::from_secs(12)).send_form(&form).map_err(|e| format!("Token Google: {e}"))?.into_json().map_err(|e| e.to_string())?;
    let access = tok["access_token"].as_str().ok_or("Réponse Google sans access_token")?.to_string();
    let refresh = tok["refresh_token"].as_str().unwrap_or("").to_string();
    let expires_in = tok["expires_in"].as_i64().unwrap_or(3600);
    let (email, name) = fetch_userinfo(&access);
    let (project_id, tier) = load_code_assist(&access);

    let dir = accounts_root().join(id);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let saved = SavedAccount {
        email,
        name,
        project_id,
        tier,
        access_token_enc: crate::config::protect(&access)?,
        refresh_token_enc: if refresh.is_empty() { String::new() } else { crate::config::protect(&refresh)? },
        expires_at_ms: now_ms() + expires_in * 1000,
    };
    std::fs::write(dir.join("account.json"), serde_json::to_string_pretty(&saved).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    CACHE.lock().usage.remove(id);
    crate::log(&format!("gemini : compte « {id} » connecté"));
    Ok(())
}

fn spawn_cli_login(id: &str) -> Result<(), String> {
    let dir = accounts_root().join(id);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let cmd_str = if find_in_path("gemini.cmd").is_some() || find_in_path("gemini.exe").is_some() {
        "gemini"
    } else if find_in_path("npx.cmd").is_some() || find_in_path("npx.exe").is_some() {
        "npx --yes @google/gemini-cli"
    } else {
        return Err("Installe Gemini CLI (npm i -g @google/gemini-cli) ou renseigne un Client ID OAuth Google dans Réglages → Comptes.".into());
    };
    use std::os::windows::process::CommandExt;
    std::process::Command::new("cmd")
        .args(["/c", "start", "Connexion Gemini", "cmd", "/k", cmd_str])
        .env("GEMINI_CLI_HOME", &dir)
        .creation_flags(0x0800_0000)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn add_account() -> Result<(), String> {
    let id = next_account_id();
    if !crate::config::get().gemini_client_id.trim().is_empty() {
        pkce_oauth(&id)
    } else {
        spawn_cli_login(&id)
    }
}

pub fn relogin(id: &str) -> Result<(), String> {
    CACHE.lock().usage.remove(id);
    if !crate::config::get().gemini_client_id.trim().is_empty() {
        pkce_oauth(id)
    } else {
        spawn_cli_login(id)
    }
}

pub fn remove_account(id: &str) -> Result<(), String> {
    CACHE.lock().usage.remove(id);
    let dir = accounts_root().join(id);
    if dir.is_dir() {
        std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
        crate::log(&format!("gemini : compte « {id} » retiré"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_groups_quota_buckets() {
        let sample = json!({
            "buckets": [
                { "modelId": "gemini-2.5-pro", "remainingFraction": 0.25, "resetTime": "2026-12-27T00:00:00Z" },
                { "modelId": "gemini-2.5-pro-exp", "remainingFraction": 0.80, "resetTime": "2026-12-27T01:00:00Z" },
                { "modelId": "gemini-2.5-flash", "remainingFraction": 0.90, "resetTime": "2026-12-26T20:00:00Z" }
            ]
        });
        let out = parse_quota_buckets(&sample);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0]["key"], "pro");
        assert!((out[0]["pct"].as_f64().unwrap() - 75.0).abs() < 0.01);
        assert_eq!(out[1]["key"], "flash");
        assert!((out[1]["pct"].as_f64().unwrap() - 10.0).abs() < 0.01);
    }
}

//! Mullvad VPN integration via its official CLI (`mullvad.exe`).

use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::CloseHandle;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

static RELAYS: Lazy<Mutex<Option<(Instant, Vec<Value>)>>> = Lazy::new(Default::default);
static LOCATION: Lazy<Mutex<Option<(Instant, Value)>>> = Lazy::new(Default::default);
static STATUS_CACHE: Lazy<Mutex<Option<(Instant, Value)>>> = Lazy::new(Default::default);

fn run(exe: &Path, args: &[&str], timeout: Duration) -> Result<String, String> {
    let child = Command::new(exe)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| e.to_string())?;
    let pid = child.id();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .spawn(move || {
            let _ = tx.send(child.wait_with_output());
        })
        .map_err(|e| e.to_string())?;
    match rx.recv_timeout(timeout) {
        Ok(Ok(out)) => {
            let so = String::from_utf8_lossy(&out.stdout).into_owned();
            if out.status.success() {
                Ok(so)
            } else {
                let se = String::from_utf8_lossy(&out.stderr);
                let msg = if se.trim().is_empty() { so.trim().to_string() } else { se.trim().to_string() };
                Err(if msg.is_empty() { format!("code {}", out.status.code().unwrap_or(-1)) } else { msg })
            }
        }
        Ok(Err(e)) => Err(e.to_string()),
        Err(_) => {
            use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
            unsafe {
                if let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, pid) {
                    let _ = TerminateProcess(h, 1);
                    let _ = CloseHandle(h);
                }
            }
            Err("délai dépassé".into())
        }
    }
}

pub fn exe() -> Option<PathBuf> {
    let mut cands = vec![];
    for var in ["ProgramFiles", "ProgramW6432"] {
        if let Ok(pf) = std::env::var(var) {
            cands.push(PathBuf::from(pf).join(r"Mullvad VPN\resources\mullvad.exe"));
        }
    }
    cands.push(PathBuf::from(r"C:\Program Files\Mullvad VPN\resources\mullvad.exe"));
    if let Some(p) = cands.into_iter().find(|p| p.is_file()) {
        return Some(p);
    }
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|d| d.join("mullvad.exe"))
        .find(|p| p.is_file())
}

fn cli(args: &[&str], timeout: Duration) -> Result<String, String> {
    let exe = exe().ok_or("Mullvad VPN n'est pas installé")?;
    run(&exe, args, timeout)
}

pub fn parse_location(text: &str) -> Value {
    let line = text.lines().map(str::trim).find(|l| l.to_lowercase().starts_with("location:"));
    let Some(line) = line else { return json!({ "country": null, "city": null }) };
    let val = line[line.find(':').map(|i| i + 1).unwrap_or(0)..].trim().to_lowercase();
    if val.starts_with("custom list") || val == "any" {
        return json!({ "country": null, "city": null });
    }
    if let Some(host) = val.split(|c: char| c.is_whitespace() || c == ',').find(|t| t.matches('-').count() >= 2) {
        let mut it = host.split('-');
        if let (Some(c), Some(ci)) = (it.next(), it.next()) {
            if c.len() == 2 && ci.len() == 3 {
                return json!({ "country": c, "city": ci });
            }
        }
    }
    let toks: Vec<&str> = val
        .split(|c: char| c.is_whitespace() || c == ',' || c == '(' || c == ')')
        .filter(|t| !t.is_empty() && t.chars().all(|c| c.is_ascii_alphabetic()))
        .filter(|t| !["country", "city", "hostname", "any", "location"].contains(t))
        .collect();
    let country = toks.iter().find(|t| t.len() == 2).map(|s| s.to_string());
    let city = toks.iter().find(|t| t.len() == 3).map(|s| s.to_string());
    json!({ "country": country, "city": if country.is_some() { city } else { None } })
}

fn location() -> Value {
    if let Some((t, v)) = LOCATION.lock().as_ref() {
        if t.elapsed() < Duration::from_secs(30) {
            return v.clone();
        }
    }
    let v = cli(&["relay", "get"], Duration::from_secs(5))
        .map(|o| parse_location(&o))
        .unwrap_or(json!({ "country": null, "city": null }));
    *LOCATION.lock() = Some((Instant::now(), v.clone()));
    v
}

fn parse_status_text(text: &str) -> (String, Value) {
    let first = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let low = first.to_lowercase();
    let state = ["disconnecting", "disconnected", "connecting", "connected", "error", "blocked"]
        .into_iter()
        .find(|s| low.starts_with(s))
        .map(|s| if s == "blocked" { "error" } else { s })
        .unwrap_or("unknown")
        .to_string();
    let mut relay = None;
    let (mut country, mut city) = (None, None);
    if let Some(rest) = first.split_once(" to ").map(|x| x.1) {
        let (r, place) = rest.split_once(" in ").unwrap_or((rest, ""));
        relay = Some(r.trim().to_string());
        if let Some((ci, co)) = place.rsplit_once(',') {
            city = Some(ci.trim().to_string());
            country = Some(co.trim().trim_end_matches('.').to_string());
        }
    }
    let ip = regex::Regex::new(r"IPv4:\s*([0-9.]+)")
        .ok()
        .and_then(|re| re.captures(text))
        .map(|c| c[1].to_string());
    if country.is_none() {
        if let Some(l) = text.lines().map(str::trim).find(|l| l.to_lowercase().starts_with("visible location:")) {
            let v = l.split_once(':').map(|x| x.1).unwrap_or("").split(". ").next().unwrap_or("").trim();
            if let Some((co, ci)) = v.split_once(',') {
                country = Some(co.trim().to_string());
                city = Some(ci.trim().trim_end_matches('.').to_string());
            } else if !v.is_empty() {
                country = Some(v.trim_end_matches('.').to_string());
            }
        }
    }
    (state, json!({ "country": country, "city": city, "relay": relay, "ip": ip }))
}

pub fn status() -> Value {
    if let Some((t, v)) = STATUS_CACHE.lock().as_ref() {
        if t.elapsed() < Duration::from_millis(2500) {
            return v.clone();
        }
    }
    let v = status_fresh();
    *STATUS_CACHE.lock() = Some((Instant::now(), v.clone()));
    v
}

pub fn invalidate() {
    *STATUS_CACHE.lock() = None;
}

pub fn status_fresh() -> Value {
    if exe().is_none() {
        return json!({ "installed": false, "state": "unknown", "country": null, "city": null, "relay": null, "ip": null,
                       "location": { "country": null, "city": null } });
    }
    let (state, info) = match cli(&["status", "-j"], Duration::from_secs(5))
        .ok()
        .and_then(|o| serde_json::from_str::<Value>(o.trim()).ok())
    {
        Some(j) => {
            let state = j["state"].as_str().unwrap_or("unknown").to_lowercase();
            let loc = &j["details"]["location"];
            let ip = loc["ipv4"].as_str().or(loc["ipv6"].as_str());
            let relay = if state == "connected" || state == "connecting" { loc["hostname"].as_str() } else { None };
            (state, json!({ "country": loc["country"].as_str(), "city": loc["city"].as_str(), "relay": relay, "ip": ip }))
        }
        None => match cli(&["status"], Duration::from_secs(5)) {
            Ok(t) => parse_status_text(&t),
            Err(e) => {
                crate::log(&format!("mullvad status : {e}"));
                ("unknown".to_string(), json!({}))
            }
        },
    };
    let state = match state.as_str() {
        "connected" | "connecting" | "disconnected" | "disconnecting" | "error" => state,
        _ => "unknown".into(),
    };
    let app = exe()
        .and_then(|e| Some(e.parent()?.parent()?.join("Mullvad VPN.exe")))
        .filter(|p| p.is_file())
        .map(|p| p.to_string_lossy().into_owned());
    json!({
        "installed": true,
        "app": app,
        "state": state,
        "country": info["country"],
        "city": info["city"],
        "relay": info["relay"],
        "ip": info["ip"],
        "location": location(),
    })
}

pub fn connect(on: bool) -> Result<(), String> {
    invalidate();
    cli(&[if on { "connect" } else { "disconnect" }], Duration::from_secs(10)).map(|_| ())
}

pub fn parse_relays(text: &str) -> Vec<Value> {
    let code = |s: &str, n: usize| -> Option<(String, String)> {
        let s = s.split(" @ ").next()?.trim_end();
        let open = s.rfind('(')?;
        let c = s[open + 1..].strip_suffix(')')?.trim();
        (c.len() == n && c.chars().all(|x| x.is_ascii_alphanumeric()))
            .then(|| (s[..open].trim().to_string(), c.to_lowercase()))
    };
    let mut out: Vec<Value> = vec![];
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let tabs = line.chars().take_while(|c| *c == '\t').count();
        let body = line.trim();
        if tabs == 0 {
            if let Some((name, c)) = code(body, 2) {
                out.push(json!({ "code": c, "name": name, "cities": [] }));
            }
        } else if tabs == 1 {
            if let (Some((name, c)), Some(last)) = (code(body, 3), out.last_mut()) {
                if let Some(cities) = last["cities"].as_array_mut() {
                    cities.push(json!({ "code": c, "name": name }));
                }
            }
        }
    }
    out.retain(|c| c["cities"].as_array().map(|a| !a.is_empty()).unwrap_or(false));
    out
}

pub fn relays() -> Result<Vec<Value>, String> {
    if let Some((t, v)) = RELAYS.lock().as_ref() {
        if t.elapsed() < Duration::from_secs(600) && !v.is_empty() {
            return Ok(v.clone());
        }
    }
    let v = parse_relays(&cli(&["relay", "list"], Duration::from_secs(10))?);
    if v.is_empty() {
        return Err("Liste des serveurs Mullvad vide".into());
    }
    *RELAYS.lock() = Some((Instant::now(), v.clone()));
    Ok(v)
}

pub fn set_location(country: &str, city: Option<&str>) -> Result<(), String> {
    invalidate();
    let country = country.trim().to_lowercase();
    let city = city.map(|c| c.trim().to_lowercase()).filter(|c| !c.is_empty());
    let ok = |s: &str, n: usize| s.len() == n && s.chars().all(|c| c.is_ascii_alphanumeric());
    if !(ok(&country, 2) || country == "any") || city.as_deref().map(|c| !ok(c, 3)).unwrap_or(false) {
        return Err("Lieu invalide".into());
    }
    let mut args = vec!["relay", "set", "location", country.as_str()];
    if let Some(c) = city.as_deref() {
        args.push(c);
    }
    cli(&args, Duration::from_secs(10))?;
    *LOCATION.lock() = None;
    let st = cli(&["status", "-j"], Duration::from_secs(5))
        .ok()
        .and_then(|o| serde_json::from_str::<Value>(o.trim()).ok())
        .and_then(|j| j["state"].as_str().map(str::to_lowercase))
        .unwrap_or_default();
    if st == "connected" || st == "connecting" {
        cli(&["reconnect"], Duration::from_secs(10))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mullvad_formats() {
        let loc = parse_location("Generic constraints\n    Location:               country jp\n    Provider(s):            any\n");
        assert_eq!(loc["country"], "jp");
        assert!(loc["city"].is_null());
        let loc = parse_location("    Location:               city got, se\n");
        assert_eq!((loc["country"].as_str(), loc["city"].as_str()), (Some("se"), Some("got")));
        let loc = parse_location("    Location:               city got, se, hostname se-got-wg-001\n");
        assert_eq!((loc["country"].as_str(), loc["city"].as_str()), (Some("se"), Some("got")));
        let r = parse_relays(
            "Albania (al)\n\tTirana (tia) @ 41.32795°N, 19.81902°W\n\t\tal-tia-wg-001 (45.142.26.2) - hosted by iRegister (rented)\n\n\
             Australia (au)\n\tAdelaide (adl) @ -34.9°N, 138.5°W\n\t\tau-adl-wg-301 (1.2.3.4) - hosted by x (rented)\n\tBrisbane (bne) @ 1°N, 2°W\n",
        );
        assert_eq!(r.len(), 2);
        assert_eq!(r[1]["cities"][1]["code"], "bne");
        assert_eq!(r[1]["name"], "Australia");
    }
}

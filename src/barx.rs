//! Barre des tâches, le reste : préférences (gérées par l'UI), fenêtre « Paramètres de la barre »,
//! aperçus des fenêtres (vignettes DWM dessinées sur la barre), température et météo.
//! Rien ne tourne en fond tant qu'un widget ne le demande pas.

use crate::{config, log};
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde::Deserialize;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::*;

/* ====================== préférences ====================== */

pub fn prefs_get() -> serde_json::Value {
    let c = config::get();
    serde_json::json!({
        "prefs": c.bar_prefs,
        "size": c.bar_size,
        "autohide": c.bar_autohide,
        "hide_native": c.bar_hide_native,
        "pins": c.bar_pins,
        "enabled": c.bar,
    })
}

pub fn prefs_set(app: &AppHandle, prefs: serde_json::Value) {
    if !prefs.is_object() {
        return;
    }
    let _ = config::update(|c| c.bar_prefs = prefs.clone());
    let _ = app.emit("bar-prefs", prefs);
}

/// Réglages qui touchent à la place de la barre (taille, masquage) : la barre est replacée.
pub fn opt_set(app: &AppHandle, key: &str, value: serde_json::Value) {
    let _ = config::update(|c| match key {
        "size" => {
            if let Some(s) = value.as_str().filter(|s| ["s", "m", "l", "xl"].contains(s)) {
                c.bar_size = s.into();
            }
        }
        "autohide" => c.bar_autohide = value.as_bool().unwrap_or(c.bar_autohide),
        "hide_native" => c.bar_hide_native = value.as_bool().unwrap_or(c.bar_hide_native),
        _ => {}
    });
    crate::taskbar::apply(app);
    let _ = app.emit("bar-prefs-opts", prefs_get());
}

/// Petite fenêtre dédiée, créée à la demande et détruite à la fermeture.
pub fn show_settings(app: &AppHandle, section: Option<String>) {
    if let Some(w) = app.get_webview_window("barset") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        if let Some(s) = section {
            let _ = w.emit("barset-section", s);
        }
        return;
    }
    let url = match &section {
        Some(s) => format!("bar-settings.html#{s}"),
        None => "bar-settings.html".into(),
    };
    let r = tauri::WebviewWindowBuilder::new(app, "barset", tauri::WebviewUrl::App(url.into()))
        .title(if config::lang() == "fr" { "Paramètres de la barre" } else { "Taskbar settings" })
        .inner_size(860.0, 600.0)
        .min_inner_size(700.0, 480.0)
        .center()
        .theme(Some(tauri::Theme::Dark))
        .transparent(true)
        .effects(tauri::window::EffectsBuilder::new().effect(tauri::window::Effect::Mica).build())
        .additional_browser_args(crate::BROWSER_ARGS)
        .build();
    if let Err(e) = r {
        log(&format!("paramètres de la barre : {e}"));
    }
}

/* ====================== aperçus des fenêtres (vignettes DWM) ====================== */

#[derive(Deserialize)]
pub struct Thumb {
    pub id: i64,
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
    #[serde(default)]
    pub w: f64,
    #[serde(default)]
    pub h: f64,
}

/// (barre qui l'affiche, fenêtre, vignette) actuellement enregistrées (une barre par écran).
static THUMBS: Lazy<Mutex<Vec<(isize, i64, isize)>>> = Lazy::new(|| Mutex::new(vec![]));

/// Met à jour les vignettes : celles absentes de la liste sont retirées ; w = 0 → enregistrée mais cachée
/// (pour connaître sa taille). Renvoie la taille de chaque fenêtre source (px).
pub fn thumbs(win: &tauri::WebviewWindow, list: Vec<Thumb>) -> Vec<serde_json::Value> {
    let dest = HWND(win.hwnd().map(|h| h.0).unwrap_or(std::ptr::null_mut()));
    if dest.0.is_null() {
        return vec![];
    }
    let dv = dest.0 as isize;
    let scale = win.scale_factor().unwrap_or(1.0);
    let mut cur = THUMBS.lock();
    let mut out = vec![];
    unsafe {
        cur.retain(|(d, id, t)| {
            // vignettes d'une barre disparue, ou plus demandées par cette barre
            let keep = if *d == dv { list.iter().any(|x| x.id == *id) } else { windows::Win32::UI::WindowsAndMessaging::IsWindow(Some(HWND(*d as _))).as_bool() };
            if !keep {
                let _ = DwmUnregisterThumbnail(*t);
            }
            keep
        });
        for t in &list {
            let h = match cur.iter().find(|(d, id, _)| *d == dv && *id == t.id) {
                Some((_, _, h)) => *h,
                None => match DwmRegisterThumbnail(dest, HWND(t.id as isize as _)) {
                    Ok(h) => {
                        cur.push((dv, t.id, h));
                        h
                    }
                    Err(_) => continue,
                },
            };
            let size = DwmQueryThumbnailSourceSize(h).unwrap_or_default();
            let visible = t.w > 1.0 && t.h > 1.0;
            let props = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY | DWM_TNP_SOURCECLIENTAREAONLY,
                rcDestination: RECT {
                    left: (t.x * scale).round() as i32,
                    top: (t.y * scale).round() as i32,
                    right: ((t.x + t.w) * scale).round() as i32,
                    bottom: ((t.y + t.h) * scale).round() as i32,
                },
                opacity: 255,
                fVisible: visible.into(),
                fSourceClientAreaOnly: false.into(),
                ..Default::default()
            };
            let _ = DwmUpdateThumbnailProperties(h, &props);
            out.push(serde_json::json!({ "id": t.id, "w": size.cx, "h": size.cy }));
        }
    }
    out
}

/* ====================== température du processeur ====================== */

/// Dernière mesure (°C × 10, 0 = inconnue) ; le fil ne mesure que si un widget l'a demandée récemment.
static TEMP: AtomicU64 = AtomicU64::new(0);
static TEMP_WANTED: Lazy<Mutex<Instant>> = Lazy::new(|| Mutex::new(Instant::now()));
static TEMP_THREAD: AtomicBool = AtomicBool::new(false);
static TEMP_NONE: AtomicBool = AtomicBool::new(false);

pub fn temp() -> Option<f64> {
    *TEMP_WANTED.lock() = Instant::now();
    if !TEMP_THREAD.swap(true, SeqCst) {
        let _ = std::thread::Builder::new().name("bar-temp".into()).spawn(temp_loop);
    }
    let v = TEMP.load(SeqCst);
    (v > 0).then(|| v as f64 / 10.0)
}

fn temp_loop() {
    use windows::core::BSTR;
    use windows::Win32::System::Com::*;
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::System::Wmi::*;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let svc = (|| -> windows::core::Result<IWbemServices> {
            let loc: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
            let svc = loc.ConnectServer(&BSTR::from("ROOT\\CIMV2"), &BSTR::new(), &BSTR::new(), &BSTR::new(), 0, &BSTR::new(), None)?;
            CoSetProxyBlanket(&svc, 10, 0, None, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE, None, EOAC_NONE)?;
            Ok(svc)
        })();
        let Ok(svc) = svc else {
            TEMP_THREAD.store(false, SeqCst);
            return;
        };
        loop {
            if TEMP_WANTED.lock().elapsed() > Duration::from_secs(15) {
                // plus personne ne regarde : on s'arrête (relancé au prochain appel)
                TEMP_THREAD.store(false, SeqCst);
                return;
            }
            if !TEMP_NONE.load(SeqCst) {
                let mut best: u32 = 0;
                if let Ok(en) = svc.ExecQuery(
                    &BSTR::from("WQL"),
                    &BSTR::from("SELECT Temperature FROM Win32_PerfFormattedData_Counters_ThermalZoneInformation"),
                    WBEM_FLAG_RETURN_IMMEDIATELY | WBEM_FLAG_FORWARD_ONLY,
                    None,
                ) {
                    loop {
                        let mut objs: [Option<IWbemClassObject>; 1] = [None];
                        let mut n = 0u32;
                        if en.Next(2000, &mut objs, &mut n).is_err() || n == 0 {
                            break;
                        }
                        let Some(o) = objs[0].take() else { break };
                        let mut v = VARIANT::default();
                        if o.Get(windows::core::w!("Temperature"), 0, &mut v, None, None).is_ok() {
                            best = best.max(variant_u32(&v));
                        }
                    }
                }
                // en kelvins ; une valeur hors 0–120 °C n'est pas une vraie mesure
                if best > 273 && best < 393 {
                    TEMP.store(((best as f64 - 273.15) * 10.0).round() as u64, SeqCst);
                } else {
                    TEMP_NONE.store(true, SeqCst);
                    TEMP.store(0, SeqCst);
                }
            }
            std::thread::sleep(Duration::from_secs(4));
        }
    }
}

fn variant_u32(v: &windows::Win32::System::Variant::VARIANT) -> u32 {
    use windows::Win32::System::Variant::*;
    unsafe {
        let inner = &v.Anonymous.Anonymous;
        match inner.vt {
            VT_UI1 => inner.Anonymous.bVal as u32,
            VT_I4 => inner.Anonymous.lVal.max(0) as u32,
            VT_UI4 => inner.Anonymous.ulVal,
            VT_I2 => inner.Anonymous.iVal.max(0) as u32,
            VT_BSTR => inner.Anonymous.bstrVal.to_string().trim().parse().unwrap_or(0),
            _ => 0,
        }
    }
}

/* ====================== météo (Open-Meteo, gratuit, sans clé) ====================== */
// Seule la ville choisie par l'utilisateur (ou ses coordonnées) part vers Open-Meteo.

fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

pub fn weather_search(q: &str) -> Result<serde_json::Value, String> {
    let lang = if config::lang() == "fr" { "fr" } else { "en" };
    let url = format!("https://geocoding-api.open-meteo.com/v1/search?name={}&count=8&language={lang}&format=json", enc(q.trim()));
    let v: serde_json::Value = crate::http().get(&url).call().map_err(|e| e.to_string())?.into_json().map_err(|e| e.to_string())?;
    let list = v["results"].as_array().cloned().unwrap_or_default();
    Ok(serde_json::Value::Array(
        list.into_iter()
            .map(|r| {
                serde_json::json!({
                    "name": r["name"], "admin": r["admin1"], "country": r["country"], "cc": r["country_code"],
                    "lat": r["latitude"], "lon": r["longitude"],
                })
            })
            .collect(),
    ))
}

static WEATHER: Lazy<Mutex<Option<(String, Instant, serde_json::Value)>>> = Lazy::new(|| Mutex::new(None));

pub fn weather(lat: f64, lon: f64, unit: &str) -> Result<serde_json::Value, String> {
    let key = format!("{lat:.3},{lon:.3},{unit}");
    if let Some((k, t, v)) = WEATHER.lock().as_ref() {
        if *k == key && t.elapsed() < Duration::from_secs(10 * 60) {
            return Ok(v.clone());
        }
    }
    let tu = if unit == "f" { "&temperature_unit=fahrenheit&wind_speed_unit=mph" } else { "" };
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat:.4}&longitude={lon:.4}\
         &current=temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,is_day,wind_speed_10m\
         &hourly=temperature_2m,weather_code,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min,sunrise,sunset,precipitation_probability_max\
         &timezone=auto&forecast_days=5{tu}"
    );
    let v: serde_json::Value = crate::http().get(&url).call().map_err(|e| e.to_string())?.into_json().map_err(|e| e.to_string())?;
    *WEATHER.lock() = Some((key, Instant::now(), v.clone()));
    Ok(v)
}

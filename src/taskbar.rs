//! Barre des tâches WowIsland : une fenêtre « bar » en bas de l'écran principal qui prend la place de celle
//! de Windows (AppBar : l'écran utile est réduit d'autant, les fenêtres agrandies s'arrêtent au-dessus).
//!
//! - Liste des fenêtres : un crochet WinEvent (pas de sondage) signale créations, fermetures, titres et
//!   changements de fenêtre active ; on relit alors la liste (filtre Alt-Tab) et on l'envoie si elle a changé.
//! - Barre de Windows : passée en « masquer automatiquement » puis cachée ; son état d'origine est noté dans
//!   la config et remis à la sortie (ou au lancement suivant si WowIsland s'est arrêté brutalement).
//! - Verre : le fond d'écran, découpé à l'endroit de la barre, est envoyé à l'UI qui le réfracte en CSS/SVG.
//! - La fenêtre dépasse au-dessus de la bande réservée (zone transparente pour les menus) : le clic n'y est
//!   capté que sur les zones signalées par l'UI, comme pour l'île.

use crate::{audio, config, log, overlay, BROWSER_ARGS};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use once_cell::sync::{Lazy, OnceCell};
use parking_lot::Mutex;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{channel, Sender};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use windows::core::{w, BOOL, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_LWIN};
use windows::Win32::UI::Shell::{SHAppBarMessage, ABE_BOTTOM, ABM_GETSTATE, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, ABM_SETSTATE, ABS_ALWAYSONTOP, ABS_AUTOHIDE, APPBARDATA};
use windows::Win32::UI::WindowsAndMessaging::*;

mod flash;
mod sec;

/// Hauteur réservée en bas de l'écran (px logiques) selon la taille choisie : compacte, normale, grande.
pub fn band_for(size: &str) -> f64 {
    match size {
        "s" => 52.0,
        "m" => 58.0,
        "xl" => 72.0,
        _ => 64.0,
    }
}
/// Zone transparente au-dessus de la bande quand un menu/aperçu/édition est ouvert.
pub const POP: f64 = 400.0;
/// Zone transparente au repos (juste assez pour la barre + les info-bulles) : surface GPU DirectComposition ×4,3 plus petite.
pub const POP_IDLE: f64 = 44.0;
const CALLBACK_MSG: u32 = 0x8000 + 0x51; // WM_APP + 0x51 (notifications AppBar, ignorées)

static APP: OnceCell<AppHandle> = OnceCell::new();
static BAR_HWND: AtomicIsize = AtomicIsize::new(0);
static REGISTERED: AtomicBool = AtomicBool::new(false);
static NATIVE_HIDDEN: AtomicBool = AtomicBool::new(false);
static PEEK: AtomicBool = AtomicBool::new(false);
static FULLSCREEN: AtomicBool = AtomicBool::new(false);
static POP_OPEN: AtomicBool = AtomicBool::new(false);
static FS_GEN: AtomicU64 = AtomicU64::new(0);
/// Dernière fenêtre active hors WowIsland (le clic sur la barre ne l'active pas).
static LAST_FG: AtomicIsize = AtomicIsize::new(0);
static TRAY: AtomicIsize = AtomicIsize::new(0);
static TX: OnceCell<Mutex<Sender<u8>>> = OnceCell::new();
static THREADS: AtomicBool = AtomicBool::new(false);
/// Rectangle voulu pour la fenêtre (px physiques) : vérifié chaque seconde.
static TARGET: Lazy<Mutex<Option<RECT>>> = Lazy::new(|| Mutex::new(None));
/// Un changement de réglages à la fois (activer / retirer la barre).
static APPLY_LOCK: Lazy<Mutex<()>> = Lazy::new(|| Mutex::new(()));
/// Le fil principal ne répond plus : la barre de Windows a été remise en attendant.
static HUNG: AtomicBool = AtomicBool::new(false);
/// Dernier « pouls » du fil principal (ms depuis le lancement).
static PULSE: AtomicU64 = AtomicU64::new(0);
static T0: Lazy<Instant> = Lazy::new(Instant::now);
/// État d'origine de la barre de Windows, gardé hors config (lisible même si la config est verrouillée).
static SAVED_STATE: AtomicU64 = AtomicU64::new(u64::MAX);
static GUARD: AtomicBool = AtomicBool::new(false);
static FIX_LOGS: AtomicU64 = AtomicU64::new(0);

/// Géométrie de la fenêtre (px physiques) pour le test du curseur.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Geom {
    x: i32,
    y: i32,
    w: f64,
    h: f64,
    scale: f64,
    /// bas de l'écran (px physiques), pour le masquage automatique
    bottom: i32,
    /// hauteur de la bande (px logiques)
    band: f64,
}
static GEOM: Lazy<Mutex<Option<Geom>>> = Lazy::new(|| Mutex::new(None));
static RECTS: Lazy<Mutex<Vec<overlay::Rect>>> = Lazy::new(|| Mutex::new(vec![]));
static BAR_RECTS_VER: AtomicU64 = AtomicU64::new(1);
static INSIDE: AtomicBool = AtomicBool::new(false);
/// Masquage automatique : barre sortie ou rentrée, et depuis quand le curseur l'a quittée.
static REVEALED: AtomicBool = AtomicBool::new(true);
static LEFT_AT: Lazy<Mutex<Option<Instant>>> = Lazy::new(|| Mutex::new(None));
static HOLD_UNTIL: Lazy<Mutex<Option<Instant>>> = Lazy::new(|| Mutex::new(None));
/// Bouton de la souris enfoncé au passage précédent (pour repérer un clic ailleurs que sur la barre).
static PREV_BTN: AtomicBool = AtomicBool::new(false);
/// « Masquer automatiquement », relu au plus toutes les 500 ms (le test du curseur tourne 60 fois/s).
static AUTOHIDE: AtomicBool = AtomicBool::new(false);
static AUTOHIDE_AT: AtomicU64 = AtomicU64::new(0);

fn autohide() -> bool {
    let now = T0.elapsed().as_millis() as u64 + 1;
    let at = AUTOHIDE_AT.load(SeqCst);
    if at == 0 || now.saturating_sub(at) > 500 {
        AUTOHIDE.store(config::get().bar_autohide, SeqCst);
        AUTOHIDE_AT.store(now, SeqCst);
    }
    AUTOHIDE.load(SeqCst)
}

static LIST: Lazy<Mutex<(String, Vec<WinInfo>)>> = Lazy::new(Default::default);
static EXES: Lazy<Mutex<HashMap<u32, String>>> = Lazy::new(Default::default);
static ICONS: Lazy<Mutex<HashMap<String, Option<serde_json::Value>>>> = Lazy::new(Default::default);
static WALL: Lazy<Mutex<Option<String>>> = Lazy::new(|| Mutex::new(None));
static WALL_SIG: AtomicU64 = AtomicU64::new(0);

#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct WinInfo {
    pub id: i64,
    pub title: String,
    pub exe: String,
    pub active: bool,
    pub min: bool,
    /// demande l'attention (bouton orange de Windows)
    pub flash: bool,
    /// écran où se trouve la fenêtre (HMONITOR), pour l'option « fenêtres de cet écran »
    pub mon: i64,
}

fn hwnd(v: isize) -> HWND {
    HWND(v as *mut _)
}

/* ====================== démarrage / arrêt ====================== */

/// Au lancement : remet la barre Windows si un arrêt brutal l'a laissée cachée, puis affiche la nôtre si activée.
pub fn start(app: &AppHandle) {
    let _ = APP.set(app.clone());
    let c = config::get();
    if c.native_taskbar_saved.is_some() && !(c.bar && c.bar_hide_native) {
        restore_native();
    }
    if c.bar {
        enable(app);
    }
}

/// Après un changement de réglages.
///
/// Toujours sur un fil à part : `save_settings` est une commande synchrone, exécutée sur le fil principal
/// à l'intérieur du rappel IPC de WebView2. Y créer la fenêtre de la barre (WebView) bloquait l'appli pour
/// de bon (limite connue de WebView2), et la barre de Windows restait cachée.
pub fn apply(app: &AppHandle) {
    let a = app.clone();
    let _ = std::thread::Builder::new().name("bar-apply".into()).spawn(move || {
        let _g = APPLY_LOCK.lock();
        let c = config::get();
        let exists = a.get_webview_window("bar").is_some();
        if c.bar && !exists {
            enable(&a);
        } else if !c.bar && exists {
            disable(&a);
        } else if c.bar {
            if c.bar_hide_native && !NATIVE_HIDDEN.load(SeqCst) {
                hide_native();
            } else if !c.bar_hide_native && NATIVE_HIDDEN.load(SeqCst) {
                restore_native();
            }
            AUTOHIDE_AT.store(0, SeqCst);
            if !REVEALED.swap(true, SeqCst) {
                // masquage auto retiré pendant que la barre était rangée : elle doit réapparaître
                let _ = a.emit("bar-reveal", true);
            }
            later_place(&a);
            let _ = a.emit("bar-config", config_json());
            sec::sync(&a);
            sec::place_all(true);
        }
    });
}

fn enable(app: &AppHandle) {
    let t0 = Instant::now();
    // Crochets d'abord : si la barre de Windows tente de réapparaître pendant qu'elle passe en masquage
    // automatique, elle est recachée aussitôt (sinon elle restait par-dessus la nôtre au premier lancement).
    if !THREADS.swap(true, SeqCst) {
        let a = app.clone();
        std::thread::Builder::new().name("bar-hook".into()).spawn(move || hook_thread(a)).ok();
        let a = app.clone();
        std::thread::Builder::new().name("bar-watch".into()).spawn(move || watch_thread(a)).ok();
        let a = app.clone();
        std::thread::Builder::new().name("bar-pulse".into()).spawn(move || pulse_thread(a)).ok();
    }
    // réactivation juste après un retrait : l'ancienne fenêtre met un instant à disparaître
    for _ in 0..40 {
        if app.get_webview_window("bar").is_none() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    import_pins_once();
    sync_native_pins();
    if !PIN_WATCH.swap(true, SeqCst) {
        std::thread::Builder::new().name("bar-pins".into()).spawn(pins_watch_thread).ok();
    }
    preload_wall();
    let built = WebviewWindowBuilder::new(app, "bar", WebviewUrl::App("bar.html".into()))
        .title("WowIsland Bar")
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .focused(false)
        .visible(false)
        .additional_browser_args(BROWSER_ARGS)
        .build();
    let win = match built {
        Ok(w) => w,
        Err(e) => {
            log(&format!("barre : fenêtre impossible ({e})"));
            restore_native();
            return;
        }
    };
    let h = overlay::hwnd_of(&win);
    BAR_HWND.store(h.0 as isize, SeqCst);
    unsafe {
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
        SetWindowLongPtrW(h, GWL_EXSTYLE, ex | (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) as isize);
    }
    let _ = win.set_ignore_cursor_events(true);
    INSIDE.store(false, SeqCst);
    REVEALED.store(true, SeqCst);
    let built_ms = t0.elapsed().as_millis();
    if config::get().bar_hide_native {
        hide_native();
    }
    place(app);
    let _ = win.show();
    // nos icônes de notification (relayées à l'explorateur)
    crate::tray::start(app);
    // la barre Windows met un instant à passer en masquage auto : on la surveille et on se recale
    later_place(app);
    refresh(app, true);
    log(&format!("barre : affichée (fenêtre {built_ms} ms, total {} ms)", t0.elapsed().as_millis()));
}

fn disable(app: &AppHandle) {
    crate::tray::stop();
    sec::destroy_all(app);
    unregister();
    *GEOM.lock() = None;
    *TARGET.lock() = None;
    BAR_HWND.store(0, SeqCst);
    if let Some(w) = app.get_webview_window("bar") {
        let _ = w.destroy();
    }
    for _ in 0..40 {
        if app.get_webview_window("bar").is_none() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    restore_native();
    log("barre : retirée");
}

/// À la sortie de WowIsland : rend l'écran et la barre de Windows.
pub fn shutdown() {
    unregister();
    sec::shutdown();
    // avant d'arrêter notre relais des icônes : les messages AppBar passent par une fenêtre « Shell_TrayWnd »
    if NATIVE_HIDDEN.load(SeqCst) || config::get().native_taskbar_saved.is_some() {
        restore_native();
    }
    crate::tray::stop();
}

fn later_place(app: &AppHandle) {
    let a = app.clone();
    std::thread::spawn(move || {
        // pendant 6 s : la barre de Windows reste cachée, et on se recale quand elle libère sa place
        for i in 1..=30 {
            std::thread::sleep(Duration::from_millis(200));
            ensure_native_hidden();
            if matches!(i, 1 | 2 | 5 | 10 | 20 | 30) {
                place(&a);
            }
        }
    });
}

/// Recache la barre de Windows si elle est revenue (touche Windows, explorateur, passage en masquage auto…).
fn ensure_native_hidden() {
    if !NATIVE_HIDDEN.load(SeqCst) || PEEK.load(SeqCst) {
        return;
    }
    if let Some(t) = tray() {
        unsafe {
            if IsWindowVisible(t).as_bool() {
                let _ = ShowWindow(t, SW_HIDE);
            }
        }
    }
    sec::hide_native_secondary();
}

/* ====================== AppBar : réservation du bas de l'écran ====================== */

fn abd(h: HWND) -> APPBARDATA {
    APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, hWnd: h, uCallbackMessage: CALLBACK_MSG, uEdge: ABE_BOTTOM, ..Default::default() }
}

fn unregister() {
    if REGISTERED.swap(false, SeqCst) {
        let mut d = abd(hwnd(BAR_HWND.load(SeqCst)));
        unsafe { SHAppBarMessage(ABM_REMOVE, &mut d) };
    }
}

/// Écran principal (px physiques) et son échelle, lus directement (sans attendre le fil principal).
fn primary() -> (i32, i32, i32, i32, f64) {
    unsafe {
        let m = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(m, &mut mi);
        let (mut dx, mut dy) = (96u32, 96u32);
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let r = mi.rcMonitor;
        (r.left, r.top, r.right - r.left, r.bottom - r.top, dx.max(48) as f64 / 96.0)
    }
}

/// Met la fenêtre exactement sur `r` (px physiques).
///
/// Si la fenêtre est née sur l'autre écran (échelle différente, ex. 125 % contre 100 %), Windows la
/// redimensionne en arrivant sur l'écran principal : elle se retrouvait trop petite et trop haute, par-dessus
/// la barre de Windows, et les clics tombaient à côté. On recommence donc jusqu'à ce qu'elle soit juste.
fn fit(h: HWND, r: RECT) {
    if h.0.is_null() {
        return;
    }
    unsafe {
        let own = GetWindowThreadProcessId(h, None) == GetCurrentThreadId();
        for i in 0..4 {
            let mut cur = RECT::default();
            let _ = GetWindowRect(h, &mut cur);
            if cur == r {
                return;
            }
            if i > 0 && FIX_LOGS.fetch_add(1, SeqCst) < 6 {
                log(&format!(
                    "barre : fenêtre recalée ({}x{} en {},{} → {}x{} en {},{})",
                    cur.right - cur.left,
                    cur.bottom - cur.top,
                    cur.left,
                    cur.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    r.left,
                    r.top
                ));
            }
            let mut f = SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER;
            if !own {
                // depuis un autre fil : sans attendre le fil principal (jamais d'interblocage)
                f |= SWP_ASYNCWINDOWPOS;
            }
            let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, f);
            if !own {
                std::thread::sleep(Duration::from_millis(40));
            }
        }
    }
}

/// Bas de l'écran que le système nous laisserait maintenant (les autres barres déduites).
fn free_bottom() -> Option<i32> {
    let h = hwnd(BAR_HWND.load(SeqCst));
    if h.0.is_null() || !REGISTERED.load(SeqCst) {
        return None;
    }
    let (mx, my, mw, mh, scale) = primary();
    let band = (band_for(&config::get().bar_size) * scale).round() as i32;
    let mut d = abd(h);
    d.rc = RECT { left: mx, top: my + mh - band, right: mx + mw, bottom: my + mh };
    unsafe { SHAppBarMessage(ABM_QUERYPOS, &mut d) };
    (d.rc.bottom > my && d.rc.bottom <= my + mh).then_some(d.rc.bottom)
}

/// Place la fenêtre : bande réservée en bas (sauf en masquage auto), zone des menus au-dessus.
fn place(_app: &AppHandle) {
    let h = hwnd(BAR_HWND.load(SeqCst));
    if h.0.is_null() {
        return;
    }
    let (mx, my, mw, mh, scale) = primary();
    let band_l = band_for(&config::get().bar_size);
    let band = (band_l * scale).round() as i32;
    let pop_l = if POP_OPEN.load(SeqCst) { POP } else { POP_IDLE };
    let pop = (pop_l * scale).round() as i32;
    let autohide = config::get().bar_autohide;
    let mut bottom = my + mh;
    unsafe {
        if autohide {
            unregister();
        } else {
            let mut d = abd(h);
            if !REGISTERED.load(SeqCst) {
                if SHAppBarMessage(ABM_NEW, &mut d) != 0 {
                    REGISTERED.store(true, SeqCst);
                }
            }
            d.rc = RECT { left: mx, top: my + mh - band, right: mx + mw, bottom: my + mh };
            SHAppBarMessage(ABM_QUERYPOS, &mut d);
            d.rc.top = d.rc.bottom - band;
            SHAppBarMessage(ABM_SETPOS, &mut d);
            if d.rc.bottom > my && d.rc.bottom <= my + mh {
                bottom = d.rc.bottom;
            }
        }
    }
    let y = bottom - band - pop;
    let g = Geom { x: mx, y, w: mw as f64 / scale, h: (band + pop) as f64 / scale, scale, bottom: my + mh, band: band_l };
    *crate::tray::BAND_RECT.lock() = Some(RECT { left: mx, top: bottom - band, right: mx + mw, bottom });
    let target = RECT { left: mx, top: y, right: mx + mw, bottom };
    *TARGET.lock() = Some(target);
    let changed = *GEOM.lock() != Some(g);
    fit(h, target);
    if !FULLSCREEN.load(SeqCst) {
        *GEOM.lock() = Some(g);
    }
    unsafe {
        let mut f = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        if GetWindowThreadProcessId(h, None) != GetCurrentThreadId() {
            f |= SWP_ASYNCWINDOWPOS;
        }
        let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, f);
    }
    if changed {
        let native = tray().map(|t| unsafe { IsWindowVisible(t).as_bool() }).unwrap_or(false);
        log(&format!(
            "barre : placée (écran {mw}x{mh} à {:.0} %, bande {band} px, bas {bottom}/{}, barre Windows {})",
            scale * 100.0,
            my + mh,
            if native { "visible" } else { "cachée" }
        ));
    }
}

/* ====================== barre de Windows ====================== */

/// Barre de l'explorateur (notre propre « Shell_TrayWnd », celle des icônes de notification, est ignorée).
fn tray() -> Option<HWND> {
    let h = crate::tray::explorer_tray()?;
    TRAY.store(h.0 as isize, SeqCst);
    Some(h)
}

fn native_state() -> u32 {
    let mut d = APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, ..Default::default() };
    unsafe { SHAppBarMessage(ABM_GETSTATE, &mut d) as u32 }
}

fn set_native_state(s: u32) {
    let Some(t) = tray() else { return };
    let mut d = APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, hWnd: t, lParam: LPARAM(s as isize), ..Default::default() };
    unsafe { SHAppBarMessage(ABM_SETSTATE, &mut d) };
}

fn hide_native() {
    let Some(t) = tray() else { return };
    let saved = config::get().native_taskbar_saved;
    let prev = match saved {
        Some(s) => s,
        None => {
            let s = native_state();
            let _ = config::update(|c| c.native_taskbar_saved = Some(s));
            s
        }
    };
    SAVED_STATE.store(prev as u64, SeqCst);
    // si WowIsland est tué ou plante, un petit processus garde remet la barre de Windows
    spawn_guard();
    // masquage auto : la barre de Windows ne réserve plus de place en bas
    set_native_state(ABS_AUTOHIDE | (prev & ABS_ALWAYSONTOP));
    NATIVE_HIDDEN.store(true, SeqCst);
    unsafe {
        let _ = ShowWindow(t, SW_HIDE);
    }
    sec::hide_native_secondary();
}

/// Lance (une fois) le garde : la même appli avec « --bar-guard <pid> », qui ne fait qu'attendre notre fin.
fn spawn_guard() {
    if GUARD.swap(true, SeqCst) {
        return;
    }
    use std::os::windows::process::CommandExt;
    let Ok(exe) = std::env::current_exe() else { return };
    let r = std::process::Command::new(exe)
        .args(["--bar-guard", &std::process::id().to_string()])
        .creation_flags(0x0000_0008 /* DETACHED_PROCESS */)
        .spawn();
    if let Err(e) = r {
        GUARD.store(false, SeqCst);
        log(&format!("barre : garde impossible ({e})"));
    }
}

/// Processus garde (« --bar-guard <pid> ») : attend la fin de WowIsland. S'il s'est arrêté sans rendre la
/// barre de Windows (plantage, fin de tâche, « ne répond pas »), il la remet. Pas de fenêtre, pas de WebView.
pub fn guard(pid: u32) {
    use windows::Win32::System::Threading::{OpenProcess, WaitForSingleObject, INFINITE, PROCESS_SYNCHRONIZE};
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else { return };
        WaitForSingleObject(p, INFINITE);
        let _ = CloseHandle(p);
    }
    // arrêt normal : la config a été remise (plus d'état sauvegardé) juste avant
    std::thread::sleep(Duration::from_millis(300));
    if let Some(s) = config::get().native_taskbar_saved {
        set_native_state(s);
        if let Some(t) = tray() {
            unsafe {
                let _ = ShowWindow(t, SW_SHOWNA);
            }
        }
        sec::restore_native_secondary();
        log("barre : WowIsland s'est arrêté sans rendre la barre de Windows, elle est remise");
    }
}

/// Toutes les 2 s, un « pouls » passe par le fil principal. S'il ne revient pas pendant 8 s (WowIsland
/// figé), la barre de Windows est remise en attendant ; elle est recachée dès que ça repart.
fn pulse_thread(app: AppHandle) {
    let _ = *T0;
    loop {
        std::thread::sleep(Duration::from_secs(2));
        let now = T0.elapsed().as_millis() as u64;
        let _ = app.run_on_main_thread(move || PULSE.store(now, SeqCst));
        let last = PULSE.load(SeqCst);
        if last == 0 {
            continue; // démarrage : la boucle du fil principal ne tourne pas encore
        }
        let stalled = now.saturating_sub(last) > 8000;
        if stalled && NATIVE_HIDDEN.load(SeqCst) && !HUNG.swap(true, SeqCst) {
            NATIVE_HIDDEN.store(false, SeqCst);
            let saved = SAVED_STATE.load(SeqCst);
            if saved != u64::MAX {
                set_native_state(saved as u32);
            }
            unregister();
            if let Some(t) = tray() {
                unsafe {
                    let _ = ShowWindow(t, SW_SHOWNA);
                }
            }
            log("barre : WowIsland ne répond plus, barre de Windows remise en attendant");
        } else if !stalled && HUNG.swap(false, SeqCst) {
            log("barre : WowIsland répond de nouveau");
        }
    }
}

fn restore_native() {
    NATIVE_HIDDEN.store(false, SeqCst);
    PEEK.store(false, SeqCst);
    let mem = SAVED_STATE.swap(u64::MAX, SeqCst);
    let saved = config::get().native_taskbar_saved.or((mem != u64::MAX).then_some(mem as u32));
    if let Some(s) = saved {
        if tray().is_some() {
            set_native_state(s);
            let _ = config::update(|c| c.native_taskbar_saved = None);
        } else {
            // explorateur absent (en train de redémarrer) : l'état d'origine est gardé pour la prochaine fois
            let _ = config::update(|c| c.native_taskbar_saved = Some(s));
        }
    }
    if let Some(t) = tray() {
        unsafe {
            let _ = ShowWindow(t, SW_SHOWNA);
        }
    }
    sec::restore_native_secondary();
}

/// Montre un moment la barre de Windows (icônes de la zone de notification), puis la recache.
pub fn peek_native(app: &AppHandle) {
    if !NATIVE_HIDDEN.load(SeqCst) || PEEK.swap(true, SeqCst) {
        let _ = keys(&[VK_LWIN.0, b'B' as u16]);
        return;
    }
    let Some(t) = tray() else {
        PEEK.store(false, SeqCst);
        return;
    };
    let bar = app.get_webview_window("bar");
    if let Some(b) = &bar {
        let _ = b.hide();
    }
    unsafe {
        let _ = ShowWindow(t, SW_SHOWNA);
    }
    // Win+B : focus sur la zone de notification, ce qui fait sortir la barre masquée automatiquement
    let _ = keys(&[VK_LWIN.0, b'B' as u16]);
    let a = app.clone();
    let tv = t.0 as isize;
    std::thread::spawn(move || {
        let t = hwnd(tv);
        std::thread::sleep(Duration::from_millis(1500));
        let t0 = Instant::now();
        let mut away = 0;
        while t0.elapsed() < Duration::from_secs(40) && away < 3 {
            std::thread::sleep(Duration::from_millis(300));
            let mut r = RECT::default();
            let mut p = windows::Win32::Foundation::POINT::default();
            unsafe {
                let _ = GetWindowRect(t, &mut r);
                let _ = GetCursorPos(&mut p);
            }
            let bottom = GEOM.lock().map(|g| g.bottom).unwrap_or(r.bottom);
            let over = p.x >= r.left && p.x <= r.right && p.y >= r.top && p.y <= r.bottom;
            let tucked = r.top >= bottom - 8;
            away = if tucked && !over { away + 1 } else { 0 };
        }
        unsafe {
            let _ = ShowWindow(t, SW_HIDE);
        }
        PEEK.store(false, SeqCst);
        if !FULLSCREEN.load(SeqCst) {
            if let Some(b) = a.get_webview_window("bar") {
                let _ = b.show();
            }
            place(&a);
        }
    });
}

/* ====================== clavier (Démarrer, recherche…) ====================== */

fn key(vk: u16, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: 0, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, time: 0, dwExtraInfo: 0 },
        },
    }
}

fn keys(vks: &[u16]) -> Result<(), String> {
    let mut v: Vec<INPUT> = vks.iter().map(|&k| key(k, false)).collect();
    v.extend(vks.iter().rev().map(|&k| key(k, true)));
    let n = unsafe { SendInput(&v, std::mem::size_of::<INPUT>() as i32) };
    if n as usize == v.len() { Ok(()) } else { Err("touches refusées".into()) }
}

/// Raccourcis Windows : démarrer, recherche, vue des tâches, paramètres rapides, notifications, bureau.
pub fn shortcut(which: &str) -> Result<(), String> {
    let win = VK_LWIN.0;
    match which {
        "start" => keys(&[win]),
        "search" => keys(&[win, b'S' as u16]),
        "tasks" => keys(&[win, 0x09]),
        "quick" => keys(&[win, b'A' as u16]),
        "notif" => keys(&[win, b'N' as u16]),
        "desktop" => keys(&[win, b'D' as u16]),
        "widgets" => keys(&[win, b'W' as u16]),
        "winx" => keys(&[win, b'X' as u16]),
        "cast" => keys(&[win, b'K' as u16]),
        "project" => keys(&[win, b'P' as u16]),
        "snip" => keys(&[win, 0x10, b'S' as u16]), // Win+Maj+S // menu « clic droit sur Démarrer » de Windows
        "taskmgr" => keys(&[0x11, 0x10, 0x1B]), // Ctrl+Maj+Échap
        _ => Err("raccourci inconnu".into()),
    }
}

/* ====================== curseur : clics et masquage automatique ====================== */

pub fn set_rects(label: &str, r: Vec<overlay::Rect>) {
    if sec::is_sec(label) {
        sec::set_rects(label, r);
    } else {
        *RECTS.lock() = r;
    }
    BAR_RECTS_VER.fetch_add(1, SeqCst);
}

pub fn rects_version() -> u64 {
    BAR_RECTS_VER.load(SeqCst)
}

pub fn needs_idle_tick() -> bool {
    AUTOHIDE.load(SeqCst) && (LEFT_AT.lock().is_some() || HOLD_UNTIL.lock().is_some())
}

/// Appelé par la boucle de l'overlay (~60 fois/s) avec la position du curseur.
pub fn tick(px: i32, py: i32) {
    let Some(app) = APP.get() else { return };
    let held_btn = unsafe { (GetAsyncKeyState(0x01) as u16 & 0x8000) != 0 || (GetAsyncKeyState(0x02) as u16 & 0x8000) != 0 };
    let pressed = held_btn && !PREV_BTN.swap(held_btn, SeqCst);
    if !held_btn {
        PREV_BTN.store(false, SeqCst);
    }
    let autohide = autohide();
    sec::tick(app, px, py, held_btn, pressed, autohide);
    let Some(g) = *GEOM.lock() else { return };
    let lx = (px - g.x) as f64 / g.scale;
    let ly = (py - g.y) as f64 / g.scale;
    let in_win = lx >= 0.0 && lx <= g.w && ly >= 0.0 && ly <= g.h;
    let in_band = in_win && ly >= g.h - g.band;
    // zone 2 = toute la fenêtre pendant un glisser-déposer. Elle ne vaut que bouton enfoncé : si le
    // relâchement s'est perdu (fenêtre qui passe devant…), elle bloquerait les clics sur tout le haut
    // de l'écran comme une fenêtre invisible. On l'ignore alors et on annule le glisser côté barre.
    let mut stale_drag = false;
    let in_rect = in_win
        && RECTS.lock().iter().any(|r| {
            if r.zone == 2 && !held_btn {
                stale_drag = true;
                return false;
            }
            lx >= r.x - 2.0 && lx <= r.x + r.w + 2.0 && ly >= r.y - 2.0 && ly <= r.y + r.h + 2.0
        });
    if stale_drag {
        RECTS.lock().retain(|r| r.zone != 2);
        let _ = app.emit("bar-drag-cancel", ());
    }

    let mut revealed = REVEALED.load(SeqCst);
    if autohide {
        let held = HOLD_UNTIL.lock().map(|t| t > Instant::now()).unwrap_or(false);
        if !revealed && in_win && py >= g.bottom - 2 {
            revealed = true;
        } else if revealed && !(in_band || in_rect || held) {
            let mut l = LEFT_AT.lock();
            let since = *l.get_or_insert_with(Instant::now);
            if since.elapsed() > Duration::from_millis(700) {
                revealed = false;
                *l = None;
            }
        } else {
            *LEFT_AT.lock() = None;
        }
    } else {
        revealed = true;
    }
    if revealed != REVEALED.swap(revealed, SeqCst) {
        let _ = app.emit("bar-reveal", revealed);
    }

    let inside = revealed && (in_band || in_rect);
    if inside != INSIDE.swap(inside, SeqCst) {
        if let Some(w) = app.get_webview_window("bar") {
            let _ = w.set_ignore_cursor_events(!inside);
        }
    }
    // clic dans une autre fenêtre pendant qu'un menu est ouvert : la barre n'a pas le focus, elle ne le
    // verrait pas d'elle-même → on lui dit de fermer ses menus
    if pressed && !inside && RECTS.lock().iter().any(|r| r.zone == 1) {
        let _ = app.emit("bar-outside", ());
    }
}

/// Montre la barre masquée automatiquement pendant `ms` (touche Windows, notification…).
fn reveal_for(ms: u64) {
    if !config::get().bar_autohide || FULLSCREEN.load(SeqCst) {
        return;
    }
    *HOLD_UNTIL.lock() = Some(Instant::now() + Duration::from_millis(ms));
    if !REVEALED.swap(true, SeqCst) {
        if let Some(a) = APP.get() {
            let _ = a.emit("bar-reveal", true);
        }
    }
}

/// Plein écran (jeu, vidéo) : la barre se retire comme celle de Windows.
/// Redimensionnement dynamique de la hauteur transparente (108 px au repos ↔ 464 px quand un menu/aperçu s'ouvre).
pub fn set_pop_open(label: &str, on: bool) {
    if sec::is_sec(label) {
        sec::set_pop_open(label, on);
        return;
    }
    if POP_OPEN.swap(on, SeqCst) == on {
        return;
    }
    if let Some(app) = APP.get() {
        let h = hwnd(BAR_HWND.load(SeqCst));
        if h.0.is_null() {
            return;
        }
        let (mx, my, mw, mh, scale) = primary();
        let band_l = band_for(&config::get().bar_size);
        let band = (band_l * scale).round() as i32;
        let pop_l = if on { POP } else { POP_IDLE };
        let pop = (pop_l * scale).round() as i32;
        let bottom = crate::tray::BAND_RECT.lock().map(|r| r.bottom).unwrap_or(my + mh);
        let y = bottom - band - pop;
        let target = RECT { left: mx, top: y, right: mx + mw, bottom };
        *TARGET.lock() = Some(target);
        if !FULLSCREEN.load(SeqCst) {
            *GEOM.lock() = Some(Geom { x: mx, y, w: mw as f64 / scale, h: (band + pop) as f64 / scale, scale, bottom: my + mh, band: band_l });
        }
        fit(h, target);
        let _ = app;
    }
}

pub fn on_fullscreen(fs: bool) {
    if FULLSCREEN.swap(fs, SeqCst) == fs {
        return;
    }
    let gen = FS_GEN.fetch_add(1, SeqCst) + 1;
    let Some(app) = APP.get() else { return };
    let Some(w) = app.get_webview_window("bar") else { return };
    if fs {
        // Ne pas effacer GEOM ni WALL_SIG : la réapparition sera instantanée sans recréer le wallpaper ni SHAppBarMessage !
        let _ = w.set_ignore_cursor_events(true);
        INSIDE.store(false, SeqCst);
        let _ = app.emit("bar-reveal", false);
        let app2 = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(240));
            if FS_GEN.load(SeqCst) == gen && FULLSCREEN.load(SeqCst) {
                if let Some(w2) = app2.get_webview_window("bar") {
                    let _ = w2.hide();
                }
            }
        });
    } else if !PEEK.load(SeqCst) {
        // La barre est encore repliée (.tucked) hors écran : on réaffiche la fenêtre puis on lance la remontée ressort fluide !
        let _ = w.show();
        let h = hwnd(BAR_HWND.load(SeqCst));
        if !h.0.is_null() {
            if let Some(target) = *TARGET.lock() {
                fit(h, target);
            }
            unsafe {
                let mut f = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
                if GetWindowThreadProcessId(h, None) != GetCurrentThreadId() {
                    f |= SWP_ASYNCWINDOWPOS;
                }
                let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, f);
            }
        }
        REVEALED.store(true, SeqCst);
        let _ = app.emit("bar-reveal", true);
    }
}

/* ====================== liste des fenêtres ====================== */

unsafe extern "system" fn on_event(_h: HWINEVENTHOOK, event: u32, h: HWND, idobj: i32, idchild: i32, _t: u32, _ms: u32) {
    let send = |k: u8| {
        if let Some(tx) = TX.get() {
            let _ = tx.lock().send(k);
        }
    };
    if event == EVENT_SYSTEM_MENUPOPUPEND {
        // menu d'une autre appli refermé (ex. menu d'une icône de notification)
        send(2);
        return;
    }
    if event == EVENT_SYSTEM_FOREGROUND {
        if !h.is_invalid() {
            LAST_FG.store(h.0 as isize, SeqCst);
        }
        send(1);
        return;
    }
    if idobj != OBJID_WINDOW.0 || idchild != CHILDID_SELF as i32 || h.is_invalid() {
        return;
    }
    if event == EVENT_OBJECT_SHOW && NATIVE_HIDDEN.load(SeqCst) && !PEEK.load(SeqCst) && sec::is_native_secondary(h.0 as isize) {
        // barre de Windows d'un autre écran revenue
        let _ = ShowWindow(h, SW_HIDE);
        return;
    }
    let tray = TRAY.load(SeqCst);
    if tray != 0 && h.0 as isize == tray && event == EVENT_OBJECT_SHOW {
        // la barre de Windows revient (touche Windows, menu Démarrer…) : on la recache
        if NATIVE_HIDDEN.load(SeqCst) && !PEEK.load(SeqCst) {
            let _ = ShowWindow(h, SW_HIDE);
            reveal_for(2500);
        }
        return;
    }
    let known = LIST.lock().1.iter().any(|w| w.id == h.0 as i64);
    let relevant = match event {
        EVENT_OBJECT_SHOW | EVENT_OBJECT_NAMECHANGE | EVENT_OBJECT_UNCLOAKED => known || GetAncestor(h, GA_ROOT) == h,
        _ => known,
    };
    if relevant {
        send(0);
    }
}

fn hook_thread(app: AppHandle) {
    let (tx, rx) = channel::<u8>();
    let _ = TX.set(Mutex::new(tx));
    // fil de mise à jour (regroupe les rafales d'évènements)
    let a = app.clone();
    std::thread::Builder::new()
        .name("bar-list".into())
        .spawn(move || {
            while let Ok(k) = rx.recv() {
                let mut fg = k == 1;
                let mut menu = k == 2;
                std::thread::sleep(Duration::from_millis(70));
                while let Ok(k) = rx.try_recv() {
                    fg |= k == 1;
                    menu |= k == 2;
                }
                if menu {
                    let _ = a.emit("bar-menu-end", ());
                    if !fg {
                        continue;
                    }
                }
                if a.get_webview_window("bar").is_some() {
                    refresh(&a, false);
                    // une autre fenêtre a pris la main : les menus ouverts de la barre se ferment
                    if fg {
                        let _ = a.emit("bar-dismiss", ());
                    }
                }
            }
        })
        .ok();
    unsafe {
        let f = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
        let ranges = [
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_SYSTEM_MENUPOPUPEND, EVENT_SYSTEM_MENUPOPUPEND),
            (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
            (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE),
            (EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_NAMECHANGE),
            (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
        ];
        for (a, b) in ranges {
            let _ = SetWinEventHook(a, b, None, Some(on_event), 0, 0, f);
        }
        // alertes des fenêtres (FlashWindowEx) : reçues sur ce même fil
        flash::start();
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn exe_of(pid: u32) -> String {
    if let Some(e) = EXES.lock().get(&pid) {
        return e.clone();
    }
    let e = audio::exe_path(pid).unwrap_or_default();
    let mut m = EXES.lock();
    if m.len() > 400 {
        m.clear();
    }
    m.insert(pid, e.clone());
    e
}

unsafe fn text(h: HWND) -> String {
    let mut buf = [0u16; 512];
    let n = GetWindowTextW(h, &mut buf);
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

unsafe fn class(h: HWND) -> String {
    let mut buf = [0u16; 128];
    let n = GetClassNameW(h, &mut buf);
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

unsafe fn pid_of(h: HWND) -> u32 {
    let mut pid = 0u32;
    GetWindowThreadProcessId(h, Some(&mut pid));
    pid
}

/// Même filtre que Alt-Tab : fenêtres visibles, sans propriétaire, pas d'outils ni de fenêtres cachées (DWM).
unsafe fn eligible(h: HWND) -> bool {
    if !IsWindowVisible(h).as_bool() {
        return false;
    }
    if GetWindow(h, GW_OWNER).map(|o| !o.is_invalid()).unwrap_or(false) {
        return false;
    }
    let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
    let app = ex & WS_EX_APPWINDOW.0 != 0;
    if !app && (ex & WS_EX_TOOLWINDOW.0 != 0 || ex & WS_EX_NOACTIVATE.0 != 0) {
        return false;
    }
    let mut cloaked = 0u32;
    if DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut u32 as _, 4).is_ok() && cloaked != 0 {
        return false;
    }
    if GetWindowTextLengthW(h) == 0 {
        return false;
    }
    !matches!(class(h).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
}

fn enumerate() -> Vec<WinInfo> {
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
        let v = &mut *(l.0 as *mut Vec<HWND>);
        if eligible(h) {
            v.push(h);
        }
        BOOL(1)
    }
    let mut hs: Vec<HWND> = vec![];
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut hs as *mut _ as isize));
    }
    let me = std::process::id();
    let fg = unsafe { GetForegroundWindow() };
    let active = if !fg.is_invalid() && unsafe { pid_of(fg) } != me { fg.0 as isize } else { LAST_FG.load(SeqCst) };
    let mut out = vec![];
    for h in hs {
        unsafe {
            let pid = pid_of(h);
            if pid == me {
                continue;
            }
            let mut exe = exe_of(pid);
            // applis du Store : la vraie appli est dans une fenêtre enfant d'ApplicationFrameHost
            if exe.to_lowercase().ends_with("applicationframehost.exe") {
                if let Ok(c) = FindWindowExW(Some(h), None, w!("Windows.UI.Core.CoreWindow"), PCWSTR::null()) {
                    let p = pid_of(c);
                    if p != 0 && p != pid {
                        exe = exe_of(p);
                    }
                }
            }
            let mon = windows::Win32::Graphics::Gdi::MonitorFromWindow(h, windows::Win32::Graphics::Gdi::MONITOR_DEFAULTTONEAREST).0 as i64;
            let is_active = h.0 as isize == active;
            if is_active {
                flash::clear(h.0 as isize);
            }
            out.push(WinInfo { id: h.0 as i64, title: text(h), exe, active: is_active, min: IsIconic(h).as_bool(), flash: !is_active && flash::is_flashing(h.0 as isize), mon });
        }
    }
    out
}

fn refresh(app: &AppHandle, force: bool) {
    flash::prune();
    let list = enumerate();
    let sig = serde_json::to_string(&list).unwrap_or_default();
    {
        let mut l = LIST.lock();
        if !force && l.0 == sig {
            return;
        }
        *l = (sig, list.clone());
    }
    let _ = app.emit("bar-windows", &list);
}

/* ====================== actions sur les fenêtres ====================== */

/// Réduit une fenêtre ; si elle appartient à une appli administrateur, ShowWindow est refusé
/// (isolation des privilèges) → on poste la commande système « Réduire », qu'elles acceptent.
unsafe fn minimize(h: HWND) {
    let _ = ShowWindow(h, SW_MINIMIZE);
    if !IsIconic(h).as_bool() {
        let _ = PostMessageW(Some(h), WM_SYSCOMMAND, WPARAM(SC_MINIMIZE as usize), LPARAM(0));
    }
}

pub fn activate(id: i64) {
    let h = hwnd(id as isize);
    unsafe {
        if !IsWindow(Some(h)).as_bool() {
            return;
        }
        let fg = GetForegroundWindow();
        // la barre elle-même devant (recherche) : l'appli « active » est la dernière hors WowIsland ;
        // une autre fenêtre de WowIsland (réglages, île) devant : l'appli cliquée n'est pas active
        let bar_front = !fg.is_invalid() && (fg.0 as isize == BAR_HWND.load(SeqCst) || sec::is_bar_hwnd(fg.0 as isize));
        let cur = if bar_front { hwnd(LAST_FG.load(SeqCst)) } else { fg };
        if cur == h && !IsIconic(h).as_bool() {
            minimize(h);
            return;
        }
        crate::focus::force_foreground(h);
        // fenêtre d'une appli lancée en administrateur (Process Lasso…) : Windows refuse ShowWindow
        // depuis un processus normal (accès refusé), mais accepte la commande système postée
        if IsIconic(h).as_bool() {
            let _ = PostMessageW(Some(h), WM_SYSCOMMAND, WPARAM(SC_RESTORE as usize), LPARAM(0));
        }
        if IsIconic(h).as_bool() || GetForegroundWindow() != h {
            SwitchToThisWindow(h, true);
        }
    }
}

/// Lance une appli épinglée (raccourci, exe, appli du Store) sur un fil à part, avec COM, comme l'Explorateur.
/// Si le raccourci échoue, on lance directement sa cible avec ses arguments et son dossier de travail.
pub fn launch(path: &str) -> Result<(), String> {
    let p = path.to_string();
    std::thread::Builder::new()
        .name("bar-launch".into())
        .spawn(move || unsafe {
            use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
            let _ = AllowSetForegroundWindow(u32::MAX);
            let dir = if p.to_lowercase().ends_with(".exe") {
                std::path::Path::new(&p).parent().map(|d| d.to_string_lossy().to_string()).unwrap_or_default()
            } else {
                String::new()
            };
            let r = shell_exec(&p, "", &dir);
            let r = match r {
                Err(e) if p.to_lowercase().ends_with(".lnk") => match read_lnk(&p) {
                    Some(i) if !i.target.is_empty() => {
                        let wd = if i.workdir.is_empty() {
                            std::path::Path::new(&i.target).parent().map(|d| d.to_string_lossy().to_string()).unwrap_or_default()
                        } else {
                            i.workdir.clone()
                        };
                        crate::log(&format!("barre : raccourci refusé ({e}), lancement direct de la cible"));
                        shell_exec(&i.target, &i.args, &wd)
                    }
                    _ => Err(e),
                },
                r => r,
            };
            if let Err(e) = r {
                let name = std::path::Path::new(&p).file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                crate::log(&format!("barre : lancement impossible de {name} ({e})"));
            }
            CoUninitialize();
        })
        .map(|_| ())
        .map_err(|e| e.to_string())
}

unsafe fn shell_exec(file: &str, args: &str, dir: &str) -> Result<(), String> {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::UI::Shell::{ShellExecuteExW, SHELLEXECUTEINFOW};
    let (f, a, d, v) = (HSTRING::from(file), HSTRING::from(args), HSTRING::from(dir), HSTRING::from("open"));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: 0x0000_0100 /* NOASYNC */ | 0x0000_0400 /* FLAG_NO_UI */ | 0x0010_0000 /* NOZONECHECKS */,
        lpVerb: PCWSTR(v.as_ptr()),
        lpFile: PCWSTR(f.as_ptr()),
        lpParameters: if args.is_empty() { PCWSTR::null() } else { PCWSTR(a.as_ptr()) },
        lpDirectory: if dir.is_empty() { PCWSTR::null() } else { PCWSTR(d.as_ptr()) },
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    ShellExecuteExW(&mut info).map_err(|e| format!("{:#x}", e.code().0))
}

pub fn close(id: i64) {
    let h = hwnd(id as isize);
    unsafe {
        if !IsWindow(Some(h)).as_bool() {
            return;
        }
        // comme la barre de Windows : SC_CLOSE (certaines applis le traitent mieux que WM_CLOSE)
        if PostMessageW(Some(h), WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0)).is_ok() {
            return;
        }
        // refusé : l'appli tourne en administrateur (Process Lasso…) et Windows bloque nos messages
        // (UIPI). On demande la fermeture « propre » via taskkill élevé (une invite UAC).
        let pid = real_pid(h);
        if pid != 0 {
            crate::log(&format!("barre : fermeture refusée (appli admin ?), taskkill élevé pour le pid {pid}"));
            elevated_taskkill(pid, false);
        }
    }
}

/// PID de l'appli d'une fenêtre (pour les applis du Store, celui de l'appli, pas d'ApplicationFrameHost).
unsafe fn real_pid(h: HWND) -> u32 {
    let pid = pid_of(h);
    if exe_of(pid).to_lowercase().ends_with("applicationframehost.exe") {
        if let Ok(c) = FindWindowExW(Some(h), None, w!("Windows.UI.Core.CoreWindow"), PCWSTR::null()) {
            let p = pid_of(c);
            if p != 0 && p != pid {
                return p;
            }
        }
        return 0; // ne jamais tuer ApplicationFrameHost : il porte toutes les applis du Store
    }
    pid
}

unsafe fn elevated_taskkill(pid: u32, force: bool) {
    use windows::core::HSTRING;
    use windows::Win32::UI::Shell::ShellExecuteW;
    let args = if force { format!("/PID {pid} /F") } else { format!("/PID {pid}") };
    let _ = ShellExecuteW(None, &HSTRING::from("runas"), &HSTRING::from("taskkill.exe"), &HSTRING::from(args), None, SW_HIDE);
}

/// « Terminer la tâche » : tue les processus des fenêtres données (comme le Gestionnaire des tâches).
pub fn end_task(ids: &[i64]) -> Result<(), String> {
    use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
    let me = std::process::id();
    let mut pids: Vec<u32> = vec![];
    // (pid, fenêtre) : pour l'Explorateur, on ne ferme que ses propres fenêtres
    let mut owners: Vec<(u32, i64)> = vec![];
    for &id in ids {
        let p = unsafe { real_pid(hwnd(id as isize)) };
        if p != 0 && p != me {
            owners.push((p, id));
            if !pids.contains(&p) {
                pids.push(p);
            }
        }
    }
    if pids.is_empty() {
        return Err("processus introuvable".into());
    }
    for pid in pids {
        // jamais les processus vitaux de Windows (une fenêtre de l'Explorateur → on ne tue pas le bureau)
        let exe = exe_of(pid).to_lowercase();
        let file = exe.rsplit('\\').next().unwrap_or("");
        if matches!(file, "explorer.exe" | "dwm.exe" | "csrss.exe" | "winlogon.exe" | "svchost.exe" | "lsass.exe" | "sihost.exe" | "searchhost.exe" | "startmenuexperiencehost.exe" | "shellexperiencehost.exe") {
            // l'Explorateur : on ferme ses fenêtres au lieu de tuer le bureau
            for &(p, id) in &owners {
                if p == pid {
                    close(id);
                }
            }
            continue;
        }
        unsafe {
            match OpenProcess(PROCESS_TERMINATE, false, pid) {
                Ok(h) => {
                    let ok = TerminateProcess(h, 1).is_ok();
                    let _ = CloseHandle(h);
                    if !ok {
                        elevated_taskkill(pid, true);
                    }
                }
                // appli lancée en administrateur : il faut l'être aussi pour la tuer
                Err(_) => elevated_taskkill(pid, true),
            }
        }
    }
    Ok(())
}

/// Icône (64 px) et nom d'une appli, par exécutable, sinon par l'icône de la fenêtre.
pub fn icon(exe: &str, id: Option<i64>) -> Option<serde_json::Value> {
    let key = exe.to_lowercase();
    if let Some(v) = ICONS.lock().get(&key) {
        if v.is_some() || id.is_none() {
            return v.clone();
        }
    }
    if key.ends_with(".lnk") || key.starts_with("shell:") {
        let v = pin_icon(exe);
        ICONS.lock().insert(key, v.clone());
        return v;
    }
    let mut img = if exe.is_empty() { None } else { audio::exe_icon(exe, 64) };
    if img.is_none() {
        if let Some(id) = id {
            img = unsafe { window_icon(hwnd(id as isize)) };
        }
    }
    let name = audio::version_string(exe, "FileDescription")
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| std::path::Path::new(exe).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default());
    let v = img.map(|i| serde_json::json!({ "icon": i, "name": name.trim() }));
    ICONS.lock().insert(key, v.clone());
    v
}

unsafe fn window_icon(h: HWND) -> Option<String> {
    let mut r: usize = 0;
    SendMessageTimeoutW(h, WM_GETICON, WPARAM(ICON_BIG as usize), LPARAM(0), SMTO_ABORTIFHUNG, 150, Some(&mut r));
    if r == 0 {
        r = GetClassLongPtrW(h, GCLP_HICON);
    }
    if r == 0 {
        return None;
    }
    let ic = CopyIcon(HICON(r as *mut _)).ok()?;
    audio::hicon_png(ic, 64)
}

pub fn set_pin(path: &str, pin: bool, before: Option<usize>) -> Vec<String> {
    let _ = config::update(|c| {
        c.bar_pins.retain(|p| !p.eq_ignore_ascii_case(path));
        if pin && !path.is_empty() {
            let i = before.unwrap_or(c.bar_pins.len()).min(c.bar_pins.len());
            c.bar_pins.insert(i, path.to_string());
        }
    });
    let pins = config::get().bar_pins;
    if let Some(a) = APP.get() {
        let _ = a.emit("bar-config", config_json());
    }
    pins
}

/// Remplace toute la liste des applis épinglées (glisser-déposer dans la barre).
pub fn set_pins(pins: Vec<String>) -> Vec<String> {
    let mut clean: Vec<String> = vec![];
    for p in pins {
        if !p.is_empty() && !clean.iter().any(|q| q.eq_ignore_ascii_case(&p)) {
            clean.push(p);
        }
    }
    let _ = config::update(|c| c.bar_pins = clean);
    if let Some(a) = APP.get() {
        let _ = a.emit("bar-config", config_json());
    }
    config::get().bar_pins
}

/// Range les widgets (mode « Personnaliser »). Les identifiants inconnus ou en double sont ignorés.
pub fn set_layout(left: Vec<String>, right: Vec<String>) {
    const KNOWN: &[&str] = &["wow", "media", "sysmon", "net", "claude", "phone", "tray", "quick", "clock"];
    let mut seen: Vec<String> = vec![];
    let mut keep = |v: Vec<String>| -> Vec<String> {
        v.into_iter()
            .filter(|w| {
                let ok = KNOWN.contains(&w.as_str()) && !seen.contains(w);
                if ok {
                    seen.push(w.clone());
                }
                ok
            })
            .collect()
    };
    let (l, r) = (keep(left), keep(right));
    let _ = config::update(|c| {
        c.bar_left = l;
        c.bar_right = r;
    });
    if let Some(a) = APP.get() {
        let _ = a.emit("bar-config", config_json());
    }
}

pub fn config_json() -> serde_json::Value {
    let c = config::get();
    serde_json::json!({ "pins": c.bar_pins, "style": c.bar_style, "autohide": c.bar_autohide, "left": c.bar_left, "right": c.bar_right, "band": band_for(&c.bar_size), "size": c.bar_size, "pop": POP, "prefs": c.bar_prefs, "hide_native": c.bar_hide_native })
}

/// Liste des fenêtres seule (resynchronisation des barres secondaires).
pub fn windows() -> Vec<WinInfo> {
    LIST.lock().1.clone()
}

pub fn state(label: &str) -> serde_json::Value {
    let list = LIST.lock().1.clone();
    let secondary = sec::is_sec(label);
    serde_json::json!({
        "windows": list,
        "config": config_json(),
        "wall": if secondary { sec::wall_of(label) } else { WALL.lock().clone() },
        "phone": crate::iphone::last(),
        "tray": crate::tray::list(),
        "revealed": if secondary { sec::revealed_of(label) } else { REVEALED.load(SeqCst) },
        "secondary": secondary,
    })
}

/// Clic sur une icône de notification ; (cx, cy) : centre de l'icône dans la fenêtre de la barre (px CSS).
pub fn tray_click(label: &str, key: &str, button: &str, cx: f64, cy: f64) {
    let g = if sec::is_sec(label) { sec::geom_of(label) } else { *GEOM.lock() };
    let (x, y) = g.map(|g| (g.x + (cx * g.scale).round() as i32, g.y + (cy * g.scale).round() as i32)).unwrap_or((0, 0));
    crate::tray::click(key, button, x, y);
}

/* ====================== épingles de la barre de Windows ====================== */

/// Une seule fois : on reprend les applis épinglées à la barre de Windows, dans son ordre, devant les nôtres.
fn import_pins_once() {
    if config::get().bar_pins_imported {
        return;
    }
    let native = import_native_pins();
    log(&format!("barre : {} épingle(s) reprise(s) de la barre de Windows", native.len()));
    let _ = config::update(|c| {
        let mut all = native.clone();
        for p in c.bar_pins.drain(..) {
            if !all.iter().any(|q| q.eq_ignore_ascii_case(&p)) {
                all.push(p);
            }
        }
        c.bar_pins = all;
        c.bar_pins_imported = true;
    });
}

/// Reprend à nouveau les épingles de Windows (menu WowIsland), sans perdre les nôtres.
pub fn reimport_pins() -> Vec<String> {
    let _ = config::update(|c| {
        c.bar_pins_imported = false;
        c.bar_native_synced = false;
    });
    import_pins_once();
    sync_native_pins();
    if let Some(a) = APP.get() {
        let _ = a.emit("bar-config", config_json());
    }
    config::get().bar_pins
}

static PIN_WATCH: AtomicBool = AtomicBool::new(false);

fn native_pins_dir() -> Option<std::path::PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(std::path::PathBuf::from(appdata).join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar"))
}

/// Suit la barre de Windows en direct : « Épingler à la barre des tâches » (menu Démarrer, clic droit sur un exe…)
/// ajoute l'appli à notre barre, « Détacher » l'en retire. Ce qu'on a retiré de notre barre n'y revient pas tout seul.
fn sync_native_pins() {
    let Some(src) = native_pins_dir() else { return };
    let Ok(rd) = std::fs::read_dir(&src) else { return };
    let lnks: Vec<String> = rd
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.to_lowercase().ends_with(".lnk"))
        .collect();
    let blob = taskband_blob();
    // registre illisible ou vide : on ne touche pas aux applis du Store
    let ids: Option<Vec<String>> = (!blob.is_empty()).then(|| aumids(&blob).into_iter().map(|x| x.1).collect());
    let dst = config::dir().join("pins");
    let _ = std::fs::create_dir_all(&dst);
    let c = config::get();
    let mut cur: Vec<String> = lnks.iter().map(|n| format!("lnk:{}", n.to_lowercase())).collect();
    match &ids {
        Some(v) => cur.extend(v.iter().map(|i| format!("app:{}", i.to_lowercase()))),
        None => cur.extend(c.bar_native_seen.iter().filter(|k| k.starts_with("app:")).cloned()),
    }
    let seen: Vec<String> = if c.bar_native_synced {
        c.bar_native_seen.clone()
    } else {
        // première fois : ce qui a déjà été repris (copié chez nous) est connu, le reste vient d'être épinglé
        let copied: Vec<String> = std::fs::read_dir(&dst)
            .map(|rd| rd.flatten().filter_map(|e| e.file_name().into_string().ok()).map(|n| format!("lnk:{}", n.to_lowercase())).collect())
            .unwrap_or_default();
        cur.iter().filter(|k| k.starts_with("app:") || copied.contains(k)).cloned().collect()
    };
    let key = |p: &str| p.to_lowercase();
    let mut add: Vec<String> = vec![];
    let mut del: Vec<String> = vec![];
    for n in &lnks {
        if seen.contains(&format!("lnk:{}", n.to_lowercase())) {
            continue;
        }
        let to = dst.join(n);
        if std::fs::copy(src.join(n), &to).is_err() {
            continue;
        }
        let to = to.display().to_string();
        // déjà épinglée chez nous par son exe : pas de doublon
        let target = unsafe { read_lnk(&to) }.map(|i| key(&i.target)).unwrap_or_default();
        if !target.is_empty() && c.bar_pins.iter().any(|p| key(p) == target) {
            continue;
        }
        add.push(to);
    }
    if let Some(v) = &ids {
        for id in v {
            if !seen.contains(&format!("app:{}", id.to_lowercase())) {
                add.push(format!("shell:AppsFolder\\{id}"));
            }
        }
    }
    for k in seen.iter().filter(|k| !cur.contains(k)) {
        if let Some(n) = k.strip_prefix("lnk:") {
            del.push(key(&dst.join(n).display().to_string()));
        } else if let Some(id) = k.strip_prefix("app:") {
            del.push(format!("shell:appsfolder\\{id}"));
        }
    }
    let changed = add.iter().any(|a| !c.bar_pins.iter().any(|p| key(p) == key(a))) || c.bar_pins.iter().any(|p| del.contains(&key(p)));
    if changed {
        let names = |v: &[String]| v.iter().map(|p| p.rsplit(['\\', '/']).next().unwrap_or("").to_string()).collect::<Vec<_>>().join(", ");
        log(&format!("barre : épingles de Windows suivies (+ {} / - {})", names(&add), names(&del)));
    }
    let _ = config::update(|c| {
        c.bar_pins.retain(|p| !del.contains(&key(p)));
        for a in &add {
            if !c.bar_pins.iter().any(|p| key(p) == key(a)) {
                c.bar_pins.push(a.clone());
            }
        }
        c.bar_native_seen = cur.clone();
        c.bar_native_synced = true;
    });
    if changed {
        if let Some(a) = APP.get() {
            let _ = a.emit("bar-config", config_json());
        }
    }
}

/// Attend les changements du dossier des épingles de Windows (aucun réveil sinon) et resynchronise.
fn pins_watch_thread() {
    use windows::core::HSTRING;
    use windows::Win32::Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT};
    use windows::Win32::Storage::FileSystem::{FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification, FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE};
    use windows::Win32::System::Threading::{WaitForSingleObject, INFINITE};
    let Some(dir) = native_pins_dir() else { return };
    unsafe {
        let h = match FindFirstChangeNotificationW(&HSTRING::from(dir.as_os_str()), false.into(), FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE) {
            Ok(h) if !h.is_invalid() => h,
            _ => {
                log("barre : suivi des épingles de Windows impossible");
                return;
            }
        };
        while WaitForSingleObject(h, INFINITE) == WAIT_OBJECT_0 {
            // laisse Windows (ou la mise à jour d'une appli qui recrée son raccourci) finir avant de comparer
            loop {
                if FindNextChangeNotification(h).is_err() {
                    let _ = FindCloseChangeNotification(h);
                    return;
                }
                if WaitForSingleObject(h, 1500) == WAIT_TIMEOUT {
                    break;
                }
            }
            sync_native_pins();
        }
        let _ = FindCloseChangeNotification(h);
    }
}

/// Valeur « Favorites » de la barre de Windows : on y trouve, dans l'ordre, les noms des raccourcis épinglés.
fn taskband_blob() -> Vec<u8> {
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_BINARY};
    let key = w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Taskband");
    let mut len = 0u32;
    unsafe {
        if RegGetValueW(HKEY_CURRENT_USER, key, w!("Favorites"), RRF_RT_REG_BINARY, None, None, Some(&mut len)).is_err() || len == 0 {
            return vec![];
        }
        let mut buf = vec![0u8; len as usize];
        if RegGetValueW(HKEY_CURRENT_USER, key, w!("Favorites"), RRF_RT_REG_BINARY, None, Some(buf.as_mut_ptr() as _), Some(&mut len)).is_err() {
            return vec![];
        }
        buf.truncate(len as usize);
        buf
    }
}

/// Applis du Store épinglées (« Nom_xxxxxxxxxxxxx!App ») et leur position dans le blob.
fn aumids(blob: &[u8]) -> Vec<(usize, String)> {
    let ok = |c: u16| c < 128 && ((c as u8).is_ascii_alphanumeric() || matches!(c as u8, b'.' | b'-' | b'_'));
    let mut out: Vec<(usize, String)> = vec![];
    for off in 0..2 {
        let Some(bytes) = blob.get(off..) else { continue };
        let s: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        for (i, &c) in s.iter().enumerate() {
            if c != b'!' as u16 {
                continue;
            }
            let mut a = i;
            while a > 0 && ok(s[a - 1]) {
                a -= 1;
            }
            let mut b = i + 1;
            while b < s.len() && ok(s[b]) {
                b += 1;
            }
            if a == i || b == i + 1 {
                continue;
            }
            let fam = String::from_utf16_lossy(&s[a..i]);
            let Some((name, publisher)) = fam.rsplit_once('_') else { continue };
            if name.is_empty() || publisher.len() != 13 || !publisher.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()) {
                continue;
            }
            let id = format!("{fam}!{}", String::from_utf16_lossy(&s[i + 1..b]));
            if !out.iter().any(|(_, x)| *x == id) {
                out.push((off + a * 2, id));
            }
        }
    }
    out
}

/// Applis épinglées à la barre de Windows, dans son ordre. Les raccourcis sont copiés chez nous
/// (%USERPROFILE%\.dynamicisland\pins) : nos épingles ne bougent plus si celles de Windows changent.
fn import_native_pins() -> Vec<String> {
    let Some(appdata) = std::env::var_os("APPDATA") else { return vec![] };
    let src = std::path::PathBuf::from(appdata).join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar");
    let blob = taskband_blob();
    let dst = config::dir().join("pins");
    let _ = std::fs::create_dir_all(&dst);
    let mut items: Vec<(usize, String)> = vec![];
    if let Ok(rd) = std::fs::read_dir(&src) {
        let mut files: Vec<_> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().map(|x| x.eq_ignore_ascii_case("lnk")).unwrap_or(false)).collect();
        files.sort();
        for p in files {
            let Some(name) = p.file_name().map(|n| n.to_string_lossy().to_string()) else { continue };
            let needle: Vec<u8> = name.encode_utf16().flat_map(|c| c.to_le_bytes()).collect();
            let pos = blob.windows(needle.len().max(1)).position(|w| w == needle.as_slice()).unwrap_or(usize::MAX);
            let to = dst.join(&name);
            if std::fs::copy(&p, &to).is_ok() {
                items.push((pos, to.display().to_string()));
            }
        }
    }
    for (pos, id) in aumids(&blob) {
        items.push((pos, format!("shell:AppsFolder\\{id}")));
    }
    items.sort_by_key(|x| x.0);
    items.into_iter().map(|x| x.1).collect()
}

#[derive(Default)]
struct LinkInfo {
    target: String,
    args: String,
    workdir: String,
    icon_file: String,
    icon_idx: i32,
}

fn expand_env(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(a) = rest.find('%') {
        let Some(b) = rest[a + 1..].find('%') else { break };
        out.push_str(&rest[..a]);
        let var = &rest[a + 1..a + 1 + b];
        out.push_str(&std::env::var(var).unwrap_or_else(|_| format!("%{var}%")));
        rest = &rest[a + b + 2..];
    }
    out.push_str(rest);
    out
}

unsafe fn read_lnk(path: &str) -> Option<LinkInfo> {
    use windows::core::{Interface, HSTRING};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, STGM_READ};
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
    link.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(path), STGM_READ).ok()?;
    let (mut t, mut a, mut ic, mut wd) = ([0u16; 1024], [0u16; 2048], [0u16; 1024], [0u16; 1024]);
    let mut idx = 0i32;
    let _ = link.GetPath(&mut t, std::ptr::null_mut(), 0);
    let _ = link.GetArguments(&mut a);
    let _ = link.GetWorkingDirectory(&mut wd);
    let _ = link.GetIconLocation(&mut ic, &mut idx);
    let s = |b: &[u16]| String::from_utf16_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())]);
    Some(LinkInfo { target: s(&t), args: s(&a), workdir: expand_env(&s(&wd)), icon_file: expand_env(&s(&ic)), icon_idx: idx })
}

/// Comment reconnaître les fenêtres d'une appli épinglée (comparé au chemin de l'exe de chaque fenêtre).
fn pin_match(pin: &str, info: Option<&LinkInfo>) -> serde_json::Value {
    let low = pin.to_lowercase();
    if let Some(rest) = low.strip_prefix("shell:appsfolder\\") {
        let fam = rest.split('!').next().unwrap_or("");
        return match fam.rsplit_once('_') {
            // dossier du paquet : …\WindowsApps\Nom_1.2.3.0_x64__éditeur\…
            Some((name, publisher)) => serde_json::json!({ "t": "pkg", "n": format!("\\{name}_"), "p": format!("__{publisher}\\") }),
            None => serde_json::json!({ "t": "none" }),
        };
    }
    let Some(i) = info else { return serde_json::json!({ "t": "path", "v": low }) };
    let t = i.target.to_lowercase();
    let file = t.rsplit('\\').next().unwrap_or("");
    if file == "update.exe" {
        // applis Squirrel (Discord…) : Update.exe --processStart Discord.exe
        let args = i.args.to_lowercase();
        let mut it = args.split_whitespace();
        while let Some(a) = it.next() {
            if a == "--processstart" {
                if let Some(x) = it.next() {
                    return serde_json::json!({ "t": "name", "v": x.trim_matches('"') });
                }
            }
        }
    }
    if t.ends_with(".exe") {
        serde_json::json!({ "t": "path", "v": t })
    } else if t.is_empty() && i.icon_file.to_lowercase().ends_with(".exe") {
        // raccourci sans cible (ex. « Explorateur de fichiers » : un emplacement du shell) :
        // l'exe de son icône est celui de ses fenêtres (%windir%\explorer.exe)
        serde_json::json!({ "t": "path", "v": i.icon_file.to_lowercase() })
    } else {
        serde_json::json!({ "t": "none" })
    }
}

/// Icône, nom et règle de correspondance d'un raccourci (.lnk) ou d'une appli du Store.
fn pin_icon(pin: &str) -> Option<serde_json::Value> {
    if pin.to_lowercase().starts_with("shell:") {
        let (img, name) = unsafe { shell_item(pin) };
        return Some(serde_json::json!({ "icon": img, "name": name, "match": pin_match(pin, None) }));
    }
    let info = unsafe { read_lnk(pin) };
    let name = std::path::Path::new(pin).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let mut img = None;
    if let Some(i) = &info {
        if !i.icon_file.is_empty() {
            img = extract_icon(&i.icon_file, i.icon_idx);
        }
        if img.is_none() && i.target.to_lowercase().ends_with(".exe") {
            img = audio::exe_icon(&i.target, 64);
        }
    }
    if img.is_none() {
        img = unsafe { shell_item(pin).0 };
    }
    Some(serde_json::json!({ "icon": img, "name": name, "match": pin_match(pin, info.as_ref()) }))
}

fn extract_icon(file: &str, idx: i32) -> Option<String> {
    use windows::core::HSTRING;
    use windows::Win32::UI::Shell::SHDefExtractIconW;
    let mut large = HICON::default();
    unsafe {
        SHDefExtractIconW(&HSTRING::from(file), idx, 0, Some(&mut large), None, 256).ok().ok()?;
        if large.is_invalid() {
            return None;
        }
        audio::hicon_png(large, 64)
    }
}

/// Icône et nom d'un élément du shell (appli du Store « shell:AppsFolder\… », raccourci…).
unsafe fn shell_item(name: &str) -> (Option<String>, String) {
    use windows::core::{Interface, HSTRING};
    use windows::Win32::Foundation::SIZE;
    use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::{IShellItem, IShellItemImageFactory, SHCreateItemFromParsingName, SIGDN_NORMALDISPLAY, SIIGBF_ICONONLY};
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(name), None) else { return (None, String::new()) };
    let mut label = String::new();
    if let Ok(p) = item.GetDisplayName(SIGDN_NORMALDISPLAY) {
        label = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
    }
    let img = item
        .cast::<IShellItemImageFactory>()
        .ok()
        .and_then(|f| f.GetImage(SIZE { cx: 64, cy: 64 }, SIIGBF_ICONONLY).ok())
        .and_then(|bm| hbitmap_png(bm));
    (img, label)
}

/// Bitmap 32 bits (alpha prémultiplié, tel que rendu par le shell) → PNG base64. Détruit le bitmap.
unsafe fn hbitmap_png(bm: windows::Win32::Graphics::Gdi::HBITMAP) -> Option<String> {
    use windows::Win32::Graphics::Gdi::*;
    let res = (|| {
        let mut b = BITMAP::default();
        if GetObjectW(bm.into(), std::mem::size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as _)) == 0 {
            return None;
        }
        let (w, h) = (b.bmWidth, b.bmHeight.abs());
        if w <= 0 || h <= 0 {
            return None;
        }
        let mut bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
            ..Default::default()
        };
        let dc = GetDC(None);
        let mut buf = vec![0u8; (w * h * 4) as usize];
        let lines = GetDIBits(dc, bm, 0, h as u32, Some(buf.as_mut_ptr() as _), &mut bi, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        if lines == 0 {
            return None;
        }
        let has_alpha = buf.chunks_exact(4).any(|p| p[3] != 0);
        for p in buf.chunks_exact_mut(4) {
            p.swap(0, 2);
            if !has_alpha {
                p[3] = 255;
            } else if p[3] > 0 && p[3] < 255 {
                let a = p[3] as u32;
                for c in &mut p[..3] {
                    *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
                }
            }
        }
        let img = image::RgbaImage::from_raw(w as u32, h as u32, buf)?;
        let mut png = std::io::Cursor::new(Vec::new());
        img.write_to(&mut png, image::ImageFormat::Png).ok()?;
        Some(format!("data:image/png;base64,{}", B64.encode(png.into_inner())))
    })();
    let _ = DeleteObject(bm.into());
    res
}

/* ====================== fond d'écran (verre) ====================== */

fn wallpaper_path() -> Option<std::path::PathBuf> {
    if let Some(a) = std::env::var_os("APPDATA") {
        let p = std::path::PathBuf::from(a).join(r"Microsoft\Windows\Themes\TranscodedWallpaper");
        if p.is_file() {
            return Some(p);
        }
    }
    let mut buf = [0u16; 520];
    unsafe {
        SystemParametersInfoW(SPI_GETDESKWALLPAPER, buf.len() as u32, Some(buf.as_mut_ptr() as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).ok()?;
    }
    let n = buf.iter().position(|&c| c == 0).unwrap_or(0);
    let p = std::path::PathBuf::from(String::from_utf16_lossy(&buf[..n]));
    p.is_file().then_some(p)
}

/// "WallpaperStyle" : 2 = étirer, 6 = ajuster, sinon remplir (le plus courant).
fn wallpaper_style() -> u32 {
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
    let mut buf = [0u16; 16];
    let mut len = (buf.len() * 2) as u32;
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, w!(r"Control Panel\Desktop"), w!("WallpaperStyle"), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as _), Some(&mut len)) };
    if r.is_err() {
        return 10;
    }
    let n = buf.iter().position(|&c| c == 0).unwrap_or(0);
    String::from_utf16_lossy(&buf[..n]).trim().parse().unwrap_or(10)
}

/// Découpe uniquement la bande basse du fond d'écran sous la barre (`band + 56 px` de haut au lieu de 464 px) :
/// 4× moins de RAM / GPU texture, et totalement invariant quand la fenêtre grandit pour un menu.
fn render_wall(g: Geom, mon: (i32, i32, f64, f64)) -> Option<String> {
    use image::{imageops, Rgba, RgbaImage};
    let path = wallpaper_path()?;
    let img = image::load_from_memory(&std::fs::read(path).ok()?).ok()?.to_rgba8();
    let (iw, ih) = (img.width() as f64, img.height() as f64);
    let (mx, my, mw, mh) = mon;
    let (dx, dy, dw, dh) = match wallpaper_style() {
        2 => (0.0, 0.0, mw, mh),
        6 => {
            let s = (mw / iw).min(mh / ih);
            ((mw - iw * s) / 2.0, (mh - ih * s) / 2.0, iw * s, ih * s)
        }
        _ => {
            let s = (mw / iw).max(mh / ih);
            ((mw - iw * s) / 2.0, (mh - ih * s) / 2.0, iw * s, ih * s)
        }
    };
    let strip_h_css = (g.band + 56.0).max(112.0);
    let wh = strip_h_css * g.scale;
    let ww = g.w * g.scale;
    let wx = (g.x - mx) as f64;
    // Bande ancrée sur le bas de l'écran (g.bottom)
    let wy = ((g.bottom - my) as f64 - wh).max(0.0);
    let k = 1.0 / g.scale;
    let (ow, oh) = ((ww * k).round().max(1.0) as u32, (wh * k).round().max(1.0) as u32);
    let mut out = RgbaImage::from_pixel(ow, oh, Rgba([12, 12, 14, 255]));
    let (x0, y0) = (wx.max(dx), wy.max(dy));
    let (x1, y1) = ((wx + ww).min(dx + dw), (wy + wh).min(dy + dh));
    if x1 > x0 && y1 > y0 {
        let sx = ((x0 - dx) / dw * iw).floor().clamp(0.0, iw - 1.0);
        let sy = ((y0 - dy) / dh * ih).floor().clamp(0.0, ih - 1.0);
        let sw = ((x1 - x0) / dw * iw).ceil().clamp(1.0, iw - sx);
        let sh = ((y1 - y0) / dh * ih).ceil().clamp(1.0, ih - sy);
        let crop = imageops::crop_imm(&img, sx as u32, sy as u32, sw as u32, sh as u32).to_image();
        let tw = ((x1 - x0) * k).round().max(1.0) as u32;
        let th = ((y1 - y0) * k).round().max(1.0) as u32;
        let part = imageops::resize(&crop, tw, th, imageops::FilterType::Triangle);
        imageops::overlay(&mut out, &part, ((x0 - wx) * k).round() as i64, ((y0 - wy) * k).round() as i64);
    }
    let rgb = image::DynamicImage::ImageRgba8(out).to_rgb8();
    let mut buf = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, 86).encode_image(&rgb).ok()?;
    Some(format!("data:image/jpeg;base64,{}", B64.encode(buf)))
}

/// Chaque seconde : la barre de Windows est-elle restée cachée ? l'explorateur a-t-il été relancé ?
/// Toutes les 4 s : fond d'écran changé ? écran changé (résolution, échelle) ? → on se met à jour.
fn watch_thread(app: AppHandle) {
    let mut last_mon = (0, 0, 0u32, 0u32, 0u64);
    let mut last_tray: isize = 0;
    let mut n: u64 = 0;
    loop {
        if n > 0 {
            std::thread::sleep(Duration::from_secs(2));
        }
        n += 1;
        if app.get_webview_window("bar").is_none() || HUNG.load(SeqCst) {
            continue;
        }
        if config::get().bar_hide_native && !FULLSCREEN.load(SeqCst) && !PEEK.load(SeqCst) {
            match tray() {
                Some(t) => {
                    let tv = t.0 as isize;
                    if last_tray != 0 && tv != last_tray {
                        // explorateur relancé : la réservation du bas de l'écran est perdue, on refait tout
                        log("barre : explorateur relancé");
                        REGISTERED.store(false, SeqCst);
                        NATIVE_HIDDEN.store(false, SeqCst);
                        sec::explorer_restarted();
                    }
                    last_tray = tv;
                    if !NATIVE_HIDDEN.load(SeqCst) {
                        // explorateur pas encore prêt quand la barre s'est ouverte (ouverture de session), ou relancé
                        hide_native();
                        place(&app);
                    } else {
                        ensure_native_hidden();
                    }
                }
                None => last_tray = 0,
            }
        }
        if !FULLSCREEN.load(SeqCst) && !PEEK.load(SeqCst) {
            // fenêtre bien à sa place et à sa taille ? (changement d'écran, d'échelle, appli qui la bouge…)
            let h = hwnd(BAR_HWND.load(SeqCst));
            let want = *TARGET.lock();
            let mut cur = RECT::default();
            let off = !h.0.is_null() && want.is_some_and(|t| unsafe { GetWindowRect(h, &mut cur) }.is_ok() && cur != t);
            // la barre de Windows a fini de libérer le bas de l'écran (ou une autre barre l'a pris) ?
            let band_bottom = crate::tray::BAND_RECT.lock().map(|r| r.bottom);
            let moved = n % 2 == 0 && !config::get().bar_autohide && free_bottom().is_some_and(|b| Some(b) != band_bottom);
            if off || moved {
                place(&app);
            }
        }
        sec::sync(&app);
        if n % 2 != 1 {
            continue;
        }
        let (px, py, pw, ph, pscale) = primary();
        let mon = (px, py, pw as u32, ph as u32, pscale.to_bits());
        if mon != last_mon {
            last_mon = mon;
            place(&app);
        }
        let mtime = wallpaper_path()
            .and_then(|p| std::fs::metadata(p).ok())
            .and_then(|md| md.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64)
            .unwrap_or(1);
        let g = *GEOM.lock();
        if let Some(g) = g {
            let sig = 0x5741_4C4C_0002u64
                ^ mtime
                ^ ((g.bottom as u64) << 40)
                ^ ((g.w as u64) << 20)
                ^ ((g.band as u64) << 10)
                ^ (g.scale.to_bits() >> 3)
                ^ ((wallpaper_style() as u64) << 60);
            if WALL_SIG.swap(sig, SeqCst) != sig {
                let wall = cached_wall(sig).or_else(|| {
                    let w = render_wall(g, (px, py, pw as f64, ph as f64));
                    if let Some(w) = &w {
                        let _ = std::fs::write(config::dir().join("bar-wall.txt"), format!("{sig}\n{w}"));
                    }
                    w
                });
                *WALL.lock() = wall.clone();
                let _ = app.emit("bar-wallpaper", wall);
            }
        }
        sec::walls(&app, mtime);
        // Nettoie les PIDs fermés du cache EXES pour éviter toute fuite mémoire au fil des heures
        if n % 30 == 1 {
            let mut exes = EXES.lock();
            if exes.len() > 200 {
                exes.clear();
            }
        }
    }
}

/// Fond découpé au lancement précédent (même fond, même écran) : la barre a son verre tout de suite.
fn cached_wall(sig: u64) -> Option<String> {
    let s = std::fs::read_to_string(config::dir().join("bar-wall.txt")).ok()?;
    let (head, body) = s.split_once('\n')?;
    (head.trim().parse::<u64>().ok()? == sig && body.starts_with("data:image/")).then(|| body.to_string())
}

/// Au lancement : le fond déjà découpé, avant même que la surveillance tourne.
fn preload_wall() {
    if WALL.lock().is_some() {
        return;
    }
    if let Ok(s) = std::fs::read_to_string(config::dir().join("bar-wall.txt")) {
        if let Some((_, body)) = s.split_once('\n') {
            if body.starts_with("data:image/") {
                *WALL.lock() = Some(body.to_string());
            }
        }
    }
}

/* ====================== CPU et mémoire (puce « système ») ====================== */

static CPU_LAST: Lazy<Mutex<(u64, u64)>> = Lazy::new(|| Mutex::new((0, 0)));

/// Charge du processeur depuis l'appel précédent (en %), mémoire vive utilisée et totale (octets).
pub fn sys_load() -> serde_json::Value {
    // une barre par écran, chacune sonde : la mesure est partagée (sinon la charge se mesurait sur
    // des intervalles minuscules et sautait)
    static LAST: Lazy<Mutex<Option<(Instant, serde_json::Value)>>> = Lazy::new(Default::default);
    if let Some((t, v)) = LAST.lock().as_ref() {
        if t.elapsed() < Duration::from_millis(900) {
            return v.clone();
        }
    }
    let v = sys_load_now();
    *LAST.lock() = Some((Instant::now(), v.clone()));
    v
}

fn sys_load_now() -> serde_json::Value {
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use windows::Win32::System::Threading::GetSystemTimes;
    let ft = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
    let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    let mut cpu = None;
    if unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.is_ok() {
        // le temps noyau inclut le temps d'inactivité
        let total = ft(kernel) + ft(user);
        let idle = ft(idle);
        let mut last = CPU_LAST.lock();
        let (dt, di) = (total.saturating_sub(last.0), idle.saturating_sub(last.1));
        if last.0 != 0 && dt > 0 {
            cpu = Some(((dt - di.min(dt)) as f64 * 100.0 / dt as f64).clamp(0.0, 100.0));
        }
        *last = (total, idle);
    }
    let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    let ok = unsafe { GlobalMemoryStatusEx(&mut m) }.is_ok();
    let (rx, tx) = net_totals();
    serde_json::json!({
        "net_rx": rx,
        "net_tx": tx,
        "cpu": cpu,
        "ram_used": if ok { m.ullTotalPhys - m.ullAvailPhys } else { 0 },
        "ram_total": if ok { m.ullTotalPhys } else { 0 },
    })
}

/// Octets reçus et envoyés depuis le démarrage, sur les cartes réseau physiques connectées
/// (les cartes virtuelles recompteraient le même trafic).
fn net_totals() -> (u64, u64) {
    use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
    use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
    let mut t: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    if unsafe { GetIfTable2(&mut t) }.is_err() || t.is_null() {
        return (0, 0);
    }
    let (mut rx, mut tx) = (0u64, 0u64);
    unsafe {
        let n = (*t).NumEntries as usize;
        let rows = std::slice::from_raw_parts((*t).Table.as_ptr(), n);
        for r in rows {
            let hardware = r.InterfaceAndOperStatusFlags._bitfield & 1 != 0;
            if hardware && r.OperStatus == IfOperStatusUp && r.Type != 24 {
                rx += r.InOctets;
                tx += r.OutOctets;
            }
        }
        FreeMibTable(t as *const _);
    }
    (rx, tx)
}

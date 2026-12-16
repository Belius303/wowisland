//! Barres des écrans secondaires : une fenêtre « barsecN » par écran autre que le principal, avec sa propre
//! réservation du bas de l'écran (AppBar), sa zone cliquable, son masquage automatique et son fond d'écran.
//! Elles chargent la même page que la barre principale (mêmes épingles, mêmes widgets) ; les évènements
//! propres à une fenêtre portent son nom en suffixe (« bar-reveal/barsec1 »).
//!
//! Aucun verrou n'est gardé pendant un appel qui peut attendre une autre fenêtre (création de fenêtre,
//! messages AppBar à l'explorateur) : le fil principal touche aussi ces listes (commandes de la barre).

use super::*;
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};

#[derive(Clone)]
struct Sec {
    label: String,
    hwnd: isize,
    /// écran (px physiques) et son échelle
    mon: RECT,
    scale: f64,
    geom: Option<Geom>,
    registered: bool,
    inside: bool,
    revealed: bool,
    left_at: Option<Instant>,
    /// caché : appli en plein écran sur cet écran
    covered: bool,
    pop_open: bool,
    wall_sig: u64,
    wall: Option<String>,
}

static SECS: Lazy<Mutex<Vec<Sec>>> = Lazy::new(|| Mutex::new(vec![]));
static RECTS_SEC: Lazy<Mutex<HashMap<String, Vec<overlay::Rect>>>> = Lazy::new(Default::default);
static NEXT: AtomicU64 = AtomicU64::new(0);
/// Barres de Windows des écrans secondaires (« Shell_SecondaryTrayWnd »), pour les recacher.
static NATIVE: Lazy<Mutex<Vec<isize>>> = Lazy::new(|| Mutex::new(vec![]));
/// Une seule mise à jour des barres à la fois (fil de surveillance, changement de réglages). Jamais pris
/// par le fil principal.
static SYNC: Lazy<Mutex<()>> = Lazy::new(|| Mutex::new(()));

pub fn is_sec(label: &str) -> bool {
    label.starts_with("barsec")
}

/// Barre sur tous les écrans ? (préférence de la barre, oui par défaut)
pub fn wanted() -> bool {
    let c = config::get();
    c.bar && c.bar_prefs.get("allMonitors").and_then(|v| v.as_bool()).unwrap_or(true)
}

/// Écrans autres que le principal : (rectangle, échelle).
fn monitors() -> Vec<(RECT, f64)> {
    unsafe extern "system" fn cb(m: HMONITOR, _dc: HDC, _r: *mut RECT, l: LPARAM) -> BOOL {
        let out = &mut *(l.0 as *mut Vec<(RECT, f64)>);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(m, &mut mi).as_bool() && mi.dwFlags & 1 == 0 {
            // 1 = MONITORINFOF_PRIMARY
            let (mut dx, mut dy) = (96u32, 96u32);
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
            out.push((mi.rcMonitor, dx.max(48) as f64 / 96.0));
        }
        BOOL(1)
    }
    let mut out: Vec<(RECT, f64)> = vec![];
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(cb), LPARAM(&mut out as *mut _ as isize));
    }
    out
}

/* ====================== barres de Windows des autres écrans ====================== */

fn find_native() -> Vec<isize> {
    let mut out = vec![];
    unsafe {
        let mut after: Option<HWND> = None;
        loop {
            match FindWindowExW(None, after, w!("Shell_SecondaryTrayWnd"), PCWSTR::null()) {
                Ok(h) if !h.is_invalid() => {
                    out.push(h.0 as isize);
                    after = Some(h);
                }
                _ => break,
            }
        }
    }
    *NATIVE.lock() = out.clone();
    out
}

/// Cache les barres de Windows des autres écrans (si nos barres y sont).
pub fn hide_native_secondary() {
    // seulement si la barre de Windows est cachée (option) : sinon elle garde sa place sous la nôtre
    if !NATIVE_HIDDEN.load(SeqCst) || !wanted() || SECS.lock().is_empty() {
        return;
    }
    for h in find_native() {
        unsafe {
            if IsWindowVisible(hwnd(h)).as_bool() {
                let _ = ShowWindow(hwnd(h), SW_HIDE);
            }
        }
    }
}

pub fn restore_native_secondary() {
    for h in find_native() {
        unsafe {
            let _ = ShowWindow(hwnd(h), SW_SHOWNA);
        }
    }
}

/// Crochet WinEvent : une barre de Windows secondaire réapparaît ?
pub fn is_native_secondary(h: isize) -> bool {
    NATIVE.lock().contains(&h)
}

/// Une de nos barres secondaires ?
pub fn is_bar_hwnd(h: isize) -> bool {
    SECS.lock().iter().any(|s| s.hwnd == h)
}

/// L'explorateur a redémarré : les réservations du bas des écrans sont perdues, on les refait.
pub fn explorer_restarted() {
    for s in SECS.lock().iter_mut() {
        s.registered = false;
    }
    NATIVE.lock().clear();
    place_all(true);
}

/* ====================== fenêtres ====================== */

/// Ajoute / retire / replace les barres selon les écrans branchés. Appelé par la surveillance (chaque seconde).
pub fn sync(app: &AppHandle) {
    let _g = SYNC.lock();
    let want = if wanted() && !HUNG.load(SeqCst) { monitors() } else { vec![] };
    // écrans débranchés ou changés (résolution, position, échelle) : leur barre disparaît
    let gone: Vec<Sec> = {
        let mut secs = SECS.lock();
        let (keep, gone): (Vec<Sec>, Vec<Sec>) = secs.drain(..).partition(|s| want.iter().any(|m| m.0 == s.mon && m.1 == s.scale));
        *secs = keep;
        gone
    };
    for s in gone {
        destroy(app, &s);
    }
    let missing: Vec<(RECT, f64)> = {
        let secs = SECS.lock();
        want.into_iter().filter(|m| !secs.iter().any(|s| s.mon == m.0)).collect()
    };
    for m in missing {
        if let Some(s) = create(app, m) {
            if !wanted() {
                // barre désactivée pendant la création de la fenêtre
                destroy(app, &s);
                continue;
            }
            SECS.lock().push(s);
            hide_native_secondary();
        }
    }
    if SECS.lock().is_empty() {
        if !NATIVE.lock().is_empty() && !wanted() && NATIVE_HIDDEN.load(SeqCst) {
            restore_native_secondary();
            NATIVE.lock().clear();
        }
        return;
    }
    place_all(false);
    cover_check(app);
}

fn create(app: &AppHandle, (mon, scale): (RECT, f64)) -> Option<Sec> {
    let label = format!("barsec{}", NEXT.fetch_add(1, SeqCst) + 1);
    let built = WebviewWindowBuilder::new(app, &label, WebviewUrl::App("bar.html".into()))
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
            log(&format!("barre secondaire : fenêtre impossible ({e})"));
            return None;
        }
    };
    let h = overlay::hwnd_of(&win);
    unsafe {
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
        SetWindowLongPtrW(h, GWL_EXSTYLE, ex | (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) as isize);
    }
    let _ = win.set_ignore_cursor_events(true);
    let mut s = Sec { label, hwnd: h.0 as isize, mon, scale, geom: None, registered: false, inside: false, revealed: true, left_at: None, covered: false, pop_open: false, wall_sig: 0, wall: None };
    place_one(&mut s);
    let _ = win.show();
    log(&format!("barre secondaire : {} sur l'écran {}x{} en {},{}", s.label, mon.right - mon.left, mon.bottom - mon.top, mon.left, mon.top));
    Some(s)
}

fn unregister_one(s: &mut Sec) {
    if s.registered {
        s.registered = false;
        let mut d = abd(hwnd(s.hwnd));
        unsafe { SHAppBarMessage(ABM_REMOVE, &mut d) };
    }
}

fn destroy(app: &AppHandle, s: &Sec) {
    let mut s = s.clone();
    unregister_one(&mut s);
    RECTS_SEC.lock().remove(&s.label);
    if let Some(w) = app.get_webview_window(&s.label) {
        let _ = w.destroy();
    }
    log(&format!("barre secondaire : {} retirée", s.label));
}

/// Toutes les barres secondaires retirées (barre désactivée, option décochée).
pub fn destroy_all(app: &AppHandle) {
    let _g = SYNC.lock();
    let all: Vec<Sec> = SECS.lock().drain(..).collect();
    for s in &all {
        destroy(app, s);
    }
    if !all.is_empty() {
        restore_native_secondary();
    }
}

/// À la sortie : rend le bas des écrans.
pub fn shutdown() {
    let mut all: Vec<Sec> = SECS.lock().clone();
    for s in &mut all {
        unregister_one(s);
    }
    restore_native_secondary();
}

/// Réserve le bas de l'écran et met la fenêtre à sa place (px physiques).
fn place_one(s: &mut Sec) {
    let h = hwnd(s.hwnd);
    let RECT { left: mx, top: my, right, bottom: mb } = s.mon;
    let (mw, scale) = (right - mx, s.scale);
    let band_l = band_for(&config::get().bar_size);
    let band = (band_l * scale).round() as i32;
    let pop_l = if s.pop_open { POP } else { POP_IDLE };
    let pop = (pop_l * scale).round() as i32;
    let mut bottom = mb;
    if config::get().bar_autohide {
        unregister_one(s);
    } else {
        let mut d = abd(h);
        unsafe {
            if !s.registered && SHAppBarMessage(ABM_NEW, &mut d) != 0 {
                s.registered = true;
            }
            d.rc = RECT { left: mx, top: mb - band, right, bottom: mb };
            SHAppBarMessage(ABM_QUERYPOS, &mut d);
            d.rc.top = d.rc.bottom - band;
            SHAppBarMessage(ABM_SETPOS, &mut d);
        }
        if d.rc.bottom > my && d.rc.bottom <= mb {
            bottom = d.rc.bottom;
        }
    }
    let y = bottom - band - pop;
    let target = RECT { left: mx, top: y, right, bottom };
    fit(h, target);
    unsafe {
        let mut f = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        if GetWindowThreadProcessId(h, None) != GetCurrentThreadId() {
            f |= SWP_ASYNCWINDOWPOS;
        }
        let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, f);
    }
    s.geom = Some(Geom { x: mx, y, w: mw as f64 / scale, h: (band + pop) as f64 / scale, scale, bottom: mb, band: band_l });
}

/// Replace toutes les barres (taille ou masquage auto changés). `force` : même si rien n'a bougé.
pub fn place_all(force: bool) {
    let list: Vec<Sec> = SECS.lock().clone();
    for mut s in list {
        if s.covered {
            continue;
        }
        let before = s.geom;
        let mut cur = RECT::default();
        let off = before.is_none_or(|g| {
            unsafe { GetWindowRect(hwnd(s.hwnd), &mut cur) }.is_ok()
                && (cur.left != g.x || cur.top != g.y || cur.right - cur.left != s.mon.right - s.mon.left)
        });
        if !force && !off && (s.registered != config::get().bar_autohide) {
            continue;
        }
        place_one(&mut s);
        let mut secs = SECS.lock();
        if let Some(t) = secs.iter_mut().find(|t| t.label == s.label) {
            t.geom = s.geom;
            t.registered = s.registered;
        }
    }
}

/// Redimensionnement dynamique de la hauteur transparente d'une barre secondaire.
pub fn set_pop_open(label: &str, on: bool) {
    let mut target_s: Option<Sec> = None;
    {
        let mut secs = SECS.lock();
        if let Some(t) = secs.iter_mut().find(|t| t.label == label) {
            if t.pop_open == on {
                return;
            }
            t.pop_open = on;
            target_s = Some(t.clone());
        }
    }
    if let Some(mut s) = target_s {
        let h = hwnd(s.hwnd);
        let RECT { left: mx, top: _my, right, bottom: mb } = s.mon;
        let (mw, scale) = (right - mx, s.scale);
        let band_l = band_for(&config::get().bar_size);
        let band = (band_l * scale).round() as i32;
        let pop_l = if on { POP } else { POP_IDLE };
        let pop = (pop_l * scale).round() as i32;
        let bottom = s.geom.map(|g| g.bottom).unwrap_or(mb);
        let y = bottom - band - pop;
        fit(h, RECT { left: mx, top: y, right, bottom });
        s.geom = Some(Geom { x: mx, y, w: mw as f64 / scale, h: (band + pop) as f64 / scale, scale, bottom: mb, band: band_l });
        if let Some(t) = SECS.lock().iter_mut().find(|t| t.label == label) {
            t.geom = s.geom;
        }
    }
}

/// Une appli en plein écran (jeu, vidéo) sur un écran secondaire : sa barre s'efface en douceur.
fn cover_check(app: &AppHandle) {
    let fg = unsafe { GetForegroundWindow() };
    let mut fr = RECT::default();
    let fg_ok = !fg.is_invalid() && unsafe { GetWindowRect(fg, &mut fr) }.is_ok() && {
        let mut buf = [0u16; 32];
        let n = unsafe { GetClassNameW(fg, &mut buf) };
        let cls = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(fg, Some(&mut pid)) };
        !matches!(cls.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") && pid != std::process::id()
    };
    let list: Vec<(String, RECT, bool)> = SECS.lock().iter().map(|s| (s.label.clone(), s.mon, s.covered)).collect();
    for (label, mon, was) in list {
        let covered = fg_ok && fr.left <= mon.left && fr.top <= mon.top && fr.right >= mon.right && fr.bottom >= mon.bottom;
        if covered == was {
            continue;
        }
        if let Some(t) = SECS.lock().iter_mut().find(|t| t.label == label) {
            t.covered = covered;
            t.inside = false;
        }
        let Some(w) = app.get_webview_window(&label) else { continue };
        if covered {
            let _ = w.set_ignore_cursor_events(true);
            let _ = app.emit(&format!("bar-reveal/{label}"), false);
            let app2 = app.clone();
            let lbl2 = label.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(240));
                if SECS.lock().iter().any(|t| t.label == lbl2 && t.covered) {
                    if let Some(w2) = app2.get_webview_window(&lbl2) {
                        let _ = w2.hide();
                    }
                }
            });
        } else {
            let _ = w.show();
            let _ = app.emit(&format!("bar-reveal/{label}"), true);
        }
    }
}

/* ====================== curseur ====================== */

pub fn set_rects(label: &str, r: Vec<overlay::Rect>) {
    RECTS_SEC.lock().insert(label.to_string(), r);
}

/// Même test que la barre principale, pour chaque barre secondaire (appelé ~60 fois/s).
pub fn tick(app: &AppHandle, px: i32, py: i32, held_btn: bool, pressed: bool, autohide: bool) {
    let mut changes: Vec<(String, Option<bool>, Option<bool>, bool, bool)> = vec![];
    {
        let mut secs = SECS.lock();
        if secs.is_empty() {
            return;
        }
        let mut rects = RECTS_SEC.lock();
        for s in secs.iter_mut() {
            let Some(g) = s.geom else { continue };
            if s.covered {
                continue;
            }
            let lx = (px - g.x) as f64 / g.scale;
            let ly = (py - g.y) as f64 / g.scale;
            let in_win = lx >= 0.0 && lx <= g.w && ly >= 0.0 && ly <= g.h;
            let in_band = in_win && ly >= g.h - g.band;
            let mut stale = false;
            let in_rect = in_win
                && rects.get(&s.label).is_some_and(|rs| {
                    rs.iter().any(|r| {
                        if r.zone == 2 && !held_btn {
                            stale = true;
                            return false;
                        }
                        lx >= r.x - 2.0 && lx <= r.x + r.w + 2.0 && ly >= r.y - 2.0 && ly <= r.y + r.h + 2.0
                    })
                });
            if stale {
                if let Some(rs) = rects.get_mut(&s.label) {
                    rs.retain(|r| r.zone != 2);
                }
            }
            let mut revealed = s.revealed;
            if autohide {
                if !revealed && in_win && py >= g.bottom - 2 {
                    revealed = true;
                    s.left_at = None;
                } else if revealed && !(in_band || in_rect) {
                    let since = *s.left_at.get_or_insert_with(Instant::now);
                    if since.elapsed() > Duration::from_millis(700) {
                        revealed = false;
                        s.left_at = None;
                    }
                } else {
                    s.left_at = None;
                }
            } else {
                revealed = true;
            }
            let rev_change = (revealed != s.revealed).then_some(revealed);
            s.revealed = revealed;
            let inside = revealed && (in_band || in_rect);
            let in_change = (inside != s.inside).then_some(inside);
            s.inside = inside;
            // clic ailleurs pendant qu'un menu de cette barre est ouvert
            let outside = pressed && !inside && rects.get(&s.label).is_some_and(|rs| rs.iter().any(|r| r.zone == 1));
            if rev_change.is_some() || in_change.is_some() || stale || outside {
                changes.push((s.label.clone(), rev_change, in_change, stale, outside));
            }
        }
    }
    for (label, rev, inside, stale, outside) in changes {
        if outside {
            let _ = app.emit(&format!("bar-outside/{label}"), ());
        }
        if let Some(r) = rev {
            let _ = app.emit(&format!("bar-reveal/{label}"), r);
        }
        if stale {
            let _ = app.emit(&format!("bar-drag-cancel/{label}"), ());
        }
        if let Some(i) = inside {
            if let Some(w) = app.get_webview_window(&label) {
                let _ = w.set_ignore_cursor_events(!i);
            }
        }
    }
}

/// Place d'une barre secondaire (clic sur une icône de notification : position du menu).
pub fn geom_of(label: &str) -> Option<Geom> {
    SECS.lock().iter().find(|s| s.label == label).and_then(|s| s.geom)
}

pub fn revealed_of(label: &str) -> bool {
    SECS.lock().iter().find(|s| s.label == label).map(|s| s.revealed).unwrap_or(true)
}

/* ====================== fond d'écran ====================== */

pub fn wall_of(label: &str) -> Option<String> {
    SECS.lock().iter().find(|s| s.label == label).and_then(|s| s.wall.clone())
}

/// Découpe le fond sous chaque barre secondaire si le fond ou la place ont changé (`mtime` : date du fond).
pub fn walls(app: &AppHandle, mtime: u64) {
    let list: Vec<(String, Option<Geom>, RECT, u64)> = SECS.lock().iter().map(|s| (s.label.clone(), s.geom, s.mon, s.wall_sig)).collect();
    for (label, g, mon, old) in list {
        let Some(g) = g else { continue };
        let sig = 0x5741_4C4C_0002u64
            ^ mtime
            ^ ((g.bottom as u64) << 40)
            ^ ((g.w as u64) << 20)
            ^ ((g.band as u64) << 10)
            ^ (g.scale.to_bits() >> 3)
            ^ ((wallpaper_style() as u64) << 60)
            ^ ((mon.left as u64) << 8);
        if sig == old {
            continue;
        }
        let wall = render_wall(g, (mon.left, mon.top, (mon.right - mon.left) as f64, (mon.bottom - mon.top) as f64));
        if let Some(t) = SECS.lock().iter_mut().find(|t| t.label == label) {
            t.wall_sig = sig;
            t.wall = wall.clone();
        }
        let _ = app.emit(&format!("bar-wallpaper/{label}"), wall);
    }
}

//! Fenêtre overlay : position en haut au centre, styles Win32 (pas d'Alt-Tab, pas de vol de focus),
//! click-through hors de l'island (hit-test au curseur) et détection plein écran.

use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde::Deserialize;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewWindow};
use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows::Win32::UI::Shell::{SHQueryUserNotificationState, QUERY_USER_NOTIFICATION_STATE};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetCursorPos, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId,
    IsIconic, IsWindowVisible, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, HWND_TOPMOST, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

/// Rectangles interactifs en pixels CSS (logiques), relatifs à la fenêtre.
#[derive(Deserialize, Clone, Copy, Debug)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    /// 0 = l'île (le survol l'ouvre), 1 = zone cliquable qui n'ouvre pas l'île (flèches)
    #[serde(default)]
    pub zone: u8,
}

static RECTS: Lazy<Mutex<Vec<Rect>>> = Lazy::new(|| Mutex::new(vec![]));
static RECTS_VER: AtomicU64 = AtomicU64::new(1);
/// Tant que > maintenant, la fenêtre reste interactive (ex. pendant une capture).
static SUSPEND_UNTIL: Lazy<Mutex<Option<Instant>>> = Lazy::new(|| Mutex::new(None));

pub fn set_rects(r: Vec<Rect>) {
    *RECTS.lock() = r;
    RECTS_VER.fetch_add(1, Ordering::Relaxed);
}

pub fn hwnd_of(win: &WebviewWindow) -> HWND {
    HWND(win.hwnd().map(|h| h.0).unwrap_or(std::ptr::null_mut()))
}

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let win = app.get_webview_window("island").expect("fenêtre island");
    position(&win)?;

    let hwnd = hwnd_of(&win);
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) as isize);
    }
    win.set_ignore_cursor_events(true)?;
    win.show()?;

    let handle = app.clone();
    std::thread::Builder::new().name("overlay".into()).spawn(move || run(handle)).ok();
    Ok(())
}

/// Centre la fenêtre en haut de l'écran principal.
pub fn position(win: &WebviewWindow) -> tauri::Result<()> {
    if let Some(m) = win.primary_monitor()? {
        let size = win.outer_size()?;
        let x = m.position().x + (m.size().width as i32 - size.width as i32) / 2;
        let y = m.position().y;
        win.set_position(PhysicalPosition::new(x, y))?;
    }
    Ok(())
}

fn run(app: AppHandle) {
    let Some(win) = app.get_webview_window("island") else { return };
    let hwnd = hwnd_of(&win);
    let mut inside = false;
    let mut over_island = false;
    let mut last_fs_check = Instant::now() - Duration::from_secs(5);
    let mut fullscreen = false;
    let mut game_focused = false;
    let mut last_topmost = Instant::now();
    let mut last_pt = (i32::MIN, i32::MIN);
    let mut last_btn = false;
    let mut last_rver = 0u64;
    let mut last_bver = 0u64;
    let mut idle_ticks = 0u32;

    loop {
        // Proximité bords haut/bas (île ou barre) → 10 ms pour une réactivité instantanée ;
        // milieu d'écran au repos → 45 ms (quasi 0 % CPU).
        let near_edge = last_pt.1 != i32::MIN && (last_pt.1 < 95 || is_near_bottom(last_pt.1));
        let sleep_ms = if inside || over_island || near_edge {
            10
        } else if idle_ticks < 20 {
            20
        } else {
            45
        };
        std::thread::sleep(Duration::from_millis(sleep_ms));

        // --- hit-test curseur (100 % Win32 direct : zéro appel bloquant vers le fil principal Tauri) ---
        let mut pt = POINT::default();
        if unsafe { GetCursorPos(&mut pt) }.is_err() {
            continue;
        }
        let btn = unsafe {
            (GetAsyncKeyState(0x01) as u16 & 0x8000) != 0 || (GetAsyncKeyState(0x02) as u16 & 0x8000) != 0
        };
        let rver = RECTS_VER.load(Ordering::Relaxed);
        let bver = crate::taskbar::rects_version();
        let suspended = SUSPEND_UNTIL.lock().map(|t| t > Instant::now()).unwrap_or(false);
        let moved = (pt.x, pt.y) != last_pt;
        if moved || btn != last_btn {
            idle_ticks = 0;
        } else {
            idle_ticks = idle_ticks.saturating_add(1);
        }

        let need_hit = moved
            || btn != last_btn
            || rver != last_rver
            || bver != last_bver
            || suspended
            || crate::taskbar::needs_idle_tick();

        if need_hit {
            last_pt = (pt.x, pt.y);
            last_btn = btn;
            last_rver = rver;
            last_bver = bver;

            crate::taskbar::tick(pt.x, pt.y);

            let mut rc = RECT::default();
            if unsafe { GetWindowRect(hwnd, &mut rc) }.is_ok() {
                let dpi = unsafe { GetDpiForWindow(hwnd) };
                let scale = if dpi >= 48 { dpi as f64 / 96.0 } else { 1.0 };
                let lx = (pt.x - rc.left) as f64 / scale;
                let ly = (pt.y - rc.top) as f64 / scale;
                let hit = RECTS
                    .lock()
                    .iter()
                    .find(|r| lx >= r.x - 2.0 && lx <= r.x + r.w + 2.0 && ly >= r.y - 2.0 && ly <= r.y + r.h + 2.0)
                    .map(|r| r.zone);
                let (now_inside, now_island) = if game_focused && !suspended {
                    // En partie (surtout LoL) : 100 % click-through, jamais d'agrandissement au survol
                    (false, false)
                } else {
                    (suspended || hit.is_some(), suspended || hit == Some(0))
                };

                if now_inside != inside {
                    inside = now_inside;
                    let _ = win.set_ignore_cursor_events(!inside);
                }
                // les flèches restent cliquables sans ouvrir l'île
                if now_island != over_island {
                    over_island = now_island;
                    let _ = app.emit("hover", over_island);
                }
            }
        }

        // --- plein écran (jeux, vidéos, présentations) & focus jeu : détection rapide 150 ms ---
        if last_fs_check.elapsed() > Duration::from_millis(150) {
            last_fs_check = Instant::now();
            let fs = is_fullscreen_app_active();
            if fs != fullscreen {
                fullscreen = fs;
                let _ = app.emit("fullscreen", fs);
                crate::taskbar::on_fullscreen(fs);
            }
            let gf = is_game_foreground(fs);
            if gf != game_focused {
                game_focused = gf;
                let _ = app.emit("game-focus", gf);
                if gf {
                    if inside {
                        inside = false;
                        let _ = win.set_ignore_cursor_events(true);
                    }
                    if over_island {
                        over_island = false;
                        let _ = app.emit("hover", false);
                    }
                }
            }
        }

        // Re-affirme le "topmost" de temps en temps (certaines applis le volent).
        if last_topmost.elapsed() > Duration::from_secs(4) && !fullscreen {
            last_topmost = Instant::now();
            unsafe {
                let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
    }
}

fn primary_rect() -> RECT {
    unsafe {
        let m = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(m, &mut mi).as_bool() {
            mi.rcMonitor
        } else {
            RECT { left: 0, top: 0, right: 1920, bottom: 1080 }
        }
    }
}

fn is_near_bottom(py: i32) -> bool {
    let r = primary_rect();
    py >= r.bottom - 105 && py <= r.bottom + 4
}

fn is_fullscreen_app_active() -> bool {
    // 1) Vérification directe de la fenêtre au premier plan (réagit dès la 1re image à la sortie d'une vidéo plein écran)
    unsafe {
        let fg = GetForegroundWindow();
        if !fg.is_invalid() && IsWindowVisible(fg).as_bool() && !IsIconic(fg).as_bool() {
            let mut pid = 0u32;
            GetWindowThreadProcessId(fg, Some(&mut pid));
            if pid != std::process::id() {
                let mut buf = [0u16; 32];
                let n = GetClassNameW(fg, &mut buf);
                let cls = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
                if !matches!(cls.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Windows.UI.Core.CoreWindow") {
                    let mut wr = RECT::default();
                    if GetWindowRect(fg, &mut wr).is_ok() {
                        let mr = primary_rect();
                        if wr.left <= mr.left && wr.top <= mr.top && wr.right >= mr.right && wr.bottom >= mr.bottom {
                            return true;
                        }
                    }
                }
            }
        }
    }
    // 2) Jeux D3D exclusifs (3) ou mode présentation (4) — ignore QUNS_BUSY (2) qui traîne 500–800 ms après une vidéo
    match unsafe { SHQueryUserNotificationState() } {
        Ok(QUERY_USER_NOTIFICATION_STATE(s)) => matches!(s, 3 | 4),
        Err(_) => false,
    }
}

fn foreground_exe_lower() -> Option<String> {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_invalid() || !IsWindowVisible(fg).as_bool() || IsIconic(fg).as_bool() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        if pid == 0 || pid == std::process::id() {
            return None;
        }
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(h);
        ok.then(|| String::from_utf16_lossy(&buf[..len as usize]).to_lowercase())
    }
}

/// Vrai quand un jeu (surtout League of Legends en partie) est la fenêtre active :
/// verrouille l'île en mode click-through sans agrandissement au survol.
/// Note : LeagueClientUx.exe (sélection de champions) n'est PAS bloqué pour rester interactif.
fn is_game_foreground(fullscreen: bool) -> bool {
    if let Some(fg) = foreground_exe_lower() {
        // Client LoL (champ select / lobby) : reste interactif
        if fg.ends_with("\\leagueclientux.exe") || fg.ends_with("\\leagueclient.exe") {
            return false;
        }
        // Partie League of Legends (plein écran OU fenêtré sans bordure) : toujours verrouillé
        if fg.ends_with("\\league of legends.exe") {
            return true;
        }
        // Tout autre jeu en cours au premier plan
        if let Some(running) = crate::games::running_exe() {
            if fg == running {
                return true;
            }
            let fg_name = fg.rsplit('\\').next().unwrap_or("");
            let run_name = running.rsplit('\\').next().unwrap_or("");
            if !fg_name.is_empty() && fg_name == run_name {
                return true;
            }
        }
    }
    fullscreen && crate::games::state().running.is_some()
}

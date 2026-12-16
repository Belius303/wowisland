//! Zone de notification de la barre WowIsland : les icônes des applis (Discord, Steam, Process Lasso…),
//! affichées dans notre propre menu au lieu de la barre de Windows.
//!
//! Windows 11 n'a pas d'API pour lire ces icônes. Comme RetroBar (ManagedShell), on crée une fenêtre de
//! classe « Shell_TrayWnd » placée au-dessus de celle de l'explorateur : Shell_NotifyIcon et
//! SHAppBarMessage la trouvent en premier et lui envoient leurs WM_COPYDATA. On garde une copie des icônes
//! et on relaie TOUT, tel quel, à la vraie barre de l'explorateur : quand WowIsland s'arrête, sa fenêtre
//! disparaît et l'explorateur a toujours toutes les icônes. Au lancement, « TaskbarCreated » demande aux
//! applis de redéclarer leurs icônes (comme après un redémarrage de l'explorateur).

use crate::{audio, log};
use once_cell::sync::{Lazy, OnceCell};
use parking_lot::Mutex;
use serde::Serialize;
use std::sync::atomic::{AtomicIsize, Ordering::SeqCst};
use std::sync::mpsc::{channel, Sender};
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use windows::core::{w, BOOL, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

const MAGIC: u32 = 0x3475_3423;
const NIM_ADD: u32 = 0;
const NIM_MODIFY: u32 = 1;
const NIM_DELETE: u32 = 2;
const NIM_SETVERSION: u32 = 4;
const NIF_MESSAGE: u32 = 0x01;
const NIF_ICON: u32 = 0x02;
const NIF_TIP: u32 = 0x04;
const NIF_STATE: u32 = 0x08;
const NIF_GUID: u32 = 0x20;
const NIS_HIDDEN: u32 = 0x01;
const NIN_SELECT: u32 = 0x400;

#[derive(Clone)]
struct Icon {
    key: String,
    hwnd: isize,
    uid: u32,
    cb: u32,
    version: u32,
    tip: String,
    png: Option<String>,
    hidden: bool,
    pid: u32,
    exe: String,
}

#[derive(Serialize, Clone, PartialEq)]
pub struct TrayIcon {
    pub key: String,
    pub tip: String,
    pub icon: String,
    pub exe: String,
}

static ICONS: Lazy<Mutex<Vec<Icon>>> = Lazy::new(Default::default);
static HOST: AtomicIsize = AtomicIsize::new(0);
static EXPLORER: AtomicIsize = AtomicIsize::new(0);
static APP: OnceCell<AppHandle> = OnceCell::new();
static TX: OnceCell<Mutex<Sender<()>>> = OnceCell::new();
static LAST: Lazy<Mutex<String>> = Lazy::new(Default::default);
/// Bande de notre barre (px physiques) : taille donnée à notre « Shell_TrayWnd », que certaines applis mesurent.
pub static BAND_RECT: Lazy<Mutex<Option<RECT>>> = Lazy::new(|| Mutex::new(None));

fn hwnd(v: isize) -> HWND {
    HWND(v as *mut _)
}

/// Démarre la zone de notification (si elle ne tourne pas déjà).
pub fn start(app: &AppHandle) {
    let _ = APP.set(app.clone());
    if HOST.load(SeqCst) != 0 {
        return;
    }
    if TX.get().is_none() {
        let (tx, rx) = channel::<()>();
        let _ = TX.set(Mutex::new(tx));
        std::thread::Builder::new()
            .name("tray-emit".into())
            .spawn(move || {
                while rx.recv().is_ok() {
                    std::thread::sleep(Duration::from_millis(150));
                    while rx.try_recv().is_ok() {}
                    emit();
                }
            })
            .ok();
    }
    std::thread::Builder::new().name("tray-host".into()).spawn(host_thread).ok();
}

/// Rend la main à l'explorateur (la barre est désactivée ou WowIsland s'arrête).
pub fn stop() {
    let h = HOST.swap(0, SeqCst);
    if h != 0 {
        unsafe {
            let _ = PostMessageW(Some(hwnd(h)), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
}

/// Icônes à montrer dans la barre.
pub fn list() -> Vec<TrayIcon> {
    let me = std::process::id();
    ICONS
        .lock()
        .iter()
        .filter(|i| !i.hidden && i.pid != me && i.png.is_some() && unsafe { IsWindow(Some(hwnd(i.hwnd))) }.as_bool())
        .map(|i| TrayIcon { key: i.key.clone(), tip: i.tip.clone(), icon: i.png.clone().unwrap_or_default(), exe: i.exe.clone() })
        .collect()
}

fn dirty() {
    if let Some(tx) = TX.get() {
        let _ = tx.lock().send(());
    }
}

fn emit() {
    let l = list();
    let sig = serde_json::to_string(&l).unwrap_or_default();
    {
        let mut last = LAST.lock();
        if *last == sig {
            return;
        }
        *last = sig;
    }
    if let Some(a) = APP.get() {
        let _ = a.emit("bar-tray", &l);
    }
}

/* ====================== fenêtre « Shell_TrayWnd » ====================== */

/// Vraie barre de l'explorateur (pas la nôtre).
pub fn explorer_tray() -> Option<HWND> {
    let cur = EXPLORER.load(SeqCst);
    if cur != 0 && unsafe { IsWindow(Some(hwnd(cur))) }.as_bool() {
        return Some(hwnd(cur));
    }
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
        let mut buf = [0u16; 32];
        let n = GetClassNameW(h, &mut buf);
        if String::from_utf16_lossy(&buf[..n.max(0) as usize]) == "Shell_TrayWnd" {
            let mut pid = 0u32;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if pid != std::process::id() {
                *(l.0 as *mut isize) = h.0 as isize;
                return BOOL(0);
            }
        }
        BOOL(1)
    }
    let mut found: isize = 0;
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut found as *mut isize as isize));
    }
    EXPLORER.store(found, SeqCst);
    (found != 0).then(|| hwnd(found))
}

fn host_thread() {
    unsafe {
        let Ok(inst) = GetModuleHandleW(PCWSTR::null()) else { return };
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: inst.into(),
            lpszClassName: w!("Shell_TrayWnd"),
            ..Default::default()
        };
        RegisterClassExW(&wc); // déjà fait si on revient ici après un arrêt : sans conséquence
        let r = BAND_RECT.lock().unwrap_or(RECT { left: 0, top: GetSystemMetrics(SM_CYSCREEN) - 60, right: GetSystemMetrics(SM_CXSCREEN), bottom: GetSystemMetrics(SM_CYSCREEN) });
        let h = match CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST, w!("Shell_TrayWnd"), w!(""), WS_POPUP, r.left, r.top, r.right - r.left, r.bottom - r.top, None, None, Some(inst.into()), None) {
            Ok(h) => h,
            Err(e) => {
                log(&format!("icônes de notification : fenêtre impossible ({e})"));
                return;
            }
        };
        HOST.store(h.0 as isize, SeqCst);
        ICONS.lock().clear();
        explorer_tray();
        keep_on_top(h);
        SetTimer(Some(h), 1, 1000, None);
        // les applis redéclarent leurs icônes (elles arrivent chez nous, relayées à l'explorateur)
        let msg = RegisterWindowMessageW(w!("TaskbarCreated"));
        let _ = SendNotifyMessageW(HWND(0xffff as *mut _), msg, WPARAM(0), LPARAM(0));
        log("icônes de notification : prêtes");
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        if HOST.load(SeqCst) == h.0 as isize {
            HOST.store(0, SeqCst);
        }
        ICONS.lock().clear();
        dirty();
    }
}

/// Notre fenêtre doit rester la première « Shell_TrayWnd » trouvée (ordre Z) ; on suit aussi la taille de la barre.
unsafe fn keep_on_top(h: HWND) {
    let first = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()).map(|f| f == h).unwrap_or(false);
    let r = *BAND_RECT.lock();
    let mut cur = RECT::default();
    let _ = GetWindowRect(h, &mut cur);
    let moved = r.map(|r| r != cur).unwrap_or(false);
    if !first || moved {
        let r = r.unwrap_or(cur);
        let flags = if moved { SWP_NOACTIVATE } else { SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE };
        let _ = SetWindowPos(h, Some(HWND_TOPMOST), r.left, r.top, r.right - r.left, r.bottom - r.top, flags);
    }
}

/// Relaie un message tel quel à la barre de l'explorateur (synchrone si l'appli attend une réponse).
unsafe fn forward(msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let Some(t) = explorer_tray() else { return LRESULT(0) };
    if msg != WM_COPYDATA && !InSendMessage().as_bool() {
        let _ = PostMessageW(Some(t), msg, wp, lp);
        return LRESULT(0);
    }
    let mut res: usize = 0;
    SendMessageTimeoutW(t, msg, wp, lp, SMTO_ABORTIFHUNG, 3000, Some(&mut res));
    LRESULT(res as isize)
}

unsafe extern "system" fn wndproc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COPYDATA if lp.0 != 0 => {
            let cds = &*(lp.0 as *const COPYDATASTRUCT);
            let mut mine = false;
            if cds.dwData == 1 && !cds.lpData.is_null() && cds.cbData >= 32 {
                let b = std::slice::from_raw_parts(cds.lpData as *const u8, cds.cbData as usize);
                mine = std::panic::catch_unwind(|| on_tray(b)).unwrap_or(false);
            }
            let fwd = forward(msg, wp, lp);
            if mine { LRESULT(1) } else { fwd }
        }
        WM_TIMER => {
            keep_on_top(h);
            prune();
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(h);
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        // messages privés que des applis envoient à la barre de Windows : on les lui transmet
        m if (WM_USER..0x8000).contains(&m) => forward(m, wp, lp),
        _ => DefWindowProcW(h, msg, wp, lp),
    }
}

fn rd32(b: &[u8], o: usize) -> u32 {
    b.get(o..o + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]])).unwrap_or(0)
}

fn wstr(b: &[u8], o: usize, n: usize) -> String {
    let mut v = Vec::with_capacity(n);
    for i in 0..n {
        let Some(s) = b.get(o + i * 2..o + i * 2 + 2) else { break };
        let c = u16::from_le_bytes([s[0], s[1]]);
        if c == 0 {
            break;
        }
        v.push(c);
    }
    String::from_utf16_lossy(&v)
}

/// Les poignées (fenêtre, icône) sont transmises sur 32 bits : on les étend avec leur signe.
fn handle(v: u32) -> isize {
    v as i32 as isize
}

/// SHELLTRAYDATA : magie, message NIM_*, puis NOTIFYICONDATA (version 32 bits des poignées).
fn on_tray(b: &[u8]) -> bool {
    if rd32(b, 0) != MAGIC {
        return false;
    }
    let msg = rd32(b, 4);
    let wnd = handle(rd32(b, 12));
    let uid = rd32(b, 16);
    let flags = rd32(b, 20);
    let guid = (flags & NIF_GUID != 0)
        .then(|| b.get(944..960))
        .flatten()
        .filter(|g| g.iter().any(|&x| x != 0))
        .map(|g| g.iter().map(|x| format!("{x:02x}")).collect::<String>());
    let key = match guid {
        Some(g) => format!("g{g}"),
        None => format!("w{wnd:x}-{uid}"),
    };
    let mut list = ICONS.lock();
    let pos = list.iter().position(|i| i.key == key);
    let ok = match msg {
        NIM_DELETE => pos.map(|p| list.remove(p)).is_some(),
        NIM_SETVERSION => match pos {
            Some(p) => {
                list[p].version = rd32(b, 808);
                true
            }
            None => false,
        },
        NIM_ADD | NIM_MODIFY => {
            if pos.is_none() && msg == NIM_MODIFY && flags & NIF_ICON == 0 {
                return false; // icône inconnue et rien à montrer : l'explorateur répond
            }
            let i = match pos {
                Some(p) => &mut list[p],
                None => {
                    let mut pid = 0u32;
                    unsafe { GetWindowThreadProcessId(hwnd(wnd), Some(&mut pid)) };
                    let exe = audio::exe_path(pid).unwrap_or_default();
                    let exe = std::path::Path::new(&exe).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    list.push(Icon { key, hwnd: wnd, uid, cb: 0, version: 0, tip: String::new(), png: None, hidden: false, pid, exe });
                    list.last_mut().unwrap()
                }
            };
            if wnd != 0 {
                i.hwnd = wnd;
                i.uid = uid;
            }
            if flags & NIF_MESSAGE != 0 {
                i.cb = rd32(b, 24);
            }
            if flags & NIF_ICON != 0 {
                let hi = handle(rd32(b, 28));
                i.png = if hi == 0 { None } else { unsafe { CopyIcon(HICON(hi as *mut _)).ok().and_then(|c| audio::hicon_png(c, 64)) } };
            }
            if flags & NIF_TIP != 0 {
                i.tip = wstr(b, 32, 128);
            }
            if flags & NIF_STATE != 0 && rd32(b, 292) & NIS_HIDDEN != 0 {
                i.hidden = rd32(b, 288) & NIS_HIDDEN != 0;
            }
            msg == NIM_ADD || pos.is_some()
        }
        _ => false,
    };
    drop(list);
    if ok {
        dirty();
    }
    ok
}

/// Applis fermées sans retirer leur icône.
fn prune() {
    let mut list = ICONS.lock();
    let n = list.len();
    list.retain(|i| unsafe { IsWindow(Some(hwnd(i.hwnd))) }.as_bool());
    if list.len() != n {
        drop(list);
        dirty();
    }
}

/* ====================== clic sur une icône ====================== */

/// Transmet un clic à l'appli, comme le ferait la barre de Windows. (x, y) : centre de l'icône à l'écran.
pub fn click(key: &str, button: &str, x: i32, y: i32) {
    let Some(i) = ICONS.lock().iter().find(|i| i.key == key).cloned() else { return };
    if i.cb == 0 {
        return;
    }
    let h = hwnd(i.hwnd);
    let anchor = (((y as u32) & 0xffff) << 16 | ((x as u32) & 0xffff)) as usize;
    let send = |m: u32| unsafe {
        let (wp, lp) = if i.version >= 4 { (anchor, (((i.uid & 0xffff) << 16) | (m & 0xffff)) as isize) } else { (i.uid as usize, m as isize) };
        let _ = PostMessageW(Some(h), i.cb, WPARAM(wp), LPARAM(lp));
    };
    // l'appli doit pouvoir passer au premier plan pour ouvrir son menu (et le refermer
    // quand on clique ailleurs) : on lui cède le premier plan, comme l'Explorateur.
    crate::focus::grant_foreground(i.pid, h);
    match button {
        "right" => {
            send(WM_MOUSEMOVE);
            send(WM_RBUTTONDOWN);
            send(WM_RBUTTONUP);
            if i.version >= 3 {
                send(WM_CONTEXTMENU);
            }
        }
        "double" => {
            send(WM_LBUTTONDBLCLK);
            send(WM_LBUTTONUP);
        }
        "middle" => {
            send(WM_MBUTTONDOWN);
            send(WM_MBUTTONUP);
        }
        _ => {
            send(WM_MOUSEMOVE);
            send(WM_LBUTTONDOWN);
            send(WM_LBUTTONUP);
            if i.version >= 3 {
                send(NIN_SELECT);
            }
        }
    }
}

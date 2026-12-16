//! Fenêtres qui demandent l'attention (bouton orange de la barre Windows : message Discord reçu,
//! jeu chargé, téléchargement fini…). Les applis appellent FlashWindowEx ; l'explorateur l'apprend par
//! les « shell hooks », qu'on reçoit aussi en inscrivant une fenêtre cachée (RegisterShellHookWindow).
//! L'état s'efface quand la fenêtre passe au premier plan, comme avec la barre de Windows.

use super::*;
use std::collections::HashSet;
use std::sync::atomic::AtomicU32;
use windows::Win32::Foundation::LRESULT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;

static FLASHING: Lazy<Mutex<HashSet<isize>>> = Lazy::new(Default::default);
static SHELLHOOK_MSG: AtomicU32 = AtomicU32::new(0);

const HSHELL_WINDOWDESTROYED: usize = 2;
const HSHELL_WINDOWACTIVATED: usize = 4;
const HSHELL_RUDEAPPACTIVATED: usize = 0x8004;
const HSHELL_FLASH: usize = 0x8006;

/// Relit la liste des fenêtres (fil « bar-list »).
fn poke() {
    if let Some(tx) = TX.get() {
        let _ = tx.lock().send(0);
    }
}

pub fn is_flashing(h: isize) -> bool {
    FLASHING.lock().contains(&h)
}

/// La fenêtre passe au premier plan (aussi appelé depuis le crochet d'évènements) : plus d'alerte.
pub fn clear(h: isize) {
    if FLASHING.lock().remove(&h) {
        poke();
    }
}

unsafe extern "system" fn proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let hook = SHELLHOOK_MSG.load(SeqCst);
    if hook != 0 && msg == hook {
        let target = l.0;
        match w.0 {
            HSHELL_FLASH => {
                // une fenêtre déjà au premier plan qui clignote n'a rien à signaler
                if GetForegroundWindow().0 as isize != target && FLASHING.lock().insert(target) {
                    poke();
                }
            }
            HSHELL_WINDOWACTIVATED | HSHELL_RUDEAPPACTIVATED | HSHELL_WINDOWDESTROYED => clear(target),
            _ => {}
        }
        return LRESULT(0);
    }
    DefWindowProcW(h, msg, w, l)
}

/// À appeler sur le fil qui fait tourner une boucle de messages (celui du crochet d'évènements).
pub fn start() {
    unsafe {
        let Ok(inst) = GetModuleHandleW(None) else { return };
        let cls = w!("WowIslandShellHook");
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: cls, ..Default::default() };
        RegisterClassW(&wc);
        // fenêtre de premier niveau jamais affichée (une fenêtre « message seulement » ne reçoit pas les shell hooks)
        let Ok(h) = CreateWindowExW(WS_EX_TOOLWINDOW, cls, w!(""), WS_POPUP, 0, 0, 0, 0, None, None, Some(inst.into()), None) else {
            log("barre : fenêtre des alertes impossible");
            return;
        };
        SHELLHOOK_MSG.store(RegisterWindowMessageW(w!("SHELLHOOK")), SeqCst);
        if !RegisterShellHookWindow(h).as_bool() {
            log("barre : RegisterShellHookWindow refusé (alertes des fenêtres indisponibles)");
        }
    }
}

/// Fenêtres disparues : on oublie leur alerte.
pub fn prune() {
    FLASHING.lock().retain(|h| unsafe { IsWindow(Some(hwnd(*h))).as_bool() });
}

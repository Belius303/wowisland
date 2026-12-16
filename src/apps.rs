//! Liste des applis installées (dossier « shell:AppsFolder », le même que la liste du menu Démarrer :
//! programmes classiques et applis du Store). Sert à la recherche de la barre des tâches.

use once_cell::sync::Lazy;
use parking_lot::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, serde::Serialize)]
pub struct App {
    pub name: String,
    /// à lancer tel quel (ShellExecute) : « shell:AppsFolder\<id> »
    pub path: String,
}

static CACHE: Lazy<Mutex<Option<(Instant, Vec<App>)>>> = Lazy::new(|| Mutex::new(None));

/// Liste triée par nom ; gardée 2 minutes (l'énumération prend ~100-300 ms).
pub fn list() -> Vec<App> {
    if let Some((t, v)) = CACHE.lock().as_ref() {
        if t.elapsed() < Duration::from_secs(120) {
            return v.clone();
        }
    }
    let mut v = unsafe { enumerate() };
    v.sort_by_key(|a| a.name.to_lowercase());
    v.dedup_by(|a, b| a.path.eq_ignore_ascii_case(&b.path));
    *CACHE.lock() = Some((Instant::now(), v.clone()));
    v
}

unsafe fn enumerate() -> Vec<App> {
    use windows::core::HSTRING;
    use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::{BHID_EnumItems, IEnumShellItems, IShellItem, SHCreateItemFromParsingName, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING};
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    let mut out = vec![];
    let Ok(folder) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from("shell:AppsFolder"), None) else { return out };
    let Ok(en) = folder.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) else { return out };
    loop {
        let mut items: [Option<IShellItem>; 32] = Default::default();
        let mut got = 0u32;
        if en.Next(&mut items, Some(&mut got)).is_err() || got == 0 {
            break;
        }
        for it in items.iter().take(got as usize).flatten() {
            let get = |k| {
                it.GetDisplayName(k).ok().map(|p| {
                    let s = p.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(p.0 as _));
                    s
                })
            };
            let (Some(name), Some(id)) = (get(SIGDN_NORMALDISPLAY), get(SIGDN_PARENTRELATIVEPARSING)) else { continue };
            let low = name.to_lowercase();
            // désinstalleurs, aides et liens web n'ont rien à faire dans les résultats
            if name.trim().is_empty() || low.starts_with("uninstall") || low.starts_with("désinstaller") || id.starts_with("http") {
                continue;
            }
            out.push(App { name, path: format!("shell:AppsFolder\\{id}") });
        }
    }
    out
}

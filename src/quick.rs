//! Réglages rapides de la barre (Wi-Fi, Bluetooth, micro, thème, batterie, Ethernet, luminosité
//! des écrans) et widget Mullvad VPN (via son CLI officiel).
//! Tout est lu à la demande ; chaque commande Tauri déporte le travail bloquant hors du fil UI.

use base64::{engine::general_purpose::STANDARD as B64, Engine};
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::ffi::c_void;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, AtomicU8, Ordering::SeqCst};
use std::time::{Duration, Instant};
use windows::core::{w, GUID, HSTRING, PCWSTR};
use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState};
use windows::Win32::Foundation::{CloseHandle, HANDLE, LPARAM, RECT, WPARAM};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Exécute `f` sur un fil de travail (jamais sur le fil UI).
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    tauri::async_runtime::spawn_blocking(f).await.ok()
}

fn com() {
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
}

/* ====================== radios (Wi-Fi / Bluetooth) ====================== */

static RADIOS: Lazy<Mutex<Option<(Instant, Vec<Radio>)>>> = Lazy::new(Default::default);

/// Liste des radios, gardée une minute (l'état, lui, est lu en direct sur l'objet).
fn radios(fresh: bool) -> Vec<Radio> {
    let mut g = RADIOS.lock();
    if let Some((t, v)) = g.as_ref() {
        if !fresh && t.elapsed() < Duration::from_secs(60) {
            return v.clone();
        }
    }
    com();
    let v: Vec<Radio> = Radio::GetRadiosAsync()
        .and_then(|op| op.join())
        .map(|list| (0..list.Size().unwrap_or(0)).filter_map(|i| list.GetAt(i).ok()).collect())
        .unwrap_or_default();
    *g = Some((Instant::now(), v.clone()));
    v
}

fn radio(kind: RadioKind) -> Option<Radio> {
    radios(false).into_iter().find(|r| r.Kind().map(|k| k == kind).unwrap_or(false))
}

/// `Some(true)` allumée, `Some(false)` éteinte, `None` absente / inconnue.
fn radio_on(kind: RadioKind) -> Option<bool> {
    let s = radio(kind)?.State().ok()?;
    if s == RadioState::Unknown {
        return None;
    }
    Some(s == RadioState::On)
}

fn set_radio(kind: &str, on: bool) -> Result<(), String> {
    let k = match kind {
        "wifi" => RadioKind::WiFi,
        "bluetooth" => RadioKind::Bluetooth,
        _ => return Err(format!("Radio inconnue : {kind}")),
    };
    com();
    let access = Radio::RequestAccessAsync().and_then(|op| op.join()).map_err(|e| e.message())?;
    if access != RadioAccessStatus::Allowed {
        return Err("Accès aux radios refusé par Windows (Paramètres > Confidentialité > Radios)".into());
    }
    let r = radio(k).or_else(|| radios(true).into_iter().find(|r| r.Kind().map(|x| x == k).unwrap_or(false)));
    let Some(r) = r else { return Err("Aucune radio de ce type".into()) };
    let st = r
        .SetStateAsync(if on { RadioState::On } else { RadioState::Off })
        .and_then(|op| op.join())
        .map_err(|e| e.message())?;
    if st != RadioAccessStatus::Allowed {
        return Err("Windows a refusé de changer l'état de la radio".into());
    }
    Ok(())
}

/* ====================== Wi-Fi (WlanAPI) ====================== */

mod wlan {
    use super::*;
    use windows::Win32::NetworkManagement::WiFi::*;

    /// Poignée WlanAPI fermée automatiquement.
    pub struct Wlan(HANDLE);

    impl Drop for Wlan {
        fn drop(&mut self) {
            unsafe {
                WlanCloseHandle(self.0, None);
            }
        }
    }

    pub fn err(code: u32) -> String {
        if code == 5 {
            // Windows 11 24H2+ : la liste des réseaux exige l'accès à la localisation.
            return "location".into();
        }
        let msg = windows::core::Error::from(windows::core::HRESULT::from_win32(code)).message();
        format!("Wi-Fi : {} ({code})", msg.trim())
    }

    pub fn ssid_str(s: &DOT11_SSID) -> String {
        let n = (s.uSSIDLength as usize).min(32);
        String::from_utf8_lossy(&s.ucSSID[..n]).into_owned()
    }

    fn wstr(buf: &[u16]) -> String {
        let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..n])
    }

    impl Wlan {
        pub fn open() -> Result<Self, String> {
            let mut ver = 0u32;
            let mut h = HANDLE::default();
            let r = unsafe { WlanOpenHandle(2, None, &mut ver, &mut h) };
            if r != 0 {
                return Err(err(r));
            }
            Ok(Wlan(h))
        }

        /// Interfaces Wi-Fi : (GUID, connectée ?).
        pub fn interfaces(&self) -> Vec<(GUID, bool)> {
            let mut out = vec![];
            unsafe {
                let mut p: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
                if WlanEnumInterfaces(self.0, None, &mut p) != 0 || p.is_null() {
                    return out;
                }
                let l = &*p;
                let items = std::slice::from_raw_parts(l.InterfaceInfo.as_ptr(), l.dwNumberOfItems as usize);
                for i in items {
                    out.push((i.InterfaceGuid, i.isState == wlan_interface_state_connected));
                }
                WlanFreeMemory(p as *const c_void);
            }
            // l'interface connectée d'abord
            out.sort_by_key(|(_, c)| !*c);
            out
        }

        /// Connexion en cours sur l'interface : (SSID, qualité 0-100).
        pub fn current(&self, guid: &GUID) -> Option<(String, u32)> {
            unsafe {
                let mut size = 0u32;
                let mut p: *mut c_void = std::ptr::null_mut();
                let r = WlanQueryInterface(self.0, guid, wlan_intf_opcode_current_connection, None, &mut size, &mut p, None);
                if r != 0 || p.is_null() {
                    return None;
                }
                let a = &*(p as *const WLAN_CONNECTION_ATTRIBUTES);
                let res = (a.isState == wlan_interface_state_connected).then(|| {
                    let aa = &a.wlanAssociationAttributes;
                    (ssid_str(&aa.dot11Ssid), aa.wlanSignalQuality.min(100))
                });
                WlanFreeMemory(p);
                res
            }
        }

        /// Lance un scan et attend sa fin (au plus ~3,5 s).
        pub fn scan(&self, guid: &GUID) {
            static SCAN_SEQ: AtomicU32 = AtomicU32::new(0);
            unsafe extern "system" fn cb(data: *mut L2_NOTIFICATION_DATA, _: *mut c_void) {
                if data.is_null() {
                    return;
                }
                let d = unsafe { &*data };
                if d.NotificationSource == WLAN_NOTIFICATION_SOURCE_ACM
                    && (d.NotificationCode == wlan_notification_acm_scan_complete.0 as u32 || d.NotificationCode == wlan_notification_acm_scan_fail.0 as u32)
                {
                    SCAN_SEQ.fetch_add(1, SeqCst);
                }
            }
            unsafe {
                let registered = WlanRegisterNotification(self.0, WLAN_NOTIFICATION_SOURCE_ACM, true, Some(cb), None, None, None) == 0;
                let start = SCAN_SEQ.load(SeqCst);
                if WlanScan(self.0, guid, None, None, None) != 0 {
                    if registered {
                        WlanRegisterNotification(self.0, WLAN_NOTIFICATION_SOURCE_NONE, true, None, None, None, None);
                    }
                    return;
                }
                let t = Instant::now();
                let limit = if registered { Duration::from_millis(3500) } else { Duration::from_millis(2500) };
                while t.elapsed() < limit {
                    if registered && SCAN_SEQ.load(SeqCst) != start {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                if registered {
                    WlanRegisterNotification(self.0, WLAN_NOTIFICATION_SOURCE_NONE, true, None, None, None, None);
                }
            }
        }

        /// Réseaux visibles, bruts (un réseau peut apparaître deux fois : avec et sans profil).
        pub fn networks(&self, guid: &GUID) -> Result<Vec<Net>, String> {
            let mut out = vec![];
            unsafe {
                let mut p: *mut WLAN_AVAILABLE_NETWORK_LIST = std::ptr::null_mut();
                let r = WlanGetAvailableNetworkList(self.0, guid, 0, None, &mut p);
                if r != 0 || p.is_null() {
                    return Err(err(r));
                }
                let l = &*p;
                let items = std::slice::from_raw_parts(l.Network.as_ptr(), l.dwNumberOfItems as usize);
                for n in items {
                    if n.dot11BssType != dot11_BSS_type_infrastructure {
                        continue;
                    }
                    out.push(Net {
                        ssid: ssid_str(&n.dot11Ssid),
                        profile: wstr(&n.strProfileName),
                        signal: n.wlanSignalQuality.min(100),
                        secure: n.bSecurityEnabled.as_bool(),
                        connected: n.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED != 0,
                        known: n.dwFlags & WLAN_AVAILABLE_NETWORK_HAS_PROFILE != 0,
                    });
                }
                WlanFreeMemory(p as *const c_void);
            }
            Ok(out)
        }

        /// Noms des profils enregistrés sur l'interface.
        pub fn profiles(&self, guid: &GUID) -> Vec<String> {
            let mut out = vec![];
            unsafe {
                let mut p: *mut WLAN_PROFILE_INFO_LIST = std::ptr::null_mut();
                if WlanGetProfileList(self.0, guid, None, &mut p) != 0 || p.is_null() {
                    return out;
                }
                let l = &*p;
                for i in std::slice::from_raw_parts(l.ProfileInfo.as_ptr(), l.dwNumberOfItems as usize) {
                    out.push(wstr(&i.strProfileName));
                }
                WlanFreeMemory(p as *const c_void);
            }
            out
        }

        pub fn connect_profile(&self, guid: &GUID, profile: &str) -> Result<(), String> {
            let name = HSTRING::from(profile);
            let params = WLAN_CONNECTION_PARAMETERS {
                wlanConnectionMode: wlan_connection_mode_profile,
                strProfile: PCWSTR(name.as_ptr()),
                pDot11Ssid: std::ptr::null_mut(),
                pDesiredBssidList: std::ptr::null_mut(),
                dot11BssType: dot11_BSS_type_infrastructure,
                dwFlags: 0,
            };
            let r = unsafe { WlanConnect(self.0, guid, &params, None) };
            if r != 0 {
                return Err(err(r));
            }
            Ok(())
        }

        /// Crée (ou remplace) un profil pour un réseau ouvert.
        pub fn add_open_profile(&self, guid: &GUID, ssid: &str) -> Result<(), String> {
            let esc = ssid.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;");
            let hex: String = ssid.bytes().map(|b| format!("{b:02X}")).collect();
            let xml = format!(
                r#"<?xml version="1.0"?><WLANProfile xmlns="http://www.microsoft.com/networking/WLAN/profile/v1"><name>{esc}</name><SSIDConfig><SSID><hex>{hex}</hex><name>{esc}</name></SSID></SSIDConfig><connectionType>ESS</connectionType><connectionMode>manual</connectionMode><MSM><security><authEncryption><authentication>open</authentication><encryption>none</encryption><useOneX>false</useOneX></authEncryption></security></MSM></WLANProfile>"#
            );
            let xml = HSTRING::from(xml);
            let mut reason = 0u32;
            // profil pour tous les utilisateurs, sinon pour l'utilisateur courant
            let mut r = unsafe { WlanSetProfile(self.0, guid, 0, &xml, PCWSTR::null(), true, None, &mut reason) };
            if r != 0 {
                r = unsafe { WlanSetProfile(self.0, guid, WLAN_PROFILE_USER, &xml, PCWSTR::null(), true, None, &mut reason) };
            }
            if r != 0 {
                return Err(err(r));
            }
            Ok(())
        }

        pub fn disconnect(&self, guid: &GUID) -> Result<(), String> {
            let r = unsafe { WlanDisconnect(self.0, guid, None) };
            if r != 0 {
                return Err(err(r));
            }
            Ok(())
        }
    }

    pub struct Net {
        pub ssid: String,
        pub profile: String,
        pub signal: u32,
        pub secure: bool,
        pub connected: bool,
        pub known: bool,
    }
}

/// Réseaux dédoublonnés par SSID (le plus fort gardé, drapeaux cumulés), connecté d'abord puis par signal.
fn merge_networks(raw: Vec<wlan::Net>) -> Vec<wlan::Net> {
    let mut by: Vec<wlan::Net> = vec![];
    for n in raw {
        if n.ssid.is_empty() {
            continue;
        }
        if let Some(e) = by.iter_mut().find(|e| e.ssid == n.ssid) {
            e.signal = e.signal.max(n.signal);
            e.connected |= n.connected;
            e.known |= n.known;
            e.secure |= n.secure;
            if e.profile.is_empty() {
                e.profile = n.profile;
            }
        } else {
            by.push(n);
        }
    }
    by.sort_by(|a, b| b.connected.cmp(&a.connected).then(b.signal.cmp(&a.signal)));
    by
}

fn wifi_list(scan: bool) -> Result<Vec<Value>, String> {
    let w = wlan::Wlan::open()?;
    let Some((guid, _)) = w.interfaces().into_iter().next() else { return Ok(vec![]) };
    if scan {
        w.scan(&guid);
    }
    let list = merge_networks(w.networks(&guid)?);
    Ok(list
        .into_iter()
        .map(|n| json!({ "ssid": n.ssid, "signal": n.signal, "secure": n.secure, "connected": n.connected, "known": n.known }))
        .collect())
}

fn wifi_connect(ssid: &str) -> Result<String, String> {
    let w = wlan::Wlan::open()?;
    let Some((guid, _)) = w.interfaces().into_iter().next() else { return Err("Aucune carte Wi-Fi".into()) };
    let nets = merge_networks(w.networks(&guid).unwrap_or_default());
    let net = nets.into_iter().find(|n| n.ssid == ssid);
    // profil connu : celui de la liste, sinon un profil du même nom
    let profile = match &net {
        Some(n) if n.known && !n.profile.is_empty() => Some(n.profile.clone()),
        _ => w.profiles(&guid).into_iter().find(|p| p == ssid),
    };
    if let Some(p) = profile {
        w.connect_profile(&guid, &p)?;
        return Ok("ok".into());
    }
    match net {
        Some(n) if !n.secure => {
            w.add_open_profile(&guid, ssid)?;
            w.connect_profile(&guid, ssid)?;
            Ok("ok".into())
        }
        Some(_) => Ok("password".into()),
        None => Err("Réseau introuvable".into()),
    }
}

fn wifi_disconnect() -> Result<(), String> {
    let w = wlan::Wlan::open()?;
    for (guid, connected) in w.interfaces() {
        if connected {
            w.disconnect(&guid)?;
        }
    }
    Ok(())
}

fn wifi_state() -> Value {
    let on = radio_on(RadioKind::WiFi);
    let cur = wlan::Wlan::open().ok().and_then(|w| {
        let (guid, _) = w.interfaces().into_iter().next()?;
        w.current(&guid)
    });
    let on = on.or(cur.as_ref().map(|_| true));
    json!({
        "on": on,
        "ssid": cur.as_ref().map(|c| c.0.clone()),
        "signal": cur.as_ref().map(|c| c.1),
    })
}

/* ====================== micro ====================== */

mod mic {
    use super::*;
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::*;
    use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL};

    /// Micros par défaut (console d'abord, puis communications s'il est différent), avec leur nom.
    fn endpoints() -> Vec<(IAudioEndpointVolume, String)> {
        com();
        let mut out = vec![];
        let mut ids: Vec<String> = vec![];
        unsafe {
            let Ok(e) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return out };
            for role in [eConsole, eCommunications] {
                let Ok(dev) = e.GetDefaultAudioEndpoint(eCapture, role) else { continue };
                let id = dev
                    .GetId()
                    .map(|p| {
                        let s = p.to_string().unwrap_or_default();
                        CoTaskMemFree(Some(p.0 as _));
                        s
                    })
                    .unwrap_or_default();
                if ids.contains(&id) {
                    continue;
                }
                if let Ok(ev) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                    let name = dev
                        .OpenPropertyStore(windows::Win32::System::Com::STGM_READ)
                        .and_then(|s| s.GetValue(&windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName))
                        .map(|v| v.to_string())
                        .unwrap_or_default();
                    ids.push(id);
                    out.push((ev, name));
                }
            }
        }
        out
    }

    pub fn state() -> Value {
        let Some((ev, name)) = endpoints().into_iter().next() else { return Value::Null };
        unsafe {
            json!({
                "name": name,
                "muted": ev.GetMute().map(|b| b.as_bool()).unwrap_or(false),
                "volume": ev.GetMasterVolumeLevelScalar().unwrap_or(0.0),
            })
        }
    }

    pub fn set(muted: Option<bool>, volume: Option<f32>) -> Result<(), String> {
        let eps = endpoints();
        if eps.is_empty() {
            return Err("Aucun micro".into());
        }
        unsafe {
            // le volume sur le micro par défaut, la sourdine sur tous (console + communications)
            if let Some(v) = volume {
                eps[0].0.SetMasterVolumeLevelScalar(v.clamp(0.0, 1.0), &GUID::zeroed()).map_err(|e| e.message())?;
            }
            if let Some(m) = muted {
                for (i, (ev, _)) in eps.iter().enumerate() {
                    let r = ev.SetMute(m, &GUID::zeroed());
                    if i == 0 {
                        r.map_err(|e| e.message())?;
                    }
                }
            }
        }
        Ok(())
    }
}

/* ====================== thème, batterie, Ethernet ====================== */

const PERSONALIZE: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");

fn dark() -> bool {
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
    let mut v = 1u32;
    let mut len = 4u32;
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, PERSONALIZE, w!("AppsUseLightTheme"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as _), Some(&mut len)) };
    r.is_ok() && v == 0
}

fn set_dark(on: bool) -> Result<(), String> {
    use windows::Win32::System::Registry::{RegSetKeyValueW, HKEY_CURRENT_USER, REG_DWORD};
    use windows::Win32::UI::WindowsAndMessaging::{SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE};
    let v: u32 = if on { 0 } else { 1 };
    for name in [w!("AppsUseLightTheme"), w!("SystemUsesLightTheme")] {
        let r = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, PERSONALIZE, name, REG_DWORD.0, Some(&v as *const u32 as _), 4) };
        if r.is_err() {
            return Err(format!("Registre : {}", windows::core::Error::from(r.to_hresult()).message()));
        }
    }
    unsafe {
        let s = w!("ImmersiveColorSet");
        SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(s.as_ptr() as isize), SMTO_ABORTIFHUNG, 200, None);
    }
    Ok(())
}

fn battery() -> Value {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut s = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut s) }.is_err() || s.BatteryFlag == 128 || s.BatteryFlag == 255 || s.BatteryLifePercent > 100 {
        return Value::Null;
    }
    json!({ "pct": s.BatteryLifePercent, "charging": s.ACLineStatus == 1 || s.BatteryFlag & 8 != 0 })
}

/// Une carte Ethernet physique est branchée et active (on ignore les cartes virtuelles / filtres).
fn ethernet() -> bool {
    use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
    use windows::Win32::NetworkManagement::Ndis::{IfOperStatusUp, MediaConnectStateConnected};
    unsafe {
        let mut t: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        if GetIfTable2(&mut t).is_err() || t.is_null() {
            return false;
        }
        let tb = &*t;
        let rows = std::slice::from_raw_parts(tb.Table.as_ptr(), tb.NumEntries as usize);
        let up = rows.iter().any(|r| {
            let f = r.InterfaceAndOperStatusFlags._bitfield;
            // bit 0 : HardwareInterface, bit 1 : FilterInterface, bit 2 : ConnectorPresent
            r.Type == 6 && r.OperStatus == IfOperStatusUp && r.MediaConnectState == MediaConnectStateConnected && f & 1 != 0 && f & 2 == 0 && f & 4 != 0
        });
        FreeMibTable(t as *const c_void);
        up
    }
}

fn state() -> Value {
    json!({
        "wifi": wifi_state(),
        "bt": { "on": radio_on(RadioKind::Bluetooth) },
        "mic": mic::state(),
        "dark": dark(),
        "battery": battery(),
        "eth": ethernet(),
    })
}

/* ====================== luminosité (DDC/CI, repli WMI) ====================== */

mod bright {
    use super::*;
    use windows::core::BOOL;
    use windows::Win32::Devices::Display::*;
    use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW};

    #[derive(Clone)]
    struct Bri {
        min: u32,
        max: u32,
        value: u32,
        ok: bool,
        at: Instant,
    }

    /// Dernières valeurs lues / écrites, par id.
    static CACHE: Lazy<Mutex<HashMap<String, Bri>>> = Lazy::new(Default::default);
    /// Un seul accès DDC/CI à la fois (le bus I²C n'aime pas les accès concurrents).
    static DDC: Lazy<Mutex<()>> = Lazy::new(Default::default);
    /// Écritures en attente (seule la dernière valeur par écran compte) + worker actif ?
    static PENDING: Lazy<Mutex<(HashMap<String, u32>, bool)>> = Lazy::new(Default::default);
    /// 0 = pas encore testé, 1 = WMI disponible, 2 = indisponible
    static WMI: AtomicU8 = AtomicU8::new(0);

    const FRESH: Duration = Duration::from_secs(5);
    const FAIL_RETRY: Duration = Duration::from_secs(60);
    /// WMI passe par PowerShell (~1 s) : on relit moins souvent (nos écritures tiennent le cache à jour).
    const WMI_FRESH: Duration = Duration::from_secs(30);

    struct Phys {
        id: String,
        name: String,
        h: HANDLE,
        /// écran intégré d'un portable (pas de DDC/CI : luminosité via WMI)
        internal: bool,
    }

    /// Écrans physiques ; les poignées sont libérées à la destruction.
    struct PhysList {
        arrays: Vec<Vec<PHYSICAL_MONITOR>>,
        list: Vec<Phys>,
    }

    impl Drop for PhysList {
        fn drop(&mut self) {
            for a in &self.arrays {
                unsafe {
                    let _ = DestroyPhysicalMonitors(a);
                }
            }
        }
    }

    fn wstr(buf: &[u16]) -> String {
        let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..n]).trim().to_string()
    }

    /// Nom GDI (\\.\DISPLAY1) → (nom commercial de l'écran, écran intégré ?).
    fn friendly_names() -> HashMap<String, (String, bool)> {
        let mut map = HashMap::new();
        unsafe {
            let (mut np, mut nm) = (0u32, 0u32);
            if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut np, &mut nm).is_err() {
                return map;
            }
            let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize];
            let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize];
            if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut np, paths.as_mut_ptr(), &mut nm, modes.as_mut_ptr(), None).is_err() {
                return map;
            }
            for p in paths.iter().take(np as usize) {
                let mut src = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
                src.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
                src.header.size = std::mem::size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
                src.header.adapterId = p.sourceInfo.adapterId;
                src.header.id = p.sourceInfo.id;
                if DisplayConfigGetDeviceInfo(&mut src.header) != 0 {
                    continue;
                }
                let mut tgt = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
                tgt.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
                tgt.header.size = std::mem::size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
                tgt.header.adapterId = p.targetInfo.adapterId;
                tgt.header.id = p.targetInfo.id;
                if DisplayConfigGetDeviceInfo(&mut tgt.header) != 0 {
                    continue;
                }
                let internal = tgt.outputTechnology == DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL;
                map.insert(wstr(&src.viewGdiDeviceName), (wstr(&tgt.monitorFriendlyDeviceName), internal));
            }
        }
        map
    }

    unsafe extern "system" fn enum_cb(h: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
        let v = unsafe { &mut *(data.0 as *mut Vec<HMONITOR>) };
        v.push(h);
        BOOL(1)
    }

    fn physical() -> PhysList {
        let names = friendly_names();
        let mut out = PhysList { arrays: vec![], list: vec![] };
        let mut mons: Vec<HMONITOR> = vec![];
        unsafe {
            let _ = EnumDisplayMonitors(None, None, Some(enum_cb), LPARAM(&mut mons as *mut _ as isize));
            for (mi, hm) in mons.into_iter().enumerate() {
                let mut info = MONITORINFOEXW::default();
                info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
                let dev = if GetMonitorInfoW(hm, &mut info as *mut MONITORINFOEXW as *mut MONITORINFO).as_bool() {
                    wstr(&info.szDevice)
                } else {
                    format!("mon{mi}")
                };
                let mut n = 0u32;
                if GetNumberOfPhysicalMonitorsFromHMONITOR(hm, &mut n).is_err() || n == 0 {
                    continue;
                }
                let mut arr = vec![PHYSICAL_MONITOR::default(); n as usize];
                if GetPhysicalMonitorsFromHMONITOR(hm, &mut arr).is_err() {
                    continue;
                }
                let internal = names.get(&dev).map(|(_, i)| *i).unwrap_or(false);
                for (j, pm) in arr.iter().enumerate() {
                    let base = names
                        .get(&dev)
                        .map(|(n, _)| n.clone())
                        .filter(|n| !n.is_empty())
                        .unwrap_or_else(|| { let d = pm.szPhysicalMonitorDescription; wstr(&d) });
                    let name = if n > 1 { format!("{base} ({})", j + 1) } else { base };
                    out.list.push(Phys { id: format!("ddc:{dev}:{j}"), name, h: pm.hPhysicalMonitor, internal });
                }
                out.arrays.push(arr);
            }
        }
        out
    }

    /// Lecture DDC/CI : (min, max, valeur 0-100). Code VCP 0x10 d'abord (rapide), sinon l'API haut niveau.
    fn read(h: HANDLE) -> Option<(u32, u32, u32)> {
        unsafe {
            let (mut cur, mut max) = (0u32, 0u32);
            if GetVCPFeatureAndVCPFeatureReply(h, 0x10, None, &mut cur, Some(&mut max)) != 0 && max > 0 {
                return Some((0, max, (cur.min(max) * 100 + max / 2) / max));
            }
            let mut min = 0u32;
            if GetMonitorBrightness(h, &mut min, &mut cur, &mut max) != 0 && max > min {
                let c = cur.clamp(min, max) - min;
                return Some((min, max, (c * 100 + (max - min) / 2) / (max - min)));
            }
        }
        None
    }

    fn write(h: HANDLE, min: u32, max: u32, value: u32) -> bool {
        let raw = min + (value.min(100) * (max - min) + 50) / 100;
        unsafe { SetVCPFeature(h, 0x10, raw) != 0 || SetMonitorBrightness(h, raw) != 0 }
    }

    /// Écrans DDC/CI : (entrée JSON, écran intégré ?).
    fn ddc_list(pending: &HashMap<String, u32>) -> Vec<(Value, bool)> {
        let mut out = vec![];
        let _ddc = DDC.lock();
        let mons = physical();
        for m in &mons.list {
            let cached = CACHE.lock().get(&m.id).cloned();
            let reuse = cached.as_ref().filter(|c| (c.ok && c.at.elapsed() < FRESH) || (!c.ok && c.at.elapsed() < FAIL_RETRY));
            let b = match reuse {
                Some(c) => c.clone(),
                None => {
                    let b = match read(m.h) {
                        Some((min, max, value)) => Bri { min, max, value, ok: true, at: Instant::now() },
                        // lecture ratée : on garde une ancienne valeur valable si on en a une
                        None => match cached.filter(|c| c.ok) {
                            Some(c) => Bri { at: Instant::now().checked_sub(FRESH).unwrap_or(c.at), ..c },
                            None => Bri { min: 0, max: 100, value: 50, ok: false, at: Instant::now() },
                        },
                    };
                    CACHE.lock().insert(m.id.clone(), b.clone());
                    b
                }
            };
            let value = pending.get(&m.id).copied().unwrap_or(b.value);
            out.push((json!({ "id": m.id, "name": m.name, "value": value, "ok": b.ok }), m.internal));
        }
        out
    }

    pub fn list() -> Vec<Value> {
        let pending = PENDING.lock().0.clone();
        let ddc = ddc_list(&pending);
        let failed_internal = ddc.iter().any(|(v, i)| *i && v["ok"] != true);
        let any_ok = ddc.iter().any(|(v, _)| v["ok"] == true);
        // portable : l'écran intégré ne parle pas DDC/CI → WMI (il remplace l'entrée DDC en échec)
        if (failed_internal || !any_ok) && WMI.load(SeqCst) != 2 {
            let w = wmi_list(&pending);
            if !w.is_empty() {
                let mut out: Vec<Value> = ddc.into_iter().filter(|(v, i)| !(*i && v["ok"] != true)).map(|(v, _)| v).collect();
                out.extend(w);
                return out;
            }
        }
        ddc.into_iter().map(|(v, _)| v).collect()
    }

    #[cfg(test)]
    pub fn debug_ddc() -> Vec<(Value, bool)> {
        ddc_list(&HashMap::new())
    }

    pub fn set(id: String, value: u32) -> Result<(), String> {
        if !(id.starts_with("ddc:") || id.starts_with("wmi:")) {
            return Err("Écran inconnu".into());
        }
        let mut p = PENDING.lock();
        p.0.insert(id, value.min(100));
        if !p.1 {
            p.1 = true;
            if std::thread::Builder::new().name("brightness".into()).spawn(worker).is_err() {
                p.1 = false;
                return Err("Impossible de lancer l'écriture".into());
            }
        }
        Ok(())
    }

    /// Écrit les valeurs en attente, la plus récente par écran, jusqu'à ce qu'il n'y en ait plus.
    fn worker() {
        loop {
            let job = {
                let mut p = PENDING.lock();
                let Some(k) = p.0.keys().next().cloned() else {
                    p.1 = false;
                    return;
                };
                let v = p.0.remove(&k).unwrap_or(50);
                (k, v)
            };
            if let Err(e) = write_one(&job.0, job.1) {
                crate::log(&format!("luminosité {} : {e}", job.0));
            }
        }
    }

    fn write_one(id: &str, value: u32) -> Result<(), String> {
        if let Some(inst) = id.strip_prefix("wmi:") {
            wmi_set(inst, value)?;
        } else {
            let _ddc = DDC.lock();
            let mons = physical();
            let m = mons.list.iter().find(|m| m.id == id).ok_or("écran introuvable")?;
            let (min, max) = match CACHE.lock().get(id).filter(|c| c.ok) {
                Some(c) => (c.min, c.max),
                None => read(m.h).map(|(a, b, _)| (a, b)).ok_or("DDC/CI indisponible")?,
            };
            if !write(m.h, min, max, value) {
                return Err("écriture DDC/CI refusée".into());
            }
            CACHE.lock().insert(id.to_string(), Bri { min, max, value, ok: true, at: Instant::now() });
            return Ok(());
        }
        CACHE.lock().insert(id.to_string(), Bri { min: 0, max: 100, value, ok: true, at: Instant::now() });
        Ok(())
    }

    /* ---- repli WMI (écran intégré des portables), via PowerShell ---- */

    fn powershell(script: &str, timeout: Duration) -> Result<String, String> {
        let utf16: Vec<u8> = script.encode_utf16().flat_map(|c| c.to_le_bytes()).collect();
        let args = ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-EncodedCommand", &B64.encode(utf16)];
        run(Path::new("powershell.exe"), &args, timeout)
    }

    fn wmi_list(pending: &HashMap<String, u32>) -> Vec<Value> {
        let fresh: Vec<(String, Bri)> = CACHE
            .lock()
            .iter()
            .filter(|(k, c)| k.starts_with("wmi:") && c.ok && c.at.elapsed() < WMI_FRESH)
            .map(|(k, c)| (k.clone(), c.clone()))
            .collect();
        let entries: Vec<(String, u32)> = if !fresh.is_empty() {
            fresh.into_iter().map(|(k, c)| (k, c.value)).collect()
        } else {
            let script = "Get-CimInstance -Namespace root/wmi -ClassName WmiMonitorBrightness -ErrorAction Stop | ForEach-Object { $_.InstanceName + '|' + $_.CurrentBrightness }";
            let out = powershell(script, Duration::from_secs(8)).unwrap_or_default();
            let v: Vec<(String, u32)> = out
                .lines()
                .filter_map(|l| {
                    let (inst, val) = l.trim().rsplit_once('|')?;
                    Some((format!("wmi:{inst}"), val.trim().parse::<u32>().ok()?.min(100)))
                })
                .collect();
            WMI.store(if v.is_empty() { 2 } else { 1 }, SeqCst);
            let mut c = CACHE.lock();
            for (k, val) in &v {
                c.insert(k.clone(), Bri { min: 0, max: 100, value: *val, ok: true, at: Instant::now() });
            }
            v
        };
        let internal = friendly_names().into_values().find(|(_, i)| *i).map(|(n, _)| n).filter(|n| !n.is_empty());
        entries
            .into_iter()
            .map(|(id, val)| {
                let value = pending.get(&id).copied().unwrap_or(val);
                json!({ "id": id, "name": internal.clone().unwrap_or_else(|| "Écran intégré".into()), "value": value, "ok": true })
            })
            .collect()
    }

    fn wmi_set(inst: &str, value: u32) -> Result<(), String> {
        let inst = inst.replace('\'', "''");
        let script = format!(
            "$m = Get-CimInstance -Namespace root/wmi -ClassName WmiMonitorBrightnessMethods -ErrorAction Stop | Where-Object {{ $_.InstanceName -eq '{inst}' }}; \
             Invoke-CimMethod -InputObject $m -MethodName WmiSetBrightness -Arguments @{{ Timeout = [uint32]1; Brightness = [byte]{} }} -ErrorAction Stop | Out-Null",
            value.min(100)
        );
        powershell(&script, Duration::from_secs(8)).map(|_| ())
    }
}

/* ====================== processus externes ====================== */

/// Lance un programme sans fenêtre et récupère sa sortie standard (tué au-delà de `timeout`).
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

/* ====================== Mullvad VPN ====================== */

mod mullvad {
    use super::*;

    static RELAYS: Lazy<Mutex<Option<(Instant, Vec<Value>)>>> = Lazy::new(Default::default);
    static LOCATION: Lazy<Mutex<Option<(Instant, Value)>>> = Lazy::new(Default::default);

    /// mullvad.exe : dossier d'installation standard, sinon le PATH.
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
        std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join("mullvad.exe")).find(|p| p.is_file())
    }

    fn cli(args: &[&str], timeout: Duration) -> Result<String, String> {
        let exe = exe().ok_or("Mullvad VPN n'est pas installé")?;
        run(&exe, args, timeout)
    }

    /// Contrainte de lieu de `mullvad relay get` : « country se », « city got, se »,
    /// « city got, se, hostname se-got-wg-001 », « any »…
    pub fn parse_location(text: &str) -> Value {
        let line = text.lines().map(str::trim).find(|l| l.to_lowercase().starts_with("location:"));
        let Some(line) = line else { return json!({ "country": null, "city": null }) };
        let val = line[line.find(':').map(|i| i + 1).unwrap_or(0)..].trim().to_lowercase();
        if val.starts_with("custom list") || val == "any" {
            return json!({ "country": null, "city": null });
        }
        // nom d'hôte « se-got-wg-001 » → pays + ville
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
        let v = cli(&["relay", "get"], Duration::from_secs(5)).map(|o| parse_location(&o)).unwrap_or(json!({ "country": null, "city": null }));
        *LOCATION.lock() = Some((Instant::now(), v.clone()));
        v
    }

    /// Repli pour un CLI sans `-j` : « Connected to se-got-wg-001 in Gothenburg, Sweden » / « Disconnected ».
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
        let ip = regex::Regex::new(r"IPv4:\s*([0-9.]+)").ok().and_then(|re| re.captures(text)).map(|c| c[1].to_string());
        if country.is_none() {
            // « Visible location: Morocco, Casablanca. IPv4: … »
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
        if exe().is_none() {
            return json!({ "installed": false, "state": "unknown", "country": null, "city": null, "relay": null, "ip": null,
                           "location": { "country": null, "city": null } });
        }
        let (state, info) = match cli(&["status", "-j"], Duration::from_secs(5)).ok().and_then(|o| serde_json::from_str::<Value>(o.trim()).ok()) {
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
        // l'appli graphique (pour sa vraie icône) : « Mullvad VPN.exe », à côté du dossier resources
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
        cli(&[if on { "connect" } else { "disconnect" }], Duration::from_secs(10)).map(|_| ())
    }

    /// `mullvad relay list` : « Pays (cc) », puis « \tVille (ccc) @ … », puis « \t\tserveur … ».
    pub fn parse_relays(text: &str) -> Vec<Value> {
        let code = |s: &str, n: usize| -> Option<(String, String)> {
            let s = s.split(" @ ").next()?.trim_end();
            let open = s.rfind('(')?;
            let c = s[open + 1..].strip_suffix(')')?.trim();
            (c.len() == n && c.chars().all(|x| x.is_ascii_alphanumeric())).then(|| (s[..open].trim().to_string(), c.to_lowercase()))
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
}

/* ====================== commandes Tauri ====================== */

/// Dernier état lu (chaque barre, une par écran, sonde toutes les 4 s) : partagé 1,5 s, effacé à chaque
/// changement fait depuis la barre.
static QS_CACHE: Lazy<Mutex<Option<(Instant, Value)>>> = Lazy::new(Default::default);
static MV_CACHE: Lazy<Mutex<Option<(Instant, Value)>>> = Lazy::new(Default::default);

fn cached_ttl(c: &Mutex<Option<(Instant, Value)>>, ttl_ms: u64) -> Option<Value> {
    c.lock().as_ref().filter(|(t, _)| t.elapsed() < Duration::from_millis(ttl_ms)).map(|(_, v)| v.clone())
}
fn cached(c: &Mutex<Option<(Instant, Value)>>) -> Option<Value> {
    cached_ttl(c, 3500)
}
fn qs_dirty() {
    *QS_CACHE.lock() = None;
}
fn mv_dirty() {
    *MV_CACHE.lock() = None;
}

#[tauri::command]
pub async fn quick_state() -> Value {
    if let Some(v) = cached(&QS_CACHE) {
        return v;
    }
    let v = blocking(state).await.unwrap_or(Value::Null);
    if !v.is_null() {
        *QS_CACHE.lock() = Some((Instant::now(), v.clone()));
    }
    v
}

#[tauri::command]
pub async fn quick_wifi_list(scan: bool) -> Result<Vec<Value>, String> {
    blocking(move || wifi_list(scan)).await.unwrap_or_else(|| Err("interrompu".into()))
}

#[tauri::command]
pub async fn quick_wifi_connect(ssid: String) -> Result<String, String> {
    qs_dirty();
    blocking(move || wifi_connect(&ssid)).await.unwrap_or_else(|| Err("interrompu".into()))
}

#[tauri::command]
pub async fn quick_wifi_disconnect() -> Result<(), String> {
    qs_dirty();
    blocking(wifi_disconnect).await.unwrap_or_else(|| Err("interrompu".into()))
}

#[tauri::command]
pub async fn quick_radio(kind: String, on: bool) -> Result<(), String> {
    qs_dirty();
    blocking(move || set_radio(&kind, on)).await.unwrap_or_else(|| Err("interrompu".into()))
}

#[tauri::command]
pub async fn quick_mic(muted: Option<bool>, volume: Option<f32>) -> Result<(), String> {
    qs_dirty();
    blocking(move || mic::set(muted, volume)).await.unwrap_or_else(|| Err("interrompu".into()))
}

#[tauri::command]
pub async fn quick_dark(on: bool) -> Result<(), String> {
    qs_dirty();
    blocking(move || set_dark(on)).await.unwrap_or_else(|| Err("interrompu".into()))
}

#[tauri::command]
pub async fn quick_brightness() -> Vec<Value> {
    blocking(bright::list).await.unwrap_or_default()
}

#[tauri::command]
pub async fn quick_brightness_set(id: String, value: u32) -> Result<(), String> {
    // ne bloque pas : la valeur est mise en file, un fil dédié l'écrit
    bright::set(id, value)
}

#[tauri::command]
pub async fn mullvad_status() -> Value {
    if let Some(v) = cached_ttl(&MV_CACHE, 8000) {
        return v;
    }
    let v = blocking(mullvad::status).await.unwrap_or(Value::Null);
    if !v.is_null() {
        *MV_CACHE.lock() = Some((Instant::now(), v.clone()));
    }
    v
}

#[tauri::command]
pub async fn mullvad_connect() -> Result<(), String> {
    mv_dirty();
    blocking(|| mullvad::connect(true)).await.unwrap_or_else(|| Err("interrompu".into()))
}

#[tauri::command]
pub async fn mullvad_disconnect() -> Result<(), String> {
    mv_dirty();
    blocking(|| mullvad::connect(false)).await.unwrap_or_else(|| Err("interrompu".into()))
}

#[tauri::command]
pub async fn mullvad_relays() -> Result<Vec<Value>, String> {
    blocking(mullvad::relays).await.unwrap_or_else(|| Err("interrompu".into()))
}

#[tauri::command]
pub async fn mullvad_set_location(country: String, city: Option<String>) -> Result<(), String> {
    mv_dirty();
    blocking(move || mullvad::set_location(&country, city.as_deref())).await.unwrap_or_else(|| Err("interrompu".into()))
}

/* ====================== tests (lecture seule) ====================== */

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mullvad_formats() {
        let loc = mullvad::parse_location("Generic constraints\n    Location:               country jp\n    Provider(s):            any\n");
        assert_eq!(loc["country"], "jp");
        assert!(loc["city"].is_null());
        let loc = mullvad::parse_location("    Location:               city got, se\n");
        assert_eq!((loc["country"].as_str(), loc["city"].as_str()), (Some("se"), Some("got")));
        let loc = mullvad::parse_location("    Location:               city got, se, hostname se-got-wg-001\n");
        assert_eq!((loc["country"].as_str(), loc["city"].as_str()), (Some("se"), Some("got")));
        let r = mullvad::parse_relays(
            "Albania (al)\n\tTirana (tia) @ 41.32795°N, 19.81902°W\n\t\tal-tia-wg-001 (45.142.26.2) - hosted by iRegister (rented)\n\n\
             Australia (au)\n\tAdelaide (adl) @ -34.9°N, 138.5°W\n\t\tau-adl-wg-301 (1.2.3.4) - hosted by x (rented)\n\tBrisbane (bne) @ 1°N, 2°W\n",
        );
        assert_eq!(r.len(), 2);
        assert_eq!(r[1]["cities"][1]["code"], "bne");
        assert_eq!(r[1]["name"], "Australia");
    }

    #[test]
    #[ignore = "lit le matériel de la machine"]
    fn print_state() {
        let t = Instant::now();
        println!("state = {} ({:?})", state(), t.elapsed());
        let t = Instant::now();
        println!("state (2e appel) = {} ({:?})", state(), t.elapsed());
        println!("wifi = {:?}", wifi_list(false));
        let t = Instant::now();
        println!("brightness = {:?} ({:?})", bright::list(), t.elapsed());
        println!("ddc brut = {:?}", bright::debug_ddc());
        let t = Instant::now();
        println!("brightness (cache) = {:?} ({:?})", bright::list(), t.elapsed());
    }

    #[test]
    #[ignore = "lit l'état de Mullvad"]
    fn print_mullvad() {
        println!("status = {}", mullvad::status());
        let r = mullvad::relays();
        println!("relays = {} pays, ex. {:?}", r.as_ref().map(|v| v.len()).unwrap_or(0), r.as_ref().ok().and_then(|v| v.first().cloned()));
    }
}

//! Batterie de l'iPhone / téléphone :
//! 1. En USB / Wi-Fi via le service « Apple Mobile Device » (usbmuxd, port 27015) — batterie exacte + état de charge.
//! 2. En Bluetooth LE (n'importe quel iPhone ou smartphone connecté en BLE) — lit `DEVPKEY_Bluetooth_Battery` en Win32 direct
//!    même quand usbmuxd ne voit pas le téléphone (très fréquent avec Appareils Apple sur Windows 11).
//! 3. Si un câble Apple (VID 05AC) est branché mais non appairé / service arrêté, l'île affiche quand même un diagnostic clair.

use crate::log;
use idevice::lockdown::LockdownClient;
use idevice::provider::IdeviceProvider;
use idevice::usbmuxd::{Connection, UsbmuxdAddr, UsbmuxdConnection};
use idevice::IdeviceService;
use serde::Serialize;
use std::time::{Duration, Instant};

pub const SERVICE: &str = "Apple Mobile Device Service";

#[derive(Serialize, Clone, PartialEq, Default, Debug)]
pub struct PhoneState {
    pub connected: bool,
    pub name: String,
    pub battery: Option<u8>,
    pub charging: bool,
    pub full: bool,
    /// "usb" | "bluetooth" | "bluetooth+usb" | ""
    #[serde(default)]
    pub via: String,
    /// message si l'iPhone est branché mais illisible (service arrêté, pas de confiance…)
    pub error: Option<String>,
    /// "service" quand le service Apple est arrêté (l'UI propose de réparer)
    pub error_kind: Option<String>,
}

#[derive(Serialize, Clone, Default, Debug)]
pub struct Diag {
    /// "running" | "stopped" | "missing"
    pub service: String,
    pub usb_present: bool,
    pub apple_devices_installed: bool,
    pub phone_link_installed: bool,
    /// le processus de Lien avec le téléphone tourne (sinon aucune notif de l'iPhone n'arrive)
    pub phone_link_running: bool,
    /// Lien avec le téléphone a déjà affiché au moins une notification sur ce PC
    pub phone_link_ever_notified: bool,
    pub bluetooth_connected: bool,
    pub bluetooth_name: String,
    pub bluetooth_battery: Option<u8>,
    pub last: PhoneState,
}

static LAST: once_cell::sync::Lazy<parking_lot::Mutex<PhoneState>> = once_cell::sync::Lazy::new(Default::default);

/// Dernier état connu (pour une fenêtre qui s'ouvre après coup, ex. la barre des tâches).
pub fn last() -> PhoneState {
    LAST.lock().clone()
}

/// Résolution pure et testable de l'état téléphone selon les sources disponibles.
pub fn resolve_phone_state(
    usb_res: Option<Result<PhoneState, String>>,
    ble: Option<(String, Option<u8>)>,
    usb_present: bool,
    service_st: &str,
    store_app: bool,
) -> PhoneState {
    // Tier 1 : usbmuxd / Lockdown réussi -> données les plus précises (batterie + charge réelle).
    if let Some(Ok(mut s)) = usb_res {
        if s.via.is_empty() {
            s.via = "usb".into();
        }
        return s;
    }
    // Tier 2 : téléphone connecté en Bluetooth LE (avec ou sans câble USB branché).
    if let Some((name, battery)) = ble {
        let via = if usb_present { "bluetooth+usb" } else { "bluetooth" };
        let charging = usb_present;
        let full = charging && battery == Some(100);
        return PhoneState {
            connected: true,
            name,
            battery,
            charging,
            full,
            via: via.into(),
            error: None,
            error_kind: None,
        };
    }
    // Tier 3 : usbmuxd a trouvé le téléphone mais Lockdown a échoué (verrouillé / pas de confiance).
    if let Some(Err(e)) = usb_res {
        return PhoneState {
            connected: true,
            name: "iPhone".into(),
            charging: true,
            via: "usb".into(),
            error: Some(e),
            error_kind: None,
            ..Default::default()
        };
    }
    // Tier 4 : câble Apple physiquement détecté en USB mais non vu par usbmuxd ni BLE.
    if usb_present {
        let msg = match service_st {
            "missing" => "Installe « Appareils Apple » (Microsoft Store) pour lire la batterie",
            "running" => "Déverrouille l'iPhone (« Faire confiance ») ou ouvre « Appareils Apple »",
            _ if store_app => "Ouvre « Appareils Apple » une fois pour lancer la connexion USB",
            _ => "Service Apple Mobile Device arrêté — ouvre les réglages pour le réparer",
        };
        return PhoneState {
            connected: true,
            name: "iPhone".into(),
            charging: true,
            via: "usb".into(),
            error: Some(msg.into()),
            error_kind: Some("service".into()),
            ..Default::default()
        };
    }
    PhoneState::default()
}

/// Effectue une détection immédiate (usbmuxd + Bluetooth LE + USB VID_05AC).
pub async fn probe_once() -> PhoneState {
    let ble = bluetooth_phone();
    let usb_present = apple_usb_present();
    let mut service_st = String::new();
    let store_app = if usb_present { package_installed(APPLE_DEVICES) } else { false };
    let usb_res = match usb_device().await {
        Ok(Some(dev)) => Some(query(&dev).await),
        Ok(None) => {
            if usb_present {
                service_st = service_state();
            }
            None
        }
        Err(_) => {
            if usb_present {
                service_st = service_state();
            }
            None
        }
    };
    resolve_phone_state(usb_res, ble, usb_present, &service_st, store_app)
}

pub fn start() {
    crate::rt().spawn(async move {
        let mut last = PhoneState::default();
        let mut last_query = Instant::now() - Duration::from_secs(600);
        let mut last_usb_cache: Option<Result<PhoneState, String>> = None;
        let mut current_udid: Option<String> = None;
        let mut last_launch: Option<Instant> = None;
        loop {
            let ble = bluetooth_phone();
            let usb_present = apple_usb_present();
            let mut service_st = String::new();
            let store_app = if usb_present { package_installed(APPLE_DEVICES) } else { false };

            let usb_res = match usb_device().await {
                Ok(Some(dev)) => {
                    let fresh = current_udid.as_deref() != Some(dev.udid.as_str());
                    let retry_err = last_usb_cache.as_ref().is_some_and(|r| r.is_err()) && last_query.elapsed() > Duration::from_secs(5);
                    if fresh || last_query.elapsed() > Duration::from_secs(15) || retry_err {
                        current_udid = Some(dev.udid.clone());
                        last_query = Instant::now();
                        let res = query(&dev).await;
                        if let Err(e) = &res {
                            log(&format!("iphone: {e}"));
                        }
                        last_usb_cache = Some(res);
                    }
                    last_usb_cache.clone()
                }
                Ok(None) => {
                    current_udid = None;
                    last_usb_cache = None;
                    if usb_present {
                        service_st = service_state();
                    }
                    None
                }
                // usbmuxd injoignable : si un iPhone est physiquement branché, on relance le lanceur Apple au plus 1x/min.
                Err(_) => {
                    current_udid = None;
                    last_usb_cache = None;
                    if usb_present {
                        service_st = service_state();
                        if store_app && service_st != "running" && last_launch.map(|t: Instant| t.elapsed() > Duration::from_secs(60)).unwrap_or(true) {
                            last_launch = Some(Instant::now());
                            match start_apple_launcher() {
                                Ok(()) => log("iphone: lanceur Appareils Apple démarré"),
                                Err(e) => log(&format!("iphone: lanceur Appareils Apple: {e}")),
                            }
                        }
                    }
                    None
                }
            };

            let state = resolve_phone_state(usb_res, ble, usb_present, &service_st, store_app);
            if state != last {
                crate::emit(crate::WowEvent::Iphone(state.clone()));
                *LAST.lock() = state.clone();
                last = state;
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    });
}

async fn usb_device() -> Result<Option<idevice::usbmuxd::UsbmuxdDevice>, String> {
    let mut mux = UsbmuxdConnection::default().await.map_err(|e| e.to_string())?;
    let devices = mux.get_devices().await.map_err(|e| e.to_string())?;
    if let Some(d) = devices.iter().find(|d| d.connection_type == Connection::Usb) {
        return Ok(Some(d.clone()));
    }
    Ok(devices.into_iter().next())
}

async fn query(dev: &idevice::usbmuxd::UsbmuxdDevice) -> Result<PhoneState, String> {
    let provider = dev.to_provider(UsbmuxdAddr::default(), "dynamic-island");
    let mut lockdown = LockdownClient::connect(&provider).await.map_err(|e| e.to_string())?;
    let name = lockdown
        .get_value(Some("DeviceName"), None)
        .await
        .ok()
        .and_then(|v| v.as_string().map(String::from))
        .unwrap_or_else(|| "iPhone".into());
    let pairing = provider
        .get_pairing_file()
        .await
        .map_err(|_| "Déverrouille l'iPhone et appuie sur « Faire confiance »".to_string())?;
    lockdown
        .start_session(&pairing)
        .await
        .map_err(|e| format!("Déverrouille l'iPhone (session refusée : {e})"))?;
    let v = lockdown.get_value(None, Some("com.apple.mobile.battery")).await.map_err(|e| e.to_string())?;
    let d = v.as_dictionary().ok_or("réponse batterie invalide")?;
    let battery = d.get("BatteryCurrentCapacity").and_then(|x| x.as_unsigned_integer()).map(|x| x.min(100) as u8);
    let charging = d.get("BatteryIsCharging").and_then(|x| x.as_boolean()).unwrap_or(false);
    let full = d.get("FullyCharged").and_then(|x| x.as_boolean()).unwrap_or(false);
    Ok(PhoneState {
        connected: true,
        name,
        battery,
        charging: charging || full,
        full,
        via: if dev.connection_type == Connection::Usb { "usb" } else { "wifi" }.into(),
        error: None,
        error_kind: None,
    })
}

fn is_phone_name(name: &str) -> bool {
    let lo = name.to_lowercase();
    if lo.contains("transport avrcp") || lo.contains("hands-free") || lo.contains("a2dp") || lo.contains("headset") || lo.contains("casque") {
        return false;
    }
    ["iphone", "ipad", "galaxy", "pixel", "oneplus", "xiaomi", "redmi", "oppo", "huawei", "phone"]
        .iter()
        .any(|k| lo.contains(k))
}

fn scan_bt_enumerator(enumerator: windows::core::PCWSTR) -> Vec<(String, Option<u8>)> {
    use windows::core::GUID;
    use windows::Win32::Devices::DeviceAndDriverInstallation::*;
    use windows::Win32::Devices::Properties::*;
    use windows::Win32::Foundation::DEVPROPKEY;

    // DEVPKEY_Device_FriendlyName = {a45c254e-df1c-4efd-8020-67d146a850e0}, pid 14
    const PKEY_FRIENDLY: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), pid: 14 };
    // DEVPKEY_Device_IsConnected = {83DA6326-97A6-4088-9453-A1923F573B29}, pid 15
    const PKEY_CONNECTED: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x83da6326_97a6_4088_9453_a1923f573b29), pid: 15 };
    // DEVPKEY_Bluetooth_Battery = {104EA319-6EE2-4701-BD47-8DDBF425BBE5}, pid 2
    const PKEY_BATTERY: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5), pid: 2 };

    let mut out = vec![];
    unsafe {
        let Ok(set) = SetupDiGetClassDevsW(None, enumerator, None, DIGCF_PRESENT | DIGCF_ALLCLASSES) else { return out };
        let mut i = 0;
        loop {
            let mut data = SP_DEVINFO_DATA { cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
            if SetupDiEnumDeviceInfo(set, i, &mut data).is_err() {
                break;
            }
            i += 1;

            let mut ptype = DEVPROPTYPE::default();
            let mut name_buf = [0u8; 512];
            let mut needed = 0u32;
            if SetupDiGetDevicePropertyW(set, &data, &PKEY_FRIENDLY, &mut ptype, Some(&mut name_buf), Some(&mut needed), 0).is_err() {
                continue;
            }
            let u16_len = (needed as usize / 2).min(name_buf.len() / 2);
            let words: Vec<u16> = name_buf[..u16_len * 2].chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
            let end = words.iter().position(|&c| c == 0).unwrap_or(words.len());
            let name = String::from_utf16_lossy(&words[..end]).trim().to_string();
            if name.is_empty() || !is_phone_name(&name) {
                continue;
            }

            let mut conn_buf = [0u8; 4];
            let mut conn_len = 0u32;
            let connected = SetupDiGetDevicePropertyW(set, &data, &PKEY_CONNECTED, &mut ptype, Some(&mut conn_buf), Some(&mut conn_len), 0).is_ok()
                && conn_len >= 1
                && conn_buf[0] != 0;
            if !connected {
                continue;
            }

            let mut bat_buf = [0u8; 4];
            let mut bat_len = 0u32;
            let battery = (SetupDiGetDevicePropertyW(set, &data, &PKEY_BATTERY, &mut ptype, Some(&mut bat_buf), Some(&mut bat_len), 0).is_ok() && bat_len >= 1)
                .then(|| bat_buf[0].min(100));

            out.push((name, battery));
        }
        let _ = SetupDiDestroyDeviceInfoList(set);
    }
    out
}

/// Détecte un iPhone ou smartphone connecté en Bluetooth LE (ou Bluetooth classique), avec son % de batterie si exposé par Windows.
pub fn bluetooth_phone() -> Option<(String, Option<u8>)> {
    use windows::core::w;
    let mut found = scan_bt_enumerator(w!("BTHLE"));
    found.extend(scan_bt_enumerator(w!("BTHENUM")));
    found.sort_by_key(|(name, bat)| {
        let is_iphone = name.to_lowercase().contains("iphone");
        (!is_iphone, bat.is_none())
    });
    found.into_iter().next()
}

/// Un appareil Apple (VID 05AC) est-il branché en USB ?
pub fn apple_usb_present() -> bool {
    use windows::core::w;
    use windows::Win32::Devices::DeviceAndDriverInstallation::*;
    unsafe {
        let Ok(set) = SetupDiGetClassDevsW(None, w!("USB"), None, DIGCF_PRESENT | DIGCF_ALLCLASSES) else { return false };
        let mut found = false;
        let mut i = 0;
        loop {
            let mut data = SP_DEVINFO_DATA { cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
            if SetupDiEnumDeviceInfo(set, i, &mut data).is_err() {
                break;
            }
            let mut buf = [0u16; 512];
            if SetupDiGetDeviceInstanceIdW(set, &data, Some(&mut buf), None).is_ok() {
                let id = String::from_utf16_lossy(&buf).to_uppercase();
                if id.contains("VID_05AC") {
                    found = true;
                    break;
                }
            }
            i += 1;
        }
        let _ = SetupDiDestroyDeviceInfoList(set);
        found
    }
}

/// Le démon usbmuxd d'Apple répond-il ? (service iTunes ou processus d'« Appareils Apple »)
fn usbmuxd_reachable() -> bool {
    std::net::TcpStream::connect_timeout(&([127, 0, 0, 1], 27015).into(), Duration::from_millis(300)).is_ok()
}

/// "running" | "stopped" | "missing"
pub fn service_state() -> String {
    use windows::core::HSTRING;
    use windows::Win32::System::Services::*;
    // La version Microsoft Store d'« Appareils Apple » n'installe pas de service Windows :
    // son processus AppleMobileDeviceProcess écoute directement sur le port 27015.
    if usbmuxd_reachable() {
        return "running".into();
    }
    if package_installed(APPLE_DEVICES) {
        return "stopped".into();
    }
    unsafe {
        let Ok(scm) = OpenSCManagerW(None, None, SC_MANAGER_CONNECT) else { return "missing".into() };
        let r = match OpenServiceW(scm, &HSTRING::from(SERVICE), SERVICE_QUERY_STATUS) {
            Ok(svc) => {
                let mut st = SERVICE_STATUS::default();
                let s = if QueryServiceStatus(svc, &mut st).is_ok() && st.dwCurrentState == SERVICE_RUNNING { "running" } else { "stopped" };
                let _ = CloseServiceHandle(svc);
                s
            }
            Err(_) => "missing",
        };
        let _ = CloseServiceHandle(scm);
        r.into()
    }
}

const PHONE_LINK: &str = "Microsoft.YourPhone_8wekyb3d8bbwe";

/// Un processus de ce nom tourne-t-il ?
fn process_running(exe: &str) -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return false };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut found = false;
        let mut ok = Process32FirstW(snap, &mut e).is_ok();
        while ok {
            let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            if String::from_utf16_lossy(&e.szExeFile[..len]).eq_ignore_ascii_case(exe) {
                found = true;
                break;
            }
            ok = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
        found
    }
}

/// Une notif de l'iPhone est passée par l'île depuis son lancement.
static PHONE_NOTIF_SEEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn phone_notif_seen() {
    PHONE_NOTIF_SEEN.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Mobile connecté a-t-il déjà relayé une notification de l'iPhone ?
/// Windows garde une clé par expéditeur qui a déjà notifié : pour Mobile connecté, une par appli de l'iPhone
/// (« Microsoft.YourPhone_…!YourPhoneNotifications_net.whatsapp.WhatsApp »…), pas une seule « !App ».
fn phone_link_ever_notified() -> bool {
    use windows::core::{HSTRING, PWSTR};
    use windows::Win32::System::Registry::*;
    if PHONE_NOTIF_SEEN.load(std::sync::atomic::Ordering::Relaxed) {
        return true;
    }
    let path = HSTRING::from(r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings");
    let prefix = format!("{PHONE_LINK}!").to_lowercase();
    let mut key = HKEY::default();
    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, &path, None, KEY_READ, &mut key).is_err() {
            return false;
        }
        let mut found = false;
        let mut buf = [0u16; 512];
        for i in 0.. {
            let mut len = buf.len() as u32;
            if RegEnumKeyExW(key, i, Some(PWSTR(buf.as_mut_ptr())), &mut len, None, None, None, None).is_err() {
                break;
            }
            let name = String::from_utf16_lossy(&buf[..len as usize]).to_lowercase();
            if let Some(rest) = name.strip_prefix(&prefix) {
                if rest == "app" || rest.starts_with("yourphonenotifications") {
                    found = true;
                    break;
                }
            }
        }
        let _ = RegCloseKey(key);
        found
    }
}

/// Ouvre Lien avec le téléphone (il reste ensuite en arrière-plan pour relayer les notifs).
pub fn open_phone_link() -> Result<(), String> {
    crate::shell_open(&format!(r"shell:AppsFolder\{PHONE_LINK}!App"))
}

const APPLE_DEVICES: &str = "AppleInc.AppleDevices_nzyj5cx40ttqa";

/// Démarre le lanceur en arrière-plan d'« Appareils Apple » (sa tâche de démarrage), sans ouvrir l'appli.
fn start_apple_launcher() -> Result<(), String> {
    use windows::core::HSTRING;
    use windows::Management::Deployment::PackageManager;
    let dir = PackageManager::new()
        .and_then(|pm| pm.FindPackagesByUserSecurityIdPackageFamilyName(&HSTRING::new(), &HSTRING::from(APPLE_DEVICES)))
        .and_then(|it| it.First())
        .and_then(|i| i.Current())
        .and_then(|p| p.InstalledPath())
        .map_err(|e| e.to_string())?
        .to_string();
    let exe = std::path::Path::new(&dir).join("AppleMobileDeviceLauncher.exe");
    if !exe.exists() {
        return Err(format!("{} introuvable", exe.display()));
    }
    std::process::Command::new(&exe).spawn().map(|_| ()).map_err(|e| e.to_string())
}

fn package_installed(family: &str) -> bool {
    use windows::core::HSTRING;
    use windows::Management::Deployment::PackageManager;
    PackageManager::new()
        .and_then(|pm| pm.FindPackagesByUserSecurityIdPackageFamilyName(&HSTRING::new(), &HSTRING::from(family)))
        .map(|it| it.First().map(|i| i.HasCurrent().unwrap_or(false)).unwrap_or(false))
        .unwrap_or(false)
}

pub fn diag() -> Diag {
    let ble = bluetooth_phone();
    let usb_present = apple_usb_present();
    let service = service_state();
    let apple_devices_installed = package_installed(APPLE_DEVICES);
    let mut last_state = LAST.lock().clone();
    if !last_state.connected {
        last_state = resolve_phone_state(None, ble.clone(), usb_present, &service, apple_devices_installed);
    }
    Diag {
        service,
        usb_present,
        apple_devices_installed,
        phone_link_installed: package_installed(PHONE_LINK),
        phone_link_running: process_running("PhoneExperienceHost.exe"),
        phone_link_ever_notified: phone_link_ever_notified(),
        bluetooth_connected: ble.is_some(),
        bluetooth_name: ble.as_ref().map(|b| b.0.clone()).unwrap_or_default(),
        bluetooth_battery: ble.and_then(|b| b.1),
        last: last_state,
    }
}

/// Passe le service en démarrage automatique et le démarre (invite UAC, validée par l'utilisateur).
pub fn repair_service() -> Result<(), String> {
    use windows::core::HSTRING;
    // Version Microsoft Store : pas de service Windows, on (re)lance son processus, puis l'appli si besoin.
    if package_installed(APPLE_DEVICES) {
        let r = start_apple_launcher();
        std::thread::sleep(Duration::from_secs(3));
        if !usbmuxd_reachable() {
            return crate::shell_open(&format!("shell:AppsFolder\\{APPLE_DEVICES}!App")).or(r);
        }
        return Ok(());
    }
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
    let args = format!(
        "-NoProfile -WindowStyle Hidden -Command \"Set-Service -Name '{SERVICE}' -StartupType Automatic; Start-Service -Name '{SERVICE}'\""
    );
    let r = unsafe { ShellExecuteW(None, &HSTRING::from("runas"), &HSTRING::from("powershell.exe"), &HSTRING::from(args), None, SW_HIDE) };
    if r.0 as isize > 32 { Ok(()) } else { Err("Autorisation refusée".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_all_five_tiers() {
        // Tier 1: USB Lockdown wins over BLE
        let usb_ok = PhoneState { connected: true, name: "iPhone USB".into(), battery: Some(82), charging: true, via: "usb".into(), ..Default::default() };
        let s = resolve_phone_state(Some(Ok(usb_ok.clone())), Some(("iPhone BLE".into(), Some(99))), true, "running", true);
        assert_eq!(s, usb_ok);

        // Tier 2: usbmuxd empty (None) + BLE connected + USB cable present -> exact real PC scenario!
        let s = resolve_phone_state(None, Some(("iPhone de Mohamed".into(), Some(99))), true, "running", true);
        assert!(s.connected);
        assert_eq!(s.name, "iPhone de Mohamed");
        assert_eq!(s.battery, Some(99));
        assert!(s.charging);
        assert_eq!(s.via, "bluetooth+usb");
        assert!(s.error.is_none());

        // Tier 2b: BLE only (unplugged)
        let s = resolve_phone_state(None, Some(("iPhone de Mohamed".into(), Some(64))), false, "running", true);
        assert!(s.connected);
        assert!(!s.charging);
        assert_eq!(s.via, "bluetooth");

        // Tier 3: USB Lockdown error when no BLE
        let s = resolve_phone_state(Some(Err("Faire confiance".into())), None, true, "running", true);
        assert!(s.connected);
        assert_eq!(s.error.as_deref(), Some("Faire confiance"));
        assert_eq!(s.via, "usb");

        // Tier 4: USB present, usbmuxd empty, no BLE -> clear diagnostic message
        let s = resolve_phone_state(None, None, true, "running", true);
        assert!(s.connected);
        assert_eq!(s.error_kind.as_deref(), Some("service"));
        assert!(s.error.unwrap().contains("Faire confiance"));

        // Tier 5: Nothing connected
        let s = resolve_phone_state(None, None, false, "running", true);
        assert!(!s.connected);
    }

    #[test]
    fn filters_audio_profiles_from_phone_names() {
        assert!(is_phone_name("iPhone de Mohamed"));
        assert!(is_phone_name("Galaxy S24"));
        assert!(!is_phone_name("Transport Avrcp iPhone"));
        assert!(!is_phone_name("iPhone Hands-Free HF"));
        assert!(!is_phone_name("iPhone A2DP SNK"));
    }

    #[test]
    fn live_probe_and_diag() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let ble = bluetooth_phone();
            let state = probe_once().await;
            let d = diag();
            println!("BLE={ble:?} STATE={state:?} DIAG={d:?}");
        });
    }
}

//! WowIsland backend crate: all original WowIsland services, zero Tauri/WebView2 dependencies.
//! Background threads push structured [`WowEvent`]s through a sink registered once via [`init`].

pub mod alerts;
pub mod audio;
pub mod claude;
pub mod config;
pub mod discord;
pub mod downloads;
pub mod games;
pub mod gemini;
pub mod gmail;
pub mod grab;
pub mod iphone;
pub mod localsend;
pub mod lol;
pub mod lyrics;
pub mod mullvad;
pub mod ocr;
pub mod otp;
pub mod phone_apps;
pub mod player;
pub mod screenshot;
pub mod spotify;
pub mod temp;
pub mod winnotif;

use once_cell::sync::OnceCell;
use serde_json::Value;
use std::sync::Arc;

/// Events pushed from WowIsland background workers to the native shell UI thread.
#[derive(Clone)]
pub enum WowEvent {
    Secret(alerts::SecretEvent),
    GmailStatus(gmail::GmailStatus),
    Mail(gmail::MailEvent),
    Downloads(Vec<downloads::Download>),
    DownloadDone(downloads::Done),
    GrabSetup(Value),
    Grab(Vec<grab::Job>),
    GrabDone(grab::Job),
    Discord(discord::Voice),
    Claude(Value),
    Game(games::GameState),
    Lol(Option<lol::Coach>),
    Iphone(iphone::PhoneState),
    MusicNow(String),
    MediaPoke,
    Screenshot(screenshot::ShotEvent),
    ShotInfo(screenshot::ShotInfo),
    Log(String),
}

pub type Sink = Arc<dyn Fn(WowEvent) + Send + Sync>;
pub type ClipIgnoreHook = Arc<dyn Fn(&str) + Send + Sync>;

static SINK: OnceCell<Sink> = OnceCell::new();
static IGNORE_CLIP: OnceCell<ClipIgnoreHook> = OnceCell::new();
static RT: OnceCell<tokio::runtime::Runtime> = OnceCell::new();

/// Register the shell event sink (call once at startup before starting workers).
pub fn init(sink: Sink) {
    let _ = SINK.set(sink);
}

/// Register a callback so copied OTP codes are skipped by the shell clipboard stash.
pub fn set_clipboard_ignore(hook: ClipIgnoreHook) {
    let _ = IGNORE_CLIP.set(hook);
}

pub fn emit(ev: WowEvent) {
    if let Some(s) = SINK.get() {
        s(ev);
    }
}

/// Shared lightweight Tokio runtime for async backends (`iphone`/usbmuxd).
pub fn rt() -> &'static tokio::runtime::Runtime {
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("wow-rt")
            .enable_all()
            .build()
            .expect("tokio runtime")
    })
}

/// `%USERPROFILE%\.dynamicisland` (shared with `smooth_platform::util::data_dir`).
pub fn dir() -> std::path::PathBuf {
    config::dir()
}

pub fn shell_open(target: &str) -> Result<(), String> {
    use windows::core::HSTRING;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let r = unsafe { ShellExecuteW(None, &HSTRING::from("open"), &HSTRING::from(target), None, None, SW_SHOWNORMAL) };
    if r.0 as isize > 32 {
        Ok(())
    } else {
        Err(format!("Impossible d'ouvrir {target}"))
    }
}

/// Shared HTTPS client using Windows native TLS.
pub fn http() -> ureq::Agent {
    let mut b = ureq::AgentBuilder::new()
        .user_agent(concat!("WowIsland/", env!("CARGO_PKG_VERSION")))
        .timeout_connect(std::time::Duration::from_secs(6));
    if let Ok(tls) = native_tls::TlsConnector::new() {
        b = b.tls_connector(Arc::new(tls));
    }
    b.build()
}

/// Append a timestamped line to `%USERPROFILE%\.dynamicisland\log.txt` (rotated at 512 KiB).
pub fn log(msg: &str) {
    use std::io::Write;
    let path = config::dir().join("log.txt");
    if std::fs::metadata(&path).map(|m| m.len() > 512 * 1024).unwrap_or(false) {
        let _ = std::fs::remove_file(&path);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "{} {msg}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"));
    }
}

/// Play the embedded notification chime without any external file.
pub fn play_chime() {
    use windows::core::PCWSTR;
    use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
    static WAV: &[u8] = include_bytes!("../../../assets/notif.wav");
    unsafe {
        let _ = PlaySoundW(PCWSTR(WAV.as_ptr() as *const u16), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
    }
}

/// Decode a `data:<mime>;base64,...` URI into raw bytes.
pub fn decode_data_uri(uri: &str) -> Option<Vec<u8>> {
    use base64::{engine::general_purpose::STANDARD as B64, Engine};
    let rest = uri.strip_prefix("data:")?;
    let (_, b64) = rest.split_once(";base64,")?;
    B64.decode(b64.trim()).ok()
}

/// Hook module so `alerts.rs` can tell the shell clipboard watcher to ignore copied OTP codes.
pub mod clipboard {
    pub fn ignore_text(text: &str) {
        if let Some(h) = super::IGNORE_CLIP.get() {
            h(text);
        }
    }
}

/// Small process-listing helper used by `grab.rs` to detect running players (e.g. `spotifast.exe`).
pub mod privacy {
    use std::collections::HashSet;
    pub fn running_exes() -> HashSet<String> {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
        };
        let mut out = HashSet::new();
        unsafe {
            let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
            let mut pe = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            if Process32FirstW(snap, &mut pe).is_ok() {
                loop {
                    let len = pe.szExeFile.iter().position(|&c| c == 0).unwrap_or(pe.szExeFile.len());
                    out.insert(String::from_utf16_lossy(&pe.szExeFile[..len]).to_lowercase());
                    if Process32NextW(snap, &mut pe).is_err() {
                        break;
                    }
                }
            }
            let _ = CloseHandle(snap);
        }
        out
    }
}

/// Small helpers replacing the old Tauri `media.rs` calls used by `player.rs`, `grab.rs`, `downloads.rs`.
pub mod media {
    use base64::{engine::general_purpose::STANDARD as B64, Engine};

    pub fn poke() {
        super::emit(super::WowEvent::MediaPoke);
    }

    pub fn shrink(buf: &[u8], max: u32) -> Option<String> {
        let img = image::load_from_memory(buf).ok()?;
        let img = if img.width() > max || img.height() > max { img.thumbnail(max, max) } else { img };
        let mut out = std::io::Cursor::new(Vec::new());
        if img.color().has_alpha() {
            img.write_to(&mut out, image::ImageFormat::Png).ok()?;
            Some(format!("data:image/png;base64,{}", B64.encode(out.into_inner())))
        } else {
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 88)
                .encode_image(&img.to_rgb8())
                .ok()?;
            Some(format!("data:image/jpeg;base64,{}", B64.encode(out.into_inner())))
        }
    }
}

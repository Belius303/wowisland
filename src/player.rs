//! « Ma musique » : lecteur des musiques de l'île, natif (Rust + moteur de lecture de Windows).
//!
//! - Bibliothèque = Musique\Spotify (Île) + Téléchargements\Île (fichiers audio), dédoublonnée par nom.
//! - File d'attente, aléatoire, répétition et suivant/précédent pilotés de façon 100 % déterministe
//!   en Rust (sans s'appuyer sur MediaPlaybackList::MoveNext qui peut rater ou désynchroniser les titres).
//! - Extraction des pochettes via Windows + repli natif ID3v2 (MP3), FLAC et MP4/M4A.

use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use tauri::{AppHandle, Emitter};
use windows::core::{IInspectable, Interface, Ref, HSTRING};
use windows::Foundation::{TimeSpan, TypedEventHandler, Uri};
use windows::Media::Core::MediaSource;
use windows::Media::Playback::{
    MediaCommandEnablingRule, MediaPlaybackCommandManager, MediaPlaybackItem, MediaPlaybackSession, MediaPlaybackState, MediaPlayer, MediaPlayerAudioCategory,
};
use windows::Media::{MediaPlaybackAutoRepeatMode, MediaPlaybackType, SystemMediaTransportControlsTimelineProperties};
use windows::Storage::FileProperties::{StorageItemThumbnail, ThumbnailMode, ThumbnailOptions, ThumbnailType};
use windows::Storage::StorageFile;
use windows::Storage::Streams::{DataReader, DataWriter, IInputStream, InMemoryRandomAccessStream, RandomAccessStreamReference};

#[derive(Serialize, Clone)]
pub struct Track {
    /// chemin complet du fichier (sert d'identifiant)
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    /// secondes
    pub duration: f64,
    /// date d'ajout (ms)
    pub added: i64,
}

#[derive(Serialize, Deserialize, Clone, Default)]
struct Tags {
    mtime: i64,
    size: u64,
    title: String,
    artist: String,
    album: String,
    duration: f64,
}

#[derive(Default)]
struct QueueState {
    tracks: Vec<Track>,
    order: Vec<usize>,
    pos: usize,
    shuffle: bool,
    /// 0 non, 1 ce morceau, 2 toute la liste
    repeat: u8,
    gen: u64,
}

impl QueueState {
    fn current(&self) -> Option<&Track> {
        self.order.get(self.pos).and_then(|&i| self.tracks.get(i))
    }

    fn current_track_index(&self) -> Option<usize> {
        self.order.get(self.pos).copied()
    }

    fn rebuild_order(&mut self, keep_idx: Option<usize>) {
        let n = self.tracks.len();
        if n == 0 {
            self.order.clear();
            self.pos = 0;
            return;
        }
        if !self.shuffle {
            self.order = (0..n).collect();
            self.pos = keep_idx.unwrap_or(0).min(n - 1);
            return;
        }
        let mut ord: Vec<usize> = (0..n).collect();
        let mut seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15)
            ^ SHUFFLE_SALT.fetch_add(1, Ordering::Relaxed).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        if seed == 0 {
            seed = 0xD1B5_4A32_D192_ED03;
        }
        for i in (1..n).rev() {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let j = (seed as usize) % (i + 1);
            ord.swap(i, j);
        }
        if let Some(k) = keep_idx.filter(|&k| k < n) {
            if let Some(where_k) = ord.iter().position(|&x| x == k) {
                ord.swap(0, where_k);
            }
            self.pos = 0;
        } else {
            self.pos = 0;
        }
        self.order = ord;
    }
}

static SHUFFLE_SALT: AtomicU64 = AtomicU64::new(1);
static TAGS: Lazy<Mutex<Option<HashMap<String, Tags>>>> = Lazy::new(|| Mutex::new(None));
static COVERS: Lazy<Mutex<HashMap<String, Option<String>>>> = Lazy::new(Default::default);
static COVERS_200: Lazy<Mutex<HashMap<String, Option<String>>>> = Lazy::new(Default::default);
static PLAYER: Lazy<Mutex<Option<MediaPlayer>>> = Lazy::new(|| Mutex::new(None));
static NOW: Lazy<Mutex<Option<String>>> = Lazy::new(|| Mutex::new(None));
static QUEUE: Lazy<Mutex<QueueState>> = Lazy::new(|| Mutex::new(QueueState::default()));
static APP: Lazy<Mutex<Option<AppHandle>>> = Lazy::new(|| Mutex::new(None));

pub fn init(app: AppHandle) {
    *APP.lock() = Some(app);
}

/* ---------- volume du lecteur (indépendant du volume Windows), mémorisé entre deux lancements ---------- */
static VOLUME: Lazy<Mutex<u8>> = Lazy::new(|| {
    let v = std::fs::read_to_string(crate::config::dir().join("music-volume"))
        .ok()
        .and_then(|s| s.trim().parse::<u8>().ok())
        .unwrap_or(100);
    Mutex::new(v.min(100))
});

pub fn volume() -> u8 {
    *VOLUME.lock()
}

pub fn set_volume(v: u8) {
    let v = v.min(100);
    *VOLUME.lock() = v;
    if let Some(p) = PLAYER.lock().as_ref() {
        let _ = p.SetVolume(v as f64 / 100.0);
    }
    let _ = std::fs::write(crate::config::dir().join("music-volume"), v.to_string());
}

fn cache_path() -> PathBuf {
    crate::config::dir().join("music-cache.json")
}

fn folders() -> Vec<PathBuf> {
    // les MP3 ajoutés avec le bouton « Ma musique » du téléchargeur, puis ceux envoyés vers Spotify
    vec![crate::grab::music_dir(), crate::grab::spotify_dir()]
}

fn stat(p: &Path) -> Option<(i64, u64)> {
    let m = std::fs::metadata(p).ok()?;
    let t = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as i64;
    Some((t, m.len()))
}

fn file(path: &str) -> windows::core::Result<StorageFile> {
    StorageFile::GetFileFromPathAsync(&HSTRING::from(path))?.join()
}

fn read_tags(path: &str, mtime: i64, size: u64) -> Tags {
    let r = (|| -> windows::core::Result<Tags> {
        let m = file(path)?.Properties()?.GetMusicPropertiesAsync()?.join()?;
        Ok(Tags {
            mtime,
            size,
            title: m.Title()?.to_string().trim().to_string(),
            artist: m.Artist()?.to_string().trim().to_string(),
            album: m.Album()?.to_string().trim().to_string(),
            duration: m.Duration()?.Duration as f64 / 1e7,
        })
    })();
    r.unwrap_or(Tags { mtime, size, ..Default::default() })
}

/// « Artiste - Titre [idYouTube].mp3 » → (titre, artiste)
fn from_name(p: &Path) -> (String, String) {
    let mut s = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    if let Some(i) = s.rfind(" [") {
        if s.ends_with(']') && s.len() - i <= 16 {
            s.truncate(i);
        }
    }
    let s = s.replace('｜', "|").replace("||", "|").trim().to_string();
    match s.split_once(" - ").or_else(|| s.split_once("- ")) {
        Some((a, t)) if !a.trim().is_empty() && !t.trim().is_empty() && a.len() < 60 => (t.trim().to_string(), a.trim().to_string()),
        _ => (s, String::new()),
    }
}

/// La bibliothèque, la plus récente d'abord. Rapide : seuls les nouveaux fichiers sont lus.
pub fn library() -> Vec<Track> {
    let mut guard = TAGS.lock();
    let tags = guard.get_or_insert_with(|| std::fs::read_to_string(cache_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default());
    let mut seen = HashSet::new();
    let mut out = vec![];
    let mut dirty = false;
    for dir in folders() {
        for p in crate::grab::audio_files(&dir) {
            let name = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
            if !seen.insert(name) {
                continue;
            }
            let Some((mtime, size)) = stat(&p) else { continue };
            let id = p.to_string_lossy().to_string();
            let t = match tags.get(&id) {
                Some(t) if t.mtime == mtime && t.size == size => t.clone(),
                _ => {
                    dirty = true;
                    let t = read_tags(&id, mtime, size);
                    tags.insert(id.clone(), t.clone());
                    t
                }
            };
            let (nt, na) = from_name(&p);
            out.push(Track {
                title: if t.title.is_empty() { nt } else { t.title },
                artist: if t.artist.is_empty() { na } else { t.artist },
                album: t.album,
                duration: t.duration,
                added: mtime,
                id,
            });
        }
    }
    let before = tags.len();
    tags.retain(|k, _| out.iter().any(|t| &t.id == k));
    if dirty || tags.len() != before {
        if let Ok(s) = serde_json::to_string(&*tags) {
            let _ = std::fs::write(cache_path(), s);
        }
    }
    out.sort_by(|a, b| b.added.cmp(&a.added));
    out
}

pub fn now() -> Option<String> {
    NOW.lock().clone()
}

fn thumbnail(path: &str, size: u32) -> Option<StorageItemThumbnail> {
    let t = file(path).ok()?.GetThumbnailAsync(ThumbnailMode::MusicView, size, ThumbnailOptions::UseCurrentScale).ok()?.join().ok()?;
    // pas de pochette dans le fichier : Windows renvoie une icône générique, on n'en veut pas
    (t.Type().ok()? == ThumbnailType::Image).then_some(t)
}

/// Extraction directe de la pochette embarquée (ID3v2 APIC / FLAC PICTURE / MP4 covr) si Windows Shell n'a pas encore indexé la vignette.
fn extract_embedded_art(path: &str) -> Option<Vec<u8>> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut buf = Vec::new();
    f.by_ref().take(4 * 1024 * 1024).read_to_end(&mut buf).ok()?;
    if buf.len() < 16 {
        return None;
    }
    // 1. ID3v2 (MP3, WAV, AAC)
    if &buf[0..3] == b"ID3" && buf.len() >= 10 {
        let ver = buf[3];
        let tag_size = ((buf[6] as usize & 0x7F) << 21)
            | ((buf[7] as usize & 0x7F) << 14)
            | ((buf[8] as usize & 0x7F) << 7)
            | (buf[9] as usize & 0x7F);
        let limit = (10 + tag_size).min(buf.len());
        let mut pos = 10usize;
        if buf[5] & 0x40 != 0 && pos + 4 <= limit {
            let ext = if ver >= 4 {
                ((buf[pos] as usize & 0x7F) << 21)
                    | ((buf[pos + 1] as usize & 0x7F) << 14)
                    | ((buf[pos + 2] as usize & 0x7F) << 7)
                    | (buf[pos + 3] as usize & 0x7F)
            } else {
                u32::from_be_bytes([buf[pos], buf[pos + 1], buf[pos + 2], buf[pos + 3]]) as usize + 4
            };
            pos = pos.saturating_add(ext);
        }
        while pos + 10 <= limit && ver >= 3 {
            let fid = &buf[pos..pos + 4];
            if fid == [0, 0, 0, 0] {
                break;
            }
            let fsize = if ver == 4 {
                ((buf[pos + 4] as usize & 0x7F) << 21)
                    | ((buf[pos + 5] as usize & 0x7F) << 14)
                    | ((buf[pos + 6] as usize & 0x7F) << 7)
                    | (buf[pos + 7] as usize & 0x7F)
            } else {
                u32::from_be_bytes([buf[pos + 4], buf[pos + 5], buf[pos + 6], buf[pos + 7]]) as usize
            };
            let start = pos + 10;
            let end = start.saturating_add(fsize).min(limit);
            if fid == b"APIC" && end > start + 4 {
                let d = &buf[start..end];
                let enc = d[0];
                let mut i = 1usize;
                while i < d.len() && d[i] != 0 {
                    i += 1;
                }
                i += 2; // nul MIME + picture type
                if enc == 1 || enc == 2 {
                    while i + 1 < d.len() && !(d[i] == 0 && d[i + 1] == 0) {
                        i += 2;
                    }
                    i += 2;
                } else {
                    while i < d.len() && d[i] != 0 {
                        i += 1;
                    }
                    i += 1;
                }
                if i < d.len() && d.len() - i > 64 {
                    return Some(d[i..].to_vec());
                }
            }
            if fsize == 0 {
                break;
            }
            pos = end;
        }
    }
    // 2. FLAC (METADATA_BLOCK_PICTURE type 6)
    if &buf[0..4] == b"fLaC" {
        let mut pos = 4usize;
        while pos + 4 <= buf.len() {
            let hdr = buf[pos];
            let last = (hdr & 0x80) != 0;
            let btype = hdr & 0x7F;
            let blen = ((buf[pos + 1] as usize) << 16) | ((buf[pos + 2] as usize) << 8) | (buf[pos + 3] as usize);
            let start = pos + 4;
            let end = start.saturating_add(blen).min(buf.len());
            if btype == 6 && end > start + 32 {
                let d = &buf[start..end];
                let mut i = 4usize;
                if i + 4 <= d.len() {
                    let mlen = u32::from_be_bytes([d[i], d[i + 1], d[i + 2], d[i + 3]]) as usize;
                    i += 4 + mlen;
                }
                if i + 4 <= d.len() {
                    let dlen = u32::from_be_bytes([d[i], d[i + 1], d[i + 2], d[i + 3]]) as usize;
                    i += 4 + dlen + 16; // width/height/depth/colors
                }
                if i + 4 <= d.len() {
                    let plen = u32::from_be_bytes([d[i], d[i + 1], d[i + 2], d[i + 3]]) as usize;
                    i += 4;
                    if plen > 64 && i + plen <= d.len() {
                        return Some(d[i..i + plen].to_vec());
                    }
                }
            }
            if last || blen == 0 {
                break;
            }
            pos = end;
        }
    }
    // 3. MP4 / M4A (`covr` -> `data` atom)
    if buf.len() > 12 && &buf[4..8] == b"ftyp" {
        if let Some(c) = buf.windows(4).position(|w| w == b"covr") {
            let search_end = (c + 256).min(buf.len());
            if let Some(rel) = buf[c..search_end].windows(4).position(|w| w == b"data") {
                let dpos = c + rel;
                if dpos >= 4 && dpos + 12 < buf.len() {
                    let atom_len = u32::from_be_bytes([buf[dpos - 4], buf[dpos - 3], buf[dpos - 2], buf[dpos - 1]]) as usize;
                    let img_start = dpos + 12; // 4 'data' + 4 flags + 4 locale
                    let img_end = (dpos - 4 + atom_len).min(buf.len());
                    if img_end > img_start + 64 {
                        return Some(buf[img_start..img_end].to_vec());
                    }
                }
            }
        }
    }
    None
}

fn read_art_bytes(path: &str, size: u32) -> Option<Vec<u8>> {
    if let Some(t) = thumbnail(path, size) {
        if let Ok(sz) = t.Size() {
            let sz = sz as u32;
            if sz > 0 {
                if let Ok(stream) = t.cast::<IInputStream>() {
                    if let Ok(reader) = DataReader::CreateDataReader(&stream) {
                        if reader.LoadAsync(sz).and_then(|o| o.join()).is_ok() {
                            let mut buf = vec![0u8; sz as usize];
                            if reader.ReadBytes(&mut buf).is_ok() && !buf.is_empty() {
                                return Some(buf);
                            }
                        }
                    }
                }
            }
        }
    }
    extract_embedded_art(path)
}

/// Pochette réduite pour la liste (96 px, data URL), mise en cache.
pub fn cover(id: &str) -> Option<String> {
    if let Some(c) = COVERS.lock().get(id) {
        return c.clone();
    }
    let art = read_art_bytes(id, 96).and_then(|buf| crate::media::shrink(&buf, 96));
    let mut c = COVERS.lock();
    if c.len() > 400 {
        c.clear();
    }
    c.insert(id.to_string(), art.clone());
    art
}

/// Pochette haute qualité (200 px, data URL) pour la Dynamic Island et la barre, mise en cache.
pub fn art_200(id: &str) -> Option<String> {
    if let Some(c) = COVERS_200.lock().get(id) {
        return c.clone();
    }
    let art = read_art_bytes(id, 300).and_then(|buf| crate::media::shrink(&buf, 200));
    let mut c = COVERS_200.lock();
    if c.len() > 160 {
        c.clear();
    }
    c.insert(id.to_string(), art.clone());
    art
}

fn stream_ref_from_art(path: &str) -> Option<RandomAccessStreamReference> {
    if let Some(t) = thumbnail(path, 300) {
        if let Ok(r) = RandomAccessStreamReference::CreateFromStream(&t) {
            return Some(r);
        }
    }
    let bytes = extract_embedded_art(path)?;
    let mem = InMemoryRandomAccessStream::new().ok()?;
    let writer = DataWriter::CreateDataWriter(&mem).ok()?;
    writer.WriteBytes(&bytes).ok()?;
    writer.StoreAsync().ok()?.join().ok()?;
    let _ = writer.DetachStream();
    let _ = mem.Seek(0);
    RandomAccessStreamReference::CreateFromStream(&mem).ok()
}

/// file:///C:/… avec les caractères spéciaux encodés (espaces, #, accents…)
fn file_uri(path: &str) -> String {
    let mut s = String::from("file:///");
    for b in path.replace('\\', "/").bytes() {
        if b.is_ascii_alphanumeric() || b"-._~/:".contains(&b) {
            s.push(b as char);
        } else {
            s.push_str(&format!("%{b:02X}"));
        }
    }
    s
}

/// Source d'un titre. Par URI (instantané) quand le chemin est en ASCII ; sinon par le fichier lui-même :
/// Windows ne retrouve pas un fichier dont l'URI contient des caractères non ASCII encodés (« ｜ », « é »…).
fn source(path: &str) -> windows::core::Result<MediaSource> {
    if path.is_ascii() {
        MediaSource::CreateFromUri(&Uri::CreateUri(&HSTRING::from(file_uri(path)))?)
    } else {
        MediaSource::CreateFromStorageFile(&file(path)?)
    }
}

fn player() -> windows::core::Result<MediaPlayer> {
    let mut g = PLAYER.lock();
    if let Some(p) = g.as_ref() {
        return Ok(p.clone());
    }
    let p = MediaPlayer::new()?;
    let _ = p.SetAudioCategory(MediaPlayerAudioCategory::Media);
    let _ = p.SetVolume(volume() as f64 / 100.0);
    let cm = p.CommandManager()?;
    cm.SetIsEnabled(true)?;
    // Touches multimédias clavier & panneau Windows : Suivant / Précédent toujours actifs et routés vers notre file Rust
    if let Ok(nb) = cm.NextBehavior() {
        let _ = nb.SetEnablingRule(MediaCommandEnablingRule::Always);
    }
    if let Ok(pb) = cm.PreviousBehavior() {
        let _ = pb.SetEnablingRule(MediaCommandEnablingRule::Always);
    }
    let _ = cm.NextReceived(&TypedEventHandler::new(|_: Ref<MediaPlaybackCommandManager>, a: Ref<windows::Media::Playback::MediaPlaybackCommandManagerNextReceivedEventArgs>| {
        if let Some(a) = a.as_ref() {
            let _ = a.SetHandled(true);
        }
        std::thread::spawn(|| {
            let _ = control("next");
        });
        Ok(())
    }));
    let _ = cm.PreviousReceived(&TypedEventHandler::new(|_: Ref<MediaPlaybackCommandManager>, a: Ref<windows::Media::Playback::MediaPlaybackCommandManagerPreviousReceivedEventArgs>| {
        if let Some(a) = a.as_ref() {
            let _ = a.SetHandled(true);
        }
        std::thread::spawn(|| {
            let _ = control("prev");
        });
        Ok(())
    }));

    // Passage automatique au titre suivant à la fin du morceau (géré en Rust, zéro race WinRT)
    let _ = p.MediaEnded(&TypedEventHandler::new(|_: Ref<MediaPlayer>, _: Ref<IInspectable>| {
        let gen = QUEUE.lock().gen;
        std::thread::spawn(move || on_media_ended(gen));
        Ok(())
    }));

    // Le MediaPlayer ne publie pas lui-même la frise (position / durée) dans les contrôles média de Windows.
    let s = p.PlaybackSession()?;
    let h = TypedEventHandler::new(|s: Ref<MediaPlaybackSession>, _: Ref<IInspectable>| {
        if let Some(s) = s.as_ref() {
            let _ = push_timeline(s);
        }
        crate::media::poke();
        Ok(())
    });
    s.PlaybackStateChanged(&h)?;
    s.NaturalDurationChanged(&h)?;
    s.SeekCompleted(&h)?;
    *g = Some(p.clone());
    Ok(p)
}

fn on_media_ended(ended_gen: u64) {
    let action = {
        let mut q = QUEUE.lock();
        if q.gen != ended_gen || q.order.is_empty() {
            return;
        }
        if q.repeat == 1 {
            1u8 // répéter ce morceau
        } else if q.pos + 1 < q.order.len() {
            q.pos += 1;
            2u8 // suivant
        } else if q.repeat == 2 {
            q.pos = 0;
            2u8 // recommencer la liste
        } else {
            0u8 // fin de la liste
        }
    };
    match action {
        1 => {
            if let Some(p) = PLAYER.lock().clone() {
                if let Ok(s) = p.PlaybackSession() {
                    let _ = s.SetPosition(TimeSpan::default());
                }
                let _ = p.Play();
            }
            crate::media::poke();
        }
        2 => {
            let _ = load_current(true);
        }
        _ => {
            crate::media::poke();
        }
    }
}

/// Publie position + durée du morceau en cours dans les contrôles média de Windows (SMTC).
fn push_timeline(s: &MediaPlaybackSession) -> windows::core::Result<()> {
    let dur = s.NaturalDuration()?;
    let t = SystemMediaTransportControlsTimelineProperties::new()?;
    t.SetStartTime(TimeSpan::default())?;
    t.SetMinSeekTime(TimeSpan::default())?;
    t.SetEndTime(dur)?;
    t.SetMaxSeekTime(dur)?;
    t.SetPosition(s.Position()?)?;
    s.MediaPlayer()?.SystemMediaTransportControls()?.UpdateTimelineProperties(&t)
}

/// Resynchronise la frise de Windows (appelé toutes les ~5 s par le suivi des médias).
pub fn sync_timeline() {
    if NOW.lock().is_none() {
        return;
    }
    let Some(p) = PLAYER.lock().clone() else { return };
    if let Ok(s) = p.PlaybackSession() {
        let _ = push_timeline(&s);
    }
}

fn is_playing(s: &MediaPlaybackSession) -> bool {
    matches!(s.PlaybackState(), Ok(MediaPlaybackState::Playing | MediaPlaybackState::Opening | MediaPlaybackState::Buffering))
}

fn sync_smtc_modes(p: &MediaPlayer, shuffle: bool, repeat: u8) {
    if let Ok(smtc) = p.SystemMediaTransportControls() {
        let _ = smtc.SetShuffleEnabled(shuffle);
        let mode = match repeat {
            1 => MediaPlaybackAutoRepeatMode::Track,
            2 => MediaPlaybackAutoRepeatMode::List,
            _ => MediaPlaybackAutoRepeatMode::None,
        };
        let _ = smtc.SetAutoRepeatMode(mode);
    }
}

fn load_current(autoplay: bool) -> Result<(), String> {
    let (track, shuffle, repeat) = {
        let mut q = QUEUE.lock();
        q.gen = q.gen.wrapping_add(1);
        let Some(t) = q.current().cloned() else {
            return Err("Aucune musique".into());
        };
        (t, q.shuffle, q.repeat)
    };

    // Met à jour l'état immédiatement avant même l'ouverture WinRT pour que l'île affiche le bon titre instantanément
    *NOW.lock() = Some(track.id.clone());
    if let Some(app) = APP.lock().as_ref() {
        let _ = app.emit("music-now", &track.id);
    }

    let thumb_ref = stream_ref_from_art(&track.id);
    let r = (|| -> windows::core::Result<()> {
        let src = source(&track.id)?;
        let item = MediaPlaybackItem::Create(&src)?;
        let props = item.GetDisplayProperties()?;
        props.SetType(MediaPlaybackType::Music)?;
        let mp = props.MusicProperties()?;
        mp.SetTitle(&HSTRING::from(&track.title))?;
        mp.SetArtist(&HSTRING::from(&track.artist))?;
        mp.SetAlbumTitle(&HSTRING::from(&track.album))?;
        if let Some(tr) = &thumb_ref {
            let _ = props.SetThumbnail(tr);
        }
        item.ApplyDisplayProperties(&props)?;

        let p = player()?;
        p.SetSource(&item)?;
        sync_smtc_modes(&p, shuffle, repeat);
        // Met aussi à jour le panneau média de Windows directement (efface l'ancienne pochette si ce titre n'en a pas)
        if let Ok(smtc) = p.SystemMediaTransportControls() {
            if let Ok(up) = smtc.DisplayUpdater() {
                let _ = up.ClearAll();
                let _ = up.SetType(MediaPlaybackType::Music);
                if let Ok(ump) = up.MusicProperties() {
                    let _ = ump.SetTitle(&HSTRING::from(&track.title));
                    let _ = ump.SetArtist(&HSTRING::from(&track.artist));
                    let _ = ump.SetAlbumTitle(&HSTRING::from(&track.album));
                }
                if let Some(tr) = &thumb_ref {
                    let _ = up.SetThumbnail(tr);
                }
                let _ = up.Update();
            }
        }
        if autoplay {
            p.Play()?;
        }
        Ok(())
    })();

    crate::media::poke();
    r.map_err(|e| format!("Lecture impossible : {}", e.message()))
}

/// État réel du lecteur de l'île.
pub struct Live {
    pub track_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub playing: bool,
    /// secondes
    pub position: f64,
    pub duration: f64,
    pub shuffle: bool,
    /// 0 non, 1 morceau, 2 liste
    pub repeat: u8,
}

/// Lu directement sur le lecteur Rust + MediaPlayer (None : rien n'est chargé).
/// Source de vérité unique : titre, artiste, album, position exacte, durée, lecture/pause, aléatoire, répéter.
pub fn live() -> Option<Live> {
    let (track, shuffle, repeat) = {
        let q = QUEUE.lock();
        let t = q.current()?.clone();
        (t, q.shuffle, q.repeat)
    };
    let p = PLAYER.lock().clone()?;
    let s = p.PlaybackSession().ok()?;
    let secs = |t: windows::core::Result<TimeSpan>| t.map(|t| t.Duration as f64 / 1e7).unwrap_or(0.0);
    let mut duration = secs(s.NaturalDuration());
    if !(0.0..1e6).contains(&duration) || duration <= 0.0 {
        duration = track.duration.max(0.0);
    }
    let mut position = secs(s.Position()).max(0.0);
    if duration > 0.0 {
        position = position.min(duration);
    }
    Some(Live {
        track_id: track.id,
        title: track.title,
        artist: track.artist,
        album: track.album,
        playing: is_playing(&s),
        position,
        duration,
        shuffle,
        repeat,
    })
}

/// Pilote directement le lecteur de l'île (100 % déterministe en Rust).
/// None : rien n'est chargé, l'appelant se rabat sur les contrôles de Windows.
pub fn control(action: &str) -> Option<Result<(), String>> {
    if QUEUE.lock().current().is_none() {
        return None;
    }
    let p = PLAYER.lock().clone()?;
    match action {
        "play_pause" => {
            let r = (|| -> windows::core::Result<()> {
                let s = p.PlaybackSession()?;
                if is_playing(&s) {
                    p.Pause()?;
                } else {
                    p.Play()?;
                }
                Ok(())
            })()
            .map_err(|e| e.message().to_string());
            crate::media::poke();
            Some(r)
        }
        "next" => {
            let len = {
                let mut q = QUEUE.lock();
                let n = q.order.len();
                if n > 1 {
                    q.pos = (q.pos + 1) % n;
                }
                n
            };
            if len <= 1 {
                let r = (|| -> windows::core::Result<()> {
                    p.PlaybackSession()?.SetPosition(TimeSpan::default())?;
                    p.Play()
                })()
                .map_err(|e| e.message().to_string());
                crate::media::poke();
                Some(r)
            } else {
                Some(load_current(true))
            }
        }
        "prev" => {
            let pos_ticks = p.PlaybackSession().and_then(|s| s.Position()).map(|t| t.Duration).unwrap_or(0);
            let len = QUEUE.lock().order.len();
            // comme Spotify / Apple Music : après 3 s, « précédent » revient au début du morceau
            if pos_ticks > 30_000_000 || len <= 1 {
                let r = (|| -> windows::core::Result<()> {
                    p.PlaybackSession()?.SetPosition(TimeSpan::default())?;
                    p.Play()
                })()
                .map_err(|e| e.message().to_string());
                crate::media::poke();
                Some(r)
            } else {
                {
                    let mut q = QUEUE.lock();
                    let n = q.order.len();
                    if n > 0 {
                        q.pos = if q.pos == 0 { n - 1 } else { q.pos - 1 };
                    }
                }
                Some(load_current(true))
            }
        }
        "shuffle" => {
            let (shuffle, repeat) = {
                let mut q = QUEUE.lock();
                let keep = q.current_track_index();
                q.shuffle = !q.shuffle;
                q.rebuild_order(keep);
                (q.shuffle, q.repeat)
            };
            sync_smtc_modes(&p, shuffle, repeat);
            crate::media::poke();
            Some(Ok(()))
        }
        "repeat" => {
            let (shuffle, repeat) = {
                let mut q = QUEUE.lock();
                q.repeat = match q.repeat {
                    0 => 2,
                    2 => 1,
                    _ => 0,
                };
                (q.shuffle, q.repeat)
            };
            sync_smtc_modes(&p, shuffle, repeat);
            crate::media::poke();
            Some(Ok(()))
        }
        _ => Some(Ok(())),
    }
}

/// Saut dans le morceau en cours du lecteur de l'île (None : rien n'est chargé).
pub fn seek(seconds: f64) -> Option<Result<(), String>> {
    if QUEUE.lock().current().is_none() {
        return None;
    }
    let p = PLAYER.lock().clone()?;
    let r = p.PlaybackSession().and_then(|s| s.SetPosition(TimeSpan { Duration: (seconds.max(0.0) * 1e7) as i64 }));
    crate::media::poke();
    Some(r.map_err(|e| e.message().to_string()))
}

/// Joue `ids` à partir de `start` (aléatoire si `shuffle`).
pub fn play(ids: Vec<String>, start: usize, shuffle: bool) -> Result<(), String> {
    if ids.is_empty() {
        return Err("Aucune musique".into());
    }
    let lib: HashMap<String, Track> = library().into_iter().map(|t| (t.id.clone(), t)).collect();
    let tracks: Vec<Track> = ids.into_iter().filter_map(|i| lib.get(&i).cloned()).collect();
    if tracks.is_empty() {
        return Err("Fichier introuvable (déplacé ou supprimé ?)".into());
    }
    let start = start.min(tracks.len() - 1);
    {
        let mut q = QUEUE.lock();
        q.tracks = tracks;
        q.shuffle = shuffle;
        q.rebuild_order(Some(start));
    }
    load_current(true)
}

/// Supprime un titre de Ma musique (fichier à la Corbeille). S'il joue, la lecture s'arrête d'abord.
pub fn delete(id: &str) -> Result<(), String> {
    let path = PathBuf::from(id);
    // uniquement un fichier audio d'un des dossiers de la bibliothèque
    let ok = folders().iter().any(|d| path.parent() == Some(d.as_path())) && !crate::grab::audio_files(&path).is_empty();
    if !ok {
        return Err("Titre introuvable".into());
    }
    let was_current = NOW.lock().as_deref() == Some(id);
    if was_current {
        if let Some(p) = PLAYER.lock().as_ref() {
            let _ = p.Pause();
            let _ = p.SetSource(None::<&windows::Media::Playback::IMediaPlaybackSource>);
        }
        *NOW.lock() = None;
        let mut q = QUEUE.lock();
        q.tracks.clear();
        q.order.clear();
        q.pos = 0;
        q.gen = q.gen.wrapping_add(1);
    } else {
        let mut q = QUEUE.lock();
        if let Some(pos_idx) = q.tracks.iter().position(|t| t.id == id) {
            let cur_id = q.current().map(|t| t.id.clone());
            q.tracks.remove(pos_idx);
            let keep = cur_id.and_then(|cid| q.tracks.iter().position(|t| t.id == cid));
            q.rebuild_order(keep);
        }
    }
    crate::grab::to_recycle_bin(&[path.clone()])?;
    if let Some(t) = TAGS.lock().as_mut() {
        t.remove(id);
    }
    COVERS.lock().remove(id);
    COVERS_200.lock().remove(id);
    if let Some(name) = path.file_name() {
        crate::grab::music_removed(name);
    }
    crate::media::poke();
    crate::log("lecteur : un titre supprimé de Ma musique (Corbeille)");
    Ok(())
}

pub fn open_folder() -> Result<(), String> {
    let dir = crate::grab::music_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::process::Command::new("explorer").arg(&dir).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queue_next_prev_shuffle_keeps_current() {
        let mk = |n: usize| Track { id: format!("t{n}"), title: format!("T{n}"), artist: "A".into(), album: String::new(), duration: 120.0, added: n as i64 };
        let mut q = QueueState::default();
        q.tracks = (0..5).map(mk).collect();
        q.rebuild_order(Some(2));
        assert_eq!(q.current().unwrap().id, "t2");
        q.pos = (q.pos + 1) % q.order.len();
        assert_eq!(q.current().unwrap().id, "t3");
        // Activer shuffle garde t3 en cours et contient chaque titre exactement une fois
        let keep = q.current_track_index();
        q.shuffle = true;
        q.rebuild_order(keep);
        assert_eq!(q.current().unwrap().id, "t3");
        let mut sorted = q.order.clone();
        sorted.sort();
        assert_eq!(sorted, vec![0, 1, 2, 3, 4]);
    }

    /// Chaque titre de la bibliothèque doit pouvoir s'ouvrir dans le lecteur.
    /// cargo test --release --bin dynamic-island library_opens -- --ignored --nocapture
    #[test]
    #[ignore]
    fn library_opens() {
        for p in library().iter().map(|t| t.id.clone()) {
            let r = (|| -> windows::core::Result<()> {
                let src = source(&p)?;
                src.OpenAsync()?.join()
            })();
            println!("{} | {:?}", p.rsplit(std::path::MAIN_SEPARATOR).next().unwrap_or(""), r.as_ref().map_err(|e| e.message()));
            assert!(r.is_ok(), "{p}");
        }
    }
}

#[cfg(test)]
mod tests_live {
    /// Lecture muette + enchaînement next/prev + vérification titre & pochette sur la vraie bibliothèque.
    #[test]
    #[ignore]
    fn live_timeline() {
        let lib = super::library();
        if lib.is_empty() {
            println!("EMPTY LIBRARY");
            return;
        }
        let ids: Vec<String> = lib.iter().take(5).map(|t| t.id.clone()).collect();
        let p = super::player().unwrap();
        p.SetVolume(0.0).unwrap();
        super::play(ids.clone(), 0, false).unwrap();
        p.SetVolume(0.0).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(400));
        let l0 = super::live().unwrap();
        let a0 = super::art_200(&l0.track_id).map(|s| s.len()).unwrap_or(0);
        println!("T0: {} - {} | art_len={a0} | dur={:.1}", l0.title, l0.artist, l0.duration);
        assert_eq!(l0.track_id, ids[0]);
        if ids.len() >= 2 {
            super::control("next").unwrap().unwrap();
            std::thread::sleep(std::time::Duration::from_millis(300));
            let l1 = super::live().unwrap();
            let a1 = super::art_200(&l1.track_id).map(|s| s.len()).unwrap_or(0);
            println!("T1 (next): {} - {} | art_len={a1}", l1.title, l1.artist);
            assert_eq!(l1.track_id, ids[1]);
            super::control("prev").unwrap().unwrap();
            std::thread::sleep(std::time::Duration::from_millis(300));
            let l0b = super::live().unwrap();
            println!("T0 (prev): {} - {}", l0b.title, l0b.artist);
            assert_eq!(l0b.track_id, ids[0]);
        }
        let _ = p.Pause();
    }
}

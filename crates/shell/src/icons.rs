//! Where pictures come from. A key is an app id, a path, or one of these prefixes.
use smooth_platform::image::Pixels;
use smooth_platform::{apps, image};
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};

/// Pixels of an app icon; depends on how fine the screens are.
pub static SIZE: AtomicI32 = AtomicI32::new(64);

/// Pictures that came with notifications.
pub const FACE: &str = "face:";

/// Pictures to look at closely: only a few of them are kept.
pub const BIG: &str = "big:";

/// Slow; runs on a worker thread.
pub fn load(key: &str) -> Option<Pixels> {
    if let Some(p) = key.strip_prefix("preview:") {
        return apps::preview(p, 256);
    }
    if let Some(p) = key.strip_prefix(BIG) {
        return image::load(p, crate::jobs::BIG).ok().or_else(|| apps::preview(p, 256));
    }
    if let Some(p) = key.strip_prefix("wall:") {
        return image::load(p, 280).ok();
    }
    if let Some(p) = key.strip_prefix(FACE) {
        return image::load(p, 128).ok();
    }
    // The apps of the iPhone.
    if let Some(app) = key.strip_prefix("phone:") {
        return image::decode(&wowisland_wow::phone_apps::icon(app)?, 128).ok();
    }
    if let Some(url) = key.strip_prefix("url:") {
        use std::io::Read;
        let resp = wowisland_wow::http().get(url).timeout(std::time::Duration::from_secs(6)).call().ok()?;
        let mut bytes = Vec::new();
        resp.into_reader().take(4 * 1024 * 1024).read_to_end(&mut bytes).ok()?;
        return image::decode(&bytes, 128).ok();
    }
    if let Some(uri) = key.strip_prefix("data:") {
        let full = format!("data:{uri}");
        let bytes = wowisland_wow::decode_data_uri(&full)?;
        return image::decode(&bytes, 128).ok();
    }
    if let Some(id) = key.strip_prefix("localcov:") {
        let uri = wowisland_wow::player::art_200(id)?;
        let bytes = wowisland_wow::decode_data_uri(&uri)?;
        return image::decode(&bytes, 128).ok();
    }
    if key.starts_with("tray:") || key.is_empty() {
        return None;
    }
    let ext = std::path::Path::new(key).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    // An icon chosen by the user.
    if key.contains(":\\") && ["png", "jpg", "jpeg", "ico", "webp", "bmp"].contains(&ext.as_str()) {
        return image::load(key, 96).ok();
    }
    apps::icon(key, SIZE.load(Relaxed)).or_else(|| apps::sender_icon(key))
}

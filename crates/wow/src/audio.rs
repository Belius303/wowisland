//! Minimal Win32 process/icon/version helpers used by `games.rs`.

use base64::{engine::general_purpose::STANDARD as B64, Engine};
use windows::core::{HSTRING, PWSTR};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};

pub fn exe_path(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(h);
        ok.then(|| String::from_utf16_lossy(&buf[..len as usize]))
    }
}

pub fn version_string(path: &str, field: &str) -> Option<String> {
    use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
    unsafe {
        let p = HSTRING::from(path);
        let size = GetFileVersionInfoSizeW(&p, None);
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoW(&p, None, size, data.as_mut_ptr() as _).ok()?;
        let mut ptr = std::ptr::null_mut();
        let mut len = 0u32;
        if !VerQueryValueW(data.as_ptr() as _, &HSTRING::from("\\VarFileInfo\\Translation"), &mut ptr, &mut len).as_bool() || len < 4 {
            return None;
        }
        let lang = *(ptr as *const u16);
        let cp = *((ptr as *const u16).add(1));
        let key = format!("\\StringFileInfo\\{lang:04x}{cp:04x}\\{field}");
        if !VerQueryValueW(data.as_ptr() as _, &HSTRING::from(key), &mut ptr, &mut len).as_bool() || len == 0 {
            return None;
        }
        let slice = std::slice::from_raw_parts(ptr as *const u16, len as usize);
        Some(String::from_utf16_lossy(slice).trim_end_matches('\0').trim().to_string())
    }
}

fn extract_icon(path: &str) -> Option<String> {
    use windows::Win32::UI::Shell::ExtractIconExW;
    use windows::Win32::UI::WindowsAndMessaging::HICON;
    unsafe {
        let mut large = HICON::default();
        if ExtractIconExW(&HSTRING::from(path), 0, Some(&mut large), None, 1) == 0 || large.is_invalid() {
            return None;
        }
        hicon_png(large, 0)
    }
}

pub fn exe_icon(path: &str, max: u32) -> Option<String> {
    use windows::Win32::UI::Shell::SHDefExtractIconW;
    use windows::Win32::UI::WindowsAndMessaging::HICON;
    unsafe {
        let mut large = HICON::default();
        let ok = SHDefExtractIconW(&HSTRING::from(path), 0, 0, Some(&mut large), None, 256).is_ok();
        if !ok || large.is_invalid() {
            return extract_icon(path);
        }
        hicon_png(large, max)
    }
}

pub unsafe fn hicon_png(icon: windows::Win32::UI::WindowsAndMessaging::HICON, max: u32) -> Option<String> {
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO};
    let mut info = ICONINFO::default();
    let res = (|| {
        GetIconInfo(icon, &mut info).ok()?;
        let mut bm = BITMAP::default();
        GetObjectW(info.hbmColor.into(), std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as _));
        let (w, h) = (bm.bmWidth, bm.bmHeight);
        if w <= 0 || h <= 0 {
            return None;
        }
        let mut bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let dc = GetDC(None);
        let mut buf = vec![0u8; (w * h * 4) as usize];
        let lines = GetDIBits(dc, info.hbmColor, 0, h as u32, Some(buf.as_mut_ptr() as _), &mut bi, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        if lines == 0 {
            return None;
        }
        let has_alpha = buf.chunks_exact(4).any(|p| p[3] != 0);
        let mut mask: Option<Vec<u8>> = None;
        if !has_alpha && !info.hbmMask.is_invalid() {
            let mut mb = bi;
            mb.bmiHeader.biHeight = -h;
            let mut m = vec![0u8; (w * h * 4) as usize];
            let dc = GetDC(None);
            let got = GetDIBits(dc, info.hbmMask, 0, h as u32, Some(m.as_mut_ptr() as _), &mut mb, DIB_RGB_COLORS);
            ReleaseDC(None, dc);
            if got > 0 {
                mask = Some(m);
            }
        }
        for (i, p) in buf.chunks_exact_mut(4).enumerate() {
            p.swap(0, 2);
            if !has_alpha {
                let transparent = mask.as_ref().map(|m| m[i * 4] > 127).unwrap_or(false);
                p[3] = if transparent { 0 } else { 255 };
            }
        }
        let mut img = image::RgbaImage::from_raw(w as u32, h as u32, buf)?;
        if max > 0 && (w as u32 > max || h as u32 > max) {
            img = image::imageops::resize(&img, max, max, image::imageops::FilterType::Triangle);
        }
        let mut png = std::io::Cursor::new(Vec::new());
        img.write_to(&mut png, image::ImageFormat::Png).ok()?;
        Some(format!("data:image/png;base64,{}", B64.encode(png.into_inner())))
    })();
    if !info.hbmColor.is_invalid() {
        let _ = DeleteObject(info.hbmColor.into());
    }
    if !info.hbmMask.is_invalid() {
        let _ = DeleteObject(info.hbmMask.into());
    }
    let _ = DestroyIcon(icon);
    res
}

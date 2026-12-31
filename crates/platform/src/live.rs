//! Moving wallpapers. Programs like Wallpaper Engine draw in windows of their own, which they hang between the desktop
//! and its icons. Windows knows nothing of them and goes on naming the picture that was there before.
use crate::image::Pixels;
use crate::util::{hwnd, id};
use std::cell::RefCell;
use std::time::Duration;
use windows::core::*;
use windows::Foundation::{TimeSpan, TypedEventHandler};
use windows::Graphics::Capture::*;
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::System::WinRT::Direct3D11::*;
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Left, top, width and height on the desktop, in pixels.
pub type Area = (i32, i32, i32, i32);

/// Where a program draws the wallpaper.
#[derive(Clone, Debug, PartialEq)]
pub struct Stage {
    /// The window of the desktop that holds all of it.
    root: isize,
    parts: Vec<Area>,
}

fn place(h: HWND) -> Option<Area> {
    let mut r = RECT::default();
    unsafe { GetWindowRect(h, &mut r).ok()? };
    Some((r.left, r.top, r.right - r.left, r.bottom - r.top)).filter(|a| a.2 > 0 && a.3 > 0)
}
fn owner(h: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    pid
}

impl Stage {
    /// `None` while Windows shows its own picture.
    pub fn find() -> Option<Stage> {
        unsafe extern "system" fn add(h: HWND, l: LPARAM) -> BOOL {
            unsafe {
                let (explorer, parts) = &mut *(l.0 as *mut (u32, Vec<Area>));
                if owner(h) != *explorer && IsWindowVisible(h).as_bool() {
                    parts.extend(place(h));
                }
                true.into()
            }
        }
        // Up to Windows 11 23H2 it hangs in a window next to `Progman`, later inside it.
        for class in [w!("Progman"), w!("WorkerW")] {
            let mut last = None;
            while let Ok(h) = unsafe { FindWindowExW(None, last, class, None) } {
                last = Some(h);
                if !unsafe { IsWindowVisible(h).as_bool() } {
                    continue;
                }
                let mut found = (owner(h), vec![]);
                unsafe {
                    let _ = EnumChildWindows(Some(h), Some(add), LPARAM(&mut found as *mut _ as isize));
                }
                if !found.1.is_empty() {
                    return Some(Stage { root: id(h), parts: found.1 });
                }
            }
        }
        None
    }
    /// Does it fill this screen? Each of them can have a wallpaper of its own, or none.
    pub fn fills(&self, a: Area) -> bool {
        self.parts.iter().any(|p| {
            let w = (p.0 + p.2).min(a.0 + a.2) - p.0.max(a.0);
            let h = (p.1 + p.3).min(a.1 + a.3) - p.1.max(a.1);
            w > 0 && h > 0 && w as i64 * h as i64 * 10 >= a.2 as i64 * a.3 as i64 * 9
        })
    }
}

/// Sees what is drawn on a stage, without the windows in front of it. As long as it is open the window manager draws
/// the desktop a second time, so it should be closed when nobody looks.
pub struct Camera {
    root: isize,
    at: Area,
    size: SizeInt32,
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    /// Windows keeps the pace. Otherwise whoever takes the pictures has to.
    pub paced: bool,
    /// Memory to read from, by size.
    desks: RefCell<Vec<(u32, u32, ID3D11Texture2D)>>,
}

impl Camera {
    /// `arrived` is called from another thread for each new picture, at most once in `every`. There is none while
    /// nothing moves.
    pub fn open(stage: &Stage, every: Duration, arrived: impl Fn() + Send + 'static) -> Result<Camera> {
        unsafe {
            let at = place(hwnd(stage.root)).ok_or(Error::from(E_FAIL))?;
            // The processor will do, see `Gfx`: only a narrow strip is ever read.
            let mut device = None;
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_WARP, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, None)?;
            let device: ID3D11Device = device.ok_or(Error::from(E_FAIL))?;
            let shared: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&device.cast::<IDXGIDevice>()?)?.cast()?;
            let item: GraphicsCaptureItem = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?.CreateForWindow(hwnd(stage.root))?;
            let size = item.Size()?;
            // With a single buffer nothing is copied until the last picture was taken.
            let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&shared, DirectXPixelFormat::B8G8R8A8UIntNormalized, 1, size)?;
            let session = pool.CreateCaptureSession(&item)?;
            let mut c = Camera { root: stage.root, at, size, context: device.GetImmediateContext()?, device, pool, session, paced: false, desks: RefCell::default() };
            // Windows 10 cannot do without a yellow frame around the whole desktop. Better no moving glass than that.
            c.session.SetIsBorderRequired(false)?;
            let _ = c.session.SetIsCursorCaptureEnabled(false);
            c.paced = c.session.SetMinUpdateInterval(TimeSpan { Duration: (every.as_nanos() / 100) as i64 }).is_ok();
            c.pool.FrameArrived(&TypedEventHandler::new(move |_, _| {
                arrived();
                Ok(())
            }))?;
            c.session.StartCapture()?;
            Ok(c)
        }
    }
    /// The newest picture, if there is one that was not taken yet. An error means that the desktop is not what it was,
    /// and it takes a new camera.
    pub fn take(&self) -> Result<Option<Shot<'_>>> {
        if place(hwnd(self.root)) != Some(self.at) {
            return Err(E_CHANGED_STATE.into());
        }
        let Ok(frame) = self.pool.TryGetNextFrame() else { return Ok(None) };
        let s = Shot { camera: self, frame };
        if s.frame.ContentSize()? != self.size {
            return Err(E_CHANGED_STATE.into());
        }
        Ok(Some(s))
    }
    fn desk(&self, w: u32, h: u32) -> Result<ID3D11Texture2D> {
        if let Some(d) = self.desks.borrow().iter().find(|d| (d.0, d.1) == (w, h)) {
            return Ok(d.2.clone());
        }
        let about = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_STAGING,
            BindFlags: 0,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            MiscFlags: 0,
        };
        let mut t = None;
        unsafe { self.device.CreateTexture2D(&about, None, Some(&mut t))? };
        let t = t.ok_or(Error::from(E_FAIL))?;
        self.desks.borrow_mut().push((w, h, t.clone()));
        Ok(t)
    }
}
impl Drop for Camera {
    fn drop(&mut self) {
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}

/// One picture of the desktop. The next one comes when this is gone.
pub struct Shot<'a> {
    camera: &'a Camera,
    frame: Direct3D11CaptureFrame,
}
impl Drop for Shot<'_> {
    fn drop(&mut self) {
        let _ = self.frame.Close();
    }
}
impl Shot<'_> {
    /// Look at the rows of a part, one after the other.
    fn rows(&self, a: Area, mut each: impl FnMut(usize, &[u8])) -> Result<()> {
        let c = self.camera;
        let (x, y) = (a.0 - c.at.0, a.1 - c.at.1);
        if x < 0 || y < 0 || a.2 <= 0 || a.3 <= 0 || x + a.2 > c.size.Width || y + a.3 > c.size.Height {
            return Err(E_BOUNDS.into());
        }
        let (x, y, w, h) = (x as u32, y as u32, a.2 as u32, a.3 as u32);
        unsafe {
            let picture: ID3D11Texture2D = self.frame.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()?;
            // A part at a time, so that a whole screen does not take a whole screen of memory.
            let tall = h.min(160);
            let desk = c.desk(w, tall)?;
            for from in (0..h).step_by(tall as usize) {
                let n = tall.min(h - from);
                let part = D3D11_BOX { left: x, top: y + from, front: 0, right: x + w, bottom: y + from + n, back: 1 };
                c.context.CopySubresourceRegion(&desk, 0, 0, 0, 0, &picture, 0, Some(&part));
                let mut m = D3D11_MAPPED_SUBRESOURCE::default();
                c.context.Map(&desk, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
                for r in 0..n as usize {
                    each(from as usize + r, std::slice::from_raw_parts((m.pData as *const u8).add(r * m.RowPitch as usize), w as usize * 4));
                }
                c.context.Unmap(&desk, 0);
            }
            Ok(())
        }
    }
    /// A part of the desktop as it is.
    pub fn part(&self, a: Area) -> Result<Pixels> {
        let mut bgra: Vec<u8> = Vec::with_capacity((a.2.max(0) * a.3.max(0) * 4) as usize);
        self.rows(a, |_, row| bgra.extend_from_slice(row))?;
        bgra.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[3] = 255);
        Ok(Pixels { w: a.2 as u32, h: a.3 as u32, bgra })
    }
    /// A part of the desktop, shrunk to `w`×`h`.
    pub fn small(&self, a: Area, w: u32, h: u32) -> Result<Pixels> {
        let (w, h) = ((w as usize).clamp(1, a.2.max(1) as usize), (h as usize).clamp(1, a.3.max(1) as usize));
        let (from_w, from_h) = (a.2.max(1) as usize, a.3.max(1) as usize);
        // Every other pixel is enough where many become one.
        let (dx, dy) = (if from_w >= w * 4 { 2 } else { 1 }, if from_h >= h * 4 { 2 } else { 1 });
        let mut sums = vec![[0u32; 4]; w * h];
        self.rows(a, |y, row| {
            if y % dy == 0 {
                let line = &mut sums[y * h / from_h * w..][..w];
                for (x, p) in row.as_chunks::<4>().0.iter().enumerate().step_by(dx) {
                    let s = &mut line[x * w / from_w];
                    *s = [s[0] + p[0] as u32, s[1] + p[1] as u32, s[2] + p[2] as u32, s[3] + 1];
                }
            }
        })?;
        let bgra = sums.iter().flat_map(|s| [(s[0] / s[3].max(1)) as u8, (s[1] / s[3].max(1)) as u8, (s[2] / s[3].max(1)) as u8, 255]).collect();
        Ok(Pixels { w: w as u32, h: h as u32, bgra })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_stage_fills_the_screens_it_covers() {
        let s = Stage { root: 1, parts: vec![(0, 0, 2560, 1440), (2560, 365, 400, 300)] };
        assert!(s.fills((0, 0, 2560, 1440)));
        // A gadget on the desktop is not a wallpaper.
        assert!(!s.fills((2560, 365, 1920, 1080)));
        // One picture across all screens.
        let s = Stage { root: 1, parts: vec![(0, 0, 4480, 1445)] };
        assert!(s.fills((0, 0, 2560, 1440)) && s.fills((2560, 365, 1920, 1080)));
    }
}

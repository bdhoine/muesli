//! Screenshots (REQUIREMENTS section 3c) through GDI: the monitors from `EnumDisplayMonitors`, the
//! windows from `EnumWindows` (visible, not cloaked, with a title, not Muesli's own), a display
//! copied from the screen with `StretchBlt`, a window drawn with `PrintWindow` (also when it is
//! covered). GDI needs no permission and draws no border around what it captures. Muesli's own
//! windows are kept out of every capture by the shell ([`exclude_from_capture`]); a window asked to
//! be left out of a display's picture (Teams' sharing bar) cannot be with GDI and stays in it.

use std::ffi::c_void;

use muesli_core::ports::{CaptureSource, Frame, Rect, ScreenCapture, SourceKind};
use windows::core::BOOL;
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, EnumDisplayMonitors, GetDC, GetMonitorInfoW, MonitorFromWindow,
    ReleaseDC, SelectObject, SetStretchBltMode, StretchBlt, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HALFTONE, HBITMAP, HDC,
    HMONITOR, MONITORINFO, MONITORINFOEXW, MONITOR_DEFAULTTONEAREST, SRCCOPY,
};
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindowRect, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
    IsWindowVisible, SetWindowDisplayAffinity, MONITORINFOF_PRIMARY, WDA_EXCLUDEFROMCAPTURE,
};

/// `PW_RENDERFULLCONTENT`: windows drawn by the GPU (browsers, Teams) come out whole.
const PW_RENDERFULLCONTENT: u32 = 2;

/// Keeps a window of Muesli's out of every screen capture (Windows 10 2004 and later), its own
/// screenshots and those of the meeting apps alike.
pub fn exclude_from_capture(hwnd: *mut c_void) {
    // SAFETY: a handle the shell owns; a failure (an older Windows) leaves the window capturable.
    let _ = unsafe { SetWindowDisplayAffinity(HWND(hwnd), WDA_EXCLUDEFROMCAPTURE) };
}

fn rect(r: RECT) -> Rect {
    Rect { x: r.left as f64, y: r.top as f64, width: (r.right - r.left) as f64, height: (r.bottom - r.top) as f64 }
}

struct Monitor {
    name: String,
    bounds: RECT,
    primary: bool,
}

fn monitor_info(handle: HMONITOR) -> Option<Monitor> {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    // SAFETY: `info` is a MONITORINFOEXW with its size set, as GetMonitorInfoW asks.
    unsafe { GetMonitorInfoW(handle, (&raw mut info).cast::<MONITORINFO>()) }.ok().ok()?;
    let len = info.szDevice.iter().position(|&c| c == 0).unwrap_or(info.szDevice.len());
    Some(Monitor {
        name: String::from_utf16_lossy(&info.szDevice[..len]),
        bounds: info.monitorInfo.rcMonitor,
        primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
    })
}

fn monitors() -> Vec<Monitor> {
    unsafe extern "system" fn each(handle: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
        // SAFETY: `data` is the Vec passed below, alive for the whole enumeration.
        let list = unsafe { &mut *(data.0 as *mut Vec<HMONITOR>) };
        list.push(handle);
        BOOL(1)
    }
    let mut handles: Vec<HMONITOR> = Vec::new();
    // SAFETY: the callback only pushes into `handles`, which outlives the call.
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(each), LPARAM(&raw mut handles as isize)) };
    handles.into_iter().filter_map(monitor_info).collect()
}

fn window_text(hwnd: HWND) -> String {
    // SAFETY: plain reads of a window's title into a buffer of the length Windows reports.
    let len = unsafe { GetWindowTextLengthW(hwnd) };
    if len <= 0 {
        return String::new();
    }
    let mut buffer = vec![0u16; len as usize + 1];
    let got = unsafe { GetWindowTextW(hwnd, &mut buffer) };
    String::from_utf16_lossy(&buffer[..got.max(0) as usize])
}

fn process_name(pid: u32) -> String {
    // SAFETY: the handle is closed below; the buffer's length is passed in and out.
    unsafe {
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let mut buffer = [0u16; 1024];
        let mut len = buffer.len() as u32;
        let ok = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, windows::core::PWSTR(buffer.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(process);
        if !ok {
            return String::new();
        }
        let path = String::from_utf16_lossy(&buffer[..len as usize]);
        path.rsplit(['\\', '/']).next().unwrap_or_default().to_string()
    }
}

fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked = 0u32;
    // SAFETY: a u32 of the size passed, as DWMWA_CLOAKED asks.
    unsafe { DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&raw mut cloaked).cast(), size_of::<u32>() as u32) }.is_ok() && cloaked != 0
}

/// What a window covers on screen, without its invisible resize border.
fn window_bounds(hwnd: HWND) -> RECT {
    let mut r = RECT::default();
    // SAFETY: a RECT of the size passed; GetWindowRect is the fallback.
    let dwm = unsafe { DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut r).cast(), size_of::<RECT>() as u32) };
    if dwm.is_err() {
        let _ = unsafe { GetWindowRect(hwnd, &mut r) };
    }
    r
}

/// The visible top-level windows, front to back.
fn windows_on_screen() -> Vec<HWND> {
    unsafe extern "system" fn each(hwnd: HWND, data: LPARAM) -> BOOL {
        // SAFETY: `data` is the Vec passed below, alive for the whole enumeration.
        let list = unsafe { &mut *(data.0 as *mut Vec<HWND>) };
        if unsafe { IsWindowVisible(hwnd) }.as_bool() && !unsafe { IsIconic(hwnd) }.as_bool() && !is_cloaked(hwnd) {
            list.push(hwnd);
        }
        BOOL(1)
    }
    let mut list: Vec<HWND> = Vec::new();
    // SAFETY: the callback only pushes into `list`, which outlives the call.
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&raw mut list as isize)) };
    list
}

fn window_id(hwnd: HWND) -> String {
    format!("window-{:x}", hwnd.0 as usize)
}

fn parse_window(id: &str) -> Option<HWND> {
    usize::from_str_radix(id.strip_prefix("window-")?, 16).ok().map(|h| HWND(h as *mut c_void))
}

/// A bitmap Windows draws into, and its pixels (BGRA, top row first).
struct Canvas {
    dc: HDC,
    bitmap: HBITMAP,
    old: windows::Win32::Graphics::Gdi::HGDIOBJ,
    bits: *mut u8,
    width: i32,
    height: i32,
}

impl Canvas {
    fn new(width: i32, height: i32) -> Result<Self, String> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height, // top row first
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        // SAFETY: a memory DC and a DIB section that `Drop` releases; `bits` points into the DIB.
        unsafe {
            let dc = CreateCompatibleDC(None);
            let mut bits: *mut c_void = std::ptr::null_mut();
            let bitmap = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).map_err(|e| {
                let _ = DeleteDC(dc);
                e.to_string()
            })?;
            let old = SelectObject(dc, bitmap.into());
            Ok(Self { dc, bitmap, old, bits: bits.cast(), width, height })
        }
    }

    /// The pixels as RGBA, opaque.
    fn frame(&self) -> Frame {
        let n = (self.width * self.height * 4) as usize;
        // SAFETY: the DIB section holds width × height pixels of 4 bytes.
        let bgra = unsafe { std::slice::from_raw_parts(self.bits, n) };
        let mut rgba = Vec::with_capacity(n);
        for &[b, g, r, _] in bgra.as_chunks::<4>().0 {
            rgba.extend_from_slice(&[r, g, b, 255]);
        }
        Frame { width: self.width as u32, height: self.height as u32, rgba }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: undoes `new`, in reverse order.
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

/// The size of a picture of `w` × `h` pixels with its long side at most `max_side`.
fn fit(w: i32, h: i32, max_side: u32) -> (i32, i32) {
    let scale = (max_side as f64 / w.max(h).max(1) as f64).min(1.0);
    (((w as f64 * scale).round() as i32).max(1), ((h as f64 * scale).round() as i32).max(1))
}

/// Copies `from` (its area at `x`, `y`, `w` × `h`) into a new canvas of `max_side`.
fn shrink(from: HDC, x: i32, y: i32, w: i32, h: i32, max_side: u32) -> Result<Frame, String> {
    let (tw, th) = fit(w, h, max_side);
    let canvas = Canvas::new(tw, th)?;
    // SAFETY: both DCs are valid for the call; HALFTONE averages when shrinking.
    let ok = unsafe {
        SetStretchBltMode(canvas.dc, HALFTONE);
        StretchBlt(canvas.dc, 0, 0, tw, th, Some(from), x, y, w, h, SRCCOPY)
    };
    if !ok.as_bool() {
        return Err("Windows could not copy the screen.".into());
    }
    Ok(canvas.frame())
}

/// The `ScreenCapture` adapter.
pub struct GdiScreen;

impl ScreenCapture for GdiScreen {
    fn sources(&self) -> Result<Vec<CaptureSource>, String> {
        let monitors = monitors();
        if monitors.is_empty() {
            return Err("Windows lists no display.".into());
        }
        let own = std::process::id();
        // SAFETY: plain queries.
        let front = unsafe { GetForegroundWindow() };
        let display_of = |hwnd: HWND| monitor_info(unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) }).map(|m| m.name);
        let focused_display = (!front.is_invalid()).then(|| display_of(front)).flatten();
        let mut sources: Vec<CaptureSource> = monitors
            .iter()
            .map(|m| CaptureSource {
                id: m.name.clone(),
                kind: SourceKind::Display,
                app: String::new(),
                title: String::new(),
                bounds: rect(m.bounds),
                display: m.name.clone(),
                focused: focused_display.as_deref().map_or(m.primary, |d| d == m.name),
            })
            .collect();
        for hwnd in windows_on_screen() {
            let mut pid = 0u32;
            // SAFETY: a plain query into `pid`.
            unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
            let title = window_text(hwnd);
            let bounds = rect(window_bounds(hwnd));
            if pid == own || title.is_empty() || bounds.width < 1.0 || bounds.height < 1.0 {
                continue;
            }
            sources.push(CaptureSource {
                id: window_id(hwnd),
                kind: SourceKind::Window,
                app: process_name(pid),
                title,
                bounds,
                display: display_of(hwnd).unwrap_or_default(),
                focused: hwnd == front,
            });
        }
        Ok(sources)
    }

    fn capture(&self, source: &str, _exclude: &[String], max_side: u32) -> Result<Frame, String> {
        if let Some(m) = monitors().into_iter().find(|m| m.name == source) {
            let b = m.bounds;
            // SAFETY: the screen's DC, released below.
            let screen = unsafe { GetDC(None) };
            let frame = shrink(screen, b.left, b.top, b.right - b.left, b.bottom - b.top, max_side);
            unsafe { ReleaseDC(None, screen) };
            return frame;
        }
        let hwnd = parse_window(source).filter(|h| windows_on_screen().contains(h)).ok_or_else(|| format!("{source} is not on screen"))?;
        let mut r = RECT::default();
        // SAFETY: a plain query into `r`.
        unsafe { GetWindowRect(hwnd, &mut r) }.map_err(|e| e.to_string())?;
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        if w <= 0 || h <= 0 {
            return Err("The window has no size.".into());
        }
        // The whole window at full size first (PrintWindow cannot scale), then shrunk.
        let full = Canvas::new(w, h)?;
        // SAFETY: `full.dc` is a valid memory DC with a bitmap of the window's size.
        let ok = unsafe { PrintWindow(hwnd, full.dc, PRINT_WINDOW_FLAGS(PW_RENDERFULLCONTENT)) };
        if !ok.as_bool() {
            return Err("Windows could not draw the window.".into());
        }
        // Without the invisible resize border around it.
        let visible = window_bounds(hwnd);
        let (x, y) = ((visible.left - r.left).max(0), (visible.top - r.top).max(0));
        let (vw, vh) = ((visible.right - visible.left).min(w - x), (visible.bottom - visible.top).min(h - y));
        shrink(full.dc, x, y, vw.max(1), vh.max(1), max_side)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn pictures_shrink_to_the_long_side_asked_for_and_never_grow() {
        assert_eq!(super::fit(3840, 2160, 2560), (2560, 1440));
        assert_eq!(super::fit(1080, 1920, 640), (360, 640));
        assert_eq!(super::fit(800, 600, 2560), (800, 600));
    }
}

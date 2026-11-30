//! Screenshots (REQUIREMENTS section 3c): ScreenCaptureKit (macOS 14+). `SCShareableContent` lists
//! the displays and the windows on screen, `SCScreenshotManager` takes one picture of a display
//! (without Muesli's windows and the ones asked to leave out) or of one window. The Screen
//! Recording permission is read and asked through Core Graphics' public calls
//! (`CGPreflightScreenCaptureAccess`, `CGRequestScreenCaptureAccess`); the engine checks it before
//! every call here, so ScreenCaptureKit never makes macOS ask by itself.

use std::sync::mpsc;
use std::time::Duration;

use block2::RcBlock;
use muesli_core::ports::{Access, CaptureSource, Frame, Rect, ScreenCapture, SourceKind};
use objc2::rc::Retained;
use objc2::AnyThread;
use objc2_app_kit::NSWorkspace;
use objc2_core_foundation::{CFRetained, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGColorSpace, CGContext, CGImage, CGImageAlphaInfo, CGImageByteOrderInfo, CGMainDisplayID,
    CGPreflightScreenCaptureAccess, CGRequestScreenCaptureAccess,
};
use objc2_foundation::{NSArray, NSError};
use objc2_screen_capture_kit::{SCContentFilter, SCDisplay, SCScreenshotManager, SCShareableContent, SCStreamConfiguration, SCWindow};

/// How long a ScreenCaptureKit call may take before it counts as failed.
const WAIT: Duration = Duration::from_secs(5);

/// Screen Recording, as far as macOS tells: allowed, or not (yet). macOS does not say whether it
/// was refused, so "Allow…" asks again and, when that does not allow it, Settings opens.
pub fn access() -> Access {
    if CGPreflightScreenCaptureAccess() {
        Access::Allowed
    } else {
        Access::NotAsked
    }
}

/// Shows macOS's question (once; after that it only lists Muesli in System Settings).
pub fn request() -> Result<(), String> {
    if CGRequestScreenCaptureAccess() {
        Ok(())
    } else {
        Err("Screen Recording was not allowed.".into())
    }
}

fn describe(error: *mut NSError) -> String {
    unsafe { error.as_ref() }.map(|e| e.localizedDescription().to_string()).unwrap_or_else(|| "ScreenCaptureKit gave no answer.".into())
}

/// The displays and the windows on screen, from ScreenCaptureKit.
fn shareable() -> Result<Retained<SCShareableContent>, String> {
    let (tx, rx) = mpsc::channel::<Result<Retained<SCShareableContent>, String>>();
    let block = RcBlock::new(move |content: *mut SCShareableContent, error: *mut NSError| {
        let result = match unsafe { Retained::retain(content) } {
            Some(content) => Ok(content),
            None => Err(describe(error)),
        };
        let _ = tx.send(result);
    });
    unsafe { SCShareableContent::getShareableContentExcludingDesktopWindows_onScreenWindowsOnly_completionHandler(true, true, &block) };
    rx.recv_timeout(WAIT).map_err(|_| "ScreenCaptureKit did not answer.".to_string())?
}

fn rect(r: CGRect) -> Rect {
    Rect { x: r.origin.x, y: r.origin.y, width: r.size.width, height: r.size.height }
}

fn display_id(d: &SCDisplay) -> String {
    format!("display-{}", unsafe { d.displayID() })
}

fn window_id(w: &SCWindow) -> String {
    format!("window-{}", unsafe { w.windowID() })
}

fn pid_of(w: &SCWindow) -> Option<i32> {
    unsafe { w.owningApplication() }.map(|a| unsafe { a.processID() })
}

/// The `ScreenCapture` adapter.
pub struct MacScreen;

impl ScreenCapture for MacScreen {
    fn sources(&self) -> Result<Vec<CaptureSource>, String> {
        let content = shareable()?;
        let own = std::process::id() as i32;
        let front = NSWorkspace::sharedWorkspace().frontmostApplication().map(|a| a.processIdentifier());
        let displays: Vec<CaptureSource> = unsafe { content.displays() }
            .iter()
            .map(|d| CaptureSource {
                id: display_id(&d),
                kind: SourceKind::Display,
                app: String::new(),
                title: String::new(),
                bounds: rect(unsafe { d.frame() }),
                display: display_id(&d),
                focused: false,
            })
            .collect();
        let mut sources = displays.clone();
        let mut focused_seen = false;
        for w in unsafe { content.windows() }.iter() {
            // Ordinary windows only (layer 0: not the menu bar, the Dock or overlays), never Muesli's.
            if !unsafe { w.isOnScreen() } || unsafe { w.windowLayer() } != 0 || pid_of(&w) == Some(own) {
                continue;
            }
            let bounds = rect(unsafe { w.frame() });
            if bounds.width < 1.0 || bounds.height < 1.0 {
                continue;
            }
            let app = unsafe { w.owningApplication() }.map(|a| unsafe { a.applicationName() }.to_string()).unwrap_or_default();
            let title = unsafe { w.title() }.map(|t| t.to_string()).unwrap_or_default();
            let display = displays.iter().find(|d| d.bounds.contains(&bounds)).map(|d| d.id.clone()).unwrap_or_default();
            let focused = !focused_seen && front.is_some() && pid_of(&w) == front;
            focused_seen |= focused;
            sources.push(CaptureSource { id: window_id(&w), kind: SourceKind::Window, app, title, bounds, display, focused });
        }
        // The display with the focused window, else the main display.
        let focused_display = sources
            .iter()
            .find(|s| s.kind == SourceKind::Window && s.focused)
            .map(|s| s.display.clone())
            .filter(|d| !d.is_empty())
            .unwrap_or_else(|| format!("display-{}", CGMainDisplayID()));
        for s in sources.iter_mut().filter(|s| s.kind == SourceKind::Display) {
            s.focused = s.id == focused_display;
        }
        Ok(sources)
    }

    fn capture(&self, source: &str, exclude: &[String], max_side: u32) -> Result<Frame, String> {
        let content = shareable()?;
        let own = std::process::id() as i32;
        let windows = unsafe { content.windows() };
        let filter = if let Some(display) = unsafe { content.displays() }.iter().find(|d| display_id(d) == source) {
            // Muesli's windows and the ones asked for stay out of the picture.
            let left_out: Vec<Retained<SCWindow>> =
                windows.iter().filter(|w| pid_of(w) == Some(own) || exclude.contains(&window_id(w))).collect();
            let left_out = NSArray::from_retained_slice(&left_out);
            unsafe { SCContentFilter::initWithDisplay_excludingWindows(SCContentFilter::alloc(), &display, &left_out) }
        } else if let Some(window) = windows.iter().find(|w| window_id(w) == source) {
            unsafe { SCContentFilter::initWithDesktopIndependentWindow(SCContentFilter::alloc(), &window) }
        } else {
            return Err(format!("{source} is not on screen"));
        };

        // The picture's size in pixels, scaled down so its long side is at most `max_side`.
        let info = unsafe { SCShareableContent::infoForFilter(&filter) };
        let scale = unsafe { info.pointPixelScale() } as f64;
        let area = unsafe { info.contentRect() };
        let (pw, ph) = (area.size.width * scale, area.size.height * scale);
        let fit = (max_side as f64 / pw.max(ph).max(1.0)).min(1.0);
        let (w, h) = (((pw * fit).round() as usize).max(1), ((ph * fit).round() as usize).max(1));
        let config = unsafe { SCStreamConfiguration::new() };
        unsafe {
            config.setWidth(w);
            config.setHeight(h);
            config.setShowsCursor(false);
            config.setIgnoreShadowsSingleWindow(true);
        }

        let (tx, rx) = mpsc::channel::<Result<CFRetained<CGImage>, String>>();
        let block = RcBlock::new(move |image: *mut CGImage, error: *mut NSError| {
            let result = match std::ptr::NonNull::new(image) {
                Some(image) => Ok(unsafe { CFRetained::retain(image) }),
                None => Err(describe(error)),
            };
            let _ = tx.send(result);
        });
        unsafe { SCScreenshotManager::captureImageWithFilter_configuration_completionHandler(&filter, &config, Some(&block)) };
        let image = rx.recv_timeout(WAIT).map_err(|_| "ScreenCaptureKit did not answer.".to_string())??;
        rgba(&image)
    }
}

/// The pixels of a picture as RGBA, drawn into a bitmap of the same size.
fn rgba(image: &CGImage) -> Result<Frame, String> {
    let (w, h) = (CGImage::width(Some(image)), CGImage::height(Some(image)));
    if w == 0 || h == 0 {
        return Err("The screenshot is empty.".into());
    }
    let mut pixels = vec![0u8; w * h * 4];
    let space = CGColorSpace::new_device_rgb().ok_or("No RGB colour space.")?;
    let context = unsafe {
        CGBitmapContextCreate(
            pixels.as_mut_ptr().cast(),
            w,
            h,
            8,
            w * 4,
            Some(&space),
            CGImageAlphaInfo::PremultipliedLast.0 | CGImageByteOrderInfo::Order32Big.0,
        )
    }
    .ok_or("Could not draw the screenshot.")?;
    CGContext::draw_image(
        Some(&context),
        CGRect { origin: CGPoint { x: 0.0, y: 0.0 }, size: CGSize { width: w as f64, height: h as f64 } },
        Some(image),
    );
    drop(context);
    for px in pixels.as_chunks_mut::<4>().0 {
        px[3] = 255; // a screen has no transparency
    }
    Ok(Frame { width: w as u32, height: h as u32, rgba: pixels })
}

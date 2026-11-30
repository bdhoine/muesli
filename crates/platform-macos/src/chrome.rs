//! Window chrome: how tall macOS draws a window's title bar, so the page's strip under it (title
//! bar style Overlay) lines up with the traffic lights and the title. It differs between macOS
//! versions (28 pt up to macOS 15, 32 pt on macOS 26).

use objc2_app_kit::NSWindow;

/// The title bar's height in points: the window's frame minus the area its content can use
/// without the title bar over it. `None` for a window without one.
///
/// # Safety
/// `ns_window` is a live `NSWindow`, and this runs on the main thread.
pub unsafe fn title_bar_height(ns_window: *mut std::ffi::c_void) -> Option<f64> {
    let window = unsafe { ns_window.cast::<NSWindow>().as_ref() }?;
    let height = window.frame().size.height - window.contentLayoutRect().size.height;
    (height > 0.0 && height < 100.0).then_some(height)
}

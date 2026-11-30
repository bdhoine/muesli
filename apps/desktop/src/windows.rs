//! Muesli's windows. One page (`ui/index.html`) shows whichever view the window's label names.

use muesli_engine::Window;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

/// Opens (or focuses) a window.
pub fn show(handle: &AppHandle, window: Window) {
    let label = window.label();
    if window != Window::Prompt {
        dock(handle, true);
    }
    if let Some(existing) = handle.get_webview_window(label) {
        let _ = existing.show();
        let _ = existing.set_focus();
        return;
    }
    let (title, width, height) = match window {
        Window::Main => ("Muesli", 1080.0, 720.0),
        Window::Settings => ("Settings", 760.0, 820.0),
        Window::Setup => ("Welcome to Muesli", 720.0, 640.0),
        Window::Prompt => ("Muesli", 380.0, 150.0),
    };
    let mut builder = WebviewWindowBuilder::new(handle, label, WebviewUrl::App("index.html".into())).title(title).inner_size(width, height);
    match window {
        Window::Prompt => {
            builder = builder.decorations(false).always_on_top(true).resizable(false).skip_taskbar(true).focused(false);
            if let Ok(Some(monitor)) = handle.primary_monitor() {
                let screen = monitor.size().to_logical::<f64>(monitor.scale_factor());
                builder = builder.position(screen.width - width - 20.0, 48.0);
            }
        }
        Window::Setup => builder = builder.resizable(false).center(),
        Window::Settings => builder = builder.min_inner_size(520.0, 480.0).center(),
        Window::Main => builder = builder.min_inner_size(720.0, 440.0).center(),
    }
    // macOS: the title bar takes the window's colour (the page draws a strip as tall under it), as
    // in the design. The prompt has no title bar.
    #[cfg(target_os = "macos")]
    if window != Window::Prompt {
        builder = builder.title_bar_style(tauri::TitleBarStyle::Overlay);
    }
    if let Ok(w) = builder.build() {
        if window != Window::Prompt {
            let webview: &tauri::Webview = w.as_ref();
            tint(webview.window());
        }
        let _ = w.set_focus();
    }
}

/// macOS: the height of the window's title bar, measured on the window (it differs between macOS
/// versions); 0 elsewhere.
pub fn title_bar_height(window: &tauri::WebviewWindow) -> f64 {
    #[cfg(target_os = "macos")]
    {
        let (tx, rx) = std::sync::mpsc::channel();
        let ns = window.ns_window().map(|p| p as usize);
        let _ = window.run_on_main_thread(move || {
            // SAFETY: the window's own NSWindow, on the main thread.
            let height = ns.ok().and_then(|p| unsafe { muesli_platform_macos::chrome::title_bar_height(p as *mut std::ffi::c_void) });
            let _ = tx.send(height);
        });
        rx.recv_timeout(std::time::Duration::from_secs(2)).ok().flatten().unwrap_or(28.0)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = window;
        0.0
    }
}

/// Windows: the title bar takes the window's colour (milk, or dark roast in dark mode), as on
/// macOS. Called when a window opens and when the theme changes. Elsewhere nothing to do.
pub fn tint(window: tauri::Window) {
    #[cfg(windows)]
    if window.label() != Window::Prompt.label() {
        if let Ok(hwnd) = window.hwnd() {
            let dark = window.theme().is_ok_and(|t| t == tauri::Theme::Dark);
            muesli_platform_windows::chrome::tint_title_bar(hwnd.0, dark);
        }
    }
    #[cfg(not(windows))]
    let _ = window;
}

pub fn close(handle: &AppHandle, window: Window) {
    if let Some(w) = handle.get_webview_window(window.label()) {
        let _ = w.close();
    }
}

/// macOS: Muesli has a Dock icon only while one of its windows is open (the small prompt window
/// does not count). Elsewhere nothing to do.
pub fn dock(handle: &AppHandle, visible: bool) {
    #[cfg(target_os = "macos")]
    {
        let policy = if visible { tauri::ActivationPolicy::Regular } else { tauri::ActivationPolicy::Accessory };
        let _ = handle.set_activation_policy(policy);
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (handle, visible);
}

/// After a window closed: hide the Dock icon when no real window is left.
pub fn closed(handle: &AppHandle, label: &str) {
    let others = handle.webview_windows().into_keys().filter(|l| l != label && l != Window::Prompt.label()).count();
    if others == 0 {
        dock(handle, false);
    }
}

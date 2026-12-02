//! The Tauri shell: picks the adapters for this OS, runs the engine, draws the tray and the
//! windows. Everything Muesli decides is in `muesli-engine`; keep this thin.

mod host;
mod shots;
mod speech;
mod tray;
mod updater;
mod windows;

use std::sync::Arc;
use std::time::Duration;

use muesli_core::ports::{Platform, Tray};
use muesli_core::{languages, Paths};
use muesli_engine::{Engine, Intent, Options, Window};
use tauri::{DragDropEvent, Manager, RunEvent, State, WindowEvent};

use crate::host::TauriHost;

/// The adapters for this OS; the shell draws the tray.
fn platform(tray: Arc<dyn Tray>) -> Platform {
    #[cfg(target_os = "macos")]
    return muesli_platform_macos::platform(tray);
    #[cfg(windows)]
    return muesli_platform_windows::platform(tray);
    // Linux, for development only: real folders and clock, fakes for audio, detection,
    // notifications and permissions.
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let root = std::env::temp_dir().join("muesli-dev");
        let mut p = muesli_platform_fake::FakePlatform::new(&root).platform();
        p.clock = Arc::new(muesli_platform_common::SystemClock);
        p.paths = Arc::new(muesli_platform_common::SystemPaths);
        p.tray = tray;
        p
    }
}

type Shared<'a> = State<'a, Arc<Engine>>;

/// A window's view state. The page knows which window it is from its label.
#[tauri::command]
fn view(engine: Shared, window: String) -> serde_json::Value {
    Window::from_label(&window).map(|w| engine.view(w)).unwrap_or(serde_json::Value::Null)
}

/// How tall macOS draws this window's title bar, for the strip the page draws under it; 0 where
/// the page draws none (Windows, Linux).
#[tauri::command]
fn title_bar_height(window: tauri::WebviewWindow) -> f64 {
    windows::title_bar_height(&window)
}

/// What a window asks the engine to do.
#[tauri::command]
fn intent(engine: Shared, intent: Intent) {
    let engine = engine.inner().clone();
    // Intents may wait on files or threads; never on the UI thread.
    std::thread::spawn(move || engine.intent(intent));
}

/// The open control channel; dropping it closes it.
#[derive(Default)]
struct ChannelHolder(std::sync::Mutex<Option<muesli_channel::Listener>>);

pub fn run() {
    let tray = Arc::new(tray::TauriTray::default());
    let host = Arc::new(TauriHost::default());
    let platform = platform(tray.clone());
    let speech = Arc::new(speech::WhisperSpeech::new(Paths::from_platform(&*platform.paths)));
    let context = tauri::generate_context!();
    // Release builds made with tauri.release.conf.json carry the updater's settings; debug builds
    // and builds without them never check for updates.
    let updates = !cfg!(debug_assertions) && context.config().plugins.0.contains_key("updater");
    let updater = Arc::new(updater::TauriUpdater::default());
    let mut options = Options::new(languages::system_defaults());
    if updates {
        options = options.with_updater(updater.clone());
    }
    let engine = Engine::new(platform, speech, host.clone(), options);

    let for_setup = (engine.clone(), host.clone());
    let for_second = engine.clone();
    let for_drops = engine.clone();
    let for_shots = engine.clone();
    let for_keys = engine.clone();
    let mut builder = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(move |_, _, _| for_second.intent(Intent::OpenMuesli)))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        // The screenshot keys (registered by the engine through the host while transcribing).
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(move |_, _, event| {
                    if event.state == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                        let engine = for_keys.clone();
                        std::thread::spawn(move || engine.intent(Intent::TakeScreenshot));
                    }
                })
                .build(),
        )
        // Screenshots shown in Muesli's windows: `muesli-shot://localhost/<meeting id>/<file>`.
        .register_uri_scheme_protocol("muesli-shot", move |_, request| shots::serve(&for_shots, request));
    if updates {
        builder = builder.plugin(tauri_plugin_updater::Builder::new().build());
    }
    builder
        .manage(engine.clone())
        .manage(ChannelHolder::default())
        .invoke_handler(tauri::generate_handler![view, intent, title_bar_height])
        // Audio files dropped on Muesli's window are transcribed, like files dropped on the
        // menu bar icon (macOS). Windows' tray icons cannot take drops; see docs/PLATFORMS.md.
        .on_window_event(move |window, event| match event {
            WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) => {
                let (engine, paths) = (for_drops.clone(), paths.clone());
                std::thread::spawn(move || engine.intent(Intent::TranscribeFiles { paths }));
            }
            WindowEvent::Destroyed => windows::closed(window.app_handle(), window.label()),
            WindowEvent::ThemeChanged(_) => windows::tint(window.clone()),
            _ => {}
        })
        .setup(move |app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory); // menu bar only, no Dock icon
            let (engine, host) = for_setup;
            host.attach(app.handle(), &engine);
            updater.attach(app.handle());
            tray.attach(app.handle(), host.clone())?;
            // A start by a person opens the main window (or setup, until it is done); the start at
            // login does not.
            #[cfg(target_os = "macos")]
            engine.start_with(!muesli_platform_macos::launch::launched_at_login());
            #[cfg(windows)]
            engine.start_with(!muesli_platform_windows::launch::launched_at_login());
            #[cfg(not(any(target_os = "macos", windows)))]
            engine.start_with(true);
            // The channel for the `muesli` command (ADR 0017): the engine answers, this only carries bytes.
            let for_channel = engine.clone();
            match muesli_channel::listen(&engine.paths().control_channel(), Arc::new(move |line, out| for_channel.serve_line(line, out))) {
                Ok(listener) => {
                    *app.state::<ChannelHolder>().0.lock().unwrap() = Some(listener);
                }
                Err(e) => eprintln!("Muesli: the terminal channel is not available: {e}"),
            }
            let ticking = engine.clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_secs(1));
                ticking.tick();
            });
            Ok(())
        })
        .build(context)
        .expect("error while building Muesli")
        .run(move |handle, event| match event {
            // Closing the last window must not quit a tray app.
            RunEvent::ExitRequested { api, code: None, .. } => api.prevent_exit(),
            RunEvent::Exit => {
                engine.shutdown();
                handle.state::<ChannelHolder>().0.lock().unwrap().take(); // closes the channel
            }
            // macOS: opening Muesli again while it runs (Applications, Spotlight, the Dock icon)
            // opens the main window, unless a window is open already.
            #[cfg(target_os = "macos")]
            RunEvent::Reopen { has_visible_windows: false, .. } => {
                let engine = engine.clone();
                std::thread::spawn(move || engine.intent(Intent::OpenMuesli));
            }
            _ => {}
        });
}

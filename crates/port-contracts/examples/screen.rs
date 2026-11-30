//! Prints what the native `ScreenCapture` adapter sees, and what `share::choose` would capture,
//! so the Teams names in `crates/core/src/share.rs` can be checked during a real call.
//!
//!   cargo run -p muesli-port-contracts --example screen            # list, and the target
//!   cargo run -p muesli-port-contracts --example screen -- <dir>   # also save each display and the target as .ppm
//!
//! On a Mac the terminal needs Screen Recording (System Settings) for window titles.

#[cfg(any(target_os = "macos", windows))]
fn main() {
    use std::sync::Arc;

    use muesli_core::ports::{ScreenCapture, SourceKind};
    use muesli_platform_fake::FakeTray;

    #[cfg(target_os = "macos")]
    let platform = muesli_platform_macos::platform(Arc::new(FakeTray::default()));
    #[cfg(windows)]
    let platform = muesli_platform_windows::platform(Arc::new(FakeTray::default()));
    let screen: &dyn ScreenCapture = &*platform.screen;

    let sources = screen.sources().expect("listing the screen");
    for s in &sources {
        let kind = if s.kind == SourceKind::Display { "display" } else { "window " };
        let focus = if s.focused { " (focused)" } else { "" };
        println!(
            "{kind} {:<12} app={:<24} title={:?} on {} at {:.0},{:.0} {:.0}x{:.0}{focus}",
            s.id, s.app, s.title, s.display, s.bounds.x, s.bounds.y, s.bounds.width, s.bounds.height
        );
    }
    let target = muesli_core::share::choose(&sources);
    println!("\nshare::choose → {target:?}");

    let Some(dir) = std::env::args().nth(1) else { return };
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).expect("making the folder");
    let save = |name: &str, id: &str, exclude: &[String]| {
        let started = std::time::Instant::now();
        match screen.capture(id, exclude, 1280) {
            Ok(frame) => {
                let path = dir.join(format!("{name}.ppm"));
                let mut ppm = format!("P6 {} {} 255\n", frame.width, frame.height).into_bytes();
                for &[r, g, b, _] in frame.rgba.as_chunks::<4>().0 {
                    ppm.extend_from_slice(&[r, g, b]);
                }
                std::fs::write(&path, ppm).expect("writing the picture");
                println!("{name}: {}x{} in {:?} → {}", frame.width, frame.height, started.elapsed(), path.display());
            }
            Err(e) => println!("{name}: {e}"),
        }
    };
    for s in sources.iter().filter(|s| s.kind == SourceKind::Display) {
        save(&format!("display-{}", s.id.replace(|c: char| !c.is_ascii_alphanumeric(), "_")), &s.id, &[]);
    }
    if let Some(t) = target {
        save("target", &t.source, &t.exclude);
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
fn main() {
    eprintln!("Runs on macOS and Windows only: Linux has no native screen adapter.");
}

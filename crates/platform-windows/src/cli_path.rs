//! The `muesli` command on Windows: the folder of the bundled `muesli.exe` in the user's `Path`
//! (`HKCU\Environment`), then a `WM_SETTINGCHANGE` broadcast so new terminals see it. Remove takes
//! out exactly that entry. The folder is inside the app, so the entry survives updates.

use std::path::Path;

use muesli_core::ports::{CliInstaller, CliState};
use muesli_platform_common::cli_path::{add_entry, has_entry, remove_entry};
use windows::core::w;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE};

const ENVIRONMENT: &str = "Environment";

pub struct UserPath;

fn folder_of(binary: &Path) -> String {
    binary.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()
}

fn read() -> String {
    windows_registry::CURRENT_USER.open(ENVIRONMENT).and_then(|k| k.get_string("Path")).unwrap_or_default()
}

fn write(path: &str) -> Result<(), String> {
    let key = windows_registry::CURRENT_USER.create(ENVIRONMENT).map_err(|e| e.to_string())?;
    key.set_expand_string("Path", path).map_err(|e| e.to_string())?;
    broadcast();
    Ok(())
}

/// Tells running programs (Explorer, so the terminals it opens) that the environment changed.
fn broadcast() {
    let mut result = 0usize;
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(w!("Environment").as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            2000,
            Some(&mut result),
        );
    }
}

impl CliInstaller for UserPath {
    fn state(&self, binary: &Path) -> CliState {
        if has_entry(&read(), &folder_of(binary)) {
            CliState::Installed
        } else {
            CliState::NotInstalled
        }
    }

    fn install(&self, binary: &Path) -> Result<(), String> {
        let (path, folder) = (read(), folder_of(binary));
        if has_entry(&path, &folder) {
            return Ok(());
        }
        write(&add_entry(&path, &folder))
    }

    fn remove(&self, binary: &Path) -> Result<(), String> {
        let (path, folder) = (read(), folder_of(binary));
        if !has_entry(&path, &folder) {
            return Ok(());
        }
        write(&remove_entry(&path, &folder))
    }
}

//! Opening a file with the app Windows knows for it.

use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows::core::PCWSTR;
use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

/// `false` when Windows could not open the file: no app is registered for its type, or the one
/// that is no longer exists. `SEE_MASK_FLAG_NO_UI` keeps Windows' error box ("Application not
/// found") away, so the caller can explain what to do instead.
pub fn open_file(path: &Path) -> bool {
    let file: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC,
        lpFile: PCWSTR(file.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: `info` has its size set, and `file` is null-terminated and outlives the call.
    unsafe { ShellExecuteExW(&mut info) }.is_ok()
}

//! The channel as a named pipe: only the current user can open it (a DACL granting access to the
//! user's SID alone) and remote clients are refused (`PIPE_REJECT_REMOTE_CLIENTS`).

use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::io::FromRawHandle;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use windows::core::{HSTRING, PWSTR};
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_PIPE_CONNECTED, HANDLE, INVALID_HANDLE_VALUE};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{GetTokenInformation, TokenUser, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER};
use windows::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

use crate::{serve_connection, Handler, Stream};

pub struct Listener {
    name: String,
    closed: Arc<AtomicBool>,
}

/// "D:P(A;;GA;;;<the user's SID>)": a protected DACL with one entry, generic all for this user.
fn user_only_descriptor() -> io::Result<String> {
    let fail = |e: windows::core::Error| io::Error::other(e.to_string());
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).map_err(fail)?;
        let mut size = 0u32;
        let _ = GetTokenInformation(token, TokenUser, None, 0, &mut size); // asks for the size
        let mut buffer = vec![0u8; size as usize];
        let got = GetTokenInformation(token, TokenUser, Some(buffer.as_mut_ptr().cast()), size, &mut size);
        let _ = CloseHandle(token);
        got.map_err(fail)?;
        let user = &*(buffer.as_ptr() as *const TOKEN_USER);
        let mut text = PWSTR::null();
        ConvertSidToStringSidW(user.User.Sid, &mut text).map_err(fail)?;
        let sid = text.to_string().map_err(|e| io::Error::other(e.to_string()))?; // the string is freed with the process
        Ok(format!("D:P(A;;GA;;;{sid})"))
    }
}

/// One instance of the pipe, ready for one client.
fn instance(name: &str, first: bool, sddl: &str) -> io::Result<HANDLE> {
    let fail = |e: windows::core::Error| io::Error::other(e.to_string());
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(&HSTRING::from(sddl), SDDL_REVISION_1, &mut descriptor, None).map_err(fail)?;
        let attributes = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor.0,
            bInheritHandle: false.into(),
        };
        let mut open = PIPE_ACCESS_DUPLEX;
        if first {
            open |= FILE_FLAG_FIRST_PIPE_INSTANCE; // fails when another app already has the pipe
        }
        let handle = CreateNamedPipeW(
            &HSTRING::from(name),
            open,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            PIPE_UNLIMITED_INSTANCES,
            64 * 1024,
            64 * 1024,
            0,
            Some(&attributes),
        );
        if handle == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        Ok(handle)
    }
}

pub fn listen(channel: &str, handler: Handler) -> io::Result<Listener> {
    let sddl = user_only_descriptor()?;
    let name = channel.to_string();
    let first = instance(&name, true, &sddl)?;
    let closed = Arc::new(AtomicBool::new(false));
    let (flag, pipe) = (closed.clone(), name.clone());
    let owned = SendHandle(first);
    std::thread::spawn(move || {
        let owned = owned; // capture the whole wrapper, not just its raw-pointer field
        let mut current = owned.0;
        loop {
            let connected = unsafe { ConnectNamedPipe(current, None) };
            let ok = connected.is_ok() || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED;
            if flag.load(Ordering::SeqCst) {
                unsafe {
                    let _ = CloseHandle(current);
                }
                return;
            }
            // The next client gets a new instance while this one is served.
            let following = instance(&pipe, false, &sddl);
            if ok {
                let file = unsafe { File::from_raw_handle(current.0) };
                let handler = handler.clone();
                std::thread::spawn(move || {
                    if let Ok(reader) = file.try_clone() {
                        serve_connection(&handler, reader, file);
                    }
                });
            } else {
                unsafe {
                    let _ = CloseHandle(current);
                }
            }
            match following {
                Ok(handle) => current = handle,
                Err(_) => return,
            }
        }
    });
    Ok(Listener { name, closed })
}

struct SendHandle(HANDLE);
unsafe impl Send for SendHandle {}

impl Drop for Listener {
    fn drop(&mut self) {
        self.closed.store(true, Ordering::SeqCst);
        let _ = OpenOptions::new().read(true).write(true).open(&self.name); // wakes the waiting ConnectNamedPipe
    }
}

pub fn connect(channel: &str) -> io::Result<Box<dyn Stream>> {
    Ok(Box::new(OpenOptions::new().read(true).write(true).open(channel)?))
}

use std::io;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;

use crate::{serve_connection, Handler, Stream};

pub struct Listener {
    path: PathBuf,
    // Closing the file descriptor is what ends the accept thread: it checks `closed`.
    closed: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

pub fn listen(channel: &str, handler: Handler) -> io::Result<Listener> {
    let path = PathBuf::from(channel);
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    if path.symlink_metadata().is_ok() {
        if UnixStream::connect(&path).is_ok() {
            return Err(io::Error::new(io::ErrorKind::AddrInUse, "Muesli is already running."));
        }
        std::fs::remove_file(&path)?; // left by an app that crashed
    }
    // Created private from the start: bound inside a folder only this user can enter (tempfile
    // makes it 0700), made 0600 there, then moved into place, so no other user can connect between
    // bind and chmod. Not with umask: that is process-wide, and folders other threads create in the
    // meantime would be made unusable.
    let folder = path.parent().filter(|f| !f.as_os_str().is_empty()).unwrap_or(std::path::Path::new("."));
    let private = tempfile::Builder::new().prefix(".s").tempdir_in(folder)?;
    let staged = private.path().join("s");
    let listener = UnixListener::bind(&staged)?;
    std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o600))?;
    std::fs::rename(&staged, &path)?;
    drop(private);
    let closed = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let flag = closed.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            if flag.load(std::sync::atomic::Ordering::SeqCst) {
                break;
            }
            let Ok(stream) = stream else { continue };
            let handler = handler.clone();
            std::thread::spawn(move || {
                if let Ok(reader) = stream.try_clone() {
                    serve_connection(&handler, reader, stream);
                }
            });
        }
    });
    Ok(Listener { path, closed })
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.closed.store(true, std::sync::atomic::Ordering::SeqCst);
        let _ = std::fs::remove_file(&self.path);
        let _ = UnixStream::connect(&self.path); // no-op once the file is gone; the thread ends with the process
    }
}

pub fn connect(channel: &str) -> io::Result<Box<dyn Stream>> {
    Ok(Box::new(UnixStream::connect(channel)?))
}

//! The local control channel between the `muesli` command and the app (ADR 0017).
//!
//! A Unix domain socket in the support folder (macOS, mode `0600`) or a named pipe only the current
//! user can open (Windows, refusing remote clients). Never a TCP or UDP port. The channel carries
//! lines: one request line per connection, answered by one or more lines until the app closes the
//! connection. What the lines mean is the engine's business (`Engine::serve_line`).

use std::io::{self, BufRead, BufReader, Read, Write};
use std::sync::Arc;

#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows_pipe;

#[cfg(unix)]
use unix as os;
#[cfg(windows)]
use windows_pipe as os;

/// Answers one request line by writing lines to `out`, which says `false` once the other side has gone.
pub type Handler = Arc<dyn Fn(&str, &mut dyn FnMut(String) -> bool) + Send + Sync>;

/// A connection, either way round.
pub trait Stream: Read + Write + Send {}
impl<T: Read + Write + Send> Stream for T {}

/// Listens until dropped; dropping closes the channel (and removes the socket file).
pub struct Listener {
    _inner: os::Listener,
}

/// Opens the channel and answers connections on background threads. A stale socket left by a
/// crashed app is replaced; a channel another running app answers on is an error.
pub fn listen(channel: &str, handler: Handler) -> io::Result<Listener> {
    Ok(Listener { _inner: os::listen(channel, handler)? })
}

/// Connects to the app. `NotFound` / `ConnectionRefused` mean it is not running.
pub fn connect(channel: &str) -> io::Result<Box<dyn Stream>> {
    os::connect(channel)
}

/// One connection: reads the request line, hands it to the handler, and ends when the handler does.
pub(crate) fn serve_connection(handler: &Handler, reader: impl Read, mut writer: impl Write) {
    let mut line = String::new();
    // A request is one short line; never read more than a megabyte of anything.
    if BufReader::new(reader.take(1 << 20)).read_line(&mut line).is_err() || line.trim().is_empty() {
        return;
    }
    handler(line.trim(), &mut |reply| {
        writer.write_all(reply.as_bytes()).and_then(|_| writer.write_all(b"\n")).and_then(|_| writer.flush()).is_ok()
    });
}

/// Sends one request line and reads reply lines, giving each to `on_line` until the app is done or
/// `on_line` says `false`.
pub fn request(channel: &str, line: &str, mut on_line: impl FnMut(&str) -> bool) -> io::Result<()> {
    let mut stream = connect(channel)?;
    stream.write_all(line.as_bytes())?;
    stream.write_all(b"\n")?;
    stream.flush()?;
    let mut reader = BufReader::new(stream);
    let mut reply = String::new();
    loop {
        reply.clear();
        if reader.read_line(&mut reply)? == 0 {
            return Ok(());
        }
        if !on_line(reply.trim_end()) {
            return Ok(());
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    fn echo() -> Handler {
        Arc::new(|line, out| {
            for i in 0..3 {
                if !out(format!("{line} {i}")) {
                    return;
                }
            }
        })
    }

    #[test]
    fn a_request_gets_its_lines_and_the_socket_is_private() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("muesli.sock").to_string_lossy().into_owned();
        let _listener = listen(&path, echo()).unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        let names: Vec<String> =
            std::fs::read_dir(dir.path()).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["muesli.sock"], "no staging folder left behind");
        // The process's umask is never touched: a folder made now is as usable as any other.
        let made = dir.path().join("made");
        std::fs::create_dir(&made).unwrap();
        std::fs::write(made.join("f"), "x").unwrap();
        let mut lines = Vec::new();
        request(&path, "hi", |l| {
            lines.push(l.to_string());
            true
        })
        .unwrap();
        assert_eq!(lines, ["hi 0", "hi 1", "hi 2"]);
        let mut first = Vec::new();
        request(&path, "again", |l| {
            first.push(l.to_string());
            false
        })
        .unwrap();
        assert_eq!(first, ["again 0"], "the reader may leave at any time");
    }

    #[test]
    fn a_stale_socket_is_replaced_and_a_live_one_is_not() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("muesli.sock").to_string_lossy().into_owned();
        // A crashed app left its socket file behind: nobody answers on it.
        drop(std::os::unix::net::UnixListener::bind(&path).unwrap());
        assert!(std::path::Path::new(&path).exists());
        let listener = listen(&path, echo()).expect("replaces the stale socket");
        assert!(listen(&path, echo()).is_err(), "another app is listening");
        drop(listener);
        assert!(!std::path::Path::new(&path).exists(), "closing removes the socket");
        assert!(connect(&path).is_err());
    }
}

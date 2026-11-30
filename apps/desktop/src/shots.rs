//! The `muesli-shot:` protocol: Muesli's windows load a meeting's screenshots from it (the bridge
//! turns the view's "shots/<meeting id>/<file>" into `muesli-shot://localhost/<id>%2F<file>`, or
//! `http://muesli-shot.localhost/…` on Windows). Only files in a meeting's screenshots folder in
//! the support folder are served.

use std::sync::Arc;

use muesli_core::store::MeetingStore;
use muesli_engine::Engine;
use tauri::http::{Request, Response, StatusCode};

/// `%2F` and friends back to their characters.
fn decode(path: &str) -> String {
    let bytes = path.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(b) = u8::from_str_radix(&path[i + 1..i + 3], 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Letters, digits, dashes and one dot: an id or a file name, never a way out of the folder.
fn safe(part: &str) -> bool {
    !part.is_empty() && part != ".." && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
}

pub fn serve(engine: &Arc<Engine>, request: Request<Vec<u8>>) -> Response<Vec<u8>> {
    let path = decode(request.uri().path().trim_start_matches('/'));
    let not_found = || Response::builder().status(StatusCode::NOT_FOUND).body(Vec::new()).unwrap_or_default();
    let Some((id, file)) = path.split_once('/') else { return not_found() };
    if !safe(id) || !safe(file) || !file.ends_with(".jpg") {
        return not_found();
    }
    let paths = engine.paths();
    let Some(dir) = MeetingStore::new(&paths).screenshots_dir(id) else { return not_found() };
    match std::fs::read(dir.join(file)) {
        Ok(bytes) => Response::builder()
            .header("Content-Type", "image/jpeg")
            .header("Cache-Control", "no-store")
            .body(bytes)
            .unwrap_or_else(|_| not_found()),
        Err(_) => not_found(),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn decodes_the_slash_and_refuses_ways_out() {
        assert_eq!(super::decode("ABC-1%2F003.jpg"), "ABC-1/003.jpg");
        assert_eq!(super::decode("100%"), "100%");
        assert!(super::safe("003.jpg") && super::safe("ABC-1"));
        assert!(!super::safe("..") && !super::safe("a/b") && !super::safe(""));
    }
}

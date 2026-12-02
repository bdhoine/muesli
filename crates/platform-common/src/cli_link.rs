//! The `muesli` command as a symlink (macOS): `~/.local/bin/muesli` → the executable inside the
//! app. No admin rights; the link points into the app, so it survives updates.

use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use muesli_core::ports::{CliInstaller, CliState};

/// Checks whether a folder is on the PATH of a new terminal.
pub type OnPath = Box<dyn Fn(&Path) -> bool + Send + Sync>;

pub struct SymlinkInstaller {
    folder: PathBuf,
    on_path: OnPath,
}

impl SymlinkInstaller {
    /// `~/.local/bin`, checked against `on_path`.
    pub fn in_home(on_path: OnPath) -> Self {
        let folder = dirs::home_dir().unwrap_or_else(|| PathBuf::from(".")).join(".local").join("bin");
        Self::new(folder, on_path)
    }

    pub fn new(folder: PathBuf, on_path: OnPath) -> Self {
        Self { folder, on_path }
    }

    pub fn link(&self) -> PathBuf {
        self.folder.join("muesli")
    }

    /// Whether the link is Muesli's own: a symlink to `binary`.
    fn ours(&self, binary: &Path) -> bool {
        std::fs::read_link(self.link()).is_ok_and(|target| target == binary)
    }

    fn occupied(&self) -> bool {
        self.link().symlink_metadata().is_ok()
    }
}

impl CliInstaller for SymlinkInstaller {
    fn state(&self, binary: &Path) -> CliState {
        if !self.occupied() {
            CliState::NotInstalled
        } else if !self.ours(binary) {
            CliState::Taken { path: self.link().to_string_lossy().into_owned() }
        } else if (self.on_path)(&self.folder) {
            CliState::Installed
        } else {
            CliState::NotOnPath { folder: self.folder.to_string_lossy().into_owned() }
        }
    }

    fn install(&self, binary: &Path) -> Result<(), String> {
        if self.ours(binary) {
            return Ok(());
        }
        if self.occupied() {
            return Err(format!("{} already exists and is not Muesli's, so it was left alone.", self.link().display()));
        }
        std::fs::create_dir_all(&self.folder).map_err(|e| format!("Could not create {}: {e}", self.folder.display()))?;
        symlink(binary, self.link()).map_err(|e| format!("Could not create {}: {e}", self.link().display()))
    }

    fn remove(&self, binary: &Path) -> Result<(), String> {
        if self.ours(binary) {
            std::fs::remove_file(self.link()).map_err(|e| format!("Could not remove {}: {e}", self.link().display()))?;
        }
        Ok(())
    }
}

/// Whether `folder` is in the `PATH` of this process.
pub fn in_process_path(folder: &Path) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d == folder))
}

/// Whether `folder` is on the PATH of a new terminal: a Finder-launched app has a bare PATH, so
/// ask the user's login shell too (no prompt, no stdin, gives up after 3 seconds).
pub fn in_login_shell_path(folder: &Path) -> bool {
    if in_process_path(folder) {
        return true;
    }
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let out = std::process::Command::new(shell)
            .args(["-l", "-i", "-c", "printf %s \"$PATH\""])
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output();
        let _ = tx.send(out);
    });
    match rx.recv_timeout(std::time::Duration::from_secs(3)) {
        Ok(Ok(out)) => {
            let path = String::from_utf8_lossy(&out.stdout).into_owned();
            std::env::split_paths(path.trim()).any(|d| d == folder)
        }
        _ => false,
    }
}

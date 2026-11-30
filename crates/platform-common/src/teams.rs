//! Is Microsoft Teams running? Asked every few seconds by the meeting detector.

/// Process names that mean Microsoft Teams is running (the table is in `muesli_core::share`, which
/// also finds Teams' windows for screenshots).
pub fn is_teams_process(name: &str) -> bool {
    muesli_core::share::is_teams_app(name)
}

/// Looks for a running Teams process. Keeps its process table between calls and refreshes only
/// what it needs (names).
pub struct ProcessScanner {
    system: Option<sysinfo::System>,
}

impl ProcessScanner {
    pub fn new() -> Self {
        Self { system: sysinfo::System::new().ok() }
    }

    pub fn teams_running(&mut self) -> bool {
        use sysinfo::{ProcessRefreshKind, ProcessesToUpdate};
        let Some(system) = self.system.as_mut() else { return false };
        system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
        system.processes().values().any(|p| is_teams_process(&p.name().to_string_lossy()))
    }
}

impl Default for ProcessScanner {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_teams_process_names() {
        assert!(is_teams_process("ms-teams.exe"));
        assert!(is_teams_process("Microsoft Teams"));
        assert!(!is_teams_process("zoom.us"));
    }
}

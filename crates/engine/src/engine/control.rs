//! What the `muesli` command can ask of the app (REQUIREMENTS section 3d, ADRs 0016 and 0017).
//! The shell only carries bytes: a request arrives as a [`Command`], is answered here with the
//! same intents and checks the windows use, and `follow` reads the engine's event log.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration as Wait, Instant};

use muesli_core::control::{version_refusal, Command, Event, Line, Reply, Request, PROTOCOL_VERSION};
use muesli_core::ports::{Access, Permission};
use serde_json::json;

use super::{Activity, Engine, ImportState, Intent};
use crate::views::SwitchText;
use crate::views::{Snippet, TerminalInstall, TerminalView};
use muesli_core::ports::CliState;

pub const MCP_OFF: &str = "AI assistant access is switched off in Muesli. Turn it on in Muesli > Settings > AI Assistants.";
pub const TERMINAL_OFF: &str = "Terminal control is switched off in Muesli. Turn it on in Muesli > Settings > Terminal.";
const NOT_READY: &str = "The speech model is not ready yet. Wait for Muesli to finish downloading it.";

/// How many events the log keeps for followers that fall behind.
const KEEP: usize = 4000;

/// What happened, numbered, so each follower reads from where it joined.
#[derive(Default)]
pub(super) struct EventLog {
    dropped: u64,
    events: VecDeque<Event>,
}

impl EventLog {
    fn head(&self) -> u64 {
        self.dropped + self.events.len() as u64
    }
}

/// How long start waits for the audio to open, and stop for the transcript to be saved.
const START_WAIT: Wait = Wait::from_secs(120);
const STOP_WAIT: Wait = Wait::from_secs(30 * 60);

impl Engine {
    /// Records something a follower may want. Never called with the engine's lock held.
    pub(super) fn emit(&self, event: Event) {
        let mut log = self.events.lock().unwrap_or_else(|e| e.into_inner());
        log.events.push_back(event);
        while log.events.len() > KEEP {
            log.events.pop_front();
            log.dropped += 1;
        }
    }

    fn event_head(&self) -> u64 {
        self.events.lock().unwrap_or_else(|e| e.into_inner()).head()
    }

    fn events_after(&self, cursor: u64) -> (Vec<Event>, u64) {
        let log = self.events.lock().unwrap_or_else(|e| e.into_inner());
        let from = cursor.max(log.dropped);
        let skip = (from - log.dropped) as usize;
        (log.events.iter().skip(skip).cloned().collect(), log.head())
    }

    fn transcribing_now(&self) -> Option<(String, String)> {
        let s = self.lock();
        if s.activity != Activity::Transcribing {
            return None;
        }
        s.session.as_ref().map(|x| {
            let m = x.meeting.lock().unwrap();
            (m.id.clone(), m.title.clone())
        })
    }

    /// One line from the channel in, lines out: the shell only carries these bytes (ADR 0017).
    /// `out` gets each line (without its newline) and says `false` once the other side has gone,
    /// which ends a `follow` (detaching never stops transcribing). Blocks until the answer is done.
    pub fn serve_line(&self, line: &str, out: &mut dyn FnMut(String) -> bool) {
        let mut say = |value: &dyn erased::Json| out(value.json());
        let version = serde_json::from_str::<serde_json::Value>(line).ok().and_then(|v| v.get("v").and_then(|v| v.as_u64()));
        let request = match (version, serde_json::from_str::<Request>(line)) {
            (Some(v), _) if v != u64::from(PROTOCOL_VERSION) => {
                say(&version_refusal(v as u32));
                return;
            }
            (_, Ok(request)) => request,
            _ => {
                say(&Reply::refused("The muesli command sent something Muesli does not understand."));
                return;
            }
        };
        match request.command {
            Command::Follow { once, imports } => match self.follow(once, imports) {
                Err(reply) => {
                    say(&*reply);
                }
                Ok(mut follower) => loop {
                    for event in follower.poll() {
                        if !say(&Line::new(event)) {
                            return;
                        }
                    }
                    if follower.finished() {
                        return;
                    }
                    std::thread::sleep(Wait::from_millis(100));
                },
            },
            command => {
                say(&self.control(command));
            }
        }
    }

    /// Answers one request of the `muesli` command (everything but `follow`).
    pub fn control(&self, command: Command) -> Reply {
        let prefs = self.preferences();
        match command {
            Command::Status if !prefs.mcp_enabled => Reply::refused(MCP_OFF),
            Command::Status => self.control_status(),
            Command::Follow { .. } => Reply::refused("Follow is a stream: use Engine::follow."),
            _ if !prefs.terminal_control => Reply::refused(TERMINAL_OFF),
            Command::Start { title } => self.control_start(title),
            Command::Stop => self.control_stop(),
            Command::Pause => self.control_pause(true),
            Command::Resume => self.control_pause(false),
            Command::Import { paths } => self.control_import(paths),
            Command::Screenshot => match self.screenshot_by_hand() {
                Ok(()) => Reply::ok().with_message("Screenshot taken."),
                Err(why) => Reply::refused(why),
            },
        }
    }

    /// `muesli pause` and `muesli resume`.
    fn control_pause(&self, pause: bool) -> Reply {
        let Some((id, _)) = self.transcribing_now() else { return Reply::refused("Muesli is not transcribing.") };
        if self.is_paused() == pause {
            return Reply::ok().with_message(if pause { "Already paused." } else { "Not paused." }).with_id(id);
        }
        match if pause { self.pause() } else { self.resume() } {
            Ok(()) => Reply::ok().with_message(if pause { "Paused." } else { "Resumed." }).with_id(id),
            Err(why) => Reply::refused(why),
        }
    }

    fn control_status(&self) -> Reply {
        let status = self.app_status();
        let prefs = self.preferences();
        let (waiting, mode) = {
            let s = self.lock();
            (s.imports.iter().filter(|i| matches!(i.state, ImportState::Waiting | ImportState::Running { .. })).count(), prefs.screenshots)
        };
        let live = self.transcribing_now();
        let cli = self.host.cli_path().map(|p| self.platform.cli_installer.state(&p));
        let mut reply = Reply::ok();
        reply.id = live.as_ref().map(|(id, _)| id.clone());
        reply.status = Some(json!({
            "version": self.running_version(),
            "state": status.app_state,
            "transcribing": live.is_some(),
            "paused": self.is_paused(),
            "title": live.map(|(_, title)| title),
            "importsPending": waiting,
            "modelReady": self.model_ready(),
            "mcpEnabled": prefs.mcp_enabled,
            "terminalControl": prefs.terminal_control,
            "screenshots": mode,
            "cli": cli,
            "error": status.error,
        }));
        reply
    }

    /// A sentence for the first permission transcribing needs that is not allowed.
    fn missing_permission(&self) -> Option<String> {
        [(Permission::Microphone, "Microphone"), (Permission::SystemAudio, "System audio")].into_iter().find_map(|(p, name)| {
            let access = self.platform.permissions.status(p);
            (!access.is_granted()).then(|| {
                let how = if access == Access::NotAsked { "Allow it" } else { "Turn it on" };
                format!("Muesli needs the {name} permission. {how} in Muesli > Settings > Permissions.")
            })
        })
    }

    fn control_start(&self, title: Option<String>) -> Reply {
        if let Some((id, _)) = self.transcribing_now() {
            return Reply::ok().with_message("Already transcribing.").with_id(id);
        }
        {
            let mut s = self.lock();
            if matches!(s.activity, Activity::Error(_)) {
                s.activity = Activity::Idle;
            }
            if s.activity == Activity::Starting {
                drop(s);
                return self.wait_for_start();
            }
            if s.activity == Activity::Saving {
                return Reply::refused("Muesli is still saving the last transcript. Try again in a moment.");
            }
            if !s.prefs.onboarding_done {
                return Reply::refused("Finish setting up Muesli first.");
            }
        }
        if !self.model_ready() {
            return Reply::refused(NOT_READY);
        }
        if let Some(why) = self.missing_permission() {
            return Reply::refused(why);
        }
        self.intent(Intent::StartTranscribing { title });
        self.wait_for_start()
    }

    fn wait_for_start(&self) -> Reply {
        let begun = Instant::now();
        loop {
            if let Some((id, _)) = self.transcribing_now() {
                return Reply::ok().with_id(id);
            }
            let activity = self.lock().activity.clone();
            match activity {
                Activity::Error(why) => return Reply::refused(why),
                Activity::Idle => return Reply::refused("Muesli could not start transcribing."),
                _ if begun.elapsed() > START_WAIT => return Reply::refused("Muesli took too long to start transcribing."),
                _ => std::thread::sleep(Wait::from_millis(10)),
            }
        }
    }

    fn control_stop(&self) -> Reply {
        let Some((id, _)) = self.transcribing_now() else {
            return Reply::ok().with_message("Not transcribing.");
        };
        let cursor = self.event_head();
        self.intent(Intent::StopAndSave);
        let begun = Instant::now();
        let mut cursor = cursor;
        loop {
            let (events, next) = self.events_after(cursor);
            cursor = next;
            for event in events {
                if let Event::Stopped { id: stopped, path } = event {
                    if stopped == id {
                        let mut reply = Reply::ok().with_id(id);
                        reply.path = path;
                        return reply;
                    }
                }
            }
            if begun.elapsed() > STOP_WAIT {
                return Reply::ok().with_id(id).with_message("Stopped; the transcript is still being saved.");
            }
            std::thread::sleep(Wait::from_millis(10));
        }
    }

    fn control_import(&self, paths: Vec<PathBuf>) -> Reply {
        if !self.model_ready() {
            return Reply::refused(NOT_READY);
        }
        let mut accepted = Vec::new();
        for path in paths {
            if !path.is_absolute() {
                return Reply::refused(format!("{} is not an absolute path.", path.display()));
            }
            if !path.is_file() {
                return Reply::refused(format!("{} is not a file.", path.display()));
            }
            if !muesli_core::import::is_audio(&path) {
                return Reply::refused(format!("{} is not an audio file Muesli can transcribe.", path.display()));
            }
            accepted.push(path);
        }
        if accepted.is_empty() {
            return Reply::refused("No audio files given.");
        }
        let count = accepted.len();
        self.intent(Intent::TranscribeFiles { paths: accepted });
        Reply::ok().with_message(format!("Transcribing {count} file{}.", if count == 1 { "" } else { "s" }))
    }

    /// Starts following. `Err` is the whole answer: a refusal, or nothing to follow with `once`.
    pub fn follow(&self, once: bool, imports: bool) -> Result<Follower, Box<Reply>> {
        if !self.preferences().mcp_enabled {
            return Err(Box::new(Reply::refused(MCP_OFF)));
        }
        let mut announce = None;
        if imports {
            if !self.imports_pending() {
                return Err(Box::new(Reply::ok().with_message("Nothing is being imported.")));
            }
        } else if let Some((id, title)) = self.transcribing_now() {
            announce = Some(Event::Started { id, title });
        } else if once && !matches!(self.lock().activity, Activity::Saving | Activity::Improving) {
            return Err(Box::new(Reply::ok().with_message("Not transcribing.")));
        }
        Ok(Follower { engine: self.me(), cursor: self.event_head(), imports, announce, done: false })
    }

    fn imports_pending(&self) -> bool {
        self.lock().imports.iter().any(|i| matches!(i.state, ImportState::Waiting | ImportState::Running { .. }))
    }
}

/// The events of one `follow`. Dropping it detaches: transcribing is not affected.
pub struct Follower {
    engine: Arc<Engine>,
    cursor: u64,
    imports: bool,
    announce: Option<Event>,
    done: bool,
}

impl Follower {
    /// What happened since the last call, in order.
    pub fn poll(&mut self) -> Vec<Event> {
        let mut out: Vec<Event> = self.announce.take().into_iter().collect();
        // Asked before the events are read: an import that is over has said so by then.
        let imports_over = self.imports && !self.engine.imports_pending();
        let (events, next) = self.engine.events_after(self.cursor);
        self.cursor = next;
        for event in events {
            match (&event, self.imports) {
                (Event::Import { .. }, true) => out.push(event),
                (_, true) => {}
                (Event::Stopped { .. }, false) => {
                    out.push(event);
                    self.done = true;
                    break;
                }
                (_, false) => out.push(event),
            }
        }
        if imports_over {
            self.done = true;
        }
        out
    }

    /// The stream is over: transcribing stopped (or, for imports, the last file is done).
    pub fn finished(&self) -> bool {
        self.done
    }
}

// -------------------------------------------------------------------------------------------------
// Settings > Terminal (REQUIREMENTS T3 to T5)

fn quoted(path: &str) -> String {
    format!("\"{path}\"")
}

impl Engine {
    pub(super) fn change_cli(&self, install: bool) {
        let Some(binary) = self.host.cli_path() else { return };
        let result = if install { self.platform.cli_installer.install(&binary) } else { self.platform.cli_installer.remove(&binary) };
        self.lock().cli_error = result.err();
        self.changed();
    }

    pub(super) fn terminal_view(&self) -> TerminalView {
        let (control, error, picked) = {
            let s = self.lock();
            (s.prefs.terminal_control, s.cli_error.clone(), s.shell.clone())
        };
        let windows = self.platform.words.skin == "windows";
        let binary = self.host.cli_path();
        let install = binary.as_ref().map(|binary| {
            let state = self.platform.cli_installer.state(binary);
            let (status, tone, hint) = match &state {
                CliState::NotInstalled => ("Not installed".to_string(), "", None),
                CliState::Installed => ("Installed".to_string(), "ok", None),
                CliState::NotOnPath { folder } => (
                    format!("Installed, but {folder} is not on your PATH"),
                    "warn",
                    Some("export PATH=\"$HOME/.local/bin:$PATH\"".to_string()),
                ),
                CliState::Taken { path } => (format!("{path} already exists and is not Muesli's"), "warn", None),
            };
            let detail = if windows {
                "Use muesli in any terminal. Adds the folder of the command to your Path; Remove takes it out again. It keeps working after updates.".to_string()
            } else {
                "Use muesli in any terminal. Links ~/.local/bin/muesli to the command inside Muesli; Remove deletes only that link. It keeps working after updates."
                    .to_string()
            };
            TerminalInstall {
                status,
                tone: tone.into(),
                detail,
                hint,
                error: error.clone(),
                can_install: matches!(state, CliState::NotInstalled),
                can_remove: matches!(state, CliState::Installed | CliState::NotOnPath { .. }),
            }
        });
        let mut snippets = Vec::new();
        if let Some(binary) = &binary {
            let path = binary.to_string_lossy().into_owned();
            let q = quoted(&path);
            let posix = |shell: &str, file: &str| Snippet {
                shell: shell.into(),
                file: file.into(),
                text: format!("alias muesli={}\nsource <(muesli completions {shell})", quoted(&path)),
                selected: false,
            };
            snippets.push(posix("zsh", "~/.zshrc"));
            snippets.push(posix("bash", "~/.bashrc"));
            snippets.push(Snippet {
                shell: "fish".into(),
                file: "~/.config/fish/config.fish".into(),
                text: format!("alias muesli {q}\nmuesli completions fish | source"),
                selected: false,
            });
            if windows {
                snippets.push(Snippet {
                    shell: "powershell".into(),
                    file: "$PROFILE".into(),
                    text: format!("Set-Alias muesli {q}\nmuesli completions powershell | Out-String | Invoke-Expression"),
                    selected: false,
                });
            }
        }
        let at = snippets.iter().position(|s| s.shell == picked).unwrap_or(0);
        if let Some(s) = snippets.get_mut(at) {
            s.selected = true;
        }
        TerminalView {
            switch: SwitchText {
                title: "Terminal control".into(),
                detail: "Lets any program on this computer that can run muesli start and stop transcribing, import audio files and take screenshots."
                    .into(),
            },
            enabled: control,
            install,
            snippets,
        }
    }
}

mod erased {
    use serde::Serialize;

    /// Anything that is one JSON line.
    pub trait Json {
        fn json(&self) -> String;
    }

    impl<T: Serialize> Json for T {
        fn json(&self) -> String {
            serde_json::to_string(self).unwrap_or_else(|_| "{}".into())
        }
    }
}

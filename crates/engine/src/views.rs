//! The view state of each window: everything a window shows, already decided. The web UI renders
//! these as they are; the words that differ per platform come from [`PlatformWords`].

use muesli_core::ports::{Access, Permission, PlatformWords};
use muesli_core::ScreenshotMode;
use serde::Serialize;

use crate::ModelStatus;

/// One line of a transcript: `[mm:ss] **Speaker**: text`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    /// `mm:ss`, or `h:mm:ss` past the first hour.
    pub time: String,
    pub speaker: String,
    pub text: String,
}

/// A meeting in the main window's list.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingRow {
    pub id: String,
    pub title: String,
    /// ISO 8601; the UI writes it in the user's locale.
    pub started_at: String,
    pub duration_minutes: Option<i64>,
    /// "Calendar", "Teams call", "Call", "Started by hand", "Audio file".
    pub source: String,
    pub selected: bool,
    /// The transcript was cut short (recovered after a crash, or a failed import).
    pub partial: bool,
    pub failed: bool,
}

/// The meeting being transcribed now, at the top of the list.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveRow {
    pub id: String,
    pub title: String,
    pub started_at: String,
    pub selected: bool,
    /// "Transcribing" or "Saving…".
    pub status: String,
}

/// An audio file being transcribed, waiting, or failed.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportRow {
    pub id: u64,
    pub name: String,
    /// "Transcribing", "Cancelling…", "Waiting", "Waiting for the speech model", or the error.
    pub status: String,
    /// 0..1 while transcribing, when the length is known.
    pub progress: Option<f64>,
    pub running: bool,
    /// Cancel was pressed: shows "Cancelling…" until the worker has stopped.
    pub cancelling: bool,
    pub failed: bool,
}

/// The right side of the main window.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reader {
    pub id: String,
    pub title: String,
    pub started_at: String,
    pub duration_minutes: Option<i64>,
    pub source: String,
    pub attendees: Vec<String>,
    /// Named notes and links set by an assistant or the `muesli` command (ADR 0018).
    pub metadata: Vec<MetaView>,
    pub lines: Vec<Line>,
    /// True for the meeting being transcribed: read-only, text updates as it goes.
    pub live: bool,
    /// The live meeting's status line: "Listening · text follows each pause", or that
    /// transcribing is running behind and by how much.
    pub listening: Option<String>,
    /// "Transcribing · live, read-only", or `None`.
    pub badge: Option<String>,
    /// Rename and Delete are offered for finished meetings only.
    pub editable: bool,
    /// Shown when there is no text (yet).
    pub empty_text: Option<String>,
    /// The meeting's screenshots, oldest first, each shown at its time among the lines.
    pub screenshots: Vec<ShotView>,
    /// The live meeting: the camera button beside Stop and Save (screenshots are on).
    pub screenshot: Option<ScreenshotButton>,
    /// The live meeting: Pause or Resume beside Stop and Save.
    pub pause: Option<PauseButton>,
    /// Where transcribing was paused, each shown at its time among the lines.
    pub pauses: Vec<PauseMark>,
    /// The live meeting in Automatic mode while no meeting window is found, so the whole screen is
    /// watched: says so (review S3).
    pub capture_note: Option<String>,
}

/// The live reader's Pause / Resume button.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PauseButton {
    /// True while paused: the button resumes (`resumeTranscribing`), otherwise it pauses
    /// (`pauseTranscribing`).
    pub paused: bool,
    /// "Pause" or "Resume".
    pub label: String,
}

/// A pause among the reader's lines.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PauseMark {
    /// How many lines come before it (like a screenshot's `position`).
    pub position: usize,
    /// "32:10", like the lines.
    pub time: String,
    /// "Paused until 40:05", or "Paused · nothing is heard until you resume".
    pub text: String,
}

/// One named note or link under the reader's title.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetaView {
    pub key: String,
    pub value: String,
    /// True when the value is an http or https address: shown as a link, opened in the browser
    /// through `Intent::OpenLink`. Anything else is plain text.
    pub link: bool,
}

/// One screenshot in the reader.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShotView {
    pub file: String,
    pub at: f64,
    /// How many lines come before it: it sits after the last line that started before it (the
    /// same place as in the exported Markdown).
    pub position: usize,
    /// "12:40", like the lines.
    pub time: String,
    /// "Screenshot 12:40" or "Slide 12:40".
    pub label: String,
    /// Where the page loads it: "shots/<meeting id>/<file>" (the bridge makes it a URL).
    pub src: String,
    pub width: u32,
    pub height: u32,
    /// "Delete Screenshot" is offered.
    pub can_delete: bool,
}

/// The live reader's camera button.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenshotButton {
    pub enabled: bool,
    /// The tooltip: "Take a screenshot (⌥⇧⌘S)", or why it cannot ("Allow Screen Recording in
    /// Settings").
    pub hint: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Toast {
    pub text: String,
    /// Offers Undo (a delete).
    pub undo: bool,
    /// A thumbnail beside the text: the screenshot just taken.
    pub image: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MainView {
    pub words: PlatformWords,
    pub live: Option<LiveRow>,
    pub imports: Vec<ImportRow>,
    pub meetings: Vec<MeetingRow>,
    pub reader: Option<Reader>,
    pub toast: Option<Toast>,
    /// A problem to show at the top (capture stopped, model could not load), with Dismiss.
    pub error: Option<String>,
    /// "Transcribe Audio File…" is enabled (the speech model is ready).
    pub can_transcribe_file: bool,
    /// "Start Transcribing" is enabled.
    pub can_start: bool,
    pub transcribing: bool,
    /// "Show in Finder" / "Show in Explorer".
    pub show_in_file_manager: String,
    /// Shown when there are no transcripts at all.
    pub empty_text: Option<String>,
    /// A newer Claude Desktop extension is ready: a banner with Update and Not now.
    pub extension_update: Option<String>,
    /// A Muesli update is ready and Muesli is idle: a banner with Restart, What's new and Not now.
    pub update: Option<UpdateBanner>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateBanner {
    /// "Muesli 0.2.0 is ready to install".
    pub text: String,
    /// The version, for What's new.
    pub version: String,
}

/// Settings > General: the version, updates and the automatic check.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdatesView {
    /// "Muesli 0.1.0".
    pub title: String,
    /// The running version, for What's new.
    pub version: String,
    /// This build can update itself (release builds).
    pub available: bool,
    /// Beside the version: "Muesli is up to date", "Downloading 0.2.0… 42%", "0.2.0 is ready",
    /// "Couldn't check for updates: <reason>".
    pub status: Option<String>,
    /// "ok", "warn" or "".
    pub tone: String,
    pub progress: Option<f64>,
    /// ISO 8601, for "Last checked: <when>".
    pub last_checked: Option<String>,
    /// "Check for Updates", "Checking…" or "Try again".
    pub check_label: String,
    pub can_check: bool,
    /// Offer Restart (an update is ready).
    pub restart: bool,
    /// Restart is enabled (Muesli is idle).
    pub can_restart: bool,
    pub restart_hint: Option<String>,
    /// "Check for updates automatically".
    pub auto_check: bool,
}

/// The small window that asks when notifications cannot.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptView {
    pub words: PlatformWords,
    pub id: u64,
    pub title: String,
    pub body: String,
    pub accept: String,
    pub decline: String,
}

/// One permission row, in setup and in Settings.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionRow {
    pub permission: Permission,
    pub title: String,
    pub detail: String,
    pub required: bool,
    pub access: Access,
    /// "Allowed", "Not allowed", "Not asked yet", "Unknown".
    pub badge: String,
    pub granted: bool,
    /// The button: "Allow…" (asks), "Open System Settings…" / "Open Settings…" (denied), or none.
    pub button: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LanguageChip {
    pub code: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LanguagesView {
    pub chosen: Vec<LanguageChip>,
    /// What "+ Add language" offers: the supported ones not chosen yet.
    pub available: Vec<LanguageChip>,
    /// The list differs from the defaults, so Reset does something.
    pub can_reset: bool,
    /// The last language cannot be removed.
    pub can_remove: bool,
}

/// The speech model, for the setup footer and Settings > Transcription.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelView {
    pub status: ModelStatus,
    pub title: String,
    /// "Understands your languages, on this Mac".
    pub detail: String,
    /// "Ready", "Downloading · 42%", "Download failed", "Not downloaded".
    pub text: String,
    pub progress: Option<f64>,
    pub error: Option<String>,
    pub url: Option<String>,
    /// The model's name and size, for those who want to know (a tooltip in Settings):
    /// "Whisper Large v3 Turbo · 574 MB".
    pub about: String,
    /// Settings: what Muesli has loaded, in plain words, one line each: speech recognition, the
    /// speed-up (when this computer has one) and echo removal.
    pub features: Vec<FeatureRow>,
}

/// One line of Settings' "Transcription" card.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeatureRow {
    /// "speech", "speed" or "echo".
    pub id: &'static str,
    pub title: String,
    pub detail: String,
    /// "Ready", "On", "Downloading · 42%"…
    pub status: String,
    /// "ok" (green), "warn" (amber) or "" (neutral).
    pub tone: &'static str,
    pub progress: Option<f64>,
    /// Only when something needs doing: "Try again" after a failed download, "Download" when
    /// nothing is downloaded and no download runs. Sends `DownloadModelAgain`.
    pub action: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupView {
    pub words: PlatformWords,
    /// 0 Welcome, 1 Languages, 2 Permissions, 3 Screenshots, 4 AI assistants, 5 Done.
    pub step: usize,
    pub steps: usize,
    /// "Step 1 of 2", "All set", or empty.
    pub counter: String,
    /// The primary button finishes setup (closes the window) instead of going on.
    pub finish: bool,
    pub title: String,
    pub subtitle: Option<String>,
    /// Welcome: the three promises.
    pub promises: Vec<String>,
    /// One line under each promise.
    pub promise_details: Vec<String>,
    /// A line under the step's content (languages, permissions).
    pub hint: Option<String>,
    pub languages: LanguagesView,
    pub permissions: Vec<PermissionRow>,
    /// Windows: call audio needs no permission.
    pub permissions_note: Option<String>,
    /// The model footer, from the second screen on.
    pub model: Option<ModelView>,
    /// The Screenshots screen: the same choices as Settings.
    pub screenshots: Option<ScreenshotsView>,
    /// The AI assistants screen: the same switch, Claude Desktop row and other apps as Settings.
    pub assistants: Option<AssistantsView>,
    /// The AI assistants screen, when Claude Desktop is not installed: where to connect it later.
    pub claude_desktop_missing: Option<String>,
    /// The AI assistants screen while Claude Desktop is not connected: "Skip for now".
    pub can_skip: bool,
    /// Done: "Please tell the people you meet with that you are transcribing…".
    pub notice: Option<String>,
    pub primary: String,
    pub primary_enabled: bool,
    pub can_go_back: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistantChoice {
    pub name: String,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClaudeDesktopRow {
    /// "Connect", "Update", or none when connected.
    pub button: Option<String>,
    /// "Connected", "Not connected", "An older version is connected".
    pub status: String,
    /// A second line: what the connection does, what to do next, or why the settings file could
    /// not be changed.
    pub detail: Option<String>,
    /// Disconnect is offered (connected, through the extension or the settings file).
    pub can_disconnect: bool,
    /// The colour of the light before the status: "ok", "warn" or "" (not connected).
    pub tone: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistantsView {
    pub enabled: bool,
    pub privacy: String,
    /// Only when the Claude desktop app is installed.
    pub claude_desktop: Option<ClaudeDesktopRow>,
    pub assistants: Vec<AssistantChoice>,
    /// For the selected assistant: what to do, and the command or config to copy.
    pub instructions: String,
    pub command: Option<String>,
    pub command_is_terminal: bool,
    /// "Add to Claude's config file" is offered (Claude Desktop installed and not connected yet).
    pub can_add_to_claude_config: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    pub words: PlatformWords,
    pub version: String,
    pub transcripts_folder: String,
    /// `TRANSCRIPT_DIR` fixes the folder: Change… is disabled.
    pub transcripts_folder_locked: bool,
    pub start_at_login: bool,
    pub languages: LanguagesView,
    pub vocabulary: VocabularyView,
    pub assistants: AssistantsView,
    /// Settings > Terminal, after AI assistants.
    pub terminal: TerminalView,
    pub model: ModelView,
    pub permissions: Vec<PermissionRow>,
    pub screenshots: ScreenshotsView,
    pub updates: UpdatesView,
}

/// Screenshots of what is shared in a call (REQUIREMENTS section 3c), for Settings and setup.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenshotsView {
    pub mode: ScreenshotMode,
    /// Off, Manual, Automatic, with a line each (setup).
    pub choices: Vec<Choice>,
    /// Settings: the switch for screenshots at all, and the one for every new slide (shown while
    /// screenshots are on).
    pub switch: SwitchText,
    pub automatic: SwitchText,
    /// The keys that take one while transcribing, and the others offered (with "None").
    pub shortcut: String,
    pub shortcuts: Vec<Choice>,
    /// macOS: the Screen Recording row, while screenshots are on.
    pub permission: Option<PermissionRow>,
    /// Windows: "Windows needs no permission for this."; macOS while not allowed: where to allow it.
    pub note: Option<String>,
    /// Who sees what: kept on this computer, and tell the people you meet.
    pub privacy: String,
}

/// A switch row's words.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SwitchText {
    pub title: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    pub value: String,
    pub title: String,
    pub detail: Option<String>,
    pub selected: bool,
}

/// Names and terms for Whisper (`vocabulary.json`, also changed by AI assistants).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VocabularyView {
    /// Oldest first, as stored.
    pub terms: Vec<String>,
    /// Why the last term could not be added (too long, the list is full).
    pub error: Option<String>,
    pub max_length: usize,
}

/// Settings > Terminal: the switch, the install row and the shell snippets (REQUIREMENTS T3 to T5).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalView {
    pub switch: SwitchText,
    pub enabled: bool,
    /// `None` when this build does not ship the command (a debug build).
    pub install: Option<TerminalInstall>,
    pub snippets: Vec<Snippet>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalInstall {
    /// "Installed", "Not installed", "Installed, but ~/.local/bin is not on your PATH".
    pub status: String,
    /// "ok", "warn" or "".
    pub tone: String,
    pub detail: String,
    /// The line to add to the shell's startup file when the folder is not on the PATH.
    pub hint: Option<String>,
    pub error: Option<String>,
    pub can_install: bool,
    pub can_remove: bool,
}

/// Lines to copy into a shell's startup file: the alias to the bundled command and its completions.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snippet {
    pub shell: String,
    pub file: String,
    pub text: String,
    /// The one shown (the tabs pick it, `PickShell`).
    pub selected: bool,
}

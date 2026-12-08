use std::path::PathBuf;

use muesli_core::ports::Permission;
use muesli_core::ScreenshotMode;
use serde::Deserialize;

/// Everything a window, the tray or a notification can ask the engine to do. The web UI sends
/// these as JSON: `{"type": "rename", "id": "…", "title": "…"}`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Intent {
    // Transcribing
    /// The menu, the main window, or the `muesli start` command (which may give a title).
    StartTranscribing {
        title: Option<String>,
    },
    StopAndSave,
    /// Releases the microphone and the call's audio until Resume (the menu, the live reader).
    PauseTranscribing,
    ResumeTranscribing,
    /// The answer to the open question. `prompt` is the question's id when it comes from a
    /// notification (a late answer to an older question is ignored); the prompt window leaves it out.
    AnswerPrompt {
        prompt: Option<u64>,
        accept: bool,
    },

    // Screenshots (REQUIREMENTS section 3c)
    /// The menu, the live reader's camera button or the keyboard shortcut.
    TakeScreenshot,
    /// Deletes one screenshot of a meeting, after the undo toast is gone.
    DeleteScreenshot {
        id: String,
        file: String,
    },
    SetScreenshotMode {
        mode: ScreenshotMode,
    },
    /// Settings' "Screenshots of shared screens" switch: on keeps Automatic when it was chosen
    /// before, else Manual; off is Off.
    SetScreenshotsOn {
        on: bool,
    },
    /// Settings' "Automatic slide detection" switch, while screenshots are on: Automatic or Manual.
    SetAutomaticScreenshots {
        on: bool,
    },
    /// An accelerator from the offered ones, or "" for none.
    SetScreenshotShortcut {
        keys: String,
    },

    // Windows and the tray
    OpenMuesli,
    OpenSettings,
    /// A click in the tray menu, by item id.
    Tray {
        id: String,
    },
    /// Opens the main window on this meeting.
    OpenMeeting {
        id: String,
    },
    Quit,

    // Audio files
    /// Opens the file picker.
    ChooseAudioFiles,
    /// Files picked, or dropped on a Muesli window.
    TranscribeFiles {
        paths: Vec<PathBuf>,
    },
    CancelImport {
        id: u64,
    },
    /// Removes a failed import from the list.
    DismissImport {
        id: u64,
    },

    // Main window
    Select {
        id: String,
    },
    Rename {
        id: String,
        title: String,
    },
    /// Moves a finished meeting to the Trash, after the undo toast is gone.
    Delete {
        id: String,
    },
    Undo,
    DismissToast,
    /// A link in a meeting's metadata, by name: the engine opens it in the browser when it is an
    /// http or https address in that meeting's metadata, and does nothing otherwise.
    OpenLink {
        id: String,
        key: String,
    },
    /// Shows the meeting's file, or the transcripts folder, in Finder / Explorer.
    ShowInFileManager {
        id: Option<String>,
    },
    DismissError,

    // Settings
    ChooseTranscriptsFolder,
    SetTranscriptsFolder {
        path: PathBuf,
    },
    SetStartAtLogin {
        on: bool,
    },
    AddLanguage {
        code: String,
    },
    RemoveLanguage {
        code: String,
    },
    ResetLanguages,
    /// Settings: a name or term for the vocabulary.
    AddTerm {
        term: String,
    },
    RemoveTerm {
        term: String,
    },
    SetAssistantsEnabled {
        on: bool,
    },
    /// Settings' "Terminal control" switch (ADR 0016).
    SetTerminalControl {
        on: bool,
    },
    /// Settings' Install and Remove on the Terminal row: the `muesli` command on the PATH.
    InstallCli,
    RemoveCli,
    ConnectClaudeDesktop,
    /// Settings' Disconnect on the Claude Desktop row.
    DisconnectClaudeDesktop,
    /// "Not now" on the main window's extension update banner.
    DismissExtensionUpdate,
    AddToClaudeConfig,
    /// Picks the assistant whose setup command "Other apps" shows.
    PickAssistant {
        name: String,
    },
    /// Picks the shell whose startup lines Settings > Terminal shows.
    PickShell {
        name: String,
    },
    /// "Check for Updates" / "Try again" in Settings.
    CheckForUpdates,
    /// Installs the ready update and starts the new version.
    RestartToUpdate,
    /// "Not now" on the update banner: hidden until the next start.
    DismissUpdate,
    /// "What's new": the release notes of a version on GitHub.
    OpenReleaseNotes {
        version: String,
    },
    SetAutoUpdateCheck {
        on: bool,
    },
    DownloadModelAgain,
    RequestPermission {
        permission: Permission,
    },
    OpenPermissionSettings {
        permission: Permission,
    },

    // Setup
    SetupNext,
    SetupBack,
    FinishSetup,
}

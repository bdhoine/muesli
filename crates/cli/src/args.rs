//! The command line, as clap sees it. Every command takes `--json`; text is the default.

use clap::{Parser, Subcommand, ValueEnum};

#[derive(Parser, Debug)]
#[command(
    name = "muesli",
    version = muesli_core::VERSION,
    about = "Muesli from a terminal: list, read and manage transcripts, and control transcribing.",
    long_about = "Muesli from a terminal: list, read and manage transcripts, and control transcribing.\n\nListing, reading and managing work from the files, even when Muesli is closed, and need \"Let AI assistants use Muesli\" on in Settings. status and follow need the same. start, stop, pause, resume, import and screenshot need Muesli running and \"Terminal control\" on in Settings > Terminal."
)]
pub struct Cli {
    /// Print JSON (one object, or one per line when following) instead of text.
    #[arg(long, global = true)]
    pub json: bool,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// List transcripts, newest first.
    List {
        /// Only meetings started at or after this ISO 8601 date-time.
        #[arg(long)]
        since: Option<String>,
        /// How many to list (1 to 100).
        #[arg(long, default_value_t = 20)]
        limit: u32,
        /// Only meetings in this state.
        #[arg(long)]
        state: Option<State>,
    },
    /// Read one transcript.
    Get {
        id: String,
        /// Only segments starting at or after this many seconds.
        #[arg(long = "from")]
        from_seconds: Option<f64>,
        /// Only segments starting before this many seconds.
        #[arg(long = "to")]
        to_seconds: Option<f64>,
    },
    /// Take a screenshot now, or save one of a meeting to a file.
    Screenshot {
        #[command(subcommand)]
        action: Option<ScreenshotAction>,
    },
    /// Change a finished meeting's title.
    Rename { id: String, title: String },
    /// Replace a finished meeting's attendees (none clears them).
    Attendees { id: String, names: Vec<String> },
    /// Set or remove a finished meeting's named notes and links (shown under its title).
    Meta {
        #[command(subcommand)]
        action: MetaAction,
    },
    /// Rename a speaker label in a finished transcript.
    Speaker { id: String, old: String, new: String },
    /// Show the vocabulary, or add or remove a term.
    Vocabulary {
        #[command(subcommand)]
        action: Option<VocabularyAction>,
    },
    /// Move a finished meeting to the Trash (the Recycle Bin on Windows).
    Delete { id: String },
    /// Say what Muesli is doing.
    Status,
    /// Follow the live text until transcribing stops.
    Follow {
        /// Do not wait for transcribing to start: say so and stop when nothing is going on.
        #[arg(long)]
        once: bool,
    },
    /// Start transcribing.
    Start {
        /// The meeting's title.
        #[arg(long)]
        title: Option<String>,
        /// Then follow the live text.
        #[arg(long)]
        follow: bool,
    },
    /// Stop transcribing and save the transcript.
    Stop,
    /// Pause transcribing: the microphone and the call's audio are released until resume.
    Pause,
    /// Resume transcribing after a pause.
    Resume,
    /// Transcribe audio files. The files are never moved or deleted.
    Import {
        #[arg(required = true)]
        files: Vec<String>,
        /// Then follow the progress until the files are done.
        #[arg(long)]
        follow: bool,
    },
    /// Check that everything the command needs is in place.
    Doctor,
    /// Print shell completions.
    Completions { shell: Shell },
}

#[derive(Subcommand, Debug)]
pub enum ScreenshotAction {
    /// Save one of a meeting's screenshots to a file (a JPEG).
    Get {
        id: String,
        file: String,
        /// The screenshot's number in the transcript, from 1.
        #[arg(long, default_value_t = 1)]
        index: u32,
        /// The longest side in pixels (64 to 2560).
        #[arg(long = "max-size")]
        max_size: Option<u32>,
    },
}

#[derive(Subcommand, Debug)]
pub enum MetaAction {
    /// Set a note or link by name ("Ticket", "Agenda"); an http or https address shows as a link.
    Set { id: String, key: String, value: String },
    /// Remove a note or link by name.
    Remove { id: String, key: String },
}

#[derive(Subcommand, Debug)]
pub enum VocabularyAction {
    /// Add names or terms Muesli should spell right.
    Add { terms: Vec<String> },
    /// Remove names or terms.
    Remove { terms: Vec<String> },
}

#[derive(ValueEnum, Debug, Clone, Copy)]
pub enum State {
    /// Still being transcribed.
    #[value(name = "transcribing", alias = "recording")]
    Recording,
    Finalizing,
    Ready,
    Failed,
}

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            State::Recording => "recording",
            State::Finalizing => "finalizing",
            State::Ready => "ready",
            State::Failed => "failed",
        }
    }
}

#[derive(ValueEnum, Debug, Clone, Copy)]
pub enum Shell {
    Zsh,
    Bash,
    Fish,
    Powershell,
}

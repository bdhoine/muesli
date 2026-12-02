//! Platform-neutral core of Muesli: the data and rules, first ported from the retired Swift app.
//!
//! The on-disk formats (`config.json`, `state.json`, `meetings/*.json`, transcript Markdown and
//! JSON) are shared with `muesli-mcp` and frozen (ADR 0013). Nothing here touches audio,
//! windows or the network; those live behind traits in other crates.

pub mod aec;
pub mod assistants;
pub mod chunker;
pub mod control;
pub mod detection;
pub mod echo;
pub mod editor;
pub mod guidance;
pub mod import;
pub mod json;
pub mod languages;
pub mod models;
pub mod paths;
pub mod ports;
pub mod preferences;
pub mod segmenter;
pub mod share;
pub mod slides;
pub mod status;
pub mod store;
pub mod update;
pub mod vocabulary;
pub mod whisper_model;

pub use aec::{EchoCanceller, EchoStage, StandInCanceller};
pub use chunker::AudioChunker;
pub use detection::{DetectionEvent, DetectionLogic};
pub use models::{
    is_screenshot_file, AudioChunk, DetectedMeeting, Meeting, MeetingState, MetaItem, Pause, Screenshot, ScreenshotKind, TranscriptSegment,
};
pub use paths::Paths;
pub use preferences::{Preferences, ScreenshotMode};
pub use segmenter::{EnergyDetector, Pacer, Segmenter, SpeechDetector};
pub use status::AppStatus;
pub use vocabulary::Vocabulary;
pub use whisper_model::ModelSpec;

/// The version of the Windows app: the Cargo workspace version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Where Muesli comes from.
pub const REPOSITORY: &str = "https://github.com/bdhoine/muesli";

/// Where deleted transcripts go, as the user sees it.
pub fn trash_name() -> &'static str {
    if cfg!(target_os = "macos") {
        "macOS Trash"
    } else if cfg!(windows) {
        "Recycle Bin"
    } else {
        "Trash"
    }
}

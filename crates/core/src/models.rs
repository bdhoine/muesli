use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::json::{iso_date, iso_date_opt};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MeetingState {
    Detected,
    Recording,
    Finalizing,
    Ready,
    Failed,
}

impl std::str::FromStr for MeetingState {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, ()> {
        serde_json::from_value(serde_json::Value::String(s.into())).map_err(|_| ())
    }
}

impl MeetingState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Detected => "detected",
            Self::Recording => "recording",
            Self::Finalizing => "finalizing",
            Self::Ready => "ready",
            Self::Failed => "failed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TranscriptSegment {
    /// Seconds from the start of the meeting.
    pub start: f64,
    pub end: f64,
    /// "You" (microphone) or "Others" (system audio).
    pub speaker: String,
    pub text: String,
}

fn ready() -> MeetingState {
    MeetingState::Ready
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Meeting {
    pub id: String,
    pub title: String,
    /// calendar | teams | audio | manual
    pub source: String,
    #[serde(with = "iso_date")]
    pub started_at: DateTime<Utc>,
    #[serde(default, with = "iso_date_opt", skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub attendees: Vec<String>,
    #[serde(default)]
    pub transcript: Vec<TranscriptSegment>,
    /// Files written before states existed have none and count as ready.
    #[serde(default = "ready")]
    pub state: MeetingState,
    /// True when the transcript was cut short (recovered after a crash).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub partial: Option<bool>,
    /// Screenshots of what was shared, oldest first (REQUIREMENTS SC8). Left out when there are
    /// none, so meetings without them are written exactly as before. Read through
    /// [`checked_screenshots`]: a file name always names a file in the meeting's own folder.
    #[serde(default, skip_serializing_if = "Vec::is_empty", deserialize_with = "checked_screenshots")]
    pub screenshots: Vec<Screenshot>,
    /// Named notes and links set by an assistant or the `muesli` command (ADR 0018), in the order
    /// they were first set. Left out when there are none, so other meetings are written exactly as
    /// before. Read through [`checked_metadata`].
    #[serde(default, skip_serializing_if = "Vec::is_empty", deserialize_with = "checked_metadata")]
    pub metadata: Vec<MetaItem>,
    /// When transcribing was paused (nothing was heard), oldest first. Left out when there are
    /// none, so other meetings are written exactly as before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pauses: Vec<Pause>,
}

/// A stretch of a meeting during which transcribing was paused: the microphone and the call's
/// audio were released, so nothing of it is in the transcript. Seconds from the start of the
/// meeting, like a segment's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pause {
    pub start: f64,
    /// `None` while it is still paused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<f64>,
}

/// One piece of a meeting's metadata: a name ("Ticket") and a text or a link.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetaItem {
    pub key: String,
    pub value: String,
}

pub const MAX_METADATA: usize = 50;
pub const MAX_METADATA_KEY_LENGTH: usize = 60;
pub const MAX_METADATA_VALUE_LENGTH: usize = 2000;

impl MetaItem {
    /// The value as a link to open in the browser: only a whole `http` or `https` address, so a
    /// `file:`, `javascript:` or any other kind is shown as plain text and never opened.
    pub fn link(&self) -> Option<String> {
        let value = self.value.trim();
        if value.is_empty() || value.chars().any(char::is_whitespace) {
            return None;
        }
        let url = url::Url::parse(value).ok()?;
        (matches!(url.scheme(), "http" | "https") && url.host_str().is_some_and(|h| !h.is_empty())).then(|| url.to_string())
    }
}

/// The metadata of a meeting file, made safe: an item without a name, a second item with the
/// same name (case ignored) and anything over the limits are dropped.
fn checked_metadata<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<MetaItem>, D::Error> {
    let listed: Vec<MetaItem> = Deserialize::deserialize(d)?;
    let mut seen = std::collections::HashSet::new();
    Ok(listed
        .into_iter()
        .filter(|m| {
            let key = m.key.trim();
            !key.is_empty()
                && key.chars().count() <= MAX_METADATA_KEY_LENGTH
                && m.value.chars().count() <= MAX_METADATA_VALUE_LENGTH
                && seen.insert(key.to_lowercase())
        })
        .take(MAX_METADATA)
        .collect())
}

/// Whether `file` is a screenshot's file name as Muesli writes it: digits and ".jpg" ("003.jpg").
/// Nothing else is ever joined to a folder, so a meeting file from elsewhere (an imported
/// transcript, a hand-edited file) cannot point outside the meeting's screenshots folder.
pub fn is_screenshot_file(file: &str) -> bool {
    file.strip_suffix(".jpg").is_some_and(|n| n.len() >= 3 && n.len() <= 9 && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The screenshots of a meeting file, made safe: an exported transcript lists
/// "<transcript> screenshots/003.jpg", so only the name after the last slash is kept; a name
/// that is still not one Muesli writes ([`is_screenshot_file`]) drops that screenshot.
fn checked_screenshots<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Screenshot>, D::Error> {
    let listed: Vec<Screenshot> = Deserialize::deserialize(d)?;
    Ok(listed
        .into_iter()
        .filter_map(|mut s| {
            s.file = s.file.rsplit(['/', '\\']).next().unwrap_or_default().to_string();
            is_screenshot_file(&s.file).then_some(s)
        })
        .collect())
}

/// One screenshot of a meeting: a JPEG in `meetings/<id>/screenshots/` in the support folder,
/// copied next to the exported transcript.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Screenshot {
    /// The file name, "003.jpg".
    pub file: String,
    /// Seconds from the start of the meeting, like a segment's `start`.
    pub at: f64,
    pub kind: ScreenshotKind,
    pub width: u32,
    pub height: u32,
    /// The text on it, read on this computer; empty until read (or when there is none).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// The text was read without a confidence per line (Windows), so its words are trusted for
    /// Whisper's prompt only when they are on another slide too (SC12).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub text_unchecked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScreenshotKind {
    /// Taken by the user (menu, button, shortcut).
    Manual,
    /// A new slide, taken by Muesli.
    Automatic,
}

impl Meeting {
    /// True while recording or after an interruption: the transcript is not the whole meeting.
    pub fn is_partial(&self) -> bool {
        self.partial == Some(true) || matches!(self.state, MeetingState::Recording | MeetingState::Finalizing)
    }

    pub fn new(title: impl Into<String>, source: impl Into<String>) -> Self {
        Self {
            id: new_id(),
            title: title.into(),
            source: source.into(),
            started_at: Utc::now(),
            ended_at: None,
            attendees: Vec::new(),
            transcript: Vec::new(),
            state: MeetingState::Recording,
            partial: None,
            screenshots: Vec::new(),
            metadata: Vec::new(),
            pauses: Vec::new(),
        }
    }
}

/// A random id in the shape the Swift app uses (`UUID().uuidString`): letters, digits and dashes.
pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string().to_uppercase()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedMeeting {
    pub title: String,
    pub source: String,
    pub attendees: Vec<String>,
}

impl DetectedMeeting {
    pub fn new(title: impl Into<String>, source: impl Into<String>) -> Self {
        Self { title: title.into(), source: source.into(), attendees: Vec::new() }
    }
}

/// Audio chunk (16 kHz mono f32) from one stream.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AudioChunk {
    pub speaker: String,
    pub offset_seconds: f64,
    pub samples: Vec<f32>,
    /// Whisper's initial prompt: the vocabulary and the meeting's names (`vocabulary.rs`), and in
    /// the end-of-meeting pass the text just before. Empty: none.
    pub prompt: String,
    /// Decode as well as possible (beam search) rather than as fast: the improving pass.
    pub best: bool,
    /// Decode in this language without judging it again (the improving pass, when the live pass
    /// heard one language in the whole chunk). `None`: judged on the chunk.
    pub language: Option<String>,
}

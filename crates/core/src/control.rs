//! The local control channel between the `muesli` command and the app (ADR 0017): newline-delimited
//! JSON, one request per connection, answered by one reply, or by a stream of events after
//! `follow`. Every line carries the protocol version (`"v"`).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Bumped when a request, a reply or an event changes in a way an older program cannot read.
pub const PROTOCOL_VERSION: u32 = 1;

/// What the CLI asks the app to do.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Command {
    Status,
    Start {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
    },
    Stop,
    /// Releases the microphone and the call's audio until `resume`.
    Pause,
    Resume,
    Import {
        paths: Vec<PathBuf>,
    },
    Screenshot,
    /// Streams events until the transcription stops, or (`imports`) until the imports are done.
    /// With `once`, answers at once when nothing is going on instead of waiting for a start.
    Follow {
        #[serde(default)]
        once: bool,
        #[serde(default)]
        imports: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Request {
    pub v: u32,
    #[serde(flatten)]
    pub command: Command,
}

impl Request {
    pub fn new(command: Command) -> Self {
        Self { v: PROTOCOL_VERSION, command }
    }
}

/// The answer to a request. `ok: false` is a refusal or a failure, with `error` saying why in one
/// plain sentence.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Reply {
    pub v: u32,
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// A plain sentence for a success that has something to say ("Already transcribing").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// The meeting concerned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The exported transcript, when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// What `status` says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<Value>,
}

impl Reply {
    pub fn ok() -> Self {
        Self { v: PROTOCOL_VERSION, ok: true, ..Default::default() }
    }

    pub fn refused(error: impl Into<String>) -> Self {
        Self { v: PROTOCOL_VERSION, ok: false, error: Some(error.into()), ..Default::default() }
    }

    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }

    pub fn with_id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }
}

/// One thing that happened, in the stream after `follow`. These are also the NDJSON lines of
/// `muesli follow --json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Event {
    Started {
        id: String,
        title: String,
    },
    /// A block of text: `speaker` is "You" or "Others", `start` and `end` are seconds into the meeting.
    Block {
        speaker: String,
        start: f64,
        end: f64,
        text: String,
    },
    /// Transcribing is running behind: about `minutes` of speech wait for it. `minutes` is 0 when it has caught up.
    Lag {
        minutes: u32,
    },
    Screenshot,
    /// Transcribing was paused: nothing is heard until it resumes.
    Paused,
    Resumed,
    /// The rest of the improving pass, after Stop.
    Finalizing {
        percent: u32,
    },
    Stopped {
        id: String,
        path: Option<String>,
    },
    /// An imported file's progress, 0 to 100.
    Import {
        file: String,
        percent: u32,
    },
}

/// A line of the stream: the protocol version and the event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub v: u32,
    #[serde(flatten)]
    pub event: Event,
}

impl Line {
    pub fn new(event: Event) -> Self {
        Self { v: PROTOCOL_VERSION, event }
    }
}

/// What the app answers to a request of another protocol version.
pub fn version_refusal(theirs: u32) -> Reply {
    let text = if theirs > PROTOCOL_VERSION {
        "This Muesli app is older than the muesli command. Update the app."
    } else {
        "This Muesli app is newer than the muesli command. Update the command: reinstall it from Muesli > Settings > Terminal."
    };
    Reply::refused(text)
}

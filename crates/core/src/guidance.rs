//! What Muesli tells AI assistants about summarising a meeting and writing back to it: the text
//! the `get_guidance` tool returns for each task (ADR 0021, REQUIREMENTS M11 and M12). The texts
//! are Markdown files next to this one, so they read as prose in review.

const COMMON: &str = include_str!("guidance/common.md");
const SUMMARY: &str = include_str!("guidance/summary.md");
const ACTIONS: &str = include_str!("guidance/actions.md");
const WRITE_BACK: &str = include_str!("guidance/write-back.md");

/// The values an assistant may give the metadata `Type`.
pub const MEETING_TYPES: [&str; 8] = ["1:1", "Standup", "Team meeting", "Customer call", "Interview", "Workshop", "Presentation", "Other"];

/// The metadata name for the kind of meeting.
pub const TYPE_KEY: &str = "Type";

/// The metadata name for the web address where an assistant saved the summary.
pub const SUMMARY_KEY: &str = "Summary";

/// One thing an assistant may be asked to do with a meeting, and the guidance for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Task {
    pub name: &'static str,
    pub description: &'static str,
    intro: &'static str,
    summary: bool,
    actions: bool,
}

pub const TASKS: [Task; 4] = [
    Task {
        name: "summary",
        description: "Summarise a Muesli meeting (TL;DR, topics, decisions, action items, open questions) and set its title, attendees and type in Muesli.",
        intro: "Summarise a Muesli meeting for the user, then write what you learned back to Muesli.",
        summary: true,
        actions: true,
    },
    Task {
        name: "action_items",
        description: "List the action items of a Muesli meeting, per owner, and set its title, attendees and type in Muesli.",
        intro: "List the action items of a Muesli meeting for the user, then write what you learned back to Muesli. Give only the action items, and under Open questions the actions nobody took; no full summary.",
        summary: false,
        actions: true,
    },
    Task {
        name: "follow_up_email",
        description: "Draft a follow-up email to the attendees of a Muesli meeting, and set its title, attendees and type in Muesli.",
        intro: "Draft a follow-up email for a Muesli meeting, then write what you learned back to Muesli. Write it in the meeting's language, from the user to the attendees: a greeting, what the meeting settled in one or two sentences, the decisions, the action items per owner and any open questions. Keep it short and plain. Only draft it: never send it, and put nothing in it that was not said.",
        summary: false,
        actions: true,
    },
    Task {
        name: "tidy",
        description: "Set a Muesli meeting's title, attendees, speaker names, type and vocabulary from its transcript, without summarising it.",
        intro: "Tidy a Muesli meeting without summarising it: read it, then set its title, attendees, speakers, type and vocabulary as described under \"Write back to Muesli\".",
        summary: false,
        actions: false,
    },
];

pub fn task(name: &str) -> Option<&'static Task> {
    TASKS.iter().find(|t| t.name == name)
}

/// Which meeting the guidance is about.
#[derive(Debug, Clone, Copy)]
pub enum Meeting<'a> {
    /// The meeting with this id.
    Id(&'a str),
    /// The most recent finished meeting.
    Latest,
}

const LATEST: &str = "use the most recent finished meeting (`lastReady` from `get_status`, or `list_transcripts` with `state` \"ready\" and `limit` 1) and say which one you used.";

impl Task {
    /// The whole guidance for this task on one meeting.
    pub fn text(&self, meeting: Meeting) -> String {
        let which = match meeting {
            Meeting::Id(id) => format!("The meeting's id is \"{id}\"."),
            Meeting::Latest => format!("No meeting was named: {LATEST}"),
        };
        let types = MEETING_TYPES.map(|t| format!("\"{t}\"")).join(", ");
        let mut parts = vec![format!("{}\n\n{which}", self.intro), COMMON.to_string()];
        if self.summary {
            parts.push(SUMMARY.to_string());
        }
        if self.actions {
            parts.push(ACTIONS.to_string());
        }
        parts.push(WRITE_BACK.replace("{types}", &types));
        parts.iter().map(|p| p.trim_end()).collect::<Vec<_>>().join("\n\n") + "\n"
    }
}

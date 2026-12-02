//! What Muesli tells AI assistants about summarising a meeting and writing back to it: the
//! prompts `muesli-mcp` serves and the Claude Desktop extension lists (ADR 0019, REQUIREMENTS
//! M11 and M12). The texts are Markdown files next to this one, so they read as prose in review.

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

/// The one argument every prompt takes.
pub const ID_ARGUMENT: &str = "id";
pub const ID_DESCRIPTION: &str = "Meeting id from list_transcripts or get_status. Leave it out for the most recent finished meeting.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Prompt {
    pub name: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    intro: &'static str,
    summary: bool,
    actions: bool,
}

pub const PROMPTS: [Prompt; 4] = [
    Prompt {
        name: "summarize_meeting",
        title: "Summarise a meeting",
        description: "Summarise a Muesli meeting (TL;DR, topics, decisions, action items, open questions) and set its title, attendees and type in Muesli.",
        intro: "Summarise a Muesli meeting for the user, then write what you learned back to Muesli.",
        summary: true,
        actions: true,
    },
    Prompt {
        name: "action_items",
        title: "Action items of a meeting",
        description: "List the action items of a Muesli meeting, per owner, and set its title, attendees and type in Muesli.",
        intro: "List the action items of a Muesli meeting for the user, then write what you learned back to Muesli. Give only the action items, and under Open questions the actions nobody took; no full summary.",
        summary: false,
        actions: true,
    },
    Prompt {
        name: "follow_up_email",
        title: "Follow-up email for a meeting",
        description: "Draft a follow-up email to the attendees of a Muesli meeting, and set its title, attendees and type in Muesli.",
        intro: "Draft a follow-up email for a Muesli meeting, then write what you learned back to Muesli. Write it in the meeting's language, from the user to the attendees: a greeting, what the meeting settled in one or two sentences, the decisions, the action items per owner and any open questions. Keep it short and plain. Only draft it: never send it, and put nothing in it that was not said.",
        summary: false,
        actions: true,
    },
    Prompt {
        name: "tidy_meeting",
        title: "Tidy a meeting",
        description: "Set a Muesli meeting's title, attendees, speaker names, type and vocabulary from its transcript, without summarising it.",
        intro: "Tidy a Muesli meeting without summarising it: read it, then set its title, attendees, speakers, type and vocabulary as described under \"Write back to Muesli\".",
        summary: false,
        actions: false,
    },
];

pub fn prompt(name: &str) -> Option<&'static Prompt> {
    PROMPTS.iter().find(|p| p.name == name)
}

/// Which meeting a prompt is about.
#[derive(Debug, Clone, Copy)]
pub enum Meeting<'a> {
    /// The meeting with this id.
    Id(&'a str),
    /// The most recent finished meeting.
    Latest,
    /// The Claude Desktop extension's form: the id filled in by Claude, or empty.
    Template,
}

const LATEST: &str = "use the most recent finished meeting (`lastReady` from `get_status`, or `list_transcripts` with `state` \"ready\" and `limit` 1) and say which one you used.";

impl Prompt {
    /// The whole text of the prompt for one meeting.
    pub fn text(&self, meeting: Meeting) -> String {
        let which = match meeting {
            Meeting::Id(id) => format!("The meeting's id is \"{id}\"."),
            Meeting::Latest => format!("No meeting was named: {LATEST}"),
            Meeting::Template => format!("The meeting's id is \"${{arguments.{ID_ARGUMENT}}}\". If it is empty, {LATEST}"),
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

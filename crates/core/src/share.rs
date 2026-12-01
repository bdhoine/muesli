//! What a screenshot shows (REQUIREMENTS SC5): what is being shared in the call, found from the
//! windows on screen. Neither macOS nor Windows tells an app that a screen is being shared, so
//! these rules read the meeting app's own windows: its sharing bar while you share, its meeting
//! window while someone else does. Window names change between app versions, so they live in the
//! tables below, with tests, and a miss falls back to the next rule.

use crate::ports::{CaptureSource, SourceKind};

/// What a screenshot captures, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    /// The display or window to capture.
    pub source: String,
    /// Windows left out of a display's picture (the sharing bar).
    pub exclude: Vec<String>,
    pub reason: Reason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// You share: the display that holds the meeting app's sharing bar.
    YouShare,
    /// Someone else shares, or nobody does yet: the meeting app's meeting window.
    MeetingWindow,
    /// No meeting window: the display that holds the active window.
    ActiveDisplay,
}

/// Process names of Microsoft Teams (new and classic, macOS and Windows).
const TEAMS_APPS: [&str; 7] =
    ["ms-teams.exe", "teams.exe", "msteams", "microsoft teams", "teams", "ms-teams", "microsoft teams (work or school)"];

/// Whether a process is Microsoft Teams.
pub fn is_teams_app(name: &str) -> bool {
    TEAMS_APPS.contains(&name.trim().to_lowercase().as_str())
}

/// Window titles of Teams' bar while you share, in lower case. Classic Teams: "Sharing control bar
/// | Microsoft Teams"; new Teams calls it the presenter toolbar.
const SHARING_BARS: [&str; 4] = ["sharing control bar", "sharing toolbar", "presenter toolbar", "screen sharing toolbar"];

/// Titles of Teams' own windows that are not a meeting: its main window shows one of these
/// sections first ("Chat | Microsoft Teams").
const NOT_A_MEETING: [&str; 14] = [
    "chat",
    "activity",
    "calendar",
    "teams",
    "calls",
    "files",
    "apps",
    "assignments",
    "onedrive",
    "copilot",
    "communities",
    "people",
    "notifications",
    "microsoft teams",
];

/// Labels Teams' meeting window shows in its toolbar only while someone shares (English and
/// Dutch, lower case): "Take control", "Annotate", "Pop out". Text recognition reads them; a
/// picture of the meeting window without any is the video tiles and the chat, not a share.
/// "ake control": Vision often reads the "T" next to its icon as "…".
const SHARING_CONTROLS: [&str; 9] = [
    "take control",
    "ake control",
    "annotate",
    "pop out",
    "pop-out",
    "stop presenting",
    "besturing overnemen",
    "aantekeningen",
    "stoppen met presenteren",
];

/// Whether the text read on a picture of Teams' meeting window shows the controls Teams has only
/// while someone shares ([`SHARING_CONTROLS`]).
pub fn shows_a_share(text: &str) -> bool {
    let text = text.to_lowercase();
    SHARING_CONTROLS.iter().any(|c| text.contains(c))
}

/// A window that pops shared content out of the meeting window ("Shared content | …").
const SHARED_CONTENT: [&str; 2] = ["shared content", "content shared by"];

/// Windows smaller than this are toolbars, notifications and the like, never what is shared.
const MIN_WINDOW: f64 = 320.0;

fn is_sharing_bar(s: &CaptureSource) -> bool {
    let title = s.title.to_lowercase();
    s.kind == SourceKind::Window && is_teams_app(&s.app) && SHARING_BARS.iter().any(|b| title.contains(b))
}

fn is_meeting_window(s: &CaptureSource) -> bool {
    if s.kind != SourceKind::Window || !is_teams_app(&s.app) || is_sharing_bar(s) {
        return false;
    }
    if s.bounds.width < MIN_WINDOW || s.bounds.height < MIN_WINDOW * 0.6 {
        return false;
    }
    let title = s.title.to_lowercase();
    let first = title.split('|').next().unwrap_or("").trim();
    !title.is_empty() && !NOT_A_MEETING.contains(&first)
}

fn is_shared_content(s: &CaptureSource) -> bool {
    let title = s.title.to_lowercase();
    SHARED_CONTENT.iter().any(|c| title.contains(c))
}

/// The display a window is on: by its display id, else the display its middle falls in.
fn display_of<'a>(sources: &'a [CaptureSource], window: &CaptureSource) -> Option<&'a CaptureSource> {
    let displays = || sources.iter().filter(|s| s.kind == SourceKind::Display);
    displays().find(|d| d.id == window.display).or_else(|| displays().find(|d| d.bounds.contains(&window.bounds)))
}

/// Picks what to capture from the sources on screen, in this order (SC5): the display with the
/// sharing bar, without the bar; Teams' pop-out with shared content, else its meeting window (the
/// largest); the display that holds the active window, else the first display.
pub fn choose(sources: &[CaptureSource]) -> Option<Target> {
    if let Some(bar) = sources.iter().find(|s| is_sharing_bar(s)) {
        if let Some(display) = display_of(sources, bar) {
            return Some(Target { source: display.id.clone(), exclude: vec![bar.id.clone()], reason: Reason::YouShare });
        }
    }
    let area = |s: &&CaptureSource| s.bounds.width * s.bounds.height;
    let meetings: Vec<&CaptureSource> = sources.iter().filter(|s| is_meeting_window(s)).collect();
    let best = meetings
        .iter()
        .copied()
        .filter(|s| is_shared_content(s))
        .max_by(|a, b| area(a).total_cmp(&area(b)))
        .or_else(|| meetings.iter().copied().max_by(|a, b| area(a).total_cmp(&area(b))));
    if let Some(window) = best {
        return Some(Target { source: window.id.clone(), exclude: Vec::new(), reason: Reason::MeetingWindow });
    }
    let displays: Vec<&CaptureSource> = sources.iter().filter(|s| s.kind == SourceKind::Display).collect();
    let focused_window = sources.iter().find(|s| s.kind == SourceKind::Window && s.focused);
    let display = focused_window
        .and_then(|w| display_of(sources, w))
        .or_else(|| displays.iter().copied().find(|d| d.focused))
        .or_else(|| displays.first().copied())?;
    Some(Target { source: display.id.clone(), exclude: Vec::new(), reason: Reason::ActiveDisplay })
}

#[cfg(test)]
mod tests {

    #[test]
    fn teams_sharing_controls_tell_a_share_from_the_video_tiles() {
        // Read on real screenshots of Teams' meeting window (2026-12-01).
        let gallery = "AEM platform - EPIC sync | ... | 05:15 | More | Share | Leave | Copilot | React | People | Camera | Meeting chat";
        let sharing = "AEM platform - EPIC sync | 08:46 | Pop out | More | Share | Copilot | Mic | Leave | People | …ake control Annotate";
        assert!(!shows_a_share(gallery));
        assert!(shows_a_share(sharing));
        assert!(shows_a_share("Besturing overnemen | Aantekeningen"));
    }

    use super::*;
    use crate::ports::Rect;

    fn display(id: &str, x: f64, focused: bool) -> CaptureSource {
        CaptureSource {
            id: id.into(),
            kind: SourceKind::Display,
            app: String::new(),
            title: String::new(),
            bounds: Rect { x, y: 0.0, width: 1920.0, height: 1080.0 },
            display: id.into(),
            focused,
        }
    }

    fn window(id: &str, app: &str, title: &str, display: &str, bounds: (f64, f64, f64, f64)) -> CaptureSource {
        CaptureSource {
            id: id.into(),
            kind: SourceKind::Window,
            app: app.into(),
            title: title.into(),
            bounds: Rect { x: bounds.0, y: bounds.1, width: bounds.2, height: bounds.3 },
            display: display.into(),
            focused: false,
        }
    }

    #[test]
    fn knows_teams_by_its_process_names() {
        for name in ["ms-teams.exe", "Teams.exe", "MSTeams", "Microsoft Teams", "ms-teams"] {
            assert!(is_teams_app(name), "{name}");
        }
        assert!(!is_teams_app("zoom.us") && !is_teams_app("Steams"));
    }

    #[test]
    fn while_you_share_the_display_with_the_sharing_bar_without_the_bar() {
        let sources = vec![
            display("d1", 0.0, true),
            display("d2", 1920.0, false),
            window("bar", "MSTeams", "Sharing control bar | Microsoft Teams", "", (2400.0, 0.0, 500.0, 60.0)),
            window("meeting", "MSTeams", "Weekly sync | Microsoft Teams", "d1", (0.0, 0.0, 1200.0, 800.0)),
        ];
        let target = choose(&sources).unwrap();
        assert_eq!(target, Target { source: "d2".into(), exclude: vec!["bar".into()], reason: Reason::YouShare });
    }

    #[test]
    fn the_new_teams_presenter_toolbar_counts_too() {
        let sources = vec![display("d1", 0.0, true), window("bar", "ms-teams.exe", "Presenter toolbar", "d1", (700.0, 0.0, 520.0, 50.0))];
        assert_eq!(choose(&sources).unwrap().reason, Reason::YouShare);
    }

    #[test]
    fn while_someone_else_shares_the_meeting_window() {
        let sources = vec![
            display("d1", 0.0, true),
            window("main", "MSTeams", "Chat | Microsoft Teams", "d1", (0.0, 0.0, 1600.0, 1000.0)),
            window("meeting", "MSTeams", "Weekly sync | Microsoft Teams", "d1", (100.0, 100.0, 1200.0, 800.0)),
            window("other", "Safari", "News", "d1", (0.0, 0.0, 1900.0, 1000.0)),
        ];
        let target = choose(&sources).unwrap();
        assert_eq!((target.source.as_str(), target.reason), ("meeting", Reason::MeetingWindow));
    }

    #[test]
    fn a_popped_out_shared_content_window_wins_over_the_meeting_window() {
        let sources = vec![
            display("d1", 0.0, true),
            window("meeting", "MSTeams", "Weekly sync | Microsoft Teams", "d1", (0.0, 0.0, 1600.0, 1000.0)),
            window("content", "MSTeams", "Shared content | Weekly sync | Microsoft Teams", "d1", (0.0, 0.0, 1000.0, 700.0)),
        ];
        assert_eq!(choose(&sources).unwrap().source, "content");
    }

    #[test]
    fn small_teams_windows_are_not_meetings() {
        let sources = vec![
            display("d1", 0.0, false),
            display("d2", 1920.0, true),
            window("toast", "MSTeams", "Weekly sync is starting", "d1", (0.0, 0.0, 300.0, 120.0)),
        ];
        assert_eq!(choose(&sources).unwrap(), Target { source: "d2".into(), exclude: vec![], reason: Reason::ActiveDisplay });
    }

    #[test]
    fn without_teams_the_display_of_the_active_window() {
        let mut focused = window("editor", "Code", "notes.md", "", (2000.0, 100.0, 800.0, 600.0));
        focused.focused = true;
        let sources = vec![display("d1", 0.0, false), display("d2", 1920.0, false), focused];
        assert_eq!(choose(&sources).unwrap().source, "d2");
        assert_eq!(choose(&[display("d1", 0.0, false)]).unwrap().source, "d1");
        assert_eq!(choose(&[]), None);
    }
}

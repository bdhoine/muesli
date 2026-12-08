//! The `muesli` command: each read and manage command gives what its MCP tool gives, on the data
//! of `fixtures/mcp`; management is audited as `cli`; exit codes; and, over a real channel to a
//! real engine with the fakes, start, follow, stop and the refusals.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use muesli_cli::Context;
use muesli_core::ports::Trash;
use muesli_core::Paths;
use muesli_platform_fake::FolderTrash;
use muesli_tools::Tools;
use serde_json::{json, Map, Value};

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

struct Setup {
    dir: tempfile::TempDir,
    context: Context,
    /// The MCP tools on a second copy of the data, given the same calls in the same order.
    mirror: (tempfile::TempDir, Tools),
}

impl Setup {
    /// A copy of the MCP fixtures' support folder, with no app listening.
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let support = dir.path().join("support");
        copy_dir(&fixtures().join("mcp/support"), &support);
        let paths = Paths::new(&support, dir.path().join("transcripts"));
        let trash: Arc<dyn Trash> = Arc::new(FolderTrash::new(dir.path().join("Trash"), "Trash"));
        let channel = dir.path().join("none.sock").to_string_lossy().into_owned();
        let other = tempfile::tempdir().unwrap();
        let support = other.path().join("support");
        copy_dir(&fixtures().join("mcp/support"), &support);
        let tools = Tools::new(
            Paths::new(&support, other.path().join("transcripts")),
            Arc::new(FolderTrash::new(other.path().join("Trash"), "Trash")),
        );
        Self { context: Context { paths, channel, trash }, dir, mirror: (other, tools) }
    }

    fn run(&self, args: &[&str]) -> (i32, String, String) {
        let mut argv = vec!["muesli".to_string()];
        argv.extend(args.iter().map(|a| a.to_string()));
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = muesli_cli::run(&argv, &self.context, &mut out, &mut err);
        (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
    }

    /// What the MCP tool says on the mirror copy.
    fn tool(&self, name: &str, args: Value) -> String {
        let args: Map<String, Value> = args.as_object().cloned().unwrap_or_default();
        self.mirror.1.call(name, &args).unwrap()
    }
}

fn same_json(a: &str, b: &str) {
    assert_eq!(serde_json::from_str::<Value>(a).unwrap(), serde_json::from_str::<Value>(b).unwrap());
}

#[test]
fn the_read_commands_give_what_the_mcp_tools_give() {
    let s = Setup::new();
    let (code, out, _) = s.run(&["list", "--json"]);
    assert_eq!(code, 0);
    same_json(&out, &s.tool("list_transcripts", json!({ "limit": 20 })));
    let (_, out, _) = s.run(&["list", "--json", "--limit", "1", "--state", "ready"]);
    same_json(&out, &s.tool("list_transcripts", json!({ "limit": 1, "state": "ready" })));
    let (_, out, _) = s.run(&["list", "--json", "--state", "transcribing"]);
    same_json(&out, &s.tool("list_transcripts", json!({ "limit": 20, "state": "recording" })));

    let (code, out, _) = s.run(&["get", "alpha-1", "--json"]);
    assert_eq!(code, 0);
    same_json(&out, &s.tool("get_transcript", json!({ "id": "alpha-1", "format": "json" })));
    let (_, out, _) = s.run(&["get", "alpha-1"]);
    assert_eq!(out, s.tool("get_transcript", json!({ "id": "alpha-1" })));
    let (_, out, _) = s.run(&["get", "alpha-1", "--json", "--from", "5", "--to", "20"]);
    same_json(&out, &s.tool("get_transcript", json!({ "id": "alpha-1", "format": "json", "fromSeconds": 5, "toSeconds": 20 })));

    let (_, out, _) = s.run(&["vocabulary", "--json"]);
    same_json(&out, &s.tool("get_vocabulary", json!({})));

    let target = s.dir.path().join("shot.jpg");
    let (code, out, _) = s.run(&["screenshot", "get", "alpha-1", target.to_str().unwrap(), "--index", "1", "--json"]);
    assert_eq!(code, 0, "{out}");
    assert!(std::fs::read(&target).unwrap().starts_with(&[0xFF, 0xD8]), "a JPEG");
    assert_eq!(serde_json::from_str::<Value>(&out).unwrap()["text"], "Quarterly roadmap\nLocalVQE removes the echo");
}

#[test]
fn a_long_transcript_is_read_whole() {
    let s = Setup::new();
    let mut m = muesli_core::store::MeetingStore::new(&s.context.paths).load("beta-2").unwrap();
    m.transcript = (0..2000)
        .map(|i| muesli_core::TranscriptSegment {
            start: i as f64,
            end: i as f64 + 1.0,
            speaker: "You".into(),
            text: format!("Sentence number {i} is a fairly ordinary one, said at length."),
        })
        .collect();
    muesli_core::store::MeetingStore::new(&s.context.paths).save(&m);
    let (_, out, _) = s.run(&["get", "beta-2", "--json"]);
    let all: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(all["segments"].as_array().unwrap().len(), 2000);
    assert_eq!(all["truncated"], false);
    let (_, text, _) = s.run(&["get", "beta-2"]);
    assert!(text.contains("Sentence number 0 ") && text.contains("Sentence number 1999 "));
    assert!(!text.contains("[truncated"));
}

#[test]
fn the_manage_commands_match_their_tools_and_are_audited_as_cli() {
    let s = Setup::new();
    let (code, out, _) = s.run(&["rename", "beta-2", "Renamed call", "--json"]);
    assert_eq!(code, 0);
    same_json(&out, &s.tool("rename_transcript", json!({ "id": "beta-2", "title": "Renamed call" })));
    let (_, out, _) = s.run(&["attendees", "beta-2", "Ann", "Bob", "--json"]);
    same_json(&out, &s.tool("set_attendees", json!({ "id": "beta-2", "attendees": ["Ann", "Bob"] })));
    let (_, out, _) = s.run(&["meta", "set", "beta-2", "Ticket", "https://example.com/42", "--json"]);
    same_json(&out, &s.tool("set_metadata", json!({ "id": "beta-2", "key": "Ticket", "value": "https://example.com/42" })));
    let (code, out, _) = s.run(&["meta", "set", "beta-2", "Room", "Blue room"]);
    assert_eq!(code, 0);
    s.tool("set_metadata", json!({ "id": "beta-2", "key": "Room", "value": "Blue room" }));
    assert_eq!(out.trim(), "Ticket: https://example.com/42\nRoom: Blue room");
    let (_, out, _) = s.run(&["meta", "remove", "beta-2", "room", "--json"]);
    same_json(&out, &s.tool("remove_metadata", json!({ "id": "beta-2", "key": "room" })));
    let (_, text, _) = s.run(&["get", "beta-2"]);
    assert!(text.contains("- Metadata:\n  - Ticket: https://example.com/42\n"), "{text}");
    let (code, _, err) = s.run(&["meta", "remove", "beta-2", "Nobody"]);
    assert_eq!(code, 1);
    assert!(err.contains("Names: Ticket."), "{err}");
    let (_, out, _) = s.run(&["speaker", "beta-2", "Others", "Ann", "--json"]);
    same_json(&out, &s.tool("rename_speaker", json!({ "id": "beta-2", "from": "Others", "to": "Ann" })));
    let (_, out, _) = s.run(&["vocabulary", "add", "LocalVQE", "Muesli", "--json"]);
    same_json(&out, &s.tool("update_vocabulary", json!({ "add": ["LocalVQE", "Muesli"] })));
    let (_, out, _) = s.run(&["vocabulary", "remove", "Muesli", "--json"]);
    same_json(&out, &s.tool("update_vocabulary", json!({ "remove": ["Muesli"] })));
    let (code, out, err) = s.run(&["delete", "beta-2"]);
    assert_eq!(code, 0, "{err}");
    s.tool("delete_transcript", json!({ "id": "beta-2" }));
    assert!(out.contains("Moved") && out.contains("to the Trash"), "{out}");
    assert!(!s.context.paths.meetings().join("beta-2.json").exists());

    let log = std::fs::read_to_string(s.context.paths.audit_log()).unwrap();
    let lines: Vec<Value> = log.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(lines.len(), 10, "every management call, refused ones too");
    assert!(lines.iter().all(|l| l["source"] == "cli"));
    assert_eq!(lines[0]["tool"], "rename_transcript");
    assert_eq!(lines[0]["meetingId"], "beta-2");
    assert_eq!(lines[2]["tool"], "set_metadata");
    assert_eq!(lines[5]["tool"], "remove_metadata");
    assert_eq!(lines[9]["tool"], "delete_transcript");
}

#[test]
fn a_meeting_still_being_transcribed_cannot_be_changed_and_reads_do_not_audit() {
    let s = Setup::new();
    let (code, _, err) = s.run(&["rename", "gamma-3", "No"]);
    assert_eq!(code, 1);
    assert!(!err.is_empty());
    s.run(&["list"]);
    s.run(&["get", "alpha-1"]);
    let log = std::fs::read_to_string(s.context.paths.audit_log()).unwrap();
    assert_eq!(log.lines().count(), 1, "only the management call");
}

#[test]
fn everything_needs_the_assistants_switch_and_says_how_to_turn_it_on() {
    let s = Setup::new();
    std::fs::write(s.context.paths.config(), r#"{"mcpEnabled": false, "onboardingDone": true}"#).unwrap();
    for args in [&["list"][..], &["get", "alpha-1"], &["rename", "alpha-1", "x"], &["vocabulary"], &["delete", "alpha-1"]] {
        let (code, out, err) = s.run(args);
        assert_eq!((code, out.as_str()), (1, ""), "{args:?}");
        assert!(err.contains("Settings > AI Assistants"), "{err}");
    }
    assert!(s.context.paths.meetings().join("alpha-1.json").exists());
}

#[test]
fn exit_codes_are_0_1_and_2_and_errors_go_to_stderr() {
    let s = Setup::new();
    assert_eq!(s.run(&["list"]).0, 0);
    let (code, out, err) = s.run(&["get", "nope"]);
    assert_eq!((code, out.as_str()), (1, ""));
    assert!(err.contains("No meeting"));
    let (code, out, err) = s.run(&["frobnicate"]);
    assert_eq!((code, out.as_str()), (2, ""));
    assert!(err.contains("frobnicate"));
    assert_eq!(s.run(&["rename", "only-one-argument"]).0, 2);
    let (code, out, _) = s.run(&["--help"]);
    assert_eq!(code, 0);
    assert!(out.contains("transcrib") && !out.to_lowercase().contains("record"), "the words are transcribe/transcribing:\n{out}");
}

#[test]
fn nothing_the_command_prints_says_record() {
    let s = Setup::new();
    for args in [&["start", "--help"][..], &["stop", "--help"], &["follow", "--help"], &["import", "--help"], &["list", "--help"]] {
        let (_, out, _) = s.run(args);
        assert!(!out.to_lowercase().contains("record"), "{args:?}:\n{out}");
    }
    let (_, out, _) = s.run(&["list"]);
    assert!(out.contains("transcribing"), "the state is said as transcribing:\n{out}");
}

#[test]
fn commands_that_need_the_app_say_it_is_not_running_and_exit_1() {
    let s = Setup::new();
    let dir = s.dir.path().join("a.wav");
    for args in
        [&["status"][..], &["follow"], &["start"], &["stop"], &["pause"], &["resume"], &["screenshot"], &["import", dir.to_str().unwrap()]]
    {
        let (code, out, err) = s.run(args);
        assert_eq!((code, out.as_str()), (1, ""), "{args:?}");
        assert_eq!(err.trim(), "Muesli is not running. Open it first.");
    }
}

#[test]
fn completions_are_printed_for_each_shell() {
    let s = Setup::new();
    for shell in ["zsh", "bash", "fish", "powershell"] {
        let (code, out, _) = s.run(&["completions", shell]);
        assert_eq!(code, 0);
        assert!(out.contains("muesli"), "{shell}");
    }
    assert_eq!(s.run(&["completions", "tcsh"]).0, 2);
}

#[test]
fn doctor_names_what_is_missing() {
    let s = Setup::new();
    let (code, out, _) = s.run(&["doctor"]);
    assert_eq!(code, 1);
    assert!(out.contains("FAIL Muesli is running"), "{out}");
    assert!(out.contains("FAIL Terminal control is on"), "{out}");
    assert!(out.contains("ok   AI assistant access is on"), "{out}");
    assert!(out.contains("3 meeting(s) visible"), "{out}");
    let (_, json, _) = s.run(&["doctor", "--json"]);
    let v: Value = serde_json::from_str(&json).unwrap();
    assert_eq!(v["ok"], false);
    assert_eq!(v["meetings"], 3);
}

#[cfg(unix)]
mod with_the_app {
    use super::*;
    use muesli_core::Preferences;
    use muesli_engine::fake::{FakeSpeech, RecordingHost};
    use muesli_engine::{Engine, Options};
    use muesli_platform_fake::FakePlatform;

    /// A running engine with the fakes, listening on a real socket.
    fn app(terminal: bool) -> (Setup, Arc<Engine>, muesli_channel::Listener, FakePlatform) {
        let s = Setup::new();
        let fakes = FakePlatform::new(&s.dir.path().join("fake"));
        let paths = Paths::from_platform(&*fakes.paths);
        std::fs::create_dir_all(&paths.support).unwrap();
        Preferences { onboarding_done: true, mcp_enabled: true, terminal_control: terminal, ..Default::default() }.save(&paths).unwrap();
        let engine = Engine::new(
            fakes.platform(),
            Arc::new(FakeSpeech::ready()),
            Arc::new(RecordingHost::default()),
            Options::new(vec!["en".into()]),
        );
        engine.start();
        let channel = s.dir.path().join("muesli.sock").to_string_lossy().into_owned();
        let for_channel = engine.clone();
        let listener = muesli_channel::listen(&channel, Arc::new(move |line, out| for_channel.serve_line(line, out))).unwrap();
        let mut s = s;
        s.context.channel = channel;
        (s, engine, listener, fakes)
    }

    #[test]
    fn start_follow_and_stop_over_the_channel() {
        let (s, _engine, _listener, fakes) = app(true);
        let (code, out, _) = s.run(&["status"]);
        assert_eq!(code, 0);
        assert!(out.contains("idle"), "{out}");

        let (code, id, err) = s.run(&["start", "--title", "From the terminal"]);
        assert_eq!(code, 0, "{err}");
        assert!(!id.trim().is_empty());
        let (code, again, err) = s.run(&["start"]);
        assert_eq!((code, again.trim()), (0, id.trim()));
        assert!(err.contains("Already transcribing"), "{err}");
        let (_, status, _) = s.run(&["status"]);
        assert!(status.contains("transcribing") && status.contains("From the terminal"), "{status}");

        // Follow in the background, talk, then stop: the stream ends with the saved transcript.
        let context = Context { paths: s.context.paths.clone(), channel: s.context.channel.clone(), trash: s.context.trash.clone() };
        let follower = std::thread::spawn(move || {
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let code = muesli_cli::run(&["muesli".into(), "follow".into(), "--json".into()], &context, &mut out, &mut err);
            (code, String::from_utf8(out).unwrap())
        });
        std::thread::sleep(std::time::Duration::from_millis(300));
        fakes.mic.feed_seconds(6.0);
        fakes.system_audio.feed_seconds(6.0);
        std::thread::sleep(std::time::Duration::from_millis(500));
        let (code, stopped, err) = s.run(&["stop"]);
        assert_eq!(code, 0, "{err}");
        let lines: Vec<&str> = stopped.lines().collect();
        assert_eq!(lines[0], id.trim());
        assert!(Path::new(lines[1]).exists(), "the transcript path: {stopped}");

        let (code, streamed) = follower.join().unwrap();
        assert_eq!(code, 0);
        let events: Vec<Value> = streamed.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert_eq!(events.first().unwrap()["event"], "started");
        assert_eq!(events.last().unwrap()["event"], "stopped");
        assert!(events.iter().any(|e| e["event"] == "block"), "{streamed}");
        let (_, again, _) = s.run(&["stop"]);
        assert_eq!(again, "");
    }

    #[test]
    fn pause_and_resume_over_the_channel() {
        let (s, _engine, _listener, fakes) = app(true);
        let (code, _, err) = s.run(&["pause"]);
        assert_eq!(code, 1);
        assert!(err.contains("not transcribing"), "{err}");
        assert_eq!(s.run(&["start"]).0, 0);
        let (code, out, err) = s.run(&["pause"]);
        assert_eq!((code, out.trim()), (0, "Paused."), "{err}");
        assert!(!fakes.mic.is_running() && !fakes.system_audio.is_running(), "both streams are released");
        let (_, status, _) = s.run(&["status"]);
        assert!(status.contains("paused"), "{status}");
        assert_eq!(s.run(&["pause"]).1.trim(), "Already paused.");
        let (code, out, err) = s.run(&["resume"]);
        assert_eq!((code, out.trim()), (0, "Resumed."), "{err}");
        assert!(fakes.mic.is_running() && fakes.system_audio.is_running());
        assert_eq!(s.run(&["resume"]).1.trim(), "Not paused.");
        assert_eq!(s.run(&["stop"]).0, 0);
    }

    #[test]
    fn terminal_control_off_refuses_and_says_where_to_turn_it_on() {
        let (s, engine, _listener, _fakes) = app(false);
        for args in [&["start"][..], &["stop"], &["pause"], &["resume"], &["screenshot"]] {
            let (code, out, err) = s.run(args);
            assert_eq!((code, out.as_str()), (1, ""), "{args:?}");
            assert!(err.contains("Settings > Terminal"), "{err}");
        }
        assert!(!engine.app_status().app_state.contains("recording"));
        let (code, _, err) = s.run(&["import", s.dir.path().join("x.wav").to_str().unwrap()]);
        assert_eq!(code, 1);
        assert!(err.contains("Settings > Terminal"));
        assert_eq!(s.run(&["status"]).0, 0, "status needs only the assistants switch");
    }
}

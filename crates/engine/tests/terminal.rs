//! The `muesli` command's side of the app (REQUIREMENTS section 3d): control requests, the follow
//! stream, the protocol and Settings > Terminal, against the fakes.

mod common;

use std::path::PathBuf;
use std::sync::atomic::Ordering;

use common::{wait_for, Harness};
use muesli_core::control::{version_refusal, Command, Event, Line, Reply, Request, PROTOCOL_VERSION};
use muesli_core::ports::{Access, Permission};
use muesli_core::{Preferences, ScreenshotMode};
use muesli_engine::fake::FakeSpeech;
use muesli_engine::{Follower, Intent};
use muesli_platform_fake::FakePlatform;

/// Setup done, the model ready, with the switches as given.
fn with(terminal: bool, mcp: bool, screenshots: ScreenshotMode) -> Harness {
    let dir = tempfile::tempdir().unwrap();
    let fakes = FakePlatform::new(dir.path());
    let paths = muesli_core::Paths::from_platform(&*fakes.paths);
    std::fs::create_dir_all(&paths.support).unwrap();
    Preferences { onboarding_done: true, terminal_control: terminal, mcp_enabled: mcp, screenshots, ..Default::default() }
        .save(&paths)
        .unwrap();
    Harness::with(dir, fakes, FakeSpeech::ready())
}

fn controlled() -> Harness {
    with(true, true, ScreenshotMode::Manual)
}

fn start(h: &Harness) -> Reply {
    h.engine.control(Command::Start { title: Some("Weekly sync".into()) })
}

fn error(reply: Reply) -> String {
    assert!(!reply.ok, "expected a refusal: {reply:?}");
    reply.error.unwrap()
}

#[test]
fn nothing_but_status_and_follow_works_while_terminal_control_is_off() {
    let h = with(false, true, ScreenshotMode::Manual);
    let off = "Terminal control is switched off in Muesli. Turn it on in Muesli > Settings > Terminal.";
    assert_eq!(error(start(&h)), off);
    assert_eq!(error(h.engine.control(Command::Stop)), off);
    assert_eq!(error(h.engine.control(Command::Import { paths: vec![PathBuf::from("/x.wav")] })), off);
    assert_eq!(error(h.engine.control(Command::Screenshot)), off);
    assert!(h.idle(), "nothing started");
    let status = h.engine.control(Command::Status);
    assert!(status.ok);
    assert_eq!(status.status.unwrap()["terminalControl"], false);
}

#[test]
fn status_and_follow_need_the_assistants_switch() {
    let h = with(true, false, ScreenshotMode::Manual);
    let off = "AI assistant access is switched off in Muesli. Turn it on in Muesli > Settings > AI Assistants.";
    assert_eq!(error(h.engine.control(Command::Status)), off);
    assert_eq!(error(*h.engine.follow(false, false).err().unwrap()), off);
    // Starting needs only Terminal control.
    assert!(start(&h).ok);
}

#[test]
fn start_goes_through_the_engine_with_the_title_and_says_the_meeting_id() {
    let h = controlled();
    let reply = start(&h);
    assert!(reply.ok, "{reply:?}");
    let id = reply.id.expect("the meeting id");
    assert!(h.transcribing());
    let view = h.engine.main_view();
    assert_eq!(view.live.as_ref().unwrap().id, id);
    assert_eq!(view.reader.unwrap().title, "Weekly sync");
}

#[test]
fn starting_while_transcribing_says_so_and_gives_the_current_id() {
    let h = controlled();
    let first = start(&h).id.unwrap();
    let again = h.engine.control(Command::Start { title: None });
    assert!(again.ok);
    assert_eq!(again.id.unwrap(), first);
    assert_eq!(again.message.unwrap(), "Already transcribing.");
}

#[test]
fn start_is_refused_without_a_model_and_asks_for_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let fakes = FakePlatform::new(dir.path());
    let paths = muesli_core::Paths::from_platform(&*fakes.paths);
    std::fs::create_dir_all(&paths.support).unwrap();
    Preferences { onboarding_done: true, terminal_control: true, ..Default::default() }.save(&paths).unwrap();
    let h = Harness::with(dir, fakes, FakeSpeech::missing(1000));
    assert_eq!(error(start(&h)), "The speech model is not ready yet. Wait for Muesli to finish downloading it.");
    assert!(!h.transcribing());
}

#[test]
fn start_is_refused_for_each_missing_permission_and_never_asks() {
    for (permission, name) in [(Permission::Microphone, "Microphone"), (Permission::SystemAudio, "System audio")] {
        for access in [Access::NotAsked, Access::Denied] {
            let h = controlled();
            h.fakes.permissions.set(permission, access);
            let why = error(start(&h));
            assert!(why.contains(&format!("the {name} permission")) && why.contains("Settings > Permissions"), "{why}");
            assert!(h.idle());
            assert!(h.fakes.permissions.requests().is_empty(), "the command never asks for a permission");
        }
    }
}

#[test]
fn stop_while_idle_says_so_and_stop_gives_the_id_and_the_transcript() {
    let h = controlled();
    let idle = h.engine.control(Command::Stop);
    assert!(idle.ok);
    assert_eq!(idle.message.unwrap(), "Not transcribing.");

    let id = start(&h).id.unwrap();
    h.talk(5.0);
    let stopped = h.engine.control(Command::Stop);
    assert!(stopped.ok, "{stopped:?}");
    assert_eq!(stopped.id.unwrap(), id);
    let path = PathBuf::from(stopped.path.expect("the exported transcript"));
    assert!(path.exists(), "{path:?}");
    assert!(h.idle());
}

#[test]
fn a_screenshot_is_refused_without_the_permission_and_nothing_asks() {
    let h = controlled();
    assert_eq!(error(h.engine.control(Command::Screenshot)), "Screenshots are taken while transcribing.");
    start(&h);
    h.fakes.permissions.set(Permission::ScreenRecording, Access::NotAsked);
    assert_eq!(error(h.engine.control(Command::Screenshot)), "Allow Screen Recording in Settings to take screenshots.");
    assert!(h.fakes.permissions.requests().is_empty());
    assert!(h.fakes.screen.captures().is_empty());
    h.fakes.permissions.set(Permission::ScreenRecording, Access::Allowed);
    assert!(h.engine.control(Command::Screenshot).ok);
}

#[test]
fn a_screenshot_is_refused_while_screenshots_are_off() {
    let h = with(true, true, ScreenshotMode::Off);
    start(&h);
    assert_eq!(error(h.engine.control(Command::Screenshot)), "Screenshots are off in Settings.");
}

#[test]
fn import_queues_absolute_audio_files_and_never_moves_them() {
    let h = controlled();
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("Interview.wav");
    std::fs::copy(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/audio/tone-stereo-48k.wav"), &file).unwrap();
    assert!(error(h.engine.control(Command::Import { paths: vec![PathBuf::from("relative.wav")] })).contains("absolute"));
    assert!(error(h.engine.control(Command::Import { paths: vec![dir.path().join("none.wav")] })).contains("not a file"));
    let notes = dir.path().join("notes.txt");
    std::fs::write(&notes, "x").unwrap();
    assert!(error(h.engine.control(Command::Import { paths: vec![notes] })).contains("not an audio file"));

    let reply = h.engine.control(Command::Import { paths: vec![file.clone()] });
    assert!(reply.ok, "{reply:?}");
    wait_for("imported", || h.engine.main_view().imports.is_empty());
    assert_eq!(h.engine.main_view().meetings.len(), 1);
    assert!(file.exists());
}

/// Polls until `done` says enough events came, with a limit.
fn collect(follower: &mut Follower, done: impl Fn(&[Event]) -> bool) -> Vec<Event> {
    let mut all = Vec::new();
    wait_for("events", || {
        all.extend(follower.poll());
        done(&all)
    });
    all
}

#[test]
fn follow_streams_the_blocks_the_lag_the_screenshot_the_final_pass_and_the_stop_in_order() {
    let h = controlled();
    let mut follower = h.engine.follow(false, false).expect("waits for a start");
    assert!(follower.poll().is_empty() && !follower.finished());

    let id = start(&h).id.unwrap();
    let mut events = collect(&mut follower, |e| e.iter().any(|e| matches!(e, Event::Started { .. })));
    assert!(matches!(&events[0], Event::Started { id: got, title } if *got == id && title == "Weekly sync"));

    // A slow computer: more than a minute of speech waits.
    h.speech.hold_live.store(true, Ordering::SeqCst);
    h.talk(70.0);
    assert!(h.engine.control(Command::Screenshot).ok);
    events.extend(collect(&mut follower, |e| e.iter().any(|e| matches!(e, Event::Screenshot))));
    h.speech.hold_live.store(false, Ordering::SeqCst);
    events.extend(collect(&mut follower, |e| {
        e.iter().any(|e| matches!(e, Event::Lag { minutes } if *minutes > 0)) && e.iter().any(|e| matches!(e, Event::Lag { minutes: 0 }))
    }));
    wait_for("the blocks", || h.engine.main_view().reader.is_some_and(|r| r.lines.len() >= 2));

    let stopper = std::thread::spawn({
        let engine = h.engine.clone();
        move || engine.control(Command::Stop)
    });
    events.extend(collect(&mut follower, |e| e.iter().any(|e| matches!(e, Event::Stopped { .. }))));
    assert!(follower.finished());
    assert!(stopper.join().unwrap().ok);

    let blocks: Vec<_> = events
        .iter()
        .filter_map(|e| if let Event::Block { speaker, text, .. } = e { Some((speaker.as_str(), text)) } else { None })
        .collect();
    assert!(blocks.iter().any(|(s, _)| *s == "You") && blocks.iter().any(|(s, _)| *s == "Others"), "{blocks:?}");
    let position = |f: &dyn Fn(&Event) -> bool| events.iter().position(f).unwrap_or_else(|| panic!("missing event in {events:?}"));
    let started = position(&|e| matches!(e, Event::Started { .. }));
    let shot = position(&|e| matches!(e, Event::Screenshot));
    let lag = position(&|e| matches!(e, Event::Lag { minutes } if *minutes > 0));
    let finalizing = position(&|e| matches!(e, Event::Finalizing { percent: 100 }));
    let stopped = position(&|e| matches!(e, Event::Stopped { .. }));
    assert!(started < shot && shot < lag && lag < finalizing && finalizing < stopped, "{events:?}");
    assert!(matches!(events.last().unwrap(), Event::Stopped { id: got, path: Some(_) } if *got == id));
}

#[test]
fn detaching_does_not_stop_transcribing_and_once_returns_when_idle() {
    let h = controlled();
    let idle = h.engine.follow(true, false).err().expect("nothing to follow");
    assert!(idle.ok);
    assert_eq!(idle.message.unwrap(), "Not transcribing.");

    start(&h);
    let follower = h.engine.follow(true, false).expect("following");
    drop(follower);
    h.talk(5.0);
    assert!(h.transcribing(), "Ctrl+C only detaches");
    let mut again = h.engine.follow(false, false).unwrap();
    assert!(matches!(again.poll().first(), Some(Event::Started { .. })), "a follower that joins late hears of the meeting under way");
}

#[test]
fn follow_ends_with_the_imports() {
    let h = controlled();
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("Interview.wav");
    std::fs::copy(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/audio/tone-stereo-48k.wav"), &file).unwrap();
    assert!(h.engine.follow(false, true).err().unwrap().ok, "nothing is being imported");
    h.speech.hold_files.store(true, Ordering::SeqCst);
    assert!(h.engine.control(Command::Import { paths: vec![file] }).ok);
    let mut follower = h.engine.follow(false, true).unwrap();
    h.speech.hold_files.store(false, Ordering::SeqCst);
    let mut seen = Vec::new();
    wait_for("the import to end", || {
        seen.extend(follower.poll());
        follower.finished()
    });
    assert!(seen.iter().any(|e| matches!(e, Event::Import { file, percent: 100 } if file == "Interview.wav")), "{seen:?}");
}

#[test]
fn requests_round_trip_and_another_protocol_version_is_refused() {
    for command in [
        Command::Status,
        Command::Start { title: Some("A".into()) },
        Command::Start { title: None },
        Command::Stop,
        Command::Import { paths: vec![PathBuf::from("/a.wav")] },
        Command::Screenshot,
        Command::Follow { once: true, imports: false },
    ] {
        let line = serde_json::to_string(&Request::new(command.clone())).unwrap();
        assert!(line.starts_with("{\"v\":1,"), "{line}");
        let back: Request = serde_json::from_str(&line).unwrap();
        assert_eq!(back.command, command);
    }
    let line = serde_json::to_string(&Line::new(Event::Stopped { id: "x".into(), path: None })).unwrap();
    assert_eq!(line, r#"{"v":1,"event":"stopped","id":"x","path":null}"#);
    assert!(version_refusal(PROTOCOL_VERSION + 1).error.unwrap().contains("Update the app"));
    assert!(version_refusal(PROTOCOL_VERSION - 1).error.unwrap().contains("Update the command"));
}

#[test]
fn settings_has_the_terminal_section_with_the_switch_off_and_the_switch_works() {
    let h = Harness::ready();
    *h.host.cli.lock().unwrap() = Some(PathBuf::from("/Applications/Muesli.app/Contents/MacOS/muesli"));
    let view = h.engine.settings_view().terminal;
    assert!(!view.enabled);
    assert_eq!(view.switch.title, "Terminal control");
    assert!(view.switch.detail.contains("any program on this computer"));
    let shells: Vec<_> = view.snippets.iter().map(|s| s.shell.as_str()).collect();
    assert_eq!(shells, ["zsh", "bash", "fish"], "PowerShell is for Windows");
    assert!(view.snippets[0].text.contains("/Applications/Muesli.app/Contents/MacOS/muesli"));
    assert!(view.snippets[0].text.contains("muesli completions zsh"));
    assert!(view.snippets[0].selected && !view.snippets[1].selected, "the first shell shows until one is picked");
    h.engine.intent(Intent::PickShell { name: "fish".into() });
    let picked: Vec<_> = h.engine.settings_view().terminal.snippets.iter().map(|s| s.selected).collect();
    assert_eq!(picked, [false, false, true]);
    h.engine.intent(Intent::PickShell { name: "powershell".into() });
    assert!(h.engine.settings_view().terminal.snippets[2].selected, "an unknown shell changes nothing");
    h.engine.intent(Intent::SetTerminalControl { on: true });
    assert!(h.engine.settings_view().terminal.enabled);
    assert!(h.engine.preferences().terminal_control);
}

#[test]
fn the_install_row_says_installed_not_installed_or_not_on_the_path_and_remove_undoes_install() {
    let h = Harness::ready();
    *h.host.cli.lock().unwrap() = Some(PathBuf::from("/Applications/Muesli.app/Contents/MacOS/muesli"));
    let row = || h.engine.settings_view().terminal.install.unwrap();
    assert_eq!(row().status, "Not installed");
    assert!(row().can_install && !row().can_remove);

    h.engine.intent(Intent::InstallCli);
    assert_eq!((row().status.as_str(), row().tone.as_str()), ("Installed", "ok"));
    assert!(!row().can_install && row().can_remove);

    h.fakes.cli_installer.set_on_path(false);
    assert_eq!(row().status, "Installed, but ~/.local/bin is not on your PATH");
    assert_eq!(row().hint.unwrap(), "export PATH=\"$HOME/.local/bin:$PATH\"");
    h.fakes.cli_installer.set_on_path(true);

    h.engine.intent(Intent::RemoveCli);
    assert_eq!(row().status, "Not installed");
}

#[test]
fn a_file_that_is_not_muesli_s_is_left_alone_and_said() {
    let h = Harness::ready();
    *h.host.cli.lock().unwrap() = Some(PathBuf::from("/Applications/Muesli.app/Contents/MacOS/muesli"));
    h.fakes.cli_installer.occupy();
    let row = h.engine.settings_view().terminal.install.unwrap();
    assert!(row.status.contains("already exists and is not Muesli's"));
    assert!(!row.can_install && !row.can_remove);
    h.engine.intent(Intent::InstallCli);
    assert!(h.engine.settings_view().terminal.install.unwrap().error.is_some());
}

#[test]
fn windows_adds_a_powershell_snippet() {
    let h = Harness::build(muesli_core::ports::PlatformWords::WINDOWS, true, FakeSpeech::ready());
    *h.host.cli.lock().unwrap() = Some(PathBuf::from(r"C:\Program Files\Muesli\muesli.exe"));
    let view = h.engine.settings_view().terminal;
    let shells: Vec<_> = view.snippets.iter().map(|s| s.shell.as_str()).collect();
    assert_eq!(shells, ["zsh", "bash", "fish", "powershell"]);
    assert!(view.install.unwrap().detail.contains("Path"));
}

/// Everything the app writes back for one request line.
fn answer(h: &Harness, line: &str) -> Vec<serde_json::Value> {
    let mut lines = Vec::new();
    h.engine.serve_line(line, &mut |l| {
        lines.push(serde_json::from_str(&l).unwrap());
        true
    });
    lines
}

#[test]
fn a_request_line_gets_a_reply_line_with_the_version() {
    let h = controlled();
    let replies = answer(&h, r#"{"v":1,"cmd":"start","title":"Via the channel"}"#);
    assert_eq!(replies.len(), 1);
    assert_eq!((replies[0]["v"].clone(), replies[0]["ok"].clone()), (1.into(), true.into()));
    assert!(replies[0]["id"].is_string());
    let status = answer(&h, r#"{"v":1,"cmd":"status"}"#);
    assert_eq!(status[0]["status"]["transcribing"], true);
    assert_eq!(status[0]["status"]["title"], "Via the channel");
}

#[test]
fn another_protocol_version_and_nonsense_are_refused() {
    let h = controlled();
    let newer = answer(&h, r#"{"v":2,"cmd":"stop"}"#);
    assert_eq!(newer[0]["ok"], false);
    assert!(newer[0]["error"].as_str().unwrap().contains("Update the app"));
    let older = answer(&h, r#"{"v":0,"cmd":"stop"}"#);
    assert!(older[0]["error"].as_str().unwrap().contains("Update the command"));
    let nonsense = answer(&h, "hello");
    assert_eq!(nonsense[0]["ok"], false);
    assert!(h.idle());
}

#[test]
fn a_followed_stream_is_lines_of_events_and_a_vanished_reader_detaches() {
    let h = controlled();
    start(&h);
    let mut seen = 0;
    h.engine.serve_line(r#"{"v":1,"cmd":"follow"}"#, &mut |l| {
        let event: serde_json::Value = serde_json::from_str(&l).unwrap();
        assert_eq!(event["v"], 1);
        assert_eq!(event["event"], "started");
        seen += 1;
        false // the reader is gone (Ctrl+C)
    });
    assert_eq!(seen, 1);
    assert!(h.transcribing(), "detaching never stops transcribing");
}

#[test]
fn follow_over_the_channel_needs_the_assistants_switch() {
    let h = with(true, false, ScreenshotMode::Manual);
    let replies = answer(&h, r#"{"v":1,"cmd":"follow","once":true}"#);
    assert_eq!(replies[0]["ok"], false);
    assert!(replies[0]["error"].as_str().unwrap().contains("AI Assistants"));
}

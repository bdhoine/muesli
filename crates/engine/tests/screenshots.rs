//! Screenshots of what is shared in a call (REQUIREMENTS section 3c): the setting, the menu, the
//! camera button and shortcut, new slides in Automatic mode, the permission, deleting one.

mod common;

use common::{wait_for, Harness};
use muesli_core::ports::{Access, Permission, PlatformWords, TrayItem};
use muesli_core::store::{MeetingStore, Store};
use muesli_core::{MeetingState, Preferences, ScreenshotKind, ScreenshotMode};
use muesli_engine::fake::{FakeSpeech, HostCall};
use muesli_engine::{Intent, TOAST_SECONDS};
use muesli_platform_fake::{FakePlatform, Picture};

/// Setup done, the model ready, screenshots in `mode`.
fn with_mode(mode: ScreenshotMode) -> Harness {
    let dir = tempfile::tempdir().unwrap();
    let fakes = FakePlatform::new(dir.path());
    let paths = muesli_core::Paths::from_platform(&*fakes.paths);
    std::fs::create_dir_all(&paths.support).unwrap();
    Preferences { onboarding_done: true, screenshots: mode, ..Default::default() }.save(&paths).unwrap();
    Harness::with(dir, fakes, FakeSpeech::ready())
}

fn transcribing(mode: ScreenshotMode) -> Harness {
    let h = with_mode(mode);
    h.engine.intent(Intent::StartTranscribing { title: None });
    wait_for("transcribing", || h.transcribing());
    h
}

fn live(h: &Harness) -> muesli_core::Meeting {
    let id = h.engine.main_view().live.expect("a live meeting").id;
    MeetingStore::new(&h.engine.paths()).load(&id).unwrap()
}

fn has_menu_item(h: &Harness, label: &str) -> Option<bool> {
    h.engine.menu().items.into_iter().find_map(|i| match i {
        TrayItem::Action { label: l, enabled, .. } if l == label => Some(enabled),
        _ => None,
    })
}

#[test]
fn screenshots_are_off_until_chosen() {
    let h = Harness::ready();
    assert_eq!(h.engine.preferences().screenshots, ScreenshotMode::Off);
    h.engine.intent(Intent::StartTranscribing { title: None });
    wait_for("transcribing", || h.transcribing());
    assert_eq!(has_menu_item(&h, "Take Screenshot"), None, "no menu item while off");
    assert_eq!(h.engine.main_view().reader.unwrap().screenshot, None, "no camera button while off");
    h.engine.intent(Intent::TakeScreenshot);
    assert!(live(&h).screenshots.is_empty());
    h.advance(30);
    assert!(h.fakes.screen.captures().is_empty(), "nothing is ever captured while off");
    assert_eq!(h.host.shortcut(), None, "no keys registered");
}

#[test]
fn a_screenshot_by_hand_is_saved_with_the_meeting_and_confirmed_in_the_window() {
    let h = transcribing(ScreenshotMode::Manual);
    assert_eq!(has_menu_item(&h, "Take Screenshot"), Some(true));
    let button = h.engine.main_view().reader.unwrap().screenshot.unwrap();
    assert!(button.enabled);
    assert_eq!(button.hint, "Take a screenshot (⌥⇧⌘S)");
    h.advance(12);
    h.engine.intent(Intent::Tray { id: "screenshot".into() });

    let m = live(&h);
    assert_eq!(m.screenshots.len(), 1);
    let shot = &m.screenshots[0];
    assert_eq!((shot.file.as_str(), shot.kind, shot.at), ("001.jpg", ScreenshotKind::Manual, 12.0));
    let file = MeetingStore::new(&h.engine.paths()).screenshots_dir(&m.id).unwrap().join("001.jpg");
    assert_eq!(&std::fs::read(&file).unwrap()[..2], [0xFF, 0xD8], "a JPEG");

    let view = h.engine.main_view();
    let toast = view.toast.unwrap();
    assert_eq!(toast.text, "Screenshot saved");
    assert_eq!(toast.image.as_deref(), Some(format!("shots/{}/001.jpg", m.id).as_str()));
    let reader = view.reader.unwrap();
    assert_eq!(reader.screenshots.len(), 1);
    assert_eq!(reader.screenshots[0].label, "Screenshot 00:12");
    assert_eq!(reader.badge.as_deref(), Some("Transcribing · live, read-only · 1 screenshot"));
    // Manual mode takes nothing by itself.
    h.advance(30);
    assert_eq!(live(&h).screenshots.len(), 1);
}

#[test]
fn the_shortcut_is_registered_only_while_transcribing_with_screenshots_on() {
    let h = with_mode(ScreenshotMode::Manual);
    assert_eq!(h.host.shortcut(), None);
    h.engine.intent(Intent::StartTranscribing { title: None });
    wait_for("transcribing", || h.transcribing());
    assert_eq!(h.host.shortcut().as_deref(), Some("CommandOrControl+Alt+Shift+S"));
    h.engine.intent(Intent::SetScreenshotShortcut { keys: "CommandOrControl+Alt+Shift+P".into() });
    assert_eq!(h.host.shortcut().as_deref(), Some("CommandOrControl+Alt+Shift+P"));
    h.engine.intent(Intent::SetScreenshotShortcut { keys: "Alt+F4".into() });
    assert_eq!(h.engine.preferences().screenshot_shortcut, "CommandOrControl+Alt+Shift+P", "only the offered keys");
    h.engine.intent(Intent::StopAndSave);
    wait_for("saved", || h.idle());
    assert_eq!(h.host.shortcut(), None, "released when transcribing stops");
    h.engine.intent(Intent::StartTranscribing { title: None });
    wait_for("transcribing", || h.transcribing());
    h.engine.intent(Intent::SetScreenshotMode { mode: ScreenshotMode::Off });
    assert_eq!(h.host.shortcut(), None, "released when screenshots go off");
}

#[test]
fn keys_another_app_has_are_reported_in_settings() {
    let h = with_mode(ScreenshotMode::Manual);
    *h.host.shortcut_taken.lock().unwrap() = Some("Another app uses these keys.".into());
    h.engine.intent(Intent::StartTranscribing { title: None });
    wait_for("transcribing", || h.transcribing());
    let note = h.engine.settings_view().screenshots.note.unwrap();
    assert!(note.contains("Another app uses these keys."), "{note}");
}

#[test]
fn without_screen_recording_nothing_is_captured_and_nothing_asks() {
    let h = with_mode(ScreenshotMode::Automatic);
    h.fakes.permissions.set(Permission::ScreenRecording, Access::NotAsked);
    h.engine.intent(Intent::StartTranscribing { title: None });
    wait_for("transcribing", || h.transcribing());
    assert_eq!(has_menu_item(&h, "Take Screenshot"), Some(false), "shown, disabled");
    let button = h.engine.main_view().reader.unwrap().screenshot.unwrap();
    assert!(!button.enabled);
    assert_eq!(button.hint, "Allow Screen Recording in Settings to take screenshots.");
    h.engine.intent(Intent::TakeScreenshot);
    assert_eq!(h.engine.main_view().toast.unwrap().text, "Allow Screen Recording in Settings to take screenshots.");
    h.advance(20);
    assert!(h.fakes.screen.captures().is_empty());
    assert!(h.fakes.permissions.requests().is_empty(), "capturing never asks");
}

#[test]
fn automatic_mode_keeps_each_new_slide_once() {
    let h = transcribing(ScreenshotMode::Automatic);
    h.advance(10); // slide 1 on the only display
    assert_eq!(live(&h).screenshots.len(), 1);
    h.advance(20);
    assert_eq!(live(&h).screenshots.len(), 1, "the same slide is kept once");
    h.fakes.screen.show("display-1", Picture::Slide(2));
    h.advance(10);
    let m = live(&h);
    assert_eq!(m.screenshots.len(), 2);
    assert!(m.screenshots.iter().all(|s| s.kind == ScreenshotKind::Automatic));
    let label = h.engine.main_view().reader.unwrap().screenshots[1].label.clone();
    assert!(label.starts_with("Slide 00:3"), "{label}");
    // A video keeps changing: nothing more.
    h.fakes.screen.show("display-1", Picture::Video);
    h.advance(20);
    assert_eq!(live(&h).screenshots.len(), 2);
    // Protected content comes out black: nothing.
    h.fakes.screen.show("display-1", Picture::Black);
    h.advance(20);
    assert_eq!(live(&h).screenshots.len(), 2);
}

#[test]
fn what_is_shared_in_teams_is_captured_not_the_whole_screen() {
    let h = transcribing(ScreenshotMode::Automatic);
    h.fakes.screen.teams_window("meeting", "Weekly sync | Microsoft Teams", Picture::Slide(7));
    h.advance(10);
    assert!(h.fakes.screen.captures().iter().any(|(source, _)| source == "meeting"), "someone else shares: the meeting window");
    // You start sharing: the display with the sharing bar, without the bar.
    h.fakes.screen.teams_window("bar", "Sharing control bar | Microsoft Teams", Picture::Slide(0));
    h.advance(10);
    let (source, exclude) = h.fakes.screen.captures().last().cloned().unwrap();
    assert_eq!((source.as_str(), exclude), ("display-1", vec!["bar".to_string()]));
}

#[test]
fn a_blank_screen_taken_by_hand_says_why() {
    let h = transcribing(ScreenshotMode::Manual);
    h.fakes.screen.show("display-1", Picture::Black);
    h.engine.intent(Intent::TakeScreenshot);
    assert!(live(&h).screenshots.is_empty());
    assert!(h.engine.main_view().toast.unwrap().text.contains("empty or protected"));
}

#[test]
fn screenshots_are_exported_with_the_transcript() {
    let h = transcribing(ScreenshotMode::Manual);
    h.talk(5.0);
    h.advance(5);
    h.engine.intent(Intent::TakeScreenshot);
    let id = live(&h).id;
    h.engine.intent(Intent::StopAndSave);
    wait_for("saved", || h.idle());
    let paths = h.engine.paths();
    let m = MeetingStore::new(&paths).load(&id).unwrap();
    assert_eq!(m.state, MeetingState::Ready);
    assert_eq!(m.screenshots.len(), 1, "the end-of-meeting pass keeps them");
    let folder = paths.transcripts.join(Store::screenshots_folder(&m));
    assert!(folder.join("001.jpg").exists());
    let md = std::fs::read_to_string(paths.transcripts.join(format!("{}.md", Store::file_stem(&m)))).unwrap();
    assert!(md.contains("screenshots/001.jpg>)"), "{md}");
}

#[test]
fn a_screenshot_can_be_deleted_with_undo() {
    let h = transcribing(ScreenshotMode::Manual);
    h.engine.intent(Intent::TakeScreenshot);
    h.advance(6);
    h.fakes.screen.show("display-1", Picture::Slide(3));
    h.engine.intent(Intent::TakeScreenshot);
    let id = live(&h).id;
    h.engine.intent(Intent::StopAndSave);
    wait_for("saved", || h.idle());
    h.engine.intent(Intent::Select { id: id.clone() });

    h.engine.intent(Intent::DeleteScreenshot { id: id.clone(), file: "001.jpg".into() });
    let view = h.engine.main_view();
    assert_eq!(view.reader.unwrap().screenshots.len(), 1, "hidden at once");
    assert!(view.toast.as_ref().unwrap().undo);
    assert_eq!(view.toast.unwrap().text, "Screenshot moved to the Trash");
    h.engine.intent(Intent::Undo);
    assert_eq!(h.engine.main_view().reader.unwrap().screenshots.len(), 2, "back after Undo");

    h.engine.intent(Intent::DeleteScreenshot { id: id.clone(), file: "001.jpg".into() });
    h.advance(TOAST_SECONDS + 1);
    let paths = h.engine.paths();
    let m = MeetingStore::new(&paths).load(&id).unwrap();
    assert_eq!(m.screenshots.iter().map(|s| s.file.as_str()).collect::<Vec<_>>(), ["002.jpg"]);
    assert!(h.fakes.trash.trashed().iter().any(|(from, _)| from.ends_with("001.jpg")), "to the Trash");
    let md = std::fs::read_to_string(paths.transcripts.join(format!("{}.md", Store::file_stem(&m)))).unwrap();
    assert!(!md.contains("001.jpg"));
}

#[test]
fn a_screenshot_of_the_live_meeting_can_be_deleted_too() {
    let h = transcribing(ScreenshotMode::Manual);
    h.engine.intent(Intent::TakeScreenshot);
    let id = live(&h).id;
    h.engine.intent(Intent::DeleteScreenshot { id: id.clone(), file: "001.jpg".into() });
    h.engine.intent(Intent::DismissToast);
    assert!(live(&h).screenshots.is_empty());
    h.engine.intent(Intent::StopAndSave);
    wait_for("saved", || h.idle());
    assert!(MeetingStore::new(&h.engine.paths()).load(&id).unwrap().screenshots.is_empty(), "stays deleted once saved");
}

#[test]
fn setup_has_a_screenshots_screen_that_asks_for_screen_recording_without_blocking() {
    let h = Harness::first_launch();
    h.fakes.permissions.set(Permission::ScreenRecording, Access::NotAsked);
    for _ in 0..3 {
        h.engine.intent(Intent::SetupNext);
    }
    let v = h.engine.setup_view();
    assert_eq!((v.step, v.counter.as_str()), (3, "Step 3 of 4"));
    let s = v.screenshots.unwrap();
    assert_eq!(s.mode, ScreenshotMode::Off);
    assert_eq!(s.choices.iter().map(|c| c.value.as_str()).collect::<Vec<_>>(), ["off", "manual", "automatic"]);
    assert!(s.permission.is_none(), "no permission while off");
    assert!(v.primary_enabled);
    // The Permissions screen does not ask for it.
    h.engine.intent(Intent::SetupBack);
    assert!(h.engine.setup_view().permissions.iter().all(|p| p.permission != Permission::ScreenRecording));
    h.engine.intent(Intent::SetupNext);

    h.engine.intent(Intent::SetScreenshotMode { mode: ScreenshotMode::Automatic });
    let v = h.engine.setup_view();
    let row = v.screenshots.as_ref().unwrap().permission.clone().unwrap();
    assert!(row.required && !row.granted);
    assert_eq!(row.button.as_deref(), Some("Allow…"));
    // Continue never waits: macOS often confirms Screen Recording only after a restart.
    assert!(v.primary_enabled, "Continue does not wait for Screen Recording");
    let note = v.screenshots.as_ref().unwrap().note.clone().unwrap();
    assert!(note.starts_with("Screenshots start once macOS allows Screen Recording"), "{note}");
    // "Allow…" asks; macOS answers before the user has, so nothing changes yet and only its
    // question shows. Pressed again, System Settings opens.
    h.fakes.permissions.requests_answer_later.store(true, std::sync::atomic::Ordering::SeqCst);
    h.engine.intent(Intent::RequestPermission { permission: Permission::ScreenRecording });
    wait_for("asked", || h.fakes.permissions.requests().contains(&Permission::ScreenRecording));
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert!(h.fakes.permissions.opened_settings().is_empty(), "no System Settings next to the system's question");
    h.engine.intent(Intent::RequestPermission { permission: Permission::ScreenRecording });
    wait_for("settings opened", || h.fakes.permissions.opened_settings().contains(&Permission::ScreenRecording));
    assert_eq!(h.fakes.permissions.requests().len(), 1, "asked once");

    h.engine.intent(Intent::SetupNext);
    assert_eq!(h.engine.setup_view().title, "Use Muesli with your AI assistant");
    h.engine.intent(Intent::SetupNext);
    let done = h.engine.setup_view();
    assert_eq!(done.counter, "All set");
    assert!(done.notice.unwrap().contains("screenshots of what is shared"));
}

#[test]
fn settings_shows_the_choice_the_shortcut_and_the_permission() {
    let h = Harness::ready();
    let v = h.engine.settings_view();
    assert_eq!(v.screenshots.mode, ScreenshotMode::Off);
    assert_eq!(v.screenshots.shortcuts.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), ["⌥⇧⌘S", "⌥⇧⌘P", "⌥⇧⌘M", "None"]);
    let row = v.permissions.iter().find(|p| p.permission == Permission::ScreenRecording).unwrap();
    assert!(!row.required, "optional while off");
    h.engine.intent(Intent::SetScreenshotMode { mode: ScreenshotMode::Manual });
    assert_eq!(h.engine.preferences().screenshots, ScreenshotMode::Manual);
    let v = h.engine.settings_view();
    let row = v.permissions.iter().find(|p| p.permission == Permission::ScreenRecording).unwrap();
    assert!(row.required);
    assert!(row.detail.starts_with("Only for screenshots"), "needed only for screenshots: {}", row.detail);
    // Once in Settings: under Permissions, not again in the Screenshots section, which points there.
    assert!(v.screenshots.permission.is_none());
    h.fakes.permissions.set(Permission::ScreenRecording, Access::NotAsked);
    let note = h.engine.settings_view().screenshots.note.unwrap();
    assert!(note.starts_with("Allow Screen Recording under Permissions"), "{note}");
    assert_eq!(Preferences::load(&h.engine.paths()).screenshots, ScreenshotMode::Manual, "saved in config.json");
}

#[test]
fn windows_needs_no_permission_and_says_so() {
    let h = Harness::build(PlatformWords::WINDOWS, true, FakeSpeech::ready());
    for p in [Permission::SystemAudio, Permission::Calendar, Permission::ScreenRecording] {
        h.fakes.permissions.set(p, Access::NotNeeded);
    }
    h.engine.intent(Intent::SetScreenshotMode { mode: ScreenshotMode::Manual });
    let v = h.engine.settings_view();
    assert!(v.permissions.iter().all(|p| p.permission != Permission::ScreenRecording));
    assert!(v.screenshots.permission.is_none());
    assert!(v.screenshots.note.unwrap().starts_with("Windows needs no permission"));
    assert_eq!(v.screenshots.shortcuts[0].title, "Ctrl+Alt+Shift+S");
    h.engine.intent(Intent::StartTranscribing { title: None });
    wait_for("transcribing", || h.transcribing());
    h.engine.intent(Intent::TakeScreenshot);
    assert_eq!(h.engine.main_view().toast.unwrap().text, "Screenshot saved");
    assert!(h.host.calls().iter().any(|c| matches!(c, HostCall::SetShortcut(Some(_)))));
}

// ---------------------------------------------------------------------------------------------
// The text on the slides (SC11)

#[test]
fn the_text_on_each_screenshot_is_read_in_the_background_and_kept_with_it() {
    let h = transcribing(ScreenshotMode::Automatic);
    h.fakes.text.say(1, "Quarterly roadmap\nLocalVQE");
    h.fakes.text.say(2, "Kubernetes upgrade");
    h.advance(10); // slide 1, automatically
    wait_for("the text of slide 1", || live(&h).screenshots.first().is_some_and(|s| s.text == "Quarterly roadmap\nLocalVQE"));
    h.fakes.screen.show("display-1", Picture::Slide(2));
    h.engine.intent(Intent::TakeScreenshot); // slide 2, by hand
    wait_for("the text of slide 2", || live(&h).screenshots.iter().any(|s| s.text == "Kubernetes upgrade"));
    // Read with the user's languages.
    let calls = h.fakes.text.calls();
    assert_eq!(calls.iter().map(|c| c.slide).collect::<Vec<_>>(), [Some(1), Some(2)], "the full screenshots, once each");
    assert!(!calls[0].languages.is_empty(), "with the transcription languages");

    // Stop: kept in the meeting and in the exported JSON.
    let id = live(&h).id;
    h.engine.intent(Intent::StopAndSave);
    wait_for("saved", || h.idle());
    let paths = h.engine.paths();
    let m = MeetingStore::new(&paths).load(&id).unwrap();
    assert_eq!(m.screenshots.iter().map(|s| s.text.as_str()).collect::<Vec<_>>(), ["Quarterly roadmap\nLocalVQE", "Kubernetes upgrade"]);
    let json = std::fs::read_to_string(paths.transcripts.join(format!("{}.json", Store::file_stem(&m)))).unwrap();
    assert!(json.contains("Kubernetes upgrade"), "{json}");
}

#[test]
fn reading_the_text_never_holds_up_transcribing_or_the_screenshot() {
    let h = transcribing(ScreenshotMode::Manual);
    h.fakes.text.say(1, "Roadmap");
    h.fakes.text.hold();
    h.engine.intent(Intent::TakeScreenshot);
    assert_eq!(h.engine.main_view().toast.map(|t| t.text), Some("Screenshot saved".into()), "confirmed at once");
    h.talk(31.0); // blocks end at a pause or after 10 s
    wait_for("the live text goes on", || !live(&h).transcript.is_empty());
    assert_eq!(live(&h).screenshots[0].text, "", "not read yet");
    h.fakes.text.release();
    wait_for("read once released", || live(&h).screenshots[0].text == "Roadmap");
}

#[test]
fn stop_waits_for_the_text_of_the_last_screenshot() {
    let h = transcribing(ScreenshotMode::Manual);
    h.fakes.text.say(1, "Last slide");
    h.fakes.text.hold();
    h.engine.intent(Intent::TakeScreenshot);
    let id = live(&h).id;
    h.engine.intent(Intent::StopAndSave);
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert!(!h.idle(), "still saving while the text is read");
    h.fakes.text.release();
    wait_for("saved", || h.idle());
    let m = MeetingStore::new(&h.engine.paths()).load(&id).unwrap();
    assert_eq!(m.state, MeetingState::Ready);
    assert_eq!(m.screenshots[0].text, "Last slide");
}

#[test]
fn a_screenshot_whose_text_cannot_be_read_keeps_it_empty_and_says_nothing() {
    let h = transcribing(ScreenshotMode::Manual);
    *h.fakes.text.fail_with.lock().unwrap() = Some("Vision failed".into());
    h.engine.intent(Intent::TakeScreenshot);
    wait_for("tried", || !h.fakes.text.calls().is_empty());
    assert_eq!(h.engine.main_view().toast.map(|t| t.text), Some("Screenshot saved".into()));
    assert_eq!(live(&h).screenshots[0].text, "");
}

// ---------------------------------------------------------------------------------------------
// The slides' words in Whisper's prompt (SC12)

#[test]
fn the_words_on_a_slide_help_whisper_with_the_blocks_after_it_in_this_meeting_only() {
    let h = transcribing(ScreenshotMode::Manual);
    let lines = || h.engine.main_view().reader.map_or(0, |r| r.lines.len());
    // A block before the slide, and a pause long enough to keep the end-of-meeting pass's chunks
    // apart.
    h.talk(3.0);
    h.fakes.mic.feed_silence(3.0);
    h.fakes.system_audio.feed_silence(3.0);
    wait_for("the first block", || lines() == 2);
    // The slide, 4 s in, and its text read.
    h.fakes.text.say(1, "The Quarterly roadmap\nWith LocalVQE removes the echo\nThe Kubernetes upgrade");
    h.advance(4);
    h.engine.intent(Intent::TakeScreenshot);
    wait_for("the slide's text", || !live(&h).screenshots[0].text.is_empty());
    // A block after it.
    h.talk(3.0);
    h.fakes.mic.feed_silence(2.0);
    h.fakes.system_audio.feed_silence(2.0);
    wait_for("the second block", || lines() == 4);
    h.engine.intent(Intent::StopAndSave);
    wait_for("saved", || h.idle());

    let prompts = h.speech.prompts.lock().unwrap().clone();
    let slide = "Quarterly, LocalVQE, Kubernetes";
    let live: Vec<&String> = prompts.iter().filter(|(best, _)| !best).map(|(_, p)| p).collect();
    assert_eq!(live.len(), 4, "{live:?}");
    assert!(live[..2].iter().all(|p| !p.contains("LocalVQE")), "not before the slide: {live:?}");
    assert!(live[2..].iter().all(|p| p.contains(slide)), "after it: {live:?}");
    let best: Vec<&String> = prompts.iter().filter(|(best, _)| *best).map(|(_, p)| p).collect();
    assert!(best.iter().any(|p| p.contains(slide)), "and in the end-of-meeting pass: {best:?}");
    assert!(best.iter().any(|p| !p.contains("LocalVQE")), "only where the slide was shown: {best:?}");
    assert!(!h.engine.paths().vocabulary().exists(), "never written to the vocabulary");
}

#[test]
fn the_vocabulary_helps_read_the_slides() {
    let h = with_mode(ScreenshotMode::Manual);
    let mut vocabulary = muesli_core::Vocabulary::default();
    vocabulary.add(&["LocalVQE".to_string()]).unwrap();
    vocabulary.save(&h.engine.paths()).unwrap();
    h.engine.intent(Intent::StartTranscribing { title: None });
    wait_for("transcribing", || h.transcribing());
    h.engine.intent(Intent::TakeScreenshot);
    wait_for("read", || !h.fakes.text.calls().is_empty());
    assert_eq!(h.fakes.text.calls()[0].words, ["LocalVQE"]);
}

#[test]
fn settings_switches_choose_by_hand_then_every_new_slide() {
    let h = Harness::ready();
    let mode = || h.engine.preferences().screenshots;
    h.engine.intent(Intent::SetAutomaticScreenshots { on: true });
    assert_eq!(mode(), ScreenshotMode::Off, "every new slide needs screenshots on");
    h.engine.intent(Intent::SetScreenshotsOn { on: true });
    assert_eq!(mode(), ScreenshotMode::Manual, "on: by hand first");
    h.engine.intent(Intent::SetAutomaticScreenshots { on: true });
    assert_eq!(mode(), ScreenshotMode::Automatic);
    h.engine.intent(Intent::SetScreenshotsOn { on: true });
    assert_eq!(mode(), ScreenshotMode::Automatic, "on again keeps every new slide");
    h.engine.intent(Intent::SetAutomaticScreenshots { on: false });
    assert_eq!(mode(), ScreenshotMode::Manual);
    h.engine.intent(Intent::SetScreenshotsOn { on: false });
    assert_eq!(mode(), ScreenshotMode::Off);
    let v = h.engine.settings_view().screenshots;
    assert_eq!(v.switch.title, "Screenshots of shared screens");
    assert!(v.switch.detail.contains("⌥⇧⌘S"), "{}", v.switch.detail);
}

#[test]
fn a_screenshot_deleted_just_before_stop_stays_deleted() {
    let h = transcribing(ScreenshotMode::Manual);
    h.fakes.text.hold(); // saving waits for the text, so the undo toast runs out meanwhile
    h.engine.intent(Intent::TakeScreenshot);
    let id = live(&h).id;
    h.engine.intent(Intent::DeleteScreenshot { id: id.clone(), file: "001.jpg".into() });
    h.engine.intent(Intent::StopAndSave);
    h.advance(TOAST_SECONDS + 1);
    h.fakes.text.release();
    wait_for("saved", || h.idle());
    let paths = h.engine.paths();
    let m = MeetingStore::new(&paths).load(&id).unwrap();
    assert!(m.screenshots.is_empty(), "the deleted screenshot came back: {:?}", m.screenshots);
    assert!(!paths.transcripts.join(Store::screenshots_folder(&m)).exists(), "nor in the export");
    assert!(h.fakes.trash.trashed().iter().any(|(from, _)| from.ends_with("001.jpg")), "it went to the Trash");
}

#[test]
fn a_slide_shown_during_a_block_helps_that_block() {
    let h = transcribing(ScreenshotMode::Manual);
    h.fakes.text.say(1, "Plan for Kubernetes upgrade");
    h.advance(1); // 1 s into the meeting: during the block that follows
    h.engine.intent(Intent::TakeScreenshot);
    wait_for("the slide's text", || !live(&h).screenshots[0].text.is_empty());
    assert_eq!(live(&h).screenshots[0].at, 1.0, "on the transcript's clock");
    h.talk(3.0);
    h.fakes.mic.feed_silence(2.0);
    h.fakes.system_audio.feed_silence(2.0);
    wait_for("the block", || h.engine.main_view().reader.is_some_and(|r| r.lines.len() == 2));
    let prompts = h.speech.prompts.lock().unwrap().clone();
    assert!(prompts.iter().filter(|(best, _)| !best).all(|(_, p)| p.contains("Kubernetes")), "{prompts:?}");
}

#[test]
fn text_read_without_confidence_is_marked_so() {
    let h = transcribing(ScreenshotMode::Manual);
    h.fakes.text.no_confidence.store(true, std::sync::atomic::Ordering::SeqCst); // like Windows' OCR
    h.fakes.text.say(1, "Plan for Kubernetes");
    h.engine.intent(Intent::TakeScreenshot);
    wait_for("read", || !live(&h).screenshots[0].text.is_empty());
    assert!(live(&h).screenshots[0].text_unchecked);
}

#[test]
fn automatic_mode_says_when_it_watches_the_whole_screen() {
    let h = transcribing(ScreenshotMode::Automatic);
    h.advance(2); // only a display, no Teams window
    let note = h.engine.main_view().reader.unwrap().capture_note;
    assert!(note.as_deref().is_some_and(|n| n.starts_with("Taking screenshots of your screen")), "{note:?}");
    // Teams' meeting window appears: what is shared is watched, not the whole screen.
    h.fakes.screen.teams_window("meeting", "Weekly sync | Microsoft Teams", Picture::Slide(3));
    h.advance(6);
    assert_eq!(h.engine.main_view().reader.unwrap().capture_note, None);
}

#[test]
fn screenshots_by_hand_never_show_the_whole_screen_note() {
    let h = transcribing(ScreenshotMode::Manual);
    h.engine.intent(Intent::TakeScreenshot);
    assert_eq!(h.engine.main_view().reader.unwrap().capture_note, None);
}

#[test]
fn a_screenshot_asked_for_during_an_automatic_look_is_taken_right_after_it() {
    let h = std::sync::Arc::new(transcribing(ScreenshotMode::Automatic));
    h.fakes.screen.hold(); // the next look waits
    let ticking = {
        let h = h.clone();
        std::thread::spawn(move || h.advance(1))
    };
    std::thread::sleep(std::time::Duration::from_millis(100)); // the look is under way
    h.engine.intent(Intent::TakeScreenshot); // pressed now: not lost
    h.fakes.screen.release();
    ticking.join().unwrap();
    wait_for("the screenshot by hand", || live(&h).screenshots.iter().any(|s| s.kind == ScreenshotKind::Manual));
}

#[test]
fn the_keys_are_released_after_stop_whatever_the_threads_do() {
    for _ in 0..5 {
        let h = std::sync::Arc::new(transcribing(ScreenshotMode::Manual));
        assert!(h.host.shortcut().is_some());
        // Refreshes from many threads while Stop runs.
        let threads: Vec<_> = (0..4)
            .map(|_| {
                let h = h.clone();
                std::thread::spawn(move || {
                    for _ in 0..20 {
                        h.engine.intent(Intent::SetScreenshotShortcut { keys: "CommandOrControl+Alt+Shift+S".into() });
                    }
                })
            })
            .collect();
        h.engine.intent(Intent::StopAndSave);
        for t in threads {
            t.join().unwrap();
        }
        wait_for("saved", || h.idle());
        h.engine.intent(Intent::SetScreenshotShortcut { keys: "CommandOrControl+Alt+Shift+S".into() });
        assert_eq!(h.host.shortcut(), None, "no keys registered while not transcribing");
    }
}

#[test]
fn a_screenshot_saved_toast_waits_for_an_undo_toast() {
    let h = transcribing(ScreenshotMode::Manual);
    h.engine.intent(Intent::TakeScreenshot);
    let id = live(&h).id;
    h.engine.intent(Intent::DeleteScreenshot { id, file: "001.jpg".into() });
    h.fakes.screen.show("display-1", Picture::Slide(2));
    h.engine.intent(Intent::TakeScreenshot);
    let toast = h.engine.main_view().toast.unwrap();
    assert!(toast.undo, "the Undo toast stays: {}", toast.text);
    h.advance(TOAST_SECONDS + 1);
    assert_eq!(h.engine.main_view().toast.map(|t| t.text), Some("Screenshot saved".into()), "shown after it");
}

#[test]
fn automatic_mode_skips_teams_video_tiles_and_keeps_a_share() {
    let h = transcribing(ScreenshotMode::Automatic);
    // Teams' meeting window with nobody sharing: tiles, chat, the normal toolbar.
    h.fakes.text.say(7, "Weekly sync | 05:15 | More | Share | Leave | React | People | Camera | Meeting chat");
    h.fakes.screen.teams_window("meeting", "Weekly sync | Microsoft Teams", Picture::Slide(7));
    h.advance(12);
    assert!(live(&h).screenshots.is_empty(), "no screenshot of the video tiles: {:?}", live(&h).screenshots);
    // Someone shares: Teams adds Take control, Annotate and Pop out.
    h.fakes.text.say(8, "Weekly sync | 08:46 | Pop out | Take control | Annotate | Q4 Roadmap with LocalVQE");
    h.fakes.screen.show("meeting", Picture::Slide(8));
    h.advance(12);
    let shots = live(&h).screenshots;
    assert_eq!(shots.len(), 1, "{shots:?}");
    assert!(shots[0].text.contains("LocalVQE"), "its text kept at once: {:?}", shots[0].text);
}

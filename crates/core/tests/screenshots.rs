//! Screenshots of a meeting: where they are kept, exported, renamed and deleted (REQUIREMENTS
//! SC8 to SC10).

mod common;

use common::*;
use muesli_core::editor::MeetingEditor;
use muesli_core::store::{MeetingStore, Store};
use muesli_core::{Meeting, MeetingState, ScreenshotKind};

fn names(dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> =
        std::fs::read_dir(dir).map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    names.sort();
    names
}

#[test]
fn screenshots_are_numbered_saved_with_the_meeting_and_exported_beside_the_markdown() {
    let env = Env::new();
    let store = MeetingStore::new(&env.paths);
    let mut m = meeting("a", MeetingState::Recording, 3, "Weekly sync", t0());
    store.save(&m);
    let first = store.add_screenshot(&mut m, b"jpeg one", ScreenshotKind::Automatic, 7.04, (2560, 1440)).unwrap();
    let second = store.add_screenshot(&mut m, b"jpeg two", ScreenshotKind::Manual, 3.0, (1920, 1080)).unwrap();
    assert_eq!((first.file.as_str(), first.at), ("001.jpg", 7.0));
    assert_eq!(second.file, "002.jpg");
    // Kept in time order, and saved: a crash keeps them.
    let stored = store.load("a").unwrap();
    assert_eq!(stored.screenshots.iter().map(|s| s.file.as_str()).collect::<Vec<_>>(), ["002.jpg", "001.jpg"]);
    let dir = store.screenshots_dir("a").unwrap();
    assert_eq!(std::fs::read(dir.join("001.jpg")).unwrap(), b"jpeg one");
    assert!(dir.starts_with(env.paths.meetings()));

    let md = store.finish(&mut m, t0() + chrono::Duration::minutes(30));
    let folder = env.paths.transcripts.join(Store::screenshots_folder(&m));
    assert_eq!(names(&folder), ["001.jpg", "002.jpg"]);
    let text = std::fs::read_to_string(md).unwrap();
    assert!(text.contains(&format!("![Screenshot 00:03](<{} screenshots/002.jpg>)", Store::file_stem(&m))), "{text}");
    // The exported JSON lists them too, with paths relative to it (SC9); the meeting's own copy
    // keeps the bare names.
    let json = std::fs::read_to_string(env.paths.transcripts.join(format!("{}.json", Store::file_stem(&m)))).unwrap();
    let exported: Meeting = serde_json::from_str(&json).unwrap();
    let files: Vec<_> = exported.screenshots.iter().map(|s| s.file.clone()).collect();
    let stem = Store::file_stem(&m);
    assert_eq!(files, [format!("{stem} screenshots/002.jpg"), format!("{stem} screenshots/001.jpg")]);
    assert_eq!(store.load("a").unwrap().screenshots[0].file, "002.jpg");
}

#[test]
fn a_number_is_never_reused_while_its_file_is_on_disk() {
    let env = Env::new();
    let store = MeetingStore::new(&env.paths);
    let mut m = meeting("a", MeetingState::Recording, 0, "Weekly sync", t0());
    store.add_screenshot(&mut m, b"1", ScreenshotKind::Manual, 1.0, (10, 10)).unwrap();
    store.add_screenshot(&mut m, b"2", ScreenshotKind::Manual, 2.0, (10, 10)).unwrap();
    // Removed from the meeting, but the file waits for the undo toast to end.
    store.remove_screenshot(&mut m, "002.jpg").unwrap();
    assert_eq!(store.add_screenshot(&mut m, b"3", ScreenshotKind::Manual, 3.0, (10, 10)).unwrap().file, "003.jpg");
}

#[test]
fn renaming_moves_the_screenshots_folder_and_deleting_trashes_everything() {
    let env = Env::new();
    let store = MeetingStore::new(&env.paths);
    let mut m = meeting("a", MeetingState::Recording, 2, "Weekly sync", t0());
    store.add_screenshot(&mut m, b"x", ScreenshotKind::Automatic, 1.0, (10, 10)).unwrap();
    store.finish(&mut m, t0() + chrono::Duration::minutes(30));

    let trashed = std::cell::RefCell::new(Vec::new());
    let editor = MeetingEditor::new(&env.paths, &env.paths.transcripts).with_discard(|p| {
        trashed.borrow_mut().push(p.file_name().unwrap().to_string_lossy().into_owned());
        let _ = if p.is_dir() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) };
    });
    let renamed = editor.rename("a", "Planning").unwrap();
    let exported = names(&env.paths.transcripts);
    assert_eq!(exported.len(), 3, "{exported:?}");
    assert!(exported.iter().all(|n| n.contains("Planning")), "{exported:?}");
    assert_eq!(names(&env.paths.transcripts.join(Store::screenshots_folder(&renamed))), ["001.jpg"]);

    editor.delete("a").unwrap();
    assert!(names(&env.paths.transcripts).is_empty());
    assert!(!store.meeting_dir("a").unwrap().exists());
    drop(editor);
    let trashed = trashed.into_inner();
    assert!(trashed.iter().any(|n| n.ends_with(" screenshots")), "{trashed:?}");
    assert!(trashed.contains(&"a".to_string()), "the meeting's own folder: {trashed:?}");
}

#[test]
fn one_screenshot_can_be_deleted_from_a_finished_meeting() {
    let env = Env::new();
    let store = MeetingStore::new(&env.paths);
    let mut m = meeting("a", MeetingState::Recording, 2, "Weekly sync", t0());
    store.add_screenshot(&mut m, b"1", ScreenshotKind::Automatic, 1.0, (10, 10)).unwrap();
    store.add_screenshot(&mut m, b"2", ScreenshotKind::Automatic, 6.0, (10, 10)).unwrap();
    store.finish(&mut m, t0() + chrono::Duration::minutes(30));
    let editor = MeetingEditor::new(&env.paths, &env.paths.transcripts);
    let after = editor.delete_screenshot("a", "001.jpg").unwrap();
    assert_eq!(after.screenshots.len(), 1);
    assert_eq!(names(&store.screenshots_dir("a").unwrap()), ["002.jpg"]);
    assert_eq!(names(&env.paths.transcripts.join(Store::screenshots_folder(&after))), ["002.jpg"]);
    let md = std::fs::read_to_string(env.paths.transcripts.join(format!("{}.md", Store::file_stem(&after)))).unwrap();
    assert!(!md.contains("001.jpg") && md.contains("002.jpg"));
    assert!(editor.delete_screenshot("a", "001.jpg").is_err(), "already gone");
    // The last one goes, and the folder with it.
    let after = editor.delete_screenshot("a", "002.jpg").unwrap();
    assert!(!env.paths.transcripts.join(Store::screenshots_folder(&after)).exists());
}

#[test]
fn a_meeting_still_being_transcribed_cannot_lose_a_screenshot_through_the_editor() {
    let env = Env::new();
    let store = MeetingStore::new(&env.paths);
    let mut m = meeting("a", MeetingState::Recording, 0, "Weekly sync", t0());
    store.add_screenshot(&mut m, b"1", ScreenshotKind::Manual, 1.0, (10, 10)).unwrap();
    let editor = MeetingEditor::new(&env.paths, &env.paths.transcripts);
    assert!(editor.delete_screenshot("a", "001.jpg").is_err());
}

#[test]
fn a_crash_keeps_the_screenshots_taken_so_far() {
    let env = Env::new();
    let store = MeetingStore::new(&env.paths);
    let mut m = meeting("a", MeetingState::Recording, 2, "Weekly sync", t0());
    store.add_screenshot(&mut m, b"1", ScreenshotKind::Manual, 1.0, (10, 10)).unwrap();
    let recovered = store.recover_interrupted();
    assert_eq!(recovered[0].screenshots.len(), 1);
    assert_eq!(names(&env.paths.transcripts.join(Store::screenshots_folder(&recovered[0]))), ["001.jpg"]);
}

#[test]
fn the_text_read_on_a_screenshot_is_saved_with_the_meeting() {
    let env = Env::new();
    let store = MeetingStore::new(&env.paths);
    let mut m = meeting("t", MeetingState::Recording, 1, "Weekly sync", t0());
    store.save(&m);
    let shot = store.add_screenshot(&mut m, b"jpeg", ScreenshotKind::Automatic, 4.0, (1280, 720)).unwrap();
    assert!(store.set_screenshot_text(&mut m, &shot.file, "  Quarterly roadmap\nLocalVQE \n"));
    assert_eq!(store.load("t").unwrap().screenshots[0].text, "Quarterly roadmap\nLocalVQE");
    assert!(!store.set_screenshot_text(&mut m, "999.jpg", "gone"), "a deleted screenshot is left alone");
}

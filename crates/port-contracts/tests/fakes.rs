//! Every contract against the fakes. Runs on every OS.

use muesli_core::ports::{MicCapture, SystemAudioCapture};
use muesli_platform_fake::{
    FakeAudio, FakeLoginItem, FakeNotifier, FakePaths, FakePermissions, FakePlatform, FakeScreen, FakeServer, FakeTray, FakeUpdater,
    FolderTrash, ManualClock, ScriptedDetector,
};
use muesli_port_contracts as contract;

#[test]
fn clock() {
    let clock = ManualClock::new();
    contract::clock(&clock);
    clock.advance(chrono::Duration::seconds(60));
    contract::clock(&clock);
}

#[test]
fn paths() {
    let dir = tempfile::tempdir().unwrap();
    contract::platform_paths(&FakePaths::new(dir.path()));
}

#[test]
fn trash() {
    let dir = tempfile::tempdir().unwrap();
    let scratch = dir.path().join("files");
    std::fs::create_dir_all(&scratch).unwrap();
    let trash = FolderTrash::new(dir.path().join("Trash"), "Recycle Bin");
    contract::trash(&trash, &scratch);
    assert_eq!(trash.trashed().len(), 1);
}

#[test]
fn login_item() {
    contract::login_item(&FakeLoginItem::default());
}

#[test]
fn cli_installer() {
    let binary = std::path::Path::new("/Applications/Muesli.app/Contents/MacOS/muesli");
    contract::cli_installer(&muesli_platform_fake::FakeCliInstaller::default(), binary);
    let fake = muesli_platform_fake::FakeCliInstaller::default();
    contract::cli_installer_leaves_foreign_files(&fake, binary, &|| fake.occupy(), &|| true);
}

#[test]
fn permissions() {
    contract::permissions(&FakePermissions::new());
    contract::permissions_request_decides(&FakePermissions::new());
    contract::permissions(&FakePermissions::all_allowed());
}

#[test]
fn notifier() {
    let notifier = FakeNotifier::default();
    contract::notifier(&notifier);
    contract::notifier_answers_once(&notifier, &|a| notifier.answer(a));
    contract::notifier_click(&notifier, &|| notifier.click_question());
    notifier.set_enabled(false);
    contract::notifier(&notifier);
}

#[test]
fn tray() {
    let tray = FakeTray::default();
    contract::tray(&tray);
    assert_eq!(tray.draws(), 4);
}

#[test]
fn meeting_detector() {
    let detector = ScriptedDetector::default();
    contract::meeting_detector(&detector);
    detector.set_mic_busy(Some(true));
    contract::meeting_detector(&detector);
}

#[test]
fn microphone_and_system_audio() {
    let mic = FakeAudio::new();
    contract::audio_source(&|s, e| MicCapture::start(&mic, s, e), &|| mic.feed(&[0.1; 160]), false);
    let system = FakeAudio::new();
    contract::audio_source(&|s, e| SystemAudioCapture::start(&system, s, e), &|| system.feed(&[0.1; 160]), false);
}

#[test]
fn the_bundle_holds_one_of_each() {
    let dir = tempfile::tempdir().unwrap();
    let fakes = FakePlatform::new(dir.path());
    let p = fakes.platform();
    contract::clock(&*p.clock);
    contract::tray(&*p.tray);
    assert_eq!(p.words.trash, p.trash.name());
}

#[test]
fn updater() {
    use std::sync::atomic::Ordering;
    let updater = FakeUpdater::new("0.1.0");
    contract::updater(&updater); // no release
    for server in [
        FakeServer::Release("0.2.0".into()),
        FakeServer::Release("0.1.0".into()),
        FakeServer::Release("0.0.9".into()),
        FakeServer::Release("0.3.0-beta.1".into()),
        FakeServer::NetworkError("Could not connect to github.com (timed out after 15 s).".into()),
    ] {
        updater.set_server(server);
        contract::updater(&updater);
    }
    updater.publish("0.2.0");
    contract::updater_installs_only_verified_downloads(&updater, &|bad| updater.bad_signature.store(bad, Ordering::SeqCst));
    assert_eq!(updater.installed_on_quit(), 1);
    assert_eq!(updater.installed_now(), 0);
}

#[test]
fn screen_capture() {
    let screen = FakeScreen::new();
    contract::screen_capture(&screen, Some("Muesli"));
    screen.teams_window("meeting", "Weekly sync | Microsoft Teams", muesli_platform_fake::Picture::Video);
    contract::screen_capture(&screen, Some("Muesli"));
}

#[test]
fn text_recognizer() {
    let text = muesli_platform_fake::FakeText::default();
    text.say(5, "Quarterly roadmap\nLocalVQE removes the echo\nKubernetes cluster upgrade in Q4");
    let slide = muesli_platform_fake::draw(muesli_platform_fake::Picture::Slide(5), 160, 90, 0);
    contract::text_recognizer(&text, &slide, &contract::SLIDE_WORDS);
}

/// The symlink installer is portable: it runs against a temporary folder everywhere but Windows.
#[cfg(unix)]
#[test]
fn symlink_cli_installer() {
    use muesli_core::ports::CliInstaller;
    use muesli_platform_common::cli_link::SymlinkInstaller;
    let dir = tempfile::tempdir().unwrap();
    let binary = dir.path().join("Muesli.app").join("muesli");
    let folder = dir.path().join("home").join(".local").join("bin");
    let installer = SymlinkInstaller::new(folder.clone(), Box::new(|_| true));
    contract::cli_installer(&installer, &binary);
    assert!(folder.exists(), "the folder is created when missing");

    let off_path = SymlinkInstaller::new(folder.clone(), Box::new(|_| false));
    off_path.install(&binary).unwrap();
    assert!(matches!(off_path.state(&binary), muesli_core::ports::CliState::NotOnPath { .. }));
    off_path.remove(&binary).unwrap();

    let link = installer.link();
    contract::cli_installer_leaves_foreign_files(&installer, &binary, &|| std::fs::write(&link, "mine").unwrap(), &|| {
        std::fs::read_to_string(&link).is_ok_and(|t| t == "mine")
    });
}

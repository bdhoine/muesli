//! The contract of each port, as a test suite: what every adapter must do, whether it is a fake
//! or the real thing. `tests/fakes.rs` runs every suite against `platform-fake` on every OS;
//! `tests/native.rs` runs them against the adapters of the OS the tests run on.
//!
//! Each suite panics on the first broken rule, so it is called from a `#[test]`.

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::{TimeZone, Utc};
use muesli_core::ports::{
    Access, AudioStream, CliInstaller, CliState, Click, Clock, Frame, LoginItem, MeetingDetector, Notice, Notifier, OnError, OnSamples,
    Permission, Permissions, PlatformPaths, Question, ScreenCapture, SourceKind, TextRecognizer, Trash, Tray, TrayItem, TrayMenu,
    UpdateError, Updater,
};
use muesli_core::Paths;

/// The clock never runs backwards and tells a plausible time.
pub fn clock(clock: &dyn Clock) {
    let a = clock.now();
    let b = clock.now();
    assert!(b >= a, "the clock ran backwards: {a} then {b}");
    assert!(a > Utc.with_ymd_and_hms(2020, 1, 1, 0, 0, 0).unwrap(), "implausible time {a}");
}

/// Folders are absolute and distinct where they must be; Muesli's folders derive from them.
pub fn platform_paths(paths: &dyn PlatformPaths) {
    for (what, dir) in [("data", paths.data_dir()), ("local data", paths.local_data_dir()), ("documents", paths.documents_dir())] {
        assert!(dir.is_absolute(), "{what} folder is not absolute: {}", dir.display());
    }
    assert!(paths.home_dir().is_absolute());
    assert_ne!(paths.data_dir(), paths.documents_dir(), "app data must not live in Documents");
    assert_eq!(paths.env("MUESLI_SURELY_NOT_SET_6F5B"), None);
    let muesli = Paths::from_platform(paths);
    if paths.env("MUESLI_SUPPORT_DIR").is_none() {
        assert_eq!(muesli.support, paths.data_dir().join("Muesli"));
        assert_eq!(muesli.models, paths.local_data_dir().join("Muesli"));
    }
    if paths.env("TRANSCRIPT_DIR").is_none() {
        assert_eq!(muesli.transcripts, paths.documents_dir().join("MeetingTranscripts"));
        assert!(!muesli.transcripts_set_by_environment());
    }
}

/// A trashed file is gone from its folder, a missing one is an error, and the trash has a name.
/// `scratch` is an empty folder the suite may write in.
pub fn trash(trash: &dyn Trash, scratch: &Path) {
    assert!(["Trash", "Recycle Bin"].contains(&trash.name()), "unexpected name {}", trash.name());
    let file = scratch.join("muesli contract test.md");
    std::fs::write(&file, "x").unwrap();
    trash.trash(&file).expect("trashing an existing file");
    assert!(!file.exists(), "the file is still there");
    assert!(trash.trash(&scratch.join("never existed.md")).is_err(), "a missing file must be an error");
}

/// What is set is what is read back. The original setting is restored.
pub fn login_item(item: &dyn LoginItem) {
    let before = item.is_enabled();
    for on in [!before, before] {
        item.set_enabled(on).expect("switching start at login");
        assert_eq!(item.is_enabled(), on);
    }
}

/// Install makes the command available, Remove undoes exactly that, both can be repeated, and
/// what the installer finds is told apart: Installed (or NotOnPath when the folder is not on the
/// PATH) after Install, NotInstalled after Remove. `binary` is the executable to point at.
pub fn cli_installer(installer: &dyn CliInstaller, binary: &Path) {
    installer.remove(binary).expect("removing when it is not installed is fine");
    assert_eq!(installer.state(binary), CliState::NotInstalled);
    installer.install(binary).expect("installing");
    assert!(matches!(installer.state(binary), CliState::Installed | CliState::NotOnPath { .. }), "{:?}", installer.state(binary));
    installer.install(binary).expect("installing twice is fine");
    installer.remove(binary).expect("removing");
    assert_eq!(installer.state(binary), CliState::NotInstalled);
    installer.remove(binary).expect("removing twice is fine");
}

/// Something of the user's where the link would go is never overwritten and never removed.
/// `occupy` puts it there (`path` is where the adapter looks).
pub fn cli_installer_leaves_foreign_files(installer: &dyn CliInstaller, binary: &Path, occupy: &dyn Fn(), still_there: &dyn Fn() -> bool) {
    occupy();
    assert!(matches!(installer.state(binary), CliState::Taken { .. }), "{:?}", installer.state(binary));
    assert!(installer.install(binary).is_err(), "installing over a foreign file must fail");
    installer.remove(binary).expect("removing leaves a foreign file alone");
    assert!(still_there(), "the foreign file is gone");
    assert!(matches!(installer.state(binary), CliState::Taken { .. }));
}

/// Every permission has an answer; one the platform does not have needs nothing and asking for it
/// changes nothing.
pub fn permissions(permissions: &dyn Permissions) {
    for p in Permission::ALL {
        let access = permissions.status(p);
        if access == Access::NotNeeded {
            permissions.request(p).expect("asking for a permission the platform does not have is a no-op");
            assert_eq!(permissions.status(p), Access::NotNeeded);
            assert!(access.is_granted());
        }
    }
    assert!(!Access::Denied.is_granted() && !Access::NotAsked.is_granted() && !Access::Unknown.is_granted());
}

/// Asking for a permission that was not asked yet leaves it decided (allowed or denied).
/// Only for adapters that can answer without a person: the fakes.
pub fn permissions_request_decides(permissions: &dyn Permissions) {
    for p in Permission::ALL {
        if permissions.status(p) == Access::NotAsked {
            permissions.request(p).unwrap();
            assert!(matches!(permissions.status(p), Access::Allowed | Access::Denied), "{p:?} still undecided");
        }
    }
}

/// Showing a question or notice either works or says why; it never panics or blocks.
pub fn notifier(notifier: &dyn Notifier) {
    let question = Question {
        title: "Looks like a meeting: Contract test".into(),
        body: "Detected via test. Start transcribing?".into(),
        accept: "Start transcribing".into(),
        decline: "Not now".into(),
        click: Click::Accept,
    };
    if let Err(why) = notifier.ask(&question, Box::new(|_| {}), Box::new(|| {})) {
        assert!(!why.is_empty(), "a refusal says why");
    }
    let notice = Notice { title: "Saved: Contract test".into(), body: "Test.".into(), action: Some("Open".into()) };
    if let Err(why) = notifier.notify(&notice, Box::new(|| {})) {
        assert!(!why.is_empty(), "a refusal says why");
    }
}

/// A shown question is answered exactly once with what the user chose. `answer` plays the user.
pub fn notifier_answers_once(notifier: &dyn Notifier, answer: &dyn Fn(bool) -> bool) {
    for choice in [true, false] {
        let got = Arc::new(Mutex::new(Vec::new()));
        let sink = got.clone();
        let q = Question { title: "t".into(), body: "b".into(), accept: "Yes".into(), decline: "No".into(), click: Click::Accept };
        notifier.ask(&q, Box::new(move |a| sink.lock().unwrap().push(a)), Box::new(|| {})).unwrap();
        assert!(answer(choice));
        assert!(!answer(choice), "a question is answered once");
        assert_eq!(*got.lock().unwrap(), vec![choice]);
    }
}

/// A click on the notification itself does what the question says: `Click::Accept` answers yes,
/// `Click::Open` calls `on_open` and leaves the question open. `click` plays the user.
pub fn notifier_click(notifier: &dyn Notifier, click: &dyn Fn() -> bool) {
    let answers = Arc::new(Mutex::new(Vec::new()));
    let opened = Arc::new(Mutex::new(0u32));
    let (sink, count) = (answers.clone(), opened.clone());
    let q = Question { title: "t".into(), body: "b".into(), accept: "Yes".into(), decline: "No".into(), click: Click::Accept };
    notifier.ask(&q, Box::new(move |a| sink.lock().unwrap().push(a)), Box::new(move || *count.lock().unwrap() += 1)).unwrap();
    assert!(click());
    assert_eq!(*answers.lock().unwrap(), vec![true], "a click on an accept-on-click question starts it");
    assert_eq!(*opened.lock().unwrap(), 0);

    let (sink, count) = (answers.clone(), opened.clone());
    answers.lock().unwrap().clear();
    let q = Question { click: Click::Open, ..q };
    notifier.ask(&q, Box::new(move |a| sink.lock().unwrap().push(a)), Box::new(move || *count.lock().unwrap() += 1)).unwrap();
    assert!(click());
    assert!(answers.lock().unwrap().is_empty(), "opening answers nothing");
    assert_eq!(*opened.lock().unwrap(), 1);
}

/// The tray takes any menu, the same one twice, and an empty one.
pub fn tray(tray: &dyn Tray) {
    let menu = TrayMenu {
        items: vec![
            TrayItem::Label { label: "Transcribing · Contract test".into() },
            TrayItem::Action { id: "stop".into(), label: "Stop and Save".into(), enabled: true, detail: Some("Started 14:30".into()) },
            TrayItem::Separator,
            TrayItem::Action { id: "quit".into(), label: "Quit Muesli".into(), enabled: true, detail: None },
        ],
        transcribing: true,
        tooltip: "Muesli".into(),
        transcribing_since: None,
        update_ready: true,
    };
    tray.show(&menu);
    tray.show(&menu);
    tray.show(&TrayMenu { transcribing: false, ..menu.clone() });
    tray.show(&TrayMenu::default());
}

/// Sampling is quick and stable: two samples in a row agree on what cannot change that fast.
pub fn meeting_detector(detector: &dyn MeetingDetector) {
    let now = Utc::now();
    let started = std::time::Instant::now();
    let a = detector.sample(now);
    let b = detector.sample(now);
    assert!(started.elapsed() < Duration::from_secs(2), "sampling must be quick; it runs every few seconds");
    assert_eq!(a.calendar.is_some(), b.calendar.is_some());
}

/// A source delivers samples only between `start` and `stop`, and stops when dropped.
/// `start` opens the source; `produce` makes it deliver something (feeds a fake, or waits for a
/// real device).
pub fn audio_source(start: &dyn Fn(OnSamples, OnError) -> Result<Box<dyn AudioStream>, String>, produce: &dyn Fn(), real_time: bool) {
    let count = Arc::new(AtomicUsize::new(0));
    let sink = count.clone();
    let mut stream = start(
        Box::new(move |s: &[f32]| {
            sink.fetch_add(s.len(), Ordering::SeqCst);
        }),
        Arc::new(|_| {}),
    )
    .expect("start");
    produce();
    if real_time {
        std::thread::sleep(Duration::from_millis(1500));
    }
    stream.stop();
    let heard = count.load(Ordering::SeqCst);
    assert!(heard > 0, "no samples arrived while running");
    produce();
    if real_time {
        std::thread::sleep(Duration::from_millis(300));
    }
    assert_eq!(count.load(Ordering::SeqCst), heard, "samples arrived after stop");

    // Dropping without stop also stops.
    let count = Arc::new(AtomicUsize::new(0));
    let sink = count.clone();
    let stream = start(
        Box::new(move |s: &[f32]| {
            sink.fetch_add(s.len(), Ordering::SeqCst);
        }),
        Arc::new(|_| {}),
    )
    .expect("restart");
    drop(stream);
    produce();
    if real_time {
        std::thread::sleep(Duration::from_millis(300));
    }
    assert_eq!(count.load(Ordering::SeqCst), 0, "samples arrived after drop");
}

/// The running version is a version; a check says "up to date", offers a newer stable version or
/// says why it could not check; nothing can be installed before a verified download.
pub fn updater(updater: &dyn Updater) {
    let current = updater.current_version();
    assert!(muesli_core::update::is_newer("999.0.0", &current), "the current version {current:?} is not a version");
    let started = std::time::Instant::now();
    match updater.check() {
        Ok(None) => {}
        Ok(Some(release)) => {
            assert!(muesli_core::update::is_newer(&release.version, &current), "offered {} while running {current}", release.version)
        }
        Err(why) => assert!(!why.to_string().is_empty(), "a failed check says why"),
    }
    assert!(started.elapsed() < Duration::from_secs(20), "a check gives up after 15 s");
    assert!(updater.install_and_restart().is_err(), "nothing downloaded, nothing to install");
    assert!(updater.install_on_quit().is_err(), "nothing downloaded, nothing to install");
}

/// With a newer release on offer: the download reports progress and can then be installed once;
/// a download that does not match the signature is never installed. `bad_signature` makes the
/// next download fail its verification. Only for adapters that can be driven: the fakes.
pub fn updater_installs_only_verified_downloads(updater: &dyn Updater, bad_signature: &dyn Fn(bool)) {
    let release = updater.check().expect("check").expect("a newer release is on offer");
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = seen.clone();
    updater.download(&release, Box::new(move |received, total| sink.lock().unwrap().push((received, total)))).expect("download");
    let seen = seen.lock().unwrap().clone();
    assert!(!seen.is_empty(), "no progress reported");
    assert!(seen.windows(2).all(|w| w[0].0 <= w[1].0), "progress went backwards");
    updater.install_on_quit().expect("install a verified download");
    assert!(updater.install_and_restart().is_err(), "a download installs once");

    bad_signature(true);
    let release = updater.check().unwrap().unwrap();
    assert_eq!(updater.download(&release, Box::new(|_, _| {})), Err(UpdateError::BadSignature));
    assert!(updater.install_and_restart().is_err(), "a download that failed verification was discarded");
    bad_signature(false);
}

/// The screen lists at least one display, every source names a display that is listed, a
/// capture of each display has pixels and respects the size asked for, and a source that is not
/// there is an error. `own_window`, when given, is a title of one of the calling app's windows:
/// it must not be listed (Muesli's windows are never captured).
pub fn screen_capture(screen: &dyn ScreenCapture, own_window: Option<&str>) {
    let sources = screen.sources().expect("listing the screen");
    let displays: Vec<_> = sources.iter().filter(|s| s.kind == SourceKind::Display).collect();
    assert!(!displays.is_empty(), "no display listed");
    let mut ids = std::collections::HashSet::new();
    for s in &sources {
        assert!(ids.insert(s.id.clone()), "two sources share the id {}", s.id);
        assert!(s.bounds.width > 0.0 && s.bounds.height > 0.0, "{} has no size", s.id);
        if s.kind == SourceKind::Display {
            assert!(s.app.is_empty(), "a display has no app");
        }
        if let Some(own) = own_window {
            assert!(s.title != own, "the app's own window {own:?} is listed");
        }
    }
    for d in displays {
        let frame = screen.capture(&d.id, &[], 640).expect("capturing a display");
        assert!(frame.width > 0 && frame.height > 0);
        assert!(frame.width.max(frame.height) <= 640, "asked for 640, got {}x{}", frame.width, frame.height);
        assert_eq!(frame.rgba.len(), (frame.width * frame.height * 4) as usize, "RGBA, four bytes a pixel");
        let aspect = d.bounds.width / d.bounds.height;
        let got = frame.width as f64 / frame.height as f64;
        assert!((aspect - got).abs() / aspect < 0.05, "the picture keeps the display's shape: {aspect:.2} vs {got:.2}");
    }
    assert!(screen.capture("muesli-contract-no-such-source", &[], 640).is_err(), "a missing source must be an error");
}

/// Text recognition (SC11): a picture with text gives it back, lines top to bottom; a plain one
/// and a tiny one give nothing, without an error. `with_text` must show each of `expected`
/// (compared without case); `languages` are passed as the engine passes the user's.
pub fn text_recognizer(text: &dyn TextRecognizer, with_text: &Frame, expected: &[&str]) {
    let languages = vec!["en".to_string(), "nl".to_string()];
    let words = vec!["LocalVQE".to_string(), "Muesli".to_string()];
    let read = text.recognize(with_text, &languages, &words).expect("reading a picture with text");
    let lower = read.to_lowercase();
    for word in expected {
        assert!(lower.contains(&word.to_lowercase()), "{word:?} not in {read:?}");
    }
    assert_eq!(read.trim(), read, "no blank lines around the text");
    let first = expected.first().map(|w| w.to_lowercase()).unwrap_or_default();
    let last = expected.last().map(|w| w.to_lowercase()).unwrap_or_default();
    assert!(lower.find(&first) <= lower.find(&last), "top to bottom: {read:?}");

    let plain = Frame { width: 320, height: 180, rgba: [235, 235, 235, 255].repeat(320 * 180) };
    assert_eq!(text.recognize(&plain, &languages, &words).expect("reading a plain picture"), "");
    let tiny = Frame { width: 1, height: 1, rgba: vec![0, 0, 0, 255] };
    assert_eq!(text.recognize(&tiny, &[], &[]).expect("reading a 1 x 1 picture"), "");
}

/// The words on [`slide_with_text`], top to bottom.
pub const SLIDE_WORDS: [&str; 3] = ["Quarterly roadmap", "LocalVQE", "Kubernetes"];

/// `fixtures/screenshots/slide-text.jpg`: a 1280 x 720 slide showing [`SLIDE_WORDS`].
pub fn slide_with_text() -> Frame {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/screenshots/slide-text.jpg");
    let image = image::open(&path).expect("the fixture slide").to_rgba8();
    Frame { width: image.width(), height: image.height(), rgba: image.into_raw() }
}

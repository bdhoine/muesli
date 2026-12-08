//! Pausing and resuming transcribing: the microphone and the call's audio are released, the
//! meeting keeps its times and shows the pause, a reminder after 15 minutes and a stop after an hour.

mod common;

use common::{wait_for, Harness};
use muesli_core::control::Event;
use muesli_core::store::MeetingStore;
use muesli_core::{Meeting, Pause, ScreenshotMode};
use muesli_engine::{Intent, CALL_END_DELAY, PAUSE_LIMIT, PAUSE_REMINDER};

/// Setup done, the model ready and assistant access on (for `follow`).
fn ready() -> Harness {
    let dir = tempfile::tempdir().unwrap();
    let fakes = muesli_platform_fake::FakePlatform::new(dir.path());
    let paths = muesli_core::Paths::from_platform(&*fakes.paths);
    std::fs::create_dir_all(&paths.support).unwrap();
    muesli_core::Preferences { onboarding_done: true, mcp_enabled: true, ..Default::default() }.save(&paths).unwrap();
    Harness::with(dir, fakes, muesli_engine::fake::FakeSpeech::ready())
}

fn started() -> Harness {
    let h = ready();
    h.engine.intent(Intent::StartTranscribing { title: Some("Weekly sync".into()) });
    wait_for("transcribing", || h.transcribing());
    h
}

fn paused(h: &Harness) -> bool {
    h.engine.app_status().app_state == "paused"
}

fn on_disk(h: &Harness) -> Meeting {
    MeetingStore::new(&h.engine.paths()).all().remove(0)
}

fn tray(h: &Harness) -> Vec<String> {
    h.menu_labels()
}

#[test]
fn pause_releases_both_streams_and_resume_opens_them_again_at_the_meetings_time() {
    let h = started();
    let mut follower = h.engine.follow(false, false).unwrap();
    h.talk(3.0);
    h.fakes.mic.feed_silence(2.0);
    h.fakes.system_audio.feed_silence(2.0);
    wait_for("the live text", || h.engine.main_view().reader.is_some_and(|r| r.lines.len() == 2));
    h.advance(6); // the clock moves with the audio
    assert!(tray(&h).contains(&"Pause Transcribing".to_string()), "{:?}", tray(&h));

    h.engine.intent(Intent::PauseTranscribing);
    assert!(paused(&h));
    assert!(!h.fakes.mic.is_running() && !h.fakes.system_audio.is_running(), "nothing listens");
    let labels = tray(&h);
    assert!(labels.contains(&"# Paused · Weekly sync".to_string()) && labels.contains(&"Resume Transcribing".to_string()), "{labels:?}");
    let reader = h.engine.main_view().reader.unwrap();
    assert_eq!(reader.pause.as_ref().map(|p| (p.paused, p.label.as_str())), Some((true, "Resume")));
    assert_eq!(reader.listening.as_deref(), Some("Paused · nothing is heard until you resume"));
    assert_eq!(reader.pauses.len(), 1);
    assert_eq!(reader.pauses[0].position, 2, "after the lines said before it");
    assert_eq!(h.engine.main_view().live.unwrap().status, "Paused");
    assert_eq!(on_disk(&h).pauses.len(), 1);
    assert_eq!(on_disk(&h).pauses[0].end, None, "open while paused");

    h.advance(600); // ten minutes paused
    h.engine.intent(Intent::ResumeTranscribing);
    assert!(h.transcribing());
    assert!(h.fakes.mic.is_running() && h.fakes.system_audio.is_running());
    h.talk(3.0);
    h.fakes.mic.feed_silence(2.0);
    h.fakes.system_audio.feed_silence(2.0);
    wait_for("the text after the pause", || h.engine.main_view().reader.is_some_and(|r| r.lines.len() == 4));
    let m = on_disk(&h);
    let pause = m.pauses[0].clone();
    assert!((600.0..=615.0).contains(&pause.end.unwrap()), "{pause:?}");
    let after = m.transcript.iter().map(|s| s.start).fold(0.0, f64::max);
    assert!(after >= pause.end.unwrap() - 1.0, "the new text keeps the meeting's time: {after} after {pause:?}");

    h.engine.intent(Intent::StopAndSave);
    wait_for("saved", || h.idle());
    let events = follower.poll();
    assert!(events.contains(&Event::Paused) && events.contains(&Event::Resumed), "{events:?}");
    let exported =
        std::fs::read_dir(&h.engine.paths().transcripts).unwrap().flatten().find(|e| e.path().extension().is_some_and(|x| x == "md"));
    let md = std::fs::read_to_string(exported.unwrap().path()).unwrap();
    assert!(md.contains("*Paused until 10:"), "{md}");
}

#[test]
fn resume_that_cannot_open_the_microphone_stays_paused_and_says_why() {
    let h = started();
    h.engine.intent(Intent::PauseTranscribing);
    *h.fakes.mic.fail_with.lock().unwrap() = Some("No microphone.".into());
    h.engine.intent(Intent::ResumeTranscribing);
    assert!(paused(&h));
    let toast = h.engine.main_view().toast.map(|t| t.text).unwrap_or_default();
    assert!(toast.contains("could not resume") && toast.contains("No microphone."), "{toast}");
    *h.fakes.mic.fail_with.lock().unwrap() = None;
    h.engine.intent(Intent::ResumeTranscribing);
    assert!(h.transcribing());
}

#[test]
fn after_15_minutes_a_notification_offers_resume_once() {
    let h = started();
    h.engine.intent(Intent::PauseTranscribing);
    h.advance(PAUSE_REMINDER - 2);
    assert!(h.fakes.notifier.notices().is_empty());
    h.advance(3);
    let notice = h.fakes.notifier.notices().pop().expect("a reminder");
    assert_eq!(notice.title, "Still paused: Weekly sync");
    assert_eq!(notice.action.as_deref(), Some("Resume"));
    h.advance(10 * 60);
    assert_eq!(h.fakes.notifier.notices().len(), 1, "once");
    assert!(h.fakes.notifier.click_action());
    wait_for("resumed", || h.transcribing());
}

#[test]
fn after_an_hour_paused_it_stops_and_saves() {
    let h = started();
    h.engine.intent(Intent::PauseTranscribing);
    h.advance(PAUSE_LIMIT + 1);
    wait_for("saved", || h.idle());
    let m = on_disk(&h);
    assert_eq!(m.state, muesli_core::MeetingState::Ready);
    let end = m.pauses[0].end.expect("the pause ends with the meeting");
    assert!(end >= PAUSE_LIMIT as f64 - 2.0, "{end}");
    let notice = h.fakes.notifier.notices().pop().unwrap();
    assert_eq!(notice.title, "Saved: Weekly sync");
    assert_eq!(notice.body, "Paused for an hour, so Muesli stopped and saved the transcript.");
    assert_eq!(notice.action.as_deref(), Some("Open"));
}

#[test]
fn the_end_of_the_call_while_paused_asks_as_usual() {
    let h = Harness::ready();
    h.call_for(20, true);
    assert!(h.fakes.notifier.answer(true));
    wait_for("transcribing", || h.transcribing());
    h.advance(10);
    h.engine.intent(Intent::PauseTranscribing);
    h.mic_free();
    h.advance(CALL_END_DELAY + 5);
    let question = h.fakes.notifier.pending_question().expect("the end-of-call question");
    assert_eq!(question.body, "Transcribing is paused. Stop and save the transcript?");
    assert_eq!(question.decline, "Keep it paused");
    assert!(h.fakes.notifier.answer(true));
    wait_for("saved", || h.idle());
    assert!(on_disk(&h).pauses[0].end.is_some());
}

#[test]
fn no_screenshots_while_paused() {
    let h = Harness::ready();
    h.engine.intent(Intent::SetScreenshotMode { mode: ScreenshotMode::Manual });
    h.engine.intent(Intent::StartTranscribing { title: None });
    wait_for("transcribing", || h.transcribing());
    h.engine.intent(Intent::PauseTranscribing);
    let reader = h.engine.main_view().reader.unwrap();
    let camera = reader.screenshot.expect("the camera button stays");
    assert!(!camera.enabled);
    assert!(camera.hint.contains("paused"), "{}", camera.hint);
    assert!(tray(&h).contains(&"(Take Screenshot)".to_string()), "{:?}", tray(&h));
}

#[test]
fn a_pause_is_stored_with_the_meeting() {
    let h = started();
    h.engine.intent(Intent::PauseTranscribing);
    h.engine.intent(Intent::PauseTranscribing); // twice: one pause
    h.advance(5);
    h.engine.intent(Intent::StopAndSave);
    wait_for("saved", || h.idle());
    let pauses = on_disk(&h).pauses;
    assert_eq!(pauses.len(), 1);
    assert!(matches!(pauses[0], Pause { end: Some(_), .. }));
}

//! Screenshots of what is shared in a call (REQUIREMENTS section 3c): by hand from the menu, the
//! live reader's camera button or the keyboard shortcut, and in Automatic mode one for every new
//! slide. What to capture is decided in `muesli_core::share`, when a slide is new in
//! `muesli_core::slides`; the `ScreenCapture` port takes the pictures. Nothing is captured
//! without the Screen Recording permission, so capturing never makes the system ask.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;

use chrono::{DateTime, Duration, Utc};
use muesli_core::paths::Paths;
use muesli_core::ports::{Frame, Permission, TextRecognizer};
use muesli_core::preferences::SCREENSHOT_SHORTCUTS;
use muesli_core::share::{self, Target};
use muesli_core::slides::{SlideWatcher, Thumb};
use muesli_core::store::MeetingStore;
use muesli_core::{Meeting, Screenshot, ScreenshotKind, ScreenshotMode};

use super::{clock_text, Activity, Engine, ToastState};
use crate::views::{Choice, ScreenshotButton, ScreenshotsView, ShotView, SwitchText};

/// The long side of a stored screenshot, at most (SC8): sharp for slides, a third of the bytes of
/// a 4K picture.
pub const MAX_SIDE: u32 = 1920;
/// The long side of the picture taken, at most: the screen's own pixels (a 6K display fits), so
/// the text is read from the sharpest picture there is (SC11) before it is shrunk to store.
pub const CAPTURE_SIDE: u32 = 6144;
/// Full pictures waiting for their text, at most; beyond this a screenshot's text is read from
/// the stored size, so a burst never holds many large pictures in memory.
const TEXT_QUEUE: usize = 2;
/// JPEG quality of a screenshot.
pub const JPEG_QUALITY: u8 = 85;
/// The long side of the small picture looked at once a second in Automatic mode.
const SAMPLE_SIDE: u32 = 320;
/// How often Automatic mode looks.
const SAMPLE_EVERY: i64 = 1;
/// How often Automatic mode decides again what to look at (someone started sharing).
const RETARGET_EVERY: i64 = 5;

/// How long Stop waits for the text of the last screenshots before it saves without it.
pub(super) const TEXT_WAIT: std::time::Duration = std::time::Duration::from_secs(20);

/// Reads the text on the screenshots of one meeting (SC11), one at a time, on its own thread:
/// never on the transcribing thread, never in `tick`. It writes through the meeting the session
/// holds, so it never races the live transcript's saves.
pub(super) struct TextWorker {
    jobs: mpsc::Sender<(String, Frame)>,
    /// Pictures sent and not read yet.
    waiting: Arc<std::sync::atomic::AtomicUsize>,
    done: mpsc::Receiver<()>,
    /// Set when Stop gave up waiting: later text is not written any more.
    late: Arc<AtomicBool>,
    meeting: Arc<Mutex<Meeting>>,
    _thread: JoinHandle<()>,
}

impl TextWorker {
    /// `words` are names and terms to expect (the vocabulary), a hint for the recognizer.
    pub(super) fn start(
        text: Arc<dyn TextRecognizer>,
        meeting: Arc<Mutex<Meeting>>,
        paths: Paths,
        languages: Vec<String>,
        words: Vec<String>,
    ) -> Self {
        let (jobs, rx) = mpsc::channel::<(String, Frame)>();
        let (done_tx, done) = mpsc::channel();
        let late = Arc::new(AtomicBool::new(false));
        let waiting = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let thread = {
            let (meeting, late, waiting) = (meeting.clone(), late.clone(), waiting.clone());
            std::thread::spawn(move || {
                for (file, frame) in rx {
                    if late.load(Ordering::SeqCst) {
                        waiting.fetch_sub(1, Ordering::SeqCst);
                        continue; // Stop gave up waiting: drop the rest unread (review N8)
                    }
                    // A failure leaves the text empty; nothing to tell the user.
                    let read = text.recognize(&frame, &languages, &words);
                    drop(frame);
                    waiting.fetch_sub(1, Ordering::SeqCst);
                    let Ok(read) = read else { continue };
                    let mut m = meeting.lock().unwrap();
                    if read.trim().is_empty() || late.load(Ordering::SeqCst) {
                        continue;
                    }
                    MeetingStore::new(&paths).set_screenshot_text(&mut m, &file, &read, !text.checks_confidence());
                }
                let _ = done_tx.send(());
            })
        };
        Self { jobs, waiting, done, late, meeting, _thread: thread }
    }

    /// Reads a screenshot's text in the background, from the full picture unless
    /// [`TEXT_QUEUE`] pictures already wait: then from the picture shrunk to the stored size.
    pub(super) fn read(&self, file: &str, frame: Frame) {
        let frame = if self.waiting.load(Ordering::SeqCst) >= TEXT_QUEUE { shrink(&frame, MAX_SIDE) } else { frame };
        self.waiting.fetch_add(1, Ordering::SeqCst);
        if self.jobs.send((file.to_string(), frame)).is_err() {
            self.waiting.fetch_sub(1, Ordering::SeqCst);
        }
    }

    /// No more screenshots: waits for the text of the ones queued, at most `wait`. Text that
    /// comes later is dropped, so it never rewrites a meeting that has been saved meanwhile.
    pub(super) fn finish(self, wait: std::time::Duration) {
        let Self { jobs, done, late, meeting, .. } = self;
        drop(jobs);
        if done.recv_timeout(wait).is_err() {
            let _m = meeting.lock().unwrap(); // not while the worker writes
            late.store(true, Ordering::SeqCst);
        }
    }
}

/// Screenshots of the meeting being transcribed, and a delete waiting for its undo.
#[derive(Default)]
pub(super) struct ShotState {
    watcher: SlideWatcher,
    target: Option<Target>,
    target_chosen: Option<DateTime<Utc>>,
    last_sample: Option<DateTime<Utc>>,
    /// A capture runs; another waits for it.
    busy: bool,
    /// A screenshot was asked for by hand while a capture ran: it is taken as soon as that ends
    /// (review N4).
    wanted_by_hand: bool,
    pub(super) pending: Option<PendingShot>,
    /// The keys registered with the host now.
    shortcut: Option<String>,
    /// Why the keys could not be registered.
    shortcut_error: Option<String>,
}

/// A screenshot deleted from the reader: hidden at once, trashed when the undo toast is gone.
#[derive(Debug, Clone)]
pub(super) struct PendingShot {
    pub(super) id: String,
    pub(super) file: String,
    pub(super) at: DateTime<Utc>,
}

/// How the keys read on this platform: "⌥⇧⌘S" on a Mac, "Ctrl+Alt+Shift+S" on Windows.
pub fn shortcut_label(keys: &str, mac: bool) -> String {
    if keys.is_empty() {
        return "None".into();
    }
    let parts: Vec<&str> = keys.split('+').collect();
    let (modifiers, key) = parts.split_at(parts.len() - 1);
    if mac {
        let mut out = String::new();
        // macOS writes modifiers in the order ⌃⌥⇧⌘.
        for (name, symbol) in [("Control", "⌃"), ("Alt", "⌥"), ("Shift", "⇧"), ("CommandOrControl", "⌘"), ("Command", "⌘")] {
            if modifiers.contains(&name) {
                out += symbol;
            }
        }
        out + key[0]
    } else {
        let mut words: Vec<&str> = Vec::new();
        for (name, word) in [("CommandOrControl", "Ctrl"), ("Control", "Ctrl"), ("Alt", "Alt"), ("Shift", "Shift")] {
            if modifiers.contains(&name) && !words.contains(&word) {
                words.push(word);
            }
        }
        words.push(key[0]);
        words.join("+")
    }
}

/// The frame with its long side at most `max` (never enlarged).
fn shrink(frame: &Frame, max: u32) -> Frame {
    use image::{imageops, ImageBuffer, Rgba};
    let long = frame.width.max(frame.height);
    let Some(picture) = ImageBuffer::<Rgba<u8>, &[u8]>::from_raw(frame.width, frame.height, &frame.rgba[..]).filter(|_| long > max) else {
        return frame.clone();
    };
    let scale = max as f64 / long as f64;
    let (w, h) = (((frame.width as f64 * scale).round() as u32).max(1), ((frame.height as f64 * scale).round() as u32).max(1));
    Frame { width: w, height: h, rgba: imageops::resize(&picture, w, h, imageops::FilterType::Triangle).into_raw() }
}

/// A JPEG of a frame (SC8), shrunk first if it is larger than [`MAX_SIDE`].
pub fn jpeg(frame: &Frame) -> Result<(Vec<u8>, u32, u32), String> {
    use image::{imageops, ExtendedColorType, ImageBuffer, ImageEncoder, Rgba};
    let picture: ImageBuffer<Rgba<u8>, &[u8]> =
        ImageBuffer::from_raw(frame.width, frame.height, &frame.rgba[..]).ok_or("The picture has the wrong size.")?;
    let long = frame.width.max(frame.height);
    let smaller;
    let (rgba, w, h): (&[u8], u32, u32) = if long > MAX_SIDE {
        let scale = MAX_SIDE as f64 / long as f64;
        let (w, h) = (((frame.width as f64 * scale).round() as u32).max(1), ((frame.height as f64 * scale).round() as u32).max(1));
        smaller = imageops::resize(&picture, w, h, imageops::FilterType::Triangle);
        (smaller.as_raw(), w, h)
    } else {
        (&frame.rgba, frame.width, frame.height)
    };
    let rgb: Vec<u8> = rgba.as_chunks::<4>().0.iter().flat_map(|&[r, g, b, _]| [r, g, b]).collect();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY)
        .write_image(&rgb, w, h, ExtendedColorType::Rgb8)
        .map_err(|e| e.to_string())?;
    Ok((out, w, h))
}

impl Engine {
    fn screen_recording_allowed(&self) -> bool {
        self.platform.permissions.status(Permission::ScreenRecording).is_granted()
    }

    /// Why a screenshot cannot be taken now, or `None` when it can.
    pub(super) fn screenshot_blocker(&self) -> Option<String> {
        let (mode, transcribing, paused) = {
            let s = self.lock();
            (s.prefs.screenshots, s.activity == Activity::Transcribing && s.session.is_some(), s.is_paused())
        };
        if !mode.is_on() {
            Some("Screenshots are off in Settings.".into())
        } else if !transcribing {
            Some("Screenshots are taken while transcribing.".into())
        } else if paused {
            Some("Transcribing is paused: resume it to take screenshots.".into())
        } else if !self.screen_recording_allowed() {
            Some("Allow Screen Recording in Settings to take screenshots.".into())
        } else {
            None
        }
    }

    /// Automatic mode watching the whole screen (no meeting window found): the live reader says so,
    /// since anything on it (mail, chats, notifications) can end up in a screenshot (review S3).
    pub(super) fn whole_screen_note(&self) -> Option<String> {
        let s = self.lock();
        let whole = s.prefs.screenshots == ScreenshotMode::Automatic
            && s.activity == Activity::Transcribing
            && s.shots.target.as_ref().is_some_and(|t| t.reason == share::Reason::ActiveDisplay);
        whole.then(|| {
            "Taking screenshots of your screen: no shared screen or meeting window found, so anything on it can be kept.".to_string()
        })
    }

    /// The meeting being transcribed now.
    fn live_meeting(&self) -> Option<Arc<Mutex<Meeting>>> {
        self.lock().session.as_ref().map(|x| x.meeting.clone())
    }

    /// Seconds into the meeting being transcribed, on the transcript's clock (from when the audio
    /// started), so a screenshot sits among what was said while it was shown.
    fn meeting_seconds(&self, now: DateTime<Utc>) -> f64 {
        let start = self.lock().session.as_ref().map(|x| x.audio_start);
        start.map_or(0.0, |s| (now - s).num_milliseconds().max(0) as f64 / 1000.0)
    }

    /// What to capture: chosen again when `fresh`, else the last choice.
    fn shot_target(&self, fresh: bool) -> Result<Target, String> {
        if !fresh {
            if let Some(target) = self.lock().shots.target.clone() {
                return Ok(target);
            }
        }
        let sources = self.platform.screen.sources()?;
        let target = share::choose(&sources).ok_or("There is no screen to capture.")?;
        let now = self.now();
        let mut s = self.lock();
        if s.shots.target.as_ref().map(|t| &t.source) != Some(&target.source) {
            s.shots.watcher.restart(); // something else is captured now
        }
        s.shots.target = Some(target.clone());
        s.shots.target_chosen = Some(now);
        Ok(target)
    }

    /// Takes one screenshot of the shared content and saves it with the meeting being transcribed.
    fn take_screenshot(&self, kind: ScreenshotKind) -> Result<Screenshot, String> {
        if let Some(why) = self.screenshot_blocker() {
            return Err(why);
        }
        let meeting = self.live_meeting().ok_or("Screenshots are taken while transcribing.")?;
        let target = self.shot_target(kind == ScreenshotKind::Manual)?;
        let frame = self.platform.screen.capture(&target.source, &target.exclude, CAPTURE_SIDE).inspect_err(|_| {
            self.lock().shots.target = None;
        })?;
        // From a copy the size of the once-a-second samples: the thumbnail of a full-size picture
        // samples text and thin lines differently, so the same slide would not match (review N2).
        let thumb = Thumb::of(&shrink(&frame, SAMPLE_SIDE));
        if thumb.is_blank() {
            return Err("There was nothing to capture: the shared content is empty or protected.".into());
        }
        // Teams' meeting window with nobody sharing is the video tiles and the chat: a chat message
        // or someone joining looks like a new slide. Automatic mode keeps it only when Teams shows
        // the controls it has while someone shares (read now; the text is kept with it).
        let mut read = None;
        if kind == ScreenshotKind::Automatic && target.reason == share::Reason::MeetingWindow {
            let (languages, words) = {
                let s = self.lock();
                let languages = s.prefs.effective_languages(&self.options.system_languages);
                (languages, s.session.as_ref().map(|x| x.vocabulary.terms.clone()).unwrap_or_default())
            };
            let text = self.platform.text.recognize(&frame, &languages, &words).unwrap_or_default();
            // No text at all: recognition is not available (Windows without an OCR language);
            // nothing to judge by, so as before.
            if !text.trim().is_empty() && !share::shows_a_share(&text) {
                return Err("Nobody is sharing in the meeting window.".into());
            }
            read = Some(text);
        }
        let (bytes, w, h) = jpeg(&frame)?;
        let paths = self.paths(); // the engine's lock first, then the meeting's
        let at = self.meeting_seconds(self.now());
        let shot = {
            let mut m = meeting.lock().unwrap();
            MeetingStore::new(&paths).add_screenshot(&mut m, &bytes, kind, at, (w, h)).map_err(|e| e.to_string())?
        };
        {
            let mut s = self.lock();
            if kind == ScreenshotKind::Manual {
                s.shots.watcher.kept_by_hand(shot.at, thumb);
            }
            match read {
                // Read already: kept with it at once (the meeting's lock after the engine's).
                Some(text) if !text.trim().is_empty() => {
                    let unchecked = !self.platform.text.checks_confidence();
                    if let Some(m) = s.session.as_ref().map(|x| x.meeting.clone()) {
                        MeetingStore::new(&paths).set_screenshot_text(&mut m.lock().unwrap(), &shot.file, &text, unchecked);
                    }
                }
                _ => {
                    if let Some(text) = s.session.as_ref().and_then(|x| x.text.as_ref()) {
                        text.read(&shot.file, frame);
                    }
                }
            }
        }
        self.emit(muesli_core::control::Event::Screenshot);
        Ok(shot)
    }

    /// The menu, the camera button or the shortcut (SC4).
    pub(super) fn screenshot_by_hand(&self) -> Result<(), String> {
        {
            let mut s = self.lock();
            if s.shots.busy {
                s.shots.wanted_by_hand = true; // taken when the capture under way ends
                return Ok(());
            }
            s.shots.busy = true;
            s.shots.wanted_by_hand = false;
        }
        let result = self.take_screenshot(ScreenshotKind::Manual);
        let again;
        let id = self.live_meeting().map(|m| m.lock().unwrap().id.clone());
        {
            let mut s = self.lock();
            s.shots.busy = false;
            again = std::mem::take(&mut s.shots.wanted_by_hand);
            let at = self.now();
            let toast = match &result {
                Ok(shot) => {
                    ToastState { text: "Screenshot saved".into(), undo: false, at, image: id.map(|id| format!("shots/{id}/{}", shot.file)) }
                }
                Err(why) => ToastState { text: why.clone(), undo: false, at, image: None },
            };
            // An Undo toast stays (its Undo button would be gone); this one shows after it.
            if s.toast.as_ref().is_some_and(|t| t.undo) {
                s.toast_after = Some(toast);
            } else {
                s.toast = Some(toast);
            }
        }
        self.changed();
        if again {
            let _ = self.screenshot_by_hand(); // pressed again while this one was taken
        }
        result.map(|_| ())
    }

    /// Every tick while transcribing in Automatic mode: one look at the shared content, and a
    /// screenshot when a new slide has settled (SC6).
    pub(super) fn tick_screenshots(&self, now: DateTime<Utc>) {
        let (due, fresh) = {
            let mut s = self.lock();
            let on = s.prefs.screenshots == ScreenshotMode::Automatic
                && s.activity == Activity::Transcribing
                && s.session.is_some()
                && !s.is_paused();
            let due = on && !s.shots.busy && s.shots.last_sample.is_none_or(|t| now - t >= Duration::seconds(SAMPLE_EVERY));
            if due {
                s.shots.last_sample = Some(now);
                s.shots.busy = true;
            }
            (due, s.shots.target_chosen.is_none_or(|t| now - t >= Duration::seconds(RETARGET_EVERY)))
        };
        if !due {
            return;
        }
        let note = self.whole_screen_note();
        let saved = self.sample_slide(now, fresh);
        let wanted = {
            let mut s = self.lock();
            s.shots.busy = false;
            std::mem::take(&mut s.shots.wanted_by_hand)
        };
        if saved || self.whole_screen_note() != note {
            self.changed(); // a new screenshot, or the whole-screen note comes or goes
        }
        if wanted {
            let _ = self.screenshot_by_hand(); // asked for while this look was under way
        }
    }

    /// One look; true when a screenshot was saved.
    fn sample_slide(&self, now: DateTime<Utc>, fresh: bool) -> bool {
        if !self.screen_recording_allowed() {
            return false;
        }
        let Some(meeting) = self.live_meeting() else { return false };
        let Ok(target) = self.shot_target(fresh) else { return false };
        let Ok(frame) = self.platform.screen.capture(&target.source, &target.exclude, SAMPLE_SIDE) else {
            self.lock().shots.target = None;
            return false;
        };
        let _ = meeting;
        let at = self.meeting_seconds(now);
        let keep = self.lock().shots.watcher.sample(at, Thumb::of(&frame));
        keep && self.take_screenshot(ScreenshotKind::Automatic).is_ok()
    }

    /// A new meeting: nothing seen or kept yet.
    pub(super) fn reset_screenshots(&self) {
        let mut s = self.lock();
        let pending = s.shots.pending.take();
        let (shortcut, error) = (s.shots.shortcut.take(), s.shots.shortcut_error.take());
        s.shots = ShotState { pending, shortcut, shortcut_error: error, ..Default::default() };
    }

    /// Registers the screenshot keys while transcribing with screenshots on, releases them
    /// otherwise (SC4). Called with every change; asks the host only when that changes.
    pub(super) fn sync_shortcut(&self) {
        let _one_at_a_time = self.shortcut_sync.lock().unwrap(); // before the engine's lock
        let (want, have) = {
            let s = self.lock();
            let on = s.prefs.screenshots.is_on() && s.activity == Activity::Transcribing && !s.prefs.screenshot_shortcut.is_empty();
            (on.then(|| s.prefs.screenshot_shortcut.clone()), s.shots.shortcut.clone())
        };
        if want == have {
            return;
        }
        let result = self.host.set_shortcut(want.as_deref());
        let mut s = self.lock();
        match result {
            Ok(()) => {
                s.shots.shortcut = want;
                s.shots.shortcut_error = None;
            }
            Err(why) => {
                // Another app has the keys: not registered, and not asked again until they change.
                s.shots.shortcut = want;
                s.shots.shortcut_error = Some(why);
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // Deleting one

    /// Hides a screenshot at once and offers Undo; it goes to the Trash when the toast is gone.
    pub(super) fn delete_screenshot(&self, id: &str, file: &str) {
        let previous = {
            let mut s = self.lock();
            let previous = s.shots.pending.replace(PendingShot { id: id.into(), file: file.into(), at: self.now() });
            let meeting = s.pending_delete.take();
            (previous, meeting)
        };
        if let Some(p) = previous.0 {
            self.commit_screenshot_delete(&p); // one undo at a time
        }
        if let Some(d) = previous.1 {
            self.commit_delete(&d);
        }
        let trash = self.platform.trash.name();
        self.toast(format!("Screenshot moved to the {trash}"), true);
        self.changed();
    }

    pub(super) fn commit_screenshot_delete(&self, p: &PendingShot) {
        let paths = self.paths();
        // The meeting being transcribed, or the one whose text is being improved, is changed in
        // memory, where it is saved from.
        let busy = {
            let s = self.lock();
            s.session
                .as_ref()
                .map(|x| x.meeting.clone())
                .into_iter()
                .chain(s.improving.as_ref().map(|i| i.meeting.clone()))
                .find(|m| m.lock().unwrap().id == p.id)
        };
        match busy {
            Some(meeting) => {
                // To the trash first; when that fails the screenshot stays, file and all.
                let store = MeetingStore::new(&paths);
                let file = store.screenshots_dir(&p.id).map(|d| d.join(&p.file)).filter(|f| f.exists());
                if let Some(Err(why)) = file.map(|f| self.platform.trash.trash(&f)) {
                    let message = muesli_core::editor::EditError::NotTrashed(why).message();
                    self.toast(message, false);
                    return;
                }
                store.remove_screenshot(&mut meeting.lock().unwrap(), &p.file);
            }
            None => {
                // A meeting that is still being saved cannot be changed on disk yet: try again
                // shortly rather than lose the delete (the screenshot would come back).
                match self.editor(&paths).delete_screenshot(&p.id, &p.file) {
                    Err(muesli_core::editor::EditError::Busy(_)) => {
                        let mut s = self.lock();
                        if s.shots.pending.is_none() {
                            s.shots.pending = Some(PendingShot { at: self.now(), ..p.clone() });
                        }
                    }
                    Err(e @ muesli_core::editor::EditError::NotTrashed(_)) => self.toast(e.message(), false),
                    _ => {}
                }
            }
        }
    }

    /// Stop: a screenshot of this meeting still waiting for its Undo is deleted now, while the
    /// meeting is still the session's, so the saved and exported meeting never has it.
    pub(super) fn commit_pending_screenshot_of_session(&self) {
        let pending = {
            let mut s = self.lock();
            let id = s.session.as_ref().map(|x| x.meeting.lock().unwrap().id.clone());
            match (&s.shots.pending, id) {
                (Some(p), Some(id)) if p.id == id => {
                    if s.pending_delete.is_none() {
                        if let Some(t) = s.toast.as_mut() {
                            t.undo = false; // nothing left to undo
                        }
                    }
                    s.shots.pending.take()
                }
                _ => None,
            }
        };
        if let Some(p) = pending {
            self.commit_screenshot_delete(&p);
        }
    }

    // -----------------------------------------------------------------------------------------
    // Views

    /// The screenshots of a meeting for the reader, without one waiting to be deleted.
    pub(super) fn shot_views(&self, meeting: &Meeting, hidden: Option<&PendingShot>) -> Vec<ShotView> {
        meeting
            .screenshots
            .iter()
            .filter(|x| !hidden.is_some_and(|h| h.id == meeting.id && h.file == x.file))
            .map(|x| {
                let time = clock_text(x.at);
                ShotView {
                    file: x.file.clone(),
                    at: x.at,
                    position: meeting.transcript.iter().filter(|s| s.start <= x.at).count(),
                    label: match x.kind {
                        ScreenshotKind::Automatic => format!("Slide {time}"),
                        ScreenshotKind::Manual => format!("Screenshot {time}"),
                    },
                    time,
                    src: format!("shots/{}/{}", meeting.id, x.file),
                    width: x.width,
                    height: x.height,
                    can_delete: true,
                }
            })
            .collect()
    }

    /// The camera button of the live reader, while screenshots are on.
    pub(super) fn screenshot_button(&self) -> Option<ScreenshotButton> {
        let (mode, keys) = {
            let s = self.lock();
            (s.prefs.screenshots, s.prefs.screenshot_shortcut.clone())
        };
        if !mode.is_on() {
            return None;
        }
        let blocker = self.screenshot_blocker();
        let mac = self.platform.words.skin == "mac";
        Some(ScreenshotButton {
            enabled: blocker.is_none(),
            hint: blocker.unwrap_or_else(|| {
                if keys.is_empty() {
                    "Take a screenshot".into()
                } else {
                    format!("Take a screenshot ({})", shortcut_label(&keys, mac))
                }
            }),
        })
    }

    /// Settings > Screenshots and setup's Screenshots screen.
    /// The three choices, the keys and the permission. Setup shows the Screen Recording row with
    /// them; Settings has it under Permissions already, so there only a line points to it.
    pub(super) fn screenshots_view(&self, in_settings: bool) -> ScreenshotsView {
        let (mode, keys, error) = {
            let s = self.lock();
            (s.prefs.screenshots, s.prefs.screenshot_shortcut.clone(), s.shots.shortcut_error.clone())
        };
        let mac = self.platform.words.skin == "mac";
        let keys_text = if keys.is_empty() { "your shortcut".to_string() } else { shortcut_label(&keys, mac) };
        let choice = |m: ScreenshotMode, title: &str, detail: String| Choice {
            value: serde_json::to_value(m).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default(),
            title: title.into(),
            detail: Some(detail),
            selected: mode == m,
        };
        let permission = self.permission_rows().into_iter().find(|r| r.permission == Permission::ScreenRecording);
        let windows = permission.is_none();
        let note = if windows {
            Some("Windows needs no permission for this.".to_string())
        } else if mode.is_on() && !permission.as_ref().is_some_and(|p| p.granted) {
            Some(if in_settings {
                "Allow Screen Recording under Permissions below. Muesli takes no screenshot until you do.".to_string()
            } else {
                "Screenshots start once macOS allows Screen Recording (it may ask you to reopen Muesli). You can go on meanwhile; Settings shows it too.".to_string()
            })
        } else {
            None
        };
        let take_one =
            format!("While Muesli transcribes, take one with the camera button, the {} or {keys_text}.", self.platform.words.tray);
        let mut shortcuts: Vec<Choice> = SCREENSHOT_SHORTCUTS
            .iter()
            .map(|k| Choice { value: k.to_string(), title: shortcut_label(k, mac), detail: None, selected: keys == *k })
            .collect();
        shortcuts.push(Choice { value: String::new(), title: "None".into(), detail: None, selected: keys.is_empty() });
        ScreenshotsView {
            mode,
            choices: vec![
                choice(ScreenshotMode::Off, "Off", "No screenshots. You can switch them on later in Settings.".into()),
                choice(ScreenshotMode::Manual, "When I take one", take_one.clone()),
                choice(
                    ScreenshotMode::Automatic,
                    "Automatic slide detection",
                    "As well as the ones you take, Muesli keeps one screenshot of each new slide that is shared.".into(),
                ),
            ],
            switch: SwitchText {
                title: "Screenshots of shared screens".into(),
                detail: format!("{take_one} They are kept with the transcript."),
            },
            automatic: SwitchText {
                title: "Automatic slide detection".into(),
                detail:
                    "Muesli also keeps one screenshot of each new slide that is shared. Videos and anything that keeps moving are skipped."
                        .into(),
            },
            shortcut: keys,
            shortcuts,
            permission: permission.filter(|_| mode.is_on() && !in_settings),
            note: error.map(|why| format!("The shortcut could not be set: {why}")).or(note),
            privacy: "Screenshots stay on this computer, next to the transcript. Tell the people you meet that you keep them.".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(width: u32, height: u32) -> Frame {
        Frame { width, height, rgba: [200, 120, 40, 255].repeat((width * height) as usize) }
    }

    #[test]
    fn a_screenshot_is_stored_at_most_1920_wide_whatever_the_screen() {
        let (bytes, w, h) = jpeg(&frame(2560, 1440)).unwrap();
        assert_eq!((w, h), (1920, 1080));
        assert_eq!(image::load_from_memory(&bytes).unwrap().width(), 1920);
        let (_, w, h) = jpeg(&frame(1280, 720)).unwrap();
        assert_eq!((w, h), (1280, 720), "never enlarged");
    }

    #[test]
    fn shrinking_keeps_the_shape_and_never_enlarges() {
        let small = shrink(&frame(2560, 1440), MAX_SIDE);
        assert_eq!((small.width, small.height, small.rgba.len()), (1920, 1080, 1920 * 1080 * 4));
        assert_eq!(shrink(&frame(800, 600), MAX_SIDE), frame(800, 600));
    }

    #[test]
    fn a_slide_taken_by_hand_on_a_big_screen_is_not_kept_again_automatically() {
        // A 5K slide of thin lines: point samples of the full picture alias, a 320 px copy does not.
        let (w, h) = (5120u32, 2880u32);
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                // Text-like 1 px lines every 2 px on the left, plain areas on the right.
                let v = if x < w / 2 {
                    if x % 2 == 0 {
                        30
                    } else {
                        230
                    }
                } else if y < h / 2 {
                    240
                } else {
                    60
                };
                rgba.extend_from_slice(&[v, v, v, 255]);
            }
        }
        let big = Frame { width: w, height: h, rgba };
        let mut watcher = SlideWatcher::default();
        watcher.kept_by_hand(0.0, Thumb::of(&shrink(&big, SAMPLE_SIDE)));
        let sample = shrink(&big, SAMPLE_SIDE); // what the adapter hands back at SAMPLE_SIDE
        let kept = (1..20).any(|t| watcher.sample(t as f64, Thumb::of(&sample)));
        assert!(!kept, "the same slide was kept again");
        // The old way, the thumbnail of the full picture, does not match the samples.
        let mut old = SlideWatcher::default();
        old.kept_by_hand(0.0, Thumb::of(&big));
        assert!((1..20).any(|t| old.sample(t as f64, Thumb::of(&sample))), "the full picture's thumbnail aliases");
    }

    #[test]
    fn a_burst_of_screenshots_never_queues_more_than_two_full_pictures() {
        // A recognizer that holds every call, so nothing leaves the queue.
        struct Held(Mutex<Vec<u32>>, std::sync::Barrier);
        impl TextRecognizer for Held {
            fn checks_confidence(&self) -> bool {
                true
            }
            fn recognize(&self, frame: &Frame, _: &[String], _: &[String]) -> Result<String, String> {
                self.0.lock().unwrap().push(frame.width);
                self.1.wait();
                Ok(String::new())
            }
        }
        let held = Arc::new(Held(Mutex::new(Vec::new()), std::sync::Barrier::new(2)));
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::new(dir.path().join("s"), dir.path().join("t"));
        let meeting = Arc::new(Mutex::new(Meeting::new("Review", "manual")));
        let worker = TextWorker::start(held.clone(), meeting, paths, vec![], vec![]);
        for _ in 0..4 {
            worker.read("001.jpg", frame(2560, 1440));
        }
        for _ in 0..4 {
            held.1.wait();
        }
        worker.finish(std::time::Duration::from_secs(5));
        assert_eq!(*held.0.lock().unwrap(), [2560, 2560, 1920, 1920], "the first two in full, the rest at the stored size");
    }
}

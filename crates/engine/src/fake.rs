//! Fakes for what the engine needs besides the ports: a speech model that downloads when told
//! and "transcribes" with scripted sentences, and a host that records what it was asked to do.
//! Used by the tests and by `muesli-sim`.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use muesli_core::aec::HOP;
use muesli_core::{AudioChunk, EchoCanceller, EnergyDetector, SpeechDetector, StandInCanceller, TranscriptSegment};
use muesli_import::SpeechToText;

use crate::host::{Host, Window};
use crate::speech::{ModelStatus, SpeechModel, Transcriber};

type OnChange = Box<dyn Fn() + Send + Sync>;

/// A speech model whose download moves only when told to (`progress`, `finish`, `fail`), or at
/// once with `FakeSpeech::ready()`.
pub struct FakeSpeech {
    status: Mutex<ModelStatus>,
    on_change: Mutex<Option<OnChange>>,
    total: u64,
    downloads: AtomicUsize,
    /// When set, loading the model fails with this message.
    pub load_error: Mutex<Option<String>>,
    /// While set, transcribing a file waits (until the file is cancelled): a slow model.
    pub hold_files: Arc<AtomicBool>,
    /// How many chunks (of files, or of the improving pass) have been held (reached the slow model).
    pub held_chunks: Arc<AtomicUsize>,
    /// Blocks handed to the transcribers, so tests can see that silence never got that far.
    pub transcribed: Arc<AtomicUsize>,
    /// While set, live meetings get the stand-in echo canceller (`StandInCanceller`).
    pub echo: Arc<AtomicBool>,
    /// While set, the improving pass waits (until it is cancelled): a slow computer.
    pub hold_best: Arc<AtomicBool>,
    /// While set, the improving pass fails.
    pub fail_best: Arc<AtomicBool>,
    /// While set, live blocks wait to be transcribed (a computer that cannot keep up).
    pub hold_live: Arc<AtomicBool>,
    /// Every chunk's prompt, in order, with whether it was the improving pass.
    pub prompts: Arc<Mutex<Vec<(bool, String)>>>,
    /// The language each chunk of the improving pass was to be decoded in (`AudioChunk::language`).
    pub pass_languages: Arc<Mutex<Vec<Option<String>>>>,
    /// How often the engine asked to prepare the model.
    pub prepared: Arc<AtomicUsize>,
    /// What `speed_up` says.
    pub speed_up: Mutex<Option<crate::SpeedUp>>,
}

impl FakeSpeech {
    /// Not downloaded yet; `download` starts a download of `total` bytes.
    pub fn missing(total: u64) -> Self {
        Self {
            status: Mutex::new(ModelStatus::Missing),
            on_change: Mutex::new(None),
            total,
            downloads: AtomicUsize::new(0),
            load_error: Mutex::new(None),
            hold_files: Arc::new(AtomicBool::new(false)),
            held_chunks: Arc::new(AtomicUsize::new(0)),
            transcribed: Arc::new(AtomicUsize::new(0)),
            echo: Arc::new(AtomicBool::new(false)),
            hold_best: Arc::new(AtomicBool::new(false)),
            fail_best: Arc::new(AtomicBool::new(false)),
            hold_live: Arc::new(AtomicBool::new(false)),
            prompts: Arc::new(Mutex::new(Vec::new())),
            pass_languages: Arc::new(Mutex::new(Vec::new())),
            prepared: Arc::new(AtomicUsize::new(0)),
            speed_up: Mutex::new(None),
        }
    }

    /// Already downloaded.
    pub fn ready() -> Self {
        let s = Self::missing(1);
        *s.status.lock().unwrap() = ModelStatus::Ready;
        s
    }

    fn set(&self, status: ModelStatus) {
        *self.status.lock().unwrap() = status;
        if let Some(f) = self.on_change.lock().unwrap().as_ref() {
            f();
        }
    }

    /// The running download reached `received` bytes.
    pub fn progress(&self, received: u64) {
        if matches!(self.status(), ModelStatus::Downloading { .. }) {
            self.set(ModelStatus::Downloading { received: received.min(self.total), total: self.total });
        }
    }

    pub fn finish(&self) {
        self.set(ModelStatus::Ready);
    }

    pub fn fail(&self, message: &str, url: &str) {
        self.set(ModelStatus::Failed { message: message.into(), url: Some(url.into()) });
    }

    /// How often a download was started.
    pub fn downloads(&self) -> usize {
        self.downloads.load(Ordering::SeqCst)
    }
}

impl SpeechModel for FakeSpeech {
    fn status(&self) -> ModelStatus {
        self.status.lock().unwrap().clone()
    }

    fn download(&self, on_change: Box<dyn Fn() + Send + Sync>) {
        *self.on_change.lock().unwrap() = Some(on_change);
        if matches!(self.status(), ModelStatus::Missing | ModelStatus::Failed { .. }) {
            self.downloads.fetch_add(1, Ordering::SeqCst);
            self.set(ModelStatus::Downloading { received: 0, total: self.total });
        }
    }

    fn transcriber(&self, _languages: Vec<String>) -> Result<Transcriber, String> {
        if let Some(why) = self.load_error.lock().unwrap().clone() {
            return Err(why);
        }
        Ok(Box::new(ScriptedTranscriber {
            hold: self.hold_files.clone(),
            held: self.held_chunks.clone(),
            calls: self.transcribed.clone(),
            hold_best: self.hold_best.clone(),
            fail_best: self.fail_best.clone(),
            hold_live: self.hold_live.clone(),
            prompts: self.prompts.clone(),
            pass_languages: self.pass_languages.clone(),
            ..Default::default()
        }))
    }

    fn speech_detector(&self) -> Box<dyn SpeechDetector> {
        Box::new(EnergyDetector::default())
    }

    fn prepare(&self) {
        self.prepared.fetch_add(1, Ordering::SeqCst);
    }

    fn speed_up(&self) -> Option<crate::SpeedUp> {
        self.speed_up.lock().unwrap().clone()
    }

    fn echo_removal(&self) -> bool {
        self.echo.load(Ordering::SeqCst)
    }

    fn echo_canceller(&self) -> Option<Box<dyn EchoCanceller>> {
        self.echo.load(Ordering::SeqCst).then(|| Box::new(StandInCanceller::new(HOP)) as Box<dyn EchoCanceller>)
    }
}

const YOU: [&str; 6] = [
    "Morning all, shall we start with the roadmap?",
    "I think we can ship the importer this week.",
    "Let's keep the scope small and see how people use it.",
    "I'll write the release notes tonight.",
    "Any objections to moving the review to Thursday?",
    "Great, thanks everyone.",
];
const OTHERS: [&str; 6] = [
    "Sounds good. The design review went well yesterday.",
    "We still need someone to test it on Windows.",
    "I can take that, I have a PC at home.",
    "Do we have numbers on the download size?",
    "About five hundred megabytes for the model, once.",
    "Thursday works for me.",
];

/// "Transcribes" a block that has sound into one sentence per speaker, in turn. Silence gives
/// nothing, as with the real voice activity model.
#[derive(Default)]
pub struct ScriptedTranscriber {
    you: AtomicUsize,
    others: AtomicUsize,
    /// While set, `transcribe_until` waits for the cancel (as a slow model would).
    hold: Arc<AtomicBool>,
    held: Arc<AtomicUsize>,
    /// Blocks it was given.
    pub calls: Arc<AtomicUsize>,
    hold_best: Arc<AtomicBool>,
    fail_best: Arc<AtomicBool>,
    hold_live: Arc<AtomicBool>,
    prompts: Arc<Mutex<Vec<(bool, String)>>>,
    pass_languages: Arc<Mutex<Vec<Option<String>>>>,
    best: AtomicUsize,
}

/// What the improving pass "hears": better sentences, so tests can tell them apart.
pub const IMPROVED: [&str; 3] =
    ["Improved: the release moves to Thursday.", "Improved: LocalVQE removed the echo.", "Improved: thanks, everyone."];

impl SpeechToText for ScriptedTranscriber {
    fn transcribe_until(&self, chunk: &AudioChunk, cancel: &AtomicBool) -> Result<Vec<TranscriptSegment>, String> {
        // Files wait while `hold_files` is set, the improving pass while `hold_best` is.
        let hold = if chunk.best { &self.hold_best } else { &self.hold };
        if hold.load(Ordering::SeqCst) {
            self.held.fetch_add(1, Ordering::SeqCst);
        }
        while hold.load(Ordering::SeqCst) {
            if cancel.load(Ordering::SeqCst) {
                std::thread::sleep(std::time::Duration::from_millis(150)); // stopping takes a moment
                return Err("stopped".into());
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        self.transcribe(chunk)
    }

    /// Every live block is "heard" in English.
    fn language(&self, _speaker: &str) -> Option<String> {
        Some("en".into())
    }

    fn transcribe(&self, chunk: &AudioChunk) -> Result<Vec<TranscriptSegment>, String> {
        while !chunk.best && self.hold_live.load(Ordering::SeqCst) {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.prompts.lock().unwrap().push((chunk.best, chunk.prompt.clone()));
        if chunk.best {
            self.pass_languages.lock().unwrap().push(chunk.language.clone());
        }
        if chunk.best && self.fail_best.load(Ordering::SeqCst) {
            return Err("the speech model failed".into());
        }
        let loud = chunk.samples.iter().any(|s| s.abs() > 0.01);
        if !loud || chunk.samples.is_empty() {
            return Ok(Vec::new());
        }
        let seconds = chunk.samples.len() as f64 / 16_000.0;
        let text = match chunk.speaker.as_str() {
            _ if chunk.best => IMPROVED[self.best.fetch_add(1, Ordering::SeqCst) % IMPROVED.len()],
            "You" => YOU[self.you.fetch_add(1, Ordering::SeqCst) % YOU.len()],
            _ => OTHERS[self.others.fetch_add(1, Ordering::SeqCst) % OTHERS.len()],
        };
        Ok(vec![TranscriptSegment {
            start: chunk.offset_seconds,
            end: chunk.offset_seconds + seconds.min(8.0),
            speaker: chunk.speaker.clone(),
            text: text.to_string(),
        }])
    }
}

/// One thing the engine asked the host to do.
#[derive(Debug, Clone, PartialEq)]
pub enum HostCall {
    Show(Window),
    Close(Window),
    PickAudioFiles,
    PickTranscriptsFolder,
    Reveal(PathBuf),
    Open(PathBuf),
    OpenUrl(String),
    Quit,
    /// The screenshot keys were registered (`Some`) or released (`None`).
    SetShortcut(Option<String>),
}

/// Records what it is asked; `changes` counts `changed()` calls.
#[derive(Default)]
pub struct RecordingHost {
    calls: Mutex<Vec<HostCall>>,
    changes: AtomicUsize,
    /// What `helper_path` answers.
    pub helper: Mutex<Option<PathBuf>>,
    pub extension: Mutex<Option<PathBuf>>,
    /// What `cli_path` answers.
    pub cli: Mutex<Option<PathBuf>>,
    pub claude: Mutex<bool>,
    /// When set, nothing on the computer opens the files `open` is given.
    pub open_fails: Mutex<bool>,
    /// When set, registering screenshot keys fails with this (another app has them).
    pub shortcut_taken: Mutex<Option<String>>,
}

impl RecordingHost {
    /// The screenshot keys registered now, judging by the last `set_shortcut`.
    pub fn shortcut(&self) -> Option<String> {
        self.calls.lock().unwrap().iter().rev().find_map(|c| match c {
            HostCall::SetShortcut(keys) => Some(keys.clone()),
            _ => None,
        })?
    }

    pub fn calls(&self) -> Vec<HostCall> {
        self.calls.lock().unwrap().clone()
    }

    pub fn take_calls(&self) -> Vec<HostCall> {
        std::mem::take(&mut *self.calls.lock().unwrap())
    }

    pub fn changes(&self) -> usize {
        self.changes.load(Ordering::SeqCst)
    }

    /// Whether a window is open, judging by the last show/close.
    pub fn is_open(&self, window: Window) -> bool {
        self.calls
            .lock()
            .unwrap()
            .iter()
            .rev()
            .find_map(|c| match c {
                HostCall::Show(w) if *w == window => Some(true),
                HostCall::Close(w) if *w == window => Some(false),
                _ => None,
            })
            .unwrap_or(false)
    }

    fn record(&self, call: HostCall) {
        self.calls.lock().unwrap().push(call);
    }
}

impl Host for RecordingHost {
    fn show(&self, window: Window) {
        self.record(HostCall::Show(window));
    }

    fn close(&self, window: Window) {
        self.record(HostCall::Close(window));
    }

    fn changed(&self) {
        self.changes.fetch_add(1, Ordering::SeqCst);
    }

    fn pick_audio_files(&self) {
        self.record(HostCall::PickAudioFiles);
    }

    fn pick_transcripts_folder(&self) {
        self.record(HostCall::PickTranscriptsFolder);
    }

    fn reveal(&self, path: &Path) {
        self.record(HostCall::Reveal(path.to_path_buf()));
    }

    fn open(&self, path: &Path) -> bool {
        self.record(HostCall::Open(path.to_path_buf()));
        !*self.open_fails.lock().unwrap()
    }

    fn open_url(&self, url: &str) {
        self.record(HostCall::OpenUrl(url.to_string()));
    }

    fn quit(&self) {
        self.record(HostCall::Quit);
    }

    fn helper_path(&self) -> Option<PathBuf> {
        self.helper.lock().unwrap().clone()
    }

    fn cli_path(&self) -> Option<PathBuf> {
        self.cli.lock().unwrap().clone()
    }

    fn extension_path(&self) -> Option<PathBuf> {
        self.extension.lock().unwrap().clone()
    }

    fn claude_installed(&self) -> bool {
        *self.claude.lock().unwrap()
    }

    fn set_shortcut(&self, keys: Option<&str>) -> Result<(), String> {
        if let (Some(_), Some(why)) = (keys, self.shortcut_taken.lock().unwrap().clone()) {
            return Err(why);
        }
        self.record(HostCall::SetShortcut(keys.map(str::to_string)));
        Ok(())
    }
}

/// The host is shared with the engine as an `Arc`.
pub fn recording_host() -> Arc<RecordingHost> {
    Arc::new(RecordingHost::default())
}

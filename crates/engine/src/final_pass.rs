//! The improving pass.
//!
//! Live blocks are short and each is transcribed alone, greedily, so the text comes fast. The
//! same speech is transcribed again: grouped into chunks of up to 30 s per speaker, decoded with
//! beam search, with the vocabulary and the text just before as the prompt. Each chunk is
//! improved as soon as nothing more can join it, while the meeting goes on (when no live block
//! waits), and its text replaces that chunk's live text. Stop leaves only the last chunks.
//!
//! Each chunk is decoded in the language the live pass heard in all its blocks; only when they
//! disagree (or none had text) is the language judged again on the chunk.
//!
//! Speech waits in memory only until its chunk is improved (the microphone already without the
//! call's echo), as 16-bit samples. Audio is never written to disk.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

use muesli_core::segmenter::SAMPLE_RATE;
use muesli_core::vocabulary::PROMPT_TOKENS;
use muesli_core::{AudioChunk, TranscriptSegment};
use muesli_import::SpeechToText;

/// The longest chunk of the pass: what Whisper sees at once.
pub const CHUNK_SECONDS: f64 = 30.0;
/// Blocks closer together than this are joined (with the silence between them).
pub const JOIN_GAP_SECONDS: f64 = 2.0;
/// How much of a speaker's previous text goes into the next chunk's prompt.
pub const CONTEXT_CHARS: usize = 200;
/// The previous text's share of the prompt's budget, at most: the rest stays for the meeting's
/// vocabulary and names (`vocabulary::PROMPT_TOKENS`).
pub const CONTEXT_TOKENS: usize = 50;
/// A speaker's previous text is carried only when their previous chunk ended at most this long
/// before: older text is no context, only a chance to repeat a mistake.
pub const CONTEXT_GAP_SECONDS: f64 = 10.0;
/// What Whisper invents for silence and noise; text with one of these is never carried.
const FILLERS: [&str; 8] = [
    "thank you",
    "thanks for watching",
    "subtitles",
    "subscribe",
    "bedankt voor het kijken",
    "ondertiteling",
    "ondertiteld door",
    "amara.org",
];

/// Whether a speaker's previous text is safe to carry into the next chunk's prompt (review Q6):
/// not an invented filler, not the prompt read back (three or more of its terms), not a loop
/// (a run of three words three times).
fn safe_context(text: &str, prompt: &str) -> bool {
    let lower = text.to_lowercase();
    if lower.trim().is_empty() || FILLERS.iter().any(|f| lower.contains(f)) {
        return false;
    }
    let terms = prompt.trim_end_matches('.').split(", ").filter(|t| !t.is_empty());
    if terms.filter(|t| lower.contains(&t.to_lowercase())).count() >= 3 {
        return false;
    }
    let words: Vec<String> = lower.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_string()).collect();
    let mut runs = std::collections::HashMap::<&[String], usize>::new();
    for run in words.windows(3) {
        let n = runs.entry(run).or_default();
        *n += 1;
        if *n >= 3 {
            return false;
        }
    }
    true
}

/// A live block, kept for the pass.
#[derive(Debug, Clone, PartialEq)]
pub struct Kept {
    pub speaker: String,
    pub offset_seconds: f64,
    pub samples: Vec<i16>,
    /// The language the live pass transcribed it in; `None` when it gave no text (or was not
    /// transcribed live).
    pub language: Option<String>,
}

impl Kept {
    pub fn of(chunk: &AudioChunk) -> Self {
        let samples = chunk.samples.iter().map(|s| (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16).collect();
        Self { speaker: chunk.speaker.clone(), offset_seconds: chunk.offset_seconds, samples, language: None }
    }

    fn seconds(&self) -> f64 {
        self.samples.len() as f64 / SAMPLE_RATE as f64
    }
}

/// What the live pass heard in a chunk's blocks.
#[derive(Debug, Clone, PartialEq)]
enum Heard {
    Nothing,
    One(String),
    Mixed,
}

/// A chunk of the pass: one speaker's blocks, joined with the pauses between them.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub speaker: String,
    pub offset_seconds: f64,
    samples: Vec<i16>,
    heard: Heard,
}

impl Group {
    fn new(block: Kept) -> Self {
        let heard = block.language.map_or(Heard::Nothing, Heard::One);
        Self { speaker: block.speaker, offset_seconds: block.offset_seconds, samples: block.samples, heard }
    }

    pub fn end(&self) -> f64 {
        self.offset_seconds + self.samples.len() as f64 / SAMPLE_RATE as f64
    }

    /// Whether `block` joins it: the gap is short and the chunk stays within [`CHUNK_SECONDS`].
    fn takes(&self, block: &Kept) -> bool {
        block.offset_seconds - self.end() < JOIN_GAP_SECONDS
            && block.offset_seconds + block.seconds() - self.offset_seconds <= CHUNK_SECONDS
    }

    fn join(&mut self, block: Kept) {
        let at = ((block.offset_seconds - self.offset_seconds) * SAMPLE_RATE as f64).round().max(0.0) as usize;
        if self.samples.len() < at {
            self.samples.resize(at, 0); // the pause between the two blocks
        }
        self.samples.extend(block.samples);
        self.heard = match (std::mem::replace(&mut self.heard, Heard::Nothing), block.language) {
            (heard, None) => heard,
            (Heard::Nothing, Some(l)) => Heard::One(l),
            (Heard::One(a), Some(b)) if a == b => Heard::One(a),
            _ => Heard::Mixed,
        };
    }

    /// The chunk Whisper gets: decoded as well as possible, in the language the live pass heard
    /// in all of it, if it heard one.
    pub fn chunk(&self) -> AudioChunk {
        AudioChunk {
            speaker: self.speaker.clone(),
            offset_seconds: self.offset_seconds,
            samples: self.samples.iter().map(|s| *s as f32 / i16::MAX as f32).collect(),
            best: true,
            language: match &self.heard {
                Heard::One(l) => Some(l.clone()),
                _ => None,
            },
            ..Default::default()
        }
    }
}

/// Groups live blocks into the pass's chunks as they come: per speaker, in time order, joined
/// while the gap is short and the chunk stays within [`CHUNK_SECONDS`].
#[derive(Debug, Default)]
pub struct Chunker {
    /// Each speaker's chunk that can still grow, in order of first appearance.
    open: Vec<Group>,
}

impl Chunker {
    /// Adds a block (blocks of one speaker come in time order). Gives the speaker's previous
    /// chunk when the block cannot join it: nothing more can, so it is ready to improve.
    pub fn push(&mut self, block: Kept) -> Option<Group> {
        match self.open.iter_mut().find(|g| g.speaker == block.speaker) {
            Some(group) if group.takes(&block) => {
                group.join(block);
                None
            }
            Some(group) => Some(std::mem::replace(group, Group::new(block))),
            None => {
                self.open.push(Group::new(block));
                None
            }
        }
    }

    /// The chunks that were still open (the meeting stopped).
    pub fn finish(&mut self) -> Vec<Group> {
        std::mem::take(&mut self.open)
    }
}

/// The end of `text`, at most [`CONTEXT_CHARS`] and [`CONTEXT_TOKENS`] (as `tokens` counts them),
/// starting at a word.
fn tail(text: &str, tokens: &dyn Fn(&str) -> usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut end = if chars.len() <= CONTEXT_CHARS {
        text.trim().to_string()
    } else {
        let end: String = chars[chars.len() - CONTEXT_CHARS..].iter().collect();
        end.split_once(' ').map_or(end.clone(), |(_, rest)| rest.to_string()).trim().to_string()
    };
    while !end.is_empty() && tokens(&end) > CONTEXT_TOKENS {
        end = end.split_once(' ').map_or(String::new(), |(_, rest)| rest.to_string());
    }
    end
}

/// A chunk's new text, which replaces the live text of `speaker` from `from` to `to`.
#[derive(Debug, Clone, PartialEq)]
pub struct Improved {
    pub speaker: String,
    pub from: f64,
    pub to: f64,
    pub segments: Vec<TranscriptSegment>,
}

/// Why a chunk was not improved.
#[derive(Debug, Clone, PartialEq)]
pub enum NotImproved {
    /// Start or Quit: the rest keeps its live text.
    Cancelled,
    /// Whisper failed on it: it keeps its live text.
    Failed(String),
}

/// The pass over one meeting: it remembers each speaker's last improved text, for the next
/// chunk's prompt.
pub struct Pass {
    previous: HashMap<String, (String, f64)>, // speaker: text, where its chunk ended
}

impl Pass {
    /// A new pass over a meeting: its first chunks are judged on their own (the live pass's
    /// remembered languages say nothing about them).
    pub fn new(stt: &dyn SpeechToText) -> Self {
        stt.start_pass();
        Self { previous: HashMap::new() }
    }

    /// Transcribes `group` (from [`Chunker`]). `prompt` gives the meeting's prompt up to the time
    /// the chunk ends (vocabulary, the words of the slides shown by then, title, attendees)
    /// within a number of tokens: a chunk joins up to 30 s of blocks, so a slide shown during it
    /// counts. The chunk adds the end of its speaker's previous text, at most [`CONTEXT_TOKENS`],
    /// and the meeting's prompt gets what is left of [`PROMPT_TOKENS`], so whisper.cpp cuts nothing.
    pub fn improve(
        &mut self,
        stt: &dyn SpeechToText,
        group: &Group,
        prompt: &dyn Fn(f64, usize) -> String,
        cancel: &AtomicBool,
    ) -> Result<Improved, NotImproved> {
        if cancel.load(Ordering::SeqCst) {
            return Err(NotImproved::Cancelled);
        }
        let mut chunk = group.chunk();
        let tokens = |t: &str| stt.count_tokens(t);
        let end = group.end();
        let meeting_only = prompt(end, PROMPT_TOKENS);
        let context = self
            .previous
            .get(&chunk.speaker)
            .filter(|(text, ended)| chunk.offset_seconds - ended <= CONTEXT_GAP_SECONDS && safe_context(text, &meeting_only))
            .map(|(text, _)| tail(text, &tokens))
            .unwrap_or_default();
        let room = PROMPT_TOKENS.saturating_sub(if context.is_empty() { 0 } else { tokens(&format!(" {context}")) });
        chunk.prompt = [if context.is_empty() { meeting_only } else { prompt(end, room) }, context]
            .into_iter()
            .filter(|p| !p.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        let result = stt.transcribe_until(&chunk, cancel);
        if cancel.load(Ordering::SeqCst) {
            return Err(NotImproved::Cancelled);
        }
        let segments = result.map_err(NotImproved::Failed)?;
        let text = segments.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join(" ");
        self.previous.insert(chunk.speaker.clone(), (text, end));
        Ok(Improved { speaker: chunk.speaker, from: group.offset_seconds, to: end, segments })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept(speaker: &str, at: f64, seconds: f64) -> Kept {
        Kept { speaker: speaker.into(), offset_seconds: at, samples: vec![1000; (seconds * SAMPLE_RATE as f64) as usize], language: None }
    }

    /// All the chunks of `kept` at once, in the order they would be ready.
    fn regroup(kept: &[Kept]) -> Vec<Group> {
        let mut chunker = Chunker::default();
        let mut groups: Vec<Group> = kept.iter().filter_map(|k| chunker.push(k.clone())).collect();
        groups.extend(chunker.finish());
        groups
    }

    fn heard(speaker: &str, at: f64, language: &str) -> Kept {
        Kept { language: Some(language.into()), ..kept(speaker, at, 3.0) }
    }

    fn shape(chunks: &[Group]) -> Vec<(String, f64, f64)> {
        chunks.iter().map(|c| (c.speaker.clone(), c.offset_seconds, c.samples.len() as f64 / SAMPLE_RATE as f64)).collect()
    }

    /// The pass over `groups`, in order: their text, or why it stopped.
    fn run(
        stt: &dyn SpeechToText,
        groups: Vec<Group>,
        prompt: &dyn Fn(f64, usize) -> String,
        cancel: &AtomicBool,
    ) -> Result<Vec<TranscriptSegment>, NotImproved> {
        let mut pass = Pass::new(stt);
        let mut out = Vec::new();
        for group in &groups {
            out.extend(pass.improve(stt, group, prompt, cancel)?.segments);
        }
        Ok(out)
    }

    #[test]
    fn blocks_close_together_are_joined_up_to_thirty_seconds_per_speaker() {
        let blocks =
            [kept("You", 0.0, 8.0), kept("Others", 2.0, 5.0), kept("You", 9.0, 10.0), kept("You", 20.0, 9.0), kept("You", 30.0, 5.0)];
        let chunks = regroup(&blocks);
        assert_eq!(
            shape(&chunks),
            [
                ("You".to_string(), 0.0, 29.0), // 0-8, a 1 s pause, 9-19, a 1 s pause, 20-29
                ("You".to_string(), 30.0, 5.0), // would pass 30 s
                ("Others".to_string(), 2.0, 5.0),
            ]
        );
        assert!(chunks.iter().all(|c| c.chunk().best));
        assert_eq!(chunks[0].samples[8 * SAMPLE_RATE + 100], 0, "the pause is silence");
    }

    #[test]
    fn a_chunk_is_handed_over_as_soon_as_nothing_more_can_join_it() {
        let mut chunker = Chunker::default();
        assert_eq!(chunker.push(kept("You", 0.0, 8.0)), None);
        assert_eq!(chunker.push(kept("Others", 2.0, 5.0)), None);
        assert_eq!(chunker.push(kept("You", 9.0, 10.0)), None, "joins: a 1 s pause");
        let ready = chunker.push(kept("You", 25.0, 3.0)).expect("a 6 s pause: the first chunk is complete");
        assert_eq!(shape(&[ready]), [("You".to_string(), 0.0, 19.0)]);
        let ready = chunker.push(kept("Others", 40.0, 3.0)).expect("the other speaker's too");
        assert_eq!(shape(&[ready]), [("Others".to_string(), 2.0, 5.0)]);
        assert_eq!(shape(&chunker.finish()), [("You".to_string(), 25.0, 3.0), ("Others".to_string(), 40.0, 3.0)]);
        assert!(chunker.finish().is_empty());
    }

    #[test]
    fn a_chunk_is_decoded_in_the_language_the_live_pass_heard_in_all_of_it() {
        let one = regroup(&[heard("You", 0.0, "nl"), kept("You", 3.5, 3.0), heard("You", 7.0, "nl")]);
        assert_eq!(one[0].chunk().language.as_deref(), Some("nl"), "a block without text says nothing");
        let mixed = regroup(&[heard("You", 0.0, "nl"), heard("You", 3.5, "en")]);
        assert_eq!(mixed[0].chunk().language, None, "judged again");
        let none = regroup(&[kept("You", 0.0, 3.0)]);
        assert_eq!(none[0].chunk().language, None);
    }

    #[test]
    fn a_long_pause_starts_a_new_chunk() {
        let chunks = regroup(&[kept("You", 0.0, 3.0), kept("You", 10.0, 3.0)]);
        assert_eq!(shape(&chunks), [("You".to_string(), 0.0, 3.0), ("You".to_string(), 10.0, 3.0)]);
    }

    #[test]
    fn the_context_is_the_end_of_the_text_from_a_word_on() {
        let est = muesli_core::vocabulary::estimate_tokens;
        let long = "word ".repeat(100);
        let t = tail(&long, &est);
        assert!(t.len() <= CONTEXT_CHARS && t.starts_with("word"));
        assert_eq!(tail(" Short. ", &est), "Short.");
    }

    #[test]
    fn the_context_takes_at_most_its_share_of_the_prompt() {
        let long = "Antidisestablishmentarianism ".repeat(10);
        let t = tail(&long, &muesli_core::vocabulary::estimate_tokens);
        assert!(muesli_core::vocabulary::estimate_tokens(&t) <= CONTEXT_TOKENS, "{t}");
        assert!(t.starts_with("Anti"), "from a word on: {t}");
    }

    #[test]
    fn the_meeting_prompt_gets_what_the_context_leaves() {
        let rooms = std::sync::Mutex::new(Vec::new());
        let chunks = regroup(&[kept("You", 0.0, 3.0), kept("You", 10.0, 3.0)]);
        run(
            &Echo,
            chunks,
            &|_, room| {
                rooms.lock().unwrap().push(room);
                "Muesli.".into()
            },
            &AtomicBool::new(false),
        )
        .unwrap();
        let rooms = rooms.into_inner().unwrap();
        assert_eq!(rooms[0], PROMPT_TOKENS, "nothing before the first chunk");
        let last = *rooms.last().unwrap();
        assert!((PROMPT_TOKENS - CONTEXT_TOKENS - 1..PROMPT_TOKENS).contains(&last), "{rooms:?}");
    }

    #[test]
    fn invented_text_and_echoed_prompts_are_never_carried() {
        assert!(safe_context("So the roadmap for next quarter is ready.", "LocalVQE, Muesli."));
        assert!(!safe_context("Thank you.", ""), "a filler Whisper invents");
        assert!(!safe_context("Thanks for watching!", ""));
        assert!(!safe_context("Bedankt voor het kijken", ""));
        assert!(!safe_context("LocalVQE, Muesli, Anna Peeters.", "Anna Peeters, LocalVQE, Muesli."), "the prompt read back");
        assert!(!safe_context("I think I think I think I think so", ""), "a loop");
    }

    #[test]
    fn the_pass_starts_without_the_live_passs_languages() {
        struct Counting(std::sync::atomic::AtomicUsize);
        impl SpeechToText for Counting {
            fn transcribe(&self, _: &AudioChunk) -> Result<Vec<TranscriptSegment>, String> {
                Ok(Vec::new())
            }
            fn start_pass(&self) {
                self.0.fetch_add(1, Ordering::SeqCst);
            }
        }
        let stt = Counting(Default::default());
        run(&stt, regroup(&[kept("You", 0.0, 3.0), kept("You", 10.0, 3.0)]), &|_, _| String::new(), &AtomicBool::new(false)).unwrap();
        assert_eq!(stt.0.load(Ordering::SeqCst), 1, "once, when the pass starts");
    }

    #[test]
    fn text_from_long_before_is_not_carried() {
        let chunks = regroup(&[kept("You", 0.0, 3.0), kept("You", 40.0, 3.0)]);
        let out = run(&Echo, chunks, &|_, _| "Muesli.".into(), &AtomicBool::new(false)).unwrap();
        assert_eq!(out.iter().map(|s| s.text.as_str()).collect::<Vec<_>>(), ["[Muesli.]", "[Muesli.]"], "37 s apart: no context");
    }

    struct Echo;
    impl SpeechToText for Echo {
        fn transcribe(&self, chunk: &AudioChunk) -> Result<Vec<TranscriptSegment>, String> {
            Ok(vec![TranscriptSegment {
                start: chunk.offset_seconds,
                end: chunk.offset_seconds + 1.0,
                speaker: chunk.speaker.clone(),
                text: format!("[{}]", chunk.prompt),
            }])
        }
    }

    #[test]
    fn each_chunk_gets_the_meeting_prompt_and_its_speakers_text_before() {
        let chunks = regroup(&[kept("You", 0.0, 3.0), kept("You", 10.0, 3.0), kept("Others", 1.0, 3.0)]);
        let out = run(&Echo, chunks, &|_, _| "Muesli.".into(), &AtomicBool::new(false)).unwrap();
        let prompts: Vec<&str> = out.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(prompts, ["[Muesli.]", "[Muesli. [Muesli.]]", "[Muesli.]"]);
    }

    #[test]
    fn each_speaker_keeps_their_own_text_before_while_the_other_talks_in_between() {
        // Improved as they become ready during the meeting: the speakers take turns.
        let chunks = vec![
            regroup(&[kept("You", 0.0, 3.0)]).remove(0),
            regroup(&[kept("Others", 4.0, 3.0)]).remove(0),
            regroup(&[kept("You", 9.0, 3.0)]).remove(0),
        ];
        let out = run(&Echo, chunks, &|_, _| "Muesli.".into(), &AtomicBool::new(false)).unwrap();
        assert_eq!(out[2].text, "[Muesli. [Muesli.]]", "You's text before, not Others'");
    }

    #[test]
    fn a_cancel_gives_nothing_and_a_failure_says_why() {
        let chunks = regroup(&[kept("You", 0.0, 3.0)]);
        assert_eq!(run(&Echo, chunks.clone(), &|_, _| String::new(), &AtomicBool::new(true)), Err(NotImproved::Cancelled));
        struct Failing;
        impl SpeechToText for Failing {
            fn transcribe(&self, _: &AudioChunk) -> Result<Vec<TranscriptSegment>, String> {
                Err("broken".into())
            }
        }
        assert_eq!(run(&Failing, chunks, &|_, _| String::new(), &AtomicBool::new(false)), Err(NotImproved::Failed("broken".into())));
    }
}

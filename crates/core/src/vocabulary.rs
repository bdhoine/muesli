//! The vocabulary: names and terms Whisper should spell right ("LocalVQE", "Barry d'Hoine").
//!
//! It lives in its own file, `vocabulary.json` in the support folder, read whenever it is
//! needed, because two processes change it: the app (Settings) and `muesli-mcp` (AI assistants,
//! `update_vocabulary`). `config.json` is not reread by the app, so it cannot hold it.
//!
//! Whisper gets it as its initial prompt ([`whisper_prompt`]), which biases spelling without
//! forcing it.

use serde::{Deserialize, Serialize};

use crate::json;
use crate::paths::Paths;

pub const MAX_TERMS: usize = 200;
pub const MAX_TERM_LENGTH: usize = 60;
const SCHEMA_VERSION: u32 = 1;

/// Titles that say nothing about the meeting, so they are left out of the prompt.
const GENERIC_TITLES: [&str; 5] = ["meeting", "call", "teams call", "untitled", "audio"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Vocabulary {
    pub schema_version: u32,
    /// Oldest first; a new term goes to the end.
    pub terms: Vec<String>,
}

impl Default for Vocabulary {
    fn default() -> Self {
        Self { schema_version: SCHEMA_VERSION, terms: Vec::new() }
    }
}

/// One line, trimmed, inner whitespace collapsed.
fn clean(term: &str) -> String {
    term.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Vocabulary {
    /// The vocabulary on disk; empty when the file is missing or unreadable.
    pub fn load(paths: &Paths) -> Self {
        std::fs::read_to_string(paths.vocabulary()).ok().and_then(|text| json::from_str(&text)).unwrap_or_default()
    }

    pub fn save(&self, paths: &Paths) -> std::io::Result<()> {
        json::write_atomic(&paths.vocabulary(), &json::to_pretty_sorted(self))
    }

    /// Adds `terms` (each trimmed to one line; empty ones and ones already there, whatever their
    /// case, are skipped). Nothing changes when one is too long or the list would grow past
    /// [`MAX_TERMS`].
    pub fn add(&mut self, terms: &[String]) -> Result<(), String> {
        let mut new: Vec<String> = Vec::new();
        for term in terms.iter().map(|t| clean(t)).filter(|t| !t.is_empty()) {
            if term.chars().count() > MAX_TERM_LENGTH {
                return Err(format!("\"{term}\" is longer than {MAX_TERM_LENGTH} characters"));
            }
            let known = |t: &String| t.to_lowercase() == term.to_lowercase();
            if !self.terms.iter().any(known) && !new.iter().any(known) {
                new.push(term);
            }
        }
        if self.terms.len() + new.len() > MAX_TERMS {
            return Err(format!("The vocabulary holds at most {MAX_TERMS} terms; remove some first"));
        }
        self.terms.extend(new);
        Ok(())
    }

    /// Removes `terms`, whatever their case. Terms that are not there are ignored.
    pub fn remove(&mut self, terms: &[String]) {
        let gone: Vec<String> = terms.iter().map(|t| clean(t).to_lowercase()).collect();
        self.terms.retain(|t| !gone.contains(&t.to_lowercase()));
    }
}

/// At most this many words from the slides join a meeting's prompt (SC12).
pub const MAX_SLIDE_TERMS: usize = 30;
/// The slides whose words join the prompt: the latest ones shown before a block.
pub const SLIDES_IN_PROMPT: usize = 3;

/// Common words that start a line or a sentence on a slide, English and Dutch: capitalised,
/// but nothing Whisper needs help with.
const COMMON_WORDS: &[&str] = &[
    "the",
    "and",
    "for",
    "with",
    "from",
    "this",
    "that",
    "these",
    "those",
    "what",
    "when",
    "where",
    "who",
    "why",
    "how",
    "our",
    "your",
    "their",
    "his",
    "her",
    "its",
    "are",
    "was",
    "were",
    "will",
    "can",
    "not",
    "all",
    "any",
    "one",
    "two",
    "three",
    "four",
    "five",
    "new",
    "next",
    "last",
    "first",
    "more",
    "less",
    "about",
    "into",
    "over",
    "under",
    "after",
    "before",
    "each",
    "every",
    "some",
    "many",
    "most",
    "other",
    "also",
    "only",
    "just",
    "then",
    "than",
    "there",
    "here",
    "yes",
    "agenda",
    "summary",
    "overview",
    "introduction",
    "questions",
    "thank",
    "thanks",
    "you",
    "they",
    "goal",
    "goals",
    "steps",
    "step",
    "today",
    "tomorrow",
    "yesterday",
    "week",
    "month",
    "year",
    "page",
    "slide",
    "chapter",
    "part",
    "but",
    "het",
    "een",
    "van",
    "voor",
    "met",
    "naar",
    "uit",
    "bij",
    "door",
    "onder",
    "tussen",
    "wat",
    "wie",
    "waar",
    "wanneer",
    "waarom",
    "hoe",
    "welke",
    "deze",
    "dit",
    "dat",
    "die",
    "onze",
    "ons",
    "jullie",
    "zijn",
    "haar",
    "hun",
    "wij",
    "zij",
    "jij",
    "niet",
    "geen",
    "ook",
    "nog",
    "alle",
    "elke",
    "meer",
    "minder",
    "eerste",
    "volgende",
    "laatste",
    "nieuwe",
    "nieuw",
    "doel",
    "doelen",
    "vragen",
    "samenvatting",
    "inleiding",
    "stappen",
    "maand",
    "jaar",
    "vandaag",
    "morgen",
    "gisteren",
    "dank",
    "bedankt",
];

/// Words of screen furniture rather than content: menu bars, Teams' meeting controls, browser
/// chrome. A whole display is captured when the user shares it, menu bar and all.
const UI_WORDS: &[&str] = &[
    "file",
    "edit",
    "view",
    "window",
    "help",
    "history",
    "bookmarks",
    "tabs",
    "profiles",
    "format",
    "insert",
    "tools",
    "leave",
    "share",
    "react",
    "camera",
    "mic",
    "chat",
    "people",
    "raise",
    "rooms",
    "apps",
    "join",
    "mute",
    "unmute",
    "present",
    "presenting",
    "stop",
    "settings",
    "search",
    "home",
    "back",
    "forward",
    "reload",
    "more",
    "options",
    "slide",
    "slides",
    "untitled",
];

/// One slide's text for [`slide_terms`].
#[derive(Debug, Clone, Copy)]
pub struct SlideText<'a> {
    pub text: &'a str,
    /// Read without a confidence per line (Windows): its words count only when another slide has
    /// them too.
    pub unchecked: bool,
}

/// The distinctive words on slides, for Whisper's prompt (SC12): names and terms, not common
/// words. A word counts when it has a capital after its first letter (LocalVQE, FEP), mixes
/// letters and digits (Q4, GPT5), or starts with a capital and is not a common word (Kubernetes,
/// Axxes). Left out (review Q4): common English and Dutch words and screen furniture
/// ([`UI_WORDS`]), all-caps words longer than five letters (headings such as "STRUCTURE", not
/// acronyms), a word that is capitalised only because it starts its line, and words of a slide
/// read without confidence ([`SlideText::unchecked`]) unless another slide of `all` has them.
/// `latest` are the slides to take words from, oldest first; `all` every slide of the meeting so
/// far. Most useful first (review Q5): the newest slide before older ones, a slide's first lines
/// (its title) before the rest; a word on every slide of a meeting with three or more (a footer,
/// the company name, "Confidential") is left out. Each word once, at most [`MAX_SLIDE_TERMS`].
pub fn slide_terms(latest: &[SlideText], all: &[SlideText]) -> Vec<String> {
    let on_slides = |word: &str| all.iter().filter(|s| contains_word(s.text, word)).count();
    let boilerplate = |word: &str| all.len() >= 3 && on_slides(word) == all.len();
    let mut words: Vec<String> = Vec::new();
    for slide in latest.iter().rev() {
        for line in slide.text.lines() {
            for (position, raw) in line.split_whitespace().enumerate() {
                let word = raw.trim_matches(|c: char| !c.is_alphanumeric());
                let letters = word.chars().filter(|c| c.is_alphabetic()).count();
                let digits = word.chars().filter(|c| c.is_ascii_digit()).count();
                if letters == 0 || word.chars().count() < 2 {
                    continue;
                }
                let mut chars = word.chars();
                let first_upper = chars.next().is_some_and(|c| c.is_uppercase());
                let inner_upper = chars.clone().any(|c| c.is_uppercase());
                let all_caps = word.chars().filter(|c| c.is_alphabetic()).all(|c| c.is_uppercase());
                let lower = word.to_lowercase();
                let common = COMMON_WORDS.contains(&lower.as_str()) || UI_WORDS.contains(&lower.as_str());
                let mixed = digits > 0 && letters > 0;
                let heading = all_caps && letters > 5 && !mixed;
                let line_start = position == 0 && first_upper && !inner_upper && !mixed;
                let distinctive =
                    mixed || (!common && !heading && !line_start && word.chars().count() >= 3 && (inner_upper || first_upper));
                if !distinctive || (slide.unchecked && on_slides(word) < 2) || boilerplate(word) {
                    continue;
                }
                if !words.iter().any(|w| w.to_lowercase() == lower) {
                    words.push(word.to_string());
                }
            }
        }
    }
    words.truncate(MAX_SLIDE_TERMS);
    words
}

/// Whether `text` has `word` as a whole word, whatever its case.
fn contains_word(text: &str, word: &str) -> bool {
    let word = word.to_lowercase();
    text.split_whitespace().any(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase() == word)
}

/// whisper.cpp keeps at most `n_text_ctx / 2 - 1` = 223 tokens of a prompt, the last ones, and
/// cuts the rest silently, mid-word if need be. Muesli builds its prompt to stay under that, so
/// nothing is ever cut.
pub const PROMPT_TOKENS: usize = 220;
/// The meeting's attendees in its prompt, at most: a big invite would crowd out the rest.
pub const MAX_ATTENDEES_IN_PROMPT: usize = 10;

/// Attendee names as Whisper should see them: email addresses, rooms ("Room 3.14 Brussels (12)")
/// and other entries with digits are left out, bracketed parts removed, and "d'Hoine, Barry" (as
/// Exchange lists people) turned into "Barry d'Hoine", since ", " separates the prompt's terms.
pub fn attendee_names(attendees: &[String]) -> Vec<String> {
    let mut names = Vec::new();
    for raw in attendees {
        let mut name = String::new();
        let mut depth = 0usize;
        for c in raw.chars() {
            match c {
                '(' | '[' | '<' => depth += 1,
                ')' | ']' | '>' => depth = depth.saturating_sub(1),
                _ if depth == 0 => name.push(c),
                _ => {}
            }
        }
        let name = clean(&name);
        if name.is_empty() || name.contains('@') || name.chars().any(|c| c.is_ascii_digit()) {
            continue;
        }
        let name = match name.split_once(',') {
            Some((last, first)) if !first.contains(',') && !last.trim().is_empty() && !first.trim().is_empty() => {
                format!("{} {}", first.trim(), last.trim())
            }
            Some(_) => continue,
            None => name,
        };
        names.push(name);
    }
    names
}

/// A token count for when Whisper's tokenizer is not at hand (the fakes, tests): about three
/// characters a token, more than Whisper needs for ordinary words, so a prompt never runs over.
pub fn estimate_tokens(text: &str) -> usize {
    text.chars().count().div_ceil(3)
}

/// The prompt for a block of a meeting that starts `at` seconds in: the vocabulary, the words of
/// the latest [`SLIDES_IN_PROMPT`] screenshots taken before it whose text was read (SC12), the
/// title and the attendees, within `budget` tokens as `tokens` counts them. For this meeting
/// only; nothing is written to the vocabulary.
pub fn meeting_prompt(vocabulary: &Vocabulary, meeting: &crate::Meeting, at: f64, budget: usize, tokens: &dyn Fn(&str) -> usize) -> String {
    let shown: Vec<SlideText> = meeting
        .screenshots
        .iter()
        .filter(|s| s.at <= at && !s.text.trim().is_empty())
        .map(|s| SlideText { text: &s.text, unchecked: s.text_unchecked })
        .collect();
    let latest = &shown[shown.len().saturating_sub(SLIDES_IN_PROMPT)..];
    whisper_prompt(vocabulary, &slide_terms(latest, &shown), &meeting.title, &meeting.attendees, budget, tokens)
}

/// Whisper's initial prompt: a plain list of terms, "LocalVQE, Muesli, Anna Peeters.", within
/// `budget` tokens (`tokens` counts them, Whisper's own tokenizer in the app). The budget is
/// shared: half for the vocabulary (the newest terms first), a quarter for the meeting (its title
/// unless generic, at most [`MAX_ATTENDEES_IN_PROMPT`] attendees), a quarter for the slides'
/// words; what one part leaves goes to the others in that order. Whole terms only: Muesli cuts,
/// so whisper.cpp never has to. In the prompt the vocabulary comes last, where Whisper looks
/// hardest. Each term once, whatever its case. Empty when there is nothing to say.
pub fn whisper_prompt(
    vocabulary: &Vocabulary,
    slides: &[String],
    title: &str,
    attendees: &[String],
    budget: usize,
    tokens: &dyn Fn(&str) -> usize,
) -> String {
    let mut seen: Vec<String> = Vec::new();
    let mut fresh = |words: Vec<String>| -> Vec<String> {
        words
            .into_iter()
            .map(|w| clean(&w))
            .filter(|w| {
                let key = w.to_lowercase();
                let new = !w.is_empty() && !seen.contains(&key);
                if new {
                    seen.push(key);
                }
                new
            })
            .collect()
    };
    let title = clean(title);
    let title = (!title.is_empty() && !GENERIC_TITLES.contains(&title.to_lowercase().as_str())).then_some(title);
    // In order of how much they matter: the vocabulary (newest first), the meeting, the slides.
    let groups = [
        fresh(vocabulary.terms.iter().rev().cloned().collect()),
        fresh(title.into_iter().chain(attendee_names(attendees).into_iter().take(MAX_ATTENDEES_IN_PROMPT)).collect()),
        fresh(slides.to_vec()),
    ];
    let budget = budget.saturating_sub(1); // the full stop
    let shares = [budget / 2, budget / 4, budget - budget / 2 - budget / 4];
    let cost = |term: &str| tokens(&format!(" {term},"));
    let mut taken = [0usize; 3];
    let mut used = [0usize; 3];
    // Each part up to its share, then what is left in order of importance.
    for (g, words) in groups.iter().enumerate() {
        while let Some(w) = words.get(taken[g]) {
            let c = cost(w);
            if used[g] + c > shares[g] {
                break;
            }
            used[g] += c;
            taken[g] += 1;
        }
    }
    let mut left = budget.saturating_sub(used.iter().sum());
    for (g, words) in groups.iter().enumerate() {
        while let Some(w) = words.get(taken[g]) {
            let c = cost(w);
            if c > left {
                break;
            }
            left -= c;
            taken[g] += 1;
        }
    }
    let [vocabulary, meeting, slides] = groups;
    let mut kept_vocabulary: Vec<String> = vocabulary.into_iter().take(taken[0]).collect();
    kept_vocabulary.reverse(); // back to oldest first
    let words: Vec<String> = slides.into_iter().take(taken[2]).chain(meeting.into_iter().take(taken[1])).chain(kept_vocabulary).collect();
    if words.is_empty() {
        return String::new();
    }
    format!("{}.", words.join(", "))
}

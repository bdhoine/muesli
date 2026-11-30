//! The vocabulary: its file, its rules and Whisper's prompt.

use muesli_core::vocabulary::{
    estimate_tokens, meeting_prompt, slide_terms, whisper_prompt, SlideText, Vocabulary, MAX_ATTENDEES_IN_PROMPT, MAX_SLIDE_TERMS,
    MAX_TERMS, MAX_TERM_LENGTH, PROMPT_TOKENS,
};
use muesli_core::Paths;
use muesli_core::{Meeting, Screenshot, ScreenshotKind};

fn terms(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

/// Slide words of slides read with confidence (Vision), all of them the latest.
fn words_of(texts: &[&str]) -> Vec<String> {
    let slides: Vec<SlideText> = texts.iter().map(|t| SlideText { text: t, unchecked: false }).collect();
    slide_terms(&slides, &slides)
}

/// The prompt within Whisper's budget, tokens estimated.
fn prompt(v: &Vocabulary, slides: &[String], title: &str, attendees: &[String]) -> String {
    whisper_prompt(v, slides, title, attendees, PROMPT_TOKENS, &estimate_tokens)
}

#[test]
fn terms_are_cleaned_and_kept_once_whatever_their_case() {
    let mut v = Vocabulary::default();
    v.add(&terms(&["  LocalVQE ", "Barry\n d'Hoine", "", "localvqe", "Muesli", "MUESLI"])).unwrap();
    assert_eq!(v.terms, ["LocalVQE", "Barry d'Hoine", "Muesli"]);
    v.add(&terms(&["Ghent"])).unwrap();
    assert_eq!(v.terms.last().unwrap(), "Ghent", "a new term goes to the end");
}

#[test]
fn removing_ignores_case_and_unknown_terms() {
    let mut v = Vocabulary::default();
    v.add(&terms(&["LocalVQE", "Muesli"])).unwrap();
    v.remove(&terms(&["localvqe", "nothing"]));
    assert_eq!(v.terms, ["Muesli"]);
}

#[test]
fn limits_refuse_the_whole_change() {
    let mut v = Vocabulary::default();
    assert!(v.add(&terms(&["ok", &"x".repeat(MAX_TERM_LENGTH + 1)])).is_err());
    assert!(v.terms.is_empty(), "nothing added when one term is refused");
    let many: Vec<String> = (0..MAX_TERMS).map(|i| format!("term{i}")).collect();
    v.add(&many).unwrap();
    assert!(v.add(&terms(&["one more"])).is_err());
    assert_eq!(v.terms.len(), MAX_TERMS);
}

#[test]
fn the_file_is_saved_and_loaded_and_a_missing_one_is_empty() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::new(dir.path(), dir.path().join("t"));
    assert_eq!(Vocabulary::load(&paths), Vocabulary::default());
    let mut v = Vocabulary::default();
    v.add(&terms(&["LocalVQE"])).unwrap();
    v.save(&paths).unwrap();
    assert_eq!(Vocabulary::load(&paths), v);
    std::fs::write(paths.vocabulary(), "not json").unwrap();
    assert_eq!(Vocabulary::load(&paths), Vocabulary::default());
}

#[test]
fn the_prompt_lists_the_vocabulary_then_the_meeting() {
    let mut v = Vocabulary::default();
    v.add(&terms(&["LocalVQE", "Muesli"])).unwrap();
    assert_eq!(
        prompt(&v, &[], "Budget review Q3", &terms(&["Anna Peeters", "muesli"])),
        "Budget review Q3, Anna Peeters, LocalVQE, Muesli."
    );
    assert_eq!(prompt(&v, &[], "Teams call", &[]), "LocalVQE, Muesli.", "a generic title says nothing");
    assert_eq!(prompt(&Vocabulary::default(), &[], "Meeting", &[]), "");
}

#[test]
fn slides_give_their_names_and_terms_not_their_common_words() {
    let slide =
        "Quarterly roadmap\nLocalVQE removes the echo\nKubernetes cluster upgrade in Q4\nThe Agenda: FEP, Axxes and the Java League.";
    // "Quarterly" and "Kubernetes" are capitalised only because they start their line.
    assert_eq!(words_of(&[slide]), ["LocalVQE", "Q4", "FEP", "Axxes", "Java", "League"]);
    // Dutch common words at the start of a line are not terms either.
    assert_eq!(words_of(&["Volgende stappen\nDe planning met Telenet"]), ["Telenet"]);
}

#[test]
fn slide_words_come_newest_slide_first_once_each_and_capped() {
    assert_eq!(words_of(&["With Muesli and LocalVQE", "Then Whisper and LocalVQE"]), ["Whisper", "LocalVQE", "Muesli"]);
    let many: String = (0..50).map(|i| format!("Term{i} ")).collect();
    let terms = words_of(&[&many]);
    assert_eq!(terms.len(), MAX_SLIDE_TERMS);
    assert_eq!(terms[0], "Term0", "a slide's first words first: the cap drops what comes last");
}

#[test]
fn a_slides_title_comes_before_its_footer_and_footers_on_every_slide_are_left_out() {
    let deck = [
        "Plan for Kubernetes\nbody text with Helm charts\nfooter by Axxes Confidential",
        "Our Roadmap\nwith LocalVQE and Whisper\nfooter by Axxes Confidential",
        "About Q4 Results\nfor CoreML speed\nfooter by Axxes Confidential",
    ];
    let slides: Vec<SlideText> = deck.iter().map(|t| SlideText { text: t, unchecked: false }).collect();
    let words = slide_terms(&slides, &slides);
    assert!(!words.iter().any(|w| w == "Axxes" || w == "Confidential"), "on every slide: a footer: {words:?}");
    assert_eq!(&words[..3], ["Q4", "Results", "CoreML"], "the newest slide's title first: {words:?}");
    assert!(words.iter().position(|w| w == "Roadmap") < words.iter().position(|w| w == "LocalVQE"), "title before body: {words:?}");
}

fn shot(at: f64, text: &str) -> Screenshot {
    Screenshot {
        file: format!("{at}.jpg"),
        at,
        kind: ScreenshotKind::Automatic,
        width: 1,
        height: 1,
        text: text.into(),
        text_unchecked: false,
    }
}

#[test]
fn a_block_gets_the_words_of_the_latest_slides_shown_before_it() {
    let mut v = Vocabulary::default();
    v.add(&terms(&["Muesli"])).unwrap();
    let mut m = Meeting::new("Weekly sync", "manual");
    m.attendees = terms(&["Ann"]);
    m.screenshots = vec![
        shot(10.0, "Team Alpha"),
        shot(20.0, "Team Bravo"),
        shot(30.0, ""),
        shot(40.0, "Team Charlie"),
        shot(50.0, "Team Delta"),
        shot(90.0, "Team Echo"),
    ];
    assert_eq!(meeting_prompt(&v, &m, 5.0, PROMPT_TOKENS, &estimate_tokens), "Weekly sync, Ann, Muesli.", "no slide yet");
    assert_eq!(
        meeting_prompt(&v, &m, 60.0, PROMPT_TOKENS, &estimate_tokens),
        "Delta, Charlie, Bravo, Weekly sync, Ann, Muesli.",
        "the last three with text, newest first"
    );
    assert_eq!(meeting_prompt(&v, &m, 95.0, PROMPT_TOKENS, &estimate_tokens), "Echo, Delta, Charlie, Weekly sync, Ann, Muesli.");
}

/// What a prompt costs as `whisper_prompt` counts it.
fn cost(prompt: &str) -> usize {
    prompt.trim_end_matches('.').split(", ").map(|t| estimate_tokens(&format!(" {t},"))).sum::<usize>() + 1
}

#[test]
fn a_big_meeting_with_slides_keeps_the_vocabulary_within_whispers_budget() {
    // 40 vocabulary terms, 20 invitees, 30 slide words: far more than Whisper reads.
    let mut v = Vocabulary::default();
    v.add(&(0..40).map(|i| format!("Term{i:02}")).collect::<Vec<_>>()).unwrap();
    let people: Vec<String> = (0..20).map(|i| format!("Person Number{i:02}")).collect();
    let slides: Vec<String> = (0..30).map(|i| format!("Slide{i:02}")).collect();
    let p = prompt(&v, &slides, "Quarterly planning", &people);
    assert!(cost(&p) <= PROMPT_TOKENS, "within the budget: {} tokens", cost(&p));
    let kept = |prefix: &str| p.split(", ").filter(|t| t.starts_with(prefix)).count();
    assert!(kept("Term") >= 15, "a good part of the vocabulary survives: {p}");
    assert!(p.contains("Term39"), "the newest terms first: {p}");
    assert!(kept("Person") <= MAX_ATTENDEES_IN_PROMPT, "at most ten attendees: {p}");
    assert!(kept("Slide") > 0 && p.contains("Quarterly planning"), "the meeting and its slides too: {p}");
    assert!(p.ends_with(&format!("{}.", "Term39")), "the vocabulary last, oldest to newest: {p}");
}

#[test]
fn what_one_part_leaves_goes_to_the_others() {
    // Only a vocabulary: it may use the whole budget, not just its half.
    let mut v = Vocabulary::default();
    v.add(&(0..60).map(|i| format!("Term{i:02}")).collect::<Vec<_>>()).unwrap();
    let p = prompt(&v, &[], "", &[]);
    assert!(cost(&p) > PROMPT_TOKENS / 2 && cost(&p) <= PROMPT_TOKENS, "{} tokens: {p}", cost(&p));
}

#[test]
fn a_term_is_never_cut_in_half() {
    let mut v = Vocabulary::default();
    v.add(&terms(&["Supercalifragilistic Consulting Group"])).unwrap();
    let p = whisper_prompt(&v, &[], "", &[], 8, &estimate_tokens);
    assert_eq!(p, "", "a term that does not fit is left out whole");
}

#[test]
fn attendee_names_are_cleaned_for_the_prompt() {
    let raw = terms(&[
        "d'Hoine, Barry",
        "anna.peeters@example.com",
        "Room 3.14 Brussels (12)",
        "Ann Smith (External)",
        "Bob <bob@example.com>",
        "Too, many, commas",
        "",
    ]);
    assert_eq!(muesli_core::vocabulary::attendee_names(&raw), ["Barry d'Hoine", "Ann Smith", "Bob"]);
    let p = prompt(&Vocabulary::default(), &[], "", &raw);
    assert_eq!(p, "Barry d'Hoine, Ann Smith, Bob.", "one term per person");
}

#[test]
fn headings_screen_furniture_and_line_starts_are_not_slide_words() {
    let screen = "File Edit View Window Help\nSTRUCTURE OF THE LEAGUES\nOne home League, many crossings\nLeave Share React Chat\nRuns the cross-League formats with AXXES";
    assert_eq!(words_of(&[screen]), ["League", "cross-League", "AXXES"]);
}

#[test]
fn words_read_without_confidence_need_a_second_slide() {
    let one = SlideText { text: "Plan with Kubernetcs and LocalVQE", unchecked: true };
    let two = SlideText { text: "Then LocalVQE again", unchecked: true };
    assert_eq!(slide_terms(&[one], &[one, two]), ["LocalVQE"], "a misreading on one slide only is left out");
    let checked = SlideText { text: "Plan with Kubernetcs and LocalVQE", unchecked: false };
    assert_eq!(slide_terms(&[checked], &[checked]), ["Kubernetcs", "LocalVQE"], "Vision dropped what it was unsure of already");
}

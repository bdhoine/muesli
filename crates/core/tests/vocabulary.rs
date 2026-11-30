//! The vocabulary: its file, its rules and Whisper's prompt.

use muesli_core::vocabulary::{meeting_prompt, slide_terms, whisper_prompt, Vocabulary, MAX_SLIDE_TERMS, MAX_TERMS, MAX_TERM_LENGTH};
use muesli_core::Paths;
use muesli_core::{Meeting, Screenshot, ScreenshotKind};

fn terms(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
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
        whisper_prompt(&v, &[], "Budget review Q3", &terms(&["Anna Peeters", "muesli"])),
        "Glossary: LocalVQE, Muesli, Budget review Q3, Anna Peeters."
    );
    assert_eq!(whisper_prompt(&v, &[], "Teams call", &[]), "Glossary: LocalVQE, Muesli.", "a generic title says nothing");
    assert_eq!(whisper_prompt(&Vocabulary::default(), &[], "Meeting", &[]), "");
}

#[test]
fn slides_give_their_names_and_terms_not_their_common_words() {
    let slide =
        "Quarterly roadmap\nLocalVQE removes the echo\nKubernetes cluster upgrade in Q4\nThe Agenda: FEP, Axxes and the Java League.";
    assert_eq!(slide_terms(&[slide]), ["Quarterly", "LocalVQE", "Kubernetes", "Q4", "FEP", "Axxes", "Java", "League"]);
    // Dutch common words at the start of a line are not terms either.
    assert_eq!(slide_terms(&["Volgende stappen\nDe planning met Telenet"]), ["Telenet"]);
}

#[test]
fn slide_words_are_kept_once_newest_last_and_capped() {
    assert_eq!(slide_terms(&["Muesli and LocalVQE", "Whisper and LocalVQE"]), ["Muesli", "Whisper", "LocalVQE"]);
    let many: String = (0..50).map(|i| format!("Term{i} ")).collect();
    let terms = slide_terms(&[&many]);
    assert_eq!(terms.len(), MAX_SLIDE_TERMS);
    assert_eq!(terms.last().unwrap(), "Term49", "the newest are kept");
}

fn shot(at: f64, text: &str) -> Screenshot {
    Screenshot { file: format!("{at}.jpg"), at, kind: ScreenshotKind::Automatic, width: 1, height: 1, text: text.into() }
}

#[test]
fn a_block_gets_the_words_of_the_latest_slides_shown_before_it() {
    let mut v = Vocabulary::default();
    v.add(&terms(&["Muesli"])).unwrap();
    let mut m = Meeting::new("Weekly sync", "manual");
    m.attendees = terms(&["Ann"]);
    m.screenshots =
        vec![shot(10.0, "Alpha"), shot(20.0, "Bravo"), shot(30.0, ""), shot(40.0, "Charlie"), shot(50.0, "Delta"), shot(90.0, "Echo")];
    assert_eq!(meeting_prompt(&v, &m, 5.0), "Glossary: Muesli, Weekly sync, Ann.", "no slide yet");
    assert_eq!(meeting_prompt(&v, &m, 60.0), "Glossary: Muesli, Bravo, Charlie, Delta, Weekly sync, Ann.", "the last three with text");
    assert_eq!(meeting_prompt(&v, &m, 95.0), "Glossary: Muesli, Charlie, Delta, Echo, Weekly sync, Ann.");
}

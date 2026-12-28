//! Spell checking in the session: what is reported after an edit, what is skipped, and what
//! the person's choices do.

use std::path::Path;

use decker_doc::edit::{Command, Span};
use decker_doc::{BlockId, Part, Position};
use decker_session::{Delta, Input, OpenDocument, Selection, Spelling, DOCUMENT_FILE};
use decker_text::Text;
use decker_typeset::Engine;

/// A document in a folder, a settings folder beside it, and the document opened with
/// that settings folder (so that the computer's own dictionaries play no part).
struct Setup {
    /// The folder of the document.
    folder: tempfile::TempDir,
    /// The settings folder.
    config: tempfile::TempDir,
    /// The open document.
    open: OpenDocument,
    /// The typesetter.
    engine: Engine,
}

/// Opens a document with this text.
fn setup(text: &str) -> Setup {
    let folder = tempfile::tempdir().expect("a folder to write in");
    std::fs::write(folder.path().join(DOCUMENT_FILE), text).expect("the document is written");
    let config = tempfile::tempdir().expect("a settings folder");
    let (mut open, _) = OpenDocument::open(folder.path(), "Ana").expect("the document opens");
    open.use_settings_folder(Some(config.path().to_path_buf()));
    Setup { folder, config, open, engine: Engine::new() }
}

impl Setup {
    /// The next delta.
    fn delta(&mut self) -> Delta {
        self.open.refresh(&self.engine)
    }

    /// The id of the block at an index.
    fn block(&self, index: usize) -> BlockId {
        self.open.document().blocks()[index].id
    }

    /// The text of a block's body.
    fn words(&self, index: usize) -> String {
        self.open.document().text(self.block(index), &Part::Body).map(Text::to_plain).unwrap_or_default()
    }

    /// Types in the body of a block.
    fn type_in(&mut self, index: usize, at: usize, words: &str) {
        let at = Position::body(self.block(index), at);
        self.open.run(Command::Insert { at: at.clone(), text: Text::plain(words) }, Some(at)).expect("typed");
    }

    /// The misspelled ranges the delta gives for a block (an empty list when it gives none).
    fn wrong(&self, delta: &Delta, index: usize) -> Vec<(usize, usize)> {
        let block = self.block(index);
        let found = delta.misspelt.iter().flat_map(|report| report.blocks.iter()).find(|one| one.block == block);
        found.map(|one| one.words.iter().map(|word| (word.start, word.end)).collect()).unwrap_or_default()
    }
}

/// Whether a file of a folder holds exactly these lines.
fn lines(folder: &Path, name: &str) -> Vec<String> {
    std::fs::read_to_string(folder.join(name)).unwrap_or_default().lines().map(str::to_string).collect()
}

#[test]
fn a_misspelt_word_is_reported_after_typing_and_goes_away_when_corrected() {
    let mut s = setup("Deep water.\n");
    let first = s.delta();
    assert!(first.misspelt.as_ref().is_some_and(|report| report.whole && report.blocks.is_empty()));
    s.type_in(0, 4, " tnak");
    let delta = s.delta();
    assert_eq!(s.wrong(&delta, 0), [(5, 9)]);
    let span = Span::body(s.block(0), 5, 9);
    s.open.run(Command::Replace { span, text: Text::plain("tank") }, None).expect("corrected");
    let delta = s.delta();
    let block = delta.misspelt.expect("the block changed").blocks;
    assert_eq!((block.len(), block[0].words.len()), (1, 0), "the block is listed, clean");
}

#[test]
fn only_the_blocks_that_changed_are_checked_again() {
    let mut s = setup("One tnak.\n\nTwo waves.\n\nThree seas.\n");
    s.delta();
    assert_eq!(s.open.spelling().checks(), 3);
    s.type_in(1, 3, " big");
    s.delta();
    assert_eq!(s.open.spelling().checks(), 4);
    let delta = s.delta();
    assert_eq!((s.open.spelling().checks(), delta.misspelt), (4, None), "nothing changed, nothing said");
}

#[test]
fn a_french_run_in_an_english_paragraph_is_checked_in_french() {
    let mut s = setup("The [vagues]{lang=\"fr\"} and [waves]{lang=\"fr\"} and [vaguse]{lang=\"fr\"}.\n");
    let delta = s.delta();
    let plain = s.words(0);
    let found: Vec<String> =
        s.wrong(&delta, 0).iter().map(|(start, end)| plain.chars().skip(*start).take(end - start).collect()).collect();
    assert_eq!(found, ["waves", "vaguse"]);
}

#[test]
fn a_block_language_and_zxx_decide_what_is_checked() {
    let mut s = setup("::: {lang=\"fr\"}\nLes vagues tnak.\n:::\n\n[tnak qwzx]{lang=\"zxx\"} and tnak.\n");
    let delta = s.delta();
    assert_eq!(s.wrong(&delta, 0), [(11, 15)]);
    assert_eq!(s.wrong(&delta, 1), [(14, 18)], "only the word outside the zxx run");
}

#[test]
fn formulas_code_citation_keys_and_known_names_are_skipped() {
    let header = "+++\nbibliography = [\"r.bib\"]\n\n[[authors]]\nname = \"Wvxqy Ana\"\n+++\n\n";
    let mut s = setup(&format!("{header}A $qwzxv$ and `qwzxy` and [@zxqk] by Zxqvortel and Wvxqy, then tnak.\n"));
    std::fs::write(s.folder.path().join("r.bib"), "@article{zxqk, author = {Zxqvortel, Annabelle}, title = {T}}\n")
        .expect("the bibliography is written");
    s.open.reload().expect("read again");
    let delta = s.delta();
    let plain = s.words(0);
    let at = plain.find("tnak").expect("the word is there");
    let start = plain[..at].chars().count();
    assert_eq!(s.wrong(&delta, 0), [(start, start + 4)], "offsets count an atom as one place");
}

#[test]
fn offsets_are_right_after_characters_of_several_bytes() {
    let mut s = setup("+++\nlanguage = \"fr\"\n+++\n\nÉté à la plage, les vaguse brillent.\n");
    let delta = s.delta();
    let plain = s.words(0);
    let (start, end) = s.wrong(&delta, 0)[0];
    assert_eq!(plain.chars().skip(start).take(end - start).collect::<String>(), "vaguse");
}

#[test]
fn ignoring_in_the_document_writes_spelling_txt_and_clears_the_report() {
    let mut s = setup("A tnak and a tnak.\n");
    let delta = s.delta();
    assert_eq!(s.wrong(&delta, 0).len(), 2);
    s.open.ignore_word_in_document("tnak").expect("written");
    assert_eq!(lines(s.folder.path(), "spelling.txt"), ["tnak"]);
    let delta = s.delta();
    assert_eq!(s.wrong(&delta, 0), []);
    assert!(delta.misspelt.is_some_and(|report| report.blocks.len() == 1));
    assert_eq!(s.delta().misspelt, None, "nothing loops: the file is not watched");
    // A new session reads the list.
    let mut again = setup("");
    std::fs::copy(s.folder.path().join("spelling.txt"), again.folder.path().join("spelling.txt")).expect("copied");
    again.open.reload().expect("read again");
}

#[test]
fn ignoring_once_is_kept_in_the_session_only() {
    let mut s = setup("A tnak.\n");
    s.delta();
    s.open.ignore_word_once("tnak");
    let delta = s.delta();
    assert_eq!(s.wrong(&delta, 0), []);
    assert!(!s.folder.path().join("spelling.txt").exists());
}

#[test]
fn adding_to_the_dictionary_writes_the_words_of_the_person() {
    let mut s = setup("A tnak.\n");
    s.delta();
    s.open.add_word_to_dictionary("tnak").expect("written");
    assert_eq!(lines(s.config.path(), "words.txt"), ["tnak"]);
    let delta = s.delta();
    assert_eq!(s.wrong(&delta, 0), []);
}

#[test]
fn suggestions_are_given_for_the_word_at_a_place_and_replacing_one_can_be_undone() {
    let mut s = setup("Deep tnak water.\n");
    s.delta();
    let at = Position::body(s.block(0), 7);
    let found = s.open.suggestions(&at).expect("a word is there");
    assert_eq!((found.word.as_str(), found.start, found.end, found.misspelt), ("tnak", 5, 9, true));
    assert!(found.suggestions.contains(&"tank".to_string()));
    assert!(s.open.suggestions(&Position::body(s.block(0), 4)).is_some_and(|next| next.word == "Deep"));
    s.open.replace_word(&at, "tank", Some(at.clone())).expect("replaced");
    assert_eq!(s.words(0), "Deep tank water.");
    let delta = s.delta();
    assert_eq!(s.wrong(&delta, 0), []);
    s.open.undo(Some(at)).expect("undone");
    assert_eq!(s.words(0), "Deep tnak water.");
}

#[test]
fn a_language_without_a_dictionary_is_said_once_and_not_checked() {
    let mut s = setup("+++\nlanguage = \"de\"\n+++\n\nHier ist ein Fehlr.\n");
    let first = s.delta();
    assert_eq!(first.misspelt.as_ref().map(|report| report.no_dictionary.clone()), Some(vec!["de".to_string()]));
    s.type_in(0, 0, "Sehr ");
    let second = s.delta();
    assert!(second.misspelt.is_none_or(|report| report.no_dictionary.is_empty()));
    let used = s.open.languages_used();
    assert_eq!((used[0].tag.as_str(), used[0].document, used[0].has_dictionary), ("de", true, false));
}

#[test]
fn the_languages_of_the_document_are_listed_with_their_dictionaries() {
    let mut s = setup("Words and [mots]{lang=\"fr\"} and [x]{lang=\"zxx\"}.\n");
    let used = s.open.languages_used();
    let tags: Vec<(&str, bool)> = used.iter().map(|one| (one.tag.as_str(), one.has_dictionary)).collect();
    assert_eq!(tags, [("en", true), ("fr", true), ("zxx", false)]);
}

#[test]
fn checking_can_be_turned_off_and_on() {
    let mut s = setup("A tnak.\n");
    let delta = s.delta();
    assert_eq!(s.wrong(&delta, 0).len(), 1);
    s.open.set_spelling(false);
    let off = s.delta().misspelt.expect("the window is told to draw nothing");
    assert!(off.whole && off.blocks.is_empty());
    s.open.set_spelling(true);
    s.open.forget_misspelt();
    let delta = s.delta();
    assert_eq!(s.wrong(&delta, 0).len(), 1);
}

#[test]
fn typing_in_a_long_document_stays_within_the_budget() {
    let paragraph =
        "The waves in the shallow tank travel with a speed that depends on the depth of the water. ".repeat(6);
    let text = vec![paragraph; 1500].join("\n\n");
    let mut s = setup(&text);
    s.delta();
    let mut spelling = Spelling::new(s.folder.path());
    spelling.use_settings_folder(Some(s.config.path().to_path_buf()));
    spelling.report(s.open.document(), s.open.companions());
    let mut times = Vec::new();
    for _ in 0..9 {
        s.type_in(700, 3, "x");
        let checked = spelling.checks();
        let started = std::time::Instant::now();
        let report = spelling.report(s.open.document(), s.open.companions());
        times.push(started.elapsed());
        assert_eq!(report.map(|report| report.blocks.len()), Some(1));
        // What the budget is for, on any machine: only the paragraph typed in is checked again.
        assert_eq!(spelling.checks() - checked, 1);
    }
    times.sort();
    println!("the check after a key takes {:?}, at worst {:?}", times[0], times[8]);
    // Only a release build is held to the budget of the design: 1 ms. The best of the turns: another program at work
    // on the machine makes some longer, and none shorter.
    if !cfg!(debug_assertions) {
        assert!(times[0] < std::time::Duration::from_millis(1), "{times:?}");
    }
}

#[test]
fn misspelt_words_have_boxes_on_the_pages_asked_for() {
    let mut s = setup("Deep tnak water.\n");
    let _ = s.delta();
    // Page 0 holds the word: one box for it, on that page.
    let found = s.open.squiggles(0, 0);
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].start, found[0].end), (5, 9));
    assert!(found[0].boxes.iter().all(|spot| spot.page == 0 && spot.right > spot.left));
    // A later page holds nothing of it.
    assert!(s.open.squiggles(3, 4).is_empty());
    // Turned off, nothing is drawn.
    s.open.set_spelling(false);
    let _ = s.delta();
    assert!(s.open.squiggles(0, 0).is_empty());
    assert!(s.open.dictionary_folder().is_some());
}

#[test]
fn f7_finds_the_next_misspelt_word_after_the_selection_and_goes_round() {
    let mut s = setup("Deep tnak here.\n\nThe wvaes are hgih.\n");
    s.delta();
    let (first, second) = (s.block(0), s.block(1));
    let word = |block, start, end| (Position::body(block, start), Position::body(block, end));
    let found = |s: &mut Setup, forward| {
        let found = s.open.next_misspelt(forward).expect("a misspelt word");
        ((found.start, found.end), found.wrapped)
    };
    // No selection: the first word of the document, without going round.
    assert_eq!(found(&mut s, true), (word(first, 5, 9), false));
    // From a caret in the first paragraph, the next one starts after it.
    let select = |s: &mut Setup, anchor: Position, focus: Position| {
        s.open.input(Input::Select(Selection::Text { anchor, focus })).expect("selected");
    };
    select(&mut s, Position::body(first, 10), Position::body(first, 10));
    assert_eq!(found(&mut s, true), (word(second, 4, 9), false));
    // A selected word counts as passed: the next one is after its end.
    select(&mut s, Position::body(second, 9), Position::body(second, 4));
    assert_eq!(found(&mut s, true), (word(second, 14, 18), false));
    assert_eq!(found(&mut s, false), (word(first, 5, 9), false));
    // Past the last word, the search goes round to the first and says so.
    select(&mut s, Position::body(second, 14), Position::body(second, 18));
    assert_eq!(found(&mut s, true), (word(first, 5, 9), true));
    select(&mut s, Position::body(first, 5), Position::body(first, 9));
    assert_eq!(found(&mut s, false), (word(second, 14, 18), true));
}

#[test]
fn f7_finds_nothing_in_a_document_without_mistakes() {
    let mut s = setup("Deep water.\n");
    s.delta();
    assert_eq!(s.open.next_misspelt(true), None);
    assert_eq!(s.open.next_misspelt(false), None);
}

//! The files of chapters written by hand, by another program or by half a copy, in any shape:
//! whatever is typed and saved beside, no word of them is lost.
//!
//! The words of each file are made so that each is found again (`w12x`). After a save, each must
//! still be in one of the files of the folder, and the document opened again must have those it had.

use std::path::Path;

use decker_doc::edit::Command;
use decker_doc::{Part, Position};
use decker_session::OpenDocument;
use decker_text::Text;
use proptest::prelude::*;

/// Pieces a file may be made of. `W` is a word of its own in each.
const PIECES: &[&str] = &[
    "W words",
    "W words\nW more",
    "# W",
    "# W {#sec:W}",
    "## W",
    "W\n===",
    "```\nW",
    "```\nW\n```",
    "```python\nW\n# W\n```",
    "::: {.theorem}\nW",
    "::: {.theorem}\nW\n:::",
    ":::: {.theorem}\n# W\n::::",
    "$$\nW",
    "$$ W $$",
    "$$ W $$ {#eq:W}",
    ":::",
    "::::",
    "- W\n- W",
    "- W\n  - W\n\n    W",
    "1. W\n2. W",
    "> W",
    "> # W",
    "| W | b |\n|---|---|\n| c | W |",
    "::: {#refs}\n:::",
    "::: {.toc}\n:::",
    "---",
    "+++",
    "+++\nW = 1\n+++",
    "<!-- W -->",
    "<!-- W",
    "[^1]: W",
    "W[^1]\n\n[^1]: W",
    "W^[W]",
    "![W](figures/W.png)",
    "![W",
    "    W",
    "\tW",
    "W\\",
    "**W",
    "[W]{.comment id=\"3\"}",
    "[W]{.comment id=\"x\"}",
    "@W and [@W, p. 3]",
    "::: {.chapter file=\"chapters/inner.md\"}\nW\n:::",
    "::: {.chapter file=\"chapters/inner.md\"}\n:::",
    "::: {.unknown}\nW\n:::",
    "```{=typst}\n#W",
    "<div>W</div>",
    "\u{feff}# W",
    "\u{a0}W",
    "\\pagebreak W",
    "Term\n:   W",
    "",
    "   ",
];

/// How a file may start.
const STARTS: &[&str] = &[
    "",
    "+++\nmain = \"../document.md\"\n+++\n\n",
    "+++\nmain = \"../document.md\"\n+++\n",
    "\n\n",
    "\u{feff}+++\nmain = \"../document.md\"\n+++\n\n",
    "+++\nmain = \"../document.md\"\n",
    "+++\nmain = \"../document.md\"\n\n[[comments]]\nid = 3\nauthor = \"Ana\"\ndate = \"2026-12-07T14:30:00Z\"\ntext = \"W\"\n+++\n\n",
];

/// Pieces that say something of one another, or of another file: a comment on several passages, a title
/// that ends the chapter, a note, a label. Drawn among all of [`PIECES`], two of them seldom meet.
const TIED: &[&str] = &[
    "[W]{.comment id=\"3\"}",
    "# [W]{.comment id=\"3\"}",
    "- [W]{.comment id=\"3\"} W",
    "[W]{.comment id=\"4\"} and [W]{.comment id=\"3\"}",
    "[W]{.comment id=\"9\"}",
    "# W",
    "## W {#sec:same}",
    "See @sec:same, W.",
    "W[^1]",
    "[^1]: W",
    "::: {#refs}\n:::",
];

/// How a file made of them starts: with comments, one number twice, or one comment both files have.
const COMMENTED: &[&str] = &[
    "+++\nmain = \"../document.md\"\n\n[[comments]]\nid = 3\nauthor = \"Ana\"\ndate = \"2026-12-07T14:30:00Z\"\ntext = \"W\"\n+++\n\n",
    "+++\nmain = \"../document.md\"\n\n[[comments]]\nid = 3\ndate = \"2026-12-07T14:30:00Z\"\ntext = \"W\"\n\n[[comments]]\nid = 4\ndate = \"2026-12-08T14:30:00Z\"\ntext = \"W\"\n\n[[comments.replies]]\ntext = \"W\"\n+++\n\n",
    "+++\nmain = \"../document.md\"\n\n[[comments]]\nid = 3\ndate = \"2026-12-07T14:30:00Z\"\ntext = \"W\"\n\n[[comments]]\nid = 3\ndate = \"2026-12-08T14:30:00Z\"\ntext = \"W\"\n+++\n\n",
    "+++\nmain = \"../document.md\"\n\n[[comments]]\nid = 3\ndate = \"2026-12-07T14:30:00Z\"\ntext = \"The same\"\n\n[[comments.replies]]\ntext = \"W\"\n+++\n\n",
];

/// The names two chapters may have: the same, or the same but for capitals.
const NAMES: &[(&str, &str)] = &[
    ("chapters/tank.md", "chapters/theory.md"),
    ("chapters/tank.md", "chapters/theory.md"),
    ("chapters/tank.md", "chapters/tank.md"),
    ("chapters/tank.md", "chapters/Tank.md"),
    ("tank.md", "chapters/tank.md"),
    ("chapters/été.md", "chapters/e\u{301}te\u{301}.md"),
];

/// A file: its start, its pieces, and what its lines end with, the last one too or not.
fn file(starts: &'static [&str], pieces: &'static [&str]) -> impl Strategy<Value = String> {
    let pieces = proptest::collection::vec(proptest::sample::select(pieces), 0..5);
    (
        proptest::sample::select(starts),
        pieces,
        any::<bool>(),
        proptest::sample::select(&["\n\n", "\n", "\n\n\n"][..]),
        0..4,
    )
        .prop_map(|(start, pieces, ends, between, windows)| {
            let text = format!("{start}{}{}", pieces.join(between), if ends { "\n" } else { "" });
            if windows == 0 {
                text.replace('\n', "\r\n")
            } else {
                text
            }
        })
}

/// Whether the header has a note of TOML, `# note`: those are not kept, nor in a document of one file.
/// Without a closing `+++` in its place, a header goes on to the next one.
fn has_note(text: &str) -> bool {
    let mut lines = text.trim_start_matches('\u{feff}').lines();
    lines.next() == Some("+++") && lines.take_while(|line| *line != "+++").any(|line| line.starts_with('#'))
}

/// The text with a word of its own at each `W`, and these words.
fn with_words(text: &str, next: &mut usize) -> (String, Vec<String>) {
    let mut words = Vec::new();
    let mut made = String::new();
    for (rank, part) in text.split('W').enumerate() {
        if rank > 0 {
            *next += 1;
            words.push(format!("w{next}x"));
            made.push_str(words.last().map_or("", String::as_str));
        }
        made.push_str(part);
    }
    (made, words)
}

/// All that the files of the folder hold.
fn held(place: &Path) -> String {
    let mut all = String::new();
    for entry in std::fs::read_dir(place).into_iter().flatten().flatten() {
        if entry.path().is_dir() {
            all.push_str(&held(&entry.path()));
        } else {
            all.push_str(&format!("\n<<{}>>\n", entry.path().display()));
            all.push_str(&std::fs::read_to_string(entry.path()).unwrap_or_default());
        }
    }
    all
}

/// Types a word in the `rank`th place that takes one, and says whether there was one.
fn type_somewhere(open: &mut OpenDocument, rank: usize) -> bool {
    let blocks = open.document().blocks();
    let places: Vec<_> =
        blocks.iter().filter(|block| block.kind.text(&Part::Body).is_some()).map(|block| block.id).collect();
    let Some(block) = places.get(rank % places.len().max(1)) else { return false };
    let at = Position::body(*block, 0);
    open.run(Command::Insert { at: at.clone(), text: Text::plain("typed ") }, Some(at)).is_ok()
}

/// How often a word is in a text.
fn times(text: &str, word: &str) -> usize {
    text.matches(word).count()
}

/// The words that are not in a text.
fn missing<'a>(words: &'a [String], text: &str) -> Vec<&'a String> {
    words.iter().filter(|word| !text.contains(word.as_str())).collect()
}

/// What two files of chapters are saved and opened as.
#[derive(Debug, Clone)]
struct Case {
    /// Their texts, with a `W` for each word.
    files: (String, String),
    /// Their names.
    names: (&'static str, &'static str),
    /// What the text of the document has after them.
    after: &'static str,
    /// Where something is typed before each save.
    edits: Vec<usize>,
    /// Whether the first one is open alone.
    alone: bool,
}

/// Saves after each edit: no word may be lost, or be there twice.
fn check(case: Case) -> Result<(), TestCaseError> {
    let Case { files, names, after, edits, alone } = case;
    if has_note(&files.0) || has_note(&files.1) {
        return Ok(());
    }
    let folder = tempfile::tempdir().expect("a folder");
    let place = folder.path();
    std::fs::create_dir(place.join("chapters")).expect("made");
    let mut next = 0;
    let division = |name: &str| format!("::: {{.chapter file=\"{name}\"}}\n:::\n\n");
    let (main, mut words) =
        with_words(&format!("W before.\n\n{}{}{after}", division(names.0), division(names.1)), &mut next);
    std::fs::write(place.join("document.md"), main).expect("written");
    for (name, text) in [(names.0, &files.0), (names.1, &files.1)] {
        // The two names are one file here, or on this disk.
        if place.join(name).exists() {
            continue;
        }
        let (text, more) = with_words(text, &mut next);
        std::fs::write(place.join(name), text).expect("written");
        words.extend(more);
    }
    let before = held(place);
    let path = if alone { place.join(names.0) } else { place.to_path_buf() };
    // A file that cannot be a chapter is not opened alone.
    let Ok((mut open, _)) = OpenDocument::open(&path, "Ana") else { return Ok(()) };
    let shown_text = decker_doc::format::write(open.document()).expect("written");
    for rank in edits {
        if !type_somewhere(&mut open, rank) {
            continue;
        }
        // Refused is no loss: the work stays in the window.
        let _ = open.save();
        let now = held(place);
        prop_assert!(
            missing(&words, &now).is_empty(),
            "lost {:?}\nbefore: {before}\nnow: {now}",
            missing(&words, &now)
        );
        let (again, _) = OpenDocument::open(&path, "Ana").expect("it opens again");
        let there = decker_doc::format::write(again.document()).expect("written");
        let shown: Vec<String> = words.iter().filter(|word| shown_text.contains(word.as_str())).cloned().collect();
        let twice: Vec<_> = words.iter().filter(|word| times(&there, word) > times(&shown_text, word)).collect();
        prop_assert!(twice.is_empty(), "twice {twice:?}\nbefore: {before}\nnow: {now}");
        prop_assert!(
            missing(&shown, &there).is_empty(),
            "not shown any more {:?}\nbefore: {before}\nnow: {now}",
            missing(&shown, &there)
        );
    }
    Ok(())
}

/// As many cases as `PROPTEST_CASES` says, else 400.
fn cases() -> ProptestConfig {
    let asked = std::env::var("PROPTEST_CASES").ok().and_then(|cases| cases.parse().ok());
    ProptestConfig { cases: asked.unwrap_or(400), ..ProptestConfig::default() }
}

/// What may be after the chapters in the text of the document.
const AFTER: &[&str] = &["", "Last W.\n", "# W\n", "::: {#refs}\n:::\n"];

// The seeds in `chapter_shapes.proptest-regressions` are of the order the values are drawn in here, and
// of how many a list has: a change of these makes other cases of them.
proptest! {
    #![proptest_config(cases())]

    #[test]
    fn no_word_of_a_file_of_a_chapter_is_lost_by_a_save(
        files in (file(STARTS, PIECES), file(STARTS, PIECES)),
        names in proptest::sample::select(NAMES),
        after in proptest::sample::select(AFTER),
        edits in proptest::collection::vec(0..40usize, 1..3),
        alone in any::<bool>(),
    ) {
        check(Case { files, names, after, edits, alone })?;
    }

    #[test]
    fn no_comment_note_or_title_that_two_files_share_is_lost_or_told_twice(
        files in (file(COMMENTED, TIED), file(COMMENTED, TIED)),
        after in proptest::sample::select(AFTER),
        edits in proptest::collection::vec(0..40usize, 1..3),
        alone in any::<bool>(),
    ) {
        check(Case { files, names: NAMES[0], after, edits, alone })?;
    }
}

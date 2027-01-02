//! What must hold whatever two people wrote from the same document: nothing either wrote is lost, refusing what is
//! received gives back what one had, and nothing changes where nobody did anything.
//!
//! Each person writes words nobody else has (`own12`, `their7`), among words that come back all the time: what is
//! lost is then seen, and paragraphs are still often alike or the same, which is where they are taken for one another.

use std::collections::BTreeSet;

use decker_doc::edit::{Decision, Editor, Scope, Stamp};
use decker_doc::{format, merge, review, Document, Merged};
use proptest::prelude::*;

/// A block of a document of these tests.
#[derive(Debug, Clone, PartialEq)]
enum Piece {
    /// A paragraph: its sentences, each a list of words.
    Paragraph(Vec<Vec<String>>),
    /// A table of three columns: its rows after the header.
    Table(Vec<[String; 3]>),
}

/// What one person does to a copy. The numbers say where, taken around when they are too large.
#[derive(Debug, Clone)]
enum Deed {
    /// Writes a word in the place of another.
    Word(usize, usize, usize),
    /// Adds a word before another.
    Insert(usize, usize, usize),
    /// Takes a word out.
    Cut(usize, usize, usize),
    /// Adds a sentence, or a row.
    Add(usize, usize),
    /// Takes a sentence, or a row, out.
    Drop(usize, usize),
    /// Adds a paragraph.
    AddPiece(usize),
    /// Takes a paragraph or a table out.
    DropPiece(usize),
    /// Puts a paragraph or a table somewhere else.
    Move(usize, usize),
    /// Comments the first word of a sentence, or of a row.
    Comment(usize, usize),
}

/// A word that comes back all the time.
fn word() -> impl Strategy<Value = String> {
    proptest::sample::select(vec!["the", "deep", "cold", "water", "moon", "pulls", "slowly", "10", "m"])
        .prop_map(str::to_string)
}

/// A paragraph of a few sentences, or a small table.
fn piece() -> impl Strategy<Value = Piece> {
    let sentence = proptest::collection::vec(word(), 1..8);
    prop_oneof![
        3 => proptest::collection::vec(sentence, 1..4).prop_map(Piece::Paragraph),
        1 => proptest::collection::vec([word(), word(), word()], 1..5).prop_map(Piece::Table),
    ]
}

/// A few deeds.
fn deeds() -> impl Strategy<Value = Vec<Deed>> {
    let at = || 0..12_usize;
    let deed = prop_oneof![
        3 => (at(), at(), at()).prop_map(|(a, b, c)| Deed::Word(a, b, c)),
        2 => (at(), at(), at()).prop_map(|(a, b, c)| Deed::Insert(a, b, c)),
        2 => (at(), at(), at()).prop_map(|(a, b, c)| Deed::Cut(a, b, c)),
        2 => (at(), at()).prop_map(|(a, b)| Deed::Add(a, b)),
        1 => (at(), at()).prop_map(|(a, b)| Deed::Drop(a, b)),
        1 => at().prop_map(Deed::AddPiece),
        1 => at().prop_map(Deed::DropPiece),
        1 => (at(), at()).prop_map(|(a, b)| Deed::Move(a, b)),
        1 => (at(), at()).prop_map(|(a, b)| Deed::Comment(a, b)),
    ];
    proptest::collection::vec(deed, 0..6)
}

/// A copy of a document, with who writes in it.
#[derive(Debug, Clone)]
struct Copy {
    /// Its blocks.
    pieces: Vec<Piece>,
    /// What each person's words start with.
    who: &'static str,
    /// How many words they wrote.
    written: usize,
    /// What their comments say.
    comments: Vec<String>,
}

impl Copy {
    /// A word nobody else has.
    fn new_word(&mut self) -> String {
        self.written += 1;
        format!("{}{}", self.who, self.written)
    }

    /// Does one deed.
    fn does(&mut self, deed: &Deed) {
        let count = self.pieces.len();
        if count == 0 && !matches!(deed, Deed::AddPiece(_)) {
            return;
        }
        let new = self.new_word();
        match *deed {
            Deed::Word(piece, line, word) => self.word(piece % count, line, word, |_| Some(new)),
            Deed::Insert(piece, line, word) => self.word(piece % count, line, word, |old| Some(format!("{new} {old}"))),
            Deed::Cut(piece, line, word) => self.word(piece % count, line, word, |_| None),
            Deed::Add(piece, line) => match &mut self.pieces[piece % count] {
                Piece::Paragraph(sentences) => {
                    sentences.insert(line % (sentences.len() + 1), vec![new, "falls".into()])
                }
                Piece::Table(rows) => rows.insert(line % (rows.len() + 1), [new, "2".into(), "km".into()]),
            },
            Deed::Drop(piece, line) => match &mut self.pieces[piece % count] {
                Piece::Paragraph(sentences) if sentences.len() > 1 => drop(sentences.remove(line % sentences.len())),
                Piece::Table(rows) if rows.len() > 1 => drop(rows.remove(line % rows.len())),
                _ => {}
            },
            Deed::AddPiece(at) => {
                self.pieces.insert(at % (count + 1), Piece::Paragraph(vec![vec![new, "rises".into()]]))
            }
            Deed::DropPiece(at) => drop(self.pieces.remove(at % count)),
            Deed::Move(from, to) => {
                let piece = self.pieces.remove(from % count);
                self.pieces.insert(to % count, piece);
            }
            Deed::Comment(piece, line) => {
                let id = format!("{}-{}", self.who, self.comments.len() + 1);
                self.comments.push(new);
                self.word(piece % count, line, 0, |old| Some(format!("[{old}]{{.comment id=\"{id}\"}}")));
            }
        }
    }

    /// Changes one word, or takes it out when `change` gives none. A comment stays on its word.
    fn word(&mut self, piece: usize, line: usize, word: usize, change: impl FnOnce(&str) -> Option<String>) {
        match &mut self.pieces[piece] {
            Piece::Paragraph(sentences) => {
                let line = line % sentences.len();
                let word = word % sentences[line].len();
                if sentences[line][word].contains(".comment") {
                    return;
                }
                match change(&sentences[line][word]) {
                    Some(new) => sentences[line][word] = new,
                    None if sentences[line].len() > 1 => drop(sentences[line].remove(word)),
                    None => {}
                }
            }
            Piece::Table(rows) => {
                let line = line % rows.len();
                let cell = &mut rows[line][word % 3];
                if let Some(new) = Some(&*cell).filter(|cell| !cell.contains(".comment")).and_then(|cell| change(cell))
                {
                    *cell = new;
                }
            }
        }
    }

    /// The document, read from its text.
    fn document(&self) -> Document {
        let mut text = String::new();
        for (at, comment) in self.comments.iter().enumerate() {
            let head = if at == 0 { "+++\n" } else { "" };
            text.push_str(&format!("{head}[[comments]]\nid = {}\ntext = \"{comment}\"\n", at + 1));
        }
        if !self.comments.is_empty() {
            text.push_str("+++\n\n");
        }
        for piece in &self.pieces {
            match piece {
                Piece::Paragraph(sentences) => {
                    let sentences: Vec<String> =
                        sentences.iter().map(|words| format!("It {}.", words.join(" "))).collect();
                    text.push_str(&sentences.join(" "));
                }
                Piece::Table(rows) => {
                    text.push_str("| Name | Size | Unit |\n|---|---|---|\n");
                    let rows: Vec<String> = rows.iter().map(|row| format!("| {} |", row.join(" | "))).collect();
                    text.push_str(&rows.join("\n"));
                }
            }
            text.push_str("\n\n");
        }
        read(&text.replace(&format!("id=\"{}-", self.who), "id=\""))
    }
}

/// A document from its text.
fn read(text: &str) -> Document {
    format::read(text, &BTreeSet::new()).expect("a document")
}

/// A document as a person wrote it from these pieces.
fn copy(base: &[Piece], who: &'static str, deeds: &[Deed]) -> Document {
    let mut copy = Copy { pieces: base.to_vec(), who, written: 0, comments: Vec::new() };
    deeds.iter().for_each(|deed| copy.does(deed));
    copy.document()
}

/// The text of a document, without its header.
fn text(document: &Document) -> String {
    let text = format::write(document).expect("written");
    text.strip_prefix("+++\n").and_then(|rest| rest.split_once("+++\n")).map_or(text.clone(), |(_, body)| body.into())
}

/// The lines of a text, in an order that does not depend on where they stand.
fn sorted(document: &Document) -> Vec<String> {
    let mut lines: Vec<String> = text(document).lines().map(str::to_string).collect();
    lines.sort();
    lines
}

/// Blocks no two of which hold the same: where a line is there twice, git and decker may each take another one.
fn told_apart(mut pieces: Vec<Piece>) -> Vec<Piece> {
    let mut count = 0;
    let mut next = || {
        count += 1;
        format!("b{count}")
    };
    for piece in &mut pieces {
        match piece {
            Piece::Paragraph(sentences) => sentences.iter_mut().for_each(|words| words[0] = next()),
            Piece::Table(rows) => rows.iter_mut().for_each(|row| row[0] = next()),
        }
    }
    pieces
}

/// The words of a document that somebody has written, comments included.
fn written(document: &Document, who: &str) -> BTreeSet<String> {
    let all = format::write(document).expect("written");
    let words = all.split(|letter: char| !letter.is_alphanumeric());
    words.filter(|word| word.starts_with(who) && word.len() > who.len()).map(str::to_string).collect()
}

/// Our copy with theirs received in it.
fn received(base: &Document, ours: &Document, theirs: &Document) -> Merged {
    merge(base, ours, theirs, &Stamp { author: "Ben".into(), date: "2026-12-27T10:00:00Z".into() })
}

/// The document once every change is decided.
fn decided(merged: &Merged, decision: Decision) -> Document {
    let mut document = merged.document.clone();
    Editor::new(&mut document, Stamp::default()).decide(&Scope::All, decision).expect("decided");
    document
}

/// The comments that have a passage.
fn placed(document: &Document) -> BTreeSet<String> {
    let comments = review(document).comments.into_iter().filter(|comment| comment.span.is_some());
    comments.map(|comment| comment.comment.note.text).collect()
}

/// What the `git` program makes of three texts; `None` when it finds a conflict.
fn as_git(base: &Document, ours: &Document, theirs: &Document) -> Option<Document> {
    let folder = tempfile::tempdir().expect("a folder");
    let files = [("ours", ours), ("base", base), ("theirs", theirs)].map(|(name, document)| {
        let file = folder.path().join(name);
        std::fs::write(&file, format::write(document).expect("written")).expect("saved");
        file
    });
    let merged = std::process::Command::new("git").args(["merge-file", "-p"]).args(&files).output().expect("git runs");
    merged.status.success().then(|| read(&String::from_utf8(merged.stdout).expect("a text")))
}

/// Every word of a document, as many times as it is there.
fn words(document: &Document) -> Vec<String> {
    let mut words: Vec<String> = text(document).split_whitespace().map(str::to_string).collect();
    words.sort();
    words
}

/// The lines of a document that are not in the base, each with the lines of the base it stands between.
fn added<'a>(base: &str, copy: &'a str) -> Vec<(&'a str, [Option<&'a str>; 2])> {
    let lines: Vec<&str> = copy.lines().filter(|line| !line.is_empty()).collect();
    let is_old = |line: &&&str| base.lines().any(|old| old == **line);
    let new = lines.iter().enumerate().filter(|(_, line)| !is_old(line));
    new.map(|(at, line)| {
        let before = lines[..at].iter().rev().find(is_old).copied();
        (*line, [before, lines[at..].iter().find(is_old).copied()])
    })
    .collect()
}

/// The words of what git joined, with each line that both wrote letter for letter at the same place there once, where
/// `merged` has it once.
///
/// decker takes such a line for one addition, always. git does too when nothing beside it changed, but it compares
/// stretches of lines: when one of them also changed the line before, the stretches are not the same, and it writes
/// both. Only such a line is forgiven, and once for each time both wrote it: any other word must be there as many
/// times as git has it.
fn words_of_git(
    base: &Document,
    ours: &Document,
    theirs: &Document,
    as_git: &Document,
    merged: &Document,
) -> Vec<String> {
    let (base, ours, theirs) = (text(base), text(ours), text(theirs));
    let times = |document: &Document, line: &str| text(document).lines().filter(|one| *one == line).count();
    let mut theirs = added(&base, &theirs);
    let mut words = words(as_git);
    let mut forgiven: Vec<&str> = Vec::new();
    for (line, [before, after]) in added(&base, &ours) {
        // One side is enough: the line on the other side may be the one that changed.
        let same = theirs.iter().position(|(their, [b, a])| *their == line && (*b == before || *a == after));
        let Some(same) = same else { continue };
        theirs.remove(same);
        let already = forgiven.iter().filter(|one| **one == line).count();
        if times(as_git, line) > times(merged, line) + already {
            forgiven.push(line);
            for word in line.split_whitespace() {
                words.remove(words.iter().position(|one| one == word).expect("git has the line"));
            }
        }
    }
    words
}

/// Checks that decker joins what git joins: without a choice, and with the same words.
fn joined_as_git_does(before: &Document, ours: &Document, theirs: &Document) -> Result<(), TestCaseError> {
    if let Some(as_git) = as_git(before, ours, theirs) {
        let merged = received(before, ours, theirs);
        prop_assert_eq!(merged.conflicts, 0, "{}", text(&merged.document));
        let accepted = decided(&merged, Decision::Accept);
        prop_assert_eq!(words(&accepted), words_of_git(before, ours, theirs, &as_git, &accepted));
    }
    Ok(())
}

/// A document with its comments deleted.
fn uncommented(document: &Document) -> Document {
    let mut document = document.clone();
    for id in document.comments.iter().map(|comment| comment.id).collect::<Vec<_>>() {
        Editor::new(&mut document, Stamp::default()).remove_comment(id).expect("removed");
    }
    document
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    #[test]
    fn where_only_one_wrote_their_copy_is_the_answer(
        base in proptest::collection::vec(piece(), 0..6), deeds in deeds()
    ) {
        let (before, after) = (copy(&base, "own", &[]), copy(&base, "own", &deeds));
        for (ours, theirs) in [(&before, &after), (&after, &before), (&after, &after)] {
            let merged = received(&before, ours, theirs);
            prop_assert_eq!(text(&decided(&merged, Decision::Accept)), text(&after));
            prop_assert_eq!(merged.conflicts, 0);
        }
        prop_assert!(review(&received(&before, &after, &before).document).changes.is_empty());
    }

    #[test]
    fn nothing_either_wrote_is_gone_and_refusing_all_gives_ours_back(
        base in proptest::collection::vec(piece(), 0..6), ours in deeds(), theirs in deeds()
    ) {
        let (before, ours, theirs) = (copy(&base, "", &[]), copy(&base, "own", &ours), copy(&base, "their", &theirs));
        let merged = received(&before, &ours, &theirs);
        prop_assert_eq!(written(&merged.document, "own"), written(&ours, "own"));
        prop_assert_eq!(written(&merged.document, "their"), written(&theirs, "their"));
        let all: BTreeSet<String> = placed(&ours).union(&placed(&theirs)).cloned().collect();
        prop_assert_eq!(placed(&merged.document), all);
        // Their comments stay: they change no word.
        let (refused, alone) = (uncommented(&decided(&merged, Decision::Reject)), uncommented(&ours));
        prop_assert_eq!(sorted(&refused), sorted(&alone));
        if merged.moved.is_empty() {
            prop_assert_eq!(text(&refused), text(&alone));
        }
        if merged.conflicts == 0 {
            // Accepted, the words of both stay.
            let accepted = decided(&merged, Decision::Accept);
            prop_assert_eq!(written(&accepted, "own"), written(&ours, "own"));
            prop_assert_eq!(written(&accepted, "their"), written(&theirs, "their"));
        }
    }

    #[test]
    fn what_they_tracked_keeps_its_name_and_receiving_again_changes_nothing(
        base in proptest::collection::vec(piece(), 0..6), ours in deeds(), theirs in deeds()
    ) {
        let (before, ours, theirs) = (copy(&base, "", &[]), copy(&base, "own", &ours), copy(&base, "their", &theirs));
        // They worked with the tracking on: their copy shows what they did, under their own name.
        let tracked = decker_doc::diff(&before, &theirs, &Stamp { author: "Cleo".into(), date: String::new() });
        let merged = received(&before, &ours, &tracked);
        prop_assert_eq!(written(&merged.document, "own"), written(&ours, "own"));
        prop_assert_eq!(written(&merged.document, "their"), written(&theirs, "their"));

        // Their version is now the one both have, and nobody did anything since.
        let merged = received(&before, &ours, &theirs);
        let again = received(&theirs, &merged.document, &theirs);
        prop_assert_eq!(text(&again.document), text(&merged.document));
        prop_assert_eq!(again.conflicts, 0);
    }

    #[test]
    fn what_git_joins_without_a_conflict_is_joined_too(
        base in proptest::collection::vec(piece(), 1..6).prop_map(told_apart), ours in deeds(), theirs in deeds()
    ) {
        // A comment is a mark in the text that git takes for a word changed, and a paragraph moved is for git one
        // removed and one written: it brings it back when the other removed it.
        let still = |deeds: &[Deed]| {
            let deeds = deeds.iter().filter(|deed| !matches!(deed, Deed::Comment(..) | Deed::Move(..)));
            deeds.cloned().collect::<Vec<_>>()
        };
        let (before, ours, theirs) =
            (copy(&base, "", &[]), copy(&base, "own", &still(&ours)), copy(&base, "their", &still(&theirs)));
        joined_as_git_does(&before, &ours, &theirs)?;
    }
}

/// Found at random: each adds a paragraph after the first one and takes out its only word of their own, so that both
/// wrote "It rises." there. git keeps one of the two, unless the line before changed as well.
#[test]
fn a_paragraph_both_wrote_at_the_same_place_is_there_once_even_where_git_writes_it_twice() {
    let base = read("It b1. It b2. It b3 the.\n\nIt b4.\n");
    let ours = read("It b1. It b2. It b3 the.\n\nIt rises.\n\nIt b4.\n");
    let theirs = read("It b1. It b2. It the.\n\nIt rises.\n\nIt b4.\n");
    let rises = |document: &Document| text(document).matches("It rises.").count();

    assert_eq!(rises(&as_git(&base, &ours, &ours).expect("joined")), 1);
    assert_eq!(rises(&as_git(&base, &ours, &theirs).expect("joined")), 2, "the case is still the one found");
    assert_eq!(text(&decided(&received(&base, &ours, &theirs), Decision::Accept)), text(&theirs));
    joined_as_git_does(&base, &ours, &theirs).expect("the law holds");
}

/// The words alone do not make two additions one: each stands where its author put it, and one written twice by one of
/// them is there twice.
#[test]
fn the_same_paragraph_at_two_places_or_twice_is_kept_each_time() {
    let base = read("It b1.\n\nIt b2.\n\nIt b3.\n");
    let first = read("It b1.\n\nIt rises.\n\nIt b2.\n\nIt b3.\n");
    let second = read("It b1.\n\nIt b2.\n\nIt rises.\n\nIt b3.\n");
    let twice = read("It b1.\n\nIt rises.\n\nIt rises.\n\nIt b2.\n\nIt b3.\n");
    for (ours, theirs) in [(&first, &second), (&second, &first), (&first, &twice), (&twice, &first)] {
        let accepted = text(&decided(&received(&base, ours, theirs), Decision::Accept));
        assert_eq!(accepted.matches("It rises.").count(), 2, "{accepted}");
    }
}

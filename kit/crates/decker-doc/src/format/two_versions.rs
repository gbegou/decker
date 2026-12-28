//! A text in which `git merge` left two versions of some lines, between marks:
//!
//! ```text
//! <<<<<<< HEAD
//! The tank is deep.
//! =======
//! The tank is long.
//! >>>>>>> ben
//! ```
//!
//! Read as they are, the marks and both versions would be printed. Each side is a whole document instead, ours and
//! theirs: they are merged as those of two co-authors are, and what theirs changes waits as tracked changes.
//!
//! The marks in a listing may be what the document is about: they stay, and are told.

use std::collections::BTreeSet;

use super::{read_marked, FormatError};
use crate::edit::Stamp;
use crate::{Diagnostic, Document, Metadata, Place};

/// The starts of the lines git puts in: ours, what both had (in some settings of git), theirs, the end.
const MARKS: [&str; 4] = ["<<<<<<<", "|||||||", "=======", ">>>>>>>"];

/// The two versions of a text, each whole.
#[derive(Debug, Default, PartialEq, Eq)]
struct Sides {
    /// The text with ours in each place.
    ours: String,
    /// What both had, where git says it in each place.
    base: Option<String>,
    /// The text with theirs.
    theirs: String,
    /// What git calls theirs: a branch, a commit.
    name: String,
    /// The lines the places start at, counted from 1.
    places: Vec<usize>,
}

/// Which mark a line is, if it is one: `=======` alone, the others alone or with a name after a space.
fn mark(line: &str) -> Option<usize> {
    let line = line.trim_end();
    let rank = MARKS.iter().position(|mark| line.starts_with(mark))?;
    let rest = &line[MARKS[rank].len()..];
    (rest.is_empty() || (rank != 2 && rest.starts_with(' '))).then_some(rank)
}

/// The place that starts at a line: the ranks of its other marks, from the second. `None` when the marks do not
/// follow one another as git writes them.
fn place(lines: &[&str], start: usize) -> Option<(Option<usize>, usize, usize)> {
    let mut found = [None; 4];
    for (rank, line) in lines.iter().enumerate().skip(start + 1) {
        match mark(line) {
            None => {}
            Some(1) if found == [None; 4] => found[1] = Some(rank),
            Some(2) if found[2].is_none() => found[2] = Some(rank),
            Some(3) => return found[2].map(|middle| (found[1], middle, rank)),
            Some(_) => return None,
        }
    }
    None
}

/// Whether a line opens or closes a listing.
fn is_fence(line: &str) -> bool {
    let line = line.trim_start();
    line.starts_with("```") || line.starts_with("~~~")
}

/// The two versions of a text; and the lines of the places that are in a listing. `None` when git left none out of
/// the listings.
fn sides(text: &str) -> (Option<Sides>, Vec<usize>) {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let (mut sides, mut base) = (Sides::default(), Some(String::new()));
    let mut listed = Vec::new();
    let (mut at, mut in_listing) = (0, false);
    while at < lines.len() {
        let line = lines[at];
        let found = if mark(line) == Some(0) { place(&lines, at) } else { None };
        match found {
            Some((_, _, end)) if in_listing => {
                listed.push(at + 1);
                for line in &lines[at..=end] {
                    sides.both(&mut base, line);
                }
                at = end;
            }
            Some((old, middle, end)) => {
                sides.places.push(at + 1);
                sides.ours.extend(lines[at + 1..old.unwrap_or(middle)].iter().copied());
                sides.theirs.extend(lines[middle + 1..end].iter().copied());
                base = base.zip(old).map(|(text, old)| text + &lines[old + 1..middle].concat());
                sides.name = lines[end].trim_start_matches('>').trim().to_string();
                at = end;
            }
            None => {
                in_listing ^= is_fence(line);
                sides.both(&mut base, line);
            }
        }
        at += 1;
    }
    sides.base = base;
    ((!sides.places.is_empty()).then_some(sides), listed)
}

impl Sides {
    /// Adds a line that all have.
    fn both(&mut self, base: &mut Option<String>, line: &str) {
        self.ours.push_str(line);
        self.theirs.push_str(line);
        if let Some(base) = base {
            base.push_str(line);
        }
    }
}

/// The lines where a text has two versions of something, counted from 1: for a file that is not a document. Empty
/// for one git joined, or that git never saw.
///
/// ```
/// let text = "a = 1\n<<<<<<< HEAD\nb = 2\n=======\nb = 3\n>>>>>>> ben\n";
/// assert_eq!(decker_doc::format::two_versions(text), [2]);
/// ```
pub fn two_versions(text: &str) -> Vec<usize> {
    if !text.contains(MARKS[0]) {
        return Vec::new();
    }
    let (sides, listed) = sides(text);
    sides.map(|sides| sides.places).unwrap_or(listed)
}

/// Reads a document in whose text git may have left two versions of some lines.
pub(super) fn read(source: &str, acronyms: &BTreeSet<String>) -> Result<Document, FormatError> {
    let one = |text: &str| read_marked(text, acronyms, &BTreeSet::new());
    if !source.contains(MARKS[0]) {
        return one(source);
    }
    let (sides, listed) = sides(source);
    let mut document = match &sides {
        None => one(source)?,
        Some(sides) => joined(sides, one)?,
    };
    if let Some(line) = listed.first() {
        let message =
            format!("A listing has the marks git leaves between two versions of the same lines (line {line}).");
        document.put_right.push(
            Diagnostic::warning("git.in_listing", Place::Document, message)
                .with_hint("If you didn't write them, keep one version and delete the marks."),
        );
    }
    Ok(document)
}

/// Ours with what theirs changes as tracked changes.
fn joined(sides: &Sides, one: impl Fn(&str) -> Result<Document, FormatError>) -> Result<Document, FormatError> {
    let (ours, theirs) = (one(&sides.ours)?, one(&sides.theirs)?);
    let base = match &sides.base {
        Some(base) => one(base)?,
        // What both had is not known. Where the two differ in the text, theirs is a change to ours; a field of the
        // title block cannot be marked: with nothing as its base, both changed it, and the person chooses.
        None => {
            let mut base = ours.clone();
            base.meta = Metadata::default();
            base
        }
    };
    let author = if sides.name.is_empty() { "git" } else { &sides.name };
    let merged = crate::merge(&base, &ours, &theirs, &Stamp { author: author.to_string(), date: String::new() });
    let mut document = merged.document;
    let places = sides.places.len();
    let message = format!(
        "git left two versions of the same lines in {places} place{} of the document.",
        if places == 1 { "" } else { "s" }
    );
    document.put_right = ours.put_right;
    document.put_right.push(Diagnostic::error("git.two_versions", Place::Document, message).with_hint(format!(
        "Yours is used, and the one of \"{author}\" shows as tracked changes. Accept or reject them, then save."
    )));
    Ok(document)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::{Command, Decision, Editor, Scope};
    use crate::format::write;

    /// Reads a text.
    fn read(text: &str) -> Document {
        super::read(text, &BTreeSet::new()).expect("a document")
    }

    /// The text once every change is decided.
    fn decided(document: &Document, decision: Decision) -> String {
        let mut document = document.clone();
        Editor::new(&mut document, Stamp::default())
            .run(Command::Decide { scope: Scope::All, decision })
            .expect("decided");
        write(&document).expect("written")
    }

    const TWO: &str =
        "Before.\n\n<<<<<<< HEAD\nThe tank is deep.\n=======\nThe tank is long.\n\nIt leaks.\n>>>>>>> ben\n\nAfter.\n";

    #[test]
    fn two_versions_left_by_git_are_ours_with_theirs_as_tracked_changes() {
        let document = read(TWO);
        assert_eq!(decided(&document, Decision::Reject), "Before.\n\nThe tank is deep.\n\nAfter.\n");
        assert_eq!(decided(&document, Decision::Accept), "Before.\n\nThe tank is long.\n\nIt leaks.\n\nAfter.\n");
        let written = write(&document).expect("written");
        assert!(MARKS.iter().all(|mark| !written.contains(mark)), "{written}");
        assert!(written.contains("author=\"ben\""), "{written}");
        assert_eq!(document.put_right[0].code, "git.two_versions");
    }

    #[test]
    fn two_titles_wait_for_a_choice_and_what_both_had_is_used_when_git_says_it() {
        let text = "+++\n<<<<<<< HEAD\ntitle = \"Deep\"\n=======\ntitle = \"Long\"\n>>>>>>> ben\n+++\n\nText.\n";
        let document = read(text);
        assert_eq!((document.meta.title.to_plain().as_str(), document.differences.len()), ("Deep", 1));
        let known = "<<<<<<< HEAD\nIt is deep. It leaks a lot.\n||||||| 1a2b\nIt is deep. It leaks.\n=======\n\
                     It is very deep. It leaks.\n>>>>>>> ben\n";
        assert_eq!(decided(&read(known), Decision::Accept), "It is very deep.\nIt leaks a lot.\n");
    }

    #[test]
    fn marks_in_a_listing_or_out_of_order_are_text() {
        let listing = "```\n<<<<<<< HEAD\na\n=======\nb\n>>>>>>> ben\n```\n";
        let document = read(listing);
        assert_eq!(write(&document).expect("written"), listing);
        assert_eq!(document.put_right[0].code, "git.in_listing");
        let plain = read("<<<<<<< not a mark\n\nWords.\n");
        assert!(plain.put_right.is_empty() && plain.blocks().len() == 2);
        assert_eq!(two_versions(TWO), [3]);
    }
}

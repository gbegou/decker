//! Where the source of a document is cut, and the way back from a part to the whole.
//!
//! The writer notes where in the source each chapter starts ([`Written::chapters`]). A part holds
//! one or, when they are short, several. Its source is
//!
//! 1. the start of the source of the document, which brings the template and the layout;
//! 2. the rules in force where it starts (the pages of the main matter, the letters of the
//!    appendices), without what they count: the counts are in the table;
//! 3. its own stretch of the source, as it is.

use std::collections::HashSet;
use std::ops::Range;

use decker_doc::{BlockKind, Document, Raw};

use super::apart::{names, starts_again, Apart};
use crate::engine::Diagnostic;
use crate::write::{Options, Written};

/// The rules that hold to the end of the document once written, each with the function of the
/// template that says it is in force.
const IN_FORCE: [(&str, &str); 2] =
    [("#show: decker.main-matter", "decker.in-main-matter"), ("#show: decker.appendices", "decker.among-appendices")];

/// What the start of the source says when decker prints the title block, and what is written in
/// its place in the parts after the first.
const TITLE_BLOCK: (&str, &str) = ("own-template: false", "own-template: true");

/// What raw Typst may hold that acts on what comes after it, in other chapters too.
const REACHES_FURTHER: [&str; 5] = ["#set page", "#include", "counter(page)", "pagebreak", ASKS];

/// What does so only in a block whose rules hold from there on.
const FROM_HERE: [&str; 4] = ["#set", "#show", "#let", "#import"];

/// The call that asks for whole elements: a part is told of those of the others without their
/// words.
const ASKS: &str = "query(";

/// What the source says of a part that prints a list of the titles or the captions of the others.
const LISTS: &str = "decker.listing(";

/// What it says of one that prints the title of the chapter in a running head.
const RUNNING_TITLE: &str = "(field: \"heading\"";

/// What it says of a reference that prints the title of a section. The label follows.
const TITLE_OF: &str = "decker.title-of(";

/// The titles and captions of other parts that a part prints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Titles {
    /// It prints none: it need not wait for the others.
    None,
    /// The titles of the chapters, in running heads.
    Chapters,
    /// Any of them, in a list.
    All,
}

/// A part of the source of a document.
#[derive(Debug, Clone)]
pub(super) struct Cut {
    /// The number it is known by from one key to the next: that of its first block.
    pub(super) key: u64,
    /// Its source.
    pub(super) text: String,
    /// Its first page is page 1 of the main matter.
    pub(super) restarts: bool,
    /// The titles and captions of other parts that it prints.
    pub(super) titles: Titles,
    /// The labels of the sections whose title its references print.
    pub(super) titles_of: HashSet<String>,
    /// All that may be a label in its own stretch: those it names are among them.
    pub(super) names: HashSet<String>,
    /// The numbers of a chapter start again with it.
    pub(super) again: bool,
    /// Its stretches that are in the source of the document, each with where it starts there.
    from: Vec<(Range<usize>, usize)>,
}

impl Cut {
    /// Where a place of the part is in the source of the document. `None` for a rule written for
    /// the part.
    pub(super) fn whole(&self, at: usize) -> Option<usize> {
        self.from.iter().find(|(range, _)| range.contains(&at)).map(|(range, whole)| at - range.start + whole)
    }

    /// Its own stretch of the source of the document.
    pub(super) fn own(&self) -> Range<usize> {
        // It is the last thing a part holds.
        self.from.last().map_or(0..0, |(range, whole)| *whole..whole + range.len())
    }

    /// What Typst says of the part, placed in the source of the document.
    pub(super) fn in_whole(&self, said: Diagnostic) -> Diagnostic {
        let place = |range: &Range<usize>| {
            let start = self.whole(range.start)?;
            Some(start..start + range.len())
        };
        Diagnostic { source: said.source.as_ref().and_then(place), ..said }
    }
}

/// Whether the parts of a document are independent but for their numbers: not when a template or
/// a piece of Typst of the document's own may say otherwise.
pub(crate) fn can_be_cut(document: &Document, options: &Options) -> bool {
    let has = |raw: &Raw, words: &[&str]| words.iter().any(|word| raw.typst.contains(word));
    let reaches = |raw: &Raw| has(raw, &REACHES_FURTHER) || raw.from_here && has(raw, &FROM_HERE);
    let raw = document.blocks().iter().any(|block| matches!(&block.kind, BlockKind::Raw(raw) if reaches(raw)));
    // What a function of a module does to the pages is done where it is called.
    let modules = [&options.definitions, &options.notations];
    let notation_files = options.notation_files.iter().map(|(_, text)| text);
    let counts = modules
        .into_iter()
        .flatten()
        .chain(notation_files)
        .any(|text| ["counter(page)", ASKS].iter().any(|word| text.contains(word)));
    options.template.is_none() && !raw && !counts
}

/// How a document is cut.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Cutting {
    /// Each chapter starts on a page on the right.
    pub(crate) odd: bool,
    /// The least length of the source of a part, in bytes: shorter chapters go together. Each part
    /// has a table of its own to make, and is asked whether the table still suits it.
    pub(crate) shortest: usize,
    /// The numbers wait to be updated: the parts that were not edited are left as they are.
    pub(crate) hold: bool,
    /// Whose numbers start again in each chapter.
    pub(crate) apart: Apart,
}

/// Where the parts of a document start, with the number each is known by. `known` says whether a
/// number was that of a part a moment ago: such a part stays one until it is half too short, or a
/// letter could move every cut after it.
fn starts(written: &Written, shortest: usize, known: impl Fn(u64) -> bool) -> Vec<(usize, u64)> {
    let mut starts = vec![(0, 0)];
    for (rank, start) in written.chapters.iter().copied().enumerate() {
        let next = written.chapters.get(rank + 1).copied().unwrap_or(written.source.len());
        let first = written.blocks.partition_point(|(range, _)| range.start < start);
        let first = written.blocks.get(first).filter(|(range, _)| range.start < next);
        // The lists decker adds at the end are not blocks.
        let after = (written.chapters.len() - rank) as u64;
        let key = first.map_or(u64::MAX - after, |(_, id)| id.0);
        let length = start - starts.last().map_or(0, |(start, _)| *start);
        if length >= if known(key) { shortest / 2 } else { shortest } {
            starts.push((start, key));
        }
    }
    starts
}

/// Cuts the source of a document where some of its chapters start.
pub(super) fn cut(written: &Written, cutting: Cutting, known: impl Fn(u64) -> bool) -> Vec<Cut> {
    let source = written.source.as_str();
    let start_of_all = &source[..written.start];
    let starts = starts(written, cutting.shortest, known);
    let mut cuts = Vec::new();
    let mut force = String::new();
    for (rank, (start, key)) in starts.iter().copied().enumerate() {
        let end = starts.get(rank + 1).map_or(source.len(), |(next, _)| *next);
        let own = &source[start..end];
        let names =
            if cutting.apart.any() { names(own).into_iter().map(String::from).collect() } else { HashSet::new() };
        cuts.push(if rank == 0 {
            let (titles, from) = (prints_titles(own), vec![(0..own.len(), 0)]);
            let titles_of = titles_of(own);
            Cut { key, text: own.to_string(), restarts: false, titles, titles_of, names, again: false, from }
        } else {
            // What is written before the first block acts on the first page.
            let first = written.blocks.partition_point(|(range, _)| range.start < start);
            let head = written.blocks.get(first).map_or(end, |(range, _)| range.start.min(end));
            let restarts = has_rule(&source[start..head], IN_FORCE[0].0);
            let again = starts_again(&source[head..end]);
            Cut { names, restarts, again, ..part(key, start_of_all, &force, (own, start)) }
        });
        // The rules hold in the parts after this one, wherever they are in it.
        for (rule, in_force) in IN_FORCE {
            if has_rule(own, rule) {
                force.push_str(&format!("#show: {in_force}\n"));
            }
        }
    }
    cuts
}

/// The titles of others that the source of a part prints.
fn prints_titles(text: &str) -> Titles {
    if text.contains(LISTS) {
        Titles::All
    } else if text.contains(RUNNING_TITLE) {
        Titles::Chapters
    } else {
        Titles::None
    }
}

/// The labels whose title the references in a stretch of the source print: "Read *The tank* next."
fn titles_of(source: &str) -> HashSet<String> {
    let after = source.match_indices(TITLE_OF).map(|(at, found)| &source[at + found.len()..]);
    // A label is written `<sec:one>`, or `label("…")` when it has letters that the first cannot have (`source/value.rs`).
    let label = |rest: &str| match rest.strip_prefix('<') {
        Some(rest) => rest.split_once('>').map(|(label, _)| label.to_string()),
        None => {
            let quoted = rest.strip_prefix("label(\"")?.split_once("\")")?.0;
            Some(quoted.replace("\\\"", "\"").replace("\\\\", "\\"))
        }
    };
    after.filter_map(label).collect()
}

/// Whether a rule is written in a stretch of the source: at the start of a line, where no text of
/// the document can put one.
fn has_rule(source: &str, rule: &str) -> bool {
    source.match_indices(rule).any(|(at, _)| at == 0 || source[..at].ends_with('\n'))
}

/// A part after the first. `own` is its stretch of the source, with where it starts.
fn part(key: u64, start: &str, force: &str, own: (&str, usize)) -> Cut {
    let (said, instead) = TITLE_BLOCK;
    let (before, after) = start.rsplit_once(said).unwrap_or((start, ""));
    let mut text = String::with_capacity(start.len() + force.len() + own.0.len());
    let mut from = Vec::new();
    let mut add = |text: &mut String, piece: &str, whole: Option<usize>| {
        let at = text.len();
        text.push_str(piece);
        from.extend(whole.map(|whole| (at..at + piece.len(), whole)));
    };
    add(&mut text, before, Some(0));
    if before.len() < start.len() {
        add(&mut text, instead, None);
        add(&mut text, after, Some(before.len() + said.len()));
    }
    add(&mut text, force, None);
    add(&mut text, own.0, Some(own.1));
    let titles = prints_titles(&text);
    let titles_of = titles_of(own.0);
    Cut { key, text, restarts: false, titles, titles_of, names: HashSet::new(), again: false, from }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How the tests cut: into parts of this length at least.
    fn cutting(shortest: usize) -> Cutting {
        Cutting { odd: false, shortest, hold: false, apart: Apart { equations: false, figures: false } }
    }

    use crate::write::write;

    /// The source of chapters of these lengths, about, after a title and a line.
    fn chapters(lengths: &[usize]) -> Written {
        let mut text = String::from("+++\ntitle = \"T\"\n[layout.headings]\nchapters = true\n+++\n\nBefore.\n\n");
        for (rank, length) in lengths.iter().enumerate() {
            text.push_str(&format!("# Chapter {rank}\n\n{}\n\n", "w".repeat(*length)));
        }
        let document = decker_doc::format::read(&text, &Default::default()).expect("a document");
        write(&document, &Options::default())
    }

    #[test]
    fn a_place_of_a_part_leads_to_the_same_words_in_the_whole() {
        let written = chapters(&[10, 20, 30]);
        let cuts = cut(&written, cutting(0), |_| false);
        assert_eq!(cuts.len(), 4);
        for cut in &cuts {
            let words = cut.text.find("www").or(cut.text.find("Before")).expect("its words");
            let whole = cut.whole(words).expect("they are the document's");
            assert_eq!(cut.text[words..words + 3], written.source[whole..whole + 3]);
        }
        // What is only in a part leads nowhere.
        let instead = cuts[1].text.find(TITLE_BLOCK.1).expect("no title block");
        assert_eq!(cuts[1].whole(instead), None);
    }

    #[test]
    fn short_chapters_go_together_and_a_cut_stays_where_it_was() {
        let keys = |lengths: &[usize], known: &[u64]| -> Vec<u64> {
            cut(&chapters(lengths), cutting(3000), |key| known.contains(&key)).iter().map(|cut| cut.key).collect()
        };
        let first = keys(&[4000, 4000, 1000, 4000], &[]);
        assert_eq!(first.len(), 3, "the third goes with the second: {first:?}");
        // A chapter that gets shorter keeps its part until it is half too short.
        let shorter = [4000, 1500, 300, 4000];
        assert_eq!(keys(&shorter, &first), first);
        assert_ne!(keys(&shorter, &[]), first);
        assert_ne!(keys(&[4000, 500, 300, 4000], &first), first);
    }

    #[test]
    fn a_text_that_looks_like_a_rule_is_not_one() {
        assert!(has_rule("a\n#show: decker.appendices.with()\n", IN_FORCE[1].0));
        assert!(!has_rule("a \\#show: decker.appendices", IN_FORCE[1].0));
    }
}

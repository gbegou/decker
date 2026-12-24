//! Where the source of a document is cut, and the way back from a part to the whole.
//!
//! The writer notes where in the source each chapter starts ([`Written::chapters`]). A part is
//!
//! 1. the start of the source of the document, which brings the template and the layout;
//! 2. the rules in force where it starts (the pages of the main matter, the letters of the
//!    appendices), without what they count: the counts are in the table;
//! 3. its own stretch of the source, as it is.

use std::ops::Range;

use decker_doc::{BlockKind, Document};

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
const REACHES_FURTHER: [&str; 7] = ["#set", "#show", "#let", "#import", "#include", "counter(page)", "pagebreak"];

/// A part of the source of a document.
#[derive(Debug, Clone)]
pub(super) struct Cut {
    /// The number it is known by from one key to the next: that of its first block.
    pub(super) key: u64,
    /// Its source.
    pub(super) text: String,
    /// The pages count from 1 in it.
    pub(super) restarts: bool,
    /// Its stretches that are in the source of the document, each with where it starts there.
    from: Vec<(Range<usize>, usize)>,
}

impl Cut {
    /// Where a place of the part is in the source of the document. `None` for a rule written for
    /// the part.
    pub(super) fn whole(&self, at: usize) -> Option<usize> {
        self.from.iter().find(|(range, _)| range.contains(&at)).map(|(range, whole)| at - range.start + whole)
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
    let reaches = |typst: &str| REACHES_FURTHER.iter().any(|word| typst.contains(word));
    let raw = document.blocks().iter().any(|block| matches!(&block.kind, BlockKind::Raw(raw) if reaches(&raw.typst)));
    // What a function of a module does to the pages is done where it is called.
    let modules = [&options.definitions, &options.notations];
    let counts = modules.into_iter().flatten().any(|text| text.contains("counter(page)"));
    options.template.is_none() && !raw && !counts
}

/// Cuts the source of a document where its chapters start.
pub(super) fn cut(written: &Written) -> Vec<Cut> {
    let source = written.source.as_str();
    let mut cuts = Vec::new();
    let mut force = String::new();
    let start_of_all = &source[..written.start];
    let ends = written.chapters.iter().copied().chain([source.len()]);
    for (rank, (start, end)) in [0].into_iter().chain(written.chapters.iter().copied()).zip(ends).enumerate() {
        let own = &source[start..end];
        // The rules are written before the first block of the part.
        let first = written.blocks.partition_point(|(range, _)| range.start < start);
        let first = written.blocks.get(first).filter(|(range, _)| range.start < end);
        let head = first.map_or("", |(range, _)| &source[start..range.start]);
        if rank == 0 {
            let restarts = false;
            cuts.push(Cut { key: 0, text: own.to_string(), restarts, from: vec![(0..own.len(), 0)] });
        } else {
            let after = (written.chapters.len() - rank) as u64;
            let key = first.map_or(u64::MAX - after, |(_, id)| id.0);
            let restarts = has_rule(head, IN_FORCE[0].0);
            cuts.push(part(key, start_of_all, &force, (own, start), restarts));
        }
        // The rules may also be before a section inside the part.
        for (rule, in_force) in IN_FORCE {
            if has_rule(own, rule) {
                force.push_str(&format!("#show: {in_force}\n"));
            }
        }
    }
    cuts
}

/// Whether a rule is written in a stretch of the source: at the start of a line, where no text of
/// the document can put one.
fn has_rule(source: &str, rule: &str) -> bool {
    source.match_indices(rule).any(|(at, _)| at == 0 || source[..at].ends_with('\n'))
}

/// A part after the first. `own` is its stretch of the source, with where it starts.
fn part(key: u64, start: &str, force: &str, own: (&str, usize), restarts: bool) -> Cut {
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
    Cut { key, text, restarts, from }
}

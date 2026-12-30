//! The editions of a document: what is wrong with its tags, what refers to something an edition leaves out, and how much
//! a file leaves out.

use std::collections::BTreeMap;

use decker_doc::{hidden_from, tags_of, Block, BlockId, BlockKind, Diagnostic, Document, Edition, Place, Theorem, Why};
use decker_text::InlineKind;

use super::{atoms, Checked};
use crate::tag_checks::{Tagged, Tags};

/// What is wrong with the editions of a document.
pub(super) fn editions(checked: &Checked<'_>, found: &mut Vec<Diagnostic>) {
    let document = checked.document;
    let blocks: Vec<&Block> = checked.others.with(document).collect();
    let editions = &document.meta.editions;
    let elsewhere = tags_of(blocks.iter().copied());
    if elsewhere.is_empty() && editions.is_empty() {
        return;
    }
    if editions.is_empty() {
        found.extend(references_to(document, &blocks, &Edition::default()));
    }
    editions.iter().for_each(|edition| found.extend(references_to(document, &blocks, edition)));
    let things = document.blocks().iter();
    let tags = Tags {
        editions: editions.iter().collect(),
        things: things.map(|block| Tagged { place: Place::Block(block.id), readers: block.readers() }).collect(),
        elsewhere,
        // Without editions, the files have no solution, and that needs no word.
        known: if editions.is_empty() { &[Theorem::SOLUTION] } else { &[] },
        folder: checked.folder,
    };
    tags.check(found);
}

/// The references of a document to what an edition leaves out, from what it prints: its readers would see `?` there.
/// `blocks` are those of the whole document, of which this may be a chapter.
fn references_to(document: &Document, blocks: &[&Block], edition: &Edition) -> Vec<Diagnostic> {
    let hidden = hidden_from(blocks.iter().copied(), &edition.shows);
    let labels = labels_of(blocks, &hidden);
    if labels.is_empty() {
        return Vec::new();
    }
    // An answer booklet has not the questions either.
    let absent = document.not_printed(edition);
    let atoms = atoms(document).into_iter().filter(|atom| !absent.contains(&atom.block));
    let wrong = atoms.filter_map(|atom| match atom.kind {
        InlineKind::Reference(reference) => {
            let what = match labels.get(reference.label.as_str())? {
                Why::Solution => "is in a solution, which",
                Why::Tags => "is in a part that",
            };
            let who = match edition.title() {
                "" => String::from("exported files leave out"),
                title => format!("the edition {title} leaves out"),
            };
            let message = format!("\"{}\" {what} {who}.", reference.label);
            let hint = "Give both the same tags, or remove the cross-reference.";
            Some(Diagnostic::error("reference.edition", atom.place(), message).with_hint(hint))
        }
        _ => None,
    });
    wrong.collect()
}

/// The labels of the blocks left out, each with why it is.
fn labels_of<'a>(blocks: &[&'a Block], hidden: &BTreeMap<BlockId, Why>) -> BTreeMap<&'a str, Why> {
    let mut labels = BTreeMap::new();
    for block in blocks {
        let Some(why) = hidden.get(&block.id) else { continue };
        labels.extend(block.attrs.label.as_deref().map(|label| (label, *why)));
        if let BlockKind::Figure(figure) = &block.kind {
            let panels = figure.pictures.iter().filter_map(|picture| picture.label.as_deref());
            labels.extend(panels.map(|label| (label, *why)));
        }
    }
    labels
}

/// What a file made of this document leaves out: nothing when its edition shows all there is.
///
/// ```
/// use decker_doc::format::read;
/// use decker_session::parts_left_out;
///
/// let text = "By @eq:v.\n\n::: {.solution}\nSo:\n\n$$ v = 1 $$ {#eq:v}\n:::\n";
/// let mut document = read(text, &Default::default())?;
/// let said: Vec<_> = parts_left_out(&document).into_iter().map(|one| one.code).collect();
/// assert_eq!(said, ["edition.left-out", "reference.edition"]);
/// let key = document.in_edition(Some("all"), document.blocks())?;
/// assert!(parts_left_out(&key).is_empty());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn parts_left_out(document: &Document) -> Vec<Diagnostic> {
    let blocks: Vec<&Block> = document.blocks().iter().collect();
    let hidden = hidden_from(document.blocks(), document.shown_tags());
    // Of the blocks inside others, the outer one is the part.
    let mut open: Option<u8> = None;
    let parts = blocks.iter().filter(|block| {
        let is_out = hidden.contains_key(&block.id);
        let starts = is_out && open.is_none_or(|open| block.attrs.depth() <= open);
        if starts || !is_out {
            open = is_out.then_some(block.attrs.depth());
        }
        starts
    });
    let (mut count, mut solutions) = (0, 0);
    parts.for_each(|block| {
        (count, solutions) = (count + 1, solutions + usize::from(hidden.get(&block.id) == Some(&Why::Solution)))
    });
    let word = if solutions == count { "solution" } else { "part" };
    let message = match count {
        0 => return Vec::new(),
        1 => format!("One {word} was left out."),
        _ => format!("{count} {word}s were left out."),
    };
    let edition = document.meta.editions.first().cloned().unwrap_or_default();
    let mut said = vec![Diagnostic::note("edition.left-out", Place::Document, message)];
    said.extend(references_to(document, &blocks, &edition));
    said
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::companions::Companions;
    use crate::others::Others;

    /// What Problems says of the editions of a document, as its codes and its sentences.
    fn said(text: &str) -> Vec<(&'static str, String)> {
        let document = decker_doc::format::read(text, &BTreeSet::new()).expect("a document");
        let companions = Companions::default();
        let checked = Checked { document: &document, others: Others::default(), companions: &companions, folder: None };
        let mut found = Vec::new();
        editions(&checked, &mut found);
        found.into_iter().map(|one| (one.code, one.message)).collect()
    }

    const PARTS: &str = "See @eq:cost.\n\n::: {only=\"internal\"}\nBy @eq:cost.\n\n$$ c = 1 $$ {#eq:cost}\n:::\n";

    #[test]
    fn a_reference_to_what_an_edition_leaves_out_names_that_edition() {
        let editions = "+++\n[editions.internal]\nname = \"Internal\"\nshows = [\"internal\"]\n\n[editions.client]\n\
                        name = \"For the client\"\n+++\n\n";
        let expected = "\"eq:cost\" is in a part that the edition For the client leaves out.";
        assert_eq!(said(&format!("{editions}{PARTS}")), [("reference.edition", expected.to_string())]);
    }

    #[test]
    fn a_tag_that_no_edition_shows_is_told_and_so_is_one_that_nothing_has() {
        let found = said(PARTS);
        assert_eq!(found[0].1, "\"eq:cost\" is in a part that exported files leave out.");
        assert_eq!((found[1].0, found.len()), ("edition.unshown-tag", 2));
        let found = said("+++\n[editions.a]\nshows = [\"internl\"]\n+++\n\n::: {only=\"internal\"}\nX.\n:::\n");
        let codes: Vec<_> = found.iter().map(|one| one.0).collect();
        assert_eq!(codes, ["edition.unshown-tag", "edition.unused-tag"]);
    }

    #[test]
    fn solutions_need_no_edition() {
        assert_eq!(said("Find v.\n\n::: {.solution}\nSo.\n:::\n"), []);
    }
}

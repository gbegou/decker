//! The editions of a document: what is wrong with its tags, what refers to something an edition leaves out.

use decker_doc::{references_left_out, tags_of, Block, Diagnostic, Edition, Place, Theorem};

use super::Checked;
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
        found.extend(references_left_out(document, &blocks, &Edition::default()));
    }
    editions.iter().for_each(|edition| found.extend(references_left_out(document, &blocks, edition)));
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

//! Tests of where each block is in the LaTeX a person reads (`places.rs`).

use std::collections::BTreeSet;

use decker_corpus::long::{Filling, Long};
use decker_doc::{Document, Printed};

use super::{export, source_to_show};

/// The text of each place of a document, in order. Checks that the source is what the export writes, and that
/// the blocks are in the order of the document.
fn cut(document: &Document) -> Vec<String> {
    let folder = tempfile::tempdir().expect("a folder");
    let (tex, places) = source_to_show(&Printed::of(document), folder.path());
    let (written, _) = export(&Printed::of(document), folder.path(), &folder.path().join("to")).expect("exported");
    assert_eq!(tex, written.tex);
    let ids: Vec<_> = places.iter().map(|(block, _)| *block).collect();
    let of_document = document.blocks().iter().map(|block| block.id).filter(|id| ids.contains(id));
    assert_eq!(ids, of_document.collect::<Vec<_>>());
    places.into_iter().map(|(_, place)| tex[place].to_string()).collect()
}

/// The same for a document in decker's file format.
fn cut_text(source: &str) -> Vec<String> {
    cut(&decker_doc::format::read(source, &BTreeSet::new()).expect("a document"))
}

#[test]
fn each_block_has_its_place() {
    let found = cut_text(
        "+++\ntitle = \"Tides 🌊\"\n+++\n\n# Tides 🌊 {#sec:tides}\n\nSee @sec:tides, *calm*.\n\n- one\n- two\n    \
         - deeper\n\n$$ E = m c^2 $$ {#eq:energy}\n\nLast.\n",
    );
    assert_eq!(
        found,
        [
            "\\section{Tides 🌊}\\label{sec:tides}",
            "See \\hyperref[sec:tides]{Section~\\ref*{sec:tides}}, \\emph{calm}.",
            "\\item one",
            "\\item two",
            "\\item deeper",
            "\\begin{equation}\\label{eq:energy}\nE = m c^2\n\\end{equation}",
            "Last."
        ]
    );
}

#[test]
fn a_block_inside_another_has_its_own_place_in_that_of_the_other() {
    let found = cut_text(
        "::: theorem\nWater rises.\n\nAnd *falls*.\n:::\n\n> Said.\n>\n> Said again.\n\n- An item.\n\n    What \
         continues it.\n\n- Next.\n",
    );
    assert_eq!(
        found,
        [
            "\\begin{theorem}\nWater rises.\n\nAnd \\emph{falls}.\n\\end{theorem}",
            "And \\emph{falls}.",
            "\\begin{quote}\nSaid.\n\nSaid again.\n\\end{quote}",
            "Said again.",
            "\\item An item.\n\nWhat continues it.",
            "What continues it.",
            "\\item Next."
        ]
    );
}

#[test]
fn a_block_that_writes_nothing_has_no_place() {
    let raw = "Before.\n\n```{=typst}\n#line()\n```\n\n```{=latex}\n\\vfill\n\n\n```\n\nAfter.\n";
    assert_eq!(cut_text(raw), ["Before.", "\\vfill", "After."]);
}

#[test]
fn a_mark_in_what_was_typed_leaves_no_place_rather_than_wrong_ones() {
    assert!(cut_text("One \u{fdd0} mark.\n\nLast.\n").is_empty());
}

#[test]
fn a_picture_has_the_name_it_gets_in_the_export() {
    let folder = tempfile::tempdir().expect("a folder");
    std::fs::write(folder.path().join("flux.svg"), "<svg/>").expect("written");
    let source = "![Flux.](flux.svg)\n\n![Lost.](lost.svg)\n";
    let document = decker_doc::format::read(source, &BTreeSet::new()).expect("a document");
    let (tex, _) = source_to_show(&Printed::of(&document), folder.path());
    assert!(tex.contains("{flux.svg.pdf}") && tex.contains("{lost.svg}"), "{tex}");
}

#[test]
fn a_thesis_has_a_place_for_nearly_everything() {
    for (name, filling) in Filling::ALL {
        let document = decker_doc::format::read(&Long { filling, pages: 12 }.document(), &BTreeSet::new());
        let document = document.expect("a document");
        let (found, blocks) = (cut(&document).len(), document.blocks().len());
        assert!(found * 100 >= blocks * 99, "{name}: {found} of {blocks}");
    }
}

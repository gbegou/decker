//! The captions and the references of the layout in LaTeX: in the source, and on the pages it makes of it.

use decker_doc::Printed;

use super::tests_styles::printed;
use super::{write, Written};

/// Something of each kind that needs no picture, with a reference to each.
const PAPER: &str = "# Tides {#sec:a}\n\nSee @tab:a, @eq:a, @lst:a, @lem:a and @sec:a.\n\n\
    | a |\n|---|\n| b |\n\n: Depths. {#tab:a}\n\n$$ a = b $$ {#eq:a}\n\n\
    ```python\nx = 1\n```\n\n: Code. {#lst:a}\n\n::: {.lemma #lem:a}\nTrue.\n:::\n";

fn written(head: &str, text: &str) -> Written {
    let document = decker_doc::format::read(&format!("+++\n{head}\n+++\n\n{text}"), &[].into());
    write(&Printed::of(&document.expect("a document")))
}

#[test]
fn the_pages_of_latex_have_the_captions_and_the_references_of_decker() {
    for (head, expected) in [
        ("", "See Table 1, Equation (1), Listing 1, Lemma 1 and Section 1.|Table 1. Depths.|Listing 1. Code.|Lemma 1."),
        // `babel` would say "Table 1", and its own separator.
        ("language = \"fr\"", "tableau 1|Tableau 1 – Depths.|Lemme 1."),
        ("[layout.captions]\nlabel = \"number\"\nseparator = \"colon\"", "1: Depths.|1: Code.|1: True."),
        ("[layout.captions.kinds.equation]\nlabel = \"short\"", "See Table 1, Equation (1)|Eq. (1)"),
        ("[layout.captions.kinds.lemma]\nstyle = \"italic\"\nseparator = \"em-dash\"", "Lemma 1 —"),
        ("[layout.references]\nform = \"short\"", "See Table 1, Eq. (1), Listing 1, Lemma 1 and Sec. 1."),
        ("[layout.references]\nlinks = false\npage = \"yes\"", "See Table 1 on page 1, Equation (1) on page 1"),
        ("[layout.references.kinds.section]\nform = \"title\"", "Lemma 1 and Tides."),
        ("[layout.captions]\nlabel = \"none\"", "Depths."),
    ] {
        let written = written(head, PAPER);
        let Some(pdf) = printed(&written) else { return };
        let pdf = pdf.replace('\u{a0}', " ");
        for words in expected.split('|') {
            assert!(pdf.contains(words), "{head}: no {words:?} in\n{pdf}\n{}", written.tex);
        }
        if head.contains("none") {
            assert!(!pdf.contains("Table 1. ") && !pdf.contains("1 Depths"), "{pdf}");
        }
    }
}

#[test]
fn the_look_of_a_caption_is_told_to_latex() {
    let head = "[layout.captions]\nstyle = \"small-caps\"\nsize = 0.9\nalign = \"left\"\n\
                [layout.captions.kinds.table]\nposition = \"below\"\n[layout.captions.kinds.listing]\nposition = \"above\"";
    let tex = written(head, PAPER).tex;
    let setup = "\\captionsetup[table]{labelsep=period,labelfont=sc,font=small,justification=raggedright,singlelinecheck=false}";
    assert!(tex.contains(setup), "{tex}");
    assert!(tex.contains("\\lstset{captionpos=t}"), "{tex}");
    assert!(tex.find("\\bottomrule") < tex.find("\\caption{Depths.}"), "{tex}");
}

#[test]
fn a_journal_keeps_its_captions_and_has_the_words_of_the_layout() {
    let base = "[layout]\nbase = \"JFM\"\n";
    let kept = written(base, PAPER);
    assert!(!kept.tex.contains("captionsetup") && !kept.tex.contains("tablename"), "{}", kept.tex);
    assert!(kept.diagnostics.iter().all(|one| one.code != "latex.captions"), "{:?}", kept.diagnostics);
    // The references are those of the layout: small letters in this journal.
    assert!(kept.tex.contains("\\hyperref[tab:a]{table~\\ref*{tab:a}}, \\eqref{eq:a}"), "{}", kept.tex);
    let changed = written(&format!("{base}[layout.captions.kinds.table]\nname = \"Board\"\nstyle = \"bold\""), PAPER);
    assert!(changed.tex.contains("\\AtBeginDocument{\\def\\tablename{Board}}"), "{}", changed.tex);
    assert!(changed.diagnostics.iter().any(|one| one.code == "latex.captions"), "{:?}", changed.diagnostics);
}

#[test]
fn several_things_are_named_together() {
    let text =
        "$$ a $$ {#eq:a}\n\n$$ b $$ {#eq:b}\n\n$$ c $$ {#eq:c}\n\nSee [@eq:a; @eq:b; @eq:c] and [@eq:a; @eq:c].\n";
    let Some(pdf) = printed(&written("", text)) else { return };
    assert!(pdf.contains("See Equations (1)–(3) and Equations (1) and (3)."), "{pdf}");
}

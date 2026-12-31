//! The notes and the citations of solutions, and of blocks with a tag: the paper and its key number all the others alike.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use std::collections::BTreeSet;

use decker_doc::{Asked, Document, Printed};
use decker_typeset::{typeset, ChapterAlone, Engine, Files, Options};

const REFS: &str = "@book{ada, title = {Answers}, author = {Ada, A.}, year = 2001}\n\
                    @book{bob, title = {Bends}, author = {Bob, B.}, year = 2002}\n\
                    @book{zoe, title = {Zones}, author = {Zoe, Z.}, year = 2003}\n";

const TEXT: &str = "+++\nbibliography = [\"refs.bib\"]\n+++\n\n# One\n\nFirst [@zoe], noted.^[Alpha.]\n\n\
                    ::: {.solution}\nBy [@ada; @bob], noted.^[Beta.]\n\nAgain.^[Gamma.]\n:::\n\n\
                    # Two\n\nThen [@bob], noted.^[Delta.]\n";

/// The document as the files of the paper, or of everything, have it.
fn read(text: &str, is_key: bool) -> Document {
    let document = decker_doc::format::read(text, &BTreeSet::new()).expect("read");
    let asked = Asked { edition: is_key.then_some("all"), ..Asked::default() };
    Printed::new(&document, asked).expect("an edition").with_names().clone()
}

/// The text of the pages, without the spaces.
fn printed(document: &Document, alone: Option<ChapterAlone>) -> String {
    let files = Files::none().with("refs.bib", REFS.into());
    let options = Options { alone: alone.map(Into::into), ..Options::default().with_bibliography(REFS) };
    let done = typeset(&Engine::new(), document, &files, &options).expect("typeset");
    assert!(done.failed.is_empty() && done.notations_problem.is_none(), "{:?}", done.failed);
    let pages = (0..done.compiled.page_count()).filter_map(|page| done.compiled.page_text(page));
    pages.collect::<String>().split_whitespace().collect()
}

#[test]
fn a_note_and_an_entry_that_only_a_solution_has_move_no_other_number() {
    let endnotes = "[layout.notes]\nendnotes = true\n";
    for (notes, block, letter) in [("", ".solution", "S"), (endnotes, ".solution", "S"), ("", "only=\"teacher\"", "T")]
    {
        let text = TEXT.replacen("+++\n\n#", &format!("{notes}+++\n\n#"), 1).replace(".solution", block);
        let document = read(&text, false);
        let (paper, key) = (printed(&document, None), printed(&read(&text, true), None));
        for said in ["First[1],noted.1", "Then[2],noted.2", "1Alpha.", "2Delta."] {
            assert!(paper.contains(said) && key.contains(said), "{said}\n{paper}\n{key}");
        }
        for said in ["noted.S1", "Again.S2", "S1Beta.", "S2Gamma.", "[3]A."] {
            let said = &said.replace('S', letter);
            assert!(key.contains(said) && !paper.contains(said), "{said}\n{paper}\n{key}");
        }
    }
}

#[test]
fn a_chapter_typeset_alone_goes_on_from_the_notes_of_both_kinds() {
    let text = TEXT.replace("# Two\n", "# Two\n\n::: {.solution}\nSee [@ada].^[Epsilon.]\n:::\n");
    let whole = read(&text, true);
    let start = whole.blocks().iter().rposition(|block| matches!(block.kind, decker_doc::BlockKind::Heading(_)));
    let (before, own) = whole.blocks().split_at(start.expect("a heading"));
    let chapter = whole.excerpt(own);
    let alone = printed(&chapter, Some(ChapterAlone::new(before, &chapter, &[], Default::default())));
    for said in ["See[3].S3", "S3Epsilon.", "Then[2],noted.2", "2Delta."] {
        assert!(alone.contains(said), "{said}\n{alone}");
    }
}

#[test]
fn a_formula_typst_refuses_in_a_solution_costs_only_itself() {
    for attributes in [".solution", "only=\"teacher\""] {
        let text = format!(
            "Text.\n\n::: {{{attributes}}}\nSo:\n\n$$ a = 1 $$\n\n$$ P = foo $$\n\n$$ b = 2 $$ {{#eq:b}}\n:::\n\n\
             $$ c = 3 $$ {{#eq:c}}\n\nBy @eq:c.\n"
        );
        let done = typeset(&Engine::new(), &read(&text, true), &Files::none(), &Options::default()).expect("typeset");
        assert_eq!(done.failed.len(), 1, "{:?}", done.failed);
        let text = done.compiled.page_text(0).expect("a page").replace('\u{a0}', " ");
        assert!(text.contains("Equation (1)."), "the text outside counts from 1: {text}");
    }
}

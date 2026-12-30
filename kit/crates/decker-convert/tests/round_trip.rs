//! What decker writes in another format, decker reads back: a document exported to LaTeX or to
//! pandoc's Markdown and imported again says the same.
//!
//! Each piece is alone in its document, so that a failure names what is lost. What a format
//! cannot hold is written in the test with what comes back: a loss that is known and said, not
//! one found in a paper. Word and PowerPoint have their own round trips, beside their importers. The
//! Typst project has none: it is written to be typeset, with decker's template and a layout
//! already worked out, not to be read back.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use std::collections::BTreeSet;
use std::path::Path;

use decker_doc::Printed;
/// A piece of a document: what a person would miss if it did not come back.
struct Piece {
    /// Its name, for the message.
    name: &'static str,
    /// Its blocks, as decker writes them.
    text: &'static str,
}

/// The pieces every format is to give back.
const PIECES: &[Piece] = &[
    Piece { name: "styles", text: "Plain, **bold**, *italic*, ***both***, `code`, a^2^ and H~2~O.\n" },
    Piece { name: "signs", text: "An α of 3 ± 1, x ≤ 2 × 10, → and ∞; 日本, Волна.\n" },
    Piece { name: "characters", text: "50 % of \\$5 & more \\#1, a_b, {x}, ~ and “quotes” — é ß Ω.\n" },
    Piece { name: "headings", text: "# One {#sec:one}\n\n## Two\n\n### Three\n\n# Four {.unnumbered}\n" },
    Piece { name: "appendix", text: "# One\n\nText.\n\n# Data {#sec:data .appendix}\n\nMore, see @sec:data.\n" },
    Piece { name: "lists", text: "- One\n- Two\n    - Inside\n- Three\n\nAnd:\n\n1. First\n2. Second\n" },
    Piece { name: "formulas", text: "The speed $c = sqrt(g h)$ and:\n\n$$ integral_0^1 x^2 dif x = 1/3 $$ {#eq:one}\n\nSee @eq:one. From [@eq:one]{.parens}, all follows.\n" },
    Piece { name: "unnumbered formula", text: "$$ a = b $$ {.unnumbered}\n" },
    Piece { name: "figure", text: "![A *tank*.](tank.png){#fig:tank width=\"60%\"}\n\nSee @fig:tank.\n" },
    Piece { name: "table", text: "| Run | Depth |\n| --- | ---: |\n| A | 1.2 |\n| B | 3.4 |\n\n: The runs. {#tab:runs}\n\nSee @tab:runs.\n" },
    Piece { name: "code", text: "```python\nfor i in range(3):\n    print(i)  # 100 %\n```\n\n: A loop. {#lst:loop}\n" },
    Piece { name: "theorem", text: "::: {#thm:a .theorem name=\"Stokes\"}\nA statement.\n\nIts second paragraph.\n:::\n\n::: {.proof}\nClear.\n:::\n\nSee @thm:a.\n" },
    Piece { name: "quotation", text: "> Words of another.\n" },
    Piece { name: "note", text: "Words^[A note, with $x$.] go on.\n" },
    Piece { name: "link", text: "See [the site](https://example.org/a_b?c=1%202).\n" },
    Piece { name: "citations", text: "Known [@knuth1984], [@knuth1984; @lamport1994], as @knuth1984 says, [see @knuth1984, p. 3].\n" },
    Piece { name: "keys like labels", text: "Known [[@eq:0]]{.cite}, as [@eq:0]{.cite} says.\n" },
    Piece { name: "page break", text: "One.\n\n\\newpage\n\nTwo.\n" },
    Piece { name: "language", text: "He said [bonjour]{lang=\"fr\"}.\n" },
    Piece { name: "contents", text: "::: {.contents}\n:::\n\n# One\n\nText.\n" },
];

/// The title block every piece has.
const HEADER: &str = "+++\ntitle = \"Waves\"\nlanguage = \"en-GB\"\nbibliography = [\"refs.bib\"]\n+++\n\n";

/// The two entries the pieces cite.
const ENTRIES: &str = "@book{knuth1984, author = {Knuth, Donald}, title = {The Book}, year = 1984}\n\
                     @book{lamport1994, author = {Lamport, Leslie}, title = {Another}, year = 1994}\n";

/// The smallest picture there is.
const PICTURE: &[u8] = include_bytes!("../../decker-typeset/tests/samples/tank.png");

/// Reads a document as its file.
fn document(text: &str) -> decker_doc::Document {
    decker_doc::format::read(text, &BTreeSet::new()).expect("a document")
}

/// The blocks of a document as decker writes them, without the header.
fn body(document: &decker_doc::Document) -> String {
    let written = decker_doc::format::write(document).expect("written");
    match written.split_once("\n+++\n\n") {
        Some((_, body)) => body.to_string(),
        None => written,
    }
}

/// Exports a piece with `export`, which gives the file to import, and gives its blocks once
/// imported.
fn there_and_back(piece: &Piece, export: &dyn Fn(&decker_doc::Document, &Path, &Path) -> std::path::PathBuf) -> String {
    let place = tempfile::tempdir().expect("a folder");
    let (from, to, back) = (place.path().join("from"), place.path().join("to"), place.path().join("back"));
    std::fs::create_dir_all(&from).expect("made");
    std::fs::create_dir_all(&to).expect("made");
    std::fs::write(from.join("refs.bib"), ENTRIES).expect("written");
    std::fs::write(from.join("tank.png"), PICTURE).expect("written");
    let file = export(&document(&format!("{HEADER}{}", piece.text)), &from, &to);
    let (document, _) = decker_convert::import(&file, &back).expect("imported");
    assert_eq!(document.meta.title.to_plain(), "Waves", "{}: the title is lost", piece.name);
    body(&document)
}

/// Checks every piece. `known` holds what is known to come back otherwise, by the name of the piece.
fn check(
    format: &str,
    known: &[(&str, &str)],
    export: &dyn Fn(&decker_doc::Document, &Path, &Path) -> std::path::PathBuf,
) {
    let mut wrong = Vec::new();
    for piece in PIECES {
        let expected = known.iter().find(|(name, _)| *name == piece.name).map_or(piece.text, |(_, text)| *text);
        // As decker writes it: the spelling of the piece above is not what is checked.
        let expected = body(&document(&format!("{HEADER}{expected}")));
        let got = there_and_back(piece, export);
        if got != expected {
            wrong.push(format!("--- {} ---\nexpected:\n{expected}\ngot:\n{got}", piece.name));
        }
    }
    assert!(wrong.is_empty(), "{format}: {} pieces changed\n{}", wrong.len(), wrong.join("\n"));
}

/// What comes back otherwise from LaTeX: the place of the bibliography, which LaTeX has to say.
const KNOWN_LATEX: &[(&str, &str)] = &[
    ("keys like labels", "Known [[@eq:0]]{.cite}, as [@eq:0]{.cite} says.\n\n::: {#refs}\n:::\n"),
    (
        "citations",
        "Known [@knuth1984], [@knuth1984; @lamport1994], as @knuth1984 says, [see @knuth1984, p. 3].

::: {#refs}
:::
",
    ),
];

/// What comes back otherwise from pandoc's Markdown: the label of a table, which pandoc-crossref wants to start
/// with `tbl:`, and the parentheses around the number of an equation, which are words there.
const KNOWN_PANDOC: &[(&str, &str)] = &[
    (
        "table",
        "| Run | Depth |\n| --- | ---: |\n| A | 1.2 |\n| B | 3.4 |\n\n: The runs. {#tbl:runs}\n\nSee @tbl:runs.\n",
    ),
    (
        "formulas",
        "The speed $c = sqrt(g h)$ and:\n\n$$ integral_0^1 x^2 dif x = 1/3 $$ {#eq:one}\n\nSee @eq:one. From (-@eq:one), all follows.\n",
    ),
];

#[test]
fn a_document_comes_back_from_latex() {
    check("LaTeX", KNOWN_LATEX, &|document, from, to| {
        decker_convert::latex::export(&Printed::of(document), from, to).expect("exported");
        to.join("main.tex")
    });
}

#[test]
fn a_document_comes_back_from_pandoc_markdown() {
    check("pandoc", KNOWN_PANDOC, &|document, from, to| {
        let file = to.join("paper.md");
        decker_convert::pandoc::export(&Printed::of(document), from, &file).expect("exported");
        file
    });
}

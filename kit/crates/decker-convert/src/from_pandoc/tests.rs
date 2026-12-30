//! Tests of the pandoc importer: the header, the formulas, the notes, and the way back
//! from the pandoc export.

use std::collections::BTreeSet;

use decker_doc::{BlockKind, Document, Printed};

use super::{import, read};

/// Reads pandoc Markdown and gives the document as its file, with the diagnostics' codes.
pub(super) fn imported(source: &str) -> (String, Vec<&'static str>) {
    let imported = read(source, "paper.md");
    let written = decker_doc::format::write(&imported.document).expect("written");
    (written, imported.diagnostics.iter().map(|diagnostic| diagnostic.code).collect())
}

/// Reads pandoc Markdown that is expected to be understood whole.
pub(super) fn clean(source: &str) -> String {
    let (written, codes) = imported(source);
    assert!(codes.is_empty(), "{codes:?}\n{written}");
    written
}

#[test]
fn the_header_gives_the_title_block() {
    let source = "---\ntitle: \"Waves in a *shallow* tank\"\nauthor:\n  - name: Ana Le Gall\n    affiliation: University of Brest\n    email: ana@example.org\n    corresponding: true\n  - name: Ben O'Neil\n    affiliation: [Ifremer, University of Brest]\ndate: 2026-12-06\nlang: fr\nkeywords: [waves, tanks]\nbibliography: references.bib\nabstract: |\n  We study $\\alpha$ waves.\n---\n\nText.\n";
    let imported = read(source, "paper.md");
    let meta = &imported.document.meta;
    assert_eq!(meta.title.to_plain(), "Waves in a shallow tank");
    let names: Vec<&str> = meta.authors.iter().map(|author| author.name.as_str()).collect();
    assert_eq!(names, ["Ana Le Gall", "Ben O'Neil"]);
    assert_eq!(meta.affiliations, ["University of Brest", "Ifremer"]);
    assert_eq!(
        (meta.authors[0].affiliations.as_slice(), meta.authors[1].affiliations.as_slice()),
        (&[0][..], &[1, 0][..])
    );
    assert_eq!(meta.authors[0].email, "ana@example.org");
    assert!(meta.authors[0].corresponding && !meta.authors[1].corresponding);
    assert_eq!((meta.date.as_str(), meta.language.as_str()), ("2026-12-06", "fr"));
    assert_eq!(meta.keywords, ["waves", "tanks"]);
    assert_eq!(meta.bibliography, ["references.bib"]);
    assert_eq!(imported.files, ["references.bib"]);
    let summary = decker_text::markdown::write(&meta.summary);
    assert_eq!(summary, "We study $alpha$ waves.");
    assert!(imported.diagnostics.is_empty(), "{:?}", imported.diagnostics);
}

#[test]
fn the_authors_may_be_one_name_or_a_list_of_names() {
    let one = read("---\nauthor: Ada Lovelace\nkeywords: waves, tanks\n---\n", "paper.md");
    assert_eq!(one.document.meta.authors[0].name, "Ada Lovelace");
    assert_eq!(one.document.meta.keywords, ["waves", "tanks"]);
    let list =
        read("---\nauthor:\n  - Ada Lovelace\n  - Joseph Fourier\nbibliography:\n  - a.bib\n  - b.bib\n---\n", "x.md");
    let names: Vec<&str> = list.document.meta.authors.iter().map(|author| author.name.as_str()).collect();
    assert_eq!(names, ["Ada Lovelace", "Joseph Fourier"]);
    assert_eq!(list.document.meta.bibliography, ["a.bib", "b.bib"]);
}

#[test]
fn keys_decker_does_not_use_are_said_in_one_note() {
    let imported = read("---\ntitle: T\nfigPrefix: [Fig., Figs.]\ncsl: jfm.csl\n---\n\nText.\n", "paper.md");
    assert_eq!(imported.diagnostics.len(), 1, "{:?}", imported.diagnostics);
    let note = &imported.diagnostics[0];
    assert_eq!((note.code, note.severity), ("pandoc.header-key", decker_doc::Severity::Note));
    assert!(note.message.contains("left out: csl."), "{}", note.message);
}

#[test]
fn a_header_that_is_not_yaml_is_reported_and_the_text_kept() {
    let (written, codes) = imported("---\ntitle: [unclosed\n---\n\nText.\n");
    assert_eq!(codes, ["pandoc.header"]);
    assert_eq!(written, "Text.\n");
}

#[test]
fn formulas_in_the_line_become_typst() {
    let written = clean("With $\\alpha \\le \\frac{1}{2}$ and \\(x^{2}\\), for $5 and $10.\n");
    assert_eq!(written, "With $alpha <= 1/2$ and $x^2$, for \\$5 and \\$10.\n");
}

#[test]
fn displayed_formulas_are_blocks_with_their_labels() {
    let written = clean(
        "Before\n$$ E = mc^2 $$ {#eq:one}\nafter it.\n\n$$\\int_0^\\infty e^{-x} dx$$\n\n\\[ a \\]\n\n\\begin{equation}\\label{eq:two}\nb\n\\end{equation}\n",
    );
    assert!(written.contains("Before\n\n$$ E = m c^2 $$ {#eq:one}\n\nafter it."), "{written}");
    assert!(written.contains("$$ integral_0^infinity e^(- x) d x $$ {.unnumbered}"), "{written}");
    assert!(written.contains("$$ a $$ {.unnumbered}"), "{written}");
    assert!(written.contains("$$ b $$ {#eq:two}"), "{written}");
}

#[test]
fn a_formula_in_the_middle_of_a_sentence_splits_it() {
    let written = clean("We have $$x = 1$$ here.\n");
    assert_eq!(written, "We have\n\n$$ x = 1 $$ {.unnumbered}\n\nhere.\n");
}

#[test]
fn formulas_of_several_lines_keep_their_lines() {
    let written = clean("$$\n\\begin{aligned}\na &= b \\\\\nc &= d\n\\end{aligned}\n$$ {#eq:sys}\n");
    assert!(written.contains("$$\na & = b \\\nc & = d\n$$ {#eq:sys}"), "{written}");
}

#[test]
fn code_is_not_touched() {
    let written = clean("Run `$x_1$` and `a_b_`.\n\n```\n$\\alpha$ _x_\n```\n\n    $y$ indented\n");
    assert!(written.contains("Run `$x_1$` and `a_b_`."), "{written}");
    assert!(written.contains("```\n$\\alpha$ _x_\n```"), "{written}");
    assert!(written.contains("```\n$y$ indented\n```"), "{written}");
}

#[test]
fn the_definitions_at_the_top_are_expanded_in_the_formulas() {
    let source = "\\newcommand{\\velocity}{\\mathbf{u}}\n\\newcommand{\\half}[1]{\\frac{#1}{2}}\n\n---\ntitle: \"The $\\\\velocity$\"\n---\n\nThe flow $\\velocity = \\half{a}$.\n";
    let imported = read(source, "paper.md");
    assert!(imported.diagnostics.is_empty(), "{:?}", imported.diagnostics);
    let written = decker_doc::format::write(&imported.document).expect("written");
    assert!(written.contains("The flow $upright(bold(u)) = a/2$."), "{written}");
    assert!(written.contains("title = \"The $upright(bold(u))$\""), "{written}");
}

#[test]
fn a_command_the_conversion_does_not_know_is_reported_with_its_line() {
    let imported = read("Text.\n\nHere $\\mystery{x}$ and $\\mystery{y}$.\n", "paper.md");
    assert_eq!(imported.diagnostics.len(), 1, "{:?}", imported.diagnostics);
    let diagnostic = &imported.diagnostics[0];
    assert_eq!(diagnostic.code, "math.unknown-command");
    assert_eq!(diagnostic.place, decker_doc::Place::File { name: "paper.md".into(), line: Some(3) });
}

#[test]
fn notes_written_apart_are_put_in_place() {
    let written = clean(
        "Deep water[^1] and waves.[^long]\n\n[^1]: A *note* with $x^2$.\n[^long]: A note written\n    over two lines.\n\nAfter.\n",
    );
    assert!(
        written.contains("Deep water^[A *note* with $x^2$.] and waves.^[A note written over two lines.]"),
        "{written}"
    );
    assert!(written.contains("\n\nAfter.\n"), "{written}");
    assert!(!written.contains("[^"), "{written}");
}

#[test]
fn a_note_of_several_paragraphs_is_joined_and_reported() {
    let (written, codes) = imported("Text.[^n]\n\n[^n]: First.\n\n    Second.\n");
    assert_eq!(codes, ["pandoc.note-paragraphs"]);
    assert_eq!(written, "Text.^[First. Second.]\n");
}

#[test]
fn a_note_never_written_is_kept_and_reported() {
    let (written, codes) = imported("Text.[^gone]\n");
    assert_eq!(codes, ["pandoc.note"]);
    assert_eq!(written, "Text.\\[\\^gone\\]\n");
}

#[test]
fn links_written_apart_and_autolinks_are_links() {
    let written = clean(
        "See [the site][site], [Typst][] and [site], or <https://example.org/a_b>.\n\n[site]: https://example.org \"Example\"\n[typst]: <https://typst.app>\n",
    );
    assert!(written.contains("See [the site](https://example.org), [Typst](https://typst.app)"), "{written}");
    assert!(written.contains("and [site](https://example.org)"), "{written}");
    assert!(written.contains("[https://example.org/a_b](https://example.org/a_b)."), "{written}");
}

#[test]
fn underscores_are_emphasis_outside_words() {
    let written = clean("An _italic_ and __bold__ word, but snake_case_name stays.\n");
    assert_eq!(written, "An *italic* and **bold** word, but snake_case_name stays.\n");
}

#[test]
fn html_is_translated_or_kept_and_reported() {
    let (written, codes) = imported("H<sub>2</sub>O and x<sup>2</sup>, <em>so</em> <span>kept</span>.<!-- gone -->\n");
    assert!(written.contains("H~2~O and x^2^, *so*"), "{written}");
    assert!(written.contains("kept") && !written.contains("gone"), "{written}");
    assert_eq!(codes, ["pandoc.html", "pandoc.comment"]);
}

#[test]
fn tex_references_and_citations_are_read() {
    let entries = clean("See \\cite{eq:0} and \\citet{eq:0}.\n");
    assert!(entries.contains("See [[@eq:0]]{.cite} and [@eq:0]{.cite}."), "{entries}");
    let written = clean("# One {#sec:one}\n\nSee \\ref{sec:one}, \\citet{knuth} and \\cite{a, b}.\n");
    assert!(written.contains("See @sec:one, @knuth and [@a; @b]."), "{written}");
}

#[test]
fn import_writes_the_document_and_copies_its_files() {
    let place = tempfile::tempdir().expect("a folder");
    let (from, to) = (place.path().join("from"), place.path().join("to"));
    std::fs::create_dir_all(from.join("figures")).expect("made");
    std::fs::write(from.join("figures/tank.png"), b"picture").expect("written");
    let source = "---\ntitle: Tank\nbibliography: refs.bib\n---\n\n![The tank.](figures/tank.png){#fig:tank}\n";
    std::fs::write(from.join("paper.md"), source).expect("written");
    let imported = import(&from.join("paper.md"), &to).expect("imported");
    assert_eq!(imported.files, ["refs.bib", "figures/tank.png"]);
    assert!(to.join("figures/tank.png").exists());
    let text = std::fs::read_to_string(to.join("document.md")).expect("read");
    assert!(text.contains("![The tank.](figures/tank.png){#fig:tank}"), "{text}");
    let codes: Vec<&str> = imported.diagnostics.iter().map(|diagnostic| diagnostic.code).collect();
    assert_eq!(codes, ["pandoc.missing-file"]);
}

/// A document that has a bit of everything the pandoc export writes, as in the tests of
/// that export.
const PAPER: &str = r#"+++
title = "Waves in a *shallow* tank"
language = "en"
date = "2026"
affiliations = ["University of Brest", "Ifremer"]
keywords = ["waves", "tanks"]
bibliography = ["references.bib"]
abstract = "We study $alpha$ waves."

[[authors]]
name = "Ana Le Gall"
affiliations = [1, 2]

[[authors]]
name = "Ben O'Neil"
affiliations = [2]
+++

::: {.contents}
:::

# Introduction {#sec:intro}

Deep **water** [@stokes1847, p. 3], as @airy1845 said.^[A note with $x^2$.]
See @fig:tank and @eq:one.

![The tank.](figures/tank.png){#fig:tank width="60%"}

| Run | Depth |
|---|--:|
| 1 | 0.4 |

: The runs. {#tab:runs}

- one
    - inner
- two

1. first
2. second

::: {#thm:stokes .theorem name="Stokes"}
Waves are steep.

They break.
:::

> The sea is wide.

```python
print("tide")
```

: How the tide is printed. {#lst:tide}

The end, where $E = m c^2$.

$$ integral_0^oo e^(-x) dif x = 1 $$ {#eq:one}

$$
a & = b \
c & = d
$$ {#eq:two}

$$ x $$ {.unnumbered}

```{=typst}
#v(1cm)
```

\newpage

::: {#refs}
:::
"#;

/// Reads a document from decker's file.
fn document(text: &str) -> Document {
    decker_doc::format::read(text, &BTreeSet::new()).expect("a document")
}

#[test]
fn the_pandoc_export_comes_back_as_it_was() {
    let original = document(PAPER);
    let exported = crate::pandoc::write(&Printed::of(&original));
    let imported = read(&exported.markdown, "paper.md");
    // The packages LaTeX needs are in `header-includes`, which is left out with a note.
    let codes: Vec<&str> = imported.diagnostics.iter().map(|diagnostic| diagnostic.code).collect();
    assert_eq!(codes, ["pandoc.header-key"], "{}", exported.markdown);
    let back = decker_doc::format::write(&imported.document).expect("written");
    let expected = decker_doc::format::write(&original).expect("written");
    // The formulas went to TeX and back: the same formula, written otherwise.
    // pandoc-crossref knows a table by `tbl:`.
    let expected = expected.replace("#tab:runs", "#tbl:runs");
    let expected = expected.replace("integral_0^oo e^(-x) dif x", "integral_0^infinity e^(- x) dif x");
    assert_eq!(back, expected, "{}", exported.markdown);
}

#[test]
fn the_blocks_of_the_way_back_are_those_of_the_document() {
    let original = document(PAPER);
    let imported = read(&crate::pandoc::write(&Printed::of(&original)).markdown, "paper.md");
    let kinds = |document: &Document| -> Vec<String> {
        document.blocks().iter().map(|block| format!("{:?}", std::mem::discriminant(&block.kind))).collect()
    };
    assert_eq!(kinds(&imported.document), kinds(&original));
    assert!(matches!(imported.document.blocks()[0].kind, BlockKind::Listing(decker_doc::Listing::Contents)));
}

#[test]
fn what_the_export_says_for_pandoc_crossref_comes_back() {
    let text =
        "+++\nlanguage = \"fr\"\n+++\n\n::: {.figures}\n:::\n\n# Méthode {#sec:method}\n\nVoir @thm:a, -@thm:a, \
                -@tab:runs et -@sec:method.\n\n| a |\n| --- |\n| 1 |\n\n: Les essais. {#tab:runs}\n\n\
                ::: {#thm:a .theorem name=\"Lagrange\"}\n**Toujours** vrai.\n:::\n\n::: {.proof}\nVoilà.\n:::\n";
    let exported = crate::pandoc::write(&Printed::of(&document(text)));
    let imported = read(&exported.markdown, "paper.md");
    assert!(imported.diagnostics.is_empty(), "{:?}", imported.diagnostics);
    let back = decker_doc::format::write(&imported.document).expect("written");
    let expected = decker_doc::format::write(&document(text)).expect("written");
    assert_eq!(back, expected.replace("tab:runs", "tbl:runs"), "{}", exported.markdown);
}

#[test]
fn a_theorem_that_starts_in_bold_keeps_its_words() {
    let text = "::: {.theorem}\n**Every wave breaks.** Always.\n:::\n";
    let back = decker_doc::format::write(&read(text, "paper.md").document).expect("written");
    assert!(back.contains("**Every wave breaks.**\nAlways."), "{back}");
}

#[test]
fn a_bracket_in_attributes_or_an_address_does_not_end_the_link_around() {
    let link = "[http]: http://a.org\n";
    for inside in ["[old]{.smallcaps lang=\"[\"} text", "[old]{.mark lang=\"]\"} text", "![a](b[.png) text"] {
        let written = clean(&format!("See [{inside}][http] here.\n\n{link}"));
        assert!(written.contains("](http://a.org)"), "{written}");
        assert!(!written.contains("[http]"), "{written}");
    }
}

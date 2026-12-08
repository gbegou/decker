//! Tests of the pandoc importer: the blocks pandoc writes otherwise than decker, and a
//! file written by hand for pandoc.

use decker_doc::BlockKind;

use super::read;
use super::tests::{clean, imported};

#[test]
fn headings_under_a_line_and_closed_headings() {
    let written = clean("Overview\n========\n\nMethod {#sec:method}\n------\n\n### Result ###\n");
    assert_eq!(written, "# Overview\n\n## Method {#sec:method}\n\n### Result\n");
}

#[test]
fn lists_of_any_sign_are_nested_by_four_spaces() {
    let written = clean("* one\n  + inner\n    more of it\n* two\n\n#. first\n#. second\n\n(3) third\n");
    assert!(written.contains("- one\n    - inner more of it\n- two"), "{written}");
    assert!(written.contains("1. first\n2. second"), "{written}");
    assert!(written.contains("3. third"), "{written}");
}

#[test]
fn what_continues_an_item_is_indented_under_it() {
    let written = clean("1. Weigh it.\n\n   Slowly.\n\n   ```\n   code\n   ```\n2. Heat it.\n\nAfter.\n");
    assert!(written.contains("1. Weigh it.\n\n    Slowly.\n\n    ```\n    code\n    ```\n\n2. Heat it."), "{written}");
    assert!(written.ends_with("\n\nAfter.\n"), "{written}");
}

#[test]
fn code_with_tildes_or_attributes_is_written_with_backticks_and_a_caption() {
    let written = clean("~~~~ {#lst:solver .python caption=\"The solver.\"}\ndef f(x):\n    return x\n~~~~\n");
    assert_eq!(written, "```python\ndef f(x):\n    return x\n```\n\n: The solver. {#lst:solver}\n");
}

#[test]
fn raw_blocks_for_latex_and_typst_are_kept() {
    let written = clean("```{=latex}\n\\clearpage\n```\n\n```{=typst}\n#pagebreak()\n```\n");
    assert!(written.contains("```{=latex}\n\\clearpage\n```"), "{written}");
    assert!(written.contains("```{=typst}\n#pagebreak()\n```"), "{written}");
}

#[test]
fn divs_in_short_form_and_unknown_divs() {
    let (written, codes) =
        imported("::: proof\nObvious.\n:::\n\n::: {.thm #thm:main}\nTrue.\n:::\n\n::: {.callout-note}\nKept.\n:::\n");
    assert!(written.contains("::: {.proof}\nObvious.\n:::"), "{written}");
    assert!(written.contains("::: {#thm:main .theorem}\nTrue.\n:::"), "{written}");
    assert!(written.contains("\n\nKept.\n") && !written.contains("callout"), "{written}");
    assert_eq!(codes, ["pandoc.div"]);
}

#[test]
fn a_div_labelled_as_a_figure_holds_its_pictures() {
    let written = clean("::: {#fig:both}\n![Side](side.png){#fig:side}\n\n![Above](above.png)\n\nThe tank.\n:::\n");
    assert!(written.starts_with("::: {#fig:both .subfigures}\n![Side](side.png){#fig:side}"), "{written}");
}

#[test]
fn tables_get_their_outer_bars_and_their_caption_after_them() {
    let written =
        clean("Table: Results. {#tab:res}\n\na | b\n:-:|--:\n1 | 2\n\nText.\n\n| c |\n|---|\n| 3 |\n\nTable: After.\n");
    assert!(written.contains("| a | b |\n| :-: | --: |\n| 1 | 2 |\n\n: Results. {#tab:res}"), "{written}");
    assert!(written.contains("| c |\n| --- |\n| 3 |\n\n: After."), "{written}");
}

#[test]
fn a_bar_in_a_formula_of_a_table_stays_in_its_cell() {
    let written = clean("| a | b |\n|---|---|\n| $\\|x\\|$ | 2 |\n");
    assert!(written.contains("| $\\| x \\|$ | 2 |"), "{written}");
    let document = read("| a | b |\n|---|---|\n| $\\|x\\|$ | 2 |\n", "paper.md").document;
    let BlockKind::Table(table) = &document.blocks()[0].kind else { panic!("a table") };
    assert_eq!(decker_text::markdown::write(&table.rows[1][0]), "$| x |$");
}

#[test]
fn grid_and_simple_tables_are_kept_as_code_and_reported() {
    let (written, codes) =
        imported("+---+---+\n| a | b |\n+===+===+\n| 1 | 2 |\n+---+---+\n\n  Run  Depth\n  ---  -----\n  1    0.4\n");
    assert!(written.contains("```\n+---+---+\n| a | b |"), "{written}");
    assert!(written.contains("```\n  Run  Depth\n  ---  -----\n  1    0.4\n```"), "{written}");
    assert_eq!(codes, ["pandoc.table", "pandoc.table"]);
}

#[test]
fn definition_lists_are_a_term_in_bold_and_its_definition() {
    let (written, codes) = imported("Wave\n:   A moving swell\n    of water.\n\nTide\n\n:   The rise of the sea.\n");
    assert_eq!(written, "**Wave**\n\nA moving swell of water.\n\n**Tide**\n\nThe rise of the sea.\n");
    assert_eq!(codes, ["pandoc.definition-list"]);
}

#[test]
fn rules_and_comments_are_left_out() {
    let (written, codes) = imported("One.\n\n* * *\n\n<!-- a comment\nover lines -->\n\nTwo.\n");
    assert_eq!(written, "One.\n\nTwo.\n");
    assert_eq!(codes, ["pandoc.rule", "pandoc.comment"]);
}

#[test]
fn latex_environments_are_raw_latex() {
    let (written, codes) = imported("\\begin{tikzpicture}\n\\draw (0,0) -- (1,1);\n\\end{tikzpicture}\n");
    assert_eq!(written, "```{=latex}\n\\begin{tikzpicture}\n\\draw (0,0) -- (1,1);\n\\end{tikzpicture}\n```\n");
    assert_eq!(codes, ["pandoc.raw-latex"]);
}

#[test]
fn line_blocks_are_lines_with_breaks() {
    let written = clean("| The sea,\n| the sea.\n");
    assert_eq!(written, "The sea,\\\nthe sea.\n");
}

/// A document written by hand for pandoc, from the tests of decker's first importer.
const WRITTEN: &str = r#"---
title: "A *small* study of $\\alpha$"
author:
  - Ada Lovelace
  - Joseph Fourier
date: 2026-12-06
keywords:
  - waves
  - tanks
lang: fr
bibliography: refs.bib
---

Overview
========

As shown by [@smith2020; @doe2021, p. 3] and @knuth84, see [@fig:wave], with a note^[Inline *note*.] and another[^long].

[^long]: A note written
    apart.

~~struck~~, H~2~O, x^3^, [under]{.underline}, [Caps]{.smallcaps}, [marked]{.mark}, `code_x`, [a link](https://example.org/a_b#c) and <https://example.org>.

> Quoted *text*.

::: {.theorem #thm:main}
Every $x$ is fine.
:::

::: proof
Obvious.
:::

Table: Results. {#tab:res}

| a | b |
|:-:|--:|
| 1 | 2 |

```{#lst:solver .python caption="The solver."}
def f(x):
    return x
```

1. one
2. two
    - inner

```{=latex}
\clearpage
```
```{=typst}
#pagebreak()
```
"#;

#[test]
fn a_document_written_for_pandoc() {
    let imported = read(WRITTEN, "paper.md");
    assert!(imported.diagnostics.is_empty(), "{:?}", imported.diagnostics);
    let document = &imported.document;
    let title = decker_text::markdown::write(&document.meta.title);
    assert_eq!(title, "A *small* study of $alpha$");
    assert_eq!((document.meta.date.as_str(), document.meta.language.as_str()), ("2026-12-06", "fr"));
    let written = decker_doc::format::write(document).expect("written");
    assert!(written.contains("# Overview\n"), "{written}");
    assert!(written.contains("As shown by [@smith2020; @doe2021, p. 3] and @knuth84"), "{written}");
    assert!(written.contains("and another^[A note written apart.]"), "{written}");
    assert!(
        written.contains("[a link](https://example.org/a_b#c) and [https://example.org](https://example.org)."),
        "{written}"
    );
    assert!(written.contains("::: {#thm:main .theorem}\nEvery $x$ is fine.\n:::"), "{written}");
    assert!(written.contains("::: {.proof}\nObvious.\n:::"), "{written}");
    assert!(written.contains("| 1 | 2 |\n\n: Results. {#tab:res}"), "{written}");
    assert!(written.contains("```python\ndef f(x):\n    return x\n```\n\n: The solver. {#lst:solver}"), "{written}");
    assert!(written.contains("1. one\n2. two\n    - inner"), "{written}");
    let raw = document.blocks().iter().filter(|block| matches!(block.kind, BlockKind::Raw(_))).count();
    // A raw block for LaTeX then one for Typst are two blocks: decker reads Typst first.
    assert_eq!(raw, 2, "{written}");
}

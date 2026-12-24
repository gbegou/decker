//! Tests of the Typst importer, on documents as people write them.

use decker_doc::{BlockKind, Listing};

use super::{import, read};

/// Reads Typst and gives the document as its file, with the diagnostics' codes.
fn imported(source: &str) -> (String, Vec<&'static str>) {
    let imported = read(source, "main.typ");
    let written = decker_doc::format::write(&imported.document).expect("written");
    (written, imported.diagnostics.iter().map(|diagnostic| diagnostic.code).collect())
}

/// Reads Typst that is expected to be understood whole.
fn clean(source: &str) -> String {
    let (written, codes) = imported(source);
    assert!(codes.is_empty(), "{codes:?}\n{written}");
    written
}

/// A document as people write it, from the tests of decker's first importer.
const DOCUMENT: &str = r#"#set document(title: [Waves in a _tank_], author: ("Ada Lovelace", "Joseph Fourier"), keywords: ("waves", "tanks"))
#set math.equation(numbering: "(1)")
#set text(lang: "en")

#outline()

= Introduction <sec:intro>
In shallow water the speed is $c = sqrt(g h)$, *bold* and _italic_ text,
#underline[underlined], #smallcaps[Caps], #highlight[marked], x#super[2] and a note#footnote[A note.].
See @sec:intro, @eq:energy and @fig:tank; cited in @smith2020 and #cite(<doe>, supplement: [p. 3]).
Visit https://typst.app or #link("https://example.org")[the site].

$ E = m c^2 $ <eq:energy>

- first
  - nested
+ one
+ two

#figure(image("tank.png", width: 80%), caption: [The tank.]) <fig:tank>

#figure(
  table(columns: 2, align: (left, right), table.header([Depth], [Speed]), [1], [3.1], [2], [4.4]),
  caption: [Speeds.],
) <tab:speeds>

```python
print("hi")
```

#quote(block: true)[Nothing is lost.]

#theorem(title: [Stokes])[A wave travels.] <thm:stokes>

#pagebreak()

== Data

#bibliography("refs.bib", style: "apa")
"#;

#[test]
fn a_typst_document_is_read_into_its_structure() {
    let imported = read(DOCUMENT, "main.typ");
    let meta = &imported.document.meta;
    assert_eq!(decker_text::markdown::write(&meta.title), "Waves in a *tank*");
    let names: Vec<&str> = meta.authors.iter().map(|author| author.name.as_str()).collect();
    assert_eq!(names, ["Ada Lovelace", "Joseph Fourier"]);
    assert_eq!((meta.keywords.as_slice(), meta.language.as_str()), (&["waves".to_string(), "tanks".into()][..], "en"));
    assert_eq!(meta.bibliography, ["refs.bib"]);
    assert_eq!(imported.files, ["refs.bib", "tank.png"]);
    assert!(imported.diagnostics.is_empty(), "{:?}", imported.diagnostics);

    let written = decker_doc::format::write(&imported.document).expect("written");
    let expected = [
        "::: {.contents}\n:::",
        "# Introduction {#sec:intro}",
        "In shallow water the speed is $c = sqrt(g h)$, **bold** and *italic* text, [underlined]{.underline}, [Caps]{.smallcaps}, [marked]{highlight=\"#ffff00\"}, x^2^ and a note^[A note.].",
        "See @sec:intro, @eq:energy and @fig:tank; cited in [@smith2020] and [@doe, p. 3].",
        "Visit [https://typst.app](https://typst.app) or [the site](https://example.org).",
        "$$ E = m c^2 $$ {#eq:energy}",
        "- first\n    - nested\n1. one\n2. two",
        "![The tank.](tank.png){#fig:tank width=\"80%\"}",
        "| Depth | Speed |\n| --- | --: |\n| 1 | 3.1 |\n| 2 | 4.4 |\n\n: Speeds. {#tab:speeds}",
        "```python\nprint(\"hi\")\n```",
        "> Nothing is lost.",
        "::: {#thm:stokes .theorem name=\"Stokes\"}\nA wave travels.\n:::",
        "\\newpage",
        "## Data",
        "::: {#refs}\n:::",
    ];
    let mut rest = written.as_str();
    for part in expected {
        let at = rest.find(part).unwrap_or_else(|| panic!("{part}\n---\n{written}"));
        rest = &rest[at + part.len()..];
    }
}

#[test]
fn what_decker_has_no_block_for_is_kept_as_raw_typst() {
    let (written, codes) =
        imported("#let vb(x) = math.bold(x)\n#show heading: set text(red)\n\nText.\n\n#rect(width: 2cm)[A box]\n");
    assert!(
        written.starts_with("```{=typst}\n#let vb(x) = math.bold(x)\n#show heading: set text(red)\n```"),
        "{written}"
    );
    assert!(written.contains("Text.\n\n```{=typst}\n#rect(width: 2cm)[A box]\n```"), "{written}");
    assert_eq!(codes, ["typst.raw"]);
}

#[test]
fn formulas_are_numbered_only_when_the_source_numbers_them() {
    let written = clean("$ a = b $\n\nIn the line $x$.\n");
    assert!(written.contains("$$ a = b $$ {.unnumbered}"), "{written}");
    assert!(written.contains("In the line $x$."), "{written}");
}

#[test]
fn a_figure_of_several_pictures_is_read_from_a_grid() {
    let written = clean(
        "#figure(grid(columns: 2, [#figure(image(\"a.png\"), caption: [Side]) <fig:a>], image(\"b.png\")), caption: [Both.]) <fig:both>\n",
    );
    assert!(
        written.contains("::: {#fig:both .subfigures}\n![Side](a.png){#fig:a}\n![](b.png)\n\nBoth.\n:::"),
        "{written}"
    );
}

#[test]
fn characters_decker_reads_as_markup_are_kept() {
    let written = clean("Costs \\$5 and 2 \\* 3, a_b and \"quoted\".\n");
    assert_eq!(written, "Costs \\$5 and 2 \\* 3, a_b and “quoted”.\n");
}

#[test]
fn what_a_text_cannot_hold_is_kept_as_text_and_reported() {
    let (written, codes) = imported("A #counter(page).display() here.\n");
    assert!(written.contains("counter(page).display()"), "{written}");
    assert_eq!(codes, ["typst.kept-as-text"]);
}

#[test]
fn terms_and_numbered_items_keep_their_numbers() {
    let written = clean("/ Wave: a moving swell\n\n3. three\n+ four\n");
    assert!(written.contains("**Wave**: a moving swell"), "{written}");
    assert!(written.contains("3. three\n4. four"), "{written}");
}

#[test]
fn an_outline_of_figures_is_the_list_of_figures() {
    let imported = read("#outline(target: figure.where(kind: image))\n", "main.typ");
    assert!(matches!(imported.document.blocks()[0].kind, BlockKind::Listing(Listing::Figures)));
}

#[test]
fn import_writes_the_document_and_copies_its_files() {
    let place = tempfile::tempdir().expect("a folder");
    let (from, to) = (place.path().join("from"), place.path().join("to"));
    std::fs::create_dir_all(&from).expect("made");
    std::fs::write(from.join("tank.png"), b"picture").expect("written");
    std::fs::write(from.join("main.typ"), "#figure(image(\"tank.png\"), caption: [Tank.])\n").expect("written");
    let imported = import(&from.join("main.typ"), &to).expect("imported");
    assert_eq!(imported.files, ["tank.png"]);
    assert!(to.join("tank.png").exists() && to.join("document.md").exists());
    assert!(imported.diagnostics.is_empty(), "{:?}", imported.diagnostics);
}

#[test]
fn a_formula_with_words_for_a_screen_reader_keeps_them() {
    let formula = "#math.equation(block: true, alt: \"a ratio\", $ a / b $) <eq:ratio>\n";
    assert_eq!(clean(formula), "$$ a / b $$ {#eq:ratio .unnumbered alt=\"a ratio\"}\n");
}

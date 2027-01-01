//! Tests of the Typst importer, on documents as people write them.

use decker_doc::{BlockKind, Document, Listing, Printed};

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
        written.starts_with("```{=typst .from-here}\n#let vb(x) = math.bold(x)\n#show heading: set text(red)\n```"),
        "{written}"
    );
    assert!(written.contains("Text.\n\n```{=typst}\n#rect(width: 2cm)[A box]\n```"), "{written}");
    assert_eq!(codes, ["typst.raw"]);
}

#[test]
fn raw_typst_that_keeps_its_rules_inside_comes_back_as_it_was_typed() {
    let (written, _) =
        imported("#v(1cm)\n#[ // Rules for this block only\n#set text(size: 7pt)\nSmall _print_.\n]\n#v(2cm)\n");
    let blocks: Vec<&str> = written.trim().split("\n\n").collect();
    let small = "```{=typst}\n#set text(size: 7pt)\nSmall _print_.\n```";
    assert_eq!(blocks, ["```{=typst}\n#v(1cm)\n```", small, "```{=typst}\n#v(2cm)\n```"]);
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

/// A document that says all that decker's own source can.
const EXPORTED: &str = include_str!("../../../../tests/outside/paper/document.md");

/// Exports a document and imports it back.
fn there_and_back(text: &str) -> (Document, crate::Imported) {
    let paper = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/outside/paper");
    let notations = std::fs::read_to_string(paper.join("notations.toml")).expect("the notations");
    let notations = decker_science::NotationSet::from_toml(&notations).expect("read");
    let bib = std::fs::read_to_string(paper.join("references.bib")).expect("the entries");
    let acronyms = notations.acronyms.iter().map(|acronym| acronym.name.clone()).collect();
    let document = decker_doc::format::read(text, &acronyms).expect("a document");
    let options =
        decker_typeset::Options::default().with_notations(&notations, &document.meta.language).with_bibliography(&bib);
    let place = tempfile::tempdir().expect("a folder");
    let files = decker_typeset::Files::folder(&paper);
    crate::typst_project::export(
        &decker_typeset::Engine::new(),
        &Printed::of(&document),
        &files,
        &options,
        place.path(),
    )
    .expect("exported");
    let source = std::fs::read_to_string(place.path().join("main.typ")).expect("the source");
    (document, read(&source, "main.typ"))
}

/// The blocks of a document as they are written in its file, after its title block, without what
/// no Typst source says: who changed what and when, the comments. The words before a citation are
/// words of the sentence there, and a style of numbers prints a citation by its year as any other.
fn blocks(document: &Document) -> Vec<String> {
    let written = decker_doc::format::write(document).expect("written");
    let (_, body) = written.split_once("\n+++\n").expect("the title block ends");
    let mut body = body
        .replace(" author=\"Ana & Co\" date=\"2026-12-07T10:00:00Z\"", "")
        .replace("[see @", "see [@")
        .replace("[-@", "[@");
    while let Some(end) = body.find("]{.comment id=") {
        let start = body[..end].rfind('[').expect("the passage starts");
        let after = end + body[end..].find('}').expect("the comment ends");
        body = format!("{}{}{}", &body[..start], &body[start + 1..end], &body[after + 1..]);
    }
    body.split("\n\n").map(|block| block.trim().to_string()).collect()
}

#[test]
fn a_document_that_was_exported_comes_back_with_its_blocks_its_labels_and_its_title() {
    let (there, back) = there_and_back(EXPORTED);
    let codes: Vec<&str> = back.diagnostics.iter().map(|diagnostic| diagnostic.code).collect();
    // The module of the notations, the layout, the comments.
    assert_eq!(codes, ["typst.raw", "typst.decker-layout", "typst.decker-comments"]);
    let (wanted, mut found) = (blocks(&there), blocks(&back.document));
    assert!(found.remove(0).contains("notations.typ"));
    assert_eq!(found, wanted);
    assert_eq!(back.document.labels(), there.labels());
    let (one, two) = (&there.meta, &back.document.meta);
    let words = |text: &decker_text::Text| text.to_plain().split_whitespace().collect::<Vec<_>>().join(" ");
    assert_eq!((words(&one.title), words(&one.summary)), (words(&two.title), words(&two.summary)));
    assert_eq!((&one.authors, &one.affiliations), (&two.authors, &two.affiliations));
    assert_eq!((&one.keywords, &one.date, &one.language), (&two.keywords, &two.date, &two.language));
    assert_eq!(one.bibliography, two.bibliography);
    assert!(back.files.contains(&"notations.typ".to_string()), "{:?}", back.files);
}

#[test]
fn what_is_inside_a_theorem_or_an_item_comes_back_in_it() {
    let text = "::: {#thm:a .theorem}\nA wave:\n\n$$ x $$ {#eq:in}\n\n1. One\n2. Two\n\nLast.\n:::\n\n\
                - An item:\n\n  $$ y $$ {#eq:item alt=\"y\"}\n\n  Its end.\n- Another\n\n\
                ![Wide.](tank.png){#fig:wide .wide}\n\n::: {.theorem kind=\"postulate\"}\nSaid.\n:::\n";
    let (there, back) = there_and_back(text);
    let written = |document| decker_doc::format::write(document).expect("written");
    let (one, two) = (written(&there), written(&back.document));
    let body = |text: &str| text[text.find("::: {").expect("the theorem")..].to_string();
    assert_eq!(body(&two), body(&one));
}

#[test]
fn an_entry_cited_by_a_call_is_an_entry_wherever_it_is_cited() {
    assert!(clean("Said @doe and #cite(<doe>).\n").contains("Said [@doe] and [@doe]."));
    // A key that looks like a label is still that of an entry.
    let written = clean("Said #cite(<eq:0>) and #cite(<eq:0>, form: \"prose\").\n");
    assert!(written.contains("Said [[@eq:0]]{.cite} and [@eq:0]{.cite}."), "{written}");
}

#[test]
fn a_formula_with_words_for_a_screen_reader_keeps_them() {
    let formula = "#math.equation(block: true, alt: \"a ratio\", $ a / b $) <eq:ratio>\n";
    assert_eq!(clean(formula), "$$ a / b $$ {#eq:ratio .unnumbered alt=\"a ratio\"}\n");
}

#[test]
fn the_words_before_a_citation_come_back_in_it_where_the_style_has_them_inside_its_brackets() {
    let text = |style: &str| {
        let head =
            format!("+++\nbibliography = [\"references.bib\"]\n\n[layout.citations]\nstyle = \"{style}\"\n+++\n\n");
        format!("{head}Tides [see @knuth1984, p. 3; also @lamport1994], and [see -@knuth1984]. Waves (see above) [@knuth1984].\n")
    };
    let last = |document: &Document| {
        let written = decker_doc::format::write(document).expect("written");
        written.lines().find(|line| line.starts_with("Tides")).map(String::from)
    };
    for style in ["apa", "vancouver", "chicago-author-date"] {
        let (there, back) = there_and_back(&text(style));
        // A style of numbers prints a citation by its year as any other.
        let wanted = last(&there).map(|line| if style == "vancouver" { line.replace("-@", "@") } else { line });
        assert_eq!(last(&back.document), wanted, "{style}");
    }
    // Each entry has its own brackets: the words of the first are words of the sentence, and print the same.
    let (_, back) = there_and_back(&text("ieee"));
    let line = last(&back.document).unwrap_or_default();
    assert!(line.starts_with("Tides see [@knuth1984, p. 3; also @lamport1994], and see [@knuth1984]."), "{line}");
}

#[test]
fn equations_in_a_row_come_back() {
    let text = "$$ a = b $$ {#eq:a .lettered}\n\n$$ c = d $$ {#eq:c .aligned}\n\n$$ e = f $$ {.unnumbered .aligned}\n";
    let document = decker_doc::format::read(text, &std::collections::BTreeSet::new()).expect("a document");
    let place = tempfile::tempdir().expect("a folder");
    let engine = decker_typeset::Engine::new();
    let (files, options) = (decker_typeset::Files::none(), decker_typeset::Options::default());
    crate::typst_project::export(&engine, &Printed::of(&document), &files, &options, place.path()).expect("exported");
    let source = std::fs::read_to_string(place.path().join("main.typ")).expect("read");
    assert!(imported(&source).0.contains(text), "{source}");
}

#[test]
fn the_widths_of_panels_and_a_page_of_its_own_come_back() {
    let text = "::: {#fig:a .subfigures place=\"page\"}\n![A](a.svg){width=\"30%\"}\n![B](a.svg){width=\"70%\"}\n\nAll.\n:::\n";
    let document = decker_doc::format::read(text, &std::collections::BTreeSet::new()).expect("a document");
    let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"9\" height=\"9\"/>";
    let files = decker_typeset::Files::none().with("a.svg", svg.as_bytes().to_vec());
    let place = tempfile::tempdir().expect("a folder");
    let engine = decker_typeset::Engine::new();
    crate::typst_project::export(
        &engine,
        &Printed::of(&document),
        &files,
        &decker_typeset::Options::default(),
        place.path(),
    )
    .expect("exported");
    let source = std::fs::read_to_string(place.path().join("main.typ")).expect("read");
    assert!(imported(&source).0.contains(text), "{source}");
}

#[test]
fn a_letter_and_what_stays_with_what_follows_come_back() {
    let (_, back) = there_and_back(
        "+++\ntitle = \"The tank\"\nlanguage = \"fr\"\n\n[layout]\nbase = \"Letter\"\nbase_version = 1\n+++\n\n\
         ::: {custom-style=\"sender\"}\nAna\n:::\n\n::: {custom-style=\"recipient\"}\nMarc\n:::\n\n\
         Il faut :\n\n- une cuve\n\nComme dit la @sec:a.\n\n::: {custom-style=\"signature\"}\nAna\n:::\n\n::: {custom-style=\"enclosures\"}\nun plan\n:::\n",
    );
    let written = decker_doc::format::write(&back.document).expect("written");
    for part in [
        "base = \"Letter\"",
        "Il faut :\n\n- une cuve",
        "{custom-style=\"signature\"}\nAna",
        "\"enclosures\"}\nun plan",
    ] {
        assert!(written.contains(part), "{part}: {written}");
    }
    assert!(!written.contains("{=typst}"), "{written}");
}

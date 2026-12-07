//! The Typst import, on documents as people write them.

use deck_core::model::{Align, Run, Script};
use deck_core::paper::{BlockKind, Paper};

use super::*;

/// A folder of its own for a test.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("decker-typst-import-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn text_of(runs: &[Run]) -> String {
    runs.iter().map(|r| r.text.as_str()).collect()
}

fn kinds(paper: &Paper) -> Vec<&BlockKind> {
    paper.blocks.iter().map(|b| &b.kind).collect()
}

const DOCUMENT: &str = r#"#import "template.typ": template
#show: template.with(
  title: [Waves in a _tank_],
  authors: ((name: "Ada Lovelace", email: "ada@example.org", affiliation: "Institute of Waves"), "Joseph Fourier"),
  abstract: [We measure $omega$.],
  keywords: ("waves", "tanks"),
)
#set math.equation(numbering: "(1)")
#set text(lang: "en")
#let vb(x) = math.bold(x)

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

#align(center)[Centred text.]

#rect(width: 2cm)[A box]

#pagebreak()

== Data
#include "chapter.typ"

#bibliography("refs.bib", style: "apa")
"#;

#[test]
fn a_typst_document_is_read_into_its_structure() {
    let dir = folder("document");
    std::fs::write(dir.join("tank.png"), b"picture").unwrap();
    std::fs::write(dir.join("refs.bib"), "@article{smith2020, title={A}}").unwrap();
    std::fs::write(dir.join("chapter.typ"), "Included text.\n\n=== Deeper\n").unwrap();
    std::fs::write(
        dir.join("template.typ"),
        "#let template(title: none, authors: (), abstract: none, keywords: (), body) = {\n  set page(paper: \"a4\", margin: 2cm)\n  set heading(numbering: \"1.1\")\n  set text(size: 12pt)\n  body\n}\n",
    )
    .unwrap();
    let import = read_typst(DOCUMENT, &dir).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let paper = &import.paper;

    // The title block, from the template's arguments.
    assert_eq!(paper.meta.title, "Waves in a tank");
    let names: Vec<&str> = paper.meta.authors.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["Ada Lovelace", "Joseph Fourier"]);
    assert_eq!(paper.meta.authors[0].email, "ada@example.org");
    assert_eq!(paper.meta.affiliations, ["Institute of Waves"]);
    assert_eq!(paper.meta.abstract_text, "We measure $omega$.");
    assert_eq!(paper.meta.keywords, ["waves", "tanks"]);
    assert_eq!(paper.meta.language, "en");
    // The layout, from the template and the rules.
    assert!(paper.layout.heading_numbers, "{:?}", import.warnings);
    assert_eq!(paper.layout.size, 12.0);
    assert!((paper.layout.margins.left - 56.69).abs() < 0.1);
    assert_eq!(paper.math_preamble, "#let vb(x) = math.bold(x)");
    let bib = paper.bibliography.as_ref().expect("a bibliography");
    assert_eq!((bib.file.as_str(), bib.style.as_str()), ("refs.bib", "apa"));
    assert!(import.files.iter().any(|(name, _)| name == "assets/tank.png"));

    let blocks = kinds(paper);
    let mut at = blocks.iter();
    assert!(
        matches!(at.next(), Some(BlockKind::Raw { typst, latex }) if typst == "#outline()" && latex == "\\tableofcontents")
    );
    match at.next() {
        Some(BlockKind::Heading { level: 1, runs, label, .. }) => {
            assert_eq!((text_of(runs).as_str(), label.as_str()), ("Introduction", "sec:intro"))
        }
        other => panic!("{other:?}"),
    }
    let Some(BlockKind::Paragraph(p)) = at.next() else { panic!() };
    let text = text_of(&p.runs);
    assert!(
        text.starts_with("In shallow water the speed is $c = sqrt(g h)$, bold and italic text, underlined"),
        "{text}"
    );
    assert!(text.contains("a note^[A note.]."), "{text}");
    assert!(text.contains("See @sec:intro, @eq:energy and @fig:tank; cited in @smith2020 and @doe[p. 3]."), "{text}");
    assert!(text.contains("Visit https://typst.app or [the site](https://example.org)."), "{text}");
    assert!(p.runs.iter().any(|r| r.bold && r.text == "bold"));
    assert!(p.runs.iter().any(|r| r.italic && r.text == "italic"));
    assert!(p.runs.iter().any(|r| r.underline && r.text == "underlined"));
    assert!(p.runs.iter().any(|r| r.smallcaps && r.text == "Caps"));
    assert!(p.runs.iter().any(|r| r.highlight && r.text == "marked"));
    assert!(p.runs.iter().any(|r| r.script == Script::Super && r.text == "2"));
    assert_eq!(
        at.next(),
        Some(&&BlockKind::Equation { source: "E = m c^2".into(), numbered: true, label: "eq:energy".into() })
    );
    let lists: Vec<(u8, bool, String)> = at
        .by_ref()
        .take(4)
        .map(|b| match b {
            BlockKind::ListItem { level, ordered, runs, .. } => (*level, *ordered, text_of(runs)),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(
        lists,
        [(0, false, "first".into()), (1, false, "nested".into()), (0, true, "one".into()), (0, true, "two".into())]
    );
    match at.next() {
        Some(BlockKind::Figure { src, caption, label, width, .. }) => {
            assert_eq!(
                (src.as_str(), text_of(caption).as_str(), label.as_str()),
                ("assets/tank.png", "The tank.", "fig:tank")
            );
            assert_eq!(*width, Some(0.8));
        }
        other => panic!("{other:?}"),
    }
    match at.next() {
        Some(BlockKind::Table { rows, header, align, caption, label, .. }) => {
            let cells: Vec<Vec<String>> = rows.iter().map(|r| r.iter().map(|c| text_of(c)).collect()).collect();
            assert_eq!(cells, [["Depth", "Speed"], ["1", "3.1"], ["2", "4.4"]]);
            assert!(*header);
            assert_eq!(align, &[Align::Left, Align::Right]);
            assert_eq!((text_of(caption).as_str(), label.as_str()), ("Speeds.", "tab:speeds"));
        }
        other => panic!("{other:?}"),
    }
    assert!(
        matches!(at.next(), Some(BlockKind::Code { source, language, .. }) if source == "print(\"hi\")" && language == "python")
    );
    assert!(matches!(at.next(), Some(BlockKind::Quote { runs }) if text_of(runs) == "Nothing is lost."));
    assert!(matches!(at.next(), Some(BlockKind::Theorem { kind, name, runs, label })
        if kind == "theorem" && name == "Stokes" && text_of(runs) == "A wave travels." && label == "thm:stokes"));
    assert!(
        matches!(at.next(), Some(BlockKind::Paragraph(p)) if p.align == Align::Center && text_of(&p.runs) == "Centred text.")
    );
    assert!(matches!(at.next(), Some(BlockKind::Raw { typst, .. }) if typst == "#rect(width: 2cm)[A box]"));
    assert!(matches!(at.next(), Some(k) if **k == deck_core::paper::page_break()));
    assert!(matches!(at.next(), Some(BlockKind::Heading { level: 2, .. })));
    assert!(matches!(at.next(), Some(BlockKind::Paragraph(p)) if text_of(&p.runs) == "Included text."));
    assert!(matches!(at.next(), Some(BlockKind::Heading { level: 3, runs, .. }) if text_of(runs) == "Deeper"));
    assert_eq!(at.next(), None);

    // decker typesets it (the definitions are at its top).
    #[cfg(feature = "typst")]
    {
        let mut paper = paper.clone();
        paper.bibliography = None;
        paper.blocks.retain(|b| !matches!(&b.kind, BlockKind::Figure { .. }));
        paper.paragraph("$vb(x)$");
        let pages = deck_typst::Engine::new().typeset_paper(&paper).unwrap();
        assert!(pages.errors.is_empty(), "{:?}", pages.errors);
    }
}

/// decker's Typst of paragraphs in styles of the document's own comes back
/// as them, the definitions kept.
#[cfg(feature = "typst")]
#[test]
fn paragraph_styles_come_back_from_typst() {
    let paper = crate::paper_latex::tests::styled();
    let source = deck_typst::Engine::new().paper_source(&paper);
    let dir = folder("styled");
    let back = read_typst(&source, &dir).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    crate::paper_latex::tests::same_styles(&back.paper, &paper);
    assert!(back.paper.math_preamble.contains("block(fill: luma(240)"), "{}", back.paper.math_preamble);
}

/// Without numbering set, equations are not numbered; a missing picture
/// is reported.
#[test]
fn what_is_not_there_is_reported() {
    let dir = folder("missing");
    let import = read_typst("$ a = b $\n\n#image(\"gone.png\")\n", &dir).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(matches!(&import.paper.blocks[0].kind, BlockKind::Equation { numbered: false, .. }));
    assert!(import.warnings.iter().any(|w| w.contains("gone.png")), "{:?}", import.warnings);
}

/// decker's Typst project of a document with everything comes back as
/// the same document, but for what Typst itself evens out.
#[cfg(feature = "typst")]
#[test]
fn decker_s_typst_project_comes_back() {
    let (dir, out) = crate::paper_latex::tests::folders("typst-roundtrip");
    let mut paper = crate::paper_latex::tests::everything("article");
    paper.layout.roman_front_matter = true;
    paper.layout.page_numbers = true;
    deck_typst::Engine::for_deck(&dir).export_paper_project(&paper, &out).unwrap();
    let source = std::fs::read_to_string(out.join("main.typ")).unwrap();
    let back = read_typst(&source, &out).unwrap();
    assert_eq!(back.paper.blocks.len(), paper.blocks.len());
    for (wanted, got) in paper.blocks.iter().zip(back.paper.blocks.iter()) {
        match (&wanted.kind, &got.kind) {
            // A list nested two levels down at once is one level down in Typst.
            (BlockKind::ListItem { level: 2, .. }, BlockKind::ListItem { level, .. }) => assert_eq!(*level, 1),
            // A drawing is its picture.
            (BlockKind::Figure { src, .. }, BlockKind::Figure { src: picture, .. }) if src.ends_with(".fig.json") => {
                assert_eq!(picture, "assets/drawing.fig.svg")
            }
            // A short row is filled with empty cells.
            (BlockKind::Table { rows, .. }, BlockKind::Table { rows: full, .. }) => {
                for (row, filled) in rows.iter().zip(full) {
                    assert_eq!(&filled[..row.len()], &row[..]);
                    assert!(filled[row.len()..].iter().all(|c| c.is_empty()));
                }
            }
            // A formula is `$…$` in the text.
            (BlockKind::Paragraph(w), BlockKind::Paragraph(g)) => {
                let formulas = |runs: &[Run]| {
                    let runs = runs.iter().map(|r| match r.math {
                        true => Run { text: format!("${}$", r.text), math: false, ..r.clone() },
                        false => r.clone(),
                    });
                    tidy(runs.collect())
                };
                assert_eq!(formulas(&g.runs), formulas(&w.runs));
                assert_eq!(g.align, w.align);
            }
            (w, g) => assert_eq!(g, w),
        }
    }
    // An affiliation that is not in the list is not shown.
    let mut meta = paper.meta.clone();
    meta.authors[2].affiliations.clear();
    assert_eq!(back.paper.meta, meta);
    assert_eq!(back.paper.math_preamble.trim(), paper.math_preamble.trim());
    assert!(back.paper.layout.roman_front_matter);
    assert!(back.paper.layout.page_numbers);
}

/// A table on a landscape page comes back from decker's Typst project.
#[cfg(feature = "typst")]
#[test]
fn landscape_pages_come_back_from_typst() {
    let paper = crate::paper_latex::tests::sideways();
    let (dir, out) = crate::paper_latex::tests::folders("typst-sideways");
    deck_typst::Engine::for_deck(&dir).export_paper_project(&paper, &out).unwrap();
    let main = std::fs::read_to_string(out.join("main.typ")).unwrap();
    assert!(main.contains("#page(flipped: true"), "{main}");
    let back = read_typst(&main, &out).unwrap();
    assert_eq!(crate::paper_latex::tests::turned(&back.paper), crate::paper_latex::tests::turned(&paper));
}

/// A table across the columns comes back from decker's Typst project;
/// so does a figure placed so by hand.
#[cfg(feature = "typst")]
#[test]
fn tables_across_the_columns_come_back_from_typst() {
    let paper = crate::paper_latex::tests::across();
    let (dir, out) = crate::paper_latex::tests::folders("typst-across");
    deck_typst::Engine::for_deck(&dir).export_paper_project(&paper, &out).unwrap();
    let main = std::fs::read_to_string(out.join("main.typ")).unwrap();
    assert!(main.contains("scope: \"parent\""), "{main}");
    let back = read_typst(&main, &out).unwrap().paper;
    let wide: Vec<bool> = back.blocks.iter().map(|b| b.wide()).collect();
    assert_eq!(wide, paper.blocks.iter().map(|b| b.wide()).collect::<Vec<_>>(), "{:?}", back.blocks);
    let by_hand =
        "Text.\n\n#figure(placement: top, scope: \"parent\", table(columns: 2, [a], [b]), caption: [Wide.])\n";
    let back = read_typst(by_hand, &out).unwrap().paper;
    assert!(back.blocks.iter().any(|b| b.wide()), "{:?}", back.blocks);
}

/// A reference to a page comes back from decker's Typst project.
#[cfg(feature = "typst")]
#[test]
fn references_to_pages_come_back_from_typst() {
    let paper = crate::paper_latex::tests::page_references();
    let (dir, out) = crate::paper_latex::tests::folders("typst-pages");
    deck_typst::Engine::for_deck(&dir).export_paper_project(&paper, &out).unwrap();
    let main = std::fs::read_to_string(out.join("main.typ")).unwrap();
    assert!(main.contains("form: \"page\""), "{main}");
    let back = read_typst(&main, &out).unwrap();
    assert_eq!(back.paper.blocks[0].text(), "See @tab:far, on @tab:far[page].");
}

/// The project of an accessible PDF gives its formulas their source as
/// alternative text: they come back as the formulas they were.
#[cfg(feature = "typst")]
#[test]
fn the_alternative_text_of_formulas_is_left_out() {
    let (dir, out) = crate::paper_latex::tests::folders("typst-alt-maths");
    let mut paper =
        deck_core::paper::markdown::from_markdown("Some $x^2$ text.\n\n$$ e = m c^2 $$ {#eq:e}\n\n$$ a = b $$\n")
            .unwrap();
    paper.layout.pdf_standard = "ua-1".into();
    deck_typst::Engine::for_deck(&dir).export_paper_project(&paper, &out).unwrap();
    let source = std::fs::read_to_string(out.join("main.typ")).unwrap();
    assert!(source.contains("alt: \"e = m c^2\""), "{source}");
    let back = read_typst(&source, &out).unwrap();
    assert!(!format!("{:?}", back.paper.layout).contains("alt:"), "{:?}", back.paper.layout);
    let kinds: Vec<_> = back.paper.blocks.iter().map(|b| b.kind.clone()).collect();
    assert_eq!(kinds, paper.blocks.iter().map(|b| b.kind.clone()).collect::<Vec<_>>());
}

/// A long table, which goes on over the pages in Typst, comes back as the
/// table it was.
#[cfg(feature = "typst")]
#[test]
fn a_long_table_comes_back() {
    let (dir, out) = crate::paper_latex::tests::folders("typst-long-table");
    let paper = crate::paper_latex::tests::long_table();
    deck_typst::Engine::for_deck(&dir).export_paper_project(&paper, &out).unwrap();
    let source = std::fs::read_to_string(out.join("main.typ")).unwrap();
    assert!(source.contains("set block(breakable: true)"), "{source}");
    let back = read_typst(&source, &out).unwrap();
    let kinds: Vec<_> = back.paper.blocks.iter().map(|b| b.kind.clone()).collect();
    assert_eq!(kinds, paper.blocks.iter().map(|b| b.kind.clone()).collect::<Vec<_>>());
    assert!(!format!("{:?}", back.paper.layout).contains("breakable"));
}

/// decker's endnotes come back as notes, the layout's endnotes on.
#[cfg(feature = "typst")]
#[test]
fn endnotes_come_back() {
    let (dir, out) = crate::paper_latex::tests::folders("typst-endnotes");
    let mut paper =
        deck_core::paper::markdown::from_markdown("Deep water^[First note.] is far^[Second note.].\n").unwrap();
    paper.layout.endnotes = true;
    deck_typst::Engine::for_deck(&dir).export_paper_project(&paper, &out).unwrap();
    let source = std::fs::read_to_string(out.join("main.typ")).unwrap();
    assert!(source.contains("#decker-endnote[First note.]"), "{source}");
    let back = read_typst(&source, &out).unwrap();
    assert!(back.paper.layout.endnotes);
    assert_eq!(back.paper.blocks.len(), 1, "{:?}", back.paper.blocks);
    assert_eq!(back.paper.blocks[0].text(), paper.blocks[0].text());
    assert!(!back.paper.math_preamble.contains("endnote"), "{}", back.paper.math_preamble);
}

/// decker's title page comes back as the layout's, its title block as
/// the document's.
#[cfg(feature = "typst")]
#[test]
fn the_title_page_comes_back() {
    let (dir, out) = crate::paper_latex::tests::folders("typst-title-page");
    let mut paper = deck_core::paper::markdown::from_markdown("Deep water.\n").unwrap();
    paper.meta.title = "Waves".into();
    paper.meta.date = "March 2026".into();
    paper.meta.abstract_text = "We measure.".into();
    paper.layout.title_page = true;
    deck_typst::Engine::for_deck(&dir).export_paper_project(&paper, &out).unwrap();
    let source = std::fs::read_to_string(out.join("main.typ")).unwrap();
    assert!(source.contains("#page(numbering: none"), "{source}");
    let back = read_typst(&source, &out).unwrap();
    assert!(back.paper.layout.title_page);
    assert_eq!((back.paper.meta.date.as_str(), back.paper.meta.abstract_text.as_str()), ("March 2026", "We measure."));
    assert_eq!(back.paper.blocks.len(), 1, "{:?}", back.paper.blocks);
    assert!(back.warnings.is_empty(), "{:?}", back.warnings);
}

/// decker's ruled tables come back as the layout's.
#[cfg(feature = "typst")]
#[test]
fn ruled_tables_come_back() {
    let (dir, out) = crate::paper_latex::tests::folders("typst-grid");
    let mut paper = deck_core::paper::markdown::from_markdown("| a | b |\n| --- | --- |\n| 1 | 2 |\n").unwrap();
    paper.layout.table_grid = true;
    deck_typst::Engine::for_deck(&dir).export_paper_project(&paper, &out).unwrap();
    let source = std::fs::read_to_string(out.join("main.typ")).unwrap();
    assert!(source.contains("stroke: 0.5pt"), "{source}");
    let back = read_typst(&source, &out).unwrap();
    assert!(back.paper.layout.table_grid);
    paper.layout.table_grid = false;
    deck_typst::Engine::for_deck(&dir).export_paper_project(&paper, &out).unwrap();
    let source = std::fs::read_to_string(out.join("main.typ")).unwrap();
    assert!(!read_typst(&source, &out).unwrap().paper.layout.table_grid);
}

/// The numbers written before items, `enum(start: …)` and `enum.item(n)`:
/// where they do not follow the item before, the items' starts.
#[test]
fn numbered_items_keep_their_numbers() {
    let back = read_typst(
        "4. Four\n+ Five\n10. Ten\n\nText.\n\n#enum(start: 7, [Seven], enum.item(20)[Twenty], [Twenty-one])\n",
        Path::new("."),
    )
    .unwrap();
    assert_eq!(list_starts(&back.paper), [Some(4), None, Some(10), Some(7), Some(20), None]);
}

fn list_starts(paper: &Paper) -> Vec<Option<u32>> {
    paper
        .blocks
        .iter()
        .filter_map(|b| match b.kind {
            BlockKind::ListItem { start, .. } => Some(start),
            _ => None,
        })
        .collect()
}

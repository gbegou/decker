use std::path::PathBuf;

use deck_core::model::{Run, Script};
use deck_core::paper::{BlockKind, Paper};

use super::*;
use crate::paper_pandoc::{markdown, Sources};

/// A folder of its own for a test, with the pictures of `everything`.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("decker-pandoc-import-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("assets")).unwrap();
    for file in ["tank.png", "plot.svg", "anim.gif"] {
        std::fs::write(dir.join("assets").join(file), b"picture").unwrap();
    }
    dir
}

fn text_of(runs: &[Run]) -> String {
    runs.iter().map(|r| r.text.as_str()).collect()
}

/// The blocks of a kind.
fn all<'a, T>(paper: &'a Paper, pick: impl Fn(&'a BlockKind) -> Option<T>) -> Vec<T> {
    paper.blocks.iter().filter_map(|b| pick(&b.kind)).collect()
}

#[test]
fn chapters_come_back_from_the_export_for_pandoc() {
    let mut paper = crate::paper_latex::tests::quotations();
    paper.layout.chapters = true;
    let (md, _) = markdown(&paper, &Sources::default());
    assert!(md.contains("documentclass: report\n"), "{md}");
    let dir = folder("chapters");
    let back = read_pandoc(&md, &dir).unwrap().paper;
    let _ = std::fs::remove_dir_all(&dir);
    assert!(back.layout.chapters);
}

#[test]
fn quotations_come_back_from_the_export_for_pandoc() {
    let paper = crate::paper_latex::tests::quotations();
    let (md, _) = markdown(&paper, &Sources::default());
    assert!(md.contains("> Heat, like *waves*, spreads.\n\n> Nothing is lost."), "{md}");
    let dir = folder("quotations");
    let back = read_pandoc(&md, &dir).unwrap().paper;
    let _ = std::fs::remove_dir_all(&dir);
    let kinds = |p: &Paper| p.blocks.iter().map(|b| b.kind.clone()).collect::<Vec<_>>();
    assert_eq!(kinds(&back), kinds(&paper));
}

#[test]
fn paragraph_styles_come_back_from_the_export_for_pandoc() {
    let paper = crate::paper_latex::tests::styled();
    let (md, _) = markdown(&paper, &Sources::default());
    assert!(md.contains("::: {custom-style=\"note\"}\nMind the *waves*\n:::"), "{md}");
    let dir = folder("styled");
    let back = read_pandoc(&md, &dir).unwrap().paper;
    let _ = std::fs::remove_dir_all(&dir);
    crate::paper_latex::tests::same_styles(&back, &paper);
}

#[test]
fn everything_comes_back_from_the_export_for_pandoc() {
    let paper = crate::paper_latex::tests::everything("article");
    let dir = folder("everything");
    let mut sources = Sources::default();
    for src in ["assets/tank.png", "assets/plot.svg", "assets/anim.gif"] {
        sources.figures.insert(src.to_string(), Ok(src.to_string()));
    }
    let (md, _) = markdown(&paper, &sources);
    let back = read_pandoc(&md, &dir).unwrap().paper;
    let _ = std::fs::remove_dir_all(&dir);

    // The title block.
    let (m, b) = (&paper.meta, &back.meta);
    assert_eq!((&b.title, &b.date, &b.language, &b.keywords), (&m.title, &m.date, &m.language, &m.keywords));
    assert_eq!(b.affiliations, m.affiliations);
    // (An affiliation that is not in the list is not written.)
    let people = |m: &deck_core::paper::Meta| {
        m.authors
            .iter()
            .map(|a| {
                let known: Vec<usize> = a.affiliations.iter().copied().filter(|i| *i < m.affiliations.len()).collect();
                (a.name.clone(), known, a.email.clone(), a.corresponding)
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(people(b), people(m));
    assert!(b.abstract_text.contains("$x^2$"), "{}", b.abstract_text);
    assert!(back.layout.heading_numbers);
    // The headings, their labels and numbering.
    let headings = |p: &Paper| {
        all(p, |k| match k {
            BlockKind::Heading { runs, label, numbered, .. } => Some((text_of(runs), label.clone(), *numbered)),
            _ => None,
        })
    };
    assert_eq!(headings(&back), headings(&paper));
    // Equations, figures, panels, tables.
    let equations = |p: &Paper| {
        all(p, |k| match k {
            BlockKind::Equation { label, .. } => Some(label.clone()),
            _ => None,
        })
    };
    assert_eq!(equations(&back), equations(&paper));
    let figures = all(&back, |k| match k {
        BlockKind::Figure { src, label, panels, caption, .. } => Some((
            src.clone(),
            label.clone(),
            panels.iter().map(|p| p.label.clone()).collect::<Vec<_>>(),
            text_of(caption),
        )),
        _ => None,
    });
    assert!(
        figures.contains(&("assets/tank.png".into(), "fig:tank".into(), vec![], "The tank, 50% full.".into())),
        "{figures:?}"
    );
    assert!(
        figures.iter().any(|f| f.1 == "fig:panels" && f.2 == ["fig:calm", ""] && f.3 == "Two panels."),
        "{figures:?}"
    );
    let tables = |p: &Paper| {
        all(p, |k| match k {
            BlockKind::Table { rows, label, caption, .. } => Some((
                // (A short row is filled with empty cells.)
                rows.iter()
                    .map(|r| {
                        let mut cells: Vec<String> = r.iter().map(|c| text_of(c)).collect();
                        cells.resize(rows.iter().map(Vec::len).max().unwrap_or(0), String::new());
                        cells
                    })
                    .collect::<Vec<_>>(),
                label.clone(),
                text_of(caption),
            )),
            _ => None,
        })
    };
    assert_eq!(tables(&back), tables(&paper));
    // References stay references; the raw Typst block and the page break.
    let texts: Vec<String> = all(&back, |k| match k {
        BlockKind::Paragraph(p) => Some(text_of(&p.runs)),
        _ => None,
    });
    assert!(texts.iter().any(|t| t == "Panel @fig:calm of @fig:panels."), "{texts:?}");
    assert!(texts.iter().any(|t| t.contains("@fig:tank and @tab:data")), "{texts:?}");
    let raws = all(&back, |k| match k {
        BlockKind::Raw { typst, .. } => Some(typst.clone()),
        _ => None,
    });
    assert!(raws.iter().any(|t| t == "#circle(radius: 1cm)"), "{raws:?}");
    assert!(back
        .blocks
        .iter()
        .any(|b| matches!(&b.kind, BlockKind::Raw { typst, .. } if deck_core::paper::is_page_break(typst))));
}

const WRITTEN: &str = r#"---
title: "A *small* study of $\alpha$"
author:
  - Ada Lovelace
  - Joseph Fourier
date: 2026-12-06
keywords:
  - waves
  - tanks
lang: fr
figPrefix: [Fig., Figs.]
tblLabels: Roman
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
**Theorem 1 (Stokes).** Every $x$ is fine.
:::

::: proof
*Proof.* Obvious. ∎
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
    let dir = folder("written");
    std::fs::write(dir.join("refs.bib"), "@article{smith2020, title={T}}\n").unwrap();
    let import = read_pandoc(WRITTEN, &dir).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let paper = &import.paper;
    assert!(paper.meta.title.contains("small") && paper.meta.title.contains("alpha"), "{}", paper.meta.title);
    let names: Vec<&str> = paper.meta.authors.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["Ada Lovelace", "Joseph Fourier"]);
    assert_eq!((paper.meta.date.as_str(), paper.meta.language.as_str()), ("2026-12-06", "fr"));
    assert_eq!(paper.meta.keywords, ["waves", "tanks"]);
    assert_eq!(
        (paper.layout.figure_name.as_str(), paper.layout.roman_tables, paper.layout.heading_numbers),
        ("Fig.", true, false)
    );
    assert!(paper.bibliography.is_some(), "{:?}", import.warnings);
    let kinds: Vec<String> = paper.blocks.iter().map(|b| format!("{:?}", b.kind).chars().take(12).collect()).collect();
    let BlockKind::Heading { runs, .. } = &paper.blocks[0].kind else { panic!("{kinds:?}") };
    assert_eq!(text_of(runs), "Overview");
    let BlockKind::Paragraph(first) = &paper.blocks[1].kind else { panic!("{kinds:?}") };
    let first_text = text_of(&first.runs);
    assert!(
        first_text.starts_with("As shown by @smith2020 @doe2021[p. 3] and @knuth84, see @fig:wave"),
        "{first_text}"
    );
    let BlockKind::Paragraph(styles) = &paper.blocks[2].kind else { panic!("{kinds:?}") };
    let run =
        |t: &str| styles.runs.iter().find(|r| r.text.contains(t)).unwrap_or_else(|| panic!("{t}: {:?}", styles.runs));
    assert!(run("struck").strike && run("under").underline && run("Caps").smallcaps && run("marked").highlight);
    assert_eq!((run("2").script, run("3").script), (Script::Sub, Script::Super));
    assert!(text_of(&styles.runs).contains("[a link](https://example.org/a_b#c)"), "{:?}", styles.runs);
    let theorem = all(paper, |k| match k {
        BlockKind::Theorem { kind, name, runs, label } => {
            Some((kind.clone(), name.clone(), text_of(runs), label.clone()))
        }
        _ => None,
    });
    assert_eq!(
        theorem,
        [
            ("theorem".to_string(), "Stokes".to_string(), "Every $x$ is fine.".to_string(), "thm:main".to_string()),
            ("proof".into(), String::new(), "Obvious.".into(), String::new())
        ]
    );
    let table = all(paper, |k| match k {
        BlockKind::Table { rows, align, caption, label, .. } => {
            Some((rows.len(), align.clone(), text_of(caption), label.clone()))
        }
        _ => None,
    });
    assert_eq!(
        table,
        [(
            2,
            vec![deck_core::model::Align::Center, deck_core::model::Align::Right],
            "Results.".into(),
            "tab:res".into()
        )]
    );
    let code = all(paper, |k| match k {
        BlockKind::Code { source, language, caption, label } => {
            Some((source.clone(), language.clone(), text_of(caption), label.clone()))
        }
        _ => None,
    });
    assert_eq!(
        code,
        [(
            "def f(x):\n    return x".to_string(),
            "python".to_string(),
            "The solver.".to_string(),
            "lst:solver".to_string()
        )]
    );
    let items = all(paper, |k| match k {
        BlockKind::ListItem { level, ordered, runs, .. } => Some((*level, *ordered, text_of(runs))),
        _ => None,
    });
    assert_eq!(items, [(0, true, "one".to_string()), (0, true, "two".into()), (1, false, "inner".into())]);
    let raw = all(paper, |k| match k {
        BlockKind::Raw { typst, latex } => Some((typst.clone(), latex.clone())),
        _ => None,
    });
    assert!(raw.iter().any(|(t, _)| t == "#pagebreak()"), "{raw:?}");
}

/// A journal's CSL file: Typst reads it, pandoc is given it (and gives it
/// back), LaTeX and Word cite as the nearest built-in style does.
#[test]
fn a_csl_style_goes_to_pandoc_and_comes_back() {
    let dir = folder("csl");
    std::fs::create_dir_all(dir.join("typst")).unwrap();
    std::fs::write(dir.join("typst/refs.bib"), "@article{smith2020, title={T}, author={Smith, A.}, year={2020}}\n")
        .unwrap();
    std::fs::write(
        dir.join("typst/jfm.csl"),
        "<style><info><title>JFM</title><category citation-format=\"author-date\"/></info></style>",
    )
    .unwrap();
    let mut paper = Paper {
        bibliography: Some(deck_core::cite::Bibliography { file: "refs.bib".into(), style: "jfm.csl".into() }),
        ..Paper::default()
    };
    paper.paragraph("As @smith2020 shows.");
    let out = dir.join("pandoc");
    let export = crate::paper_pandoc::export_pandoc(&paper, &dir, &out).unwrap();
    assert!(export.files.contains(&"jfm.csl".to_string()), "{:?}", export.files);
    let md = std::fs::read_to_string(out.join("paper.md")).unwrap();
    assert!(md.contains("csl: \"jfm.csl\"\n"), "{md}");
    let back = read_pandoc(&md, &out).unwrap();
    assert_eq!(back.paper.bibliography.as_ref().map(|b| b.style.as_str()), Some("jfm.csl"));
    assert!(back.files.iter().any(|(name, _)| name == "typst/jfm.csl"), "{:?}", back.files);
    let latex = crate::paper_latex::export_latex(&paper, &dir, &dir.join("latex")).unwrap();
    assert!(latex.warnings.iter().any(|w| w.contains("BibTeX does not read CSL")), "{:?}", latex.warnings);
    let tex = std::fs::read_to_string(dir.join("latex/main.tex")).unwrap();
    assert!(tex.contains("\\citep{smith2020}") && tex.contains("plainnat"), "{tex}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// pandoc numbers a list from its first number.
#[test]
fn a_list_starts_at_its_first_number() {
    let back = read_pandoc("Text.\n\n4. Four\n5. Five\n\nMore.\n\n1. One\n", std::path::Path::new(".")).unwrap();
    assert_eq!(list_starts(&back.paper), [Some(4), None, None]);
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

/// The page, the size, the spacing and the class's options go to pandoc
/// as its LaTeX template takes them, which compiles, and come back.
#[test]
fn the_layout_goes_to_pandoc_and_comes_back() {
    let mut paper = crate::paper_latex::tests::quotations();
    let layout = &mut paper.layout;
    layout.size = 12.0;
    layout.margins.left = 90.0;
    layout.margins.right = 60.0;
    layout.two_sided = true;
    layout.columns = 2;
    layout.equation_numbers_left = true;
    layout.indent = 15.0;
    layout.watermark = "DRAFT".into();
    layout.heading_numbering = "I.A.1".into();
    layout.list_numbering = "(1)(a)(i)".into();
    layout.footnote_numbering = "*".into();
    layout.hyphenate = false;
    let (md, _) = markdown(&paper, &Sources::default());
    for part in [
        "fontsize: \"12pt\"",
        "papersize: \"a4\"",
        "  - \"twoside\"",
        "  - \"leqno\"",
        "  - \"twocolumn\"",
        "  - \"inner=90bp\"",
        "indent: \"true\"",
        "\\SetWatermarkText{DRAFT}",
    ] {
        assert!(md.contains(part), "{part}:\n{md}");
    }
    let dir = folder("layout");
    let back = read_pandoc(&md, &dir).unwrap().paper.layout;
    assert_eq!((back.size, back.columns, back.two_sided, back.equation_numbers_left), (12.0, 2, true, true));
    assert_eq!((back.margins.left, back.margins.right), (90.0, 60.0));
    assert_eq!(back.watermark, "DRAFT");
    assert_eq!(back.footnote_numbering, "*");
    assert!(!back.hyphenate);
    assert_eq!((back.heading_numbering.as_str(), back.list_numbering.as_str()), ("I.A.1", "(1)(a)(i)"));
    assert!(back.indent > 0.0);
    // pandoc writes it as LaTeX that pdfLaTeX compiles.
    let found = |program: &str| std::process::Command::new(program).arg("--version").output().is_ok();
    if found("pandoc") && found("pdflatex") {
        std::fs::write(dir.join("paper.md"), &md).unwrap();
        let run = std::process::Command::new("pandoc")
            .args(["-s", "paper.md", "-o", "paper.tex"])
            .current_dir(&dir)
            .output()
            .unwrap();
        assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
        let tex = std::fs::read_to_string(dir.join("paper.tex")).unwrap();
        assert!(tex.contains("inner=90bp") && tex.contains("twoside"), "{tex}");
        let run = std::process::Command::new("pdflatex")
            .args(["-interaction=nonstopmode", "-halt-on-error", "paper.tex"])
            .current_dir(&dir)
            .output()
            .unwrap();
        assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stdout));
    }
    let _ = std::fs::remove_dir_all(&dir);
    // A layout of a journal's class: nothing of the page.
    let mut journal = crate::paper_latex::tests::quotations();
    journal.layout = deck_core::paper::presets().into_iter().find(|l| l.name == "JFM").unwrap();
    assert!(!markdown(&journal, &Sources::default()).0.contains("geometry"));
}

//! The export on the sample document and on a document with every kind
//! of block and awkward text, for each class. Nothing here depends on how
//! a formula is converted or on the layout's lines of the preamble.

use std::path::{Path, PathBuf};

use deck_core::cite::Bibliography;
use deck_core::model::{Align, Color, Paragraph, Run};
use deck_core::paper::{Author, BlockKind, LatexClass, Meta, Paper};

use super::text::{equation_rows, escape, inline_math};
use super::*;

/// A 4 × 2 PNG picture.
const PNG: [u8; 73] = [
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 4, 0, 0, 0, 2, 8, 2, 0, 0, 0, 240, 202, 234,
    52, 0, 0, 0, 16, 73, 68, 65, 84, 120, 156, 99, 56, 97, 99, 3, 71, 12, 200, 28, 0, 134, 122, 10, 1, 175, 98, 139,
    57, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];

const BIB: &str = "@article{smith2020,\n  author = {Smith, Jane},\n  title = {Waves},\n  journal = {J. Fluid Mech.},\n  year = {2020},\n  volume = {1},\n  pages = {1--2},\n}\n@book{doe:book-1,\n  author = {Doe, John},\n  title = {Tanks},\n  publisher = {Press},\n  year = {1999},\n}\n";

const NOTATIONS: &str = "[notations.velocity]\nsymbol = 'u'\n[acronyms.cfd]\nshort = 'CFD'\nlong = 'computational fluid dynamics'\n[acronyms.blq.bl]\nshort = 'BL'\nlong = 'boundary layer'\n";

const AWKWARD: &str = r"Specials: 100% of A&B, a_b, #1, $5, {braces}, ~tilde, ^hat, back\slash, <x>.";
const AWKWARD_LATEX: &str = r"Specials: 100\% of A\&B, a\_b, \#1, \$5, \{braces\}, \textasciitilde{}tilde, \textasciicircum{}hat, back\textbackslash{}slash, \textless{}x\textgreater{}.";

fn with_class(mut paper: Paper, class: &str) -> Paper {
    if !class.is_empty() {
        paper.layout.latex_class = Some(LatexClass { name: class.into(), ..Default::default() });
    }
    paper
}

/// A document with every kind of block, styled and awkward text,
/// references of every kind and figures of every kind of file.
pub(crate) fn everything(class: &str) -> Paper {
    let meta = Meta {
        title: "Costs & benefits of 100% wave_tanks".into(),
        authors: vec![
            Author {
                name: "Jean-Pierre O'Neil".into(),
                affiliations: vec![0, 1],
                email: "jp_oneil@example.org".into(),
                corresponding: true,
            },
            Author { name: "Ada Lovelace".into(), affiliations: vec![1], ..Default::default() },
            Author { name: "Joseph Fourier".into(), affiliations: vec![7], ..Default::default() },
        ],
        affiliations: vec!["Waves & Tanks Lab, Somewhere".into(), "Institute #2".into()],
        abstract_text: "We test everything, with $x^2$ and @smith2020, at 50% cost.".into(),
        keywords: vec!["waves".into(), "R&D".into()],
        date: "June 2026".into(),
        language: "en".into(),
        track_changes: false,
    };
    let mut p = with_class(Paper { meta, ..Default::default() }, class);
    p.bibliography = Some(Bibliography { file: "refs.bib".into(), style: "ieee".into() });
    let run = |text: &str| Run::plain(text);
    p.push(BlockKind::Heading {
        level: 1,
        runs: vec![run("Introduction")],
        numbered: true,
        label: "sec:intro".into(),
        appendix: false,
    });
    p.paragraph(AWKWARD);
    p.push(BlockKind::Paragraph(Paragraph {
        runs: vec![
            run("Plain, "),
            Run { bold: true, ..run("bold") },
            Run { italic: true, ..run(" italic") },
            Run { color: Some(Color::rgb(0xCC, 0, 0)), ..run("red") },
            Run { size: Some(8.0), ..run("small") },
            Run { font: Some("Comic Sans MS".into()), ..run("odd") },
            Run { font: Some("DejaVu Sans Mono".into()), ..run("code_1") },
            Run { math: true, ..run("a + b") },
            run("\n"),
            run("next line"),
        ],
        ..Default::default()
    }));
    p.paragraph(
        "See @sec:intro, @eq:energy, @fig:tank and @tab:data; cited in @smith2020 @doe:book-1. A @cfd run with @blq.bl and @{velocity}; mail me@smith2020.org or @unknown.",
    );
    p.push(BlockKind::Paragraph(Paragraph { align: Align::Center, ..Paragraph::plain("Centred.") }));
    p.push(BlockKind::Heading {
        level: 2,
        runs: vec![run("Lists & more")],
        numbered: true,
        label: String::new(),
        appendix: false,
    });
    let item = |level: u8, ordered: bool, text: &str| BlockKind::ListItem {
        level,
        ordered,
        runs: vec![run(text)],
        start: None,
    };
    p.push(item(0, false, "first"));
    p.push(item(1, true, "sub one"));
    p.push(item(1, true, "sub two"));
    p.push(item(0, false, "second"));
    p.push(item(0, true, "numbered"));
    p.push(item(2, false, "deep"));
    p.equation("E = m c^2", "eq:energy");
    p.push(BlockKind::Equation { source: "a &= b + c \\\n  &= d".into(), numbered: false, label: String::new() });
    let figure = |src: &str, label: &str| BlockKind::Figure {
        src: src.into(),
        caption: vec![Run::plain("The tank, 50% full.")],
        label: label.into(),
        width: Some(0.8),
        panels: vec![],
        alt: if label.is_empty() { String::new() } else { "A tank of water, 50% full & calm".into() },
        landscape: false,
        wide: false,
        crop: None,
    };
    p.push(figure("assets/tank.png", "fig:tank"));
    p.push(figure("assets/plot.svg", ""));
    p.push(figure("figures/sketch.typ", ""));
    p.push(figure("figures/drawing.fig.json", ""));
    p.push(figure("assets/missing.png", ""));
    p.push(figure("assets/anim.gif", ""));
    p.push(BlockKind::Figure {
        src: String::new(),
        caption: vec![Run::plain("Two panels.")],
        label: "fig:panels".into(),
        width: None,
        panels: vec![
            deck_core::paper::Panel {
                src: "assets/tank.png".into(),
                caption: vec![run("Calm.")],
                label: "fig:calm".into(),
            },
            deck_core::paper::Panel { src: "assets/plot.svg".into(), caption: vec![], label: String::new() },
        ],
        alt: String::new(),
        landscape: false,
        wide: false,
        crop: None,
    });
    p.paragraph("Panel @fig:calm of @fig:panels.");
    p.push(BlockKind::Table {
        align: vec![],
        rows: vec![
            vec![vec![run("Name_1")], vec![run("Share")]],
            vec![vec![run("A&B")], vec![run("50%")]],
            vec![vec![run("alone")]],
        ],
        header: true,
        caption: vec![run("Data & more.")],
        label: "tab:data".into(),
        spans: vec![],
        widths: vec![],
        landscape: false,
        wide: false,
    });
    p.push(BlockKind::Raw { typst: "#pagebreak()".into(), latex: "\\clearpage".into() });
    p.push(BlockKind::Raw { typst: "#circle(radius: 1cm)".into(), latex: String::new() });
    p.push(BlockKind::Heading {
        level: 1,
        runs: vec![run("Acknowledgements")],
        numbered: false,
        label: String::new(),
        appendix: false,
    });
    p.paragraph("Thanks.");
    p
}

/// A folder for the document of [`everything`], and one to export to.
pub(crate) fn folders(name: &str) -> (PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("decker-paper-latex-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let dir = base.join("paper");
    for sub in ["typst", "assets", "figures"] {
        std::fs::create_dir_all(dir.join(sub)).unwrap();
    }
    std::fs::write(dir.join("typst/refs.bib"), BIB).unwrap();
    std::fs::write(dir.join("notations.toml"), NOTATIONS).unwrap();
    std::fs::write(dir.join("assets/tank.png"), PNG).unwrap();
    std::fs::write(dir.join("assets/anim.gif"), b"GIF89a").unwrap();
    std::fs::write(
        dir.join("assets/plot.svg"),
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20" viewBox="0 0 40 20"><rect width="40" height="20" fill="red"/></svg>"#,
    )
    .unwrap();
    std::fs::write(dir.join("figures/sketch.typ"), "#rect(width: 2cm, height: 1cm)\n").unwrap();
    std::fs::write(
        dir.join("figures/drawing.fig.json"),
        r#"{"version": 1, "width": 200, "height": 80, "elements": [
            {"type": "shape", "rect": {"x": 10, "y": 10, "w": 100, "h": 60}},
            {"type": "image", "rect": {"x": 120, "y": 10, "w": 40, "h": 20}, "src": "assets/tank.png"}]}"#,
    )
    .unwrap();
    (dir, base.join("latex"))
}

/// Asserts that `needles` are in `text`, in this order.
#[track_caller]
fn in_order(text: &str, needles: &[&str]) {
    let mut from = 0;
    for needle in needles {
        match text[from..].find(needle) {
            Some(i) => from += i + needle.len(),
            None => panic!("`{needle}` is missing or out of order in:\n{text}"),
        }
    }
}

#[test]
fn escapes_text() {
    assert_eq!(escape(AWKWARD), AWKWARD_LATEX);
    assert_eq!(escape("5 °C ≤ T, 3 µm"), "5 \\textdegree{}C $\\leq$ T, 3 \\textmu{}m");
    assert_eq!(inline_math("a $x$ b $ c"), [(false, "a "), (true, "x"), (false, " b $ c")]);
}

#[test]
fn footnotes_become_footnotes() {
    let mut paper = Paper::default();
    paper.equation("a = b", "eq:one");
    paper.paragraph("Deep water^[See @eq:one and $k h$, 100%.] is far.");
    let tex = main_tex(&paper, &Sources::default()).0;
    assert!(tex.contains("Deep water\\footnote{See \\eqref{eq:one} and $k h$, 100\\%.} is far."), "{tex}");
}

#[test]
fn links_are_hrefs_or_urls() {
    let mut paper = Paper::default();
    paper.paragraph("Read [the guide](https://x.org/a#b_c%20d) or www.y.org, [50% off](https://z.org).");
    let tex = main_tex(&paper, &Sources::default()).0;
    assert!(
        tex.contains("Read \\href{https://x.org/a\\#b_c\\%20d}{the guide} or \\href{https://www.y.org}{\\nolinkurl{www.y.org}}, \\href{https://z.org}{50\\% off}."),
        "{tex}"
    );
    assert!(tex.contains("\\usepackage{hyperref}"), "{tex}");
    // A class without hyperref: the address in a footnote, with url.
    let tex = main_tex(&with_class(paper, "jfm"), &Sources::default()).0;
    assert!(tex.contains("Read the guide\\footnote{\\url{https://x.org/a\\#b_c\\%20d}}"), "{tex}");
    assert!(tex.contains("\\usepackage{url}"), "{tex}");
}

/// A paragraph with every character style.
pub fn character_styles() -> Paper {
    use deck_core::model::{Paragraph, Script};
    let mut paper = Paper::default();
    let runs = vec![
        Run::plain("E = mc"),
        Run { text: "2".into(), script: Script::Super, ..Run::default() },
        Run::plain(", H"),
        Run { text: "2".into(), script: Script::Sub, ..Run::default() },
        Run::plain("O, "),
        Run { text: "under".into(), underline: true, ..Run::default() },
        Run::plain(" and "),
        Run { text: "struck".into(), strike: true, bold: true, ..Run::default() },
        Run::plain(" in "),
        Run { text: "Small Caps".into(), smallcaps: true, ..Run::default() },
        Run::plain(", "),
        Run { text: "marked".into(), highlight: true, ..Run::default() },
        Run::plain("."),
    ];
    paper.push(BlockKind::Paragraph(Paragraph { runs, ..Default::default() }));
    paper
}

/// Tracked changes of two authors and of none, with struck text beside
/// them (ulem and changes together).
pub fn tracked_changes() -> Paper {
    use deck_core::model::{Paragraph, Revision, RevisionKind};
    let mut paper = Paper::default();
    let revision = |kind, author: &str| Some(Revision { kind, author: author.into(), date: String::new() });
    let runs = vec![
        Run::plain("Deep "),
        Run { text: "cold ".into(), revision: revision(RevisionKind::Insertion, "Ana Ruiz"), ..Run::default() },
        Run { text: "warm ".into(), revision: revision(RevisionKind::Deletion, "Bo"), ..Run::default() },
        Run { text: "and 100% ".into(), revision: revision(RevisionKind::Insertion, ""), ..Run::default() },
        Run { text: "struck".into(), strike: true, ..Run::default() },
        Run::plain(" water."),
    ];
    paper.push(BlockKind::Paragraph(Paragraph { runs, ..Default::default() }));
    paper
}

/// A document with listings: one with a language, a caption and a label,
/// one of plain text.
pub fn listings() -> Paper {
    let mut paper = Paper::default();
    paper.paragraph("The solver is in @lst:solve.");
    paper.push(BlockKind::Code {
        source: "def solve(a, b):\n    return b / a  # {braces} \\ and `ticks`\n".into(),
        language: "python".into(),
        caption: vec![
            Run::plain("The "),
            Run { text: "solver".into(), italic: true, ..Run::default() },
            Run::plain("."),
        ],
        label: "lst:solve".into(),
    });
    paper.push(BlockKind::Code {
        source: "  plain [text]".into(),
        language: String::new(),
        caption: vec![],
        label: String::new(),
    });
    paper.paragraph("After.");
    paper
}

/// A document with a wide table on a landscape page between paragraphs.
pub fn sideways() -> Paper {
    let mut paper = Paper::default();
    paper.paragraph("Before the table.");
    let cell = |t: &str| vec![Run::plain(t)];
    paper.push(BlockKind::Table {
        rows: vec![vec![cell("Depth"), cell("Speed")], vec![cell("2"), cell("0.44")]],
        header: true,
        align: vec![],
        spans: vec![],
        widths: vec![],
        caption: vec![Run::plain("Wide.")],
        label: "tab:wide".into(),
        landscape: true,
        wide: false,
    });
    paper.paragraph("After the table.");
    paper
}

/// Which blocks of a document are on landscape pages.
pub(crate) fn turned(paper: &Paper) -> Vec<(String, bool)> {
    paper
        .blocks
        .iter()
        .map(|b| (b.text().lines().next().unwrap_or("").to_string(), b.landscape()))
        .filter(|(t, _)| !t.trim().is_empty())
        .collect()
}

#[test]
fn landscape_pages_are_pdflscape_s() {
    let paper = sideways();
    let tex = main_tex(&paper, &Sources::default()).0;
    assert!(tex.contains("\\usepackage{pdflscape}"), "{tex}");
    assert!(tex.contains("\\begin{landscape}\n\\begin{table}"), "{tex}");
    assert!(tex.contains("\\end{table}\n\n\\end{landscape}"), "{tex}");
    let back = crate::paper_from_latex::read_latex(&tex, std::path::Path::new("/nowhere")).unwrap().paper;
    assert_eq!(turned(&back), turned(&paper));
    let rotated = "\\begin{document}\nText.\n\\begin{sidewaystable}\n\\begin{tabular}{ll}a & b\\\\\\end{tabular}\n\\caption{Turned.}\n\\end{sidewaystable}\n\\end{document}";
    let back = crate::paper_from_latex::read_latex(rotated, std::path::Path::new("/nowhere")).unwrap().paper;
    assert!(
        back.blocks.iter().any(|b| matches!(b.kind, BlockKind::Table { landscape: true, .. })),
        "{:?}",
        back.blocks
    );
}

/// A two-column document with a table across the columns.
pub fn across() -> Paper {
    let mut paper = Paper::default();
    paper.layout.columns = 2;
    paper.paragraph("Before the table.");
    let cell = |t: &str| vec![Run::plain(t)];
    paper.push(BlockKind::Table {
        rows: vec![vec![cell("Depth"), cell("Speed")], vec![cell("2"), cell("0.44")]],
        header: true,
        align: vec![],
        spans: vec![],
        widths: vec![0.5, 0.5],
        caption: vec![Run::plain("Across.")],
        label: "tab:across".into(),
        landscape: false,
        wide: true,
    });
    paper.paragraph("After the table.");
    paper
}

#[test]
fn tables_across_the_columns_are_starred_floats() {
    let paper = across();
    let tex = main_tex(&paper, &Sources::default()).0;
    assert!(tex.contains("\\begin{table*}") && tex.contains("\\end{table*}"), "{tex}");
    let back = crate::paper_from_latex::read_latex(&tex, std::path::Path::new("/nowhere")).unwrap().paper;
    assert!(back.blocks.iter().any(|b| matches!(b.kind, BlockKind::Table { wide: true, .. })), "{:?}", back.blocks);
    let figure = "\\begin{document}\nText.\n\\begin{figure*}\n\\includegraphics{tank.png}\n\\caption{Wide.}\n\\end{figure*}\n\\end{document}";
    let back = crate::paper_from_latex::read_latex(figure, std::path::Path::new("/nowhere")).unwrap().paper;
    assert!(back.blocks.iter().any(|b| matches!(b.kind, BlockKind::Figure { wide: true, .. })), "{:?}", back.blocks);
    // pdfLaTeX typesets it.
    if std::process::Command::new("pdflatex").arg("--version").output().is_ok() {
        let dir = std::env::temp_dir().join(format!("decker-across-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("main.tex"), &tex).unwrap();
        let run = std::process::Command::new("pdflatex")
            .args(["-interaction=nonstopmode", "-halt-on-error", "main.tex"])
            .current_dir(&dir)
            .output()
            .unwrap();
        assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stdout));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// A document that refers to the page of a table, after a page break.
pub fn page_references() -> Paper {
    let mut paper = Paper::default();
    paper.paragraph("See @tab:far, on @tab:far[page].");
    paper.push(deck_core::paper::page_break());
    let cell = |t: &str| vec![Run::plain(t)];
    paper.push(BlockKind::Table {
        rows: vec![vec![cell("a"), cell("b")]],
        header: true,
        align: vec![],
        spans: vec![],
        widths: vec![],
        caption: vec![Run::plain("Far.")],
        label: "tab:far".into(),
        landscape: false,
        wide: false,
    });
    paper
}

#[test]
fn references_to_pages_are_pagerefs() {
    let paper = page_references();
    let tex = main_tex(&paper, &Sources::default()).0;
    assert!(tex.contains("on page~\\pageref{tab:far}."), "{tex}");
    let back = crate::paper_from_latex::read_latex(&tex, std::path::Path::new("/nowhere")).unwrap().paper;
    assert_eq!(back.blocks[0].text(), "See @tab:far, on @tab:far[page].");
}

/// A document with a table of 41 rows, longer than a page.
pub fn long_table() -> Paper {
    let mut paper = Paper::default();
    paper.paragraph("See @tab:squares.");
    let cell = |t: String| vec![Run::plain(t)];
    let mut rows = vec![vec![cell("n".into()), cell("Square".into())]];
    rows.extend((1..=40).map(|n: u32| vec![cell(n.to_string()), cell((n * n).to_string())]));
    paper.push(BlockKind::Table {
        rows,
        header: true,
        align: vec![],
        spans: vec![],
        widths: vec![],
        caption: vec![Run::plain("Squares.")],
        label: "tab:squares".into(),
        landscape: false,
        wide: false,
    });
    paper
}

#[test]
fn long_tables_are_longtables() {
    let paper = long_table();
    let tex = main_tex(&paper, &Sources::default()).0;
    assert!(tex.contains("\\usepackage{longtable}"), "{tex}");
    assert!(tex.contains("\\begin{longtable}{ll}\n  \\caption{Squares.}\\label{tab:squares}\\\\\n  \\toprule\n  n & Square \\\\\n  \\midrule\n  \\endfirsthead"), "{tex}");
    let back = crate::paper_from_latex::read_latex(&tex, std::path::Path::new("/nowhere")).unwrap().paper;
    let table = |p: &Paper| p.blocks.iter().find(|b| matches!(b.kind, BlockKind::Table { .. })).map(|b| b.kind.clone());
    assert_eq!(table(&back), table(&paper));
}

/// A document with quotations: two paragraphs of one, with italics, and
/// a short one.
pub fn quotations() -> Paper {
    let mut paper = Paper::default();
    paper.paragraph("As Fourier wrote:");
    let italic = Run { text: "waves".into(), italic: true, ..Run::default() };
    paper.push(BlockKind::Quote { runs: vec![Run::plain("Heat, like "), italic, Run::plain(", spreads.")] });
    paper.push(BlockKind::Quote { runs: vec![Run::plain("Nothing is lost.")] });
    paper.paragraph("After.");
    paper
}

/// A document with paragraphs in styles of its own: two in `note` (one
/// with italics), one in `key-point`, and a passage in the character
/// style `term`.
pub fn styled() -> Paper {
    let mut paper = Paper {
        math_preamble: "#let note(body) = block(fill: luma(240), inset: 8pt, body)\n#let key-point(it) = strong(it)\n\
                        #let term(it) = text(fill: blue, it)\n"
            .into(),
        ..Default::default()
    };

    paper.paragraph("Before.");
    let italic = Run { text: "waves".into(), italic: true, ..Run::default() };
    paper.push(BlockKind::Styled { style: "note".into(), runs: vec![Run::plain("Mind the "), italic] });
    paper.push(BlockKind::Styled { style: "key-point".into(), runs: vec![Run::plain("Heat spreads.")] });
    paper.push(BlockKind::Styled { style: "note".into(), runs: vec![Run::plain("Again.")] });
    let term = Run { text: "soliton".into(), style: Some("term".into()), ..Run::default() };
    paper.push(BlockKind::Paragraph(deck_core::model::Paragraph {
        runs: vec![Run::plain("After the "), term, Run::plain(".")],
        ..Default::default()
    }));
    paper
}

/// What a document of styles comes back as: its blocks, and a definition
/// for each style.
pub(crate) fn same_styles(back: &Paper, paper: &Paper) {
    let kinds = |p: &Paper| p.blocks.iter().map(|b| b.kind.clone()).collect::<Vec<_>>();
    assert_eq!(kinds(back), kinds(paper));
    let mut styles = back.paragraph_styles();
    styles.sort();
    assert_eq!(styles, ["key-point", "note", "term"], "{}", back.math_preamble);
}

/// The alternative text of a picture goes to LaTeX (`alt`, known to older
/// LaTeX too) and Typst, and comes back from each.
#[cfg(feature = "typst")]
#[test]
fn pictures_keep_their_alternative_text() {
    let alt = "A tank of water, 50% full & calm";
    let tex = "\\documentclass{article}\\usepackage{graphicx}\\begin{document}\n\\begin{figure}\n\\includegraphics[width=0.5\\linewidth,alt={A tank of water, 50\\% full \\& calm}]{tank.png}\n\\caption{Tank.}\n\\end{figure}\n\\end{document}\n";
    let import = crate::paper_from_latex::read_latex(tex, std::path::Path::new("/nowhere")).unwrap();
    let Some(BlockKind::Figure { alt: read, .. }) =
        import.paper.blocks.iter().map(|b| &b.kind).find(|k| matches!(k, BlockKind::Figure { .. }))
    else {
        panic!("{:?}", import.paper.blocks)
    };
    assert_eq!(read, alt);
    let source = deck_typst::Engine::new().paper_source(&import.paper);
    assert!(source.contains(&format!("alt: \"{alt}\"")), "{source}");
    let (dir, out) = folders("alt-typst");
    let _ = deck_typst::Engine::for_deck(&dir).export_paper_project(&import.paper, &out);
    let project = std::fs::read_to_string(out.join("main.typ")).unwrap();
    let back = crate::paper_from_typst::read_typst(&project, &out).unwrap();
    assert!(
        back.paper.blocks.iter().any(|b| matches!(&b.kind, BlockKind::Figure { alt: a, .. } if a == alt)),
        "{:?} {:?}",
        back.paper.blocks,
        back.warnings
    );
}

#[test]
fn paragraph_styles_are_environments() {
    let paper = styled();
    let (tex, warnings) = main_tex(&paper, &Sources::default());
    assert!(tex.contains("\\begin{note}\nMind the \\textit{waves}\n\\end{note}"), "{tex}");
    assert!(tex.contains("\\@ifundefined{key-point}{\\newenvironment{key-point}{\\par}{\\par}}{}"), "{tex}");
    assert_eq!(tex.matches("\\newenvironment{note}").count(), 1);
    assert!(tex.contains("After the \\term{soliton}."), "{tex}");
    assert!(tex.contains("\\providecommand\\term[1]{#1}"), "{tex}");
    let import = crate::paper_from_latex::read_latex(&tex, std::path::Path::new("/nowhere")).unwrap();
    same_styles(&import.paper, &paper);
    assert!(import.warnings.iter().any(|w| w.contains("note")), "{:?}", import.warnings);
    let _ = warnings;
}

#[test]
fn quotations_are_quote_environments() {
    let paper = quotations();
    let tex = main_tex(&paper, &Sources::default()).0;
    assert!(tex.contains("\\begin{quote}\nHeat, like \\textit{waves}, spreads.\n\\end{quote}"), "{tex}");
    let back = crate::paper_from_latex::read_latex(&tex, std::path::Path::new("/nowhere")).unwrap().paper;
    let kinds = |p: &Paper| p.blocks.iter().map(|b| b.kind.clone()).collect::<Vec<_>>();
    assert_eq!(kinds(&back), kinds(&paper));
}

/// A document with theorems: a theorem with a name and a label, its
/// proof, a definition referred to.
pub fn theorems() -> Paper {
    let mut paper = Paper::default();
    paper.paragraph("By @thm:main and @def:wave.");
    let theorem = |kind: &str, name: &str, text: &str, label: &str| BlockKind::Theorem {
        kind: kind.into(),
        name: name.into(),
        runs: vec![Run::plain(text)],
        label: label.into(),
    };
    paper.push(theorem("theorem", "Stokes", "Every $x$ is fine.", "thm:main"));
    paper.push(theorem("proof", "", "Obvious.", ""));
    paper.push(theorem("definition", "", "A wave travels.", "def:wave"));
    paper
}

#[test]
fn theorems_are_amsthm_environments() {
    let (tex, warnings) = main_tex(&theorems(), &Sources::default());
    in_order(
        &tex,
        &[
            "\\@ifundefined{proof}{\\usepackage{amsthm}}{}",
            "\\@ifundefined{theorem}{\\newtheorem{theorem}{Theorem}}{}",
            "\\@ifundefined{theoremstyle}{}{\\theoremstyle{definition}}",
            "\\@ifundefined{definition}{\\newtheorem{definition}[theorem]{Definition}}{}",
            "By Theorem~\\ref{thm:main} and Definition~\\ref{def:wave}.",
            "\\begin{theorem}[Stokes]\\label{thm:main}\nEvery $x$ is fine.\n\\end{theorem}",
            "\\begin{proof}\nObvious.\n\\end{proof}",
            "\\begin{definition}\\label{def:wave}\nA wave travels.\n\\end{definition}",
        ],
    );
    assert!(warnings.is_empty(), "{warnings:?}");
}

#[test]
fn listings_are_lstlistings() {
    let (tex, warnings) = main_tex(&listings(), &Sources::default());
    in_order(
        &tex,
        &[
            "\\usepackage{listings}",
            "\\lstset{basicstyle=\\ttfamily\\small",
            "The solver is in Listing~\\ref{lst:solve}.",
            "\\begin{lstlisting}[language=Python, caption={The \\textit{solver}.}, label={lst:solve}]\ndef solve(a, b):\n    return b / a  # {braces} \\ and `ticks`\n\\end{lstlisting}",
            "\\begin{lstlisting}\n  plain [text]\n\\end{lstlisting}",
        ],
    );
    assert!(warnings.is_empty(), "{warnings:?}");
    let (_, warnings) = main_tex(
        &Paper {
            blocks: vec![deck_core::paper::Block {
                id: 1,
                kind: BlockKind::Code {
                    source: "é".into(),
                    language: "cobol".into(),
                    caption: vec![],
                    label: String::new(),
                },
            }],
            ..Paper::default()
        },
        &Sources::default(),
    );
    assert_eq!(warnings.len(), 2, "{warnings:?}");
}

#[test]
fn character_styles_are_latex_commands() {
    let tex = main_tex(&character_styles(), &Sources::default()).0;
    assert!(
        tex.contains("E = mc\\textsuperscript{2}, H\\textsubscript{2}O, \\uline{under} and \\sout{\\textbf{struck}} in \\textsc{Small Caps}, \\hl{marked}."),
        "{tex}"
    );
    assert!(tex.contains("\\usepackage[normalem]{ulem}"), "{tex}");
    assert!(!main_tex(&everything(""), &Sources::default()).0.contains("ulem"));
    assert!(tex.contains("\\usepackage{soul}") && tex.contains("\\usepackage{xcolor}"), "{tex}");
}

#[test]
fn cuts_display_formulas_into_lines_and_cells() {
    assert_eq!(equation_rows("E = m c^2"), [["E = m c^2"]]);
    assert_eq!(equation_rows("a &= b \\\n &= c \\"), [["a", "= b"], ["", "= c"]]);
    // Line breaks and alignment points of a nested structure stay in their cell.
    assert_eq!(
        equation_rows("f(x) = cases(1 &\"if\" x > 0, 0 &\"else\")"),
        [["f(x) = cases(1 &\"if\" x > 0, 0 &\"else\")"]]
    );
    assert_eq!(equation_rows("a \\& b"), [["a \\& b"]]);
}

#[test]
fn the_sample_as_an_article() {
    let (tex, warnings) = main_tex(&Paper::sample(2), &Sources::default());
    in_order(
        &tex,
        &[
            "\\documentclass",
            "\\title{Waves in a tank}",
            "\\author[1]{Ada Lovelace\\thanks{Corresponding author: \\texttt{ada@example.org}}}",
            "\\author[1,2]{Joseph Fourier}",
            "\\affil[1]{Department of Waves, University of Somewhere}",
            "\\affil[2]{Institute of Heat}",
            "\\date{}",
            "\\begin{document}",
            "\\maketitle",
            "\\begin{abstract}\nWe measure how fast waves travel",
            "\\end{abstract}",
            "\\noindent\\textbf{Keywords:} surface waves, dispersion",
            "\\section{Section 1}",
            "In shallow water the speed depends on depth only, $",
            "\\subsection{Method}",
            "\\begin{itemize}\n  \\item a wavemaker at one end;\n  \\item probes every metre, see \\eqref{eq:dispersion}.\n\\end{itemize}",
            "\\begin{equation}\n",
            "  \\label{eq:dispersion}\n\\end{equation}",
            "\\begin{table}[htbp]\n  \\centering\n  \\caption{Measured speeds.}\n  \\label{tab:speeds}\n  \\begin{tabular}{ll}\n    \\toprule\n    Depth (cm) & Speed (m/s) \\\\\n    \\midrule\n    2 & 0.44 \\\\\n    10 & 0.99 \\\\\n    \\bottomrule\n  \\end{tabular}\n\\end{table}",
            "\\section{Section 2}",
            "\\end{document}",
        ],
    );
    assert!(tex.contains("{authblk}") && tex.contains("{booktabs}") && tex.contains("{amsmath}"), "{tex}");
    assert_eq!(tex.matches("\\begin{equation}").count(), 2);
    assert_eq!(tex.matches("\\label{").count(), 2);
    assert!(!tex.contains("\\bibliography"), "no bibliography, no list of references");
    // Formulas that cannot be converted are the only thing to report.
    assert!(warnings.iter().all(|w| w.contains("formula")), "{warnings:?}");
}

#[test]
fn the_sample_for_jfm() {
    let (tex, warnings) = main_tex(&with_class(Paper::sample(2), "jfm"), &Sources::default());
    in_order(
        &tex,
        &[
            "\\documentclass",
            "\\shorttitle{Waves in a tank}",
            "\\shortauthor{A. Lovelace and J. Fourier}",
            "\\title{Waves in a tank}",
            "\\author{Ada Lovelace\\aff{1}\n  \\corresp{\\email{ada@example.org}}\n  \\and Joseph Fourier\\aff{1,2}}",
            "\\affiliation{\\aff{1}Department of Waves, University of Somewhere\n\\aff{2}Institute of Heat}",
            "\\begin{document}",
            "\\maketitle",
            "\\begin{abstract}",
            "\\end{abstract}",
            "\\begin{keywords}\nsurface waves, dispersion\n\\end{keywords}",
            "\\section{Section 1}",
            "\\subsection{Method}",
            "\\item probes every metre, see \\eqref{eq:dispersion}.",
            "\\begin{table}\n  \\centering\n  \\begin{tabular}{ll}",
            "\\end{tabular}\n  \\caption{Measured speeds.}\n  \\label{tab:speeds}\n\\end{table}",
            "\\end{document}",
        ],
    );
    assert!(tex.lines().any(|l| l.starts_with("\\documentclass") && l.ends_with("{jfm}")), "{tex}");
    assert!(!tex.contains("authblk") && !tex.contains("\\date{"), "{tex}");
    assert!(warnings.iter().all(|w| w.contains("formula")), "{warnings:?}");
}

#[test]
fn an_unknown_class_is_written_like_article() {
    let (tex, _) = main_tex(&with_class(Paper::sample(1), "scrartcl"), &Sources::default());
    assert!(tex.lines().any(|l| l.starts_with("\\documentclass") && l.ends_with("{scrartcl}")), "{tex}");
    in_order(&tex, &["\\author[1]{Ada Lovelace", "\\affil[1]{", "\\begin{document}", "\\maketitle"]);
}

#[test]
fn the_sample_for_elsevier() {
    let (tex, _) = main_tex(&with_class(Paper::sample(1), "elsarticle"), &Sources::default());
    in_order(
        &tex,
        &[
            "{elsarticle}",
            "\\begin{document}",
            "\\begin{frontmatter}",
            "\\title{Waves in a tank}",
            "\\author[1]{Ada Lovelace\\corref{cor}}\n\\ead{ada@example.org}",
            "\\author[1,2]{Joseph Fourier}",
            "\\cortext[cor]{Corresponding author}",
            "\\address[1]{Department of Waves, University of Somewhere}\n\\address[2]{Institute of Heat}",
            "\\begin{abstract}",
            "\\end{abstract}",
            "\\begin{keyword}\nsurface waves \\sep dispersion\n\\end{keyword}",
            "\\end{frontmatter}",
            "\\section{Section 1}",
        ],
    );
    assert!(!tex.contains("authblk") && !tex.contains("\\maketitle"), "{tex}");
    // An author–date style asks the class for it.
    let mut paper = with_class(Paper::sample(1), "elsarticle");
    paper.bibliography = Some(Bibliography { file: "refs.bib".into(), style: "apa".into() });
    paper.paragraph("As @smith2020 shows.");
    let sources =
        Sources { bib_keys: vec!["smith2020".into()], bibliography: Some("refs".into()), ..Default::default() };
    let (tex, _) = main_tex(&paper, &sources);
    in_order(
        &tex,
        &[
            "\\biboptions{authoryear}",
            "\\begin{document}",
            "\\citep{smith2020}",
            "\\bibliographystyle{elsarticle-harv}",
        ],
    );
    assert!(!tex.contains("{natbib}"), "the class brings natbib:\n{tex}");
}

#[test]
fn the_sample_for_revtex() {
    let mut paper = with_class(Paper::sample(1), "revtex4-2");
    paper.layout.latex_class.as_mut().unwrap().options = vec!["aps".into(), "prl".into(), "reprint".into()];
    let (tex, _) = main_tex(&paper, &Sources::default());
    in_order(
        &tex,
        &[
            "\\documentclass[aps,prl,reprint]{revtex4-2}",
            "\\begin{document}",
            "\\title{Waves in a tank}",
            "\\author{Ada Lovelace}\n\\email[Corresponding author: ]{ada@example.org}\n\\affiliation{Department of Waves, University of Somewhere}",
            "\\author{Joseph Fourier}\n\\affiliation{Department of Waves, University of Somewhere}\n\\affiliation{Institute of Heat}",
            "\\begin{abstract}",
            "\\end{abstract}\n\\keywords{surface waves, dispersion}\n\\maketitle",
            "\\section{Section 1}",
        ],
    );
    assert!(!tex.contains("authblk"), "{tex}");
}

#[test]
fn the_sample_for_ieee() {
    let (tex, _) = main_tex(&with_class(Paper::sample(1), "IEEEtran"), &Sources::default());
    in_order(
        &tex,
        &[
            "{IEEEtran}",
            "\\title{Waves in a tank}",
            "\\author{Ada Lovelace and Joseph Fourier%\n\\thanks{Ada Lovelace is with Department of Waves, University of Somewhere (e-mail: ada@example.org).}%\n\\thanks{Joseph Fourier is with Department of Waves, University of Somewhere, and with Institute of Heat.}}",
            "\\begin{document}",
            "\\maketitle",
            "\\begin{abstract}",
            "\\begin{IEEEkeywords}\nsurface waves, dispersion\n\\end{IEEEkeywords}",
            "\\begin{table}[!t]",
        ],
    );
    let mut paper = with_class(Paper::sample(1), "IEEEtran");
    paper.layout.latex_class.as_mut().unwrap().options = vec!["conference".into()];
    let (tex, _) = main_tex(&paper, &Sources::default());
    in_order(
        &tex,
        &[
            "\\documentclass[conference]{IEEEtran}",
            "\\author{\\IEEEauthorblockN{Ada Lovelace\\IEEEauthorrefmark{1} and Joseph Fourier\\IEEEauthorrefmark{1}\\IEEEauthorrefmark{2}}",
            "\\IEEEauthorblockA{\\IEEEauthorrefmark{1}Department of Waves, University of Somewhere}",
            "\\IEEEauthorblockA{\\IEEEauthorrefmark{2}Institute of Heat}",
            "\\IEEEauthorblockA{ada@example.org}}",
        ],
    );
    assert!(!tex.contains("\\thanks"), "{tex}");
}

#[test]
fn the_sample_for_springer_and_the_ams() {
    let (tex, _) = main_tex(&with_class(Paper::sample(1), "llncs"), &Sources::default());
    in_order(
        &tex,
        &[
            "{llncs}",
            "\\title{Waves in a tank}",
            "\\author{Ada Lovelace\\inst{1} \\and\n  Joseph Fourier\\inst{1,2}}",
            "\\institute{Department of Waves, University of Somewhere\\\\\n  \\email{ada@example.org} \\and\n  Institute of Heat}",
            "\\begin{document}",
            "\\maketitle",
            "\\begin{abstract}",
            "\\keywords{surface waves \\and dispersion}\n\\end{abstract}",
        ],
    );
    let (tex, _) = main_tex(&with_class(Paper::sample(1), "amsart"), &Sources::default());
    in_order(
        &tex,
        &[
            "{amsart}",
            "\\title{Waves in a tank}",
            "\\author{Ada Lovelace}\n\\address{Department of Waves, University of Somewhere}\n\\email{ada@example.org}",
            "\\author{Joseph Fourier}\n\\address{Department of Waves, University of Somewhere}\n\\address{Institute of Heat}",
            "\\keywords{surface waves, dispersion}",
            "\\begin{document}",
            "\\begin{abstract}",
            "\\end{abstract}\n\\maketitle",
        ],
    );
    assert!(!tex.contains("authblk"), "{tex}");
}

#[test]
fn the_sample_for_acm_and_springer_journals() {
    let (tex, warnings) = main_tex(&with_class(Paper::sample(1), "acmart"), &Sources::default());
    assert!(warnings.iter().any(|w| w.contains("1 of them have none")), "{warnings:?}");
    in_order(
        &tex,
        &[
            "{acmart}",
            "\\title{Waves in a tank}",
            "\\author{Ada Lovelace}\n\\email{ada@example.org}\n\\affiliation{\\institution{Department of Waves}\\country{University of Somewhere}}",
            "\\author{Joseph Fourier}",
            "\\affiliation{\\institution{Institute of Heat}\\country{{}}} % ACM asks for the country",
            "\\keywords{surface waves, dispersion}",
            "\\begin{document}",
            "\\begin{abstract}",
            "\\end{abstract}\n\\maketitle",
        ],
    );
    assert!(!tex.contains("{amssymb}") && !tex.contains("{hyperref}") && !tex.contains("{authblk}"), "{tex}");

    let (tex, _) = main_tex(&with_class(Paper::sample(1), "svjour3"), &Sources::default());
    in_order(
        &tex,
        &[
            "{svjour3}",
            "\\title{Waves in a tank}",
            "\\author{Ada Lovelace \\and Joseph Fourier}",
            "\\institute{Ada Lovelace \\at Department of Waves, University of Somewhere \\\\\n  \\email{ada@example.org} \\and\n  Joseph Fourier \\at Department of Waves, University of Somewhere \\\\ Institute of Heat}",
            "\\begin{document}",
            "\\maketitle",
            "\\keywords{surface waves \\and dispersion}\n\\end{abstract}",
        ],
    );
}

/// A document with a section, then two appendices referred to.
pub(crate) fn with_appendices(class: &str) -> Paper {
    let mut paper = with_class(Paper::sample(1), class);
    let heading = |text: &str, level, label: &str, appendix| BlockKind::Heading {
        level,
        runs: vec![Run::plain(text)],
        numbered: true,
        label: label.into(),
        appendix,
    };
    paper.push(heading("Derivation", 1, "sec:derivation", true));
    paper.push(heading("First step", 2, "", false));
    paper.push(BlockKind::Equation { source: "a = b".into(), numbered: true, label: "eq:step".into() });
    paper.push(heading("Data", 1, "sec:data", false));
    paper.paragraph("See @sec:derivation, @sec:data and @eq:step.");
    paper
}

/// Level 1 headings as chapters: `\chapter` in a `report`, sections a
/// level down, references to chapters, the counters as the layout has them.
#[test]
fn chapters_are_chapters_of_a_report() {
    let mut paper = with_appendices("");
    paper.layout.chapters = true;
    paper.push(BlockKind::Heading {
        level: 1,
        runs: vec![Run::plain("Outlook")],
        numbered: true,
        label: "sec:outlook".into(),
        appendix: false,
    });
    let (tex, warnings) = main_tex(&paper, &Sources::default());
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(tex.contains("{report}"), "{tex}");
    in_order(
        &tex,
        &[
            "\\counterwithout{equation}{chapter}",
            "\\chapter{Section 1}",
            "\\appendix\n\n\\chapter{Derivation}\\label{sec:derivation}",
            "\\section{First step}",
        ],
    );
    let (back, _) = crate::latex_layout::from_latex(&tex).unwrap();
    assert!(back.chapters);
    assert_eq!(back.latex_class, None);
    // A journal class has no chapters: sections, and a warning.
    let mut journal = with_appendices("jfm");
    journal.layout.chapters = true;
    let (tex, warnings) = main_tex(&journal, &Sources::default());
    assert!(!tex.contains("\\chapter"), "{tex}");
    assert!(warnings.iter().any(|w| w.contains("no chapters")), "{warnings:?}");
    // Imported, a document with chapters has them.
    let import = crate::paper_from_latex::read_latex(
        "\\documentclass{book}\n\\begin{document}\n\\chapter{Waves}\\label{ch:w}\n\\section{Deep}\nSee Chapter~\\ref{ch:w}.\n\\end{document}\n",
        std::path::Path::new("/nowhere"),
    )
    .unwrap();
    assert!(import.paper.layout.chapters);
    let levels: Vec<u8> = import
        .paper
        .blocks
        .iter()
        .filter_map(|b| match b.kind {
            BlockKind::Heading { level, .. } => Some(level),
            _ => None,
        })
        .collect();
    assert_eq!(levels, [1, 2]);
}

/// A front matter numbered i, ii…, the main matter from 1 on a page of
/// its own; read back, from a book's `\frontmatter` too.
#[test]
fn the_front_matter_is_numbered_in_roman_numerals() {
    let mut paper = with_appendices("");
    paper.layout.roman_front_matter = true;
    paper.blocks.insert(
        0,
        deck_core::paper::Block {
            id: 999,
            kind: BlockKind::Heading {
                level: 1,
                runs: vec![Run::plain("Preface")],
                numbered: false,
                label: String::new(),
                appendix: false,
            },
        },
    );
    let (tex, warnings) = main_tex(&paper, &Sources::default());
    assert!(warnings.is_empty(), "{warnings:?}");
    in_order(
        &tex,
        &[
            "\\begin{document}",
            "\\pagenumbering{roman}",
            "\\section*{Preface}",
            "\\cleardoublepage\n\\pagenumbering{arabic}\n\n\\section{Section 1}",
        ],
    );
    let back = crate::paper_from_latex::read_latex(&tex, std::path::Path::new("/nowhere")).unwrap();
    assert!(back.paper.layout.roman_front_matter);
    assert_eq!(back.paper.blocks.len(), paper.blocks.len(), "{:?}", back.paper.blocks);
    let book = "\\documentclass{book}\n\\begin{document}\n\\frontmatter\n\\chapter*{Preface}\nHello.\n\\mainmatter\n\\chapter{Waves}\n\\end{document}\n";
    let back = crate::paper_from_latex::read_latex(book, std::path::Path::new("/nowhere")).unwrap();
    assert!(back.paper.layout.roman_front_matter);
    assert_eq!(back.paper.blocks.len(), 3, "{:?}", back.paper.blocks);
    // Without it, no numbering.
    paper.layout.roman_front_matter = false;
    assert!(!main_tex(&paper, &Sources::default()).0.contains("pagenumbering"));
}

#[test]
fn appendices_follow_the_command_of_the_class() {
    let (tex, _) = main_tex(&with_appendices(""), &Sources::default());
    in_order(
        &tex,
        &[
            "\\section{Section 1}",
            "\\appendix\n\n\\section{Derivation}\\label{sec:derivation}",
            "\\subsection{First step}",
            "\\section{Data}\\label{sec:data}",
            "See Appendix~\\ref{sec:derivation}, Appendix~\\ref{sec:data} and \\eqref{eq:step}.",
        ],
    );
    assert_eq!(tex.matches("\\appendix").count(), 1, "{tex}");
    let (tex, _) = main_tex(&with_appendices("IEEEtran"), &Sources::default());
    assert!(tex.contains("\\appendices\n\n\\section{Derivation}"), "{tex}");
    let mut french = with_appendices("");
    french.meta.language = "fr".into();
    assert!(main_tex(&french, &Sources::default()).0.contains("Annexe~\\ref{sec:data}"));
}

/// What the export of [`everything`] holds whatever the class.
fn check_everything(class: &str) -> (String, LatexExport, PathBuf) {
    let (dir, out) = folders(if class.is_empty() { "default" } else { class });
    let paper = everything(class);
    let export = export_latex(&paper, &dir, &out).unwrap();
    let tex = std::fs::read_to_string(out.join(MAIN_FILE)).unwrap();
    let typst = cfg!(feature = "typst");

    for file in &export.files {
        assert!(out.join(file).is_file(), "{file} is listed and not written");
    }
    let mut expected = vec!["main.tex", "refs.bib", "notations.tex", "assets/tank.png"];
    if typst {
        expected.extend(["assets/plot-svg.pdf", "figures/sketch-typ.pdf", "figures/drawing-drawing.pdf"]);
    }
    assert_eq!(export.files, expected);
    assert_eq!(std::fs::read(out.join("assets/tank.png")).unwrap(), PNG);
    let notations = std::fs::read_to_string(out.join("notations.tex")).unwrap();
    assert!(notations.contains("\\velocity") && notations.contains("\\DeclareAcronym{blqbl}"), "{notations}");

    let warned = |what: &str| export.warnings.iter().filter(|w| w.contains(what)).count();
    // A drawing is drawn with Typst; without it, its place is kept.
    assert_eq!(warned("drawing.fig.json"), usize::from(!typst), "{:#?}", export.warnings);
    for what in ["missing.png", "anim.gif", "Comic Sans MS", "#circle(radius: 1cm)", "Joseph Fourier"] {
        assert_eq!(warned(what), 1, "one warning about {what}: {:#?}", export.warnings);
    }
    assert_eq!(warned("plot.svg") + warned("sketch.typ"), if typst { 0 } else { 2 }, "{:#?}", export.warnings);
    assert_eq!(warned("font"), 1, "the monospace font is carried: {:#?}", export.warnings);

    let cite = if class == "jfm" { "citep" } else { "cite" };
    in_order(
        &tex,
        &[
            "\\input{notations}",
            "\\title{Costs \\& benefits of 100\\% wave\\_tanks}",
            "jp\\_oneil@example.org",
            "Waves \\& Tanks Lab, Somewhere",
            "Institute \\#2",
            "\\begin{document}",
            "\\maketitle",
            "\\begin{abstract}\nWe test everything, with $",
            &format!("$ and \\{cite}{{smith2020}}, at 50\\% cost.\n\\end{{abstract}}"),
            "waves, R\\&D",
            "\\section{Introduction}\\label{sec:intro}",
            AWKWARD_LATEX,
            "Plain, \\textbf{bold}\\textit{ italic}\\textcolor[HTML]{CC0000}{red}{\\scriptsize small}odd\\texttt{code\\_1}$",
            "$\\\\\nnext line\n",
            &format!(
                "See Section~\\ref{{sec:intro}}, \\eqref{{eq:energy}}, Figure~\\ref{{fig:tank}} and Table~\\ref{{tab:data}}; cited in \\{cite}{{smith2020,doe:book-1}}. A \\ac{{cfd}} run with \\ac{{blqbl}} and {{\\velocity}}; mail me@smith2020.org or @unknown."
            ),
            "\\begin{center}\nCentred.\n\\end{center}",
            "\\subsection{Lists \\& more}",
            "\\begin{itemize}\n  \\item first\n  \\begin{enumerate}\n    \\item sub one\n    \\item sub two\n  \\end{enumerate}\n  \\item second\n\\end{itemize}\n\n\\begin{enumerate}\n  \\item numbered\n  \\begin{itemize}\n    \\item[]\n    \\begin{itemize}\n      \\item deep\n    \\end{itemize}\n  \\end{itemize}\n\\end{enumerate}",
            "\\begin{equation}\n",
            "  \\label{eq:energy}\n\\end{equation}",
            "\\begin{equation*}\n  \\begin{aligned}\n",
            " \\\\\n",
            "\n  \\end{aligned}\n\\end{equation*}",
            "\\includegraphics[width=0.80\\linewidth,alt={A tank of water, 50\\% full \\& calm}]{assets/tank.png}\n  \\caption{The tank, 50\\% full.}\n  \\label{fig:tank}\n\\end{figure}",
            if typst { "{assets/plot-svg.pdf}" } else { "\\fbox{\\parbox{0.80\\linewidth}{\\centering\\texttt{assets/plot.svg}}}" },
            if typst { "{figures/sketch-typ.pdf}" } else { "\\texttt{figures/sketch.typ}" },
            if typst {
                "\\includegraphics[width=0.80\\linewidth]{figures/drawing-drawing.pdf}"
            } else {
                "\\texttt{figures/drawing.fig.json}"
            },
            "\\texttt{assets/missing.png}",
            "\\texttt{assets/anim.gif}",
            "\\begin{subfigure}[b]{0.48\\linewidth}\n  \\centering\n  \\includegraphics[width=\\linewidth]{assets/tank.png}\n  \\caption{Calm.}\n  \\label{fig:calm}\n  \\end{subfigure}\\hfill\n",
            "\\caption{}\n  \\end{subfigure}\n  \\caption{Two panels.}\n  \\label{fig:panels}",
            "Panel Figure~\\ref{fig:calm} of Figure~\\ref{fig:panels}.",
            "\\begin{tabular}{ll}\n    \\toprule\n    Name\\_1 & Share \\\\\n    \\midrule\n    A\\&B & 50\\% \\\\\n    alone &  \\\\\n    \\bottomrule\n  \\end{tabular}",
            "\\clearpage\n",
            "% #circle(radius: 1cm)\n",
            "\\section*{Acknowledgements}",
            "Thanks.",
            "\\bibliographystyle{",
            "\\bibliography{refs}",
            "\\end{document}",
        ],
    );
    assert_eq!(tex.matches("\\caption{Data \\& more.}\n  \\label{tab:data}").count(), 1, "{tex}");
    assert_eq!(tex.matches("\\begin{figure}").count(), 7);
    for package in ["{subcaption}", "{graphicx}", "{booktabs}", "{xcolor}", "{acro}", "{amsmath}"] {
        assert!(tex.contains(package), "{package} is not loaded:\n{tex}");
    }
    (tex, export, out)
}

#[test]
fn everything_as_an_article() {
    let (tex, _, out) = check_everything("article");
    in_order(
        &tex,
        &[
            "\\author[1,2]{Jean-Pierre O'Neil\\thanks{Corresponding author: \\texttt{jp\\_oneil@example.org}}}",
            "\\author[2]{Ada Lovelace}",
            "\\author{Joseph Fourier}",
            "\\affil[2]{Institute \\#2}",
            "\\date{June 2026}",
            "\\begin{figure}[htbp]",
            "\\bibliographystyle{ieeetr}",
        ],
    );
    assert!(!tex.contains("natbib"), "a numbered style cites with \\cite");
    std::fs::remove_dir_all(out.parent().unwrap()).unwrap();
    // No class given is `article`.
    let (default, _, out) = check_everything("");
    assert_eq!(default, tex);
    std::fs::remove_dir_all(out.parent().unwrap()).unwrap();
}

#[test]
fn everything_for_jfm() {
    let (tex, _, out) = check_everything("jfm");
    in_order(
        &tex,
        &[
            "{natbib}",
            "\\shorttitle{Costs \\& benefits of 100\\% wave\\_tanks}",
            "\\shortauthor{J.-P. O'Neil, A. Lovelace and J. Fourier}",
            "\\author{Jean-Pierre O'Neil\\aff{1,2}\n  \\corresp{\\email{jp\\_oneil@example.org}},\n  Ada Lovelace\\aff{2}\n  \\and Joseph Fourier}",
            "\\affiliation{\\aff{1}Waves \\& Tanks Lab, Somewhere\n\\aff{2}Institute \\#2}",
            "\\begin{keywords}\nwaves, R\\&D\n\\end{keywords}",
            "\\begin{figure}\n",
            "\\bibliographystyle{jfm}",
        ],
    );
    std::fs::remove_dir_all(out.parent().unwrap()).unwrap();
}

#[test]
fn an_author_date_style_cites_with_natbib() {
    let bibliography = Some(Bibliography { file: "refs.bib".into(), style: "apa".into() });
    let mut paper = Paper { bibliography, ..Default::default() };
    paper.paragraph("As @smith2020 shows.");
    let sources =
        Sources { bib_keys: vec!["smith2020".into()], bibliography: Some("refs".into()), ..Default::default() };
    let (tex, warnings) = main_tex(&paper, &sources);
    in_order(
        &tex,
        &["{natbib}", "As \\citep{smith2020} shows.", "\\bibliographystyle{apalike}", "\\bibliography{refs}"],
    );
    assert!(warnings.is_empty(), "{warnings:?}");
    // Without the file's keys, the text stays as typed.
    let (tex, _) = main_tex(&paper, &Sources::default());
    assert!(tex.contains("As @smith2020 shows.") && !tex.contains("\\bibliography"), "{tex}");
}

#[test]
fn a_missing_folder_is_reported_not_fatal() {
    let base = std::env::temp_dir().join(format!("decker-paper-latex-empty-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let export = export_latex(&everything("article"), &base.join("nothing"), &base.join("out")).unwrap();
    assert_eq!(export.files, ["main.tex"]);
    assert!(export.warnings.iter().any(|w| w.contains("refs.bib")), "{:#?}", export.warnings);
    let tex = std::fs::read_to_string(base.join("out/main.tex")).unwrap();
    assert!(tex.contains("cited in @smith2020 @doe:book-1. A @cfd run") && !tex.contains("\\input{"), "{tex}");
    std::fs::remove_dir_all(&base).unwrap();
}

#[test]
fn brackets_are_not_read_as_arguments() {
    let mut paper = Paper::default();
    paper.push(BlockKind::ListItem { level: 0, ordered: false, runs: vec![Run::plain("[draft] item")], start: None });
    paper.paragraph("a\n[b]");
    paper.push(BlockKind::Table {
        align: vec![],
        rows: vec![vec![vec![Run::plain("h")]], vec![vec![Run::plain("[x]")]]],
        header: true,
        caption: vec![],
        label: String::new(),
        spans: vec![],
        widths: vec![],
        landscape: false,
        wide: false,
    });
    paper.push(BlockKind::Equation { source: "x".into(), numbered: false, label: "eq:x".into() });
    let (tex, warnings) = main_tex(&paper, &Sources::default());
    in_order(
        &tex,
        &["\\item {}[draft] item", "a\\\\\n{}[b]", "\\begin{center}\n  \\begin{tabular}{l}", "    {}[x] \\\\\n"],
    );
    assert!(!tex.contains("\\label") && warnings.iter().any(|w| w.contains("eq:x")), "{warnings:?}");
}

/// Runs a TeX program in `dir`; its output when it fails.
fn run(program: &str, arguments: &[&str], dir: &Path) -> Result<(), String> {
    let output = std::process::Command::new(program).args(arguments).current_dir(dir).output().unwrap();
    if output.status.success() {
        Ok(())
    } else {
        let text = String::from_utf8_lossy(&output.stdout);
        let lines: Vec<&str> = text.lines().collect();
        Err(lines[lines.len().saturating_sub(40)..].join("\n"))
    }
}

/// The `article` exports compile with pdfLaTeX, where there is one.
#[test]
fn the_article_compiles_with_pdflatex() {
    let found = |program: &str| std::process::Command::new(program).arg("--version").output().is_ok();
    if !found("pdflatex") {
        eprintln!("pdflatex is not installed: the compilation is not checked");
        return;
    }
    let latex = ["-interaction=nonstopmode", "-halt-on-error", "main.tex"];
    let (dir, out) = folders("compile");
    export_latex(&everything("article"), &dir, &out).unwrap();
    run("pdflatex", &latex, &out).unwrap_or_else(|log| panic!("pdflatex fails:\n{log}"));
    if found("bibtex") {
        run("bibtex", &["main"], &out).unwrap_or_else(|log| panic!("bibtex fails:\n{log}"));
        run("pdflatex", &latex, &out).unwrap_or_else(|log| panic!("pdflatex fails after bibtex:\n{log}"));
        run("pdflatex", &latex, &out).unwrap_or_else(|log| panic!("pdflatex fails on the last run:\n{log}"));
        let log = std::fs::read_to_string(out.join("main.log")).unwrap();
        assert!(!log.contains("undefined"), "references and citations resolve:\n{log}");
    }
    assert!(out.join("main.pdf").is_file());

    let changes = out.with_file_name("changes");
    export_latex(&tracked_changes(), &dir, &changes).unwrap();
    run("pdflatex", &latex, &changes).unwrap_or_else(|log| panic!("pdflatex fails with tracked changes:\n{log}"));

    let sample = out.with_file_name("sample");
    export_latex(&Paper::sample(2), &dir, &sample).unwrap();
    run("pdflatex", &latex, &sample).unwrap_or_else(|log| panic!("pdflatex fails on the sample:\n{log}"));

    let appendices = out.with_file_name("appendices");
    export_latex(&with_appendices(""), &dir, &appendices).unwrap();
    for _ in 0..2 {
        run("pdflatex", &latex, &appendices).unwrap_or_else(|log| panic!("pdflatex fails on appendices:\n{log}"));
    }
    let log = std::fs::read_to_string(appendices.join("main.log")).unwrap();
    assert!(!log.contains("undefined"), "{log}");

    let pages = out.with_file_name("pages");
    export_latex(&page_references(), &dir, &pages).unwrap();
    for _ in 0..2 {
        run("pdflatex", &latex, &pages).unwrap_or_else(|log| panic!("pdflatex fails on page references:\n{log}"));
    }
    let log = std::fs::read_to_string(pages.join("main.log")).unwrap();
    assert!(!log.contains("undefined"), "{log}");

    let long = out.with_file_name("long");
    export_latex(&long_table(), &dir, &long).unwrap();
    for _ in 0..2 {
        run("pdflatex", &latex, &long).unwrap_or_else(|log| panic!("pdflatex fails on a long table:\n{log}"));
    }

    let turned = out.with_file_name("landscape");
    export_latex(&sideways(), &dir, &turned).unwrap();
    run("pdflatex", &latex, &turned).unwrap_or_else(|log| panic!("pdflatex fails on a landscape page:\n{log}"));

    let styles = out.with_file_name("styles");
    export_latex(&styled(), &dir, &styles).unwrap();
    run("pdflatex", &latex, &styles).unwrap_or_else(|log| panic!("pdflatex fails on paragraph styles:\n{log}"));

    let notes = out.with_file_name("endnotes");
    let mut paper = everything("article");
    paper.layout.endnotes = true;
    paper.push(BlockKind::Paragraph(deck_core::model::Paragraph {
        runs: vec![Run::plain("Deep water^[A note with $x^2$ and @fig:tank.] is far.")],
        ..Default::default()
    }));
    export_latex(&paper, &dir, &notes).unwrap();
    assert!(std::fs::read_to_string(notes.join("main.tex")).unwrap().contains("\\theendnotes"));
    run("pdflatex", &latex, &notes).unwrap_or_else(|log| panic!("pdflatex fails on endnotes:\n{log}"));

    let sides = out.with_file_name("two-sided");
    let mut paper = everything("article");
    paper.layout.two_sided = true;
    paper.layout.chapters = true;
    paper.layout.watermark = "Draft".into();
    paper.layout.table_grid = true;
    paper.layout.heading_numbering = "I.A.1.".into();
    paper.layout.list_numbering = "(1)(a)(i)".into();
    paper.layout.footnote_numbering = "*".into();
    paper.layout.header =
        deck_core::paper::Running { left: "{title}".into(), right: "{page}".into(), ..Default::default() };
    export_latex(&paper, &dir, &sides).unwrap();
    let main = std::fs::read_to_string(sides.join("main.tex")).unwrap();
    assert!(
        main.contains("twoside") && main.contains("inner=") && main.contains("\\SetWatermarkText{Draft}"),
        "{main}"
    );
    run("pdflatex", &latex, &sides).unwrap_or_else(|log| panic!("pdflatex fails two-sided:\n{log}"));

    let characters = out.with_file_name("characters");
    export_latex(&character_styles(), &dir, &characters).unwrap();
    run("pdflatex", &latex, &characters).unwrap_or_else(|log| panic!("pdflatex fails on character styles:\n{log}"));

    let chapters = out.with_file_name("chapters");
    let mut book = with_appendices("");
    (book.layout.chapters, book.layout.figures_by_section, book.layout.roman_tables) = (true, true, true);
    book.layout.roman_front_matter = true;
    export_latex(&book, &dir, &chapters).unwrap();
    for _ in 0..2 {
        run("pdflatex", &latex, &chapters).unwrap_or_else(|log| panic!("pdflatex fails on chapters:\n{log}"));
    }
    let log = std::fs::read_to_string(chapters.join("main.log")).unwrap();
    assert!(!log.contains("undefined"), "{log}");

    // The lists of the notations, from the blocks the editor inserts.
    let mut listed = everything("article");
    for (typst, latex) in [
        (deck_core::paper::NOMENCLATURE_TYPST, deck_core::paper::NOMENCLATURE_LATEX),
        (deck_core::paper::ACRONYMS_TYPST, deck_core::paper::ACRONYMS_LATEX),
    ] {
        listed.push(BlockKind::Raw { typst: typst.into(), latex: latex.into() });
    }
    let lists = out.with_file_name("lists");
    export_latex(&listed, &dir, &lists).unwrap();
    let tex = std::fs::read_to_string(lists.join(MAIN_FILE)).unwrap();
    in_order(&tex, &["\\notationnomenclature\\printnomenclature", "\\notationacronyms", "\\end{document}"]);
    for _ in 0..2 {
        run("pdflatex", &latex, &lists).unwrap_or_else(|log| panic!("pdflatex fails with the lists:\n{log}"));
    }

    // A layout with a running head and foot: the title, the authors, the section, the pages.
    let mut headed = Paper::sample(2);
    headed.meta.title = "Waves & tanks".into();
    headed.layout =
        deck_core::paper::presets().into_iter().find(|l| !l.header.is_empty() && l.latex_class.is_none()).unwrap();
    headed.layout.header.center = "{authors}: {section}".into();
    headed.layout.footer.right = "{page} of {pages}".into();
    let headed_out = out.with_file_name("headed");
    export_latex(&headed, &dir, &headed_out).unwrap();
    let tex = std::fs::read_to_string(headed_out.join(MAIN_FILE)).unwrap();
    in_order(
        &tex,
        &[
            "\\pagestyle{fancy}",
            "\\renewcommand{\\deckertitle}{Waves \\& tanks}",
            "\\renewcommand{\\deckerauthors}{",
            "\\begin{document}",
        ],
    );
    run("pdflatex", &latex, &headed_out).unwrap_or_else(|log| panic!("pdflatex fails with a running head:\n{log}"));
    run("pdflatex", &latex, &headed_out).unwrap();
    let log = std::fs::read_to_string(headed_out.join("main.log")).unwrap();
    assert!(!log.contains("headheight is too small") && !log.contains("LastPage' on page"), "{log}");
    std::fs::remove_dir_all(out.parent().unwrap()).unwrap();
}

/// The exports for the publishers' classes compile, where the class is
/// installed, and their references and citations resolve.
#[test]
fn the_journal_classes_compile_with_pdflatex() {
    let found = |program: &str| std::process::Command::new(program).arg("--version").output().is_ok();
    if !found("pdflatex") || !found("bibtex") || !found("kpsewhich") {
        eprintln!("pdflatex is not installed: the compilation is not checked");
        return;
    }
    let latex = ["-interaction=nonstopmode", "-halt-on-error", "main.tex"];
    let classes: [(&str, &[&str]); 9] = [
        ("acmart", &[]),
        ("acmart", &["sigconf"]),
        ("elsarticle", &[]),
        ("revtex4-2", &["aps", "prl", "reprint"]),
        ("revtex4-2", &["aip", "preprint"]),
        ("IEEEtran", &[]),
        ("IEEEtran", &["conference"]),
        ("llncs", &[]),
        ("amsart", &[]),
    ];
    for (rank, (class, options)) in classes.into_iter().enumerate() {
        // The class, and the fonts it falls back from without telling pdfTeX.
        let mut needs = vec![format!("{class}.cls")];
        if class == "acmart" {
            needs.extend(["libertine.sty", "newtxmath.sty", "zi4.sty"].map(String::from));
        }
        let missing: Vec<&String> = needs
            .iter()
            .filter(|file| !std::process::Command::new("kpsewhich").arg(file).output().unwrap().status.success())
            .collect();
        if !missing.is_empty() {
            eprintln!("{missing:?} not installed: the export for {class} is not compiled");
            continue;
        }
        let (dir, out) = folders(&format!("journal-{rank}"));
        for style in ["ieee", "apa"] {
            let mut paper = everything(class);
            paper.layout.latex_class.as_mut().unwrap().options = options.iter().map(|o| o.to_string()).collect();
            paper.bibliography.as_mut().unwrap().style = style.into();
            let out = out.join(style);
            export_latex(&paper, &dir, &out).unwrap();
            let what = format!("{class} {options:?} citing as {style}");
            run("pdflatex", &latex, &out).unwrap_or_else(|log| panic!("pdflatex fails for {what}:\n{log}"));
            run("bibtex", &["main"], &out).unwrap_or_else(|log| panic!("bibtex fails for {what}:\n{log}"));
            run("pdflatex", &latex, &out)
                .unwrap_or_else(|log| panic!("pdflatex fails after bibtex for {what}:\n{log}"));
            run("pdflatex", &latex, &out).unwrap_or_else(|log| panic!("the last run fails for {what}:\n{log}"));
            let log = std::fs::read_to_string(out.join("main.log")).unwrap();
            assert!(!log.contains("undefined"), "references and citations resolve for {what}:\n{log}");
            assert!(out.join("main.pdf").is_file());
        }
        let mut paper = with_appendices(class);
        paper.layout.latex_class.as_mut().unwrap().options = options.iter().map(|o| o.to_string()).collect();
        let out = out.join("appendices");
        export_latex(&paper, &dir, &out).unwrap();
        for _ in 0..2 {
            run("pdflatex", &latex, &out)
                .unwrap_or_else(|log| panic!("pdflatex fails on the appendices of {class} {options:?}:\n{log}"));
        }
        std::fs::remove_dir_all(out.parent().unwrap()).unwrap();
    }
}

/// What the document's `latex` folder holds goes beside the main file.
#[test]
fn the_files_of_the_latex_folder_are_copied() {
    let (dir, out) = folders("beside");
    std::fs::create_dir_all(dir.join("latex/logos")).unwrap();
    std::fs::write(dir.join("latex/journal.cls"), "% a class\n").unwrap();
    std::fs::write(dir.join("latex/logos/mark.txt"), "mark\n").unwrap();
    std::fs::write(dir.join("latex/main.tex"), "% not this one\n").unwrap();
    std::fs::write(dir.join("latex/.hidden"), "").unwrap();
    let export = export_latex(&Paper::sample(1), &dir, &out).unwrap();
    assert!(export.files.iter().any(|f| f == "journal.cls") && export.files.iter().any(|f| f == "logos/mark.txt"));
    assert_eq!(std::fs::read_to_string(out.join("journal.cls")).unwrap(), "% a class\n");
    assert_eq!(std::fs::read_to_string(out.join("logos/mark.txt")).unwrap(), "mark\n");
    assert!(std::fs::read_to_string(out.join(MAIN_FILE)).unwrap().contains("\\documentclass"));
    assert!(export.warnings.iter().any(|w| w.contains("latex/main.tex")), "{:?}", export.warnings);
    assert!(!out.join(".hidden").exists());
    std::fs::remove_dir_all(out.parent().unwrap()).unwrap();
}

#[test]
fn aligned_columns_go_to_latex_word_and_pandoc_and_come_back() {
    use deck_core::model::Align;
    let mut paper = Paper::default();
    let cell = |t: &str| vec![Run::plain(t)];
    paper.push(BlockKind::Table {
        align: vec![Align::Left, Align::Center, Align::Right],
        rows: vec![vec![cell("Run"), cell("Depth"), cell("Speed")], vec![cell("a"), cell("2"), cell("1.4")]],
        header: true,
        caption: cell("Runs."),
        label: "tab:runs".into(),
        spans: vec![],
        widths: vec![0.3],
        landscape: false,
        wide: false,
    });
    let tex = main_tex(&paper, &Sources::default()).0;
    assert!(tex.contains("\\begin{tabular}{>{\\raggedright\\arraybackslash}p{0.3\\linewidth}cr}"), "{tex}");
    assert!(tex.contains("\\usepackage{array}"), "{tex}");
    let back = crate::paper_from_latex::read_latex(&tex, std::path::Path::new("/nowhere")).unwrap().paper;
    let BlockKind::Table { align, .. } = &back.blocks[0].kind else { panic!("{:?}", back.blocks) };
    assert_eq!(align, &[Align::Left, Align::Center, Align::Right]);
    let BlockKind::Table { widths, .. } = &back.blocks[0].kind else { panic!() };
    assert_eq!(widths, &[0.3]);
    let (md, _) = crate::paper_pandoc::markdown(&paper, &crate::paper_pandoc::Sources::default());
    assert!(md.contains("| --- | :-: | --: |"), "{md}");
}

#[test]
fn merged_cells_go_to_latex_and_come_back() {
    use deck_core::paper::Span;
    let mut paper = Paper::default();
    let cell = |t: &str| vec![Run::plain(t)];
    let spans = vec![Span::parse("B1:C1").unwrap(), Span::parse("A2:A3").unwrap(), Span::parse("B3:C3").unwrap()];
    paper.push(BlockKind::Table {
        align: vec![],
        rows: vec![
            vec![cell("Run"), cell("Values"), cell("")],
            vec![cell("tall"), cell("2"), cell("1.4")],
            vec![cell(""), cell("wide"), cell("")],
        ],
        header: true,
        caption: vec![],
        label: String::new(),
        spans: spans.clone(),
        widths: vec![],
        landscape: false,
        wide: false,
    });
    let tex = main_tex(&paper, &Sources::default()).0;
    assert!(tex.contains("\\usepackage{multirow}"), "{tex}");
    assert!(tex.contains("Run & \\multicolumn{2}{l}{Values} \\\\"), "{tex}");
    assert!(tex.contains("\\multirow{2}{*}{tall} & 2 & 1.4 \\\\"), "{tex}");
    assert!(tex.contains("    & \\multicolumn{2}{l}{wide} \\\\"), "{tex}");
    let back = crate::paper_from_latex::read_latex(&tex, std::path::Path::new("/nowhere")).unwrap().paper;
    let BlockKind::Table { spans: back_spans, .. } = &back.blocks[0].kind else { panic!("{:?}", back.blocks) };
    assert_eq!(back_spans, &spans);
    let (_, warnings) = crate::paper_pandoc::markdown(&paper, &crate::paper_pandoc::Sources::default());
    assert!(warnings.iter().any(|w| w.contains("merged")), "{warnings:?}");
}

/// Lists inside lists numbered as on screen: 1., 1. by default, (a)
/// when the layout says `(1)(a)`; read back; pandoc's fancy markers.
#[test]
fn nested_lists_are_numbered_as_on_screen() {
    let mut paper = deck_core::paper::markdown::from_markdown("1. Waves\n    1. Deep\n    2. Shallow\n").unwrap();
    assert!(
        paper.blocks.iter().any(|b| matches!(b.kind, BlockKind::ListItem { level: 1, ordered: true, .. })),
        "{:?}",
        paper.blocks
    );
    let tex = main_tex(&paper, &Sources::default()).0;
    assert!(tex.contains("\\renewcommand{\\labelenumii}{\\arabic{enumii}.}"), "{tex}");
    paper.layout.list_numbering = "(1)(a)(i)".into();
    let tex = main_tex(&paper, &Sources::default()).0;
    assert!(tex.contains("\\renewcommand{\\labelenumii}{(\\alph{enumii})}"), "{tex}");
    assert_eq!(tex.matches("{\\labelenumii}").count(), 1, "{tex}");
    let back = crate::paper_from_latex::read_latex(&tex, std::path::Path::new("/nowhere")).unwrap().paper;
    assert_eq!(back.layout.list_numbering, "(1)(a)(i)");
    let (md, warnings) = crate::paper_pandoc::markdown(&paper, &crate::paper_pandoc::Sources::default());
    assert!(md.contains("(1) Waves") && md.contains("    (a) Deep") && md.contains("    (a) Shallow"), "{md}");
    assert!(warnings.is_empty(), "{warnings:?}");
    // Without nested lists: LaTeX's own labels.
    let plain = deck_core::paper::markdown::from_markdown("1. Waves\n2. Tanks\n").unwrap();
    assert!(!main_tex(&plain, &Sources::default()).0.contains("labelenum"));
}

/// A table ruled round its cells: rules between the columns, `\hline`
/// under each row, `\cline` round a cell merged down; read back so.
#[test]
fn ruled_tables_go_to_latex_and_come_back() {
    use deck_core::paper::Span;
    let mut paper = Paper::default();
    paper.layout.table_grid = true;
    let cell = |t: &str| vec![Run::plain(t)];
    let spans = vec![Span::parse("B1:C1").unwrap(), Span::parse("A2:A3").unwrap()];
    paper.push(BlockKind::Table {
        align: vec![],
        rows: vec![
            vec![cell("Run"), cell("Values"), cell("")],
            vec![cell("tall"), cell("2"), cell("1.4")],
            vec![cell(""), cell("3"), cell("2.8")],
        ],
        header: true,
        caption: vec![],
        label: String::new(),
        spans: spans.clone(),
        widths: vec![],
        landscape: false,
        wide: false,
    });
    let tex = main_tex(&paper, &Sources::default()).0;
    assert!(tex.contains("\\begin{tabular}{|l|l|l|}\n    \\hline\n"), "{tex}");
    assert!(tex.contains("Run & \\multicolumn{2}{l|}{Values} \\\\\n    \\hline\n"), "{tex}");
    assert!(tex.contains("1.4 \\\\\n    \\cline{2-3}\n"), "{tex}");
    assert!(!tex.contains("toprule"), "{tex}");
    let back = crate::paper_from_latex::read_latex(&tex, std::path::Path::new("/nowhere")).unwrap().paper;
    assert!(back.layout.table_grid);
    let BlockKind::Table { spans: back_spans, .. } = &back.blocks[0].kind else { panic!("{:?}", back.blocks) };
    assert_eq!(back_spans, &spans);
    // Not ruled: booktabs' rules.
    paper.layout.table_grid = false;
    let tex = main_tex(&paper, &Sources::default()).0;
    assert!(tex.contains("\\toprule") && !tex.contains("\\hline"), "{tex}");
    let back = crate::paper_from_latex::read_latex(&tex, std::path::Path::new("/nowhere")).unwrap().paper;
    assert!(!back.layout.table_grid);
}

#[test]
fn figures_and_tables_are_named_as_the_layout_says() {
    let mut paper = Paper::default();
    paper.layout.figure_name = "Fig.".into();
    paper.layout.table_name = "Tab.".into();
    paper.layout.roman_tables = true;
    paper.paragraph("Text.");
    let tex = main_tex(&paper, &Sources::default()).0;
    let after = tex.split("\\begin{document}").nth(1).unwrap();
    assert!(after.contains("\\renewcommand{\\figurename}{Fig.}\n\\renewcommand{\\tablename}{Tab.}\n\\renewcommand{\\thetable}{\\Roman{table}}\n"), "{tex}");
    let (md, _) = crate::paper_pandoc::markdown(&paper, &crate::paper_pandoc::Sources::default());
    assert!(md.contains("figPrefix: \"Fig.\"\n") && md.contains("tblLabels: Roman\n"), "{md}");
}

#[test]
fn figures_tables_and_equations_are_numbered_by_section() {
    let mut paper = Paper::default();
    paper.layout.heading_numbers = true;
    paper.layout.roman_tables = true;
    paper.layout.equations_by_section = true;
    paper.layout.figures_by_section = true;
    paper.paragraph("Text.");
    let tex = main_tex(&paper, &Sources::default()).0;
    let after = tex.split("\\begin{document}").nth(1).unwrap();
    assert!(
        after.contains("\\counterwithin{equation}{section}\n\\counterwithin{figure}{section}\n\\counterwithin{table}{section}\n\\renewcommand{\\thetable}{\\thesection.\\Roman{table}}\n"),
        "{tex}"
    );
    let back = crate::paper_from_latex::read_latex(&tex, std::path::Path::new("/nowhere")).unwrap().paper;
    assert!(back.layout.equations_by_section && back.layout.figures_by_section && back.layout.roman_tables);
    let (md, warnings) = crate::paper_pandoc::markdown(&paper, &crate::paper_pandoc::Sources::default());
    assert!(md.contains("chapters: true\nchaptersDepth: 1\n") && warnings.is_empty(), "{md} {warnings:?}");
    paper.layout.equations_by_section = false;
    let (_, warnings) = crate::paper_pandoc::markdown(&paper, &crate::paper_pandoc::Sources::default());
    assert!(warnings.iter().any(|w| w.contains("equations within sections")), "{warnings:?}");
}

#[test]
fn tracked_changes_are_those_of_the_changes_package() {
    let tex = main_tex(&tracked_changes(), &Sources::default()).0;
    assert!(
        tex.contains("Deep \\added[id=a1]{cold }\\deleted[id=a2]{warm }\\added{and 100\\% }\\sout{struck} water."),
        "{tex}"
    );
    in_order(
        &tex,
        &[
            "\\usepackage[normalem]{ulem}",
            "\\usepackage[ulem={normalem}]{changes}",
            "\\definechangesauthor[name={Ana Ruiz}, color=decker-a1]{a1}",
            "\\definechangesauthor[name={Bo}, color=decker-a2]{a2}",
            "\\begin{document}",
        ],
    );
}

#[test]
fn index_entries_are_index_commands() {
    let mut paper = Paper::default();
    paper.push(BlockKind::Paragraph(Paragraph {
        runs: vec![
            Run::plain("Deep "),
            Run { text: "waves".into(), index: Some(String::new()), ..Run::default() },
            Run::plain(" and "),
            Run { text: "tides".into(), index: Some("tide!spring".into()), ..Run::default() },
            Run::plain("."),
        ],
        ..Paragraph::default()
    }));
    paper.push(BlockKind::Raw {
        typst: deck_core::paper::INDEX_TYPST.into(),
        latex: deck_core::paper::INDEX_LATEX.into(),
    });
    let tex = main_tex(&paper, &Sources::default()).0;
    assert!(tex.contains("Deep waves\\index{waves} and tides\\index{tide\"!spring}."), "{tex}");
    in_order(&tex, &["\\usepackage{makeidx}", "\\makeindex", "\\begin{document}", "\\printindex"]);
}

/// Endnotes: the endnotes package's `\\endnote`, printed by `\\theendnotes`
/// before the references; they come back as notes, the layout's endnotes on.
#[test]
fn endnotes_are_the_endnotes_package_s() {
    let mut paper =
        deck_core::paper::markdown::from_markdown("Deep water^[First note.] is far^[Second note.].\n").unwrap();
    paper.layout.endnotes = true;
    paper.meta.language = "de".into();
    let tex = main_tex(&paper, &Sources::default()).0;
    assert!(tex.contains("Deep water\\endnote{First note.} is far"), "{tex}");
    assert!(tex.contains("\\usepackage{endnotes}"), "{tex}");
    assert!(tex.contains("\\renewcommand{\\notesname}{Anmerkungen}\n\\begin{document}"), "{tex}");
    assert!(tex.contains("\\theendnotes\n\n\\end{document}"), "{tex}");
    let back = crate::paper_from_latex::read_latex(&tex, Path::new(".")).unwrap().paper;
    assert!(back.layout.endnotes);
    let texts: Vec<String> = back.blocks.iter().map(|b| b.text()).collect();
    assert_eq!(texts, vec![paper.blocks[0].text()]);
    // Without notes, no package.
    let mut plain = deck_core::paper::markdown::from_markdown("No note.\n").unwrap();
    plain.layout.endnotes = true;
    assert!(!main_tex(&plain, &Sources::default()).0.contains("endnotes"));
}

/// A numbered list that starts at 4, again at 10 further on, with a list
/// inside: the counters are set, and come back as the starts.
#[test]
fn lists_start_at_their_numbers() {
    let paper = deck_core::paper::markdown::from_markdown(
        "4. Four\n5. Five\n    1. Inner\n    2. Inner two\n10. Ten\n11. Eleven\n",
    )
    .unwrap();
    let starts: Vec<Option<u32>> = paper
        .blocks
        .iter()
        .map(|b| match b.kind {
            BlockKind::ListItem { start, .. } => start,
            _ => None,
        })
        .collect();
    assert_eq!(starts, [Some(4), None, None, None, Some(10), None]);
    let tex = main_tex(&paper, &Sources::default()).0;
    assert!(tex.contains("\\setcounter{enumi}{3}\n  \\item Four"), "{tex}");
    assert!(tex.contains("\\setcounter{enumi}{9}\n  \\item Ten"), "{tex}");
    let back = crate::paper_from_latex::read_latex(&tex, Path::new(".")).unwrap().paper;
    let kinds: Vec<_> = back.blocks.iter().map(|b| b.kind.clone()).collect();
    assert_eq!(kinds, paper.blocks.iter().map(|b| b.kind.clone()).collect::<Vec<_>>());
    // enumitem's start.
    let tex = "\\documentclass{article}\\begin{document}\\begin{enumerate}[start=7]\\item Seven\\item Eight\\end{enumerate}\\end{document}";
    let back = crate::paper_from_latex::read_latex(tex, Path::new(".")).unwrap().paper;
    assert!(matches!(back.blocks[0].kind, BlockKind::ListItem { start: Some(7), .. }), "{:?}", back.blocks);
}

/// Footnotes numbered *, †…: `\fnsymbol` in LaTeX, read back; more notes
/// than LaTeX has symbols, a warning.
#[test]
fn footnote_symbols_go_to_latex_and_come_back() {
    let mut paper = deck_core::paper::markdown::from_markdown("Waves^[Deep.] and tanks^[Shallow.].\n").unwrap();
    paper.layout.footnote_numbering = "*".into();
    let (tex, warnings) = main_tex(&paper, &Sources::default());
    assert!(tex.contains("\\renewcommand{\\thefootnote}{\\fnsymbol{footnote}}"), "{tex}");
    assert!(warnings.is_empty(), "{warnings:?}");
    let back = crate::paper_from_latex::read_latex(&tex, std::path::Path::new("/nowhere")).unwrap().paper;
    assert_eq!(back.layout.footnote_numbering, "*");
    let many = "Text^[Note.] ".repeat(10);
    let mut paper = deck_core::paper::markdown::from_markdown(&many).unwrap();
    paper.layout.footnote_numbering = "*".into();
    let warnings = main_tex(&paper, &Sources::default()).1;
    assert!(warnings.iter().any(|w| w.contains("10 footnotes")), "{warnings:?}");
}

/// A picture cut by `trim` (and `clip`) keeps its crop: read from LaTeX,
/// typeset by Typst, written back for graphicx.
#[cfg(feature = "typst")]
#[test]
fn cropped_pictures_keep_their_crop() {
    let tex = "\\documentclass{article}\\usepackage{graphicx}\\begin{document}\n\\begin{figure}\n\\includegraphics[width=0.5\\linewidth,trim=1cm 2mm 0 3bp,clip]{tank.png}\n\\caption{Tank.}\n\\end{figure}\n\\end{document}\n";
    let import = crate::paper_from_latex::read_latex(tex, std::path::Path::new("/nowhere")).unwrap();
    let Some(BlockKind::Figure { crop, .. }) =
        import.paper.blocks.iter().map(|b| &b.kind).find(|k| matches!(k, BlockKind::Figure { .. }))
    else {
        panic!("{:?}", import.paper.blocks)
    };
    assert_eq!(*crop, Some([28.35, 5.67, 0.0, 3.0]));
    let mut paper = import.paper.clone();
    for block in &mut paper.blocks {
        if let BlockKind::Figure { src, .. } = &mut block.kind {
            *src = "assets/tank.png".into();
        }
    }
    let (dir, out) = folders("crop");
    let source = deck_typst::Engine::for_deck(&dir).paper_source(&paper);
    assert!(source.contains("clip: true") && source.contains("28.35pt"), "{source}");
    let pdf = deck_typst::Engine::for_deck(&dir).paper_pdf(&paper).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    export_latex(&paper, &dir, &out).unwrap();
    let tex = std::fs::read_to_string(out.join("main.tex")).unwrap();
    assert!(
        tex.contains("\\includegraphics[width=0.50\\linewidth,trim=28.35 5.67 0 3,clip]{assets/tank.png}"),
        "{tex}"
    );
}

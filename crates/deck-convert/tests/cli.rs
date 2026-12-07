//! The command line, end to end: each subcommand on real folders, and the
//! chains the parts were written for — a written document from Markdown
//! to a Typst PDF and to a LaTeX project pdfLaTeX compiles, a deck through
//! PowerPoint and back, a notation file to Typst and LaTeX, a layout from
//! LaTeX to Typst and into a document, a deck of the Python package read
//! here.
//!
//! What needs the Typst engine is checked with `--features typst`, and
//! that it is refused with a reason without. What needs a program that is
//! not installed (pdflatex, bibtex, python3, pdftotext) is skipped, with a
//! line on the standard error saying so.

use std::path::{Path, PathBuf};
use std::process::Command;

use deck_core::paper::{markdown, presets, Layout, Paper, PAPER_FILE};
use deck_core::{
    native, Deck, Element, Image, MathBlock, Paragraph, Rect, Run, Shape, ShapeKind, Slide, Step, TextBox,
};

const TYPST: bool = cfg!(feature = "typst");

/// The repository's root.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A folder of the temporary directory for a test, emptied.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("decker-cli-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn s(path: &Path) -> &str {
    path.to_str().unwrap()
}

/// Runs the converter: whether it succeeded, what it printed, what it
/// reported.
fn convert(arguments: &[&str]) -> (bool, String, String) {
    let output =
        Command::new(env!("CARGO_BIN_EXE_deck-convert")).args(arguments).env_remove("RUST_BACKTRACE").output().unwrap();
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// A run that must succeed: what it printed and what it reported.
#[track_caller]
fn ok(arguments: &[&str]) -> (String, String) {
    let (success, out, err) = convert(arguments);
    assert!(success, "deck-convert {arguments:?} fails:\n{err}");
    (out, err)
}

/// A run that must fail: its error message.
#[track_caller]
fn fails(arguments: &[&str]) -> String {
    let (success, out, err) = convert(arguments);
    assert!(!success, "deck-convert {arguments:?} succeeds:\n{out}");
    assert!(err.starts_with("Error: "), "{err}");
    assert!(!err.contains("panicked"), "{err}");
    err
}

fn found(program: &str) -> bool {
    Command::new(program).arg("--version").output().is_ok()
}

/// Whether `program` is installed; says so when it is not.
fn installed(program: &str, what: &str) -> bool {
    let there = found(program);
    if !there {
        eprintln!("{program} is not installed: {what} is not checked");
    }
    there
}

/// Runs a program in `dir`; the end of its output when it fails.
#[track_caller]
fn run(program: &str, arguments: &[&str], dir: &Path) {
    let output = Command::new(program).args(arguments).current_dir(dir).output().unwrap();
    if !output.status.success() {
        let text = String::from_utf8_lossy(&output.stdout);
        let lines: Vec<&str> = text.lines().collect();
        panic!("{program} {arguments:?} fails:\n{}", lines[lines.len().saturating_sub(40)..].join("\n"));
    }
}

const LATEX: [&str; 3] = ["-interaction=nonstopmode", "-halt-on-error", "main.tex"];

/// Compiles `main.tex` of `dir` until its references are resolved, with
/// BibTeX in between when the document has a bibliography.
#[track_caller]
fn pdflatex(dir: &Path, bibliography: bool) {
    run("pdflatex", &LATEX, dir);
    if bibliography {
        if !installed("bibtex", "the list of references") {
            return;
        }
        run("bibtex", &["main"], dir);
        run("pdflatex", &LATEX, dir);
    }
    run("pdflatex", &LATEX, dir);
    let log = std::fs::read_to_string(dir.join("main.log")).unwrap();
    assert!(!log.contains("undefined"), "references and citations resolve:\n{log}");
    assert!(dir.join("main.pdf").is_file());
}

/// The text of a PDF file, without its line breaks; `None` without pdftotext.
fn pdf_text(pdf: &Path) -> Option<String> {
    if !installed("pdftotext", "the text of the PDF") {
        return None;
    }
    let output = Command::new("pdftotext").args([s(pdf), "-"]).output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    Some(String::from_utf8_lossy(&output.stdout).split_whitespace().collect::<Vec<_>>().join(" "))
}

fn is_pdf(path: &Path) -> bool {
    std::fs::read(path).is_ok_and(|bytes| bytes.starts_with(b"%PDF-") && bytes.len() > 1000)
}

fn read_paper(dir: &Path) -> Paper {
    markdown::from_markdown(&std::fs::read_to_string(dir.join(PAPER_FILE)).unwrap()).unwrap()
}

fn copy_example(to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    std::fs::copy(root().join("examples/report").join(PAPER_FILE), to.join(PAPER_FILE)).unwrap();
    std::fs::create_dir_all(to.join("figures")).unwrap();
    let drawing = "figures/tank.fig.json";
    std::fs::copy(root().join("examples/report").join(drawing), to.join(drawing)).unwrap();
}

// ------------------------------------------------------- written documents

/// The example of the documentation is a document as the writer writes
/// it, and goes to a PDF and to LaTeX with nothing to report.
#[test]
fn the_example_report_goes_to_pdf_and_latex() {
    let base = folder("example");
    let report = base.join("report");
    copy_example(&report);
    let text = std::fs::read_to_string(report.join(PAPER_FILE)).unwrap();
    let paper = markdown::from_markdown(&text).unwrap();
    assert_eq!(markdown::to_markdown(&paper), text, "the example is in the format the editor saves");
    assert_eq!(paper.labels(), ["sec:intro", "fig:tank", "eq:dispersion", "tab:speeds"]);

    // To LaTeX, in the folder named after the document's: the drawing is
    // a PDF there when the build can draw it.
    let (out, err) = ok(&["paper-latex", s(&report)]);
    if TYPST {
        assert!(out.starts_with("2 files written to ") && err.is_empty(), "{out}{err}");
        assert!(is_pdf(&base.join("report-latex/figures/tank-drawing.pdf")));
    } else {
        assert!(out.starts_with("1 files written to ") && err.contains("tank.fig.json"), "{out}{err}");
    }
    let latex = base.join("report-latex");
    let tex = std::fs::read_to_string(latex.join("main.tex")).unwrap();
    for part in [
        "\\title{Waves in a tank}",
        "\\date{May 2026}",
        "\\section{Introduction}\\label{sec:intro}",
        "$c = \\sqrt{g h}$",
        "tied by \\eqref{eq:dispersion}, discussed in Section~\\ref{sec:intro}.",
        "\\begin{aligned}",
        "\\caption{Measured speeds.}\n  \\label{tab:speeds}",
        "Table~\\ref{tab:speeds}",
        "\\section*{Acknowledgements}",
    ] {
        assert!(tex.contains(part), "`{part}` is missing in:\n{tex}");
    }
    let body = tex.split_once("\\begin{document}").unwrap().1;
    assert!(!body.contains('@'), "every reference is resolved:\n{body}");
    if installed("pdflatex", "the compilation of the example") {
        pdflatex(&latex, false);
        if let Some(text) = pdf_text(&latex.join("main.pdf")) {
            assert!(text.contains("tied by (1), discussed in Section 1."), "{text}");
            assert!(text.contains("The speeds of Table 1 follow"), "{text}");
        }
    }

    // To a Word file, next to the folder: a package Word opens.
    let (out, err) = ok(&["paper-docx", s(&report)]);
    assert!(out.starts_with("written to ") && err.is_empty() == TYPST, "{out}{err}");
    let docx = std::fs::read(base.join("report.docx")).unwrap();
    assert!(docx.starts_with(b"PK") && docx.len() > 4000);

    // To a PDF, next to the folder.
    if TYPST {
        let (out, err) = ok(&["paper-pdf", s(&report)]);
        assert!(out.starts_with("2 pages written to ") && err.is_empty(), "{out}{err}");
        assert!(is_pdf(&base.join("report.pdf")));
        if let Some(text) = pdf_text(&base.join("report.pdf")) {
            assert!(text.contains("Waves in a tank") && text.contains("Ada Lovelace"), "{text}");
            assert!(text.contains("discussed in Section 1.") && text.contains("Table 1: Measured speeds."), "{text}");
            assert!(text.contains("The speeds of Table 1 follow"), "{text}");
        }
        // To a Typst project, next to the folder: the source without the editor's marks.
        let (out, err) = ok(&["paper-typst", s(&report)]);
        assert!(
            out.contains("files written to ") && out.contains("typst compile main.typ") && err.is_empty(),
            "{out}{err}"
        );
        let main = std::fs::read_to_string(base.join("report-typst/main.typ")).unwrap();
        assert!(main.contains("Waves in a tank") && main.contains("#ref(label(\"eq:dispersion\"))"), "{main}");
        assert!(!main.contains("dkr-") && !main.contains("dkb-"), "{main}");
    } else {
        assert!(fails(&["paper-pdf", s(&report)]).contains("typst"));
        assert!(fails(&["paper-typst", s(&report)]).contains("typst"));
    }
    std::fs::remove_dir_all(&base).unwrap();
}

const BIB: &str = "@article{lamb1932,\n  author = {Lamb, Horace},\n  title = {Hydrodynamics of waves},\n  journal = {J. Fluid Mech.},\n  year = {1932},\n  volume = {1},\n  pages = {1--2},\n}\n\n@book{stokes:1847,\n  author = {Stokes, George},\n  title = {On the theory of oscillatory waves},\n  publisher = {Cambridge},\n  year = {1847},\n}\n";

/// The example with what a real report has: the notations of
/// `examples/notations.toml` (with a tag, and a prefixed name), a
/// bibliography, a picture, a vector picture and a Typst figure.
fn full_report(report: &Path) {
    copy_example(report);
    // Without the example's drawing: this report has figures of its own.
    let text = std::fs::read_to_string(report.join(PAPER_FILE)).unwrap();
    let kept: Vec<&str> = text.lines().filter(|l| !l.contains("figures/tank.fig.json")).collect();
    std::fs::write(report.join(PAPER_FILE), kept.join("\n") + "\n").unwrap();
    std::fs::remove_file(report.join("figures/tank.fig.json")).unwrap();
    for sub in ["typst", "assets", "figures"] {
        std::fs::create_dir_all(report.join(sub)).unwrap();
    }
    let notations = std::fs::read_to_string(root().join("examples/notations.toml")).unwrap();
    let prefixed = "\n[notations.blq.thickness]\nsymbol = { latex = '\\delta_{99}', typst = 'delta_(99)' }\ndescription = \"Thickness\"\n";
    std::fs::write(report.join("notations.toml"), notations + prefixed).unwrap();
    std::fs::write(report.join("typst/refs.bib"), BIB).unwrap();
    std::fs::copy(root().join("tests/fixtures/red.png"), report.join("assets/my tank.png")).unwrap();
    std::fs::write(
        report.join("assets/plot.svg"),
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 20"><rect width="40" height="20" fill="red"/></svg>"#,
    )
    .unwrap();
    // A figure in Typst that uses the document's notations.
    std::fs::write(
        report.join("figures/sketch.typ"),
        "#import \"/notations.typ\": *\n#rect(width: 3cm, height: 2cm)[sketched $velocity$]\n",
    )
    .unwrap();
    let text = std::fs::read_to_string(report.join(PAPER_FILE)).unwrap();
    let front = "\n[bibliography]\nfile = \"refs.bib\"\nstyle = \"ieee\"\n\n[notations]\nlanguage = \"en\"\ntags = [\"turbulence\"]\n+++\n\n# Introduction";
    let text = text.replacen("\n+++\n\n# Introduction", front, 1);
    assert!(text.contains("[bibliography]"), "the front matter of the example ends where it did");
    let more = r#"
# Theory with @les {#sec:theory}

Following @lamb1932 and @stokes:1847, a @cfd run gives $velocity$ and $pressure$ @wrt $blq.thickness$; @cfd again, $redelta$ and $norm(velocity)_freestream$. See @fig:tank, @fig:plot, @fig:sketch and @eq:ns.

$$ density (partial velocity) / (partial t) = - nabla pressure + viscosity nabla^2 velocity $$ {#eq:ns}

![The tank of a @cfd run, at $pressure$.](assets/my tank.png){#fig:tank width=40%}

![A plot.](assets/plot.svg){#fig:plot width=50%}

![A sketch.](figures/sketch.typ){#fig:sketch}

| Quantity | Symbol      |
|----------|-------------|
| Speed    | $velocity$  |
| Source   | @lamb1932   |
Table: Notations, @wrt the text. {#tab:notations}
"#;
    std::fs::write(report.join(PAPER_FILE), text + more).unwrap();
}

/// The whole chain on a document with notations, a bibliography and
/// figures: Markdown to a Typst PDF, and to LaTeX, BibTeX and pdfLaTeX.
#[test]
fn a_report_with_notations_a_bibliography_and_figures_goes_all_the_way() {
    let base = folder("report");
    let report = base.join("report");
    full_report(&report);
    let paper = read_paper(&report);
    assert!(paper.bibliography.is_some() && paper.notations.is_some());
    assert_eq!(paper.labels().len(), 9);

    let latex = base.join("latex");
    let (out, err) = ok(&["paper-latex", s(&report), "-o", s(&latex)]);
    let mut files = vec!["main.tex", "refs.bib", "notations.tex", "assets/my-tank.png"];
    if TYPST {
        files.extend(["assets/plot-svg.pdf", "figures/sketch-typ.pdf"]);
        assert!(err.is_empty(), "nothing to report: {err}");
        assert!(is_pdf(&latex.join("figures/sketch-typ.pdf")) && is_pdf(&latex.join("assets/plot-svg.pdf")));
    } else {
        // Without the engine the vector figures are not converted, and it is said.
        assert_eq!(err.matches("warning: ").count(), 2, "{err}");
        assert!(err.contains("plot.svg") && err.contains("sketch.typ"), "{err}");
    }
    assert!(out.starts_with(&format!("{} files written to ", files.len())), "{out}");
    for file in files {
        assert!(latex.join(file).is_file(), "{file} is not written");
    }
    let tex = std::fs::read_to_string(latex.join("main.tex")).unwrap();
    for part in [
        "\\input{notations}",
        "\\section{Theory with \\ac{les}}\\label{sec:theory}",
        "Following \\cite{lamb1932} and \\cite{stokes:1847}, a \\ac{cfd} run gives $\\velocity$ and $\\pressure$ \\ac{wrt} $\\blqthickness$; \\ac{cfd} again, $\\redelta$ and ${\\norm{\\velocity}}_{\\freestream}$.",
        "See Figure~\\ref{fig:tank}, Figure~\\ref{fig:plot}, Figure~\\ref{fig:sketch} and \\eqref{eq:ns}.",
        "\\density \\frac{\\partial \\velocity}{\\partial t} = - \\nabla \\pressure + \\viscosity \\nabla^2 \\velocity",
        "\\includegraphics[width=0.40\\linewidth]{assets/my-tank.png}\n  \\caption{The tank of a \\ac{cfd} run, at $\\pressure$.}\n  \\label{fig:tank}",
        "Source & \\cite{lamb1932} \\\\",
        "\\caption{Notations, \\ac{wrt} the text.}",
        "\\bibliographystyle{ieeetr}\n\\bibliography{refs}",
    ] {
        assert!(tex.contains(part), "`{part}` is missing in:\n{tex}");
    }
    let body = tex.split_once("\\begin{document}").unwrap().1;
    assert!(!body.contains('@'), "every `@name` is resolved:\n{body}");
    let notations = std::fs::read_to_string(latex.join("notations.tex")).unwrap();
    assert!(notations.contains("{\\blqthickness}") && notations.contains("\\DeclareAcronym{les}"), "{notations}");

    if installed("pdflatex", "the compilation of the LaTeX project") {
        pdflatex(&latex, true);
        if let (Some(text), true) = (pdf_text(&latex.join("main.pdf")), found("bibtex")) {
            for part in [
                "Theory with large-eddy simulation (LES)",
                "Following [1] and [2], a computational fluid dynamics (CFD) run gives",
                "; CFD again,",
                "See Figure 1, Figure 2, Figure 3 and (2).",
                "Figure 1: The tank of a CFD run",
                "References [1] H. Lamb,",
                "[2] G. Stokes,",
            ] {
                assert!(text.contains(part), "`{part}` is missing in the LaTeX PDF:\n{text}");
            }
        }
    }

    if TYPST {
        let pdf = base.join("out.pdf");
        let (out, err) = ok(&["paper-pdf", s(&report), "-o", s(&pdf)]);
        assert!(err.is_empty(), "every block typesets: {err}");
        assert!(out.contains(" pages written to "), "{out}");
        assert!(is_pdf(&pdf));
        if let Some(text) = pdf_text(&pdf) {
            for part in [
                "Theory with large-eddy simulation (LES)",
                "Following [1] and [2], a computational fluid dynamics (CFD) run gives",
                "; CFD again,",
                "See Figure 1, Figure 2, Figure 3 and",
                "Figure 1: The tank of a CFD run",
                "Figure 3: A sketch.",
                "Table 2: Notations, w.r.t. the text.",
                "[1] H. Lamb,",
                "[2] G. Stokes,",
            ] {
                assert!(text.contains(part), "`{part}` is missing in the Typst PDF:\n{text}");
            }
            assert!(!text.replace("ada@example.org", "").contains('@'), "every `@name` is resolved:\n{text}");
        }
    }
    std::fs::remove_dir_all(&base).unwrap();
}

/// What is wrong in a document's folder is said, by name; what can be
/// done without it is done.
#[test]
fn a_document_folder_with_mistakes() {
    let base = folder("mistakes");
    let report = base.join("report");
    // No folder, no `paper.md`.
    for command in ["paper-latex", "paper-pdf"] {
        if command == "paper-pdf" && !TYPST {
            continue;
        }
        assert!(fails(&[command, s(&report)]).contains(PAPER_FILE));
        assert!(!base.join("report-latex").exists() && !base.join("report.pdf").exists());
    }
    // A front matter that is not TOML, or not closed.
    std::fs::create_dir_all(&report).unwrap();
    for bad in ["+++\ntitle = \n+++\n\nText.\n", "+++\ntitle = \"never closed\"\n\nText.\n"] {
        std::fs::write(report.join(PAPER_FILE), bad).unwrap();
        let error = fails(&["paper-latex", s(&report), "-o", s(&base.join("out"))]);
        assert!(error.contains(PAPER_FILE) && !base.join("out").exists(), "{error}");
        assert!(fails(&["paper-layout", s(&report)]).contains(PAPER_FILE));
    }
    // A bibliography, notations and a figure that are not there, a notation file with a mistake:
    // the document is written, with its `@names` as text, and each is reported.
    let text = "+++\ntitle = \"T\"\n\n[bibliography]\nfile = \"refs.bib\"\n\n[notations]\n+++\n\nAs @lamb1932 says of @cfd, $x^2$.\n\n![Lost.](assets/lost.png){#fig:lost}\n";
    std::fs::write(report.join(PAPER_FILE), text).unwrap();
    std::fs::write(report.join("notations.toml"), "[notations.speed\n").unwrap();
    let latex = base.join("latex");
    let (_, err) = ok(&["paper-latex", s(&report), "-o", s(&latex)]);
    for what in ["refs.bib", "notations", "lost.png"] {
        assert!(err.lines().any(|l| l.starts_with("warning: ") && l.contains(what)), "{what} is not reported:\n{err}");
    }
    let tex = std::fs::read_to_string(latex.join("main.tex")).unwrap();
    assert!(tex.contains("As @lamb1932 says of @cfd, $x^2$.") && !tex.contains("\\input{notations}"), "{tex}");
    if installed("pdflatex", "the compilation of a document with mistakes") {
        pdflatex(&latex, false);
    }
    if TYPST {
        let error = fails(&["paper-pdf", s(&report)]);
        assert!(error.contains("TOML") || error.contains("notations"), "the notation file is named: {error}");
        std::fs::remove_file(report.join("notations.toml")).unwrap();
        let (out, err) = ok(&["paper-pdf", s(&report)]);
        assert!(out.starts_with("1 pages written to "), "{out}");
        assert_eq!(err.matches("warning: a block does not typeset").count(), 1, "the missing picture: {err}");
        assert!(is_pdf(&base.join("report.pdf")));
    }
    std::fs::remove_dir_all(&base).unwrap();
}

// ----------------------------------------------------------------- layouts

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.6
}

/// What a layout keeps through LaTeX and Typst: the page, the margins,
/// the columns, the text size.
#[track_caller]
fn same_page(read: &Layout, expected: &Layout, through: &str) {
    assert!(close(read.width, expected.width) && close(read.height, expected.height), "{through}: {read:?}");
    let (m, e) = (&read.margins, &expected.margins);
    assert!(
        close(m.top, e.top) && close(m.right, e.right) && close(m.bottom, e.bottom) && close(m.left, e.left),
        "{through}: margins {m:?}, expected {e:?}"
    );
    assert_eq!((read.columns, read.heading_numbers), (expected.columns, expected.heading_numbers), "{through}");
    assert!(close(read.size, expected.size), "{through}: {} pt, expected {}", read.size, expected.size);
    if expected.columns > 1 {
        assert!(close(read.gutter, expected.gutter), "{through}: gutter {}", read.gutter);
    }
}

/// `paper-layout`: the built-in layouts by name, to LaTeX, read back from
/// LaTeX, to a Typst template, read back from it, into a document.
#[test]
fn layouts_go_through_latex_and_typst_into_a_document() {
    let base = folder("layouts");
    let (list, _) = ok(&["paper-layout"]);
    let names: Vec<String> = presets().into_iter().map(|l| l.name).collect();
    assert_eq!(list.lines().count(), names.len());
    for (line, name) in list.lines().zip(&names) {
        assert!(line.starts_with(&format!("{name}: ")), "{line}");
    }
    let document = base.join("doc");
    copy_example(&document);
    let blocks = read_paper(&document).blocks;
    for preset in presets() {
        let stem = preset.name.replace(' ', "-");
        let tex = base.join(format!("{stem}.tex"));
        // By name, whatever its case.
        let (out, _) = ok(&["paper-layout", &preset.name.to_uppercase(), "-o", s(&tex)]);
        assert!(out.starts_with(&format!("{}: ", preset.name)) && out.contains("written to "), "{out}");
        // From LaTeX into the document.
        let (out, _) = ok(&["paper-layout", s(&tex), "--into", s(&document)]);
        assert!(out.contains("layout of ") && out.contains(" replaced"), "{out}");
        let from_latex = read_paper(&document);
        let class = preset.latex_class.as_ref().map(|c| c.name.as_str()).filter(|n| *n != "article");
        if class.is_none() {
            same_page(&from_latex.layout, &preset, &format!("{} through LaTeX", preset.name));
        } else {
            // A journal's class decides the page: the layout keeps the class and the text's width.
            let (read, expected) = (from_latex.layout.text_width(), preset.text_width());
            assert!((read - expected).abs() < 2.0, "{}: a text {read} pt wide, expected {expected}", preset.name);
        }
        assert_eq!(
            from_latex.layout.latex_class.as_ref().map(|c| c.name.as_str()).filter(|n| *n != "article"),
            class,
            "the class of {}",
            preset.name
        );
        assert_eq!(from_latex.layout.name, preset.name);
        let read = &from_latex;
        assert_eq!(read.blocks, blocks, "the text is untouched");
        // From the document to a Typst template, and back from it.
        let typ = base.join(format!("{stem}.typ"));
        if TYPST {
            ok(&["paper-layout", s(&document), "-o", s(&typ)]);
            let (out, _) = ok(&["paper-layout", s(&typ), "--into", s(&document)]);
            assert!(out.contains(" replaced"), "{out}");
            let read = read_paper(&document);
            same_page(&read.layout, &from_latex.layout, &format!("{} through LaTeX then Typst", preset.name));
            assert_eq!(read.blocks, blocks);
        } else {
            assert!(fails(&["paper-layout", s(&document), "-o", s(&typ)]).contains("typst feature"));
            assert!(!typ.exists());
        }
    }
    // To a Word template, and back from it.
    let dotx = base.join("house.dotx");
    let (out, _) = ok(&["paper-layout", "Two-column article", "-o", s(&dotx)]);
    assert!(out.contains("written to "), "{out}");
    let (out, _) = ok(&["paper-layout", s(&dotx), "--into", s(&document)]);
    assert!(out.starts_with("house: ") && out.contains(" replaced"), "{out}");
    let two = presets().into_iter().find(|l| l.name == "Two-column article").unwrap();
    let read = read_paper(&document);
    assert_eq!((read.layout.columns, read.layout.size), (two.columns, two.size));
    same_page(&read.layout, &two, "Two-column article through Word");
    // What is neither a layout's name nor a file; a folder that is not a document.
    assert!(fails(&["paper-layout", "No such layout"]).contains("No such layout"));
    let (out, _) = ok(&["paper-layout", "JFM"]);
    assert!(!out.contains("written") && !out.contains("replaced"), "only shown: {out}");
    assert!(fails(&["paper-layout", "JFM", "--into", s(&base.join("nothing"))]).contains(PAPER_FILE));
    std::fs::remove_dir_all(&base).unwrap();
}

// ------------------------------------------------------------------- decks

/// A deck of three slides with a section, notes, build steps, a picture,
/// a shape and a formula, saved in `dir`.
fn talk(dir: &Path) -> Deck {
    let mut deck = Deck::new("Talk");
    let src =
        native::add_asset(dir, "red.png", &std::fs::read(root().join("tests/fixtures/red.png")).unwrap()).unwrap();
    let title = |text: &str| Element::Text(TextBox::plain(Rect::new(40.0, 30.0, 880.0, 80.0), text));
    let mut body = TextBox::plain(Rect::new(40.0, 130.0, 880.0, 300.0), "First point");
    body.paragraphs.push(Paragraph { runs: vec![Run { bold: true, ..Run::plain("Second") }], ..Default::default() });
    body.steps = vec![Step::disappear(0), Step::appear(1)];
    deck.slides.push(Slide {
        section: Some("Intro".into()),
        notes: "Say hello.".into(),
        elements: vec![title("Welcome"), Element::Text(body)],
        ..Default::default()
    });
    deck.slides.push(Slide {
        elements: vec![
            title("A picture"),
            Element::Image(Image { rect: Rect::new(100.0, 150.0, 200.0, 200.0), src, ..Default::default() }),
            Element::Shape(Shape {
                rect: Rect::new(400.0, 150.0, 100.0, 60.0),
                kind: ShapeKind::Ellipse,
                fill: Some(deck_core::Color::rgb(200, 0, 0)),
                steps: vec![Step::disappear(0), Step::appear(1), Step::disappear(2)],
                ..Default::default()
            }),
        ],
        ..Default::default()
    });
    deck.slides.push(Slide {
        section: Some("End".into()),
        elements: vec![
            title("A formula"),
            Element::Math(MathBlock {
                rect: Rect::new(100.0, 200.0, 300.0, 80.0),
                source: "x^2 + y^2 = z^2".into(),
                ..Default::default()
            }),
        ],
        ..Default::default()
    });
    native::save(&deck, dir).unwrap();
    deck
}

fn titles(deck: &Deck) -> Vec<String> {
    deck.slides.iter().map(Slide::title).collect()
}

/// `info`, `export`, `import`, `render`, `pack`, `unpack`, `copy` and
/// `layouts` on a deck folder, and what each refuses.
#[test]
fn a_deck_goes_through_powerpoint_archives_and_copies() {
    let base = folder("deck");
    let dir = base.join("talk.deck");
    let deck = talk(&dir);

    let (info, _) = ok(&["info", s(&dir)]);
    assert!(info.starts_with("Talk (960 x 540 pt, 3 slides)\n"), "{info}");
    let lines: Vec<&str> = info.lines().map(str::trim).collect();
    assert_eq!(lines[1], "── Intro");
    assert!(lines[2].starts_with("1  Welcome") && lines[2].ends_with("2 elements, 1 steps [notes]"), "{info}");
    assert!(lines[3].starts_with("2  A picture") && lines[3].ends_with("3 elements, 2 steps"), "{info}");
    assert_eq!(lines[4], "── End");
    assert_eq!(ok(&["layouts", s(&dir)]).0.trim(), "no layouts");

    // To PowerPoint (next to the folder) and back.
    let (out, err) = ok(&["export", s(&dir)]);
    assert!(out.contains("3 slides written to "), "{out}");
    // The formula goes out as a picture with the engine; without it, it is reported.
    assert_eq!(err.contains("warning: "), !TYPST, "{err}");
    let pptx = base.join("talk.pptx");
    let back = base.join("back.deck");
    let (out, _) = ok(&["import", s(&pptx), "-o", s(&back)]);
    assert!(out.contains("3 slides written to "), "{out}");
    let read = native::load(&back).unwrap();
    assert_eq!(titles(&read), titles(&deck));
    assert_eq!(read.slides[0].notes, "Say hello.");
    assert_eq!(
        read.slides.iter().map(|s| s.section.as_deref()).collect::<Vec<_>>(),
        [Some("Intro"), None, Some("End")]
    );
    assert_eq!(read.slides.iter().map(Slide::last_step).collect::<Vec<_>>(), [1, 2, 0]);
    assert!(read.slides[1].elements.iter().any(|e| matches!(e, Element::Image(i) if back.join(&i.src).is_file())));
    // Never over a folder that is there; not from what is not a presentation.
    assert!(fails(&["import", s(&pptx), "-o", s(&back)]).contains("already exists"));
    std::fs::write(base.join("fake.pptx"), "not a zip").unwrap();
    assert!(fails(&["import", s(&base.join("fake.pptx"))]).contains("fake.pptx"));
    assert!(!base.join("fake.deck").exists(), "a failed import leaves no folder");
    assert!(fails(&["import", s(&base.join("nothing.pptx"))]).contains("nothing.pptx"));
    assert!(fails(&["export", s(&base.join("nothing.deck"))]).contains("nothing.deck"));
    assert!(fails(&["info", s(&base)]).contains("deck.json"));

    // One SVG per slide, at its last step, the pictures found from where the SVG is.
    for out_dir in [dir.join("svg"), base.join("pictures/of/talk")] {
        let (out, _) = if out_dir.starts_with(&dir) {
            ok(&["render", s(&dir)])
        } else {
            std::fs::create_dir_all(&out_dir).unwrap();
            ok(&["render", s(&dir), "-o", s(&out_dir)])
        };
        assert!(out.starts_with("3 slides rendered to "), "{out}");
        for i in 1..=3 {
            let svg = std::fs::read_to_string(out_dir.join(format!("slide{i}.svg"))).unwrap();
            assert!(svg.starts_with("<svg") && svg.trim_end().ends_with("</svg>"), "slide {i}");
        }
        let svg = std::fs::read_to_string(out_dir.join("slide2.svg")).unwrap();
        // The first reference that is not to a glyph of the SVG itself.
        let href = svg
            .split("xlink:href=\"")
            .skip(1)
            .map(|rest| rest.split_once('"').unwrap().0)
            .find(|href| !href.starts_with('#'))
            .expect("the picture is referred to");
        assert!(out_dir.join(href).is_file(), "{href} is not a file from {}", out_dir.display());
        assert!(svg.contains("<g id=\"e2\" opacity=\"0\"><ellipse"), "the shape is gone at the last step");
        let first = std::fs::read_to_string(out_dir.join("slide1.svg")).unwrap();
        assert!(!first.contains("opacity=\"0\""), "the text has appeared at the last step");
    }

    // An archive of the folder (with what `render` wrote in it), unpacked elsewhere.
    let (out, _) = ok(&["pack", s(&dir)]);
    assert!(out.contains("5 files packed into "), "deck.json, the picture and three SVG: {out}");
    let unpacked = base.join("un.deck");
    ok(&["unpack", s(&base.join("talk.deckz")), "-o", s(&unpacked)]);
    assert_eq!(native::load(&unpacked).unwrap(), deck);
    assert!(fails(&["unpack", s(&base.join("talk.deckz")), "-o", s(&unpacked)]).contains("already holds a deck"));
    assert!(fails(&["unpack", s(&pptx), "-o", s(&base.join("x.deck"))]).contains("not a deck archive"));
    assert!(fails(&["pack", s(&base)]).contains("not a deck folder"));

    // Slides copied into another deck, with their pictures.
    let other = base.join("other.deck");
    let mut small = Deck::new("Other");
    small.slides.push(Slide::default());
    native::save(&small, &other).unwrap();
    let (out, _) = ok(&["copy", s(&dir), "2-3,1", s(&other), "--at", "1"]);
    assert!(out.starts_with("3 slides copied into ") && out.contains("(4 slides now)"), "{out}");
    let read = native::load(&other).unwrap();
    assert_eq!(titles(&read), ["A picture", "A formula", "Welcome", ""]);
    assert!(other.join("assets/red.png").is_file());
    let before = std::fs::read(other.join("deck.json")).unwrap();
    for spec in ["0", "4", "3-2", "two", "1,,2", ""] {
        let error = fails(&["copy", s(&dir), spec, s(&other)]);
        assert!(!error.is_empty(), "{spec}");
        assert_eq!(std::fs::read(other.join("deck.json")).unwrap(), before, "{spec} changes nothing");
    }
    let (out, _) = ok(&["copy", s(&dir), "all", s(&other)]);
    assert!(out.contains("(7 slides now)"), "{out}");
    std::fs::remove_dir_all(&base).unwrap();
}

/// `pdf` and `typst`: a page per slide, per step, the handout; the Typst
/// project. Without the engine, a reason.
#[test]
fn a_deck_goes_to_pdf_and_to_a_typst_project() {
    let base = folder("deck-pdf");
    let dir = base.join("talk.deck");
    let deck = talk(&dir);
    if !TYPST {
        for command in ["pdf", "typst"] {
            assert!(fails(&[command, s(&dir)]).contains("typst feature"));
        }
        assert!(!base.join("talk.pdf").exists() && !base.join("talk-typst").exists());
        std::fs::remove_dir_all(&base).unwrap();
        return;
    }
    let (out, _) = ok(&["pdf", s(&dir)]);
    assert!(out.contains(": 3 pages written to "), "{out}");
    assert!(is_pdf(&base.join("talk.pdf")));
    let steps = base.join("steps.pdf");
    let (out, _) = ok(&["pdf", s(&dir), "--steps", "-o", s(&steps)]);
    let pages = deck_core::transfer::pages(&deck, true).len();
    assert_eq!(pages, 6, "2 + 3 + 1 states");
    assert!(out.contains(&format!(": {pages} pages written to ")), "{out}");
    let notes = base.join("notes.pdf");
    let (out, _) = ok(&["pdf", s(&dir), "--notes", "-o", s(&notes)]);
    assert!(out.contains(": 3 handout pages written to "), "{out}");
    if let Some(text) = pdf_text(&notes) {
        assert!(text.contains("Say hello."), "{text}");
    }
    if let Some(text) = pdf_text(&base.join("talk.pdf")) {
        assert!(text.contains("Welcome") && text.contains("A formula"), "the text of a PDF is text: {text}");
    }
    let (success, _, err) = convert(&["pdf", s(&dir), "--steps", "--notes"]);
    assert!(!success && err.contains("cannot be used with"), "{err}");

    let (out, err) = ok(&["typst", s(&dir)]);
    assert!(out.contains(" files written to ") && err.is_empty(), "{out}{err}");
    let project = base.join("talk-typst");
    let main = std::fs::read_to_string(project.join("main.typ")).unwrap();
    assert!(main.contains("Welcome") && main.contains("x^2 + y^2 = z^2"), "{main}");
    assert!(project.join("assets/red.png").is_file());
    assert!(fails(&["pdf", s(&base.join("nothing.deck"))]).contains("nothing.deck"));
    std::fs::remove_dir_all(&base).unwrap();
}

// --------------------------------------------------------------- notations

/// `notations` and `notations-import` on the examples of the
/// documentation: the notation file to Typst and to LaTeX for both
/// families of packages, which pdfLaTeX compiles; a LaTeX preamble to a
/// notation file that is valid.
#[test]
fn the_example_notations_go_to_typst_and_latex() {
    let base = folder("notations");
    let file = root().join("examples/notations.toml");
    let (out, _) = ok(&["notations", s(&file)]);
    assert!(out.contains(": 8 notations, 3 acronyms and abbreviations, 1 styles, in en, fr"), "{out}");
    // A tag keeps the untagged entries and those of the tag: all of them here.
    let (out, _) = ok(&["notations", s(&file), "--tag", "turbulence"]);
    assert!(out.contains(": 8 notations, 3 acronyms"), "{out}");
    let (out, _) = ok(&["notations", s(&file), "--tag", "other"]);
    assert!(out.contains(": 8 notations, 2 acronyms"), "the tagged acronym is left out: {out}");

    let typ = base.join("notations.typ");
    ok(&["notations", s(&file), "-o", s(&typ), "--language", "fr"]);
    let module = std::fs::read_to_string(&typ).unwrap();
    assert!(
        module.contains("#let velocity = ") && module.contains("Vitesse") && !module.contains("Velocity"),
        "{module}"
    );

    let tex = base.join("notations.tex");
    ok(&["notations", s(&file), "-o", s(&tex), "--definition", "providecommand"]);
    let nomencl = std::fs::read_to_string(&tex).unwrap();
    assert!(nomencl.contains("\\providecommand{\\velocity}") && nomencl.contains("\\DeclareAcronym{cfd}"), "{nomencl}");
    let gls = base.join("gls.tex");
    ok(&["notations", s(&file), "-o", s(&gls), "--glossaries", "--language", "fr"]);
    let glossaries = std::fs::read_to_string(&gls).unwrap();
    assert!(glossaries.contains("\\newacronym[") && glossaries.contains("{MFN}"), "{glossaries}");

    if installed("pdflatex", "the compilation of the notations") {
        let text = "A \\ac{cfd} run, \\ac{les}, \\ac{wrt} $\\velocity$, $\\redelta$, $\\norm{\\velocity}_\\freestream$, \\blthickness.\n\\notationnomenclature\n\\printnomenclature\n\\notationacronyms";
        let document = format!("\\documentclass{{article}}\n\\usepackage{{amsmath,amssymb,siunitx}}\n\\usepackage{{nomencl}}\n\\makenomenclature\n\\usepackage{{acro}}\n\\input{{notations}}\n\\begin{{document}}\n{text}\n\\end{{document}}\n");
        std::fs::write(base.join("main.tex"), document).unwrap();
        // acro knows an acronym's first use at the second run.
        run("pdflatex", &LATEX, &base);
        run("pdflatex", &LATEX, &base);
        if let Some(text) = pdf_text(&base.join("main.pdf")) {
            assert!(text.contains("computational fluid dynamics (CFD)") && text.contains("w.r.t."), "{text}");
        }
        let text = "A \\gls{cfd} run, \\gls{les}, \\gls{wrt} $\\velocity$, $\\redelta$, $\\norm{\\velocity}_\\freestream$.\n\\notationglossaries";
        let document = format!("\\documentclass{{article}}\n\\usepackage{{amsmath,amssymb,siunitx}}\n\\usepackage[abbreviations,symbols]{{glossaries-extra}}\n\\input{{gls}}\n\\begin{{document}}\n{text}\n\\end{{document}}\n");
        // In a folder of its own: the auxiliary files of the other packages are not for these.
        let folder = base.join("glossaries");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::copy(&gls, folder.join("gls.tex")).unwrap();
        std::fs::write(folder.join("main.tex"), document).unwrap();
        run("pdflatex", &LATEX, &folder);
        if let Some(text) = pdf_text(&folder.join("main.pdf")) {
            assert!(
                text.contains("(MFN) run") && text.contains("(SGE)") && text.contains("Lettres grecques"),
                "{text}"
            );
        }
    }

    // A LaTeX preamble to a notation file, then more into the same file.
    let imported = base.join("imported.toml");
    let preamble = root().join("examples/preamble.tex");
    let (out, _) = ok(&["notations-import", s(&preamble), "-o", s(&imported), "--style", "vect"]);
    assert!(
        out.starts_with("10 imported into ")
            && out.contains(": vect, velocity, pressure, blthickness, redelta, norm, grad, dd, cfd, wrt\n"),
        "{out}"
    );
    let (out, _) = ok(&["notations", s(&imported)]);
    assert!(out.contains(": 7 notations, 2 acronyms and abbreviations, 1 styles, in en"), "{out}");
    let set = deck_core::notations::NotationSet::from_toml(&std::fs::read_to_string(&imported).unwrap()).unwrap();
    let velocity = set.notations.iter().find(|n| n.name == "velocity").unwrap();
    assert_eq!((velocity.style.as_str(), velocity.symbol.latex.as_str()), ("vect", "u"));
    std::fs::write(base.join("more.tex"), "\\newcommand{\\height}{h}\n\\newcommand{\\velocity}{v}\n").unwrap();
    let (out, _) = ok(&["notations-import", s(&base.join("more.tex")), "--into", s(&imported)]);
    assert!(out.starts_with("1 imported into ") && out.contains("skipped: "), "the known name is skipped: {out}");
    let (out, _) = ok(&["notations", s(&imported)]);
    assert!(out.contains(": 8 notations, "), "{out}");

    // A file that is not TOML, an entry that refers to nothing, no file.
    std::fs::write(base.join("bad.toml"), "[notations.x\n").unwrap();
    assert!(fails(&["notations", s(&base.join("bad.toml"))]).contains("TOML"));
    std::fs::write(base.join("bad.toml"), "[notations.speed]\nsymbol = '@{nothing}'\n").unwrap();
    let error = fails(&["notations", s(&base.join("bad.toml")), "-o", s(&base.join("bad.typ"))]);
    assert!(error.contains("\"speed\": refers to \"nothing\"") && !base.join("bad.typ").exists(), "{error}");
    assert!(!fails(&["notations", s(&base.join("nothing.toml"))]).is_empty());
    assert!(!fails(&["notations-import", s(&preamble), "--into", s(&base.join("bad.toml"))]).is_empty());
    std::fs::remove_dir_all(&base).unwrap();
}

// ------------------------------------------------------------------ Python

/// A deck written by the Python package, with every kind of element it
/// makes, is a deck for the model here: read, drawn, saved, and read
/// again by the package.
#[test]
fn a_deck_written_by_the_python_package_is_read() {
    if !installed("python3", "a deck of the Python package") {
        return;
    }
    let base = folder("python");
    let dir = base.join("py.deck");
    let script = r##"
import sys, decker
deck = decker.new("From Python")
s = deck.add_slide(layout="Theme", section="Intro")
s.data["notes"] = "hello"
s.elements[0].text = "Title\nin two lines"
s.add_text("Body", 40, 130, 880, 300, bullets=True, size=20).appear(1).color_at(2, "#FF0000")
s.add_math("x^2 + y^2 = z^2", 40, 400, 400, 60, size=24, color="#0000FF")
s.add_shape("ellipse", 600, 400, 100, 60, fill="#FF0000", text="go").move_to(2, x=700)
s.add_shape("arrow", 0, 0, 100, 50, stroke="#000000", stroke_width=2, flip=True).disappear(3)
s.add_outline(500, 100, 400, 200)
deck.save(sys.argv[1])
s.add_image(sys.argv[2], 10, 10)
s.add_video(sys.argv[2], 0, 0, 100, 100, play="button", loop=True)
t = deck.add_slide()
t.add_plot([1, 3, 2], x=0, y=0, w=400, h=300, xlabel="t")
t.add_bars(["a", "b"], [1, 2], x=400, y=0, w=400, h=300)
t.add_table([["Name", "Value"], ["pi", 3.14], ["none"]], 0, 300, 400, 90, columns=[2, 1])
t.add_figure("#rect()", 0, 400, 10, 10)
s.duplicate()
deck.save()
"##;
    let python = root().join("python");
    std::fs::write(base.join("make.py"), script).unwrap();
    let picture = root().join("tests/fixtures/red.png");
    let output = Command::new("python3")
        .args([s(&base.join("make.py")), s(&dir), s(&picture)])
        .env("PYTHONPATH", &python)
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));

    let deck = native::load(&dir).unwrap_or_else(|e| panic!("the model does not read the package's deck: {e}"));
    assert_eq!((deck.title.as_str(), deck.slides.len(), deck.version), ("From Python", 3, deck_core::FORMAT_VERSION));
    let kinds = |slide: &Slide| -> Vec<&str> {
        slide
            .elements
            .iter()
            .map(|e| match e {
                Element::Text(_) => "text",
                Element::Image(_) => "image",
                Element::Media(_) => "media",
                Element::Figure(_) => "figure",
                Element::Table(_) => "table",
                Element::Shape(_) => "shape",
                Element::Math(_) => "math",
                Element::Outline(_) => "outline",
                Element::Group(_) => "group",
            })
            .collect()
    };
    let first = ["text", "text", "text", "math", "shape", "shape", "outline", "image", "media"];
    assert_eq!(kinds(&deck.slides[0]), first);
    assert_eq!(kinds(&deck.slides[1]), first, "the duplicate follows its slide");
    assert_eq!(kinds(&deck.slides[2]), ["figure", "figure", "table", "figure"]);
    assert_eq!(deck.slides[0].title(), "Title");
    assert_eq!((deck.slides[0].section.as_deref(), deck.slides[0].last_step()), (Some("Intro"), 3));
    assert_eq!(deck.slides[0].layout.as_deref(), Some("Theme"));
    assert!(deck.resolved_layout("Theme").is_some(), "the package's theme is a layout");
    let Element::Image(image) = &deck.slides[0].elements[7] else { unreachable!() };
    assert_eq!((image.rect.w, image.rect.h), (4.0, 4.0));
    assert!(dir.join(&image.src).is_file());

    // The commands read it, and draw it.
    let (info, _) = ok(&["info", s(&dir)]);
    assert!(info.starts_with("From Python (960 x 540 pt, 3 slides)\n") && info.contains("[Theme]"), "{info}");
    let (out, _) = ok(&["render", s(&dir)]);
    assert!(out.starts_with("3 slides rendered to "), "{out}");
    let (layouts, _) = ok(&["layouts", s(&dir)]);
    assert!(layouts.starts_with("theme Theme (0 shared elements, used as a layout by 2 slides)"), "{layouts}");

    // Saved here, the package reads it again: the same slides and elements.
    native::save(&deck, &dir).unwrap();
    let output =
        Command::new("python3").args(["-m", "decker", "info", s(&dir)]).env("PYTHONPATH", &python).output().unwrap();
    let info = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(info.starts_with("From Python (960 x 540 pt, 3 slides)\n"), "{info}");
    assert!(info.contains(&format!("  1. {}  [Intro]", first.join(", "))), "{info}");
    assert!(info.contains("  3. figure, figure, table, figure"), "{info}");
    assert_eq!(native::load(&dir).unwrap(), deck);
    std::fs::remove_dir_all(&base).unwrap();
}

/// `paper-latex --compile` typesets the project with the LaTeX installed,
/// where there is one.
#[test]
fn the_latex_export_is_compiled_on_request() {
    if !deck_convert::latex_run::found("pdflatex") {
        eprintln!("pdflatex is not installed: --compile is not checked");
        return;
    }
    let base = folder("compile");
    let report = base.join("report");
    copy_example(&report);
    if !TYPST {
        // Without the engine the drawing is not converted: the figure is left out.
        let text = std::fs::read_to_string(report.join(PAPER_FILE)).unwrap();
        let kept: Vec<&str> = text.lines().filter(|l| !l.contains("tank.fig.json")).collect();
        std::fs::write(report.join(PAPER_FILE), kept.join("\n")).unwrap();
    }
    let latex = base.join("latex");
    let (out, _) = ok(&["paper-latex", s(&report), "-o", s(&latex), "--compile"]);
    assert!(out.contains("main.pdf (pdflatex, "), "{out}");
    assert!(is_pdf(&latex.join("main.pdf")));
    std::fs::remove_dir_all(base).unwrap();
}

/// The example article: from LaTeX into a document, then to the PDF and
/// back to LaTeX; and the example report, exported to LaTeX and read back.
#[test]
fn a_latex_article_is_imported_and_goes_back_to_latex() {
    let base = folder("import");
    let article = root().join("examples/latex-article/article.tex");
    let waves = base.join("waves");
    let (out, err) = ok(&["paper-import", s(&article), "-o", s(&waves)]);
    assert!(out.contains("22 blocks, 2 files copied"), "{out}");
    assert!(
        err.starts_with("warning: 3 commands of the formulas are now notations") && err.lines().count() == 1,
        "{err}"
    );
    let paper = read_paper(&waves);
    assert_eq!(paper.meta.title, "Waves in a stratified fluid: an example");
    assert_eq!(paper.meta.keywords, ["internal waves", "stratification", "mixing"]);
    assert_eq!(paper.meta.authors.len(), 2);
    assert_eq!(paper.labels(), ["sec:intro", "eq:momentum", "eq:dispersion", "fig:tank", "tab:runs"]);
    assert!(waves.join("assets/tank.png").is_file() && waves.join("typst/refs.bib").is_file());
    let notations = std::fs::read_to_string(waves.join("notations.toml")).unwrap();
    assert!(notations.contains("[notations.Fr]") && notations.contains("[notations.pd]"), "{notations}");
    let text = std::fs::read_to_string(waves.join(PAPER_FILE)).unwrap();
    for part in [
        "Internal waves\u{a0}@lighthill1978 @phillips1977 carry energy through the ocean — e.g. from the tides",
        "tank^[The tank of @fig:tank is 2\u{a0}m long.]. Their speed is measured here and compared with @eq:momentum.",
        "$$ pd(bu, t) + (bu dot.op gradient) bu = - 1/rho gradient p + bold(g), $$ {#eq:momentum}",
        "$$ Fr = cases(U \\/(N h) & \"in the tank,\", 0 & \"at rest.\") $$ {-}",
        "![The tank, with a wave on the interface at $Fr = 0.3$.](assets/tank.png){#fig:tank width=70%}",
        "Table: The runs. {#tab:runs}",
        "# Acknowledgements {-}",
    ] {
        assert!(text.contains(part), "{part}\n{text}");
    }
    // A folder that holds a document is not written over; a file that is not LaTeX is refused.
    assert!(fails(&["paper-import", s(&article), "-o", s(&waves)]).contains("already holds a document"));
    std::fs::write(base.join("notes.tex"), "Just words.").unwrap();
    assert!(fails(&["paper-import", s(&base.join("notes.tex"))]).contains("does not look like LaTeX"));

    // The imported document typesets, and its LaTeX export compiles.
    if TYPST {
        let pdf = base.join("waves.pdf");
        let (_, err) = ok(&["paper-pdf", s(&waves), "-o", s(&pdf)]);
        assert!(err.is_empty(), "every block typesets: {err}");
        if let Some(words) = pdf_text(&pdf) {
            for part in ["Waves in a stratified fluid", "Figure 1: The tank", "Table 1: The runs", "Lighthill"] {
                assert!(words.contains(part), "{part}\n{words}");
            }
        }
    }
    let latex = base.join("latex");
    let (_, err) = ok(&["paper-latex", s(&waves), "-o", s(&latex)]);
    assert!(err.is_empty(), "{err}");
    let tex = std::fs::read_to_string(latex.join("main.tex")).unwrap();
    for part in [
        "\\pd{\\bu}{t} + (\\bu \\cdot \\nabla) \\bu",
        "\\begin{cases}",
        "\\includegraphics[width=0.70\\linewidth]{assets/tank.png}",
        "\\bibliography{refs}",
    ] {
        assert!(tex.contains(part), "{part}\n{tex}");
    }
    if installed("pdflatex", "the LaTeX export of an imported document") {
        pdflatex(&latex, true);
    }

    // The other way round: the example report, exported, is read back as it was.
    let report = base.join("report");
    copy_example(&report);
    let original = read_paper(&report);
    let exported = base.join("report-latex");
    ok(&["paper-latex", s(&report), "-o", s(&exported)]);
    let back = base.join("back");
    ok(&["paper-import", s(&exported.join("main.tex")), "-o", s(&back)]);
    let read = read_paper(&back);
    assert_eq!(read.meta.title, original.meta.title);
    assert_eq!(read.meta.authors, original.meta.authors);
    assert_eq!(read.meta.affiliations, original.meta.affiliations);
    assert_eq!(read.meta.abstract_text, original.meta.abstract_text);
    assert_eq!(read.meta.keywords, original.meta.keywords);
    let kinds = |paper: &Paper| -> Vec<String> {
        paper
            .blocks
            .iter()
            // Without Typst a converted figure is a framed name, which comes back as kept LaTeX.
            .filter(|b| {
                TYPST
                    || !matches!(
                        b.kind,
                        deck_core::paper::BlockKind::Figure { .. } | deck_core::paper::BlockKind::Raw { .. }
                    )
            })
            .map(|b| match &b.kind {
                // Formulas come back in the converter's hand, pictures under other names.
                deck_core::paper::BlockKind::Equation { label, numbered, .. } => format!("equation {label} {numbered}"),
                deck_core::paper::BlockKind::Figure { label, caption, .. } => {
                    format!("figure {label} {}", caption.iter().map(|r| r.text.as_str()).collect::<String>())
                }
                _ => b.text(),
            })
            .collect()
    };
    assert_eq!(kinds(&read), kinds(&original));
    if TYPST {
        assert_eq!(read.labels(), original.labels());
    }

    // And through Word: the title block, the sections and their labels come back.
    let docx = base.join("report.docx");
    ok(&["paper-docx", s(&report), "-o", s(&docx)]);
    let back = base.join("from-word");
    let (out, _) = ok(&["paper-import", s(&docx), "-o", s(&back)]);
    assert!(out.contains("written to"), "{out}");
    let read = read_paper(&back);
    assert_eq!(read.meta.title, original.meta.title);
    assert_eq!(read.meta.authors, original.meta.authors);
    assert_eq!(read.meta.affiliations, original.meta.affiliations);
    assert_eq!(read.meta.keywords, original.meta.keywords);
    let headings = |paper: &Paper| -> Vec<String> {
        paper
            .blocks
            .iter()
            .filter(|b| matches!(b.kind, deck_core::paper::BlockKind::Heading { .. }))
            .map(|b| format!("{} {}", b.text(), b.label()))
            .collect()
    };
    assert_eq!(headings(&read), headings(&original));
    std::fs::remove_dir_all(base).unwrap();
}

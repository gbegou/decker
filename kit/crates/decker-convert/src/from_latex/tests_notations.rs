//! The macros of formulas that become notations, and those of the author's own styles.

use super::{import, read, Imported};
use decker_doc::format;

/// The notation file an import made, empty for none.
fn notations(imported: &Imported) -> &str {
    imported.made.iter().find(|(name, _)| name == "notations.toml").map_or("", |(_, text)| text.as_str())
}

/// A document with a preamble and a body.
fn paper(preamble: &str, body: &str) -> String {
    format!("\\documentclass{{article}}\n{preamble}\n\\begin{{document}}\n{body}\n\\end{{document}}\n")
}

/// The text of the document and of its notations.
fn imported(preamble: &str, body: &str) -> (String, String) {
    let imported = read(&paper(preamble, body), "main.tex");
    (format::write(&imported.document).expect("a text"), notations(&imported).to_string())
}

#[test]
fn a_macro_of_a_formula_is_a_notation() {
    let preamble = "\\newcommand{\\vect}[1]{\\mathbf{#1}}\n\\newcommand{\\velocity}{\\vect{u}}\n\
                    \\DeclareMathOperator*{\\argmax}{arg\\,max}\n\\newcommand{\\unused}{q}";
    let (text, file) = imported(preamble, "Take $\\velocity_0 + \\vect{x}$ and $\\argmax_x f$.");
    assert!(text.contains("$velocity_0 + vect(x)$") && text.contains("$argmax_x f$"), "{text}");
    let set = decker_science::NotationSet::from_toml(&file).expect("a notation file");
    let names: Vec<&str> = set.notations.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names, ["argmax", "vect", "velocity"], "{file}");
    // Each stands by itself, in both formats.
    let velocity = &set.notations[2].symbol.0[0].1;
    assert_eq!((velocity.latex.as_str(), velocity.typst.as_str()), ("\\mathbf{u}", "upright(bold(u))"));
    assert_eq!(set.notations[1].arguments, 1);
}

#[test]
fn what_is_no_symbol_is_expanded_as_before() {
    let preamble = "\\newcommand{\\be}{\\begin{equation}}\n\\newcommand{\\ee}{\\end{equation}}\n\
                    \\newcommand{\\sub}{_{0}}\n\\newcommand{\\R}{\\mathbb{R}}\n\\newcommand{\\vec}[1]{\\mathbf{#1}}\n\
                    \\newcommand{\\nn}{\\nonumber}\n\\newcommand{\\open}{\\left(}\n\\newcommand{\\set}{S}\n\
                    \\newcommand{\\page}{p}\n\\newcommand{\\opt}[2][a]{#1 #2}\n\\newcommand{\\twice}{a}";
    let body = "\\be x\\sub \\in \\R \\ee $\\vec{x} \\open y \\right) \\set \\page \\opt{b}$ \\renewcommand{\\twice}{b}$\\twice$";
    let (text, file) = imported(preamble, body);
    assert_eq!(file, "");
    assert!(
        text.contains("x_0 in RR") && text.contains("upright(bold(x)) lr((y)) S p a b") && text.contains("$b$"),
        "{text}"
    );
}

#[test]
fn a_macro_in_a_text_is_words_or_a_formula() {
    let preamble = "\\newcommand{\\Rey}{\\ensuremath{\\mathrm{Re}}\\xspace}\n\\newcommand{\\code}{ab}";
    let (text, file) = imported(preamble, "At \\Rey, $\\Rey > 1$, \\code{} and $\\text{\\code}$.");
    assert!(text.contains("At $Rey$, $Rey > 1$, ab and $\"ab\"$."), "{text}");
    assert!(file.contains("[notations.Rey]") && !file.contains("code"), "{file}");
}

#[test]
fn the_symbols_and_the_acronyms_are_in_one_file() {
    let preamble = "\\newacronym{dns}{DNS}{direct numerical simulation}\n\\newcommand{\\depth}{h_0}";
    let (_, file) = imported(preamble, "\\gls{dns} $\\depth$");
    assert!(file.contains("[acronyms.dns]") && file.contains("[notations.depth]"), "{file}");
}

#[test]
fn the_macros_of_a_style_beside_the_source_are_read_when_nothing_else_knows_them() {
    let folder = tempfile::tempdir().expect("a folder");
    let write = |name: &str, text: &str| std::fs::write(folder.path().join(name), text).expect("written");
    let body = "\\begin{lem}\\model{} has $\\depth = \\norm{x}$.\\end{lem}\n\\section{One}\n\\broken{x}";
    write("main.tex", &paper("\\usepackage{mine}", body));
    write(
        "mine.sty",
        "\\RequirePackage{more}\n\\RequirePackage{mine}\n\\newtheorem{lem}{Lemma}\n\\newcommand{\\model}{the \\emph{SWM} model}\n\
         \\renewcommand{\\section}{\\@startsection{section}}\n\\newcommand{\\broken}[1]{\\@ifnextchar[{#1}{#1}}\n",
    );
    write("more.sty", "\\newcommand{\\depth}{h_0}\n\\newcommand{\\norm}[1]{\\lVert#1\\rVert}\n");
    let to = tempfile::tempdir().expect("a folder");
    let imported = import(&folder.path().join("main.tex"), &to.path().join("out")).expect("imported");
    let text = format::write(&imported.document).expect("a text");
    assert!(text.contains("the *SWM* model has $depth = norm(x)$") && text.contains("# One"), "{text}");
    assert!(text.contains(".lemma"), "{text}");
    assert!(notations(&imported).contains("[notations.norm]"), "{}", notations(&imported));
    // What needs LaTeX's own workings is said, not guessed.
    let said: Vec<&str> = imported.diagnostics.iter().map(|one| one.message.as_str()).collect();
    assert!(said.iter().any(|message| message.contains("\\broken")), "{said:?}");
}

#[test]
fn figures_float_unless_the_source_keeps_them_in_place() {
    let floats = |places: &str| {
        let body = format!("\\begin{{figure}}{places}\\includegraphics{{a}}\\caption{{A.}}\\end{{figure}}");
        let folder = tempfile::tempdir().expect("a folder");
        std::fs::write(folder.path().join("main.tex"), paper("", &body)).expect("written");
        let to = tempfile::tempdir().expect("a folder");
        let imported = import(&folder.path().join("main.tex"), &to.path().join("out")).expect("imported");
        imported.document.layout.figures.top
    };
    assert!(floats("") && floats("[tbp]"));
    assert!(!floats("[H]") && !floats("[htbp]"));
}

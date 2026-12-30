//! Tests of the LaTeX export for journals: the title block each journal's record asks
//! for, and that LaTeX typesets the document with each journal's class installed here.
//!
//! A class that is not installed is skipped, with a line saying so: the machines of
//! continuous integration have them all.

use std::process::Command;

use super::export;
use super::tests::{read, run, PAPER, PICTURE, REFERENCES};
use decker_doc::Printed;

/// `PAPER` with an abstract, written for a class with its options.
fn paper_for(class: &str, options: &[&str]) -> String {
    let options: Vec<String> = options.iter().map(|option| format!("\"{option}\"")).collect();
    let class = format!("\n[layout.output.latex_class]\nname = \"{class}\"\noptions = [{}]\n+++\n", options.join(", "));
    // The abstract goes first, before the tables of the header; the class last, before
    // the `+++` that ends the header (the first `+++` has no line before it).
    let paper = PAPER.replacen("+++\n", "+++\nabstract = \"We measure waves.\"\n", 1);
    paper.replacen("\n+++\n", &class, 1)
}

/// The LaTeX of `PAPER` written for a class with its options.
fn tex_for(class: &str, options: &[&str]) -> String {
    super::write(&Printed::of(&read(&paper_for(class, options)))).tex
}

#[test]
fn revtex_follows_each_author_with_their_address_and_institutions() {
    let tex = tex_for("revtex4-2", &["aps", "reprint"]);
    let block = "\\author{Ana Le Gall}\n\\email{ana@example.org}\n\\affiliation{University of Brest}\n\
                 \\affiliation{Ifremer}\n\\author{Ben O'Neil}\n\\affiliation{Ifremer}\n";
    assert!(tex.contains(block), "{tex}");
    // The abstract and the keywords come before `\maketitle`.
    let end = "\\begin{abstract}\nWe measure waves.\n\\end{abstract}\n\\keywords{waves, tanks}\n\\maketitle\n";
    assert!(tex.contains(end), "{tex}");
    // The class loads natbib and chooses the style of the entries itself.
    assert!(!tex.contains("{natbib}") && !tex.contains("\\bibliographystyle"), "{tex}");
}

#[test]
fn elsevier_numbers_the_institutions_in_its_front_matter() {
    let tex = tex_for("elsarticle", &["preprint"]);
    let block = "\\begin{frontmatter}\n\\title{Waves in a \\emph{shallow} tank}\n\\author[1,2]{Ana Le Gall}\n\
                 \\ead{ana@example.org}\n\\author[2]{Ben O'Neil}\n\\affiliation[1]{organization={University of Brest}}\n\
                 \\affiliation[2]{organization={Ifremer}}\n";
    assert!(tex.contains(block), "{tex}");
    assert!(tex.contains("\\begin{keyword}\nwaves \\sep tanks\n\\end{keyword}\n\\end{frontmatter}\n\n"), "{tex}");
    assert!(!tex.contains("\\maketitle"), "{tex}");
    assert!(tex.contains("\\bibliographystyle{elsarticle-num}"), "{tex}");
}

#[test]
fn springer_puts_the_institutions_in_one_command_and_the_keywords_in_the_abstract() {
    let tex = tex_for("llncs", &[]);
    assert!(
        tex.contains("\\author{Ana Le Gall\\inst{1,2}\\thanks{\\email{ana@example.org}} \\and Ben O'Neil\\inst{2}}")
    );
    assert!(tex.contains("\\institute{University of Brest \\and Ifremer}"), "{tex}");
    let summary = "\\maketitle\n\n\\begin{abstract}\nWe measure waves.\n\\keywords{waves \\and tanks}\n\\end{abstract}";
    assert!(tex.contains(summary), "{tex}");
}

#[test]
fn ieee_writes_a_block_for_each_author() {
    let tex = tex_for("IEEEtran", &["journal"]);
    let block = "\\author{\\IEEEauthorblockN{Ana Le Gall}\n\\IEEEauthorblockA{ana@example.org}\n\
                 \\IEEEauthorblockA{University of Brest}\n\\IEEEauthorblockA{Ifremer}\n\\and\n\
                 \\IEEEauthorblockN{Ben O'Neil}\n\\IEEEauthorblockA{Ifremer}}";
    assert!(tex.contains(block), "{tex}");
    assert!(tex.contains("\\begin{IEEEkeywords}\nwaves, tanks\n\\end{IEEEkeywords}"), "{tex}");
}

#[test]
fn astronomy_and_astrophysics_declares_a_theorem_with_its_fonts() {
    let tex = super::write(&Printed::of(&read(&format!("{}{THEOREMS}", paper_for("aa", &[]))))).tex;
    assert!(tex.contains("\\newtheorem{claim}{Claim}{\\bfseries}{\\itshape}\n"), "{tex}");
}

#[test]
fn jhep_is_found_by_its_package() {
    let text =
        paper_for("article", &[]).replace("options = []", "options = []\npreamble = \"\\\\usepackage{jheppub}\"");
    let tex = super::write(&Printed::of(&read(&text))).tex;
    assert!(tex.contains("\\author[1,2]{Ana Le Gall}\n\\emailAdd{ana@example.org}"), "{tex}");
    assert!(tex.contains("\\abstract{We measure waves.}\n\\keywords{waves, tanks}\n\\maketitle"), "{tex}");
    assert!(!tex.contains("\\usepackage{hyperref}"), "{tex}");
}

#[test]
fn the_aas_follows_each_author_and_epl_lists_the_institutions_after_their_marks() {
    let tex = tex_for("aastex631", &["twocolumn"]);
    let block = "\\author{Ana Le Gall}\n\\email{ana@example.org}\n\\affiliation{University of Brest}\n";
    assert!(tex.contains(block) && tex.contains("\\bibliographystyle{aasjournal}"), "{tex}");
    assert!(tex.contains("\\keywords{waves, tanks}") && !tex.contains("\\maketitle"), "{tex}");
    // `subcaption` clashes with the class: the panels are lettered by hand.
    assert!(!tex.contains("subcaption") && tex.contains("\\edef\\@currentlabel{\\thefigure a}"), "{tex}");

    let tex = tex_for("epl2", &["doublecol"]);
    let authors =
        "\\author{Ana Le Gall\\inst{1,2}\\thanks{E-mail: \\email{ana@example.org}} \\and Ben O'Neil\\inst{2}}";
    assert!(tex.contains(authors), "{tex}");
    assert!(tex.contains("\\institute{\\inst{1} University of Brest \\\\\n\\inst{2} Ifremer}"), "{tex}");
    assert!(tex.contains("\\shortauthor{Ana Le Gall and Ben O'Neil}"), "{tex}");
    assert!(tex.contains("\\abstract{We measure waves. \\textbf{Keywords:} waves, tanks}"), "{tex}");
}

#[test]
fn a_footnote_of_the_title_is_written_as_the_class_takes_it() {
    let written = |class: &str| {
        let head = format!(
            "+++\ntitle = \"Waves^[A grant.] at sea\"\n[layout.output.latex_class]\nname = \"{class}\"\n+++\n\nText.\n"
        );
        super::write(&Printed::of(&read(&head)))
    };
    for (class, title) in [
        ("article", "\\title{Waves\\footnote{A grant.} at sea}\n"),
        ("llncs", "\\title{Waves\\thanks{A grant.} at sea}\n"),
        ("acmart", "\\title{Waves at sea}\n\\titlenote{A grant.}\n"),
        ("elsarticle", "\\title{Waves\\tnoteref{t1} at sea}\n\\tnotetext[t1]{A grant.}\n"),
        ("amsart", "\\title{Waves at sea}\n\\thanks{A grant.}\n"),
        ("mnras", "{Waves at sea}\n"),
    ] {
        let written = written(class);
        assert!(written.tex.contains(title), "{class}: {}", written.tex);
        assert_eq!(written.diagnostics.iter().any(|one| one.message.contains("no footnote")), class == "mnras");
    }
}

#[test]
fn a_class_that_numbers_no_heading_gets_neither_stars_nor_an_appendix_nor_their_numbers() {
    let headings = "# Tank\n\n### Depth\n\n# Data {#sec:data .appendix}\n\n## Runs {.unnumbered}\n\nSee @sec:data.\n";
    let paper = read(&format!("+++\n[layout.output.latex_class]\nname = \"epl2\"\n+++\n\n{headings}"));
    let tex = super::write(&Printed::of(&paper)).tex;
    let body = tex.split("\\begin{document}").nth(1).unwrap_or_default();
    assert!(body.contains("\\section{Tank}") && body.contains("\\subsection{Depth}"), "{tex}");
    assert!(body.contains("\\section{Data}\\label{sec:data}") && body.contains("\\subsection{Runs}"), "{tex}");
    assert!(!body.contains("\\appendix") && !body.contains("section*"), "{tex}");
    assert!(body.contains("See \\hyperref[sec:data]{Data}."), "{tex}");
    // decker reads its own export again, whose preamble changes `\section`.
    let again = crate::from_latex::read(&tex, "main.tex").document;
    let headings = again.blocks().iter().filter(|block| matches!(&block.kind, decker_doc::BlockKind::Heading(_)));
    assert_eq!(headings.count(), 4);
    let last = again.blocks().last().and_then(|block| match &block.kind {
        decker_doc::BlockKind::Paragraph(paragraph) => Some(paragraph.text.to_plain()),
        _ => None,
    });
    assert_eq!(last.as_deref(), Some("See Data."));
}

/// Whether LaTeX has a file (a class, a style), as `kpsewhich` finds it.
fn installed(file: &str) -> bool {
    Command::new("kpsewhich").arg(file).output().is_ok_and(|output| output.status.success())
}

/// What a paper may hold besides `PAPER`: citations with the names in the sentence, an index, a list of
/// notations and one of acronyms. Each needs a package that some class clashes with.
const MORE: &str = "\nAs @stokes1847 and @airy1845 [p. 3] say, in [-@airy1845]. The @cfd of $velocity$. \
                    Tides[]{.index entry=\"tide\"} and waves[]{.index entry=\"wave\"}.\n\n\
                    ::: {.symbols}\n:::\n\n::: {.acronyms}\n:::\n\n::: {.index}\n:::\n";

/// The kinds of theorem few classes declare. The class of Astronomy & Astrophysics has a way of its own to.
const THEOREMS: &str = "\n::: {.claim}\nA.\n:::\n\n::: {.case}\nB.\n:::\n\n::: {.property}\nC.\n:::\n\n\
                        ::: {.conjecture}\nD.\n:::\n";

/// The notations `MORE` uses.
const NOTATIONS: &str = "[notations.velocity]\nsymbol = 'bold(u)'\ndescription = 'Velocity'\n\n\
                         [acronyms.cfd]\nshort = 'CFD'\nlong = 'computational fluid dynamics'\n";

/// Exports `PAPER` and `MORE` for a class and typesets it, if the class is installed. Gives the
/// log of LaTeX when it fails.
fn typesets(class: &str, options: &[&str]) {
    if !installed(&format!("{class}.cls")) {
        eprintln!("skipped: the class {class} is not installed here");
        return;
    }
    let place = tempfile::tempdir().expect("a folder");
    let (from, to) = (place.path().join("paper"), place.path().join("exported"));
    std::fs::create_dir_all(from.join("figures")).expect("made");
    std::fs::write(from.join("figures/tank.png"), PICTURE).expect("written");
    std::fs::write(from.join("references.bib"), REFERENCES).expect("written");
    let notations = decker_science::notations::NotationSet::from_toml(NOTATIONS).expect("a valid set");
    let paper = read(&format!("{}{MORE}{THEOREMS}", paper_for(class, options)));
    let (written, _) = export(&Printed::beside(&paper, &notations), &from, &to).expect("exported");
    let codes: Vec<&str> = written.diagnostics.iter().map(|one| one.code).collect();
    assert_eq!(codes, ["latex.references"], "{:?}", written.diagnostics);
    let passed = run("pdflatex", "main.tex", &to);
    let log = std::fs::read_to_string(to.join("main.log")).unwrap_or_default();
    assert!(passed, "{class}:\n{}\n{log}", written.tex);
    // The journal of `epl2` gives its style apart from the class.
    let style = decker_layout::journal(class, &[]).bibliography.latex.clone();
    if class == "epl2" && !installed(&format!("{style}.bst")) {
        eprintln!("skipped: the BibTeX style {style} is not installed here");
        return;
    }
    // The entries are listed with the journal's style: BibTeX must find it.
    let bibtex = Command::new("bibtex").arg("main").current_dir(&to).output().expect("bibtex runs");
    assert!(bibtex.status.success(), "{class}: {}", String::from_utf8_lossy(&bibtex.stdout));
    for arguments in [["main.nlo", "-s", "nomencl.ist", "-o", "main.nls"].as_slice(), &["main"]] {
        let sorted = Command::new("makeindex").args(arguments).current_dir(&to).output().expect("makeindex runs");
        assert!(sorted.status.success(), "{class}: {}", String::from_utf8_lossy(&sorted.stderr));
    }
    assert!(run("pdflatex", "main.tex", &to), "{class}: the second run fails");
    assert!(run("pdflatex", "main.tex", &to), "{class}: the third run fails");
    // Where the style does not tell the names of the authors, natbib would print "(author?)".
    let log = std::fs::read_to_string(to.join("main.log")).unwrap_or_default();
    assert!(!log.contains("Author undefined"), "{class}:\n{}", written.tex);
}

#[test]
fn latex_typesets_the_journals_of_physics() {
    typesets("revtex4-2", &["aps", "reprint"]);
    typesets("revtex4-1", &["aps", "prl", "reprint"]);
    typesets("revtex4-2", &["aip", "reprint"]);
    typesets("epl2", &["doublecol"]);
}

#[test]
fn latex_typesets_the_journals_of_elsevier_and_springer() {
    typesets("elsarticle", &["preprint", "12pt"]);
    typesets("llncs", &[]);
    typesets("svjour3", &[]);
}

#[test]
fn latex_typesets_the_journals_of_astronomy() {
    typesets("mnras", &["usenatbib"]);
    typesets("aa", &[]);
    typesets("aastex631", &["twocolumn"]);
}

#[test]
fn latex_typesets_the_journals_of_engineering_and_computing() {
    typesets("IEEEtran", &["journal"]);
    typesets("acmart", &["sigconf"]);
}

#[test]
fn latex_typesets_the_journals_of_mathematics_and_mechanics() {
    typesets("amsart", &[]);
    typesets("jfm", &[]);
}

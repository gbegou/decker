//! Tests of the LaTeX export: what is written, and that LaTeX itself accepts it.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

use decker_doc::{Document, Printed};

use super::{export, write, Written};

/// A document that has a bit of everything.
pub(super) const PAPER: &str = r#"+++
title = "Waves in a *shallow* tank"
language = "en"
affiliations = ["University of Brest", "Ifremer"]
keywords = ["waves", "tanks"]
bibliography = ["references.bib"]

[[authors]]
name = "Ana Le Gall"
affiliations = [1, 2]
email = "ana@example.org"

[[authors]]
name = "Ben O'Neil"
affiliations = [2]
+++

# Introduction {#sec:intro}

Deep **water** and 50% of *sand* & salt [@stokes1847, p. 3], as @airy1845 said.^[A note with a_b.]
See @fig:tank and @tab:runs.

## Method {.unnumbered}

1. Weigh the sample.
    - on the small scale
    - twice

2. Heat it.

- Wait.

![The tank.](figures/tank.png){#fig:tank width=60%}

::: {#fig:views .subfigures}
![From the side](figures/tank.png){#fig:side}
![From above](figures/tank.png)

Two views.
:::

| Run | Depth |
|-----|------:|
| 1   | 0.4   |
| 2   | 0.6   |

: The runs. {#tab:runs}

```python
print("tide")
```

: How the tide is printed. {#lst:tide}

::: {#thm:stokes .theorem name="Stokes"}
Waves are steep.

They break.
:::

::: {.proof}
Look at them.
:::

> The sea is wide.

```{=latex}
\vspace{1cm}
```

# Appendix one {.appendix}

The end, where $E = m c^2$.

$$ integral_0^oo e^(-x) dif x = 1 $$ {#eq:one}
"#;

/// The entries `PAPER` cites.
pub(super) const REFERENCES: &str =
    "@article{stokes1847, author={Stokes, G. G.}, title={On the theory of oscillatory waves}, \
     journal={Trans. Camb. Phil. Soc.}, year={1847}}\n\
     @book{airy1845, author={Airy, G. B.}, title={Tides and waves}, publisher={Fellowes}, year={1845}}\n";

/// A picture of one white point, as a PNG file.
pub(super) const PICTURE: [u8; 67] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00,
    0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x00, 0x00, 0x00, 0x00, 0x3a, 0x7e, 0x9b, 0x55, 0x00, 0x00, 0x00, 0x0a, 0x49,
    0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xfa, 0x0f, 0x00, 0x01, 0x05, 0x01, 0x02, 0xcf, 0xa0, 0x2e, 0xcd, 0x00, 0x00,
    0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

/// Reads a document from its file format.
pub(super) fn read(text: &str) -> Document {
    decker_doc::format::read(text, &BTreeSet::new()).expect("a document")
}

/// Writes a document given as its file format.
fn written(text: &str) -> Written {
    write(&Printed::of(&read(text)))
}

#[test]
fn an_empty_document_is_a_whole_file() {
    let written = write(&Printed::of(&Document::new()));
    assert!(written.tex.starts_with("\\documentclass[11pt]{article}\n"), "{}", written.tex);
    assert!(written.tex.ends_with("\\begin{document}\n\n\\end{document}\n"), "{}", written.tex);
    assert!(written.diagnostics.is_empty());
}

#[test]
fn words_keep_their_styles_and_print_as_they_are() {
    let tex = written("Deep **water**, 50% of *sand* & a_b, x^2^ and `f(x)`.\n").tex;
    assert!(tex.contains(r"Deep \textbf{water}, 50\% of \emph{sand} \& a\_b"), "{tex}");
    assert!(tex.contains(r"x\textsuperscript{2} and \texttt{f(x)}."), "{tex}");
}

#[test]
fn citations_and_references_are_left_to_latex() {
    let tex = written(PAPER).tex;
    assert!(tex.contains(r"\citep[p. 3]{stokes1847}"), "{tex}");
    assert!(tex.contains(r"as \citet{airy1845} said.\footnote{A note with a\_b.}"), "{tex}");
    assert!(
        tex.contains(
            r"See \hyperref[fig:tank]{Figure~\ref*{fig:tank}} and \hyperref[tab:runs]{Table~\ref*{tab:runs}}."
        ),
        "{tex}"
    );
    assert!(tex.contains("\\usepackage[numbers,sort&compress]{natbib}\n\\bibliographystyle{unsrtnat}\n"), "{tex}");
    // The document cites and does not say where the entries are listed: at the end.
    assert!(tex.contains("\\bibliography{references}\n\n\\end{document}"), "{tex}");
}

#[test]
fn a_remark_has_no_number_as_on_the_pages() {
    let tex = written("::: {.remark}\nA.\n:::\n\n::: {.lemma}\nB.\n:::\n").tex;
    assert!(tex.contains("\\newtheorem*{remark}{Remark}\n") && tex.contains("\\newtheorem{lemma}{Lemma}\n"), "{tex}");
}

#[test]
fn headings_lists_and_theorems_are_environments() {
    let tex = written(PAPER).tex;
    assert!(tex.contains(r"\section{Introduction}\label{sec:intro}"), "{tex}");
    assert!(tex.contains(r"\subsection*{Method}"), "{tex}");
    assert!(tex.contains("\\appendix\n\n\\section{Appendix one}"), "{tex}");
    let list = "\\begin{enumerate}\n\\item Weigh the sample.\n  \\begin{itemize}\n  \\item on the small scale\n  \
                \\item twice\n  \\end{itemize}\n\\item Heat it.\n\\end{enumerate}\n\\begin{itemize}\n\\item Wait.";
    assert!(tex.contains(list), "{tex}");
    assert!(tex.contains("\\newtheorem{theorem}{Theorem}\n"), "{tex}");
    let theorem = "\\begin{theorem}[Stokes]\\label{thm:stokes}\nWaves are steep.\n\nThey break.\n\\end{theorem}";
    assert!(tex.contains(theorem), "{tex}");
    assert!(tex.contains("\\begin{proof}\nLook at them.\n\\end{proof}"), "{tex}");
    assert!(!tex.contains("\\newtheorem{proof}"), "{tex}");
    assert!(tex.contains("\\begin{quote}\nThe sea is wide.\n\\end{quote}"), "{tex}");
    assert!(tex.contains("\n\\vspace{1cm}\n"), "{tex}");
}

#[test]
fn figures_tables_and_code_have_their_captions_and_labels() {
    let tex = written(PAPER).tex;
    assert!(tex.contains(
        "\\includegraphics[width=0.6\\linewidth]{figures/tank.png}\n  \\caption{The tank.}\\label{fig:tank}"
    ));
    assert!(tex.contains("\\begin{subfigure}{0.49\\linewidth}"), "{tex}");
    assert!(tex.contains("\\caption{From the side}\\label{fig:side}"), "{tex}");
    assert!(tex.contains("\\caption{Two views.}\\label{fig:views}"), "{tex}");
    let table =
        "\\begin{tabular}{lr}\n    \\toprule\n    Run & Depth \\\\\n    \\midrule\n    1 & 0.4 \\\\\n    2 & 0.6 \
                 \\\\\n    \\bottomrule\n  \\end{tabular}";
    assert!(tex.contains(table), "{tex}");
    assert!(tex.contains("\\caption{The runs.}\\label{tab:runs}"), "{tex}");
    let code = "\\begin{lstlisting}[language=Python, caption={How the tide is printed.}, label={lst:tide}]\n\
                print(\"tide\")\n\\end{lstlisting}";
    assert!(tex.contains(code), "{tex}");
}

#[test]
fn merged_cells_span_columns_and_rows() {
    let text = "| A | B | C |\n|---|---|---|\n| 1 | 2 | 3 |\n| 4 | 5 | 6 |\n\n: Merged. {spans=\"0,0,1,2 1,2,2,1\"}\n";
    let tex = written(text).tex;
    assert!(tex.contains("\\multicolumn{2}{l}{A} & C \\\\"), "{tex}");
    assert!(tex.contains("1 & 2 & \\multirow{2}{*}{3} \\\\"), "{tex}");
    assert!(tex.contains("4 & 5 &  \\\\"), "{tex}");
    assert!(tex.contains("\\usepackage{multirow}"), "{tex}");
}

#[test]
fn the_title_names_the_authors_and_their_institutions() {
    let tex = written(PAPER).tex;
    assert!(tex.contains(r"\title{Waves in a \emph{shallow} tank}"), "{tex}");
    assert!(tex.contains(r"\author{Ana Le Gall\textsuperscript{1,2}\thanks{\texttt{ana@example.org}} \and Ben O'Neil"));
    assert!(tex.contains(r"\small \textsuperscript{1}University of Brest"), "{tex}");
    assert!(tex.contains("\\noindent\\textbf{Keywords} waves, tanks"), "{tex}");
}

#[test]
fn what_a_tracked_change_removed_is_not_written() {
    let text = "Deep [shallow]{.deletion author=\"Ana\"}[wide]{.insertion author=\"Ana\"} water.\n";
    let tex = written(text).tex;
    assert!(tex.contains("Deep wide water."), "{tex}");
}

#[test]
fn a_journal_class_decides_of_the_page() {
    let text = "+++\n[layout.output.latex_class]\nname = \"jfm\"\noptions = [\"referee\"]\npreamble = \"\\\\shorttitle{Waves}\"\n+++\n\nText.\n";
    let tex = written(text).tex;
    assert!(tex.starts_with("\\documentclass[referee]{jfm}\n"), "{tex}");
    assert!(!tex.contains("geometry"), "{tex}");
    assert!(tex.contains("\\shorttitle{Waves}\n\n\\begin{document}"), "{tex}");
}

#[test]
fn formulas_are_latex_math() {
    let tex = written("With $alpha <= 1/2$.\n\n$$ a &= b \\\\ c &= d $$ {#eq:two}\n\n$$ x $$ {.unnumbered}\n").tex;
    assert!(tex.contains(r"With $\alpha \leq \frac{1}{2}$."), "{tex}");
    assert!(tex.contains("\\begin{equation}\\label{eq:two}\n\\begin{aligned}\n"), "{tex}");
    assert!(tex.contains("\\begin{equation*}\nx\n\\end{equation*}"), "{tex}");
}

#[test]
fn equations_in_a_row_are_an_align() {
    let row = "$$ a = b $$ {#eq:a .lettered}\n\n$$ sqrt(x) + y <= 0 $$ {#eq:b .aligned}\n\n$$ &= z $$ {.unnumbered .aligned}\n";
    let written = written(row);
    let expected = "\\begin{subequations}\n\\begin{align}\na & = b \\label{eq:a} \\\\\n\\sqrt{x} + y & \\leq 0 \\label{eq:b} \\\\\n\
                    &= z \\nonumber\n\\end{align}\n\\end{subequations}\n";
    assert!(written.tex.contains(expected), "{}", written.tex);
}

#[test]
fn a_formula_latex_cannot_be_told_is_reported_and_its_source_kept() {
    let written = written("Here $nothing_known(x)$ stays.\n");
    assert!(written.tex.contains(r"\texttt{nothing\_known(x)}"), "{}", written.tex);
    assert_eq!(written.diagnostics.len(), 1);
    assert_eq!(written.diagnostics[0].code, "latex.formula");
}

#[test]
fn notations_are_the_commands_of_their_file() {
    let notations = "[notations.velocity]\nsymbol = 'bold(u)'\ndescription = 'Velocity'\n";
    let set = decker_science::notations::NotationSet::from_toml(notations).expect("notations");
    let document = read("The flow $velocity$.\n");
    let tex = write(&Printed::beside(&document, &set)).tex;
    assert!(tex.contains(r"The flow $\velocity$."), "{tex}");
    assert!(tex.contains("\\makenomenclature\n\\input{notations}\n"), "{tex}");
}

/// Runs a program of LaTeX in a folder, and says whether it ended well.
pub(super) fn run(program: &str, argument: &str, folder: &Path) -> bool {
    let output = Command::new(program).args(["-interaction=nonstopmode", argument]).current_dir(folder).output();
    output.is_ok_and(|output| output.status.success())
}

#[test]
fn latex_typesets_the_exported_folder() {
    let place = tempfile::tempdir().expect("a folder");
    let (from, to) = (place.path().join("paper"), place.path().join("exported"));
    std::fs::create_dir_all(from.join("figures")).expect("made");
    std::fs::write(from.join("figures/tank.png"), PICTURE).expect("written");
    std::fs::write(from.join("references.bib"), REFERENCES).expect("written");

    let (written, files) = export(&Printed::of(&read(PAPER)), &from, &to).expect("exported");
    assert_eq!(files, ["main.tex", "references.bib", "figures/tank.png"]);
    let codes: Vec<&str> = written.diagnostics.iter().map(|one| one.code).collect();
    assert_eq!(codes, ["latex.references"], "{:?}", written.diagnostics);

    // The machines that have no LaTeX check the rest only.
    if Command::new("pdflatex").arg("--version").output().is_err() {
        return;
    }
    let passed = run("pdflatex", "main.tex", &to);
    let log = std::fs::read_to_string(to.join("main.log")).unwrap_or_default();
    assert!(passed, "{log}");
    if Command::new("bibtex").arg("main").current_dir(&to).output().is_ok_and(|output| output.status.success()) {
        assert!(run("pdflatex", "main.tex", &to) && run("pdflatex", "main.tex", &to));
        let log = std::fs::read_to_string(to.join("main.log")).unwrap_or_default();
        assert!(!log.contains("undefined"), "{log}");
    }
    assert!(to.join("main.pdf").exists());
}

#[test]
fn what_the_export_writes_the_importer_reads_back() {
    // The title block of `article` has no command for an institution, an address or keywords:
    // both sides must agree on how they are written. The paper of the manual has them all.
    let source = include_str!("../../../../apps/manual/samples/pendulum/document.md");
    let notations = include_str!("../../../../apps/manual/samples/pendulum/notations.toml");
    let before = decker_doc::format::read(source, &std::collections::BTreeSet::new()).expect("a document");
    let set = decker_science::notations::NotationSet::from_toml(notations).expect("notations");
    let written = write(&Printed::beside(&before, &set));
    // What the file of the notations defines.
    let defined = "\\newcommand{\\period}{T}\\newcommand{\\length}{\\ell}\\newcommand{\\amplitude}{\\theta_0}\
                   \\DeclareAcronym{agm}{short = {AGM}, long = {arithmetic-geometric mean}}";
    let after = crate::from_latex::read(&written.tex.replace("\\input{notations}", defined), "main.tex");
    assert!(after.diagnostics.iter().all(|one| one.code == "latex.unknown-entry"), "{:?}", after.diagnostics);
    let meta = &after.document.meta;
    assert_eq!(meta.affiliations, before.meta.affiliations);
    assert_eq!(meta.keywords, before.meta.keywords);
    let people = |meta: &decker_doc::Metadata| -> Vec<(String, String, Vec<usize>)> {
        meta.authors.iter().map(|one| (one.name.clone(), one.email.clone(), one.affiliations.clone())).collect()
    };
    assert_eq!(people(meta), people(&before.meta));
    // The page too, to a tenth of a point.
    let sheet = |document: &decker_doc::Document| decker_layout::resolve(&document.layout, "en").page.width;
    assert!((sheet(&after.document) - sheet(&before)).abs() < 0.1);
}

/// A table of so many rows, in a document with this in its header.
fn long(header: &str, rows: usize) -> String {
    let rows: String = (0..rows).map(|row| format!("| {row} | deep |\n")).collect();
    format!("+++\n{header}+++\n\n| Run | Depth |\n| --- | --- |\n{rows}\n: The runs. {{#tab:runs}}\n\nSee @tab:runs.\n")
}

#[test]
fn a_table_longer_than_a_page_goes_on_the_next_one() {
    for header in
        ["", "[layout.captions.kinds.table]\nposition = \"below\"\n", "[layout]\nbase = \"Thesis\"\nbase_version = 1\n"]
    {
        let place = tempfile::tempdir().expect("a folder");
        let document = read(&long(header, 90));
        let (written, _) = export(&Printed::of(&document), place.path(), &place.path().join("out")).expect("exported");
        let tex = &written.tex;
        assert!(tex.contains("\\begin{longtable}{ll}") && !tex.contains("\\begin{table}"), "{tex}");
        assert_eq!(tex.matches("\\caption{The runs.}\\label{tab:runs} \\\\").count(), 1, "{tex}");
        // What was exported is read as it was.
        let back = crate::from_latex::read(tex, "main.tex");
        let table = |document: &decker_doc::Document| document.blocks()[0].clone();
        assert_eq!(table(&back.document).attrs.label, table(&document).attrs.label);
        assert_eq!(table(&back.document).kind, table(&document).kind);
        if Command::new("pdflatex").arg("--version").output().is_err() {
            continue;
        }
        let out = place.path().join("out");
        assert!((0..3).all(|_| run("pdflatex", "main.tex", &out)), "{tex}");
        let log = std::fs::read_to_string(out.join("main.log")).unwrap_or_default();
        assert!(!log.contains("Overfull \\vbox") && !log.contains("undefined"), "{log}");
    }
    // A short one floats, as before.
    assert!(written(&long("", 4)).tex.contains("\\begin{table}[htbp]"));
    // At the top of a page only, when the layout moves them there.
    let top = written(&long("[layout.figures]\ntop = true\n", 4)).tex;
    assert!(top.contains("\\begin{table}[tbp]"), "{top}");
}

#[test]
fn a_long_table_in_two_columns_is_told_for_latex_cuts_none_there() {
    let found = written(&long("[layout.page]\ncolumns = 2\n", 90));
    assert!(found.tex.contains("\\begin{tabular}") && !found.tex.contains("longtable"));
    assert_eq!(found.diagnostics.iter().map(|one| one.code).collect::<Vec<_>>(), ["latex.long-table"]);
}

#[test]
fn a_thesis_keeps_its_roman_pages_and_its_chapters_on_the_right() {
    let text = "+++\ntitle = \"T\"\n[layout.page]\ntwo_sided = true\n[layout.headings]\nchapters = true\n\
                [layout.numbering]\nroman_front_matter = true\n+++\n\n# Preface {.unnumbered}\n\nBefore.\n\n# First\n\n\
                Text.\n\n# Second\n\nMore.\n";
    let tex = written(text).tex;
    assert!(tex.contains("twoside,openright"), "{tex}");
    assert!(tex.contains("\\begin{document}\n\n\\pagenumbering{roman}\n"), "{tex}");
    assert!(tex.contains("\\cleardoublepage\n\\pagenumbering{arabic}\n\n\\chapter{First}"), "{tex}");
    assert_eq!(tex.matches("pagenumbering{arabic}").count(), 1, "{tex}");
}

#[test]
fn what_is_still_being_discussed_is_said_to_be_left_out() {
    let text = "+++\n[[comments]]\nid = 3\ntext = \"Sure?\"\n+++\n\nDeep [shallow]{.deletion author=\"Ana\"} \
                [water]{.comment id=\"3\"}.\n";
    let written = written(text);
    assert!(!written.tex.contains("Sure?"), "{}", written.tex);
    let said: Vec<&str> = written.diagnostics.iter().map(|one| one.code).collect();
    assert_eq!(said, ["latex.review"]);
}

#[test]
fn a_text_does_not_start_with_the_end_of_a_line() {
    let tex = written("\\\nOne\\\nand two.\n").tex;
    assert!(tex.contains("\nOne\\newline\nand two.") && tex.matches("newline").count() == 1, "{tex}");
}

#[test]
fn a_formula_in_a_heading_has_plain_words_for_the_bookmarks() {
    let tex = written("# The bed $bold(K)_0$\n").tex;
    assert!(tex.contains("\\section{\\texorpdfstring{The bed $"), "{tex}");
    assert!(tex.contains("}{The bed bold(K)\\_0}}"), "{tex}");
}

#[test]
fn captions_and_first_paragraphs_follow_the_layout() {
    let header = |language: &str, first: &str| {
        format!(
            "+++\nlanguage = \"{language}\"\n[layout.text]\nindent = \"12pt\"\nindent_first = \"{first}\"\n\
             [layout.captions]\nstyle = \"bold\"\n[layout.captions.kinds.panel]\nsize = 0.9\n+++\n\n"
        )
    };
    let panels = "::: {.subfigures}\n![Left.](a.png)\n![Right.](b.png)\n:::\n";
    let english = written(&(header("en", "always") + panels)).tex;
    assert!(
        english.contains(
            "\\captionsetup[figure]{labelsep=period,labelfont=bf}\n\\captionsetup[subfigure]{labelsep=space,font=small"
        ),
        "{english}"
    );
    assert!(english.contains("\\usepackage{indentfirst}\n"), "{english}");
    assert!(written(&header("fr", "never")).tex.contains("\\frenchsetup{IndentFirst=false}\n"));
    assert!(!written(&header("fr", "auto")).tex.contains("indentfirst"));
}

#[test]
fn a_reference_has_the_words_and_the_brackets_of_the_pages() {
    let tex = written(
        "# A {#sec:a}\n\n## B {#sec:b}\n\n$$\nx\n$$ {#eq:x}\n\nThen @sec:a, @sec:b, @eq:x, @sec:c and @sec:d.\n\n\
         # C {#sec:c .appendix}\n\n## D {#sec:d}\n",
    )
    .tex;
    for line in [
        "\\hyperref[sec:b]{Section~\\ref*{sec:b}}",
        "\\hyperref[eq:x]{Equation~(\\ref*{eq:x})}",
        "\\hyperref[sec:d]{Appendix~\\ref*{sec:d}}",
        // The text goes on after a formula: no blank line, which would push it in.
        "\\end{equation}\nThen \\hyperref[sec:a]{Section~",
    ] {
        assert!(tex.contains(line), "{line}: {tex}");
    }
}

#[test]
fn paragraphs_and_numbers_are_those_of_the_pages() {
    let spaced = written("One.\n\nTwo.\n").tex;
    assert!(spaced.contains(", indent=0bp]{parskip}"), "{spaced}");
    let pushed = written(
        "+++\n[layout.text]\nindent = \"12pt\"\n[layout.numbering]\nequations_by_section = true\n+++\n\nOne.\n",
    )
    .tex;
    assert!(pushed.contains("\\setlength{\\parindent}{12bp}") && !pushed.contains("parskip"), "{pushed}");
    assert!(pushed.contains("\\counterwithin{equation}{section}"), "{pushed}");
}

#[test]
fn panels_have_the_widths_they_ask_for() {
    let panel = |width: &str| format!("![Tank.](a.png){{width=\"{width}\"}}\n");
    let text =
        format!("::: {{.subfigures place=\"page\"}}\n{}{}{}\nAll.\n:::\n", panel("30%"), panel("70%"), panel("50%"));
    let tex = written(&text).tex;
    assert!(tex.contains("\\begin{figure}[p]"), "{tex}");
    assert!(tex.contains("\\begin{subfigure}{0.285\\linewidth}"), "{tex}");
    // The third starts a line, which ends the paragraph of the two others.
    assert_eq!(tex.matches("\\end{subfigure}\\par\\medskip").count(), 1, "{tex}");
    assert_eq!(tex.matches("\\end{subfigure}\\hspace{0.02\\linewidth}").count(), 1, "{tex}");
}

#[test]
fn a_french_sentence_says_its_references_with_small_letters() {
    let text = "+++\nlanguage = \"fr\"\n+++\n\n# Cuve {#sec:a}\n\nDans la @sec:a, la @eq:b et de @eq:b. @eq:b suit, cf. @tab:c.\n\n\
                $$ a = b $$ {#eq:b}\n\n| A |\n|---|\n| 1 |\n\n: Un. {#tab:c}\n";
    let tex = written(text).tex;
    let said = "Dans la \\hyperref[sec:a]{section~\\ref*{sec:a}}, l’\\hyperref[eq:b]{équation~(\\ref*{eq:b})} et de \
                l’\\hyperref[eq:b]{équation~(\\ref*{eq:b})}. \\hyperref[eq:b]{Équation~(\\ref*{eq:b})} suit, \
                cf. \\hyperref[tab:c]{tableau~\\ref*{tab:c}}.";
    assert!(tex.contains(said), "{tex}");
    // English keeps its words.
    let tex = written(&text.replace("\"fr\"", "\"en\"")).tex;
    assert!(tex.contains("la \\hyperref[eq:b]{Equation~(\\ref*{eq:b})} et de"), "{tex}");
}

#[test]
fn a_letter_has_its_subject_under_the_recipient() {
    let text = "+++\ntitle = \"The tank\"\nlanguage = \"fr\"\n\n[layout]\nbase = \"Letter\"\nbase_version = 1\n+++\n\n\
    ::: {custom-style=\"sender\"}\nAna\n:::\n\n::: {custom-style=\"recipient\"}\nMarc\n:::\n\n\
    Bonjour.\n\n::: {custom-style=\"signature\"}\nAna\n:::\n\n::: {custom-style=\"enclosures\"}\nun plan\n:::\n";
    let tex = written(text).tex;
    assert!(!tex.contains("\\maketitle") && !tex.contains("% style"), "{tex}");
    let places = [
        "\\noindent Ana",
        "0.5\\linewidth",
        "Marc",
        "\\textbf{Objet~: The tank}",
        "Bonjour.",
        "Pièces jointes~: un plan",
    ];
    let found: Vec<usize> =
        places.iter().map(|part| tex.find(part).unwrap_or_else(|| panic!("{part}: {tex}"))).collect();
    assert!(found.is_sorted(), "{tex}");
}

/// The marks are those of the PDF, in the language of each passage. A straight one would be a command of `babel` in
/// German and Dutch: `"u` prints "ü".
#[test]
fn quotation_marks_are_those_of_the_language_and_no_straight_one_is_left() {
    let text = |language: &str| {
        format!(
            "+++\nlanguage = \"{language}\"\n+++\n\n\"Auto\" und (\"unter\")^[Die \"Notiz\".] sowie `a = \"b\"`, \
             [\"deep\"]{{lang=\"en\"}}.\n\n| a |\n|---|\n| \"Auto\" |\n\n: Eine \"Tabelle\". {{#tbl:a}}\n"
        )
    };
    for (language, open, close) in [("de", "„", "“"), ("nl", "“", "”"), ("de-CH", "«", "»")] {
        let tex = written(&text(language)).tex;
        for (before, word, after) in [
            ("", "Auto", " und ("),
            ("(", "unter", ")"),
            ("Die ", "Notiz", "."),
            ("    ", "Auto", " \\\\"),
            ("Eine ", "Tabelle", "."),
        ] {
            let printed = format!("{before}{open}{word}{close}{after}");
            assert!(tex.contains(&printed), "{language}: {printed}\n{tex}");
        }
        assert!(tex.contains("“deep”"), "{tex}");
        assert!(tex.contains(r"\texttt{a = \textquotedbl{}b\textquotedbl{}}"), "{tex}");
        let body = tex.split_once("\\begin{document}").expect("a body").1;
        assert!(!body.contains('"'), "{language}: {body}");
    }
}

/// A year cut short opens no quotation, and the word after it closes none.
#[test]
fn a_year_cut_short_keeps_its_apostrophe() {
    let tex = written("+++\nlanguage = \"it\"\n+++\n\nGli anni '90 e l'arte, \"oggi\" e '68.\n").tex;
    assert!(tex.contains("Gli anni ’90 e l’arte, «oggi» e ’68."), "{tex}");
}

#[test]
fn a_german_listing_is_written_without_a_straight_mark_around_it() {
    let tex = written("+++\nlanguage = \"de\"\n+++\n\n```python\nprint(\"日\")\n```\n").tex;
    let (options, _) = tex.split_once("\\begin{lstlisting}").expect("a listing").1.split_once('\n').expect("its code");
    assert!(!options.contains('"'), "{options}");
}

#[test]
fn listings_and_theorems_are_numbered_as_the_figures() {
    let blocks = "# One\n\n::: {.lemma}\nB.\n:::\n\n::: {.remark}\nA.\n:::\n\n```python\n1\n```\n\n: Code. {#lst:a}\n";
    let tex = |chapters: bool, by_section: bool| {
        let layout =
            format!("headings = {{ chapters = {chapters} }}\nnumbering = {{ figures_by_section = {by_section} }}");
        written(&format!("+++\n[layout]\n{layout}\n+++\n\n{blocks}")).tex
    };
    let by_chapter = tex(true, true);
    assert!(by_chapter.contains("\\newtheorem{lemma}{Lemma}[chapter]\n"), "{by_chapter}");
    assert!(by_chapter.contains("\\newtheorem*{remark}{Remark}\n"), "{by_chapter}");
    assert!(!by_chapter.contains("numberbychapter"), "{by_chapter}");
    let by_section = tex(false, true);
    assert!(by_section.contains("\\newtheorem{lemma}{Lemma}[section]\n"), "{by_section}");
    assert!(by_section.contains("\\counterwithin{lstlisting}{section}"), "{by_section}");
    assert!(tex(true, false).contains("\\lstset{numberbychapter=false}"));
}

#[test]
fn the_name_of_a_theorem_has_the_marks_of_its_language() {
    let text = "+++\nlanguage = \"de\"\n+++\n\n::: {.theorem name=\"Der 'Satz'\"}\nA.\n:::\n\n\
                ::: {.lemma lang=\"en\" name=\"Stokes' law\"}\nB.\n:::\n";
    let tex = written(text).tex;
    assert!(tex.contains("[Der ‚Satz‘]"), "{tex}");
    assert!(tex.contains("[Stokes’ law]"), "{tex}");
}

//! Tests of the LaTeX importer: a source is read, and the document is looked at as
//! decker writes it.

use super::read;

/// Reads LaTeX and gives the document as its file, with the diagnostics' codes.
fn imported(body: &str) -> (String, Vec<&'static str>) {
    let source = format!("\\documentclass{{article}}\n\\begin{{document}}\n{body}\n\\end{{document}}\n");
    let imported = read(&source, "main.tex");
    let written = decker_doc::format::write(&imported.document).expect("written");
    (written, imported.diagnostics.iter().map(|diagnostic| diagnostic.code).collect())
}

/// Reads LaTeX that is expected to be understood whole.
fn clean(body: &str) -> String {
    let (written, codes) = imported(body);
    assert!(codes.is_empty(), "{codes:?}\n{written}");
    written
}

#[test]
fn paragraphs_headings_and_styles() {
    let written = clean(
        "\\section{Introduction}\\label{sec:intro}\nDeep \\textbf{water} and\n{\\it sand}, 50\\% of it.\n\nA second\nparagraph --- with ``quotes''.\n\\subsection*{Method}\n",
    );
    assert!(written.contains("# Introduction {#sec:intro}"), "{written}");
    assert!(written.contains("Deep **water** and *sand*, 50% of it."), "{written}");
    assert!(written.contains("A second paragraph — with “quotes”."), "{written}");
    assert!(written.contains("## Method {.unnumbered}"), "{written}");
}

#[test]
fn accents_and_special_characters() {
    let written = clean("Caf\\'e, na\\\"{\\i}ve, gar\\c{c}on, \\o re, Stra\\ss e \\& co.");
    assert!(written.contains("Café, naïve, garçon, øre, Straße & co."), "{written}");
}

#[test]
fn citations_references_and_notes() {
    let written = clean(
        "\\section{One}\\label{sec:one}\nSee \\citep[p.~3]{stokes1847}, as \\citet{airy1845,stokes1847} said\\footnote{A note.} in Section~\\ref{sec:one}.\n\\bibliography{refs}",
    );
    assert!(written.contains("[@stokes1847, p.\u{a0}3]"), "{written}");
    assert!(written.contains("@airy1845"), "{written}");
    assert!(written.contains("said^[A note.]"), "{written}");
    assert!(written.contains("Section\u{a0}-@sec:one."), "{written}");
}

#[test]
fn lists_nest_and_keep_their_paragraphs() {
    let written = clean(
        "\\begin{enumerate}\n\\item Weigh it.\n\\begin{itemize}\n\\item on the scale\n\\end{itemize}\n\\item Heat it.\n\nSlowly.\n\\end{enumerate}",
    );
    assert!(written.contains("1. Weigh it.\n    - on the scale\n"), "{written}");
    assert!(written.contains("2. Heat it.\n\n    Slowly."), "{written}");
}

#[test]
fn figures_and_tables() {
    let written = clean(
        "\\begin{figure}\n\\centering\n\\includegraphics[width=0.6\\linewidth]{figures/tank.png}\n\\caption{The tank.}\\label{fig:tank}\n\\end{figure}\n\
         \\begin{table}\n\\caption{The runs.}\\label{tab:runs}\n\\begin{tabular}{lr}\n\\toprule\nRun & Depth \\\\\n\\midrule\n1 & 0.4 \\\\\n\\multicolumn{2}{c}{none} \\\\\n\\bottomrule\n\\end{tabular}\n\\end{table}",
    );
    assert!(written.contains("![The tank.](figures/tank.png){#fig:tank width=\"60%\"}"), "{written}");
    assert!(written.contains("| Run | Depth |"), "{written}");
    assert!(written.contains("| 1 | 0.4 |") || written.contains("| 1   | 0.4   |"), "{written}");
    assert!(written.contains("#tab:runs") && written.contains("spans=\"2,0,1,2\""), "{written}");
}

#[test]
fn theorems_quotes_and_code() {
    let written = clean(
        "\\begin{theorem}[Stokes]\\label{thm:stokes}\nWaves are steep.\n\nThey break.\n\\end{theorem}\n\\begin{quote}\nThe sea is wide.\n\\end{quote}\n\\begin{verbatim}\nprint(\"tide\")\n\\end{verbatim}",
    );
    assert!(
        written.contains("::: {#thm:stokes .theorem name=\"Stokes\"}\nWaves are steep.\n\nThey break.\n:::"),
        "{written}"
    );
    assert!(written.contains("> The sea is wide."), "{written}");
    assert!(written.contains("```\nprint(\"tide\")\n```"), "{written}");
}

#[test]
fn the_title_block_is_read_from_the_preamble() {
    let source = "\\documentclass[referee]{jfm}\n\\usepackage[french]{babel}\n\\title{Waves in a \\emph{shallow} tank}\n\
                  \\author{Ana Le Gall\\thanks{Thanks.} \\and Ben O'Neil}\n\\affiliation{University of Brest}\n\\date{2026}\n\
                  \\begin{document}\n\\maketitle\n\\begin{abstract}Short.\\end{abstract}\nText.\n\\bibliography{references}\n\\end{document}\n";
    let imported = read(source, "main.tex");
    let meta = &imported.document.meta;
    assert_eq!(meta.title.to_plain(), "Waves in a shallow tank");
    let names: Vec<&str> = meta.authors.iter().map(|author| author.name.as_str()).collect();
    assert_eq!(names, ["Ana Le Gall", "Ben O'Neil"]);
    assert_eq!(meta.affiliations, ["University of Brest"]);
    assert_eq!(meta.authors[1].affiliations, [0]);
    assert_eq!((meta.language.as_str(), meta.date.as_str()), ("fr", "2026"));
    assert_eq!(meta.summary.to_plain(), "Short.");
    assert_eq!(meta.bibliography, ["references.bib"]);
    assert_eq!(imported.files, ["references.bib"]);
    assert_eq!(imported.document.layout.output.latex_class.name, "jfm");
    assert!(imported.diagnostics.is_empty(), "{:?}", imported.diagnostics);
}

#[test]
fn what_is_not_known_is_said_once_with_its_line() {
    let (written, codes) =
        imported("One \\mystery{kept} and\n\\mystery{again}.\n\\begin{strange}Inside.\\end{strange}");
    assert_eq!(codes, ["latex.unknown-command", "latex.unknown-environment"]);
    assert!(written.contains("One kept and again."), "{written}");
    assert!(written.contains("Inside."), "{written}");
}

#[test]
fn formulas_become_typst_math() {
    let written = clean(
        "With $\\alpha \\le \\frac{1}{2}$.\n\\begin{equation}\\label{eq:one}\nE = mc^2\n\\end{equation}\n\\[ x \\]",
    );
    assert!(written.contains("With $alpha <= 1/2$."), "{written}");
    assert!(written.contains("$$ E = m c^2 $$ {#eq:one}"), "{written}");
    assert!(written.contains("$$ x $$ {.unnumbered}"), "{written}");
}

#[test]
fn the_entries_the_source_lists_itself_become_a_bibliography_file() {
    let source = "\\documentclass{article}\n\\begin{document}\nSee \\cite{stokes}.\n\\begin{thebibliography}{9}\n\
                  \\bibitem{stokes} G. G. Stokes, \\emph{On waves}, 1847.\n\\bibitem[Airy(1845)]{airy} G. B. Airy, Tides.\n\
                  \\end{thebibliography}\n\\end{document}\n";
    let imported = read(source, "main.tex");
    assert_eq!(imported.document.meta.bibliography, ["imported.bib"]);
    let (name, text) = &imported.made[0];
    assert_eq!(name, "imported.bib");
    assert!(text.contains("@misc{stokes,\n  note = {G. G. Stokes, On waves, 1847.},\n}"), "{text}");
    assert!(text.contains("@misc{airy,"), "{text}");
    assert!(imported.files.is_empty() && imported.diagnostics.is_empty(), "{:?}", imported.diagnostics);
    // The usual styles print no note: the import makes the style that prints them.
    assert_eq!(imported.document.layout.citations.style, "imported.csl");
    let (name, style) = &imported.made[1];
    assert!(name == "imported.csl" && style.contains("<text variable=\"note\"/>"), "{style}");
}

#[test]
fn a_label_in_a_paragraph_names_its_section() {
    let written = clean(
        "\\section{One}\nWords.\\label{here}\n\\section{Two}\\label{sec-two}\nSee \\ref{here} and \\ref{sec-two}.",
    );
    assert!(written.contains("# One {#here}"), "{written}");
    assert!(written.contains("# Two {#sec-two}"), "{written}");
    assert!(written.contains("See -@here and -@sec-two."), "{written}");
}

#[test]
fn a_label_with_other_characters_is_changed_with_what_refers_to_it_and_said() {
    let (written, codes, messages) = imported_beside(
        "\\section{One}\\label{sec: a, b}\n\\section{Two}\\label{sec:a-b}\nSee \\ref{sec: a, b}\\footnote{Not \\ref{sec:a-b}.}.",
        &[],
    );
    assert!(written.contains("# One {#sec:a-b-2}") && written.contains("# Two {#sec:a-b}"), "{written}");
    assert!(written.contains("See -@sec:a-b-2^[Not -@sec:a-b.]"), "{written}");
    assert_eq!(codes, ["latex.label-changed"]);
    let said = "The label \"sec: a, b\" was changed to \"sec:a-b-2\", with its cross-references: \
                a label has letters, digits and : . _ - only.";
    assert_eq!(messages, [said]);
}

/// Reads LaTeX with files beside it, given as texts by name: the document as its
/// file, the diagnostics' codes and their messages.
fn imported_beside(body: &str, files: &[(&str, &str)]) -> (String, Vec<&'static str>, Vec<String>) {
    let source = format!("\\documentclass{{article}}\n\\begin{{document}}\n{body}\n\\end{{document}}\n");
    let file = |name: &str| files.iter().find(|(known, _)| *known == name).map(|(_, text)| text.to_string());
    let beside = super::Beside { picture: &|_| None, file: &file, included: &[], bbl: None };
    let imported = super::read_with(&source, "main.tex", &beside);
    let written = decker_doc::format::write(&imported.document).expect("written");
    let messages = imported.diagnostics.iter().map(|diagnostic| diagnostic.message.clone()).collect();
    (written, imported.diagnostics.iter().map(|diagnostic| diagnostic.code).collect(), messages)
}

#[test]
fn a_reference_to_a_label_nothing_has_is_said_and_printed_as_latex_does() {
    let (written, codes) = imported("\\section{One}\\label{one}\nSee \\ref{one}, \\ref{lost} and \\eqref{lost}.");
    assert_eq!(codes, ["latex.unknown-label"]);
    assert!(written.contains("See -@one, ?? and ??."), "{written}");
}

#[test]
fn each_line_of_an_align_is_an_equation_with_its_label() {
    let lines = "\\begin{align}\na &= b \\label{eq:a} \\\\\n&= x \\nonumber \\\\\nc &= d \\label{eq:c}\n\\end{align}";
    let written = clean(&format!("{lines}\nSee \\eqref{{eq:a}} and \\eqref{{eq:c}}."));
    let row = "$$ a & = b $$ {#eq:a}\n\n$$ & = x $$ {.unnumbered .aligned}\n\n$$ c & = d $$ {#eq:c .aligned}\n";
    assert!(written.contains(row), "{written}");
    assert!(written.contains("See [@eq:a]{.parens} and [@eq:c]{.parens}."), "{written}");
    let lettered = clean(&format!(
        "\\begin{{subequations}}\\label{{eq:all}}\n{lines}\n\\end{{subequations}}\nSee \\ref{{eq:all}}."
    ));
    assert!(lettered.contains("$$ a & = b $$ {#eq:a .lettered}\n"), "{lettered}");
    assert!(lettered.contains("See -@eq:a."), "{lettered}");
}

#[test]
fn each_label_of_a_formula_with_one_number_reaches_it() {
    let (written, codes) = imported(
        "\\begin{equation}\\begin{split}\na &= b \\label{eq:a} \\\\\nc &= d \\label{eq:c}\n\\end{split}\\end{equation}\nSee \\eqref{eq:c}.",
    );
    assert!(written.contains("{#eq:a}") && written.contains("See [@eq:a]{.parens}."), "{written}");
    assert_eq!(codes, ["latex.label-of-a-line"], "the person is told");
}

#[test]
fn the_label_of_a_theorem_is_not_given_to_the_heading_before_it() {
    let written = clean(
        "\\section{Bounds}\n\\begin{theorem}\\label{thm:a}\nIt holds.\n\\begin{equation}x_1 \\label{eq_x}\\end{equation}\n\\end{theorem}\nBy \\ref{thm:a} and \\eqref{eq_x}.",
    );
    assert!(written.contains("# Bounds\n"), "{written}");
    assert!(written.contains("{#thm:a .theorem}"), "{written}");
    assert!(written.contains("By -@thm:a and [@eq_x]{.parens}."), "{written}");
}

#[test]
fn labels_written_inside_captions_titles_centerings_and_options_are_found() {
    let written = clean(
        "\\section{\\label{sec:a}Start}\n\\begin{figure}\\begin{center}\\includegraphics{a.png}\n\
         \\caption{A.\\label{fig:a}}\\end{center}\\end{figure}\n\
         \\begin{lstlisting}[caption={Code, short}, label={lst:a_b}]\nx = 1\n\\end{lstlisting}\n\
         \\begin{algorithm}\\caption{Sort.}\\label{alg:sort}\\end{algorithm}\n\
         See \\ref{sec:a}, \\ref{fig:a}, \\ref{lst:a_b} and \\ref{alg:sort}.",
    );
    assert!(written.contains("# Start {#sec:a}"), "{written}");
    assert!(written.contains("![A.](a.png){#fig:a}"), "{written}");
    assert!(written.contains("lst:a_b") && written.contains("Code, short"), "{written}");
    assert!(written.contains("See -@sec:a, -@fig:a, -@lst:a_b and -@alg:sort."), "{written}");
}

#[test]
fn commands_of_formulas_journals_and_links_in_the_text_are_understood() {
    let written = clean(
        "At 3\\degree{} \\theta, \\ensuremath{x^2} in \\apj, \\doi{10.1/x}; \\hyperlink{top}{up} \
         \\captionsetup{font=small}\\newblock done\\footnotemark\\footnotetext{Aside.}",
    );
    assert!(written.contains("At 3° $theta$, $x^2$ in ApJ, "), "{written}");
    assert!(written.contains("[10.1/x](https://doi.org/10.1/x); up done^[Aside.]"), "{written}");
}

#[test]
fn pictures_are_looked_for_in_the_folders_of_graphicspath() {
    let source = "\\documentclass{article}\n\\graphicspath{{./images/}{plots}}\n\\begin{document}\n\
                  \\begin{figure}\\includegraphics{wave}\\caption{Wave.}\\end{figure}\n\\end{document}\n";
    let picture = |name: &str| (name == "plots/wave").then(|| "plots/wave.pdf".to_string());
    let beside = super::Beside { picture: &picture, file: &|_| None, included: &[], bbl: None };
    let imported = super::read_with(source, "main.tex", &beside);
    assert_eq!(imported.files, ["plots/wave.pdf"]);
}

#[test]
fn a_picture_named_with_other_capitals_is_found() {
    let folder = std::env::temp_dir().join(format!("decker-capitals-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("Plots")).expect("folder");
    std::fs::write(folder.join("Plots/Fig1.PDF"), b"%PDF").expect("file");
    assert_eq!(super::picture_file(&folder, "Plots/fig1.pdf").as_deref(), Some("Plots/Fig1.PDF"));
    assert_eq!(super::picture_file(&folder, "./Plots/fig1").as_deref(), Some("Plots/Fig1.PDF"));
    assert_eq!(super::picture_file(&folder, "fig2"), None);
    std::fs::remove_dir_all(&folder).expect("removed");
}

#[test]
fn the_macros_of_the_kernel_that_lists_of_entries_use_are_known() {
    let written = clean("\\providecommand\\bibinfo[0]{\\@secondoftwo}\nBy \\bibinfo{author}{Ann}\\@gobble{x}.");
    assert!(written.contains("By Ann."), "{written}");
}

#[test]
fn a_list_of_entries_inside_a_group_is_read() {
    let source =
        "\\documentclass{article}\n\\begin{document}\nSee \\cite{stokes}.\n{\\small\n\\begin{thebibliography}{9}\n\
                  \\bibitem{stokes} G. Stokes, $x$ \\& 50\\%, 1847.\n\\end{thebibliography}\n}\n\\end{document}\n";
    let imported = read(source, "main.tex");
    assert!(imported.diagnostics.is_empty(), "{:?}", imported.diagnostics);
    let (_, text) = &imported.made[0];
    // The formula is its Typst; `&` and `%` are the characters themselves.
    assert!(text.contains("note = {G. Stokes, x \\& 50\\%, 1847.}"), "{text}");
}

#[test]
fn an_entry_that_no_bibliography_holds_is_said_once() {
    let bib = "@article{known, title = {Known}}";
    let body = "See \\cite{known,lost} and \\citep{lost}.\n\\bibliography{refs}";
    let (_, codes, messages) = imported_beside(body, &[("refs.bib", bib)]);
    assert_eq!(codes, ["latex.unknown-entry"]);
    assert!(messages[0].contains("\"lost\""), "{messages:?}");
    // The `*` of mcite is not part of the key.
    let (_, codes, _) = imported_beside("See \\cite{lost,*known}.\n\\bibliography{refs}", &[("refs.bib", bib)]);
    assert_eq!(codes, ["latex.unknown-entry"]);
    let (_, codes, _) = imported_beside("See \\cite{known}.", &[]);
    assert_eq!(codes, ["latex.no-bibliography"]);
}

#[test]
fn the_length_after_a_skip_is_not_text_and_a_title_page_ends_its_page() {
    let written = clean(
        "\\begin{titlepage}\n\\centerline{Title}\n\\vskip 1.5cm plus 2pt\n\\centerline{Ada}\n\\end{titlepage}\nText.",
    );
    assert!(!written.contains("1.5cm") && !written.contains("plus"), "{written}");
    assert!(written.contains("Ada") && written.contains("\\newpage"), "{written}");
}

#[test]
fn a_postscript_picture_is_shown_as_the_pdf_it_is_to_be_converted_to() {
    let (written, codes) =
        imported("\\begin{figure}\n\\includegraphics[scale=0.5]{plot.eps}\n\\caption{A plot.}\n\\end{figure}");
    assert_eq!(codes, ["latex.postscript-picture"]);
    assert!(written.contains("![A plot.](plot.pdf)"), "{written}");
}

#[test]
fn a_figure_drawn_in_latex_keeps_its_number_its_caption_and_its_source() {
    let source = "\\documentclass{article}\n\\usepackage{tikz}\n\\begin{document}\nSee \\ref{fig:a}.\n\
                  \\begin{figure}\n\\begin{tikzpicture}\n\\draw (0,0) -- (1,1);\n\\end{tikzpicture}\n\
                  \\caption{A line.}\\label{fig:a}\n\\end{figure}\n\\end{document}\n";
    let imported = read(source, "a.tex");
    let written = decker_doc::format::write(&imported.document).expect("written");
    assert!(written.contains("![A line.](drawings/drawing-1.pdf){#fig:a"), "{written}");
    assert!(written.contains("-@fig:a"), "{written}");
    let (name, drawing) = &imported.made[0];
    assert_eq!(name, "drawings/drawing-1.tex");
    assert!(drawing.contains("\\usepackage{tikz}") && drawing.contains("\\draw (0,0) -- (1,1);"), "{drawing}");
}

#[test]
fn a_long_table_has_its_caption_its_label_and_its_header_once() {
    let written = clean(
        "\\begin{longtable}{lr}\n\\caption{The runs.}\\label{tab:runs}\\\\\n\\toprule\nRun & Depth \\\\\n\\midrule\n\\endfirsthead\n\
         \\caption[]{Continued.}\\\\\n\\toprule\nRun & Depth \\\\\n\\midrule\n\\endhead\n\\multicolumn{2}{r}{Next page} \\\\\n\\endfoot\n\
         \\bottomrule\n\\endlastfoot\n1 & 0.4 \\\\\n2 & 0.6 \\\\\n\\end{longtable}",
    );
    let table = "| Run | Depth |\n| --- | --: |\n| 1 | 0.4 |\n| 2 | 0.6 |\n\n: The runs. {#tab:runs}\n";
    assert!(written.ends_with(table), "{written}");
}

#[test]
fn a_chapter_in_a_file_of_its_own_stays_in_one() {
    let place = tempfile::tempdir().expect("a folder");
    let (from, to) = (place.path().join("tex"), place.path().join("thesis"));
    std::fs::create_dir_all(from.join("parts")).expect("made");
    let main = "\\documentclass{book}\n\\includeonly{tank}\n\\begin{document}\n\\input{words}\n\\include{tank}\n\
                \\include{parts/theory}\n\\include{loose}\n\\chapter{Last}\nThe end.\n\\end{document}\n";
    let files = [
        ("main.tex", main),
        ("words.tex", "\\chapter{Preface}\nBefore.\n"),
        ("tank.tex", "\\chapter{Tank}\\label{ch:tank}\nDeep.\n"),
        ("parts/theory.tex", "\\chapter{Theory}\nLong, see \\ref{ch:tank}.\n\\chapter{More theory}\nLonger.\n"),
        ("loose.tex", "Words of no chapter.\n"),
    ];
    for (name, text) in files {
        std::fs::write(from.join(name), text).expect("written");
    }
    let imported = super::import(&from.join("main.tex"), &to).expect("imported");
    let read = |name: &str| std::fs::read_to_string(to.join(name)).expect(name);
    assert!(read("chapters/tank.md").starts_with("+++\nmain = \"../document.md\"\n+++\n\n# Tank {#ch:tank}\n\nDeep."));
    assert!(read("parts/theory.md").contains("# Theory\n\nLong") && !read("parts/theory.md").contains("Longer"));
    let more = read("chapters/more-theory.md");
    assert!(more.contains("Longer.\n\nWords of no chapter."), "{more}");
    let main = read("document.md");
    assert!(main.contains("# Preface") && main.contains("# Last") && !main.contains("# Tank"), "{main}");
    let codes: Vec<&str> = imported.diagnostics.iter().map(|one| one.code).collect();
    assert_eq!(codes, ["latex.includeonly"]);
}

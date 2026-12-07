use std::path::{Path, PathBuf};

use deck_core::model::Run;
use deck_core::paper::{markdown, BlockKind, Paper};

use super::{import_document, read_latex, LatexImport};

fn read(source: &str) -> LatexImport {
    read_latex(source, Path::new("/nowhere")).unwrap()
}

/// The body of a document, read.
fn body(text: &str) -> LatexImport {
    read(&format!("\\documentclass{{article}}\n\\begin{{document}}\n{text}\n\\end{{document}}\n"))
}

fn text_of(runs: &[Run]) -> String {
    runs.iter().map(|r| r.text.as_str()).collect()
}

/// The blocks as their Markdown: what the file would hold.
fn written(paper: &Paper) -> String {
    let all = markdown::to_markdown(paper);
    let start = all.rfind("+++\n").map_or(0, |at| at + 4);
    all[start..].trim().to_string()
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("decker-from-latex-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn sections_paragraphs_and_styles() {
    let import = body(
        r#"\section{Introduction}\label{sec:intro}
Waves carry \textbf{energy} and \emph{momentum}~--- see
the next line, which is the same paragraph. 50\% of it, at 3~m\,s$^{-1}$.

A second one, with ``quotes'', Poincar\'e, Schr\"odinger, na\"{\i}ve, gar\c{c}on and \v{S}koda.
\subsection*{Not numbered}
{\bf Bold} and {\it italic} declarations, \LaTeX{} and a footnote\footnote{With $x^2$ in it.}.
\paragraph{A run-in title} starts this paragraph."#,
    );
    assert_eq!(
        written(&import.paper),
        "# Introduction {#sec:intro}\n\n\
         Waves carry **energy** and *momentum*\u{a0}— see the next line, which is the same paragraph. 50% of it, at 3\u{a0}m\u{2009}s$\"\"^(- 1)$.\n\n\
         A second one, with “quotes”, Poincaré, Schrödinger, naïve, garçon and Škoda.\n\n\
         ## Not numbered {-}\n\n\
         **Bold** and *italic* declarations, LaTeX and a footnote^[With $x^2$ in it.].\n\n\
         **A run-in title** starts this paragraph."
    );
    assert!(import.warnings.is_empty(), "{:?}", import.warnings);
}

#[test]
fn references_print_their_own_word() {
    let import = body(
        r#"\section{One}\label{sec:one}
See Fig.~\ref{fig:tank}, Table \ref{tab:runs}, equation (\ref{eq:ns}), Eqs.~\eqref{eq:ns} and \eqref{eq:two},
Section~\ref{sec:one}, (\ref{eq:ns}) and Fig.~\ref{fig:tank}a.
Cited \cite{knuth1984,lamport1994}, \citep[see][p.~3]{knuth1984} and Smith\citet{lamport1994}."#,
    );
    let BlockKind::Paragraph(p) = &import.paper.blocks[1].kind else { panic!() };
    assert_eq!(
        text_of(&p.runs),
        "See @fig:tank, @tab:runs, @eq:ns, @eq:ns and @eq:two, @sec:one, (@eq:ns) and @fig:tank\u{200b}a. \
         Cited @knuth1984 @lamport1994, @knuth1984[p. 3] and Smith @lamport1994."
    );
}

#[test]
fn equations_are_converted_to_typst() {
    let import = body(
        r#"\begin{equation}
  \frac{\partial u}{\partial t} + u \cdot \nabla u = -\frac{1}{\rho}\nabla p \label{eq:ns}
\end{equation}
\begin{align}
  a &= b + c, \label{eq:a}\\
  d &= e \nonumber
\end{align}
\[ E = mc^2 \]
$$ x = 1 $$
\begin{equation*}
  u = \begin{cases} 1 & x > 0, \\ 0 & \text{otherwise} \end{cases}
  \quad M = \begin{pmatrix} a & b \\ c & d \end{pmatrix}
\end{equation*}
Inline \(a^2\) and $\bm{u}$."#,
    );
    let equations: Vec<(String, bool, String)> = import
        .paper
        .blocks
        .iter()
        .filter_map(|b| match &b.kind {
            BlockKind::Equation { source, numbered, label } => Some((source.clone(), *numbered, label.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(
        equations,
        vec![
            ("(diff u)/(diff t) + u dot.op gradient u = - 1/rho gradient p".to_string(), true, "eq:ns".to_string()),
            ("a & = b + c, \\\nd & = e".to_string(), true, "eq:a".to_string()),
            ("E = m c^2".to_string(), false, String::new()),
            ("x = 1".to_string(), false, String::new()),
            ("u = cases(1 & x > 0\",\", 0 & \"otherwise\") quad M = mat(a, b; c, d)".to_string(), false, String::new()),
        ]
    );
    let BlockKind::Paragraph(p) = &import.paper.blocks.last().unwrap().kind else { panic!() };
    assert_eq!(text_of(&p.runs), "Inline $a^2$ and $bold(u)$.");
    assert!(import.warnings.is_empty(), "{:?}", import.warnings);
}

#[test]
fn formulas_of_older_papers_are_converted() {
    let import = read(
        r#"\documentclass{article}
\newcommand{\ldot}[2]{\langle #1, #2\rangle}
\begin{document}
Sets $T=\{\alpha:\mbox{$\alpha$ is valid}\}$, $q\in(0,1]$, $\frac12\hat S$, $\textbf{y}\in{\cal R}$,
$\check\theta\circ g$, $\sqrt{\sup_f \ldot{a}{f}}$, ${n \choose k}$, $\mathop{\rm sup}_x\big(x\big)$.
\end{document}"#,
    );
    assert!(import.warnings.iter().all(|w| !w.contains("not converted")), "{:?}", import.warnings);
    let BlockKind::Paragraph(p) = &import.paper.blocks.last().unwrap().kind else { panic!() };
    let text = text_of(&p.runs);
    for part in [
        "T = {alpha : alpha \" is valid\"}",
        "q in\\(0, 1\\]",
        "1/2 hat(S)",
        "upright(bold(y)) in cal(R)",
        "caron(theta) compose g",
        "sqrt(sup_f ldot(a, f))",
        "binom(n, k)",
        "op(\"sup\")_x (x)",
    ] {
        assert!(text.contains(part), "{part} in {text}");
    }
}

#[test]
fn a_formula_that_is_not_converted_shows_its_source() {
    let import = body(r"\begin{equation} a \unknowncommandzz{b} \end{equation} Then $x \gg 1$ for \$5.");
    // A string in a formula: it typesets, and shows what is to write again.
    let BlockKind::Equation { source, .. } = &import.paper.blocks[0].kind else { panic!() };
    assert_eq!(source, r#""a \\unknowncommandzz{b}""#);
    assert_eq!(import.warnings, [
            "a formula is not converted and shows its LaTeX source (unknown names, neither Typst's nor notations: unknowncommandzz): a \\unknowncommandzz{b}"
        ]);
    // A dollar in a text would open a formula: it is the symbol.
    assert_eq!(written(&import.paper).lines().last().unwrap(), "Then $x gt.double 1$ for $dollar$5.");
    let again = markdown::from_markdown(&markdown::to_markdown(&import.paper)).unwrap();
    assert_eq!(again.blocks, import.paper.blocks);
}

#[test]
fn the_commands_of_the_formulas_become_notations() {
    let import = read(
        r#"\documentclass{article}
\newcommand{\Rey}{\mathit{Re}}
\newcommand{\bu}{\boldsymbol{u}}
\newcommand{\pd}[2]{\frac{\partial #1}{\partial #2}}
\newcommand{\R}{\mathbb{R}}
\newcommand{\eg}{e.g.\ }
\newcommand{\be}{\begin{equation}}
\newcommand{\ee}{\end{equation}}
\newcommand{\unused}{\alpha}
\newacronym{dns}{DNS}{direct numerical simulation}
\begin{document}
A flow, \eg a jet, at $\Rey = 10^4$ in $\R^3$, by \gls{dns}.
\be
  \pd{\bu}{t} = 0
\ee
\end{document}"#,
    );
    assert_eq!(
        written(&import.paper),
        "A flow, e.g. a jet, at $Rey = 10^4$ in $RR^3$, by @dns.\n\n$$ pd(bu, t) = 0 $$"
    );
    let set = import.notations.unwrap();
    let names: Vec<&str> = set.notations.iter().map(|n| n.name.as_str()).collect();
    assert_eq!(names, ["Rey", "bu", "pd"]);
    assert_eq!(set.acronym_names(), ["dns"]);
    assert!(import.paper.notations.is_some());
    assert!(import.warnings.iter().any(|w| w.starts_with("3 commands of the formulas are now notations")));
}

#[test]
fn lists_keep_their_levels() {
    let import = body(
        r#"\begin{itemize}
  \item First, with $\alpha$.
  \item Second:
  \begin{enumerate}
    \item nested one
    \item nested two
  \end{enumerate}
  \item Third.
\end{itemize}
\begin{description}
  \item[Term] its meaning.
\end{description}"#,
    );
    assert_eq!(
        written(&import.paper),
        "- First, with $alpha$.\n- Second:\n  1. nested one\n  2. nested two\n- Third.\n- **Term** its meaning."
    );
}

#[test]
fn tables_and_their_captions() {
    let import = body(
        r#"\begin{table}
  \caption{Parameters of the runs.}\label{tab:runs}
  \centering
  \begin{tabular}{lcc}
    \toprule
    Run & \multicolumn{2}{c}{Values} \\
    \midrule
    A & 100 & 1.2 \\
    B \& C & $10^3$ \\
    \bottomrule
  \end{tabular}
\end{table}"#,
    );
    let BlockKind::Table { rows, header, caption, label, .. } = &import.paper.blocks[0].kind else { panic!() };
    let cells: Vec<Vec<String>> = rows.iter().map(|r| r.iter().map(|c| text_of(c)).collect()).collect();
    assert_eq!(cells, [["Run", "Values", ""], ["A", "100", "1.2"], ["B & C", "$10^3$", ""]]);
    assert!(*header);
    assert_eq!(text_of(caption), "Parameters of the runs.");
    assert_eq!(label, "tab:runs");
}

#[test]
fn figures_copy_their_pictures() {
    let dir = folder("figures");
    std::fs::create_dir_all(dir.join("figs")).unwrap();
    std::fs::write(dir.join("figs/tank.png"), b"png").unwrap();
    std::fs::write(dir.join("figs/left.pdf"), b"pdf").unwrap();
    std::fs::write(dir.join("right.jpg"), b"jpg").unwrap();
    let source = r#"\documentclass{article}
\graphicspath{{figs/}}
\begin{document}
\begin{figure}
  \sbox0{\includegraphics[width=0.6\textwidth]{tank}}\ifdim\wd0>\linewidth\includegraphics[width=\linewidth]{tank}\else\usebox0\fi
  \caption{The tank, at $x = 1$.}\label{fig:tank}
\end{figure}
\begin{figure}
  \begin{subfigure}{0.5\textwidth}
    \includegraphics[width=\linewidth]{figs/left.pdf}
    \caption{Left.}\label{fig:left}
  \end{subfigure}
  \begin{subfigure}{0.5\textwidth}
    \includegraphics{right}
    \caption{Right.}\label{fig:right}
  \end{subfigure}
  \caption{Both sides.}\label{fig:both}
\end{figure}
See \ref{fig:right} and \includegraphics{missing}
\end{document}"#;
    let import = read_latex(source, &dir).unwrap();
    assert_eq!(
        written(&import.paper),
        "![The tank, at $x = 1$.](assets/tank.png){#fig:tank width=60%}\n\n\
         ::: {.subfigures #fig:both}\n![Left.](assets/left.pdf){#fig:left}\n![Right.](assets/right.jpg){#fig:right}\n\n\
         Both sides.\n:::\n\n\
         See @fig:right and\n\n\
         ![](assets/missing)"
    );
    let copied: Vec<&str> = import.files.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(copied, ["assets/tank.png", "assets/left.pdf", "assets/right.jpg"]);
    assert!(import.warnings.iter().any(|w| w.starts_with("picture missing: the file is not found")));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn title_blocks_of_several_classes() {
    // article, with authblk.
    let authblk = read(
        r#"\documentclass{article}
\usepackage[french]{babel}
\title{Waves in a \emph{stratified} fluid\thanks{Funded.}}
\author[1]{Ada Lovelace}
\author[1,2]{Charles Babbage\thanks{Corresponding author: \email{charles@example.org}}}
\affil[1]{Analytical Society, London}
\affil[2]{Cambridge}
\date{March 2026}
\begin{document}
\maketitle
\begin{abstract}
We study waves at $k = 1$.

Two paragraphs.
\end{abstract}
\keywords{waves, stratification; mixing}
Text.
\end{document}"#,
    );
    let meta = &authblk.paper.meta;
    assert_eq!(meta.title, "Waves in a stratified fluid");
    assert_eq!(meta.date, "March 2026");
    assert_eq!(meta.language, "fr");
    assert_eq!(meta.abstract_text, "We study waves at $k = 1$. Two paragraphs.");
    assert_eq!(meta.keywords, ["waves, stratification", "mixing"]);
    assert_eq!(meta.affiliations, ["Analytical Society, London", "Cambridge"]);
    let authors: Vec<(&str, &[usize], &str, bool)> = meta
        .authors
        .iter()
        .map(|a| (a.name.as_str(), a.affiliations.as_slice(), a.email.as_str(), a.corresponding))
        .collect();
    assert_eq!(
        authors,
        [("Ada Lovelace", &[0][..], "", false), ("Charles Babbage", &[0, 1][..], "charles@example.org", true)]
    );
    assert_eq!(written(&authblk.paper), "Text.");

    // article: \and, and the address under the name.
    let plain = read(
        r#"\documentclass{article}
\title{T}
\author{Ada Lovelace \\ London \and Charles Babbage \\ Cambridge \\ \texttt{c@example.org}}
\begin{document}\maketitle Text.\end{document}"#,
    );
    let meta = &plain.paper.meta;
    assert_eq!(meta.authors.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Ada Lovelace", "Charles Babbage"]);
    assert_eq!(meta.affiliations, ["London", "Cambridge, c@example.org"]);
    assert_eq!(meta.authors[1].affiliations, [1]);

    // jfm.
    let jfm = read(
        r#"\documentclass{jfm}
\title{T}
\author{Ada Lovelace\aff{1}\corresp{\email{ada\_l@example.org}}, George Boole\aff{2}
  \and Charles Babbage\aff{1,2}}
\affiliation{\aff{1}Analytical Society, London, UK \and \aff{2}Cambridge, UK}
\begin{document}\maketitle
\begin{abstract}A.\end{abstract}
\noindent\textbf{Keywords:} waves, mixing.

Text.\end{document}"#,
    );
    let meta = &jfm.paper.meta;
    assert_eq!(meta.affiliations, ["Analytical Society, London, UK", "Cambridge, UK"]);
    assert_eq!(
        meta.authors.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(),
        ["Ada Lovelace", "George Boole", "Charles Babbage"]
    );
    assert_eq!(meta.authors[0].email, "ada_l@example.org");
    assert!(meta.authors[0].corresponding);
    assert_eq!(meta.authors[2].affiliations, [0, 1]);
    assert_eq!(meta.keywords, ["waves", "mixing"]);
    assert_eq!(written(&jfm.paper), "Text.");
    assert_eq!(jfm.paper.layout.latex_class.as_ref().unwrap().name, "jfm");

    // revtex: the affiliation follows its authors.
    let revtex = read(
        r#"\documentclass{revtex4-2}
\begin{document}
\title{T}
\author{Ada Lovelace}
\email{ada@example.org}
\author{Charles Babbage}
\affiliation{Analytical Society}
\author{George Boole}
\affiliation{Cork}
\affiliation{Lincoln}
\begin{abstract}A.\end{abstract}
\maketitle
Text.
\end{document}"#,
    );
    let meta = &revtex.paper.meta;
    assert_eq!(meta.affiliations, ["Analytical Society", "Cork", "Lincoln"]);
    let of: Vec<&[usize]> = meta.authors.iter().map(|a| a.affiliations.as_slice()).collect();
    assert_eq!(of, [&[0][..], &[0][..], &[1, 2][..]]);
    assert_eq!(meta.authors[0].email, "ada@example.org");
    assert_eq!(written(&revtex.paper), "Text.");

    // elsarticle, and marks written by hand.
    let elsevier = read(
        r#"\documentclass{elsarticle}
\begin{document}
\begin{frontmatter}
\title{T}
\author[a]{Ada Lovelace\corref{cor}}
\ead{ada@example.org}
\author[b]{Charles Babbage}
\affiliation[a]{organization={Analytical Society}, city={London}, country={UK}}
\address[b]{Cambridge}
\begin{keyword} waves \sep mixing \end{keyword}
\end{frontmatter}
Text.
\end{document}"#,
    );
    let meta = &elsevier.paper.meta;
    assert_eq!(meta.affiliations, ["Analytical Society, London, UK", "Cambridge"]);
    assert_eq!(meta.authors[0].affiliations, [0]);
    assert!(meta.authors[0].corresponding);
    assert_eq!(meta.authors[1].affiliations, [1]);
    assert_eq!(meta.keywords, ["waves", "mixing"]);

    // llncs: the institutes are numbered in their order.
    let llncs = read(
        r#"\documentclass{llncs}
\title{T}
\author{Ada Lovelace\inst{1} \and Charles Babbage\inst{1,2}}
\institute{Analytical Society, London \email{ada@example.org} \and Cambridge}
\begin{document}\maketitle Text.\end{document}"#,
    );
    let meta = &llncs.paper.meta;
    assert_eq!(meta.affiliations, ["Analytical Society, London", "Cambridge"]);
    assert_eq!(meta.authors[1].affiliations, [0, 1]);

    // EPL: the institutes marked with `\inst`.
    let epl = read(
        r#"\documentclass{epl2}
\title{T}
\author{Ada Lovelace\inst{2} \and Charles Babbage\inst{1}}
\institute{\inst{1} Cambridge \\ \inst{2} Analytical Society, London}
\begin{document}\maketitle Text.\end{document}"#,
    );
    let meta = &epl.paper.meta;
    assert_eq!(meta.affiliations, ["Cambridge", "Analytical Society, London"]);
    assert_eq!(meta.authors[0].affiliations, [1]);
    assert_eq!(meta.authors[1].affiliations, [0]);

    // IEEEtran: blocks of names and affiliations.
    let ieee = read(
        r#"\documentclass{IEEEtran}
\title{T}
\author{\IEEEauthorblockN{1\textsuperscript{st} Ada Lovelace}
\IEEEauthorblockA{\textit{Analytical Society}\\
ada@example.org\\
London, UK}
\and
\IEEEauthorblockN{2\textsuperscript{nd} Charles Babbage}
\IEEEauthorblockA{Cambridge, UK}}
\begin{document}\maketitle Text.\end{document}"#,
    );
    let meta = &ieee.paper.meta;
    let names: Vec<(&str, &str, &[usize])> =
        meta.authors.iter().map(|a| (a.name.as_str(), a.email.as_str(), a.affiliations.as_slice())).collect();
    assert_eq!(names, [("Ada Lovelace", "ada@example.org", &[0][..]), ("Charles Babbage", "", &[1][..])]);
    assert_eq!(meta.affiliations, ["Analytical Society, London, UK", "Cambridge, UK"]);

    let by_hand = read(
        r#"\documentclass{article}
\title{T}
\author{Ada Lovelace$^{1,*}$, Charles Babbage$^{2}$ and George Boole$^1$}
\begin{document}\maketitle Text.\end{document}"#,
    );
    let names: Vec<(&str, bool)> =
        by_hand.paper.meta.authors.iter().map(|a| (a.name.as_str(), a.corresponding)).collect();
    assert_eq!(names, [("Ada Lovelace", true), ("Charles Babbage", false), ("George Boole", false)]);
}

#[test]
fn what_is_not_described_is_kept_as_latex() {
    let import = read(
        r#"\documentclass{article}
\usepackage{amsmath,tikz}
\usepackage[margin=2cm]{geometry}
\usetikzlibrary{arrows}
\newtheorem{thm}{Theorem}
\begin{document}
\begin{tikzpicture}
  \draw (0,0) -- (1,1);
\end{tikzpicture}
\begin{verbatim}
x = 1
\end{verbatim}
\begin{thm}[Stokes]
A statement.
\end{thm}
\begin{proof}
Clear.
\end{proof}
\begin{center}
Centred \unknowncommand{text}.
\end{center}
\appendix
\section{More}
\end{document}"#,
    );
    let BlockKind::Raw { typst, latex } = &import.paper.blocks[0].kind else { panic!() };
    assert!(typst.contains("LaTeX: tikzpicture"), "{typst}");
    assert_eq!(latex, "\\begin{tikzpicture}\n  \\draw (0,0) -- (1,1);\n\\end{tikzpicture}");
    let BlockKind::Code { source, language, .. } = &import.paper.blocks[1].kind else { panic!() };
    assert_eq!((source.as_str(), language.as_str()), ("x = 1", ""));
    let rest = written(&Paper { blocks: import.paper.blocks[2..].to_vec(), ..Default::default() });
    assert_eq!(
        rest,
        "::: {.theorem name=Stokes}\nA statement.\n:::\n\n::: {.proof}\nClear.\n:::\n\nCentred text.\n\n# More {.appendix}"
    );
    // The packages the kept LaTeX may need go with the layout, for the export.
    let class = import.paper.layout.latex_class.as_ref().unwrap();
    assert_eq!(
        (class.name.as_str(), class.preamble.as_str()),
        ("article", "\\usepackage{tikz}\n\\usetikzlibrary{arrows}")
    );
    for start in ["environment tikzpicture: kept as LaTeX", "command \\unknowncommand is not known"] {
        assert!(import.warnings.iter().any(|w| w.starts_with(start)), "{start}: {:?}", import.warnings);
    }
}

#[test]
fn the_files_of_a_document_are_read_and_copied() {
    let dir = folder("files");
    std::fs::write(dir.join("intro.tex"), "\\section{Introduction}\nFrom a file~\\cite{knuth1984}. % a comment\n")
        .unwrap();
    std::fs::write(
        dir.join("refs.bib"),
        "@book{knuth1984, author={Knuth, Donald}, title={The TeXbook}, year={1984}}\n",
    )
    .unwrap();
    std::fs::write(dir.join("journal.cls"), "% a class\n").unwrap();
    std::fs::write(
        dir.join("main.tex"),
        r#"\documentclass{article}
\title{Files}
\begin{document}
\maketitle
\input{intro}
\input{missing}
\bibliographystyle{plainnat}
\bibliography{refs}
\end{document}"#,
    )
    .unwrap();
    let out = dir.join("out");
    let import = import_document(&dir.join("main.tex"), &out).unwrap();
    assert_eq!(written(&import.paper), "# Introduction\n\nFrom a file\u{a0}@knuth1984.");
    let bibliography = import.paper.bibliography.as_ref().unwrap();
    assert_eq!((bibliography.file.as_str(), bibliography.style.as_str()), ("refs.bib", "apa"));
    assert!(out.join("typst/refs.bib").is_file() && out.join("latex/journal.cls").is_file());
    let read = markdown::from_markdown(&std::fs::read_to_string(out.join("paper.md")).unwrap()).unwrap();
    assert_eq!(read.meta.title, "Files");
    assert_eq!(read.blocks.len(), 2);
    assert!(import.warnings.iter().any(|w| w.starts_with("missing: the file is not found")));
    // A folder that holds a document is not written over.
    assert!(import_document(&dir.join("main.tex"), &out).unwrap_err().contains("already holds a document"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn references_written_in_the_document_are_kept() {
    let import = body(
        r"As shown \cite{knuth}.
\begin{thebibliography}{9}
\bibitem{knuth} D. Knuth, \emph{The \TeX book}, 1984.
\bibitem[Lamport(1994)]{lamport} L. Lamport, \LaTeX, 1994.
\end{thebibliography}",
    );
    assert_eq!(import.paper.bibliography.as_ref().unwrap().file, "references.bib");
    let (name, text) = &import.written[0];
    assert_eq!(name, "typst/references.bib");
    assert_eq!(
        text,
        "@misc{knuth,\n  note = {D. Knuth, The TeXbook, 1984.},\n}\n\n@misc{lamport,\n  note = {L. Lamport, LaTeX, 1994.},\n}\n\n"
    );
}

#[test]
fn what_is_not_latex_is_refused() {
    assert!(read_latex("Just text.", Path::new(".")).is_err());
}

#[test]
fn tables_of_contents_are_blocks() {
    let import = body("\\tableofcontents\n\\listoffigures\\listoftables\n\\section{Intro}\nText.");
    let kinds: Vec<_> = import
        .paper
        .blocks
        .iter()
        .filter_map(|b| match &b.kind {
            BlockKind::Raw { typst, .. } => deck_core::paper::contents_list(typst).map(|(kind, _)| kind),
            _ => None,
        })
        .collect();
    use deck_core::paper::Contents;
    assert_eq!(kinds, vec![Contents::Sections, Contents::Figures, Contents::Tables]);
}

#[test]
fn links_are_read() {
    let import = body(
        "See \\href{https://x.org/a\\#b\\_c}{the \\emph{guide}}, \\url{https://y.org/p} and \\url{ftp://z.org/f}, \\href{run.pdf}{a file}, \\href{mailto:a@b.org}{mail}.",
    );
    assert_eq!(
        import.paper.blocks[0].text(),
        "See [the guide](https://x.org/a#b_c), https://y.org/p and [ftp://z.org/f](ftp://z.org/f), a file, [mail](mailto:a@b.org)."
    );
}

#[test]
fn page_breaks_are_blocks() {
    let import = body("One.\n\\clearpage\n\\newpage\nTwo \\pagebreak three.\n\\cleardoublepage\nFour.");
    let shown: Vec<String> = import
        .paper
        .blocks
        .iter()
        .map(|b| match &b.kind {
            BlockKind::Raw { typst, .. } if deck_core::paper::is_page_break(typst) => "|".to_string(),
            _ => b.text(),
        })
        .collect();
    // Two breaks in a row make one; \pagebreak is a hint inside the text.
    assert_eq!(shown, ["One.", "|", "Two three.", "|", "Four."]);
}

#[test]
fn character_styles_come_back() {
    let paper = crate::paper_latex::tests::character_styles();
    let tex = crate::paper_latex::main_tex(&paper, &crate::paper_latex::Sources::default()).0;
    let import = read(&tex);
    let back = import.paper.blocks.iter().find_map(|b| match &b.kind {
        BlockKind::Paragraph(p) => Some(p.runs.clone()),
        _ => None,
    });
    assert_eq!(back.unwrap(), paper.blocks[0].runs().unwrap());
    // \underline and \st too.
    let runs = match &body("\\underline{a} \\st{b}").paper.blocks[0].kind {
        BlockKind::Paragraph(p) => p.runs.clone(),
        _ => vec![],
    };
    assert!(runs[0].underline && runs[2].strike, "{runs:?}");
}

#[test]
fn listings_come_with_their_language_caption_and_label() {
    let import = read(
        r#"\documentclass{article}
\usepackage{listings,minted}
\begin{document}
See \ref{lst:solve} and \ref{lst:loop}.
\begin{lstlisting}[language={[Sharp]C}, caption={The \emph{solver}.}, label=lst:solve]
  int x = 1;
\end{lstlisting}
\begin{listing}[htbp]
\begin{minted}[linenos]{python}
for i in range(3):
    print(i)
\end{minted}
\caption{A loop.}\label{lst:loop}
\end{listing}
\begin{lstlisting}
[1, 2]
\end{lstlisting}
\end{document}"#,
    );
    let code: Vec<(String, String, String, String)> = import
        .paper
        .blocks
        .iter()
        .filter_map(|b| match &b.kind {
            BlockKind::Code { source, language, caption, label } => Some((
                source.clone(),
                language.clone(),
                caption.iter().map(|r| r.text.as_str()).collect(),
                label.clone(),
            )),
            _ => None,
        })
        .collect();
    assert_eq!(
        code,
        [
            ("  int x = 1;".into(), "c".into(), "The solver.".into(), "lst:solve".into()),
            ("for i in range(3):\n    print(i)".into(), "python".into(), "A loop.".into(), "lst:loop".into()),
            ("[1, 2]".into(), String::new(), String::new(), String::new()),
        ]
    );
    let BlockKind::Code { caption, .. } = &import.paper.blocks[1].kind else { panic!() };
    assert!(caption[1].italic, "{caption:?}");
}

#[test]
fn listings_come_back() {
    let paper = crate::paper_latex::tests::listings();
    let tex = crate::paper_latex::main_tex(&paper, &crate::paper_latex::Sources::default()).0;
    let back = read(&tex).paper;
    let code = |p: &Paper| -> Vec<BlockKind> {
        p.blocks.iter().filter(|b| matches!(b.kind, BlockKind::Code { .. })).map(|b| b.kind.clone()).collect()
    };
    let mut expected = code(&paper);
    if let BlockKind::Code { source, .. } = &mut expected[0] {
        *source = source.trim_end().to_string();
    }
    assert_eq!(code(&back), expected);
    assert_eq!(back.blocks[0].text(), "The solver is in @lst:solve.");
}

#[test]
fn theorems_come_back() {
    let paper = crate::paper_latex::tests::theorems();
    let tex = crate::paper_latex::main_tex(&paper, &crate::paper_latex::Sources::default()).0;
    let back = read(&tex).paper;
    let kinds = |p: &Paper| -> Vec<BlockKind> { p.blocks.iter().map(|b| b.kind.clone()).collect() };
    assert_eq!(kinds(&back), kinds(&paper));
    // A theorem of several paragraphs stays paragraphs, after its name.
    let import = body("\\begin{theorem}\nOne.\n\nTwo.\n\\end{theorem}");
    assert!(import.paper.blocks.iter().all(|b| matches!(b.kind, BlockKind::Paragraph(_))), "{:?}", import.paper.blocks);
}

#[test]
fn subfigures_are_panels() {
    let panels = |paper: &Paper| -> (Vec<(String, String)>, String, String) {
        let figure = paper.blocks.iter().find(|b| matches!(b.kind, BlockKind::Figure { .. })).expect("a figure");
        let BlockKind::Figure { panels, caption, label, .. } = &figure.kind else { unreachable!() };
        let caption: String = caption.iter().map(|r| r.text.as_str()).collect();
        let panels = panels
            .iter()
            .map(|p| (p.caption.iter().map(|r| r.text.as_str()).collect::<String>(), p.label.clone()))
            .collect();
        (panels, caption, label.clone())
    };
    let expected = (
        vec![("Calm.".to_string(), "fig:calm".to_string()), ("Storm.".to_string(), String::new())],
        "Both.".to_string(),
        "fig:both".to_string(),
    );
    let subcaption = body(
        "\\begin{figure}\n\\centering\n\\begin{subfigure}[b]{0.45\\linewidth}\n\\includegraphics[width=\\linewidth]{a}\n\\caption{Calm.}\\label{fig:calm}\n\\end{subfigure}\\hfill\n\\begin{subfigure}[b]{0.45\\linewidth}\n\\includegraphics{b}\n\\caption{Storm.}\n\\end{subfigure}\n\\caption{Both.}\\label{fig:both}\n\\end{figure}\n\nSee \\ref{fig:calm}.",
    );
    assert_eq!(panels(&subcaption.paper), expected);
    let subfig = body(
        "\\begin{figure}\n\\centering\n\\subfloat[Calm.\\label{fig:calm}]{\\includegraphics{a}}\n\\subfloat[Storm.]{\\includegraphics{b}}\n\\caption{Both.}\n\\label{fig:both}\n\\end{figure}",
    );
    assert_eq!(panels(&subfig.paper), expected);
    // decker's own export comes back.
    let paper = crate::paper_latex::tests::everything("article");
    let mut sources = crate::paper_latex::Sources::default();
    for file in ["assets/tank.png", "assets/plot.svg"] {
        sources.figures.insert(file.into(), Ok(file.into()));
    }
    let tex = crate::paper_latex::main_tex(&paper, &sources).0;
    let back = read(&tex).paper;
    let (panels, caption, label) = panels(&Paper {
        blocks: back
            .blocks
            .into_iter()
            .filter(|b| matches!(&b.kind, BlockKind::Figure { panels, .. } if !panels.is_empty()))
            .collect(),
        ..Paper::default()
    });
    assert_eq!((panels.len(), caption.as_str(), label.as_str()), (2, "Two panels.", "fig:panels"));
}

#[test]
fn index_entries_mark_the_word_before() {
    let read = body("Deep waves\\index{waves} and the \\emph{tide}\\index{tide!spring} rise.\n\n\\printindex");
    let text = written(&read.paper);
    assert!(text.contains("Deep [waves]{index} and the *[tide]{index=\"tide, spring\"}* rise."), "{text}");
    assert!(text.contains("#decker-index()"), "{text}");
}

#[test]
fn tracked_changes_of_the_changes_package_are_kept() {
    let read = read(
        "\\documentclass{article}\n\\usepackage{changes}\n\\definechangesauthor[name={Ana Ruiz}, color=blue]{AR}\n\\begin{document}\nDeep \\added[id=AR]{cold }\\deleted{warm }water \\replaced[id=AR]{rises}{falls}.\n\\end{document}\n",
    );
    let text = written(&read.paper);
    assert_eq!(
        text,
        "Deep [cold ]{insertion author=\"Ana Ruiz\"}[warm ]{deletion}water [falls]{deletion author=\"Ana Ruiz\"}[rises]{insertion author=\"Ana Ruiz\"}."
    );
    let preamble = read.paper.layout.latex_class.as_ref().map(|c| c.preamble.clone()).unwrap_or_default();
    assert!(!preamble.contains("definechangesauthor") && !preamble.contains("changes"), "{preamble}");
}

/// decker's export of tracked changes comes back as it was.
#[test]
fn tracked_changes_come_back_from_the_export() {
    let paper = crate::paper_latex::tests::tracked_changes();
    let (dir, out) = crate::paper_latex::tests::folders("changes-back");
    crate::paper_latex::export_latex(&paper, &dir, &out).unwrap();
    let back = import_document(&out.join("main.tex"), &folder("changes-back-in")).unwrap();
    assert_eq!(back.paper.blocks[0].runs(), paper.blocks[0].runs());
}

#[test]
fn the_page_of_a_package_beside_the_document_is_read() {
    let dir = folder("sty");
    std::fs::write(
        dir.join("preprint.sty"),
        "% arXiv's template\n\\usepackage[verbose=true,letterpaper]{geometry}\n\\AtBeginDocument{%\n  \\newgeometry{textheight=9in, textwidth=6.5in, top=1in, headheight=12pt, headsep=25pt, footskip=30pt}\n}\n",
    )
    .unwrap();
    let source = "\\documentclass{article}\n\\usepackage{preprint}\n\\textheight 1in\n\\begin{document}\nText.\n\\end{document}\n";
    let import = read_latex(source, &dir).unwrap();
    let layout = &import.paper.layout;
    assert!((layout.width - 612.0).abs() < 0.1, "{layout:?} {:?}", import.warnings);
    let text_height = layout.height - layout.margins.top - layout.margins.bottom;
    assert!((text_height - 9.0 * 72.27 * 72.0 / 72.27).abs() < 2.0, "{text_height} {:?}", layout.margins);
    assert!((layout.width - layout.margins.left - layout.margins.right - 6.5 * 72.0).abs() < 2.0);

    // A conference's style: the lengths of the page, two columns.
    std::fs::write(
        dir.join("conf.sty"),
        "\\setlength{\\paperwidth}{21cm}\n\\setlength\\topmargin{-0.5cm}\n\\setlength\\oddsidemargin{0cm}\n\\setlength\\textheight{24.7cm}\n\\setlength\\textwidth{16.0cm}\n\\setlength\\columnsep{0.6cm}\n\\def\\ruler{\\setlength\\textwidth{1cm}}\n\\flushbottom \\twocolumn \\sloppy\n",
    )
    .unwrap();
    let source = "\\documentclass[11pt,a4paper]{article}\n\\usepackage[hyperref]{conf}\n\\begin{document}\nText.\n\\end{document}\n";
    let layout = read_latex(source, &dir).unwrap().paper.layout;
    assert_eq!(layout.columns, 2);
    let cm = 72.0 / 2.54;
    assert!((layout.width - layout.margins.left - layout.margins.right - 16.0 * cm).abs() < 1.0, "{layout:?}");
    assert!((layout.height - layout.margins.top - layout.margins.bottom - 24.7 * cm).abs() < 1.0, "{layout:?}");
    assert!((layout.gutter - 0.6 * cm).abs() < 0.5, "{}", layout.gutter);

    // JHEP's style: plain TeX assignments, relative to the page.
    std::fs::write(
        dir.join("jheppub.sty"),
        "\\textwidth  .84\\paperwidth\n\\setlength\\@tempdima{.84\\paperheight}\n\\divide\\@tempdima\\baselineskip\n\\@tempcnta=\\@tempdima\n\\setlength\\textheight{\\@tempcnta\\baselineskip}\n\\voffset -1in\n\\topmargin   .025\\paperheight\n\\headheight  .01\\paperheight\n\\headsep     .03\\paperheight\n\\hoffset -1in\n\\oddsidemargin .08\\paperwidth\n",
    )
    .unwrap();
    let source = "\\documentclass[letterpaper,11pt]{article}\n\\usepackage{jheppub}\n\\begin{document}\nText.\n\\end{document}\n";
    let layout = read_latex(source, &dir).unwrap().paper.layout;
    assert!((layout.margins.left - 0.08 * 612.0).abs() < 1.0, "{layout:?}");
    assert!((layout.width - layout.margins.left - layout.margins.right - 0.84 * 612.0).abs() < 1.0, "{layout:?}");
    assert!((layout.height - layout.margins.top - layout.margins.bottom - 0.84 * 792.0).abs() < 2.0, "{layout:?}");
}

#[test]
fn commands_of_journal_templates_are_understood() {
    let import = body(
        r"\section{About \texorpdfstring{$\alpha$}{alpha} waves}
\onecolumngrid A\textdagger{} B \boldmath x\unboldmath \twocolumngrid \ding{51}\rlap{y}\bgroup z\egroup",
    );
    assert!(import.warnings.iter().all(|w| !w.contains("not known")), "{:?}", import.warnings);
    assert_eq!(written(&import.paper), "# About $alpha$ waves\n\nA† B x✓yz");
}

#[test]
fn the_page_of_a_class_beside_the_document_is_read() {
    let dir = folder("cls");
    std::fs::write(
        dir.join("journal.cls"),
        r"\NeedsTeXFormat{LaTeX2e}
\ProvidesClass{journal}
\newif\if@twocolumn
\DeclareOption{a4paper}{\setlength\paperheight{297mm}\setlength\paperwidth{210mm}}
\DeclareOption{doublecol}{\@twocolumntrue\let\j@style\doublecol}
\DeclareOption{tight}{\@twocolumnfalse\let\j@style\tight}
\ExecuteOptions{a4paper,tight}
\ProcessOptions
\if@twocolumn
  \setlength\columnsep{6mm}
\else
  \setlength\columnsep{20mm}
\fi
\ifx\j@style\doublecol
  \setlength\textwidth{180mm}
  \setlength\textheight{250mm}
\fi
\ifx\j@style\tight
  \setlength\textwidth{140mm}
  \setlength\textheight{200mm}
\fi
\def\maketitle{\setlength\textwidth{10mm}}
",
    )
    .unwrap();
    let read = |options: &str| {
        let source = format!("\\documentclass[{options}]{{journal}}\n\\begin{{document}}\nText.\n\\end{{document}}\n");
        read_latex(&source, &dir).unwrap().paper.layout
    };
    let mm = 72.0 / 25.4;
    let text_width = |l: &deck_core::paper::Layout| l.width - l.margins.left - l.margins.right;
    // The document's option wins over the class's default of the same kind.
    let double = read("doublecol");
    assert!((double.width - 210.0 * mm).abs() < 0.5, "{double:?}");
    assert_eq!(double.columns, 2);
    assert!((text_width(&double) - 180.0 * mm).abs() < 1.0, "{double:?}");
    assert!((double.gutter - 6.0 * mm).abs() < 0.5, "{}", double.gutter);
    // Without it, the default.
    let tight = read("");
    assert_eq!(tight.columns, 1);
    assert!((text_width(&tight) - 140.0 * mm).abs() < 1.0, "{tight:?}");

    // geometry first, then the class's own lengths, one of them a register
    // of its own: the lengths win, as in LaTeX.
    let dir = folder("cls-geometry");
    std::fs::write(
        dir.join("monthly.cls"),
        r"\ProvidesClass{monthly}
\usepackage[a4paper]{geometry}
\setlength\oddsidemargin{-2.5pc}
\newdimen\m@measure
\m@measure 508pt
\setlength\textwidth{\m@measure}
",
    )
    .unwrap();
    let source = "\\documentclass{monthly}\n\\begin{document}\nText.\n\\end{document}\n";
    let page = read_latex(source, &dir).unwrap().paper.layout;
    assert!((page.margins.left - 42.0).abs() < 0.5, "{page:?}");
    assert!((text_width(&page) - 508.0 * 72.0 / 72.27).abs() < 1.0, "{page:?}");
}

#[test]
fn the_appendices_of_the_appendix_package_are_the_appendix() {
    let import = body("\\section{Main}\nText.\n\\begin{appendices}\n\\section{Data}\nMore.\n\\end{appendices}");
    assert!(import.warnings.iter().all(|w| !w.contains("appendices")), "{:?}", import.warnings);
    assert_eq!(written(&import.paper), "# Main\n\nText.\n\n# Data {.appendix}\n\nMore.");
}

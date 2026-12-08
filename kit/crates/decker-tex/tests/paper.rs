//! A small but realistic paper read end to end: class and packages, a user macro, a
//! title, sections, a figure, an equation, citations and references.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use decker_tex::{find_all, read_document, text_of, Document, Node};

const PAPER: &str = r"\documentclass[a4paper,11pt]{article}
\usepackage[utf8]{inputenc}
\usepackage{amsmath,graphicx}
\usepackage[numbers]{natbib}

% Notation used throughout.
\newcommand{\dd}{\mathrm{d}}
\newcommand{\avg}[1]{\langle #1 \rangle}
\DeclareMathOperator{\Var}{Var}

\title{Fluctuations of a Simple Oscillator}
\author{A. Author\thanks{Observatory of Somewhere.}}

\begin{document}
\maketitle

\begin{abstract}
We compute $\avg{x^2}$ for a damped oscillator.
\end{abstract}

\section{Introduction}
\label{sec:intro}
Oscillators are everywhere~\cite{landau1976,goldstein}. As shown by
\citet[p.~12]{landau1976}, the energy is conserved.

\section{Model}
The equation of motion is
\begin{equation}
  \frac{\dd^2 x}{\dd t^2} + \gamma \frac{\dd x}{\dd t} + \omega^2 x = 0 ,
  \label{eq:motion}
\end{equation}
and its variance $\Var(x) = \avg{x^2} - \avg{x}^2$ is plotted in Fig.~\ref{fig:var}.

\begin{figure}[ht]
  \centering
  \includegraphics[width=\linewidth]{figures/variance.pdf}
  \caption{The variance of $x$ against time.}
  \label{fig:var}
\end{figure}

\bibliographystyle{plainnat}
\bibliography{refs}
\end{document}
";

fn paper() -> Document {
    let document = read_document(PAPER);
    assert!(document.problems.is_empty(), "{:?}", document.problems);
    document
}

fn commands<'a>(nodes: &'a [Node], name: &str) -> Vec<&'a Node> {
    find_all(nodes, &|node| node.is_command(name))
}

#[test]
fn the_paper_has_its_class_and_packages() {
    let document = paper();
    let class = document.class.unwrap();
    assert_eq!((class.name.as_str(), class.options), ("article", vec!["a4paper".to_string(), "11pt".to_string()]));
    let names: Vec<_> = document.packages.iter().map(|package| package.name.as_str()).collect();
    assert_eq!(names, ["inputenc", "amsmath", "graphicx", "natbib"]);
}

#[test]
fn the_preamble_keeps_the_title_and_the_author_and_records_the_macros() {
    let document = paper();
    let title = commands(&document.preamble, "title")[0].as_command().unwrap();
    assert_eq!(title.mandatory_text(0).as_deref(), Some("Fluctuations of a Simple Oscillator"));
    let author = commands(&document.preamble, "author")[0].as_command().unwrap();
    assert!(author.mandatory(0).unwrap().iter().any(|node| node.is_command("thanks")));
    let names: Vec<_> = document.macros.macros().iter().map(|definition| definition.name.clone()).collect();
    assert_eq!(names, ["Var", "avg", "dd"]);
}

#[test]
fn the_body_has_its_sections_in_order_with_their_labels() {
    let document = paper();
    let sections: Vec<_> =
        commands(&document.body, "section").iter().filter_map(|node| node.as_command()?.mandatory_text(0)).collect();
    assert_eq!(sections, ["Introduction", "Model"]);
    let labels: Vec<_> =
        commands(&document.body, "label").iter().filter_map(|node| node.as_command()?.mandatory_text(0)).collect();
    assert_eq!(labels, ["sec:intro", "eq:motion", "fig:var"]);
}

#[test]
fn the_abstract_holds_its_formula_with_the_macro_expanded() {
    let document = paper();
    let summary = document.body.iter().find(|node| node.is_environment("abstract")).unwrap();
    let formula = find_all(std::slice::from_ref(summary), &|node| node.as_math().is_some())[0].as_math().unwrap();
    assert!(formula.body[0].is_command("langle"));
    assert!(formula.body.iter().any(|node| node.is_command("rangle")));
}

#[test]
fn the_citations_keep_their_keys_and_notes() {
    let document = paper();
    let cite = commands(&document.body, "cite")[0].as_command().unwrap();
    assert_eq!(cite.mandatory_text(0).as_deref(), Some("landau1976,goldstein"));
    let citet_node = commands(&document.body, "citet")[0];
    let citet = citet_node.as_command().unwrap();
    assert_eq!(citet.optional_text(0).as_deref(), Some("p.\u{a0}12"));
    assert_eq!(citet_node.span.line(PAPER), 24);
}

#[test]
fn the_equation_is_a_displayed_formula_with_fractions_and_a_label() {
    let document = paper();
    let equation = document.body.iter().find_map(Node::as_math).unwrap();
    assert_eq!(equation.environment(), Some("equation"));
    assert!(equation.display);
    let fractions = commands(&equation.body, "frac");
    assert_eq!(fractions.len(), 2);
    // `\dd` was expanded to `\mathrm{d}` inside the fraction.
    let numerator = fractions[0].as_command().unwrap().mandatory(0).unwrap();
    assert!(numerator[0].is_command("mathrm"));
    assert!(equation.body.iter().any(|node| node.is_command("label")));
}

#[test]
fn the_variance_uses_the_declared_operator() {
    let document = paper();
    let operators = commands(&document.body, "operatorname");
    assert_eq!(operators[0].as_command().unwrap().mandatory_text(0).as_deref(), Some("Var"));
}

#[test]
fn the_figure_has_its_placement_graphic_caption_and_label() {
    let document = paper();
    let figure = document.body.iter().filter_map(Node::as_environment).find(|figure| figure.name == "figure").unwrap();
    assert_eq!(figure.optional_text(0).as_deref(), Some("ht"));
    let graphic = commands(&figure.body, "includegraphics")[0].as_command().unwrap();
    assert_eq!(graphic.mandatory_text(0).as_deref(), Some("figures/variance.pdf"));
    let caption = commands(&figure.body, "caption")[0].as_command().unwrap();
    assert_eq!(caption.mandatory_text(0).as_deref(), Some("The variance of x against time."));
}

#[test]
fn the_bibliography_commands_are_at_the_end_of_the_body() {
    let document = paper();
    let last = document.body.iter().rev().find(|node| node.as_command().is_some()).unwrap();
    assert_eq!(last.as_command().unwrap().mandatory_text(0).as_deref(), Some("refs"));
    assert!(text_of(&document.body).contains("Oscillators are everywhere"));
}

//! Tests of macro definitions and their expansion.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use decker_tex::{read, text_of, Limits, NodeKind, ProblemKind, Reader};

/// The plain text of what a source reads to.
fn plain(source: &str) -> String {
    text_of(&read(source).nodes)
}

#[test]
fn a_newcommand_without_arguments_is_replaced_by_its_body() {
    assert_eq!(plain(r"\newcommand{\us}{United States}The \us."), "The United States.");
}

#[test]
fn arguments_are_put_in_place_of_their_parameters() {
    assert_eq!(plain(r"\newcommand{\pair}[2]{(#1, #2)}\pair{a}{b}"), "(a, b)");
}

#[test]
fn the_first_argument_may_be_optional_with_a_default() {
    let source = r"\newcommand{\vect}[2][n]{#2/#1}\vect{x} \vect[m]{y}";
    assert_eq!(plain(source), "x/n y/m");
}

#[test]
fn expansion_is_recursive() {
    assert_eq!(plain(r"\newcommand{\a}{A\b}\newcommand{\b}{B}\a"), "AB");
    assert_eq!(plain(r"\newcommand{\pair}[2]{(#1,#2)}\pair{a}{\pair{b}{c}}"), "(a,(b,c))");
}

#[test]
fn a_single_character_is_a_whole_argument() {
    assert_eq!(plain(r"\newcommand{\pair}[2]{(#1,#2)}\pair xyz"), "(x,y)z");
}

#[test]
fn renewcommand_replaces_and_providecommand_keeps_what_is_defined() {
    let source = r"\newcommand{\x}{1}\renewcommand{\x}{2}\providecommand{\x}{3}\providecommand{\y}{4}\x\y";
    assert_eq!(plain(source), "24");
}

#[test]
fn a_starred_newcommand_and_an_unbraced_name_are_understood() {
    assert_eq!(plain(r"\newcommand*\x{ok}\x"), "ok");
}

#[test]
fn def_with_undelimited_parameters_is_a_macro() {
    assert_eq!(plain(r"\def\pair#1#2{(#1,#2)}\pair{a}{b}"), "(a,b)");
    assert_eq!(plain(r"\long\def\x{ok}\x"), "ok");
}

#[test]
fn def_with_delimited_parameters_reads_up_to_the_delimiters() {
    assert_eq!(plain(r"\def\upto#1.{[#1]}\upto a b. c"), "[a b] c");
    // A delimiter inside braces does not count; one group alone loses its braces.
    assert_eq!(plain(r"\def\upto#1.{[#1]}\upto a{.}b."), "[a.b]");
    assert_eq!(plain(r"\def\upto#1.{[#1]}\upto{x}."), "[x]");
    // What follows the name, delimiters of several characters, and an undelimited last one.
    assert_eq!(plain(r"\def\pair(#1,#2)#3{#1-#2-#3}\pair(a,bc)d"), "a-bc-d");
    assert_eq!(plain(r"\def\between#1\stop{<#1>}\between x y\stop"), "<x y>");
}

#[test]
fn a_use_that_does_not_match_its_def_is_reported_and_left() {
    let parsed = read(r"\def\pair(#1){#1}\pair x");
    assert_eq!(parsed.problems[0].kind, ProblemKind::MissingArgument);
    assert!(parsed.nodes[0].is_command("pair"));
    let parsed = read(r"\def\upto#1.{[#1]}\upto a");
    assert_eq!(parsed.problems[0].kind, ProblemKind::MissingArgument);
}

#[test]
fn def_with_parameters_out_of_order_is_reported_and_skipped() {
    let parsed = read(r"\def\bad#2{x}\bad");
    assert_eq!(parsed.problems[0].kind, ProblemKind::UnsupportedDefinition);
    assert!(!parsed.macros.contains("bad"));
}

#[test]
fn let_copies_a_macro_as_it_is_now() {
    assert_eq!(plain(r"\newcommand{\a}{old}\let\b\a\renewcommand{\a}{new}\a{} \b"), "new old");
    assert_eq!(plain(r"\newcommand{\a}{x}\let\b=\a\b"), "x");
}

#[test]
fn let_to_a_command_that_is_not_a_macro_keeps_that_command() {
    // The idiom of wrapping a command: without care this would loop for ever.
    let parsed = read(r"\let\oldsection\section\renewcommand{\section}[1]{\oldsection{#1}}\section{Intro}");
    assert!(parsed.problems.is_empty(), "{:?}", parsed.problems);
    let section = parsed.nodes[0].as_command().unwrap();
    assert_eq!(section.name, "section");
    assert_eq!(section.mandatory_text(0).as_deref(), Some("Intro"));
}

#[test]
fn a_math_operator_becomes_operatorname() {
    let parsed = read(r"\DeclareMathOperator{\tr}{tr}\DeclareMathOperator*{\argmax}{arg\,max}$\tr A \argmax$");
    let formula = parsed.nodes[0].as_math().unwrap();
    let trace = formula.body[0].as_command().unwrap();
    assert_eq!(trace.name, "operatorname");
    assert!(!trace.star);
    assert_eq!(trace.mandatory_text(0).as_deref(), Some("tr"));
    let argmax = formula.body.iter().filter_map(|node| node.as_command()).nth(1).unwrap();
    assert!(argmax.star);
}

#[test]
fn a_user_environment_is_expanded_at_begin_and_end() {
    let source = r"\newenvironment{note}[1]{\textbf{#1:} }{ (end)}\begin{note}{Remark}Look.\end{note}";
    assert_eq!(plain(source), "Remark: Look. (end)");
    let parsed = read(source);
    assert!(parsed.macros.environment("note").is_some());
}

#[test]
fn definitions_are_recorded_and_taken_out_of_the_tree() {
    let parsed = read("\\newcommand{\\R}{\\mathbb{R}}\n\\def\\eps{\\varepsilon}\nText.");
    assert_eq!(parsed.macros.macros().len(), 2);
    assert_eq!(text_of(&parsed.nodes).trim(), "Text.");
    assert!(parsed.nodes.iter().all(|node| node.as_command().is_none()));
}

#[test]
fn double_hashes_make_the_parameters_of_an_inner_definition() {
    assert_eq!(plain(r"\newcommand{\make}[1]{\def\inner##1{#1##1}}\make{x}\inner{y}"), "xy");
}

#[test]
fn macros_given_before_reading_are_expanded() {
    let mut reader = Reader::new();
    reader.macros.define("norm", 1, r"\lVert #1\rVert");
    let parsed = reader.read(r"$\norm{v}$");
    let formula = parsed.nodes[0].as_math().unwrap();
    assert!(formula.body[0].is_command("lVert"));
}

#[test]
fn expanded_text_has_the_place_of_the_macro_use() {
    let source = r"\newcommand{\us}{United States}The \us.";
    let parsed = read(source);
    let NodeKind::Text(text) = &parsed.nodes[0].kind else { panic!("{:?}", parsed.nodes) };
    assert_eq!(text, "The United States.");
    assert_eq!(parsed.nodes[0].span.slice(source), r"The \us.");
}

#[test]
fn a_macro_that_calls_itself_stops_at_the_limit_with_a_problem() {
    let parsed = read(r"\def\loop{\loop}\loop after");
    assert_eq!(parsed.problems.len(), 1);
    assert_eq!(parsed.problems[0].kind, ProblemKind::ExpansionLimit);
    assert!(text_of(&parsed.nodes).contains("after"));
}

#[test]
fn a_macro_that_grows_without_end_stops_at_the_limit() {
    let mut reader = Reader::new();
    reader.limits = Limits { expansions: 1_000_000, tokens: 10_000, ..Limits::default() };
    let parsed = reader.read(r"\def\twice{\twice\twice}\twice");
    assert_eq!(parsed.problems[0].kind, ProblemKind::ExpansionLimit);
}

#[test]
fn a_missing_argument_of_a_macro_is_reported() {
    let parsed = read(r"\newcommand{\pair}[2]{(#1,#2)}{\pair{a}}");
    assert_eq!(parsed.problems[0].kind, ProblemKind::MissingArgument);
    assert_eq!(text_of(&parsed.nodes), "(a,)");
}

#[test]
fn a_definition_with_no_name_is_reported() {
    let parsed = read(r"\newcommand{}{x}");
    assert_eq!(parsed.problems[0].kind, ProblemKind::MalformedDefinition);
}

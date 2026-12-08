//! Tests of mistakes in the source: each is reported with its place, and the rest of the
//! tree is still read.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use decker_tex::{read, text_of, Limits, NodeKind, ProblemKind, Reader};

#[test]
fn an_unclosed_brace_is_reported_where_it_is_opened() {
    let source = "First line\n\\textbf{bold and the rest";
    let parsed = read(source);
    assert_eq!(parsed.problems.len(), 1);
    assert_eq!(parsed.problems[0].kind, ProblemKind::UnclosedGroup);
    assert_eq!(parsed.problems[0].line(source), 2);
    assert_eq!(text_of(&parsed.nodes), "First line bold and the rest");
}

#[test]
fn a_closing_brace_too_many_is_reported_and_left_out() {
    let parsed = read("a} b");
    assert_eq!(parsed.problems[0].kind, ProblemKind::UnexpectedClosingBrace);
    assert_eq!(text_of(&parsed.nodes), "a b");
}

#[test]
fn an_end_without_begin_is_reported_and_left_out() {
    let parsed = read("a \\end{itemize} b");
    assert_eq!(parsed.problems[0].kind, ProblemKind::EndWithoutBegin);
    assert!(parsed.problems[0].message.contains("itemize"));
    assert_eq!(text_of(&parsed.nodes), "a b");
}

#[test]
fn an_environment_closed_by_an_outer_end_is_reported_and_the_outer_one_is_whole() {
    let parsed = read("\\begin{figure}\\begin{center}x\\end{figure} after");
    assert_eq!(parsed.problems.len(), 1);
    assert_eq!(parsed.problems[0].kind, ProblemKind::UnclosedEnvironment);
    assert!(parsed.problems[0].message.contains("center"));
    let figure = parsed.nodes[0].as_environment().unwrap();
    assert!(figure.body[0].is_environment("center"));
    assert_eq!(parsed.nodes[1].as_text(), Some(" after"));
}

#[test]
fn a_brace_left_open_in_an_environment_is_closed_at_its_end() {
    let parsed = read("\\begin{abstract}\\emph{open\\end{abstract} after");
    assert_eq!(parsed.problems[0].kind, ProblemKind::UnclosedGroup);
    assert!(parsed.nodes[0].is_environment("abstract"));
    assert_eq!(parsed.nodes[1].as_text(), Some(" after"));
}

#[test]
fn an_inline_formula_left_open_ends_at_the_blank_line() {
    let parsed = read("Cost $x + y.\n\nNext paragraph.");
    assert_eq!(parsed.problems[0].kind, ProblemKind::UnclosedMath);
    assert!(parsed.nodes.iter().any(|node| matches!(node.kind, NodeKind::ParagraphBreak)));
    assert_eq!(parsed.nodes.last().unwrap().as_text(), Some("Next paragraph."));
}

#[test]
fn a_math_close_with_no_formula_is_reported() {
    let parsed = read("a \\] b");
    assert_eq!(parsed.problems[0].kind, ProblemKind::UnexpectedMathClose);
}

#[test]
fn a_missing_mandatory_argument_is_reported() {
    let parsed = read("{\\section}");
    assert_eq!(parsed.problems[0].kind, ProblemKind::MissingArgument);
    let NodeKind::Group(inner) = &parsed.nodes[0].kind else { panic!() };
    assert_eq!(inner[0].as_command().unwrap().mandatory(0), None);
}

#[test]
fn an_unclosed_optional_argument_ends_at_the_blank_line() {
    let parsed = read("\\item[label\n\nNext.");
    assert_eq!(parsed.problems[0].kind, ProblemKind::UnclosedOptionalArgument);
    assert_eq!(parsed.nodes.last().unwrap().as_text(), Some("Next."));
}

#[test]
fn nesting_too_deep_is_reported_once_and_read_flat() {
    let mut reader = Reader::new();
    reader.limits = Limits { nesting: 3, ..Limits::default() };
    let parsed = reader.read("{{{{{{x}}}}}} y");
    assert_eq!(parsed.problems.len(), 1);
    assert_eq!(parsed.problems[0].kind, ProblemKind::NestingLimit);
    assert_eq!(text_of(&parsed.nodes), "x y");
}

#[test]
fn very_deep_nesting_does_not_overflow_the_stack() {
    let source = format!("{}x{}", "{".repeat(100_000), "}".repeat(100_000));
    let parsed = read(&source);
    assert_eq!(text_of(&parsed.nodes), "x");
}

#[test]
fn problems_come_in_the_order_of_the_source() {
    let parsed = read("} a \\end{x} b }");
    let starts: Vec<usize> = parsed.problems.iter().map(|problem| problem.span.start).collect();
    assert_eq!(starts.len(), 3);
    assert!(starts.windows(2).all(|pair| pair[0] <= pair[1]));
}

#[test]
fn every_problem_kind_has_a_code() {
    assert_eq!(ProblemKind::UnclosedGroup.code(), "tex.unclosed-group");
    assert_eq!(ProblemKind::ExpansionLimit.code(), "tex.expansion-limit");
}

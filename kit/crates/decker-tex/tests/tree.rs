//! Tests of the tree: groups, commands and their arguments from the signatures,
//! environments, formulas, scripts and verbatim text.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use decker_tex::{find_all, read, text_of, MathDelimiter, Node, NodeKind, Reader};

/// The nodes of a source, without the text nodes that are only a space.
fn nodes(source: &str) -> Vec<Node> {
    let parsed = read(source);
    assert!(parsed.problems.is_empty(), "{:?}", parsed.problems);
    parsed.nodes.into_iter().filter(|node| node.as_text() != Some(" ")).collect()
}

#[test]
fn text_is_merged_and_runs_of_spaces_are_one_space() {
    let nodes = nodes("Two  words\nand~more");
    assert_eq!(nodes.len(), 1);
    assert_eq!(nodes[0].as_text(), Some("Two words and\u{a0}more"));
}

#[test]
fn a_group_that_is_not_an_argument_stays_a_group() {
    let nodes = nodes(r"{\bf bold} \alpha{x}");
    assert!(matches!(&nodes[0].kind, NodeKind::Group(inner) if inner[0].is_command("bf")));
    assert!(nodes[1].is_command("alpha"));
    assert!(matches!(&nodes[2].kind, NodeKind::Group(_)));
}

#[test]
fn a_section_takes_a_star_an_optional_and_a_mandatory_argument() {
    let nodes = nodes(r"\section*[Short]{A long title}");
    let section = nodes[0].as_command().unwrap();
    assert!(section.star);
    assert_eq!(section.optional_text(0).as_deref(), Some("Short"));
    assert_eq!(section.mandatory_text(0).as_deref(), Some("A long title"));
}

#[test]
fn an_optional_argument_left_out_is_none() {
    let nodes = nodes(r"\section{Intro}");
    let section = nodes[0].as_command().unwrap();
    assert!(!section.star);
    assert_eq!(section.arguments.len(), 2);
    assert_eq!(section.optional(0), None);
}

#[test]
fn natbib_citations_keep_their_two_notes_in_order() {
    let nodes = nodes(r"\citep[see][p.~3]{a,b}");
    let cite = nodes[0].as_command().unwrap();
    assert_eq!(cite.optional_text(0).as_deref(), Some("see"));
    assert_eq!(cite.optional_text(1).as_deref(), Some("p.\u{a0}3"));
    assert_eq!(cite.mandatory_text(0).as_deref(), Some("a,b"));
}

#[test]
fn includegraphics_takes_its_options_and_its_file() {
    let nodes = nodes(r"\includegraphics[width=0.5\linewidth]{fig/plot.pdf}");
    let graphic = nodes[0].as_command().unwrap();
    assert_eq!(graphic.mandatory_text(0).as_deref(), Some("fig/plot.pdf"));
    let options = graphic.optional(0).unwrap();
    assert_eq!(options[0].as_text(), Some("width=0.5"));
    assert!(options[1].is_command("linewidth"));
}

#[test]
fn a_command_not_in_the_table_takes_no_argument() {
    let nodes = nodes(r"\unknown{a}");
    assert!(nodes[0].as_command().unwrap().arguments.is_empty());
    assert!(matches!(nodes[1].kind, NodeKind::Group(_)));
}

#[test]
fn the_caller_can_add_a_signature() {
    let mut reader = Reader::new();
    reader.signatures.add_command("unknown", "m").unwrap();
    let parsed = reader.read(r"\unknown{a}");
    assert_eq!(parsed.nodes.len(), 1);
    assert_eq!(parsed.nodes[0].as_command().unwrap().mandatory_text(0).as_deref(), Some("a"));
}

#[test]
fn a_fraction_takes_two_arguments_braced_or_not() {
    let nodes = nodes(r"$\frac{a+b}{2} + \frac12$");
    let formula = nodes[0].as_math().unwrap();
    let fractions: Vec<_> = formula.body.iter().filter_map(Node::as_command).collect();
    assert_eq!(fractions[0].mandatory_text(0).as_deref(), Some("a+b"));
    assert_eq!(fractions[1].mandatory_text(0).as_deref(), Some("1"));
    assert_eq!(fractions[1].mandatory_text(1).as_deref(), Some("2"));
}

#[test]
fn a_square_root_may_have_an_index() {
    let nodes = nodes(r"\[\sqrt[3]{x}\]");
    let root = nodes[0].as_math().unwrap().body[0].as_command().unwrap();
    assert_eq!(root.optional_text(0).as_deref(), Some("3"));
    assert_eq!(root.mandatory_text(0).as_deref(), Some("x"));
}

#[test]
fn left_and_right_take_their_delimiter() {
    let nodes = nodes(r"$\left\{ x \right.$");
    let body = &nodes[0].as_math().unwrap().body;
    let left = body[0].as_command().unwrap();
    assert!(left.mandatory(0).unwrap()[0].is_command("{"));
    let right = body.iter().find(|node| node.is_command("right")).unwrap().as_command().unwrap();
    assert_eq!(right.mandatory_text(0).as_deref(), Some("."));
}

#[test]
fn scripts_take_one_character_a_group_or_a_command_with_its_arguments() {
    let nodes = nodes(r"$x^23 y_{ij} e^\frac{1}{2}$");
    let body = &nodes[0].as_math().unwrap().body;
    assert!(matches!(&body[1].kind, NodeKind::Superscript(inner) if text_of(inner) == "2"));
    assert_eq!(body[2].as_text(), Some("3 y"));
    assert!(matches!(&body[3].kind, NodeKind::Subscript(inner) if text_of(inner) == "ij"));
    let NodeKind::Superscript(fraction) = &body[5].kind else { panic!("{body:?}") };
    assert_eq!(fraction[0].as_command().unwrap().mandatory_text(1).as_deref(), Some("2"));
}

#[test]
fn the_four_ways_of_writing_a_formula_are_recognised() {
    let nodes = nodes(r"$a$ \(b\) $$c$$ \[d\]");
    let formulas: Vec<_> = nodes.iter().filter_map(Node::as_math).collect();
    let forms: Vec<_> = formulas.iter().map(|math| (math.delimiter.clone(), math.display)).collect();
    assert_eq!(
        forms,
        [
            (MathDelimiter::Dollar, false),
            (MathDelimiter::Parenthesis, false),
            (MathDelimiter::DoubleDollar, true),
            (MathDelimiter::Bracket, true),
        ]
    );
    assert_eq!(formulas[2].body[0].as_text(), Some("c"));
}

#[test]
fn math_environments_are_formulas_with_their_name() {
    let nodes = nodes("\\begin{align*}\n a &= b \\\\\n c &= d\n\\end{align*}");
    let formula = nodes[0].as_math().unwrap();
    assert!(formula.display);
    assert_eq!(formula.environment(), Some("align*"));
    assert_eq!(formula.body.iter().filter(|node| matches!(node.kind, NodeKind::AlignmentTab)).count(), 2);
    assert!(formula.body.iter().any(|node| node.is_command("\\")));
}

#[test]
fn alignat_keeps_its_argument() {
    let nodes = nodes(r"\begin{alignat}{2} a &= b \end{alignat}");
    let formula = nodes[0].as_math().unwrap();
    assert_eq!(decker_tex::text_of(formula.arguments[0].value.as_ref().unwrap()), "2");
}

#[test]
fn text_inside_a_formula_may_hold_a_formula() {
    let nodes = nodes(r"$a \text{if $b$} c$");
    let formula = nodes[0].as_math().unwrap();
    let text = formula.body.iter().find(|node| node.is_command("text")).unwrap().as_command().unwrap();
    assert!(text.mandatory(0).unwrap().iter().any(|node| node.as_math().is_some()));
}

#[test]
fn two_dollars_inside_an_inline_formula_end_it_and_start_another() {
    let nodes = nodes("$a$$b$");
    let formulas: Vec<_> = nodes.iter().filter_map(Node::as_math).collect();
    assert_eq!(formulas.len(), 2);
    assert!(formulas.iter().all(|math| math.delimiter == MathDelimiter::Dollar));
}

#[test]
fn an_environment_has_its_arguments_and_its_body() {
    let nodes = nodes(r"\begin{figure*}[ht]\centering\caption{A plot.}\label{fig:a}\end{figure*}");
    let figure = nodes[0].as_environment().unwrap();
    assert_eq!(figure.name, "figure*");
    assert_eq!(figure.optional_text(0).as_deref(), Some("ht"));
    assert!(figure.body[0].is_command("centering"));
    assert_eq!(figure.body[1].as_command().unwrap().mandatory_text(0).as_deref(), Some("A plot."));
}

#[test]
fn a_list_has_its_items_as_commands_with_an_optional_label() {
    let nodes = nodes("\\begin{description}\\item[One] first \\item second\\end{description}");
    let list = nodes[0].as_environment().unwrap();
    let items: Vec<_> = list.body.iter().filter_map(Node::as_command).collect();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].optional_text(0).as_deref(), Some("One"));
    assert_eq!(items[1].optional(0), None);
}

#[test]
fn a_verbatim_environment_holds_its_raw_text() {
    let nodes = nodes("\\begin{verbatim}\n\\section{no}\n\\end{verbatim}");
    let verbatim = nodes[0].as_environment().unwrap();
    assert_eq!(verbatim.body, [Node::new(NodeKind::Verbatim("\\section{no}".into()), verbatim.body[0].span)]);
}

#[test]
fn verb_is_a_verbatim_node_in_the_text() {
    let nodes = nodes(r"Type \verb|$x$| here.");
    assert!(matches!(&nodes[1].kind, NodeKind::Verbatim(text) if text == "$x$"));
}

#[test]
fn a_blank_line_is_a_paragraph_break_node() {
    let nodes = nodes("One.\n\nTwo.");
    assert!(matches!(nodes[1].kind, NodeKind::ParagraphBreak));
}

#[test]
fn line_breaks_take_an_optional_space() {
    let nodes = nodes(r"a\\[2pt]b\\*c");
    let breaks: Vec<_> = nodes.iter().filter_map(Node::as_command).collect();
    assert_eq!(breaks[0].optional_text(0).as_deref(), Some("2pt"));
    assert!(breaks[1].star);
}

#[test]
fn input_and_include_stay_commands_in_the_tree() {
    let nodes = nodes(r"\input{intro}\include{methods}");
    assert_eq!(nodes[0].as_command().unwrap().mandatory_text(0).as_deref(), Some("intro"));
    assert!(nodes[1].is_command("include"));
}

#[test]
fn every_node_has_the_span_of_its_source() {
    let source = r"See \ref{fig:a} and $x$.";
    let parsed = read(source);
    let spans: Vec<&str> = parsed.nodes.iter().map(|node| node.span.slice(source)).collect();
    assert_eq!(spans, ["See ", r"\ref{fig:a}", " and ", "$x$", "."]);
}

#[test]
fn all_nodes_of_a_kind_can_be_found_at_any_depth() {
    let parsed = read(r"\begin{figure}\caption{A \cite{x}}\end{figure} \cite{y}");
    let citations = find_all(&parsed.nodes, &|node| node.is_command("cite"));
    let keys: Vec<_> = citations.iter().filter_map(|node| node.as_command()?.mandatory_text(0)).collect();
    assert_eq!(keys, ["x", "y"]);
}

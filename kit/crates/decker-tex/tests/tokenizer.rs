//! Tests of the tokenizer: control sequences, comments, spaces and paragraphs, verbatim
//! text, and the places of tokens.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use decker_tex::{tokenize, ProblemKind, Span, TokenKind};

fn kinds(source: &str) -> Vec<TokenKind> {
    tokenize(source, &mut Vec::new()).into_iter().map(|token| token.kind).collect()
}

fn command(name: &str) -> TokenKind {
    TokenKind::Command(name.into())
}

fn text(text: &str) -> TokenKind {
    TokenKind::Text(text.into())
}

#[test]
fn control_words_and_control_symbols_are_commands() {
    assert_eq!(kinds(r"\alpha\\\%\("), [command("alpha"), command("\\"), command("%"), command("(")]);
}

#[test]
fn spaces_after_a_control_word_are_skipped_but_not_after_a_control_symbol() {
    assert_eq!(kinds(r"\LaTeX is"), [command("LaTeX"), text("is")]);
    assert_eq!(kinds(r"\% off"), [command("%"), TokenKind::Space, text("off")]);
}

#[test]
fn at_is_a_letter_in_command_names() {
    assert_eq!(kinds(r"\@title"), [command("@title")]);
}

#[test]
fn special_characters_have_their_own_tokens() {
    assert_eq!(
        kinds("{a}&#1~^_"),
        [
            TokenKind::BeginGroup,
            text("a"),
            TokenKind::EndGroup,
            TokenKind::AlignmentTab,
            TokenKind::Parameter(1),
            TokenKind::Tie,
            TokenKind::Superscript,
            TokenKind::Subscript,
        ]
    );
}

#[test]
fn one_dollar_and_two_dollars_are_different_math_shifts() {
    assert_eq!(kinds("$$x$"), [TokenKind::DisplayMathShift, text("x"), TokenKind::MathShift]);
}

#[test]
fn brackets_are_text_tokens_of_their_own() {
    assert_eq!(kinds("a[b]c"), [text("a"), text("["), text("b"), text("]"), text("c")]);
}

#[test]
fn a_comment_is_dropped_with_its_line_break() {
    assert_eq!(kinds("a% note\nb"), [text("a"), text("b")]);
    assert_eq!(kinds("a % note\n  b"), [text("a"), TokenKind::Space, text("b")]);
}

#[test]
fn an_escaped_percent_is_not_a_comment() {
    assert_eq!(kinds(r"5\% more"), [text("5"), command("%"), TokenKind::Space, text("more")]);
}

#[test]
fn a_blank_line_is_a_paragraph_break_and_a_single_line_break_a_space() {
    assert_eq!(kinds("a\nb"), [text("a"), TokenKind::Space, text("b")]);
    assert_eq!(kinds("a\n  \n\nb"), [text("a"), TokenKind::ParagraphBreak, text("b")]);
}

#[test]
fn a_blank_line_after_a_comment_line_is_still_a_paragraph_break() {
    assert_eq!(kinds("a\n% note\n\nb"), [text("a"), TokenKind::Space, TokenKind::ParagraphBreak, text("b")]);
}

#[test]
fn verb_text_is_taken_raw() {
    assert_eq!(kinds(r"\verb|\x{%}| y"), [TokenKind::Verbatim(r"\x{%}".into()), TokenKind::Space, text("y")]);
    assert_eq!(kinds(r"\verb*+a b+"), [TokenKind::Verbatim("a b".into())]);
}

#[test]
fn an_unclosed_verb_is_reported_and_runs_to_the_end_of_the_line() {
    let mut problems = Vec::new();
    let tokens = tokenize("\\verb|abc\nnext", &mut problems);
    assert_eq!(tokens[0].kind, TokenKind::Verbatim("abc".into()));
    assert_eq!(problems[0].kind, ProblemKind::UnclosedVerbatim);
}

#[test]
fn the_body_of_a_verbatim_environment_is_taken_raw() {
    let tokens = kinds("\\begin{verbatim}\n$x$ % not a comment\n{\n\\end{verbatim}");
    assert_eq!(
        tokens,
        [
            command("begin"),
            TokenKind::BeginGroup,
            text("verbatim"),
            TokenKind::EndGroup,
            TokenKind::Verbatim("$x$ % not a comment\n{".into()),
            command("end"),
            TokenKind::BeginGroup,
            text("verbatim"),
            TokenKind::EndGroup,
        ]
    );
}

#[test]
fn a_listing_keeps_its_options_as_tokens_before_the_raw_body() {
    let tokens = kinds("\\begin{lstlisting}[language=C]\nint x;\n\\end{lstlisting}");
    assert!(tokens.contains(&text("language=C")));
    assert!(tokens.contains(&TokenKind::Verbatim("int x;".into())));
}

#[test]
fn an_unclosed_verbatim_environment_is_reported() {
    let mut problems = Vec::new();
    tokenize("\\begin{verbatim}\nno end", &mut problems);
    assert_eq!(problems[0].kind, ProblemKind::UnclosedVerbatim);
}

#[test]
fn every_token_knows_its_byte_range() {
    let source = "é \\alpha{b}";
    let tokens = tokenize(source, &mut Vec::new());
    let spans: Vec<Span> = tokens.iter().map(|token| token.span).collect();
    assert_eq!(spans[0], Span::new(0, 2));
    assert_eq!(spans[2].slice(source), "\\alpha");
    assert_eq!(spans[4].slice(source), "b");
}

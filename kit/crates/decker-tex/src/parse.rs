//! Building the tree from tokens (after expansion): groups, commands with the arguments
//! their [`Signature`] asks for, environments and formulas.
//!
//! ```text
//! tokens:  \section  *  {  Intro  }  $  x  ^  2  $
//! tree:    Command section (star) [mandatory: Text "Intro"]
//!          Math (inline, $) [Text "x", Superscript [Text "2"]]
//! ```
//!
//! # How
//!
//! A *recursive descent*: reading a group calls the function that reads a list of nodes,
//! which, meeting a group inside, calls itself. The parser keeps a stack of what is open
//! (a group, an environment, a formula, an optional argument), the *frames*. A closing
//! token (`}`, `\end{name}`, `$`, `\)`, `\]`, `]`) is matched against them:
//!
//! - it closes the innermost frame: the list ends there;
//! - it closes a frame further out: the inner one was never closed, which is reported,
//!   and the list ends without taking the token, which the outer frame then takes;
//! - it closes nothing that is open (an `\end` without `\begin`, a `}` too many): it is
//!   reported and skipped.
//!
//! So a mistake is reported where it is and the rest of the tree is still right. Two
//! more rules keep a slip from spreading: a blank line ends a formula opened with `$` or
//! `\(` and an optional argument (TeX refuses a paragraph in either), and frames nested
//! deeper than [`Limits::nesting`](crate::Limits) are not opened, so that the recursion
//! stays shallow.

use crate::expand::split_first_character;
use crate::problem::{Problem, ProblemKind, Span};
use crate::signatures::{ArgumentKind, Signature, Signatures};
use crate::token::{Token, TokenKind};
use crate::tree::{Argument, Command, Environment, Math, MathDelimiter, Node, NodeKind};

/// Builds the tree of a list of tokens.
pub(crate) fn build(
    tokens: Vec<Token>,
    signatures: &Signatures,
    nesting: usize,
    problems: &mut Vec<Problem>,
) -> Vec<Node> {
    let mut parser =
        Parser { tokens, position: 0, signatures, problems, frames: Vec::new(), nesting, flattened: 0, deep: false };
    // At the top level nothing is open, so the list ends only with the tokens.
    parser.sequence().0
}

/// Something open while reading.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Frame {
    /// A group, `{`.
    Group,
    /// An optional argument, `[`.
    Optional,
    /// An environment that is not a formula.
    Environment(String),
    /// A formula.
    Math(MathDelimiter),
}

/// What the token at the current position does to the list being read.
enum Closing {
    /// It closes the innermost frame; the span of the closing tokens.
    Here(Span),
    /// The list ends before it: it closes a frame further out, or a blank line ends a
    /// formula.
    Outer,
    /// It was skipped.
    Skipped,
}

/// The state of the parser.
struct Parser<'a> {
    /// All the tokens.
    tokens: Vec<Token>,
    /// The index of the next token.
    position: usize,
    /// How many arguments commands and environments take.
    signatures: &'a Signatures,
    /// Where problems go.
    problems: &'a mut Vec<Problem>,
    /// What is open, innermost last, with the place where it was opened.
    frames: Vec<(Frame, Span)>,
    /// How many frames may be open at once.
    nesting: usize,
    /// How many groups were not opened for being too deep: their `}` are skipped.
    flattened: usize,
    /// Whether going too deep was reported (once is enough).
    deep: bool,
}

/// What a frame is, for messages.
fn describe(frame: &Frame) -> String {
    match frame {
        Frame::Group => "This `{`".into(),
        Frame::Optional => "This `[`".into(),
        Frame::Environment(name) => format!("This `\\begin{{{name}}}`"),
        Frame::Math(MathDelimiter::Environment(name)) => format!("This `\\begin{{{name}}}`"),
        Frame::Math(delimiter) => format!("This `{}`", opening(delimiter)),
    }
}

/// How a formula is opened, as written.
fn opening(delimiter: &MathDelimiter) -> String {
    match delimiter {
        MathDelimiter::Dollar => "$".into(),
        MathDelimiter::DoubleDollar => "$$".into(),
        MathDelimiter::Parenthesis => "\\(".into(),
        MathDelimiter::Bracket => "\\[".into(),
        MathDelimiter::Environment(name) => format!("\\begin{{{name}}}"),
    }
}

/// The kind of problem for a frame left open.
fn unclosed_kind(frame: &Frame) -> ProblemKind {
    match frame {
        Frame::Group => ProblemKind::UnclosedGroup,
        Frame::Optional => ProblemKind::UnclosedOptionalArgument,
        Frame::Environment(_) | Frame::Math(MathDelimiter::Environment(_)) => ProblemKind::UnclosedEnvironment,
        Frame::Math(_) => ProblemKind::UnclosedMath,
    }
}

/// Where a list of nodes ends: at its closer if it has one, else at its last node, else
/// at `start`.
fn end_of(nodes: &[Node], closer: Option<Span>, start: Span) -> usize {
    closer.map(|span| span.end).or_else(|| nodes.last().map(|node| node.span.end)).unwrap_or(start.end)
}

/// Joins text nodes that follow each other, and makes runs of spaces one space.
fn merge_text(nodes: Vec<Node>) -> Vec<Node> {
    let mut merged: Vec<Node> = Vec::new();
    for node in nodes {
        if let (Some(last), NodeKind::Text(text)) = (merged.last_mut(), &node.kind) {
            if let NodeKind::Text(previous) = &mut last.kind {
                if !(previous.ends_with(' ') && text == " ") {
                    previous.push_str(text);
                }
                last.span = last.span.join(node.span);
                continue;
            }
        }
        merged.push(node);
    }
    merged
}

impl Parser<'_> {
    /// The token at the current position, if any.
    fn current(&self) -> Option<&Token> {
        self.tokens.get(self.position)
    }

    /// The frame innermost, if any.
    fn top(&self) -> Option<&Frame> {
        self.frames.last().map(|(frame, _)| frame)
    }

    /// Reports a problem.
    fn report(&mut self, kind: ProblemKind, span: Span, message: String) {
        self.problems.push(Problem::new(kind, span, message));
    }

    /// Reads nodes up to the closer of the innermost frame. Gives them, and the span of
    /// the closer when there was one.
    fn sequence(&mut self) -> (Vec<Node>, Option<Span>) {
        let mut nodes = Vec::new();
        while self.position < self.tokens.len() {
            match self.closing() {
                Some(Closing::Here(span)) => return (merge_text(nodes), Some(span)),
                Some(Closing::Outer) => return (merge_text(nodes), None),
                Some(Closing::Skipped) => {}
                None => nodes.extend(self.item()),
            }
        }
        if let Some((frame, span)) = self.frames.last().cloned() {
            let message = format!("{} is never closed.", describe(&frame));
            self.report(unclosed_kind(&frame), span, message);
        }
        (merge_text(nodes), None)
    }

    /// What the current token closes, if it closes something; see [`Closing`].
    fn closing(&mut self) -> Option<Closing> {
        let token = self.current()?.clone();
        if token.kind == TokenKind::EndGroup && self.flattened > 0 {
            self.flattened -= 1;
            self.position += 1;
            return Some(Closing::Skipped);
        }
        if let Some(closing) = self.implicit_closing(&token) {
            return Some(closing);
        }
        let (frame, count) = self.closer()?;
        let span = token.span.join(self.tokens[self.position + count - 1].span);
        if self.top() == Some(&frame) {
            self.position += count;
            return Some(Closing::Here(span));
        }
        if let Some((open, open_span)) = self.frames.last().cloned() {
            if self.frames.iter().any(|(outer, _)| *outer == frame) {
                let message = format!("{} is not closed before `{}`.", describe(&open), span_text(&self.tokens, span));
                self.report(unclosed_kind(&open), open_span, message);
                return Some(Closing::Outer);
            }
        }
        let (kind, message) = match &frame {
            Frame::Group => {
                (ProblemKind::UnexpectedClosingBrace, "This `}` closes no `{`: it is left out.".to_string())
            }
            Frame::Environment(name) | Frame::Math(MathDelimiter::Environment(name)) => (
                ProblemKind::EndWithoutBegin,
                format!("This `\\end{{{name}}}` has no `\\begin{{{name}}}` before it: it is left out."),
            ),
            _ => (ProblemKind::UnexpectedMathClose, "This closes no formula: it is left out.".to_string()),
        };
        self.report(kind, span, message);
        self.position += count;
        Some(Closing::Skipped)
    }

    /// The closings that no closer asks for: a blank line in an inline formula or an
    /// optional argument, and `$$` inside `$…$`, which is the end of one formula and the
    /// start of the next.
    fn implicit_closing(&mut self, token: &Token) -> Option<Closing> {
        let top = self.frames.last().cloned();
        match (&token.kind, top) {
            (TokenKind::ParagraphBreak, Some((frame, span)))
                if matches!(
                    frame,
                    Frame::Optional | Frame::Math(MathDelimiter::Dollar | MathDelimiter::Parenthesis)
                ) =>
            {
                let message = format!("{} is not closed before the blank line.", describe(&frame));
                self.report(unclosed_kind(&frame), span, message);
                Some(Closing::Outer)
            }
            (TokenKind::DisplayMathShift, Some((Frame::Math(MathDelimiter::Dollar), _))) => {
                let middle = token.span.start + 1;
                self.tokens[self.position] = Token::new(TokenKind::MathShift, Span::new(middle, token.span.end));
                Some(Closing::Here(Span::new(token.span.start, middle)))
            }
            _ => None,
        }
    }

    /// The frame the current token would close, and how many tokens the closer takes.
    fn closer(&self) -> Option<(Frame, usize)> {
        let token = self.current()?;
        let top = self.top();
        match &token.kind {
            TokenKind::EndGroup => Some((Frame::Group, 1)),
            TokenKind::Text(text) if text == "]" && top == Some(&Frame::Optional) => Some((Frame::Optional, 1)),
            TokenKind::MathShift if top == Some(&Frame::Math(MathDelimiter::Dollar)) => {
                Some((Frame::Math(MathDelimiter::Dollar), 1))
            }
            TokenKind::DisplayMathShift if top == Some(&Frame::Math(MathDelimiter::DoubleDollar)) => {
                Some((Frame::Math(MathDelimiter::DoubleDollar), 1))
            }
            TokenKind::Command(name) if name == ")" => Some((Frame::Math(MathDelimiter::Parenthesis), 1)),
            TokenKind::Command(name) if name == "]" => Some((Frame::Math(MathDelimiter::Bracket), 1)),
            TokenKind::Command(name) if name == "end" => {
                let (name, count) = self.name_at(self.position + 1)?;
                let frame = match self.signatures.math_environment(&name) {
                    Some(_) => Frame::Math(MathDelimiter::Environment(name)),
                    None => Frame::Environment(name),
                };
                Some((frame, count + 1))
            }
            _ => None,
        }
    }

    /// The name in braces at `index` (`{figure}`), and how many tokens it takes.
    fn name_at(&self, index: usize) -> Option<(String, usize)> {
        if self.tokens.get(index)?.kind != TokenKind::BeginGroup {
            return None;
        }
        let mut name = String::new();
        for (offset, token) in self.tokens.get(index + 1..)?.iter().enumerate() {
            match &token.kind {
                TokenKind::Text(text) => name.push_str(text),
                TokenKind::EndGroup if !name.is_empty() => return Some((name, offset + 2)),
                _ => return None,
            }
        }
        None
    }

    /// Reads one node at the current position (`None` when nothing is left in the tree).
    fn item(&mut self) -> Option<Node> {
        let token = self.current()?.clone();
        self.position += 1;
        let span = token.span;
        let kind = match token.kind {
            TokenKind::Text(text) => NodeKind::Text(text),
            TokenKind::Space => NodeKind::Text(" ".into()),
            TokenKind::Tie => NodeKind::Text("\u{a0}".into()),
            TokenKind::Parameter(0) => NodeKind::Text("#".into()),
            TokenKind::Parameter(number) => NodeKind::Text(format!("#{number}")),
            TokenKind::ParagraphBreak => NodeKind::ParagraphBreak,
            TokenKind::AlignmentTab => NodeKind::AlignmentTab,
            TokenKind::Verbatim(text) => NodeKind::Verbatim(text),
            // Every `}` is a closer, handled before an item is read.
            TokenKind::EndGroup => return None,
            TokenKind::BeginGroup => {
                return self.group(span).map(|(nodes, span)| Node::new(NodeKind::Group(nodes), span))
            }
            TokenKind::MathShift => return Some(self.math(MathDelimiter::Dollar, false, span)),
            TokenKind::DisplayMathShift => return Some(self.math(MathDelimiter::DoubleDollar, true, span)),
            TokenKind::Superscript => NodeKind::Superscript(self.script(span)),
            TokenKind::Subscript => NodeKind::Subscript(self.script(span)),
            TokenKind::Command(name) => return Some(self.command(name, span)),
        };
        let span = match &kind {
            NodeKind::Superscript(nodes) | NodeKind::Subscript(nodes) => {
                Span::new(span.start, end_of(nodes, None, span))
            }
            _ => span,
        };
        Some(Node::new(kind, span))
    }

    /// Opens a frame and reads its list. `None` when frames are already nested too deep:
    /// the frame is not opened, which is reported once.
    fn open(&mut self, frame: Frame, span: Span) -> Option<(Vec<Node>, Option<Span>)> {
        if self.frames.len() >= self.nesting {
            if !self.deep {
                self.deep = true;
                let message = format!(
                    "Groups, environments and formulas are nested more than {} deep here; the deeper ones are read flat.",
                    self.nesting
                );
                self.report(ProblemKind::NestingLimit, span, message);
            }
            return None;
        }
        self.frames.push((frame, span));
        let result = self.sequence();
        self.frames.pop();
        Some(result)
    }

    /// A group, its `{` just read at `span`: its nodes and its whole span. `None` when
    /// it is too deep to open (its content then follows flat).
    fn group(&mut self, span: Span) -> Option<(Vec<Node>, Span)> {
        let Some((nodes, closer)) = self.open(Frame::Group, span) else {
            self.flattened += 1;
            return None;
        };
        let end = end_of(&nodes, closer, span);
        Some((nodes, Span::new(span.start, end)))
    }

    /// A formula, its opening just read at `span`.
    fn math(&mut self, delimiter: MathDelimiter, display: bool, span: Span) -> Node {
        let Some((body, closer)) = self.open(Frame::Math(delimiter.clone()), span) else {
            return Node::new(NodeKind::Text(opening(&delimiter)), span);
        };
        let span = Span::new(span.start, end_of(&body, closer, span));
        Node::new(NodeKind::Math(Math { display, delimiter, arguments: Vec::new(), body }), span)
    }
}

/// The source of the tokens of a span, rebuilt from the tokens (the parser does not keep
/// the source): used to quote a closer in a message.
fn span_text(tokens: &[Token], span: Span) -> String {
    let mut text = String::new();
    for token in tokens.iter().filter(|token| token.span.start >= span.start && token.span.end <= span.end) {
        match &token.kind {
            TokenKind::Command(name) => {
                text.push('\\');
                text.push_str(name);
            }
            TokenKind::BeginGroup => text.push('{'),
            TokenKind::EndGroup => text.push('}'),
            TokenKind::Text(own) => text.push_str(own),
            TokenKind::MathShift => text.push('$'),
            TokenKind::DisplayMathShift => text.push_str("$$"),
            _ => {}
        }
    }
    text
}

/// Splits the text token at `position` in its first character and the rest, leaving the
/// rest in its place; gives the first character's token.
fn take_character(tokens: &mut [Token], position: &mut usize) -> Token {
    let (first, rest) = split_first_character(tokens[*position].clone());
    match rest {
        Some(rest) => tokens[*position] = rest,
        None => *position += 1,
    }
    first
}

/// What the argument reader does with a command met where an argument is expected.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Unit {
    /// Takes the command alone, as TeX does for an argument (`\frac\alpha2`).
    Alone,
    /// Takes the command with its own arguments, as a reader of `x^\frac{1}{2}` expects.
    WithArguments,
}

impl Parser<'_> {
    /// A command, its name just read at `span`, with its arguments.
    fn command(&mut self, name: String, span: Span) -> Node {
        match name.as_str() {
            "begin" => return self.environment(span),
            "(" => return self.math(MathDelimiter::Parenthesis, false, span),
            "[" => return self.math(MathDelimiter::Bracket, true, span),
            _ => {}
        }
        let signature = self.signatures.command(&name).cloned().unwrap_or_default();
        let (star, arguments, end) = self.arguments(&signature, &name, span);
        Node::new(NodeKind::Command(Command { name, star, arguments }), Span::new(span.start, end))
    }

    /// `\begin{name}`, `\begin` just read at `span`: an environment, or a formula.
    fn environment(&mut self, span: Span) -> Node {
        let Some((name, count)) = self.name_at(self.position) else {
            let message = "`\\begin` is not followed by the name of an environment in braces.".to_string();
            self.report(ProblemKind::MissingArgument, span, message);
            return Node::new(
                NodeKind::Command(Command { name: "begin".into(), star: false, arguments: Vec::new() }),
                span,
            );
        };
        self.position += count;
        let signature = self.signatures.environment(&name).cloned().unwrap_or_default();
        let (_, arguments, _) = self.arguments(&signature, &name, span);
        let math = self.signatures.math_environment(&name);
        let frame = match math {
            Some(_) => Frame::Math(MathDelimiter::Environment(name.clone())),
            None => Frame::Environment(name.clone()),
        };
        let Some((body, closer)) = self.open(frame, span) else {
            return Node::new(NodeKind::Command(Command { name: "begin".into(), star: false, arguments }), span);
        };
        let span = Span::new(span.start, end_of(&body, closer, span));
        let kind = match math {
            Some(display) => {
                NodeKind::Math(Math { display, delimiter: MathDelimiter::Environment(name), arguments, body })
            }
            None => NodeKind::Environment(Environment { name, arguments, body }),
        };
        Node::new(kind, span)
    }

    /// The star and the arguments of a signature, and where the last one ends.
    fn arguments(&mut self, signature: &Signature, name: &str, span: Span) -> (bool, Vec<Argument>, usize) {
        let mut end = span.end;
        let star = signature.star && self.current().is_some_and(starts_star);
        if star {
            end = take_character(&mut self.tokens, &mut self.position).span.end;
        }
        let mut arguments = Vec::new();
        for kind in &signature.arguments {
            let argument = match kind {
                ArgumentKind::Optional => self.optional(end),
                ArgumentKind::Mandatory => self.mandatory(name, end),
                ArgumentKind::Braced => self.braced(end),
            };
            if argument.value.is_some() {
                end = argument.span.end;
            }
            arguments.push(argument);
        }
        (star, arguments, end)
    }

    /// An optional argument, if a `[` comes next.
    fn optional(&mut self, at: usize) -> Argument {
        let absent = Argument { kind: ArgumentKind::Optional, value: None, span: Span::new(at, at) };
        let Some(open) = self.current().filter(|token| token.is_text("[")).map(|token| token.span) else {
            return absent;
        };
        self.position += 1;
        let Some((nodes, closer)) = self.open(Frame::Optional, open) else {
            self.position -= 1;
            return absent;
        };
        let span = Span::new(open.start, end_of(&nodes, closer, open));
        Argument { kind: ArgumentKind::Optional, value: Some(nodes), span }
    }

    /// A group, if one comes next: after spaces, never after a blank line.
    fn braced(&mut self, at: usize) -> Argument {
        let start = self.position;
        while self.current().is_some_and(|token| token.kind == TokenKind::Space) {
            self.position += 1;
        }
        let given = self.current().is_some_and(|token| token.kind == TokenKind::BeginGroup);
        if let Some((nodes, span)) = given.then(|| self.unit(Unit::Alone)).flatten() {
            return Argument { kind: ArgumentKind::Braced, value: Some(nodes), span };
        }
        self.position = start;
        Argument { kind: ArgumentKind::Braced, value: None, span: Span::new(at, at) }
    }

    /// A mandatory argument; reported when missing.
    fn mandatory(&mut self, name: &str, at: usize) -> Argument {
        match self.unit(Unit::Alone) {
            Some((nodes, span)) => Argument { kind: ArgumentKind::Mandatory, value: Some(nodes), span },
            None => {
                let message = format!("`\\{name}` needs an argument here, and has none.");
                self.report(ProblemKind::MissingArgument, Span::new(at, at), message);
                Argument { kind: ArgumentKind::Mandatory, value: None, span: Span::new(at, at) }
            }
        }
    }

    /// What `^` or `_`, just read at `span`, applies to.
    fn script(&mut self, span: Span) -> Vec<Node> {
        if let Some((nodes, _)) = self.unit(Unit::WithArguments) {
            return nodes;
        }
        let message = "This `^` or `_` has nothing after it to raise or lower.".to_string();
        self.report(ProblemKind::MissingArgument, span, message);
        Vec::new()
    }

    /// One argument in TeX's sense, after spaces: the content of a group, one character,
    /// or one command. `None`, with nothing read, when none comes.
    fn unit(&mut self, unit: Unit) -> Option<(Vec<Node>, Span)> {
        let start = self.position;
        while self.current().is_some_and(|token| token.kind == TokenKind::Space) {
            self.position += 1;
        }
        let Some(token) = self.current().cloned() else {
            self.position = start;
            return None;
        };
        match token.kind {
            TokenKind::BeginGroup => {
                self.position += 1;
                // A group too deep to open gives an empty argument; its content follows.
                Some(self.group(token.span).unwrap_or((Vec::new(), token.span)))
            }
            TokenKind::Text(_) => {
                let first = take_character(&mut self.tokens, &mut self.position);
                let span = first.span;
                Some((vec![Node::new(NodeKind::Text(first_text(&first)), span)], span))
            }
            TokenKind::Command(name) if unit == Unit::WithArguments => {
                self.position += 1;
                let node = self.command(name, token.span);
                let span = node.span;
                Some((vec![node], span))
            }
            TokenKind::Command(name) => {
                self.position += 1;
                let command = Command { name, star: false, arguments: Vec::new() };
                Some((vec![Node::new(NodeKind::Command(command), token.span)], token.span))
            }
            TokenKind::Tie => {
                self.position += 1;
                Some((vec![Node::new(NodeKind::Text("\u{a0}".into()), token.span)], token.span))
            }
            _ => {
                self.position = start;
                None
            }
        }
    }
}

/// Whether a token is text that starts with a star.
fn starts_star(token: &Token) -> bool {
    matches!(&token.kind, TokenKind::Text(text) if text.starts_with('*'))
}

/// The text of a text token.
fn first_text(token: &Token) -> String {
    match &token.kind {
        TokenKind::Text(text) => text.clone(),
        _ => String::new(),
    }
}

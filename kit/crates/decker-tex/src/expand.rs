//! Macro expansion: the uses of the document's macros replaced by their bodies, and the
//! definitions taken out of the tokens and recorded in the [`MacroTable`].
//!
//! It works on tokens, between the tokenizer and the tree. Tokens are read one by one.
//! A definition (`\newcommand`, `\def`, …, read by the `define` module) goes into the
//! table and leaves no token behind. The use of a macro is replaced by its body, with the
//! arguments put in place of `#1`, `#2`, …, and the result is read again, so that macros
//! used in the body are expanded too: that is the "recursive" in recursive expansion.
//! Every other token goes through unchanged.
//!
//! ```text
//! \newcommand{\pair}[2]{(#1, #2)} \pair{a}{\pair{b}{c}}
//!   gives the tokens of
//!  (a, (b, c))
//! ```
//!
//! # Why expansion is bounded
//!
//! A macro may use itself: `\def\loop{\loop}` never ends in TeX either, and
//! `\def\twice{\twice\twice}` doubles at each step. TeX would run until it runs out of
//! memory; a word processor must not hang on a mistyped preamble. So the expansion counts
//! how many macros it has replaced, how many tokens they gave and how many wait to be read, and when one
//! goes over its [`Limits`] it reports [`ProblemKind::ExpansionLimit`] and stops
//! expanding: what is left goes into the tree as it is.

use crate::kept::{Kept, Modes};
use crate::macros::{Macro, MacroTable};
use crate::problem::{Problem, ProblemKind, Span};
use crate::signatures::Signatures;
use crate::token::{Token, TokenKind};

/// How far reading goes before it gives up on a part of the source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// How many uses of macros may be expanded in one reading.
    pub expansions: usize,
    /// How many tokens may wait to be read at once (expansions growing without end).
    pub tokens: usize,
    /// How many tokens the bodies of the macros may give in all, besides twenty for each token of the source:
    /// what reads them after takes longer than the expansion.
    pub given: usize,
    /// How deeply groups, environments and formulas may nest in the tree.
    pub nesting: usize,
}

/// Limits that no real paper reaches.
impl Default for Limits {
    fn default() -> Limits {
        Limits { expansions: 100_000, tokens: 1_000_000, given: 200_000, nesting: 100 }
    }
}

/// Expands the macros of `table` in `tokens`, and those the tokens define (which are
/// added to `table`). Problems are added to `problems`.
///
/// ```
/// use decker_tex::{expand, tokenize, Limits, MacroTable, TokenKind};
///
/// let mut problems = Vec::new();
/// let mut table = MacroTable::new();
/// let tokens = tokenize("\\newcommand{\\twice}[1]{#1#1}\\twice{a}", &mut problems);
/// let tokens = expand(tokens, &mut table, &Limits::default(), &mut problems);
/// let kinds: Vec<TokenKind> = tokens.into_iter().map(|token| token.kind).collect();
/// assert_eq!(kinds, [TokenKind::Text("a".into()), TokenKind::Text("a".into())]);
/// assert!(table.contains("twice"));
/// ```
pub fn expand(tokens: Vec<Token>, table: &mut MacroTable, limits: &Limits, problems: &mut Vec<Problem>) -> Vec<Token> {
    expand_keeping(tokens, table, limits, (&Kept::new(), &Signatures::empty()), problems)
}

/// As [`expand`], but the macros of `kept` stay in formulas (see `kept.rs`); the signatures say
/// which environments are formulas.
pub(crate) fn expand_keeping(
    tokens: Vec<Token>,
    table: &mut MacroTable,
    limits: &Limits,
    (kept, signatures): (&Kept, &Signatures),
    problems: &mut Vec<Problem>,
) -> Vec<Token> {
    // The tokens to read are kept in reverse order, so that taking the next one
    // (`pop`) and putting an expansion back in front (`extend` of its reverse) are both
    // cheap operations at the end of the list.
    let pending: Vec<Token> = tokens.into_iter().rev().collect();
    let most_given = limits.given.saturating_add(pending.len().saturating_mul(20));
    let mut expander = Expander {
        pending,
        output: Vec::new(),
        table,
        kept,
        signatures,
        modes: Modes::default(),
        limits: *limits,
        problems,
        expansions: 0,
        given: 0,
        most_given,
        stopped: false,
    };
    expander.run();
    expander.output
}

/// The state of the expansion.
pub(crate) struct Expander<'a> {
    /// The tokens still to read, the next one last.
    pub(crate) pending: Vec<Token>,
    /// The tokens read, expanded.
    pub(crate) output: Vec<Token>,
    /// The macros known.
    pub(crate) table: &'a mut MacroTable,
    /// The macros that stay in formulas.
    kept: &'a Kept,
    /// Which environments are formulas.
    signatures: &'a Signatures,
    /// Whether the token being read is in a formula.
    modes: Modes,
    /// The bounds of the expansion.
    limits: Limits,
    /// Where problems go.
    pub(crate) problems: &'a mut Vec<Problem>,
    /// How many uses of macros were expanded.
    expansions: usize,
    /// How many tokens the bodies of the macros gave.
    given: usize,
    /// How many they may give.
    most_given: usize,
    /// Whether a limit was reached: macros are no longer expanded.
    stopped: bool,
}

impl Expander<'_> {
    /// Reads all the tokens.
    fn run(&mut self) {
        while let Some(token) = self.pending.pop() {
            let TokenKind::Command(name) = &token.kind else {
                self.put(token);
                continue;
            };
            let name = name.clone();
            if self.definition(&name, &token) {
                continue;
            }
            if name == "begin" || name == "end" {
                if self.environment(name == "begin", &token) {
                    continue;
                }
                if let Some((environment, _)) = self.peek_name() {
                    self.modes.environment(name == "begin", &environment, self.signatures);
                }
            }
            if self.keep(&name, &token) {
                continue;
            }
            // `.cloned()` copies the definition out of the table, so that the table may be
            // changed while it is used (a macro may define another).
            match self.table.get(&name).cloned() {
                Some(definition) if !self.limit_reached(token.span) => self.use_macro(&definition, &token),
                _ => self.put(token),
            }
        }
    }

    /// Lets a token out.
    fn put(&mut self, token: Token) {
        self.modes.note(&token);
        self.output.push(token);
    }

    /// Lets the use of a macro out as it is when it is one to keep, in a formula. Whether it did.
    fn keep(&mut self, name: &str, token: &Token) -> bool {
        let Some(anywhere) = self.kept.get(name).filter(|_| self.table.contains(name)) else { return false };
        if self.modes.in_formula() {
            self.put(token.clone());
        } else if *anywhere {
            let with = |kind| Token::new(kind, token.span);
            let name = TokenKind::Command(name.to_string());
            // Straight out: read again, it would be put in `\ensuremath` for ever.
            for kind in [TokenKind::Command("ensuremath".into()), TokenKind::BeginGroup, name, TokenKind::EndGroup] {
                self.put(with(kind));
            }
        } else {
            return false;
        }
        true
    }

    /// Counts one expansion; whether a limit is (or was already) reached. The first time,
    /// the problem is reported.
    fn limit_reached(&mut self, span: Span) -> bool {
        if self.stopped {
            return true;
        }
        self.expansions += 1;
        if self.expansions <= self.limits.expansions
            && self.pending.len() <= self.limits.tokens
            && self.given <= self.most_given
        {
            return false;
        }
        self.stopped = true;
        let message = "Macro expansion stopped here: a macro seems to call itself endlessly. The rest of the text \
         is read without expanding macros.";
        self.problems.push(Problem::new(ProblemKind::ExpansionLimit, span, message));
        true
    }

    /// Replaces the use of a macro, whose name `call` was just read, by its body.
    fn use_macro(&mut self, definition: &Macro, call: &Token) {
        let read = if definition.delimiters.is_empty() {
            Some(self.read_arguments(definition.parameters, definition.default.as_ref(), &definition.name, call.span))
        } else {
            self.read_delimited(definition, call.span)
        };
        // A use that does not match its `\def` is left as it is.
        let Some((arguments, end)) = read else {
            self.output.push(call.clone());
            return;
        };
        let span = Span::new(call.span.start, end);
        let body = substitute(&definition.body, &arguments, span);
        self.given += body.len();
        if definition.rescan {
            self.pending.extend(body.into_iter().rev());
        } else {
            self.output.extend(body);
        }
    }

    /// Replaces `\begin{name}` or `\end{name}` of an environment of the table. Whether it
    /// did: not for other environments.
    fn environment(&mut self, begin: bool, token: &Token) -> bool {
        let Some((name, count)) = self.peek_name() else { return false };
        let Some(definition) = self.table.environment(&name).cloned() else { return false };
        if self.limit_reached(token.span) {
            return false;
        }
        let name_tokens = self.pending.split_off(self.pending.len() - count);
        let mut span = token.span;
        if let Some(first) = name_tokens.first() {
            span = span.join(first.span);
        }
        let body = if begin {
            let (arguments, end) = self.read_arguments(definition.parameters, definition.default.as_ref(), &name, span);
            substitute(&definition.begin, &arguments, Span::new(span.start, end))
        } else {
            substitute(&definition.end, &[], span)
        };
        self.given += body.len();
        self.pending.extend(body.into_iter().rev());
        true
    }

    /// The name in braces that comes next (`{proof}`), and how many tokens it takes.
    fn peek_name(&self) -> Option<(String, usize)> {
        let mut name = String::new();
        let mut tokens = self.pending.iter().rev();
        if tokens.next()?.kind != TokenKind::BeginGroup {
            return None;
        }
        for (index, token) in tokens.enumerate() {
            match &token.kind {
                TokenKind::Text(text) => name.push_str(text),
                TokenKind::EndGroup => return Some((name, index + 2)),
                _ => return None,
            }
        }
        None
    }

    /// Reads the arguments of a macro or an environment: `parameters` of them, the first
    /// optional when it has a default. Gives them and where the last one ends (or `span`'s
    /// end when there are none).
    fn read_arguments(
        &mut self,
        parameters: usize,
        default: Option<&Vec<Token>>,
        name: &str,
        span: Span,
    ) -> (Vec<Vec<Token>>, usize) {
        let mut arguments = Vec::new();
        let mut end = span.end;
        if let Some(default) = default.filter(|_| parameters > 0) {
            match self.read_optional() {
                Some((tokens, place)) => {
                    arguments.push(tokens);
                    end = place.end;
                }
                None => arguments.push(default.clone()),
            }
        }
        while arguments.len() < parameters {
            match self.read_argument() {
                Some((tokens, place)) => {
                    arguments.push(tokens);
                    end = place.end;
                }
                None => {
                    let message = format!("`\\{name}` needs {parameters} arguments; one is missing.");
                    self.problems.push(Problem::new(ProblemKind::MissingArgument, Span::new(span.start, end), message));
                    arguments.push(Vec::new());
                }
            }
        }
        (arguments, end)
    }

    /// The next token, without taking it.
    pub(crate) fn peek(&self) -> Option<&Token> {
        self.pending.last()
    }

    /// Skips spaces (not paragraph breaks).
    pub(crate) fn skip_spaces(&mut self) {
        while self.peek().is_some_and(|token| token.kind == TokenKind::Space) {
            self.pending.pop();
        }
    }

    /// Takes the first character of the next token when it is text, leaving the rest:
    /// one character is a whole argument in TeX (`\frac12`).
    pub(crate) fn take_character(&mut self) -> Option<Token> {
        let token = self.pending.pop()?;
        let (first, rest) = split_first_character(token);
        if let Some(rest) = rest {
            self.pending.push(rest);
        }
        Some(first)
    }

    /// Takes a `*` that comes next, if there is one.
    pub(crate) fn take_star(&mut self) -> bool {
        let star = matches!(self.peek(), Some(Token { kind: TokenKind::Text(text), .. }) if text.starts_with('*'));
        if star {
            self.take_character();
        }
        star
    }

    /// Reads one argument: a group, without its braces, or else one character or one
    /// token. `None` when there is none (the end of a group, or of the text).
    pub(crate) fn read_argument(&mut self) -> Option<(Vec<Token>, Span)> {
        self.skip_spaces();
        let token = self.peek()?;
        match &token.kind {
            TokenKind::EndGroup | TokenKind::ParagraphBreak => None,
            TokenKind::BeginGroup => Some(self.read_group()),
            TokenKind::Text(_) => self.take_character().map(|token| (vec![token.clone()], token.span)),
            _ => self.pending.pop().map(|token| (vec![token.clone()], token.span)),
        }
    }

    /// Reads a group, the next token being its `{`: its tokens without the braces.
    pub(crate) fn read_group(&mut self) -> (Vec<Token>, Span) {
        let mut span = self.peek().map(|token| token.span).unwrap_or_default();
        self.pending.pop();
        let mut tokens = Vec::new();
        let mut depth = 0_usize;
        while let Some(token) = self.pending.pop() {
            span = span.join(token.span);
            match token.kind {
                TokenKind::BeginGroup => depth += 1,
                TokenKind::EndGroup if depth == 0 => return (tokens, span),
                TokenKind::EndGroup => depth -= 1,
                _ => {}
            }
            tokens.push(token);
        }
        let message = "This `{` is never closed: the argument runs to the end of the text.";
        self.problems.push(Problem::new(ProblemKind::UnclosedGroup, Span::new(span.start, span.start + 1), message));
        (tokens, span)
    }

    /// Reads an optional argument in brackets, if one comes next: its tokens without the
    /// brackets. As in LaTeX, the first `]` outside braces closes it.
    pub(crate) fn read_optional(&mut self) -> Option<(Vec<Token>, Span)> {
        if !self.peek().is_some_and(|token| token.is_text("[")) {
            return None;
        }
        let close = self.closing_bracket()?;
        let mut tokens = self.pending.split_off(close);
        tokens.reverse();
        let span = tokens.first()?.span.join(tokens.last()?.span);
        Some((tokens[1..tokens.len() - 1].to_vec(), span))
    }

    /// Where in `pending` the `]` is that closes the `[` coming next. The search stops at
    /// the end of the group the bracket is in, and at a paragraph break.
    fn closing_bracket(&self) -> Option<usize> {
        let mut depth = 0_usize;
        // From the token after the `[` (the end of the list is the next token) backwards.
        for index in (0..self.pending.len().saturating_sub(1)).rev() {
            let token = &self.pending[index];
            match token.kind {
                TokenKind::BeginGroup => depth += 1,
                TokenKind::EndGroup | TokenKind::ParagraphBreak if depth == 0 => return None,
                TokenKind::EndGroup => depth -= 1,
                _ if depth == 0 && token.is_text("]") => return Some(index),
                _ => {}
            }
        }
        None
    }
}

/// Splits a text token into its first character and the rest, if any; other tokens are
/// given back whole.
pub(crate) fn split_first_character(token: Token) -> (Token, Option<Token>) {
    let TokenKind::Text(text) = &token.kind else { return (token, None) };
    let Some(first) = text.chars().next() else { return (token, None) };
    let length = first.len_utf8();
    if length == text.len() {
        return (token, None);
    }
    let middle = token.span.start + length;
    let rest = Token::new(TokenKind::Text(text[length..].to_string()), Span::new(middle, token.span.end));
    (Token::new(TokenKind::Text(first.to_string()), Span::new(token.span.start, middle)), Some(rest))
}

/// The body of a macro with the arguments put in: `#n` is replaced by the `n`-th argument,
/// `##` by `#` (for a definition inside a definition). The body's own tokens take the
/// span of the use; the arguments keep theirs.
pub(crate) fn substitute(body: &[Token], arguments: &[Vec<Token>], span: Span) -> Vec<Token> {
    let mut result = Vec::new();
    // `iter()` walks the body; calling `next()` on it inside the loop takes the token
    // after `#` too.
    let mut tokens = body.iter();
    while let Some(token) = tokens.next() {
        match token.kind {
            TokenKind::Parameter(0) => {
                if let Some(next) = tokens.next() {
                    result.push(Token::new(next.kind.clone(), span));
                }
            }
            TokenKind::Parameter(number) => match arguments.get(usize::from(number) - 1) {
                Some(argument) => result.extend(argument.iter().cloned()),
                None => result.push(Token::new(token.kind.clone(), span)),
            },
            _ => result.push(Token::new(token.kind.clone(), span)),
        }
    }
    result
}

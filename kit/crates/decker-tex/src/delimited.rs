//! The arguments of a macro whose `\def` has a parameter text other than `#1#2…`.
//!
//! In `\def\upto#1.{[#1]}`, the argument `#1` is not a group or a single token: it is
//! everything up to the first `.` that is not inside braces. The parameter text may also
//! require something right after the name (`\def\pair(#1,#2){…}` needs a `(`). TeX
//! compares these delimiters with what follows token by token; here text tokens hold
//! whole runs of characters, so both sides are compared character by character.
//!
//! ```text
//! \def\upto#1.{[#1]}  \upto a{.}b.   gives   [a{.}b]
//! ```
//!
//! As in TeX, when the whole argument is one group its braces are taken off.

use crate::expand::Expander;
use crate::macros::Macro;
use crate::problem::{Problem, ProblemKind, Span};
use crate::token::{Token, TokenKind};

/// One unit that delimiters are compared by: a character of a text token, or a whole
/// token of another kind.
#[derive(Debug, PartialEq, Eq)]
enum Unit<'t> {
    /// A character of a text token.
    Character(char),
    /// Any other token.
    Other(&'t TokenKind),
}

/// The units of some tokens, in order.
fn units<'t>(tokens: impl Iterator<Item = &'t Token>) -> impl Iterator<Item = Unit<'t>> {
    tokens.flat_map(|token| match &token.kind {
        TokenKind::Text(text) => text.chars().map(Unit::Character).collect::<Vec<_>>(),
        kind => vec![Unit::Other(kind)],
    })
}

impl Expander<'_> {
    /// Reads the arguments of a use of `definition`, which has delimiters, its name
    /// being at `span`. Gives them and where the use ends, or `None` when what follows
    /// does not start with what the definition requires (the use is then left as is).
    pub(crate) fn read_delimited(&mut self, definition: &Macro, span: Span) -> Option<(Vec<Vec<Token>>, usize)> {
        let name = &definition.name;
        let mut end = span.end;
        let prefix = definition.delimiters.first().map(Vec::as_slice).unwrap_or_default();
        if !self.starts_with(prefix) {
            let message = format!("`\\{name}` is not followed by what its `\\def` requires: it is left as it is.");
            self.problems.push(Problem::new(ProblemKind::MissingArgument, span, message));
            return None;
        }
        end = self.take_units(prefix).unwrap_or(end);
        let mut arguments = Vec::new();
        for delimiter in definition.delimiters.iter().skip(1) {
            let read = if delimiter.is_empty() { self.read_argument() } else { self.read_until(delimiter, name) };
            match read {
                Some((tokens, place)) => {
                    end = end.max(place.end);
                    arguments.push(tokens);
                }
                None => {
                    let message = format!("`\\{name}` needs {} arguments; one is missing.", definition.parameters);
                    self.problems.push(Problem::new(ProblemKind::MissingArgument, Span::new(span.start, end), message));
                    arguments.push(Vec::new());
                }
            }
        }
        Some((arguments, end))
    }

    /// Whether the tokens still to read start with `delimiter`, compared unit by unit.
    fn starts_with(&self, delimiter: &[Token]) -> bool {
        let wanted: Vec<Unit> = units(delimiter.iter()).collect();
        let ahead = units(self.pending.iter().rev()).take(wanted.len());
        ahead.eq(wanted)
    }

    /// Takes as many units as `delimiter` has (the caller checked that they match). Gives
    /// where the last one ends, if there was one.
    fn take_units(&mut self, delimiter: &[Token]) -> Option<usize> {
        let mut end = None;
        for _ in 0..units(delimiter.iter()).count() {
            end = self.take_character().map(|token| token.span.end);
        }
        end
    }

    /// Reads an argument up to `delimiter`, which is taken too and not part of it. Groups
    /// are read whole, so a delimiter inside braces does not count. The end of the
    /// enclosing group, a paragraph break or the end of the text stops it with a problem.
    fn read_until(&mut self, delimiter: &[Token], name: &str) -> Option<(Vec<Token>, Span)> {
        let mut span = self.peek()?.span;
        let mut argument = Vec::new();
        // Whether the argument is a single group, whose braces are then taken off.
        let (mut groups, mut others) = (0, 0);
        loop {
            if self.starts_with(delimiter) {
                let end = self.take_units(delimiter).unwrap_or(span.end);
                span = Span::new(span.start, end.max(span.end));
                break;
            }
            let Some(next) = self.peek() else { return self.runaway(name, argument, span) };
            match next.kind {
                TokenKind::EndGroup | TokenKind::ParagraphBreak => return self.runaway(name, argument, span),
                TokenKind::BeginGroup => {
                    let (tokens, place) = self.read_group();
                    argument.push(Token::new(TokenKind::BeginGroup, Span::new(place.start, place.start + 1)));
                    argument.extend(tokens);
                    argument.push(Token::new(TokenKind::EndGroup, Span::new(place.end.saturating_sub(1), place.end)));
                    span = span.join(place);
                    groups += 1;
                }
                _ => {
                    if let Some(token) = self.take_character() {
                        span = span.join(token.span);
                        argument.push(token);
                        others += 1;
                    }
                }
            }
        }
        if groups == 1 && others == 0 && argument.len() >= 2 {
            argument.pop();
            argument.remove(0);
        }
        Some((argument, span))
    }

    /// Ends an argument whose delimiter never came: reports it and gives what was read.
    fn runaway(&mut self, name: &str, argument: Vec<Token>, span: Span) -> Option<(Vec<Token>, Span)> {
        let message = format!(
            "The argument of `\\{name}` does not end with what its `\\def` requires before the end of the \
             paragraph or group: it is taken up to there."
        );
        self.problems.push(Problem::new(ProblemKind::MissingArgument, span, message));
        Some((argument, span))
    }
}

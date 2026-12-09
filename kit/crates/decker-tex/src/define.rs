//! Reading definitions during the expansion: `\newcommand`, `\renewcommand`,
//! `\providecommand`, `\DeclareRobustCommand`, `\def` (and `\gdef`, `\edef`, `\xdef`),
//! `\let`, `\DeclareMathOperator`, `\newenvironment` and `\renewenvironment`.
//!
//! Each is read with its arguments, recorded in the [`MacroTable`](crate::MacroTable),
//! and leaves no token in the output.
//!
//! ```text
//! \newcommand{\vect}[2][n]{#2_{#1}}    vect: 2 parameters, the first optional (default n)
//! \def\pair#1#2{(#1,#2)}               pair: 2 parameters
//! \let\oldsection\section              oldsection: means what \section means now
//! \DeclareMathOperator{\tr}{tr}        tr: \operatorname{tr}
//! \newenvironment{note}{\textbf{Note:}}{}
//! ```
//!
//! `\def` with a *delimited* parameter text (`\def\a#1.{…}`, where the argument runs up
//! to a full stop) keeps its delimiters, which the `delimited` module reads at each use.
//! `\edef` and `\xdef` are read as `\def`, without expanding the body at the time
//! of the definition.

use crate::expand::Expander;
use crate::macros::{EnvironmentDefinition, Macro};
use crate::problem::{Problem, ProblemKind, Span};
use crate::token::{text_of, Token, TokenKind};

/// The commands that define a macro the LaTeX way.
const NEW_COMMANDS: &[&str] = &["newcommand", "renewcommand", "providecommand", "DeclareRobustCommand"];

/// The commands that define a macro the TeX way.
const DEFS: &[&str] = &["def", "gdef", "edef", "xdef"];

/// The prefixes TeX allows before `\def` and `\let`, which change nothing here.
const PREFIXES: &[&str] = &["long", "global", "protected", "outer"];

impl Expander<'_> {
    /// Reads a definition when `name` (just read, as `token`) starts one. Whether it did.
    pub(crate) fn definition(&mut self, name: &str, token: &Token) -> bool {
        match name {
            _ if NEW_COMMANDS.contains(&name) => self.new_command(name, token.span),
            _ if DEFS.contains(&name) => self.def(token.span),
            "let" => self.alias(token.span),
            "DeclareMathOperator" => self.math_operator(token.span),
            "newenvironment" | "renewenvironment" => self.new_environment(name, token.span),
            // A prefix goes with the definition after it, and only then.
            _ if PREFIXES.contains(&name) => {
                return self.peek().is_some_and(|next| {
                    let TokenKind::Command(next) = &next.kind else { return false };
                    DEFS.contains(&next.as_str()) || PREFIXES.contains(&next.as_str()) || next == "let"
                });
            }
            _ => return false,
        }
        true
    }

    /// Records a malformed definition.
    fn malformed(&mut self, span: Span, message: String) {
        self.problems.push(Problem::new(ProblemKind::MalformedDefinition, span, message));
    }

    /// The name of the command being defined: `{\name}` or `\name`.
    fn defined_name(&mut self) -> Option<(String, Span)> {
        let (tokens, span) = self.read_argument()?;
        tokens.iter().find_map(|token| match &token.kind {
            TokenKind::Command(name) => Some((name.clone(), span)),
            _ => None,
        })
    }

    /// The `[n]` and `[default]` that may follow the name in `\newcommand` and
    /// `\newenvironment`: how many parameters, and the default of the first.
    fn parameters(&mut self, command: &str, span: Span) -> (usize, Option<Vec<Token>>) {
        let Some((tokens, place)) = self.read_optional() else { return (0, None) };
        let text = text_of(&tokens);
        let parameters = match text.trim().parse::<usize>() {
            Ok(number) if number <= 9 => number,
            _ => {
                let message = format!("`\\{command}` gives `{text}` as the number of arguments; 0 to 9 was expected.");
                self.malformed(span.join(place), message);
                0
            }
        };
        let default = if parameters > 0 { self.read_optional().map(|(tokens, _)| tokens) } else { None };
        (parameters, default)
    }

    /// `\newcommand` and its kin: `\newcommand*{\name}[n][default]{body}`.
    fn new_command(&mut self, command: &str, span: Span) {
        self.take_star();
        let Some((name, _)) = self.defined_name() else {
            self.malformed(span, format!("`\\{command}` is not followed by the name of a command."));
            return;
        };
        let (parameters, default) = self.parameters(command, span);
        let Some((body, place)) = self.read_argument() else {
            self.malformed(span, format!("`\\{command}` defining `\\{name}` has no body."));
            return;
        };
        // `\providecommand` defines only what is not defined yet.
        if command == "providecommand" && self.table.contains(&name) {
            return;
        }
        let span = span.join(place);
        self.table.insert(Macro { name, parameters, default, body, delimiters: Vec::new(), rescan: true, span });
    }

    /// `\def\name#1#2{body}`.
    fn def(&mut self, span: Span) {
        let Some(Token { kind: TokenKind::Command(name), .. }) = self.pending.pop() else {
            self.malformed(span, "`\\def` is not followed by the name of a command.".into());
            return;
        };
        // The parameter text: everything up to the `{` of the body. A paragraph break
        // stops it too, so that a `\def` with no body does not swallow the document.
        // `delimiters[0]` is what must follow the name; `delimiters[n]` what ends `#n`.
        let mut delimiters: Vec<Vec<Token>> = vec![Vec::new()];
        let mut in_order = true;
        let in_parameter_text =
            |token: &Token| !matches!(token.kind, TokenKind::BeginGroup | TokenKind::ParagraphBreak);
        while self.peek().is_some_and(in_parameter_text) {
            let Some(token) = self.pending.pop() else { break };
            match &token.kind {
                TokenKind::Parameter(number) if usize::from(*number) == delimiters.len() => {
                    delimiters.push(Vec::new());
                }
                // `#` followed by something other than the next number: TeX rejects it.
                TokenKind::Parameter(_) => in_order = false,
                _ => {
                    if let Some(last) = delimiters.last_mut() {
                        last.push(token);
                    }
                }
            }
        }
        let Some((body, place)) = self.read_argument() else {
            self.malformed(span, format!("`\\def\\{name}` has no body."));
            return;
        };
        let span = span.join(place);
        if !in_order {
            let message = format!(
                "`\\def\\{name}` numbers its parameters out of order, which TeX does not allow: \
                 the definition is skipped and the uses of `\\{name}` are left as they are."
            );
            self.problems.push(Problem::new(ProblemKind::UnsupportedDefinition, span, message));
            return;
        }
        let parameters = delimiters.len() - 1;
        // A plain `#1#2…` is read the usual way; anything else keeps its delimiters.
        if delimiters.iter().all(Vec::is_empty) {
            delimiters.clear();
        }
        self.table.insert(Macro { name, parameters, default: None, body, delimiters, rescan: true, span });
    }

    /// `\let\name\other` or `\let\name=\other`: `\name` means what `\other` means now.
    fn alias(&mut self, span: Span) {
        self.skip_spaces();
        let Some(Token { kind: TokenKind::Command(name), .. }) = self.pending.pop() else {
            self.malformed(span, "`\\let` is not followed by the name of a command.".into());
            return;
        };
        self.skip_spaces();
        if self.peek().is_some_and(|token| matches!(&token.kind, TokenKind::Text(text) if text.starts_with('='))) {
            self.take_character();
            self.skip_spaces();
        }
        let Some(value) = self.pending.pop() else {
            self.malformed(span, format!("`\\let\\{name}` is not followed by what it should mean."));
            return;
        };
        let span = span.join(value.span);
        let copied = match &value.kind {
            TokenKind::Command(other) => self.table.get(other).cloned(),
            _ => None,
        };
        let definition = match copied {
            Some(copied) => Macro { name, span, ..copied },
            None => Macro {
                name,
                parameters: 0,
                default: None,
                body: vec![value],
                delimiters: Vec::new(),
                rescan: false,
                span,
            },
        };
        self.table.insert(definition);
    }

    /// `\DeclareMathOperator{\name}{text}`: `\name` becomes `\operatorname{text}`, with a
    /// star when the operator takes its limits above and below (`\DeclareMathOperator*`).
    fn math_operator(&mut self, span: Span) {
        let star = self.take_star();
        let Some((name, _)) = self.defined_name() else {
            self.malformed(span, "`\\DeclareMathOperator` is not followed by the name of a command.".into());
            return;
        };
        let Some((text, place)) = self.read_argument() else {
            self.malformed(span, format!("`\\DeclareMathOperator` defining `\\{name}` has no text."));
            return;
        };
        let span = span.join(place);
        let mut body = vec![Token::new(TokenKind::Command("operatorname".into()), span)];
        if star {
            body.push(Token::new(TokenKind::Text("*".into()), span));
        }
        body.push(Token::new(TokenKind::BeginGroup, span));
        body.extend(text);
        body.push(Token::new(TokenKind::EndGroup, span));
        self.table.insert(Macro {
            name,
            parameters: 0,
            default: None,
            body,
            delimiters: Vec::new(),
            rescan: true,
            span,
        });
    }

    /// `\newenvironment{name}[n][default]{begin}{end}`.
    fn new_environment(&mut self, command: &str, span: Span) {
        self.take_star();
        let name = self.read_argument().map(|(tokens, _)| text_of(&tokens)).unwrap_or_default();
        if name.is_empty() {
            self.malformed(span, format!("`\\{command}` is not followed by the name of an environment."));
            return;
        }
        let (parameters, default) = self.parameters(command, span);
        let (Some((begin, _)), Some((end, place))) = (self.read_argument(), self.read_argument()) else {
            self.malformed(span, format!("`\\{command}{{{name}}}` needs a beginning and an end."));
            return;
        };
        let span = span.join(place);
        self.table.insert_environment(EnvironmentDefinition { name, parameters, default, begin, end, span });
    }
}

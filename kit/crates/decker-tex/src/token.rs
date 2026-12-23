//! The tokenizer: LaTeX source cut into [`Token`]s, the first step of reading.
//!
//! # Catcodes, in one paragraph
//!
//! TeX does not read characters but *tokens*. Each character has a category code
//! ("catcode") that says what it does: `\` starts a control sequence, `{` and `}` open and
//! close a group, `$` shifts into math, `&` separates columns, `#` marks a parameter, `^`
//! and `_` make superscripts and subscripts, `~` is an unbreakable space, `%` starts a
//! comment, letters and other characters are text. A control sequence is either a
//! *control word* (`\` and letters, as `\alpha`; the spaces after it are skipped) or a
//! *control symbol* (`\` and one other character, as `\\`, `\%`, `\(`). A document may
//! change catcodes; this tokenizer keeps the standard ones, which almost every paper
//! uses, with one exception: `@` counts as a letter, so that the internal macros of a
//! preamble (`\@title`) read as one word.
//!
//! # What else it does
//!
//! - Comments are dropped. As in TeX, the end of the line after a comment goes with it, so
//!   `a%` at the end of a line joins it to the next.
//! - Spaces and line breaks become one [`TokenKind::Space`]; a blank line becomes a
//!   [`TokenKind::ParagraphBreak`].
//! - `[` and `]` stay ordinary text, but each is a token of its own, so that the reader of
//!   optional arguments finds them easily.
//! - Verbatim text is taken raw: `\verb|…|` and the bodies of the environments in
//!   [`VERBATIM_ENVIRONMENTS`] become one [`TokenKind::Verbatim`] each.
//!
//! ```
//! use decker_tex::{tokenize, TokenKind};
//!
//! let mut problems = Vec::new();
//! let tokens = tokenize("\\emph{a} % note\n$x^2$", &mut problems);
//! let kinds: Vec<TokenKind> = tokens.into_iter().map(|token| token.kind).collect();
//! assert_eq!(
//!     kinds,
//!     [
//!         TokenKind::Command("emph".into()),
//!         TokenKind::BeginGroup,
//!         TokenKind::Text("a".into()),
//!         TokenKind::EndGroup,
//!         TokenKind::Space,
//!         TokenKind::MathShift,
//!         TokenKind::Text("x".into()),
//!         TokenKind::Superscript,
//!         TokenKind::Text("2".into()),
//!         TokenKind::MathShift,
//!     ]
//! );
//! ```

use crate::problem::{Problem, ProblemKind, Span};

/// The environments whose body is taken raw, as verbatim text.
pub const VERBATIM_ENVIRONMENTS: &[&str] =
    &["verbatim", "verbatim*", "Verbatim", "lstlisting", "minted", "comment", "alltt"];

/// What a token is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    /// A control sequence, by its name without the backslash: `alpha` for `\alpha`, `\`
    /// for `\\`, `%` for `\%`, `(` for `\(`.
    Command(String),
    /// `{`.
    BeginGroup,
    /// `}`.
    EndGroup,
    /// `$`.
    MathShift,
    /// `$$`.
    DisplayMathShift,
    /// `&`.
    AlignmentTab,
    /// `#1` to `#9`, by its number; `0` for a `#` with no digit after it (as in `##`).
    Parameter(u8),
    /// `^`.
    Superscript,
    /// `_`.
    Subscript,
    /// `~`, an unbreakable space.
    Tie,
    /// Ordinary characters: letters, digits, punctuation. `[` and `]` are always alone.
    Text(String),
    /// Spaces, tabs and a single line break.
    Space,
    /// A blank line.
    ParagraphBreak,
    /// Raw text: what is between the delimiters of `\verb`, or the body of a verbatim
    /// environment without its first and last line breaks.
    Verbatim(String),
}

/// A token and its place in the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    /// What it is.
    pub kind: TokenKind,
    /// Where it is.
    pub span: Span,
}

impl Token {
    /// A token of a kind at a place.
    pub fn new(kind: TokenKind, span: Span) -> Token {
        Token { kind, span }
    }

    /// Whether the token is the control sequence of that name.
    pub fn is_command(&self, name: &str) -> bool {
        matches!(&self.kind, TokenKind::Command(own) if own == name)
    }

    /// Whether the token is text equal to `text`.
    pub fn is_text(&self, text: &str) -> bool {
        matches!(&self.kind, TokenKind::Text(own) if own == text)
    }
}

/// The text of a list of tokens: their text, spaces as spaces, other tokens left out.
/// Used for names and numbers given in braces (`{figure}`, `[2]`).
pub(crate) fn text_of(tokens: &[Token]) -> String {
    let mut text = String::new();
    for token in tokens {
        match &token.kind {
            TokenKind::Text(own) => text.push_str(own),
            TokenKind::Space => text.push(' '),
            _ => {}
        }
    }
    text
}

/// Cuts LaTeX source into tokens.
///
/// Problems (an unclosed `\verb`, a verbatim environment with no end) are added to
/// `problems`; the tokens are given in any case.
pub fn tokenize(source: &str, problems: &mut Vec<Problem>) -> Vec<Token> {
    let mut tokenizer = Tokenizer { source, position: 0, line_start: true, tokens: Vec::new(), problems };
    tokenizer.run_until(source.len());
    tokenizer.tokens
}

/// The state of the tokenizer as it walks through the source.
///
/// `'a` is a *lifetime*: the tokenizer borrows the source text and the list of problems
/// instead of copying them, and the lifetime tells the compiler that it must not outlive
/// them. It stays private; what the crate gives out owns its data.
struct Tokenizer<'a> {
    /// The whole source.
    source: &'a str,
    /// The byte offset of the next character to read.
    position: usize,
    /// Whether nothing but spaces was read since the last line break. TeX calls it
    /// "state N": a line break met then means a blank line, so a paragraph break.
    line_start: bool,
    /// The tokens made so far.
    tokens: Vec<Token>,
    /// Where problems go.
    problems: &'a mut Vec<Problem>,
}

/// Whether a character ends a run of text.
fn is_special(character: char) -> bool {
    // `matches!` says whether a value fits a pattern, here one of a list of characters.
    matches!(character, '\\' | '{' | '}' | '$' | '&' | '#' | '^' | '_' | '~' | '%' | '[' | ']')
        || character.is_whitespace()
}

/// Whether a character is a letter in a control word.
fn is_letter(character: char) -> bool {
    character.is_ascii_alphabetic() || character == '@'
}

impl Tokenizer<'_> {
    /// The rest of the source, from the current position.
    fn rest(&self) -> &str {
        self.source.get(self.position..).unwrap_or("")
    }

    /// The next character, if any.
    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    /// Adds a token that ends at the current position.
    fn push(&mut self, kind: TokenKind, start: usize) {
        self.tokens.push(Token::new(kind, Span::new(start, self.position)));
        self.line_start = false;
    }

    /// Reads tokens up to the byte offset `end`.
    fn run_until(&mut self, end: usize) {
        while self.position < end {
            let Some(character) = self.peek() else { break };
            let start = self.position;
            match character {
                '\\' => self.control_sequence(),
                '%' => self.comment(),
                '$' if self.rest().starts_with("$$") => self.single(TokenKind::DisplayMathShift, 2),
                '#' => self.parameter(),
                '[' | ']' => self.single(TokenKind::Text(character.to_string()), 1),
                _ if character.is_whitespace() => self.whitespace(),
                _ => match single_kind(character) {
                    Some(kind) => self.single(kind, character.len_utf8()),
                    None => {
                        let length = self.rest().find(is_special).unwrap_or(self.rest().len());
                        self.position += length;
                        self.push(TokenKind::Text(self.source[start..self.position].to_string()), start);
                    }
                },
            }
        }
    }

    /// Adds a token made of the next `length` bytes.
    fn single(&mut self, kind: TokenKind, length: usize) {
        let start = self.position;
        self.position += length;
        self.push(kind, start);
    }

    /// A comment: dropped with the line break that ends it.
    fn comment(&mut self) {
        let length = self.rest().find('\n').map_or(self.rest().len(), |at| at + 1);
        self.position += length;
        self.line_start = true;
    }

    /// `#` and its digit.
    fn parameter(&mut self) {
        let digit = self.rest().chars().nth(1).and_then(|digit| digit.to_digit(10)).filter(|digit| *digit > 0);
        match digit {
            // `to_digit` gives at most 9, so the number fits in a byte.
            Some(digit) => self.single(TokenKind::Parameter(u8::try_from(digit).unwrap_or(0)), 2),
            None => self.single(TokenKind::Parameter(0), 1),
        }
    }

    /// Spaces and line breaks: one space, a paragraph break, or nothing at the start of a
    /// line (TeX skips the spaces that indent a line).
    fn whitespace(&mut self) {
        let start = self.position;
        let started_at_line_start = self.line_start;
        let mut paragraph = false;
        let mut line_start = self.line_start;
        while let Some(character) = self.peek().filter(|character| character.is_whitespace()) {
            if character == '\n' {
                paragraph |= line_start;
                line_start = true;
            }
            self.position += character.len_utf8();
        }
        if paragraph {
            self.push(TokenKind::ParagraphBreak, start);
        } else if !started_at_line_start {
            self.push(TokenKind::Space, start);
        }
        self.line_start = line_start;
    }

    /// Skips the spaces after a control word, and the line break if the line ends there
    /// (TeX's "state S"), so that `\LaTeX is` reads as `\LaTeX` then `is`.
    fn skip_spaces_after_word(&mut self) {
        let spaces = self.rest().len() - self.rest().trim_start_matches([' ', '\t', '\r']).len();
        self.position += spaces;
        if self.rest().starts_with('\n') {
            self.position += 1;
            self.line_start = true;
        }
    }

    /// A control word or a control symbol, and what comes raw after `\verb` and
    /// `\begin{verbatim}`.
    fn control_sequence(&mut self) {
        let start = self.position;
        self.position += 1;
        let Some(first) = self.peek() else {
            self.push(TokenKind::Text("\\".into()), start);
            return;
        };
        if !is_letter(first) {
            self.position += first.len_utf8();
            // A backslash at the end of a line is a control space, as in TeX.
            let name = if first == '\n' { " ".to_string() } else { first.to_string() };
            let control_space = name == " ";
            self.push(TokenKind::Command(name), start);
            if control_space {
                self.skip_spaces_after_word();
            }
            return;
        }
        let length = self.rest().find(|character| !is_letter(character)).unwrap_or(self.rest().len());
        self.position += length;
        let name = self.source[start + 1..self.position].to_string();
        if name == "verb" {
            self.verb(start);
            return;
        }
        let begin = name == "begin";
        self.push(TokenKind::Command(name), start);
        self.skip_spaces_after_word();
        if begin {
            self.verbatim_environment();
        }
    }

    /// `\verb|text|` (or `\verb*|text|`): the text up to the next delimiter, on one line.
    fn verb(&mut self, start: usize) {
        if self.rest().starts_with('*') {
            self.position += 1;
        }
        let Some(delimiter) = self.peek() else {
            self.push(TokenKind::Verbatim(String::new()), start);
            return;
        };
        self.position += delimiter.len_utf8();
        // A copy of the line: `self` changes below, which a borrowed slice would forbid.
        let line = self.rest().split('\n').next().unwrap_or("").to_string();
        let text = match line.find(delimiter) {
            Some(at) => {
                self.position += at + delimiter.len_utf8();
                line[..at].to_string()
            }
            None => {
                self.position += line.len();
                let span = Span::new(start, self.position);
                let message = format!("`\\verb{delimiter}` is not closed by a second `{delimiter}` on its line.");
                self.problems.push(Problem::new(ProblemKind::UnclosedVerbatim, span, message));
                line
            }
        };
        self.push(TokenKind::Verbatim(text), start);
    }

    /// Called just after `\begin`: when the environment is a verbatim one, reads its name
    /// and its arguments as tokens, then its body raw, up to `\end{name}`.
    fn verbatim_environment(&mut self) {
        let rest = self.rest();
        let Some(name) = VERBATIM_ENVIRONMENTS.iter().find(|name| rest.starts_with(&format!("{{{name}}}"))) else {
            return;
        };
        let name_end = self.position + name.len() + 2;
        let body_start = arguments_end(self.source, name_end, name);
        self.run_until(body_start);
        let closing = format!("\\end{{{name}}}");
        let found = self.rest().find(&closing);
        let body_end = found.map_or(self.source.len(), |at| self.position + at);
        let body = &self.source[self.position..body_end];
        let trimmed = body.strip_prefix("\r\n").or_else(|| body.strip_prefix('\n')).unwrap_or(body);
        let trimmed = trimmed.strip_suffix('\n').map_or(trimmed, |text| text.strip_suffix('\r').unwrap_or(text));
        let start = self.position;
        self.position = body_end;
        self.push(TokenKind::Verbatim(trimmed.to_string()), start);
        if found.is_none() {
            let message = format!("The `{name}` environment is not closed by `{closing}`.");
            self.problems.push(Problem::new(ProblemKind::UnclosedVerbatim, Span::new(start, body_end), message));
        }
    }
}

/// The kind of a token made of one character, for the characters that make one.
fn single_kind(character: char) -> Option<TokenKind> {
    Some(match character {
        '{' => TokenKind::BeginGroup,
        '}' => TokenKind::EndGroup,
        '$' => TokenKind::MathShift,
        '&' => TokenKind::AlignmentTab,
        '^' => TokenKind::Superscript,
        '_' => TokenKind::Subscript,
        '~' => TokenKind::Tie,
        _ => return None,
    })
}

/// Where the arguments of a verbatim environment end, so where its raw body starts.
/// `position` is just after `{name}`. `lstlisting` and `Verbatim` take an optional
/// argument in brackets, `minted` an optional one and the name of a language in braces.
fn arguments_end(source: &str, mut position: usize, name: &str) -> usize {
    let rest = |position: usize| source.get(position..).unwrap_or("");
    if matches!(name, "lstlisting" | "Verbatim" | "minted") && rest(position).starts_with('[') {
        if let Some(at) = closing_bracket(rest(position)) {
            position += at + 1;
        }
    }
    if name == "minted" && rest(position).starts_with('{') {
        if let Some(at) = rest(position).find('}') {
            position += at + 1;
        }
    }
    position
}

/// The place of the bracket that ends the optional argument `text` starts with. A bracket
/// inside braces ends nothing: `[language={[Sharp]C}, caption=A]`. `None` when the argument
/// does not end.
fn closing_bracket(text: &str) -> Option<usize> {
    let mut depth = 0_usize;
    for (at, character) in text.char_indices() {
        match character {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            ']' if depth == 0 => return Some(at),
            _ => {}
        }
    }
    None
}

/// LaTeX source that reads as `tokens`: the way back from [`tokenize`], used to write a
/// formula again after macros were expanded in it. A command made of letters is followed
/// by a space when a letter comes next, so that it does not run into it.
///
/// ```
/// use decker_tex::{tokenize, untokenize};
///
/// let tokens = tokenize(r"\frac{a}{b}^2 + \alpha x", &mut Vec::new());
/// assert_eq!(untokenize(&tokens), r"\frac{a}{b}^2 + \alpha x");
/// ```
pub fn untokenize(tokens: &[Token]) -> String {
    let mut out = String::new();
    // Whether what was written last is a command whose name is letters.
    let mut after_word_command = false;
    for token in tokens {
        let starts_with_letter = |text: &str| text.starts_with(|c: char| c.is_ascii_alphabetic());
        let (text, word_command) = match &token.kind {
            TokenKind::Command(name) => {
                let word = starts_with_letter(name);
                if after_word_command && word {
                    out.push(' ');
                }
                out.push('\\');
                out.push_str(name);
                after_word_command = word;
                continue;
            }
            TokenKind::Text(text) | TokenKind::Verbatim(text) => (text.clone(), false),
            TokenKind::BeginGroup => ("{".into(), false),
            TokenKind::EndGroup => ("}".into(), false),
            TokenKind::MathShift => ("$".into(), false),
            TokenKind::DisplayMathShift => ("$$".into(), false),
            TokenKind::AlignmentTab => ("&".into(), false),
            TokenKind::Parameter(0) => ("#".into(), false),
            TokenKind::Parameter(number) => (format!("#{number}"), false),
            TokenKind::Superscript => ("^".into(), false),
            TokenKind::Subscript => ("_".into(), false),
            TokenKind::Tie => ("~".into(), false),
            TokenKind::Space => (" ".into(), false),
            TokenKind::ParagraphBreak => ("\n\n".into(), false),
        };
        if after_word_command && starts_with_letter(&text) {
            out.push(' ');
        }
        out.push_str(&text);
        after_word_command = word_command;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(source: &str) -> Vec<TokenKind> {
        tokenize(source, &mut Vec::new()).into_iter().map(|token| token.kind).collect()
    }

    #[test]
    fn a_parameter_number_is_kept() {
        assert_eq!(kinds("#2##"), [TokenKind::Parameter(2), TokenKind::Parameter(0), TokenKind::Parameter(0)]);
    }

    #[test]
    fn a_bracket_inside_braces_does_not_end_the_options_of_a_listing() {
        let tokens = kinds("\\begin{lstlisting}[language={[Sharp]C}, caption=A]\nint x;\n\\end{lstlisting}\nAfter.");
        assert!(tokens.contains(&TokenKind::Verbatim("int x;".into())), "{tokens:?}");
        assert!(tokens.contains(&TokenKind::Text("After.".into())), "{tokens:?}");
    }

    #[test]
    fn minted_takes_its_language_before_the_raw_body() {
        let tokens = kinds("\\begin{minted}{python}\nx = {\n\\end{minted}");
        assert!(tokens.contains(&TokenKind::Text("python".into())));
        assert!(tokens.contains(&TokenKind::Verbatim("x = {".into())));
    }
}

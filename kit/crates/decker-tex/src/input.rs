//! `\input{file}` and `\include{file}` replaced by the text of the file, before reading.
//!
//! The reader itself leaves `\input` and `\include` as commands in the tree: it does not
//! know where files are. This helper is given a function that reads a file by name and
//! puts each file's text in place, recursively, up to a depth (a file that inputs itself
//! would otherwise never end).
//!
//! ```text
//! main.tex:   \section{Intro}\input{intro}      intro.tex:   We study stars.
//!   gives:    \section{Intro}We study stars.
//! ```
//!
//! The commands are found with the tokenizer, so an `\input` in a comment or in verbatim
//! text is left alone. Both `\input{name}` and TeX's `\input name` are understood. For
//! a name without the `.tex` extension, `name.tex` is tried first, then `name`, as LaTeX
//! does.

use std::ops::Range;

use crate::problem::{Problem, ProblemKind, Span};
use crate::token::{tokenize, Token, TokenKind};

/// A source with its inputs put in.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Inlined {
    /// The source, each `\input` and `\include` replaced by the text of its file.
    pub text: String,
    /// The files that could not be read, and inputs too deep. Their spans are in the
    /// source given (not in `text`); an `\input` that failed stays in `text` as it was.
    pub problems: Vec<Problem>,
    /// The files put in by `\include`, in the order of the text. LaTeX has it for the chapters of a
    /// long document, `\input` for anything.
    pub included: Vec<Included>,
}

/// A file put in by `\include`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Included {
    /// Its name, as the source has it: `chapters/tank`.
    pub name: String,
    /// Where its text is in [`Inlined::text`], in bytes.
    pub text: Range<usize>,
}

/// Puts the text of the files named by `\input` and `\include` in their place.
///
/// `read` is any function that gives the text of a file from its name, or `None` when
/// there is no such file. `&dyn Fn(&str) -> Option<String>` is the type of a reference to
/// such a function; a closure (`|name| …`) can be given. Inputs inside inputs are followed
/// up to `max_depth` levels.
///
/// ```
/// use decker_tex::inline_inputs;
///
/// let read = |name: &str| match name {
///     "intro.tex" => Some("We study \\input{stars}.".to_string()),
///     "stars.tex" => Some("stars".to_string()),
///     _ => None,
/// };
/// let inlined = inline_inputs("\\section{Intro}\\input{intro} % \\input{notes}", &read, 4);
/// assert_eq!(inlined.text, "\\section{Intro}We study stars. % \\input{notes}");
/// assert!(inlined.problems.is_empty());
/// ```
pub fn inline_inputs(source: &str, read: &dyn Fn(&str) -> Option<String>, max_depth: usize) -> Inlined {
    inline(source, read, max_depth, &mut { LARGEST })
}

/// How many bytes the files put in may make, all together: a file that inputs itself twice
/// doubles at each level, and would fill the memory long before the depth ends it.
const LARGEST: usize = 32 * 1024 * 1024;

/// What an input takes of that room besides its bytes, so that files with next to nothing in
/// them come to an end too.
const EACH: usize = 1024;

/// Inlines `source`, `depth` levels and `room` bytes being still allowed. Problems in files below are
/// reported at the `\input` of `source` that leads to them.
fn inline(source: &str, read: &dyn Fn(&str) -> Option<String>, depth: usize, room: &mut usize) -> Inlined {
    let tokens = tokenize(source, &mut Vec::new());
    let Inlined { mut text, mut problems, mut included } = Inlined::default();
    let mut copied = 0;
    let mut index = 0;
    while index < tokens.len() {
        let Some((name, span, count)) = input_at(source, &tokens, index) else {
            index += 1;
            continue;
        };
        let is_include = tokens[index].is_command("include");
        index += count;
        if depth == 0 {
            let message = format!("`{}` is nested in too many inputs: it is left as is.", span.slice(source));
            problems.push(Problem::new(ProblemKind::InputDepthLimit, span, message));
            continue;
        }
        if *room == 0 {
            // Said once: what is left of a source that grows without end says nothing more.
            continue;
        }
        let Some(content) = read_file(&name, read) else {
            let message = format!("Could not read the file `{name}` of `{}`.", span.slice(source));
            problems.push(Problem::new(ProblemKind::MissingFile, span, message));
            continue;
        };
        *room = room.saturating_sub(content.len() + EACH);
        if *room == 0 {
            let message = format!("The input files are too large together: from `{name}` on, they are left out.");
            problems.push(Problem::new(ProblemKind::InputDepthLimit, span, message));
            continue;
        }
        let inner = inline(&content, read, depth - 1, room);
        let content = inner.text;
        problems.extend(inner.problems.into_iter().map(|problem| Problem { span, ..problem }));
        text.push_str(&source[copied..span.start]);
        let start = text.len();
        text.push_str(&content);
        if is_include {
            included.push(Included { name, text: start..text.len() });
        }
        let moved = |one: Included| Included { text: one.text.start + start..one.text.end + start, ..one };
        included.extend(inner.included.into_iter().map(moved));
        // A file ends a line, as in TeX: without it, a comment on the file's last line
        // would hide what follows the `\input`.
        if content.lines().last().is_some_and(|line| line.contains('%')) {
            text.push('\n');
        }
        copied = span.end;
    }
    text.push_str(&source[copied..]);
    Inlined { text, problems, included }
}

/// When the tokens at `index` are an `\input` or `\include` with a file name: the name,
/// the span of the whole command, and how many tokens it takes.
///
/// The name is taken from the source rather than from the tokens, because a file name may
/// hold characters that are special to TeX, such as `_` in `my_intro`.
fn input_at(source: &str, tokens: &[Token], index: usize) -> Option<(String, Span, usize)> {
    let command = &tokens[index];
    if !(command.is_command("input") || command.is_command("include")) {
        return None;
    }
    let after = tokens.get(index + 1)?;
    let (name, end, count) = if after.kind == TokenKind::BeginGroup {
        // `\input{name}`: up to the first `}`.
        let offset = tokens[index + 2..].iter().position(|token| token.kind == TokenKind::EndGroup)?;
        let close = &tokens[index + 2 + offset];
        (source.get(after.span.end..close.span.start)?, close.span.end, offset + 3)
    } else {
        // `\input name`: the characters up to a space or a command.
        let offset = tokens[index + 1..]
            .iter()
            .position(|token| !matches!(token.kind, TokenKind::Text(_) | TokenKind::Subscript))
            .unwrap_or(tokens.len() - index - 1);
        let last = tokens.get(index + offset).filter(|_| offset > 0)?;
        (source.get(after.span.start..last.span.end)?, last.span.end, offset + 1)
    };
    let name = name.trim();
    (!name.is_empty()).then(|| (name.to_string(), Span::new(command.span.start, end), count))
}

/// The text of a file, trying `name.tex` first when the name has no `.tex`.
fn read_file(name: &str, read: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    if name.ends_with(".tex") {
        return read(name);
    }
    read(&format!("{name}.tex")).or_else(|| read(name))
}

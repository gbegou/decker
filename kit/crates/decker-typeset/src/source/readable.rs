//! The same content written for a person to read, not for a click to be found.
//!
//! [`Content::render`] writes what decker typesets at every key: one form for everything
//! (`#strong([…]);`), and labels of its own around what prints something else than its source,
//! by which `geometry` finds a click. This writer goes through the same pieces and writes them as
//! somebody who knows Typst would: `*bold*`, `= Title <sec:one>`, `@eq:energy`, a list as a list,
//! a long call with one argument to a line. It is what is exported.
//!
//! The pages must be the same: whatever is not sure to be read back the same way by Typst (a star
//! in the middle of a word, a list that starts at a number) keeps the form of a call.

use super::content::{write_math, Content, Piece, Sink};
use super::escape;
use super::places::{self, parts, Part, Source};
use super::plain::plain;
use super::value::{Arg, Call, Value};

/// The width a call is kept within, in characters; a longer one takes a line for each argument.
const WIDTH: usize = 100;

/// The rule that stands for the boxes around references.
const BOXED: &str = "// A reference is not cut at the end of a line.\n#show ref: box\n\n";

/// What was just written, when what comes next could be read as a part of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum After {
    /// Nothing of the kind.
    #[default]
    Nothing,
    /// A call, `#f(x)`: a bracket or a dot right after it would go on with it.
    Code,
    /// A name, `@fig:tank`: an underscore right after it would be of the name.
    Name,
}

/// The source being written.
#[derive(Debug, Default)]
struct Readable {
    /// What is written so far.
    text: String,
    /// What it ends with.
    after: After,
    /// Whether this is the inside of a bracket: a line there does not start at the margin.
    nested: bool,
    /// The function of the list that is the last thing written: a list of the same kind right
    /// after it would join it.
    listed: Option<&'static str>,
    /// Where each piece of the outermost content starts; `None` for any other content.
    starts: Option<Vec<usize>>,
}

impl Content {
    /// Writes the content as Typst source for a person to read, without what is only there for
    /// decker (`plain.rs`). `rules` are written after those of the start, so that they hold for all
    /// that follows. Also gives where each block or slide is in it.
    pub fn readable(&self, rules: &str) -> (String, Vec<Part>) {
        let source = self.written(rules, false);
        let parts = parts(&source, &self.written(rules, true));
        (source.text, parts)
    }

    /// The readable source, with or without marks at the ends of the regions.
    fn written(&self, rules: &str, marked: bool) -> Source {
        let (mut content, mut pieces) = plain(self, marked);
        let mut rules = rules.to_string();
        if content.pieces.iter().any(has_reference) {
            rules.push_str(BOXED);
        }
        if !rules.is_empty() {
            let start = content.pieces.iter().take_while(|piece| matches!(piece, Piece::Markup(_) | Piece::Rule(_)));
            let start = start.collect::<Vec<_>>().iter().rposition(|piece| matches!(piece, Piece::Rule(_)));
            let place = start.map_or(0, |last| last + 1);
            content.pieces.insert(place, Piece::Markup(rules));
            for (range, _) in pieces.iter_mut().filter(|(range, _)| range.start >= place) {
                *range = range.start + 1..range.end + 1;
            }
        }
        let mut out = Readable { starts: Some(Vec::new()), ..Readable::default() };
        out.content(&content);
        Source { text: out.text, pieces, starts: out.starts.unwrap_or_default() }
    }
}

/// Whether a piece is or holds a cross-reference or a citation left without its box.
fn has_reference(piece: &Piece) -> bool {
    let mut found = false;
    let one = Content { pieces: vec![piece.clone()] };
    one.visit(&mut |piece| found |= matches!(piece, Piece::Atom { .. }));
    found
}

/// The only piece of a content; `None` when it has several, or none.
fn only(content: &Content) -> Option<&Piece> {
    match content.pieces.as_slice() {
        [piece] => Some(piece),
        _ => None,
    }
}

/// The call that a piece is, when it is one of this function.
fn call_of<'a>(piece: &'a Piece, function: &str) -> Option<&'a Call> {
    match piece {
        Piece::Value(Value::Call(call)) if call.function == function => Some(call),
        _ => None,
    }
}

/// The kind of list a piece is, as the function that makes it.
fn list_kind(piece: Option<&Piece>) -> Option<&'static str> {
    ["list", "enum"].into_iter().find(|kind| piece.is_some_and(|piece| call_of(piece, kind).is_some()))
}

/// The content a call is made of, when that is its only argument.
fn single(call: &Call) -> Option<&Content> {
    match call.args.as_slice() {
        [Arg { name: None, value: Value::Content(content) }] => Some(content),
        _ => None,
    }
}

impl Readable {
    /// A writer for what is inside a bracket.
    fn inside() -> Readable {
        Readable { nested: true, ..Readable::default() }
    }

    /// Whether what is written next starts a line.
    fn at_line_start(&self) -> bool {
        let text = self.text.trim_end_matches(places::is_mark);
        text.is_empty() || text.ends_with('\n')
    }

    /// Adds source, which ends as `after` says.
    fn push(&mut self, source: &str, after: After) {
        if source.is_empty() {
            return;
        }
        self.text.push_str(source);
        self.after = after;
        self.listed = None;
    }

    /// Writes the pieces of a content one after the other.
    fn content(&mut self, content: &Content) {
        // Taken, for the contents inside this one to note nothing.
        let mut starts = self.starts.take();
        for (rank, piece) in content.pieces.iter().enumerate() {
            starts.iter_mut().for_each(|starts| starts.push(self.text.len()));
            let next = content.pieces.get(rank + 1);
            match piece {
                Piece::Text { text, .. } => self.words(text),
                Piece::Value(value) => {
                    // The slides, and what is on one, each start a line: they are placed on the
                    // page, where a space is nothing.
                    if is_placed(piece) && !self.at_line_start() {
                        self.text.push('\n');
                    }
                    self.value(value, next);
                }
                Piece::Math { source, display } => {
                    let mut math = String::new();
                    write_math(source, *display, &mut math);
                    self.push(&math, After::Nothing);
                }
                Piece::Atom { content, .. } => self.reference(content, next),
                Piece::Label(label) => self.label(label),
                Piece::Rule(call) => {
                    let function = if call.args.is_empty() {
                        call.function.clone()
                    } else {
                        let with = Call { function: format!("{}.with", call.function), args: call.args.clone() };
                        code(&Value::Call(with), 0)
                    };
                    self.push(&format!("#show: {function}\n"), After::Nothing);
                }
                Piece::Region { content, .. } => self.content(content),
                Piece::Mark => {}
                Piece::Break => {
                    // The last thing written stays the last: a space is nothing between lists.
                    self.text.push_str("\n\n");
                    self.after = After::Nothing;
                }
                Piece::Markup(markup) | Piece::Own(markup) => self.push(markup, After::Nothing),
            }
        }
        self.starts = starts;
    }

    /// Writes characters, escaped, and apart from a call that comes before them.
    fn words(&mut self, text: &str) {
        let chars: Vec<char> = text.chars().map(|c| if c == '\n' || c == '\r' { ' ' } else { c }).collect();
        let mut out = String::new();
        for (index, &c) in chars.iter().enumerate() {
            let before = index.checked_sub(1).map(|at| chars[at]);
            let next = chars.get(index + 1).copied();
            let goes_on = next.is_some_and(|next| next.is_alphanumeric() || next == '_');
            // `;` ends the code.
            if index == 0 && self.after == After::Code && (matches!(c, '(' | ';') || (c == '.' && goes_on)) {
                out.push(';');
            }
            // `1.` is a numbered item, but only at the start: `1.5` stays as it reads.
            let number = c == '.' && before.is_some_and(|b| b.is_ascii_digit()) && next != Some('.');
            let item = || next.is_none_or(char::is_whitespace) && chars[..index].iter().all(char::is_ascii_digit);
            if if number { item() } else { escape::needs_backslash(before, c, next) } {
                out.push('\\');
            }
            out.push(c);
        }
        self.push(&out, After::Nothing);
    }

    /// Writes a label on what comes just before.
    fn label(&mut self, label: &str) {
        if label.is_empty() {
            return;
        }
        if !self.text.is_empty() && !self.text.ends_with(char::is_whitespace) {
            self.text.push(' ');
        }
        if escape::is_label(label) {
            self.push(&format!("<{label}>"), After::Nothing);
        } else {
            self.push(&format!("#{};", code(&Value::Label(label.to_string()), 0)), After::Nothing);
        }
    }

    /// Writes a value. `next` is what comes after it.
    fn value(&mut self, value: &Value, next: Option<&Piece>) {
        if let Value::Call(call) = value {
            let marks = match call.function.as_str() {
                "strong" => single(call).is_some_and(|inner| self.styled('*', inner, next)),
                "emph" => single(call).is_some_and(|inner| self.styled('_', inner, next)),
                "heading" => self.heading(call),
                "list" => self.list("list", call, next),
                "enum" => self.list("enum", call, next),
                _ => false,
            };
            if marks {
                return;
            }
            self.push(&format!("#{}", code(value, 0)), After::Code);
        } else {
            self.push(&format!("#{};", code(value, 0)), After::Nothing);
        }
    }

    /// Writes bold or italic words between two marks. Gives whether it could: a mark between two
    /// letters is an ordinary character for Typst, and one beside a slash is a comment.
    fn styled(&mut self, mark: char, inner: &Content, next: Option<&Piece>) -> bool {
        let inside = {
            let mut inside = Readable::inside();
            inside.content(inner);
            inside
        };
        let joins = |c: char| c.is_alphanumeric() || matches!(c, '/' | '\\');
        let before = self.text.chars().next_back().is_some_and(joins) || self.after == After::Name;
        let after = first_char(next).is_some_and(char::is_alphanumeric);
        let edges = [inside.text.chars().next(), inside.text.chars().next_back()].contains(&Some('/'));
        if before
            || after
            || edges
            || inside.text.is_empty()
            || inside.text.contains('\n')
            || inside.after == After::Name
        {
            return false;
        }
        self.push(&format!("{mark}{}{mark}", inside.text), After::Nothing);
        true
    }

    /// Writes a title as `== Title`. Gives whether it could: only at the start of a line, for a
    /// heading with nothing but a level.
    fn heading(&mut self, call: &Call) -> bool {
        let [Arg { name: Some(name), value: Value::Int(level) }, Arg { name: None, value: Value::Content(title) }] =
            call.args.as_slice()
        else {
            return false;
        };
        let mut inside = Readable::inside();
        inside.content(title);
        if name != "level" || !self.at_line_start() || inside.text.trim().is_empty() || inside.text.contains('\n') {
            return false;
        }
        let signs = "=".repeat(usize::try_from(*level).unwrap_or(1));
        self.push(&format!("{signs} {}", inside.text.trim()), inside.after);
        true
    }

    /// Writes a list with a line for each item. Gives whether it could: not in the middle of a
    /// line in brackets, where the items would not be at the margin, nor beside a list of the
    /// same kind, which would make one of the two.
    fn list(&mut self, kind: &'static str, call: &Call, next: Option<&Piece>) -> bool {
        if self.nested || self.listed == Some(kind) || list_kind(next) == Some(kind) {
            return false;
        }
        let Some(lines) = list_lines(kind, call) else { return false };
        if !self.at_line_start() {
            self.text.push('\n');
        }
        self.push(&lines, After::Nothing);
        self.listed = Some(kind);
        true
    }

    /// Writes a cross-reference or a citation, as `@name` when it can be: what comes right after
    /// must not be read as a part of the name.
    fn reference(&mut self, content: &Content, next: Option<&Piece>) {
        let Some(Piece::Value(value @ Value::Call(call))) = only(content) else { return self.content(content) };
        let mut following = match next {
            Some(Piece::Text { text, .. }) => text.chars(),
            _ => "".chars(),
        };
        let in_name = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | ':'));
        let first = following.next();
        let joined = in_name(first) && (!matches!(first, Some('.' | ':')) || in_name(following.next()));
        match short_reference(call) {
            Some((name, true)) => self.push(&name, After::Nothing),
            Some((name, false)) if !joined => self.push(&name, After::Name),
            // The rule of the start holds for what is written `@name`, or `ref(<name>)`.
            _ if call.function == "ref" => self.push(&format!("#{}", code(value, 0)), After::Code),
            _ => {
                let boxed = Value::Call(Call::new("box").arg(value.clone()));
                self.push(&format!("#{}", code(&boxed, 0)), After::Code);
            }
        }
    }
}

/// The first character of a piece, when it is a text.
fn first_char(piece: Option<&Piece>) -> Option<char> {
    match piece {
        Some(Piece::Text { text, .. }) => text.chars().next(),
        _ => None,
    }
}

/// A cross-reference or a citation as `@name`, or with what it says beside it: `@knuth[p. 3]`,
/// and whether it has that. `None` for one with a form of its own.
fn short_reference(call: &Call) -> Option<(String, bool)> {
    let (first, rest) = call.args.split_first()?;
    let Value::Label(label) = &first.value else { return None };
    if !escape::is_label(label) || !label.ends_with(char::is_alphanumeric) {
        return None;
    }
    match rest {
        [] => Some((format!("@{label}"), false)),
        [Arg { name: Some(name), value: Value::Content(place) }] if name == "supplement" => {
            Some((format!("@{label}[{}]", inside(place)), true))
        }
        _ => None,
    }
}

/// The lines of a list, those of what is inside an item under its text. `None` when an item
/// cannot be written so: an empty one, or one with source of the author's own, in which a space
/// at the start of a line may count.
fn list_lines(kind: &str, call: &Call) -> Option<String> {
    let mut marker = String::from(if kind == "enum" { "+" } else { "-" });
    let mut lines = Vec::new();
    for arg in &call.args {
        let item = match (&arg.name, &arg.value) {
            (Some(name), Value::Int(start)) if name == "start" => {
                marker = format!("{start}.");
                continue;
            }
            (None, Value::Content(item)) => item,
            _ => return None,
        };
        let mut raw = false;
        item.visit(&mut |piece| {
            raw |= match piece {
                Piece::Markup(markup) => !markup.starts_with(places::is_mark),
                Piece::Own(_) => true,
                _ => false,
            }
        });
        let text = blocks(item);
        if raw || text.is_empty() || list_kind(item.pieces.first()).is_some() || text.starts_with(char::is_whitespace) {
            return None;
        }
        // What is inside an item is further to the right than its marker.
        let margin = format!("\n{}", " ".repeat(marker.len() + 1));
        lines.push(format!("{marker} {}", text.replace('\n', &margin).replace(&format!("{margin}\n"), "\n\n")));
        if kind == "enum" {
            marker = String::from("+");
        }
    }
    Some(lines.join("\n"))
}

/// Whether a piece is a slide, or something at its own place on one.
fn is_placed(piece: &Piece) -> bool {
    ["slides.slide", "slides.notes-page", "slides.element"].iter().any(|function| call_of(piece, function).is_some())
}

/// A content as it is written inside a bracket: in the line, or on lines of its own when it is
/// several paragraphs.
fn inside(content: &Content) -> String {
    if content.pieces.iter().any(|piece| matches!(piece, Piece::Break) || is_placed(piece)) {
        // The bracket closes right after the last word: a line end there would be a space, by
        // which the sign at the end of a proof can go to a line of its own.
        return format!("\n{}", blocks(content));
    }
    let mut out = Readable::inside();
    out.content(content);
    out.text
}

/// Paragraphs and other blocks, each at the start of a line.
fn blocks(content: &Content) -> String {
    let mut out = Readable::default();
    out.content(content);
    out.text.trim_end().to_string()
}

/// The characters of a line, without the marks.
fn width(line: &str) -> usize {
    line.chars().filter(|c| !places::is_mark(*c)).count()
}

/// A value as code, starting `indent` characters from the margin: on one line when it is short.
fn code(value: &Value, indent: usize) -> String {
    let line = flat(value);
    if width(&line) + indent <= WIDTH {
        return line;
    }
    let (edge, inner) = (" ".repeat(indent), " ".repeat(indent + 2));
    // One line for each part, with a comma after the last too.
    let lines = |parts: Vec<String>| parts.into_iter().map(|part| format!("{inner}{part},\n")).collect::<String>();
    match value {
        Value::Array(values) if !values.is_empty() => {
            format!("(\n{}{edge})", lines(values.iter().map(|value| code(value, indent + 2)).collect()))
        }
        Value::Dict(pairs) if !pairs.is_empty() => {
            let one = |(name, value): &(String, Value)| format!("{}: {}", key(name), code(value, indent + 2));
            format!("(\n{}{edge})", lines(pairs.iter().map(one).collect()))
        }
        Value::Call(call) if escape::is_name(&call.function) => {
            let (args, last) = trailing(call);
            let short = args.iter().map(|arg| argument(arg, &flat)).collect::<Vec<_>>().join(", ");
            if args.is_empty() || (!last.is_empty() && width(&short) + indent <= WIDTH) {
                return line;
            }
            let args = args.iter().map(|arg| argument(arg, &|value| code(value, indent + 2))).collect();
            format!("{}(\n{}{edge}){last}", call.function, lines(args))
        }
        Value::Content(content) => match only(content) {
            Some(Piece::Value(value @ Value::Call(call))) if !has_marks(call) => code(value, indent),
            _ => line,
        },
        _ => line,
    }
}

/// A value as code, on one line but for the paragraphs of a content.
fn flat(value: &Value) -> String {
    match value {
        Value::Array(values) => {
            let parts: Vec<String> = values.iter().map(flat).collect();
            // A list of one takes a comma, without which the brackets would only group.
            format!("({}{})", parts.join(", "), if parts.len() == 1 { "," } else { "" })
        }
        Value::Dict(pairs) if !pairs.is_empty() => {
            let parts: Vec<String> =
                pairs.iter().map(|(name, value)| format!("{}: {}", key(name), flat(value))).collect();
            format!("({})", parts.join(", "))
        }
        Value::Call(call) if escape::is_name(&call.function) => {
            let (args, last) = trailing(call);
            if args.is_empty() && !last.is_empty() {
                return format!("{}{last}", call.function);
            }
            let args: Vec<String> = args.iter().map(|arg| argument(arg, &flat)).collect();
            format!("{}({}){last}", call.function, args.join(", "))
        }
        Value::Content(content) => match only(content) {
            // Code inside code needs no bracket: `box(decker.picture("a.png"))`.
            Some(Piece::Value(value @ Value::Call(call))) if !has_marks(call) => flat(value),
            Some(Piece::Math { source, display }) => {
                let mut math = String::new();
                write_math(source, *display, &mut math);
                math
            }
            _ => format!("[{}]", inside(content)),
        },
        // What has no parts is written as it is for decker.
        _ => {
            let mut out = String::new();
            value.write(&mut out, &mut Sink::default());
            out
        }
    }
}

/// Whether a call has marks of its own in a text: `*bold*`.
fn has_marks(call: &Call) -> bool {
    matches!(call.function.as_str(), "strong" | "emph" | "heading" | "list" | "enum")
}

/// The arguments of a call, and the contents that can come after its bracket: `f(x)[text]`,
/// `list[one][two]`, as they are written there.
fn trailing(call: &Call) -> (&[Arg], String) {
    let bracket = |arg: &Arg| match (&arg.name, &arg.value) {
        (None, Value::Content(content)) => match only(content) {
            Some(piece @ Piece::Value(Value::Call(call))) if !has_marks(call) && !is_placed(piece) => None,
            Some(Piece::Math { .. }) => None,
            _ => Some(format!("[{}]", inside(content))),
        },
        _ => None,
    };
    let mut args = call.args.as_slice();
    let mut after = String::new();
    while let Some((written, before)) = args.split_last().and_then(|(last, before)| Some((bracket(last)?, before))) {
        after.insert_str(0, &written);
        args = before;
    }
    (args, after)
}

/// An argument, its value written by `write`. A name that is not one is left out, as in
/// `Call::write`.
fn argument(arg: &Arg, write: &dyn Fn(&Value) -> String) -> String {
    match arg.name.as_deref().filter(|name| escape::is_name(name) && !name.contains('.')) {
        Some(name) => format!("{name}: {}", write(&arg.value)),
        None => write(&arg.value),
    }
}

/// The name of a value in a dictionary: in quotes only when it has to be.
fn key(name: &str) -> String {
    /// The words of Typst that cannot be a name.
    const KEPT: [&str; 20] = [
        "none", "auto", "true", "false", "not", "and", "or", "let", "set", "show", "context", "if", "else", "for",
        "in", "while", "break", "continue", "return", "import",
    ];
    if escape::is_name(name) && !name.contains('.') && !KEPT.contains(&name) && !matches!(name, "include" | "as") {
        return name.to_string();
    }
    let mut out = String::new();
    escape::string(name, &mut out);
    out
}

//! Writing a text as inline Markdown.
//!
//! The writer goes through the elements once, keeping a stack of the marks that are open
//! (bold, a link, a span…). Before each element it closes the marks that element does not
//! have and opens the ones it adds. Two things make the result read well in other tools:
//!
//! - **Spaces float out of emphasis.** Markdown does not read `**cold **water` as bold, so
//!   a space at the edge of a bold, italic, struck, raised or lowered run is written
//!   outside the mark: `**cold** water`. The space is no longer bold when read back, which
//!   nobody can see.
//! - **One sentence per line.** A space that ends a sentence, outside any mark, becomes a
//!   line break in the file; Markdown reads it back as a space.

use crate::inline::{Change, Inline, InlineKind, Revision, Run};
use crate::style::{CharStyle, Script};
use crate::text::Text;

use super::atoms;
use super::attrs::Attrs;
use super::keys;

/// What is written between a mark that closes and the same mark opening again at once:
/// an empty span, which prints nothing. Without it `***a***` followed by `*b*` would read
/// as one run of four stars.
const SEPARATOR: &str = "[]{}";

/// A mark that can be open around what is being written.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Mark {
    /// A tracked change: `[…]{.insertion author="…"}`.
    Revision(Revision),
    /// The passage of a comment: `[…]{.comment id="3"}`.
    Comment(u64),
    /// A link: `[…](target)`.
    Link(String),
    /// A span with attributes, already written: `[…]{.underline}`.
    Span(String),
    /// `**…**`
    Bold,
    /// `*…*`
    Italic,
    /// `~~…~~`
    Strike,
    /// `^…^`
    Superscript,
    /// `~…~`
    Subscript,
}

impl Mark {
    /// Whether the mark is written with brackets. The others are written with the same
    /// sign before and after, and must hug the text: no space just inside them.
    fn is_bracket(&self) -> bool {
        matches!(self, Mark::Revision(_) | Mark::Comment(_) | Mark::Link(_) | Mark::Span(_))
    }

    /// What opens the mark.
    fn opener(&self) -> &'static str {
        match self {
            Mark::Revision(_) | Mark::Comment(_) | Mark::Link(_) | Mark::Span(_) => "[",
            Mark::Bold => "**",
            Mark::Italic => "*",
            Mark::Strike => "~~",
            Mark::Superscript => "^",
            Mark::Subscript => "~",
        }
    }

    /// What closes the mark.
    fn closer(&self) -> String {
        match self {
            Mark::Revision(revision) => format!("]{}", revision_attrs(revision).write()),
            Mark::Comment(id) => format!("]{{.comment id=\"{id}\"}}"),
            Mark::Link(target) => format!("]({})", atoms::escape(target, &['(', ')'])),
            Mark::Span(attrs) => format!("]{attrs}"),
            _ => self.opener().to_string(),
        }
    }
}

/// The attributes that record a tracked change.
fn revision_attrs(revision: &Revision) -> Attrs {
    let mut attrs = Attrs::default();
    attrs.class(match revision.change {
        Change::Inserted => "insertion",
        Change::Deleted => "deletion",
    });
    if !revision.author.is_empty() {
        attrs.pair("author", &revision.author);
    }
    if !revision.date.is_empty() {
        attrs.pair("date", &revision.date);
    }
    attrs
}

/// The marks of an element in a style, as its bracket marks (outermost first) and its other marks.
/// `code_as_class` says the run's code style is written as a class of its span, which is
/// the case when its text cannot stand between backticks.
fn marks_of(style: &CharStyle, inline: &Inline, code_as_class: bool) -> (Vec<Mark>, Vec<Mark>) {
    let mut brackets = Vec::new();
    // `extend` adds each item of what it is given; an `Option` gives one item or none.
    brackets.extend(inline.revision.clone().map(Mark::Revision));
    brackets.extend(inline.comments.iter().map(|id| Mark::Comment(*id)));
    brackets.extend(style.link.clone().map(Mark::Link));
    let mut attrs = Attrs::default();
    for (on, class) in [(style.underline, "underline"), (style.small_caps, "smallcaps"), (code_as_class, "code")] {
        if on {
            attrs.class(class);
        }
    }
    if let Some(name) = &style.named {
        attrs.pair("style", name);
    }
    if let Some(tag) = &style.language {
        attrs.pair("lang", tag);
    }
    if let Some(color) = style.color {
        attrs.pair("color", &color.to_string());
    }
    if let Some(color) = style.highlight {
        attrs.pair("highlight", &color.to_string());
    }
    if let Some(unread) = &style.unread {
        attrs.add(unread);
    }
    if !attrs.is_empty() {
        brackets.push(Mark::Span(attrs.write()));
    }
    let script = match style.script {
        Script::Normal => None,
        Script::Superscript => Some(Mark::Superscript),
        Script::Subscript => Some(Mark::Subscript),
    };
    let switches = [(style.bold, Mark::Bold), (style.italic, Mark::Italic), (style.strike, Mark::Strike)];
    let mut others: Vec<Mark> = switches.into_iter().filter(|(on, _)| *on).map(|(_, mark)| mark).collect();
    others.extend(script);
    (brackets, others)
}

/// The state of the writing.
pub(super) struct Writer {
    /// What is written so far.
    out: String,
    /// The marks open now, outermost first: bracket marks, then the others.
    stack: Vec<Mark>,
    /// Spaces read at the end of a run and not written yet: they go after the marks that
    /// close, so that they float out of emphasis.
    pending: String,
    /// The places in `out` of the spaces that may become line breaks: those written while
    /// no mark was open.
    breaks: Vec<usize>,
    /// Whether everything must stay on one line (a heading, a table cell, a note).
    one_line: bool,
    /// The non-bracket marks closed since something else was last written, with the length
    /// `out` had after the last of them: used to tell when a mark closes and opens again
    /// at once.
    closed: (Vec<Mark>, usize),
    /// Where the `@` of a bare name starts, when `out` ends with that name. Text that
    /// would continue the name makes it go in braces.
    bare_name: Option<usize>,
    /// Whether nothing is written yet on the current line: a character that would start a
    /// block there (`#`, `-`…) is then written with a backslash.
    line_start: bool,
}

impl Writer {
    /// A writer with nothing written.
    pub fn new(one_line: bool) -> Writer {
        Writer {
            out: String::new(),
            stack: Vec::new(),
            pending: String::new(),
            breaks: Vec::new(),
            one_line,
            closed: (Vec::new(), usize::MAX),
            bare_name: None,
            line_start: true,
        }
    }

    /// Writes a whole text and gives the Markdown.
    pub fn write(mut self, text: &Text) -> String {
        for inline in text.inlines() {
            match &inline.kind {
                InlineKind::Run(run) => self.run(run, inline),
                _ => self.atom(inline),
            }
        }
        self.close_down_to(0);
        self.end_spaces();
        // A backslash with no line after it would be read as one: the last break has its other form.
        if self.line_start && self.out.ends_with("\\\n") {
            self.out.truncate(self.out.len() - 2);
            self.out.push_str("<br>");
        }
        with_sentence_breaks(&self.out, &self.breaks)
    }

    /// Writes a run of characters.
    fn run(&mut self, run: &Run, inline: &Inline) {
        // Code is written between backticks, exactly as it is, when it holds none.
        let backticks = run.style.code && !run.text.contains('`');
        let (brackets, others) = marks_of(&run.style, inline, run.style.code && !backticks);
        if backticks {
            self.transition(&brackets, &others, "");
            self.put(&format!("`{}`", run.text));
            return;
        }
        // The spaces at both ends, and what is between them.
        let core = run.text.trim();
        let lead = &run.text[..run.text.len() - run.text.trim_start().len()];
        let trail = &run.text[run.text.trim_end().len()..];
        if core.is_empty() {
            self.spaces(&brackets, &run.text);
            return;
        }
        self.transition(&brackets, &others, lead);
        let in_script = run.style.script != Script::Normal;
        let track = self.stack.is_empty() && !self.one_line;
        let (mut escaped, mut spaces) = atoms::escape_text(core, in_script);
        if self.line_start {
            if let Some(at) = atoms::line_start_guard(&escaped) {
                escaped.insert(at, '\\');
                // The spaces after the backslash moved by one.
                spaces.iter_mut().filter(|space| **space >= at).for_each(|space| *space += 1);
            }
        }
        let start = self.put(&escaped);
        if track {
            self.breaks.extend(spaces.iter().map(|space| start + space));
        }
        self.pending = trail.to_string();
    }

    /// Writes a run made of spaces only. It opens no emphasis: if the brackets around it
    /// are those already open, the spaces simply wait to be written.
    fn spaces(&mut self, brackets: &[Mark], spaces: &str) {
        let open: Vec<&Mark> = self.stack.iter().filter(|mark| mark.is_bracket()).collect();
        // `iter().eq` compares two sequences item by item.
        if !open.into_iter().eq(brackets.iter()) {
            self.transition(brackets, &[], "");
        }
        self.pending.push_str(spaces);
    }

    /// Writes an atom.
    fn atom(&mut self, inline: &Inline) {
        let (brackets, _) =
            marks_of(&CharStyle { unread: inline.unread.clone(), ..CharStyle::default() }, inline, false);
        self.transition(&brackets, &[], "");
        match &inline.kind {
            InlineKind::Run(_) => {}
            InlineKind::Math(math) => self.put_markup(&atoms::math(&math.source)),
            InlineKind::Note(note) => self.put_markup(&format!("^[{}]", Writer::new(true).write(&note.content))),
            InlineKind::Citation(citation) => match atoms::citation(citation) {
                atoms::Written::Bare { minus, name } => self.bare(minus, &name, ""),
                atoms::Written::BareWithLocator { name, locator } => self.bare(false, &name, &locator),
                atoms::Written::Markup(markup) => self.put_markup(&markup),
            },
            InlineKind::Reference(reference) => match atoms::reference(reference) {
                atoms::Written::Markup(markup) => self.put_markup(&markup),
                atoms::Written::Bare { minus, name } => self.bare(minus, &name, ""),
                atoms::Written::BareWithLocator { name, .. } => self.bare(false, &name, ""),
            },
            InlineKind::Acronym(acronym) => match atoms::acronym(acronym) {
                Some(markup) => self.put_markup(&markup),
                None => self.bare(false, &acronym.key, ""),
            },
            InlineKind::IndexMark(mark) => self.put_markup(&atoms::index_mark(mark)),
            InlineKind::LineBreak if self.one_line => self.put_markup("<br>"),
            InlineKind::LineBreak => {
                self.put_markup("\\\n");
                self.line_start = true;
            }
        }
    }

    /// Writes a name after `@`, bare: `@name`, `-@name`, `@name [locator]`.
    fn bare(&mut self, minus: bool, name: &str, locator: &str) {
        self.flush();
        // `@` after a letter is an e-mail address, not a name: keep them apart.
        if self.out.chars().last().is_some_and(char::is_alphanumeric) {
            self.put(SEPARATOR);
        }
        // A hyphen just before would read as the `-@name` form: write it `\-`.
        // (unless it already has one, from starting a line: an odd number of backslashes
        // before it means the last of them is its own).
        if !minus && self.out.ends_with('-') {
            let before = &self.out[..self.out.len() - 1];
            let backslashes = before.chars().rev().take_while(|c| *c == '\\').count();
            if backslashes % 2 == 0 {
                self.out.insert(before.len(), '\\');
            }
        }
        let written = keys::write_name(name);
        let start = self.put(&format!("{}{written}", if minus { "-" } else { "" }));
        if locator.is_empty() {
            // Remember where the `@` is, in case what follows would continue the name.
            self.bare_name = (!written.starts_with("@{")).then_some(start + usize::from(minus));
        } else {
            self.put(&format!(" [{locator}]"));
        }
    }

    /// Closes and opens marks so that exactly `brackets` then `others` are open, and
    /// writes `lead`, the spaces that start the run, inside the brackets and outside the
    /// other marks.
    fn transition(&mut self, brackets: &[Mark], others: &[Mark], lead: &str) {
        let open_brackets = self.stack.iter().take_while(|mark| mark.is_bracket()).count();
        // How many of the open brackets are also wanted, from the outermost.
        let common = self.stack.iter().zip(brackets).take_while(|(open, wanted)| open == wanted).count();
        if common < open_brackets || brackets.len() > open_brackets {
            // The brackets change: everything inside them closes.
            self.close_down_to(common);
        } else {
            // The same brackets: keep the other marks that continue, as far as the first
            // that does not.
            let kept = self.stack[open_brackets..].iter().take_while(|mark| others.contains(mark)).count();
            self.close_down_to(open_brackets + kept);
        }
        // The brackets still to open: none when the brackets did not change.
        let open_brackets = self.stack.iter().take_while(|mark| mark.is_bracket()).count();
        for mark in &brackets[open_brackets..] {
            self.flush();
            self.put(mark.opener());
            self.stack.push(mark.clone());
        }
        self.flush();
        self.put_spaces(lead);
        let opening: Vec<&Mark> = others.iter().filter(|mark| !self.stack.contains(mark)).collect();
        let reopens = self.closed.1 == self.out.len() && opening.iter().any(|mark| self.closed.0.contains(mark));
        if reopens {
            self.put(SEPARATOR);
        }
        for mark in opening {
            self.put(mark.opener());
            self.stack.push(mark.clone());
        }
    }

    /// Closes the innermost marks until `count` are left open.
    fn close_down_to(&mut self, count: usize) {
        while self.stack.len() > count {
            // `pop` takes the last item; the stack is not empty here, so there is one.
            let Some(mark) = self.stack.pop() else { break };
            if mark.is_bracket() {
                // The waiting spaces were inside the bracket: write them there.
                self.flush();
                self.put(&mark.closer());
            } else {
                if self.closed.1 != self.out.len() {
                    self.closed.0.clear();
                }
                self.put(&mark.closer());
                self.closed.0.push(mark);
                self.closed.1 = self.out.len();
            }
        }
    }

    /// Writes the spaces that were waiting.
    fn flush(&mut self) {
        let pending = std::mem::take(&mut self.pending);
        self.put_spaces(&pending);
    }

    /// Writes the spaces that were waiting at the end of the text. A reader drops ordinary spaces there;
    /// one of another kind (a space that does not break) was put on purpose, and a span keeps it. On one
    /// line (a note, a cell) all are kept: what is around the text says where it ends.
    fn end_spaces(&mut self) {
        let pending = std::mem::take(&mut self.pending);
        let kept = if self.one_line { pending.as_str() } else { pending.trim_end_matches(' ') };
        if kept.ends_with(' ') {
            self.put_spaces(kept);
        } else if let Some((at, last)) = kept.char_indices().next_back() {
            self.put_spaces(&kept[..at]);
            self.put(&format!("[{last}]{{}}"));
        }
    }

    /// Writes spaces, noting those that may become line breaks. At the start of a line they are written as
    /// at the end of the text (see [`Writer::end_spaces`]).
    fn put_spaces(&mut self, spaces: &str) {
        let mut spaces = spaces;
        if self.line_start && !(self.one_line && spaces.starts_with(' ')) {
            spaces = spaces.trim_start_matches(' ');
            let mut inside = spaces.chars();
            if let Some(first) = inside.next() {
                self.put(&format!("[{first}]{{}}"));
                spaces = inside.as_str();
            }
        }
        if spaces.is_empty() {
            return;
        }
        // Inside raised or lowered text a space is written `\ `, as in `escape_text`.
        if self.stack.iter().any(|mark| matches!(mark, Mark::Superscript | Mark::Subscript)) {
            self.put(&spaces.replace(' ', "\\ "));
            return;
        }
        let track = self.stack.is_empty() && !self.one_line;
        let start = self.put(spaces);
        if track {
            let places = spaces.char_indices().filter(|(_, c)| *c == ' ').map(|(at, _)| start + at);
            self.breaks.extend(places);
        }
    }

    /// Writes markup that cannot be mistaken at the start of a line.
    fn put_markup(&mut self, markup: &str) {
        self.flush();
        self.put(markup);
    }

    /// Appends to the output and gives the place where the text landed. Everything written
    /// goes through here, so that a bare name just before is protected when the text would
    /// continue it.
    fn put(&mut self, text: &str) -> usize {
        if let Some(at) = self.bare_name.take() {
            // The reader takes a name as far as it can: over any punctuation of names, as
            // long as a letter or digit follows. So does this check.
            let after_punctuation = text.chars().find(|c| !keys::is_name_inside(*c) || keys::is_name_end(*c));
            let continues = after_punctuation.is_some_and(keys::is_name_end);
            if continues {
                self.out.insert(at + 1, '{');
                self.out.push('}');
            }
        }
        if !text.is_empty() {
            self.line_start = false;
        }
        // After a closing bracket, `(` would make a link of it and `{` a span.
        if self.out.ends_with(']') && text.starts_with(['(', '{']) {
            self.out.push('\\');
        }
        // An exclamation mark before a bracket would make a picture of a link.
        if self.out.ends_with('!') && !self.out.ends_with("\\!") && text.starts_with('[') {
            let at = self.out.len() - 1;
            self.out.insert(at, '\\');
        }
        let start = self.out.len();
        self.out.push_str(text);
        start
    }
}

/// Turns into line breaks the spaces, among those at `places`, that end a sentence: a
/// space after `.`, `?` or `!` (and closing quotes or brackets) and before a capital
/// letter or an opening quote or bracket.
///
/// Starting each line this way also guarantees that no line starts with a
/// character Markdown reads as the start of a block.
fn with_sentence_breaks(written: &str, places: &[usize]) -> String {
    let mut result = String::with_capacity(written.len());
    for (at, c) in written.char_indices() {
        let breaks = c == ' '
            && places.contains(&at)
            && ends_sentence(&written[..at])
            && written[at + 1..].chars().next().is_some_and(starts_sentence);
        result.push(if breaks { '\n' } else { c });
    }
    result
}

/// Whether a character can start a sentence, and so a line: a capital letter, or an opening
/// quote or parenthesis.
fn starts_sentence(c: char) -> bool {
    c.is_uppercase() || matches!(c, '"' | '“' | '«' | '(')
}

/// Whether what is written so far ends a sentence.
fn ends_sentence(before: &str) -> bool {
    let closers = [')', ']', '"', '\'', '”', '’', '»', '*'];
    let text = before.trim_end_matches(closers);
    let mut backwards = text.chars().rev();
    let (last, previous, earlier) = (backwards.next(), backwards.next(), backwards.next());
    match last {
        Some('?' | '!' | '…') => true,
        // "J. Smith": a full stop after a lone capital is an initial, not an end.
        Some('.') => !(previous.is_some_and(char::is_uppercase) && !earlier.is_some_and(char::is_alphanumeric)),
        _ => false,
    }
}

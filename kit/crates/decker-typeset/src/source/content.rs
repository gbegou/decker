//! Content: what is written where Typst expects markup.
//!
//! The other half of `value.rs`. Besides writing the markup, it notes where each character of the
//! document went ([`Placed`]): that is what later turns a click on a page into a place in the
//! document, and a place into a caret.

use std::ops::Range;

use super::escape;
use super::value::{Call, Value};
use crate::own_code::marked;

/// Markup: text, and values among it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Content {
    /// The pieces, in order.
    pub pieces: Vec<Piece>,
}

/// One piece of markup.
#[derive(Debug, Clone, PartialEq)]
pub enum Piece {
    /// Characters, printed as they are (the writer escapes them).
    Text {
        /// The characters.
        text: String,
        /// Where they come from in the document, when they can be edited there.
        origin: Option<Origin>,
    },
    /// A value among the text: `#strong[…]`, `#decker.figure(…)`.
    Value(Value),
    /// Typst that a person wrote: it may do anything (`own_code.rs`).
    Own(String),
    /// A formula: `$x^2$`. The source is Typst's math syntax, written by the author.
    Math {
        /// The formula, without its dollars.
        source: String,
        /// On a line of its own (`$ x $`) rather than in the text.
        display: bool,
    },
    /// Something that takes one place in a text of the document, whatever it prints: a
    /// formula, a citation, a note.
    Atom {
        /// What is printed.
        content: Content,
        /// The place it takes (the `offset` is that place).
        origin: Origin,
    },
    /// A label on what comes just before: `<fig:tank>`. One with other characters is
    /// written as a call, `#label("a/b");`.
    Label(String),
    /// A function applied to all that follows: `#show: decker.document.with(…)`. The
    /// call is written with `.with`, which gives the function with its arguments set.
    Rule(Call),
    /// A part of the content whose place in the source is wanted: a block of the
    /// document.
    Region {
        /// The part.
        content: Content,
        /// The number it is known by to whoever builds the content.
        tag: usize,
    },
    /// A place to be told of in the source ([`Rendered::marks`]). It writes nothing.
    Mark,
    /// The end of a paragraph: an empty line.
    Break,
    /// Typst markup written by the author (a raw block), put in as it is.
    Markup(String),
}

/// Where a piece of text comes from: which text of the document, and from which
/// character on.
///
/// The number of a text is given by whoever builds the content, who keeps the list of
/// what each number stands for (a block and one of its parts).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Origin {
    /// The number of the text.
    pub text: usize,
    /// The offset in it of the first character of the piece.
    pub offset: usize,
}

/// Where characters of the document went in the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed {
    /// The bytes of the source they take.
    pub source: Range<usize>,
    /// The number of the text they come from.
    pub text: usize,
    /// The offset in that text of the first of them.
    pub offset: usize,
    /// How many characters they are. An escaped character takes two bytes or more in the
    /// source and is one character.
    pub chars: usize,
    /// The source is that of an atom: whatever is drawn from it stands for one place.
    pub atom: bool,
}

/// Source, and where the characters of the document went in it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Rendered {
    /// The Typst source.
    pub text: String,
    /// The places of the texts that have an [`Origin`], in the order of the source.
    pub placed: Vec<Placed>,
    /// The places of the [`Piece::Region`]s, with their tags, in the order they start.
    pub regions: Vec<(Range<usize>, usize)>,
    /// The places of the [`Piece::Mark`]s, in order.
    pub marks: Vec<usize>,
}

/// What the writer notes as it goes.
#[derive(Debug, Default)]
pub(super) struct Sink {
    /// The places of the texts.
    placed: Vec<Placed>,
    /// The places of the regions.
    regions: Vec<(Range<usize>, usize)>,
    /// The places of the marks.
    marks: Vec<usize>,
}

impl Content {
    /// Empty content.
    pub fn new() -> Content {
        Content::default()
    }

    /// Whether there is nothing in it.
    pub fn is_empty(&self) -> bool {
        self.pieces.is_empty()
    }

    /// Adds characters that come from nowhere in the document (a word decker adds).
    pub fn text(&mut self, text: &str) {
        if !text.is_empty() {
            self.pieces.push(Piece::Text { text: text.to_string(), origin: None });
        }
    }

    /// Adds characters of a text of the document.
    pub fn text_from(&mut self, text: &str, origin: Origin) {
        if !text.is_empty() {
            self.pieces.push(Piece::Text { text: text.to_string(), origin: Some(origin) });
        }
    }

    /// Adds a value: a call, most often.
    pub fn value(&mut self, value: impl Into<Value>) {
        self.pieces.push(Piece::Value(value.into()));
    }

    /// Adds a formula.
    pub fn math(&mut self, source: &str, display: bool) {
        self.pieces.push(Piece::Math { source: source.to_string(), display });
    }

    /// Adds something that takes one place in a text of the document.
    pub fn atom(&mut self, content: Content, origin: Origin) {
        self.pieces.push(Piece::Atom { content, origin });
    }

    /// Labels what comes just before.
    pub fn label(&mut self, label: &str) {
        self.pieces.push(Piece::Label(label.to_string()));
    }

    /// Applies a function to all that follows.
    pub fn rule(&mut self, call: Call) {
        self.pieces.push(Piece::Rule(call));
    }

    /// Adds a part whose place in the source is wanted.
    pub fn region(&mut self, content: Content, tag: usize) {
        self.pieces.push(Piece::Region { content, tag });
    }

    /// Notes this place of the source.
    pub fn mark(&mut self) {
        self.pieces.push(Piece::Mark);
    }

    /// Ends the paragraph.
    pub fn paragraph_break(&mut self) {
        self.pieces.push(Piece::Break);
    }

    /// Adds all of another content.
    pub fn append(&mut self, other: Content) {
        self.pieces.extend(other.pieces);
    }

    /// The content inside a call of a function: `strong[…]` is
    /// `content.inside("strong")`.
    #[must_use]
    pub fn inside(self, function: &str) -> Content {
        let mut outer = Content::new();
        outer.value(Call::new(function).arg(self));
        outer
    }

    /// Shows each piece to `look`, those inside the others too.
    pub(crate) fn visit(&self, look: &mut dyn FnMut(&Piece)) {
        for piece in &self.pieces {
            look(piece);
            match piece {
                Piece::Atom { content, .. } | Piece::Region { content, .. } => content.visit(look),
                Piece::Value(value) => value.visit(look),
                Piece::Rule(call) => call.args.iter().for_each(|arg| arg.value.visit(look)),
                _ => {}
            }
        }
    }

    /// Writes the content as Typst source.
    pub fn render(&self) -> Rendered {
        let mut text = String::new();
        let mut sink = Sink::default();
        self.write(&mut text, &mut sink);
        Rendered { text, placed: sink.placed, regions: sink.regions, marks: sink.marks }
    }

    /// Writes the content as markup at the end of `out`.
    pub(super) fn write(&self, out: &mut String, sink: &mut Sink) {
        for piece in &self.pieces {
            match piece {
                Piece::Text { text, origin } => write_text(text, *origin, out, sink),
                Piece::Value(value) => {
                    // In markup, `#` starts code and `;` ends it: without the `;`, a
                    // bracket that follows would be read as part of the code.
                    out.push('#');
                    value.write(out, sink);
                    out.push(';');
                }
                Piece::Math { source, display } => write_math(source, *display, out),
                Piece::Atom { content, origin } => {
                    // The note is made first and completed after: those of what is
                    // inside the atom (the text of a note) then come after it, in the
                    // order of the source.
                    let (at, start) = (sink.placed.len(), out.len());
                    let (text, offset) = (origin.text, origin.offset);
                    sink.placed.push(Placed { source: start..start, text, offset, chars: 1, atom: true });
                    content.write(out, sink);
                    sink.placed[at].source.end = out.len();
                }
                Piece::Label(label) => {
                    if escape::is_label(label) {
                        out.push('<');
                        out.push_str(label);
                        out.push('>');
                    } else if !label.is_empty() {
                        // Other characters, in a file made elsewhere: the same call that a
                        // reference to it makes (`value.rs`), or it would lead nowhere.
                        out.push('#');
                        Value::Label(label.clone()).write(out, sink);
                        out.push(';');
                    }
                }
                Piece::Rule(call) => {
                    let with = Call { function: format!("{}.with", call.function), args: call.args.clone() };
                    out.push_str("#show: ");
                    with.write(out, sink);
                    out.push('\n');
                }
                Piece::Region { content, tag } => {
                    let (at, start) = (sink.regions.len(), out.len());
                    sink.regions.push((start..start, *tag));
                    content.write(out, sink);
                    sink.regions[at].0.end = out.len();
                }
                Piece::Mark => sink.marks.push(out.len()),
                Piece::Break => out.push_str("\n\n"),
                Piece::Markup(markup) => out.push_str(markup),
                Piece::Own(typst) => out.push_str(&marked(typst)),
            }
        }
    }
}

/// Writes a formula between its dollars. Spaces inside the dollars are what makes Typst
/// set it on a line of its own.
pub(super) fn write_math(source: &str, display: bool, out: &mut String) {
    let source = source.trim();
    out.push('$');
    if display {
        out.push(' ');
    }
    out.push_str(source);
    // A formula that ends with a backslash would escape the closing dollar.
    if source.ends_with('\\') || display {
        out.push(' ');
    }
    out.push('$');
}

/// Writes characters as markup, escaped, and notes where they went.
///
/// The notes follow how Typst reads the result: a stretch of ordinary characters is one
/// thing for it, and each escaped character another. Line ends become spaces: a text of
/// the document is one line.
fn write_text(text: &str, origin: Option<Origin>, out: &mut String, sink: &mut Sink) {
    let chars: Vec<char> = text.chars().map(|c| if c == '\n' || c == '\r' { ' ' } else { c }).collect();
    // The stretch of ordinary characters being written: where it started in the source,
    // and at which character.
    let mut stretch: Option<(usize, usize)> = None;
    let mut note = |source: Range<usize>, first: usize, count: usize| {
        if let Some(origin) = origin {
            let (text, offset) = (origin.text, origin.offset + first);
            sink.placed.push(Placed { source, text, offset, chars: count, atom: false });
        }
    };
    for (index, &c) in chars.iter().enumerate() {
        let before = index.checked_sub(1).map(|at| chars[at]);
        if escape::needs_backslash(before, c, chars.get(index + 1).copied()) {
            if let Some((start, first)) = stretch.take() {
                note(start..out.len(), first, index - first);
            }
            let start = out.len();
            out.push('\\');
            out.push(c);
            note(start..out.len(), index, 1);
        } else {
            stretch.get_or_insert((out.len(), index));
            out.push(c);
        }
    }
    if let Some((start, first)) = stretch {
        note(start..out.len(), first, chars.len() - first);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_written_as_code() {
        let call = Call::new("decker.figure")
            .arg(Value::Label("fig:tank".into()))
            .named("width", Value::Percent(60.0))
            .named("gap", Value::Pt(-2.5))
            .named("panels", vec![Value::string("a \"b\"")])
            .named("options", Value::dict([("top", Value::Em(1.0)), ("auto", Value::Auto)]))
            .named("empty", Value::Dict(Vec::new()))
            .named("none", Value::Array(Vec::new()))
            .arg(true);
        let mut content = Content::new();
        content.value(call);
        assert_eq!(
            content.render().text,
            "#decker.figure(<fig:tank>, width: 60%, gap: (-2.5pt), panels: (\"a \\\"b\\\"\",), \
             options: (\"top\": 1em, \"auto\": auto), empty: (:), none: (), true);"
        );
    }

    #[test]
    fn what_typst_could_not_read_is_written_as_none_and_odd_labels_as_calls() {
        let mut content = Content::new();
        content.value(Value::name("not a name"));
        content.value(Value::Label("a b".into()));
        content.value(Value::Float(f64::NAN));
        content.value(Call::new("f(x)"));
        content.value(Call::new("f").named("a b", 1_i64));
        assert_eq!(content.render().text, "#none;#label(\"a b\");#0;#none;#f(1);");
    }

    #[test]
    fn text_is_escaped_and_its_place_is_noted() {
        let mut content = Content::new();
        content.text("See ");
        content.text_from("a*b é", Origin { text: 7, offset: 10 });
        let rendered = content.render();
        assert_eq!(rendered.text, "See a\\*b é");
        let placed = |source: Range<usize>, offset, chars| Placed { source, text: 7, offset, chars, atom: false };
        // "a", then the escaped star, then "b é" (the é takes two bytes).
        assert_eq!(rendered.placed, [placed(4..5, 10, 1), placed(5..7, 11, 1), placed(7..11, 12, 3)]);
    }

    #[test]
    fn an_atom_is_one_place_and_what_is_inside_it_has_its_own() {
        let mut formula = Content::new();
        formula.math("x", false);
        let mut note_text = Content::new();
        note_text.text_from("See", Origin { text: 2, offset: 0 });
        let mut content = Content::new();
        content.text_from("a", Origin { text: 1, offset: 0 });
        content.atom(formula, Origin { text: 1, offset: 1 });
        content.atom(note_text.inside("footnote"), Origin { text: 1, offset: 2 });
        let rendered = content.render();
        assert_eq!(rendered.text, "a$x$#footnote([See]);");
        let placed: Vec<_> = rendered.placed.iter().map(|p| (p.source.clone(), p.text, p.offset, p.atom)).collect();
        assert_eq!(placed, [(0..1, 1, 0, false), (1..4, 1, 1, true), (4..21, 1, 2, true), (15..18, 2, 0, false)]);
    }

    #[test]
    fn labels_rules_and_regions() {
        let mut heading = Content::new();
        heading.value(Call::new("heading").arg(Content::new()));
        heading.label("sec:one");
        heading.label("not a label");
        let mut content = Content::new();
        content.rule(Call::new("decker.document").named("columns", 2));
        content.region(heading, 5);
        let rendered = content.render();
        assert_eq!(
            rendered.text,
            "#show: decker.document.with(columns: 2)\n#heading([]);<sec:one>#label(\"not a label\");"
        );
        assert_eq!(rendered.regions, [(40..84, 5)]);
    }

    #[test]
    fn content_nests_in_calls_and_formulas_keep_their_source() {
        let mut inner = Content::new();
        inner.text_from("bold", Origin { text: 0, offset: 0 });
        let mut content = inner.inside("strong");
        content.text("(not an argument)");
        content.math("x^2", false);
        content.paragraph_break();
        content.math(" E = m c^2 ", true);
        let rendered = content.render();
        assert_eq!(rendered.text, "#strong([bold]);(not an argument)$x^2$\n\n$ E = m c^2 $");
        assert_eq!(rendered.placed[0].source, 9..13);
    }
}

//! A text, element by element: runs with their style, formulas, notes, citations,
//! references.
//!
//! What is written is a tree of Typst ([`Content`], [`Call`]), not a string: a `#` or a `$` the
//! person typed in a text is printed, never read as Typst code. Each piece keeps its [`Origin`] (which text, which character),
//! from which `geometry` finds the letter under a click and the place of the caret.
//!
//! Typst refuses the whole document for a formula it cannot read or a reference to nothing. So these
//! are looked for here, before Typst sees them, and written as what a person can recognize: the
//! source of the formula, the missing label.

use std::borrow::Cow;

use decker_doc::{InSentence, Part, Says, Target};
use decker_layout::{Counted, NameStyle};
use decker_text::language::{apostrophes, french_spaces, has_decimal_comma, is_french};
use decker_text::{
    Acronym, AcronymForm, Change, CharStyle, Inline, InlineKind, Note, Reference, Revision, Script, Text,
};

use super::{language_call, math, Changes, Writer, WrongFormula, DEFINITIONS_NAME};
use crate::source::{Call, Content, Origin, Value};

/// What a tracked change makes of an element, for the way changes are shown.
enum Shown {
    /// Printed as ordinary text.
    Plain,
    /// Printed as added.
    Inserted,
    /// Printed as removed.
    Deleted,
    /// Not printed.
    Hidden,
}

/// What to make of an element or a block with this tracked change.
fn shown(revision: Option<&Revision>, changes: Changes) -> Shown {
    match (revision.map(|revision| revision.change), changes) {
        (None, _) | (Some(Change::Inserted), Changes::Final) | (Some(Change::Deleted), Changes::Original) => {
            Shown::Plain
        }
        (Some(Change::Inserted), Changes::Marked) => Shown::Inserted,
        (Some(Change::Deleted), Changes::Marked) => Shown::Deleted,
        (Some(Change::Inserted), Changes::Original) | (Some(Change::Deleted), Changes::Final) => Shown::Hidden,
    }
}

/// Wraps content as its tracked change asks; `None` when it is not printed. `block` says
/// whether it is a whole block (a bar in the margin) or words in a line.
pub(super) fn with_change(
    content: Content,
    revision: Option<&Revision>,
    changes: Changes,
    block: bool,
) -> Option<Content> {
    match (shown(revision, changes), block) {
        (Shown::Plain, _) => Some(content),
        (Shown::Hidden, _) => None,
        (Shown::Inserted, false) => Some(content.inside("decker.inserted")),
        (Shown::Deleted, false) => Some(content.inside("decker.deleted")),
        (Shown::Inserted, true) => Some(content.inside("decker.inserted-block")),
        (Shown::Deleted, true) => Some(content.inside("decker.deleted-block")),
    }
}

/// What is around an element of a text, for what its language changes in how it is printed.
struct Around<'t> {
    /// The language it is in.
    language: &'t str,
    /// The character before it, when it is one.
    before: Option<char>,
    /// The character after it, when it is one.
    after: Option<char>,
    /// Its place in the stretch of text being written.
    place: usize,
    /// How that stretch says its references.
    said: &'t InSentence,
}

impl Writer<'_> {
    /// Writes a text. `number` is the number the text was given
    /// ([`Writer::text_number`]): the characters written are noted under it.
    pub(super) fn text(&mut self, text: &Text, number: usize) -> Content {
        self.texts[number].len = text.len();
        self.stretch(text, number, 0)
    }

    /// Writes a stretch of a text that starts at a place of it.
    pub(super) fn stretch(&mut self, text: &Text, number: usize, start: usize) -> Content {
        let said = {
            let target_of = |label: &str| self.target(label);
            InSentence::of(text, &self.language, &target_of, &self.layout)
        };
        let units = super::units::units(text);
        if units.is_empty() {
            return self.elements(text, number, (start, 0), &said);
        }
        let (mut out, mut done) = (Content::new(), 0);
        for unit in units {
            for (range, is_unit) in [(done..unit.start, false), (unit.clone(), true)] {
                // The ranges are in the text: a slice is always given.
                let part = text.slice(range.clone()).unwrap_or_default();
                let written = self.elements(&part, number, (start, range.start), &said);
                out.append(if is_unit { written.inside("box") } else { written });
            }
            done = unit.end;
        }
        out.append(self.elements(&text.slice(done..text.len()).unwrap_or_default(), number, (start, done), &said));
        out
    }

    /// Writes the elements of a part of a stretch, one after the other. The stretch starts at the first of these places
    /// of the text, the part at the second one of the stretch. `said` is how the stretch says its references.
    fn elements(&mut self, text: &Text, number: usize, (start, from): (usize, usize), said: &InSentence) -> Content {
        let mut out = Content::new();
        let mut offset = start + from;
        // A copy, so that the writer can be changed while it is read.
        let whole = self.language.clone();
        let characters = |rank: usize| Some(text.inlines().get(rank)?.as_run()?.text.as_str());
        for (rank, (inline, language)) in text.inlines().iter().zip(text.languages()).enumerate() {
            let origin = Origin { text: number, offset };
            let around = Around {
                language: language.unwrap_or(&whole),
                before: rank.checked_sub(1).and_then(characters).and_then(|text| text.chars().next_back()),
                after: characters(rank + 1).and_then(|text| text.chars().next()),
                place: offset - start,
                said,
            };
            let mut printed = self.inline(inline, origin, &around);
            // A formula or an acronym inside a passage in another language is in that
            // language too: a notation's symbol, or an acronym's form, is chosen by the
            // language where it is printed. A run carries its own language already.
            if matches!(inline.kind, InlineKind::Math(_) | InlineKind::Acronym(_)) {
                if let Some(call) = language.and_then(language_call) {
                    printed = wrap(call, printed);
                }
            }
            let printed = with_change(printed, inline.revision.as_ref(), self.options.changes, false);
            if let Some(printed) = printed {
                // A passage with a comment is highlighted, once however many comments. One that is dealt with
                // marks nothing.
                let is_marked = inline.comments.iter().any(|id| !self.resolved.contains(id));
                out.append(if is_marked { printed.inside("decker.commented") } else { printed });
            }
            offset += inline.len();
        }
        out
    }

    /// Writes a text one can put the caret in even when it is empty: the body of a
    /// paragraph, a cell of a table. An empty one is written as an anchor, a box
    /// without width that says which text it stands for.
    pub(super) fn text_or_anchor(&mut self, text: &Text, number: usize) -> Content {
        let mut content = self.text(text, number);
        if content.is_empty() {
            content.value(Call::new("decker.anchor"));
            content.label(&format!("{TEXT_LABEL}{}", self.texts[number].name));
        }
        content
    }

    /// The call that prints a note, or its mark when blocks are written alone.
    fn note(&mut self, note: &Note, origin: Origin) -> Call {
        let of = &self.texts[origin.text];
        let (block, inside) = (of.block, Part::Note { of: Box::new(of.part.clone()), at: origin.offset });
        let number = self.text_number(block, inside);
        // The number of the note is taken before those of the notes inside it.
        let numbered = self.notes;
        if let Some(notes) = &mut self.notes {
            notes.next += 1;
        }
        // Counted apart, its number is written.
        let apart = self.letter.clone().map(|letter| {
            let count = self.notes_apart.entry(letter.clone()).or_default();
            *count += 1;
            format!("{letter}{}", self.layout.notes.numeral.write(*count))
        });
        let content = self.text(&note.content, number);
        // Alone, a note prints its mark: its text is at the foot of the page already.
        if let Some(alone) = &mut self.alone {
            let mark = apart.map_or_else(|| Value::from(alone.next_note()), |mark| Value::string(&mark));
            return Call::new("decker.note-mark").arg(mark);
        }
        // The notes of a slide are printed on it whatever the layout says.
        self.endnoted |= self.layout.notes.endnotes && numbered.is_none();
        let function = if self.layout.notes.endnotes { "decker.endnote" } else { "footnote" };
        match numbered {
            Some(notes) => {
                let function = if notes.on_sheet { "slides.note-on-sheet" } else { "slides.note" };
                Call::new(function).arg(notes.next).arg(notes.printed).arg(content)
            }
            None => match apart {
                Some(mark) if self.layout.notes.endnotes => {
                    Call::new(function).named("apart", mark.as_str()).arg(content)
                }
                Some(mark) => {
                    let written = Call::new("decker.held").arg(mark.as_str());
                    Call::new(function).named("numbering", written).arg(content)
                }
                None => Call::new(function).arg(content),
            },
        }
    }

    /// Writes one element.
    fn inline(&mut self, inline: &Inline, origin: Origin, around: &Around) -> Content {
        let mut atom = Content::new();
        match &inline.kind {
            InlineKind::Run(run) => {
                let mut characters = Content::new();
                // Each place keeps a letter, so that the caret finds it: the space after an apostrophe is one that
                // prints nothing.
                let text = around.said.letters(&run.text, around.place, "\u{2060}");
                if run.style.code {
                    characters.text_from(&text, origin);
                } else {
                    let text = apostrophes(&text, around.before, around.after, around.language);
                    let printed = if is_french(around.language) {
                        french_spaces(&text, around.before, around.after)
                    } else {
                        Cow::Borrowed(&*text)
                    };
                    characters.text_from(&printed, origin);
                }
                return styled(characters, &run.style, self.options.definitions.is_some());
            }
            InlineKind::Math(formula) => self.formula(&formula.source, around.language, origin, &mut atom),
            InlineKind::Note(note) => atom.value(self.note(note, origin)),
            InlineKind::Citation(citation) => {
                let (before, cited) = self.citation(citation);
                atom = before;
                atom.append(self.boxed(cited, origin));
            }
            InlineKind::Reference(reference) => {
                self.reference(reference, around.said.pieces(around.place), &mut atom);
                atom = self.boxed(atom, origin);
            }
            InlineKind::IndexMark(mark) => {
                let entry = mark.entry.iter().fold(Call::new("decker.index"), |call, part| call.arg(part.as_str()));
                atom.value(entry);
            }
            InlineKind::Acronym(acronym) => {
                atom.value(acronym_call(acronym));
                atom = self.boxed(atom, origin);
            }
            InlineKind::LineBreak => atom.value(Call::new("linebreak")),
        }
        let mut out = Content::new();
        out.atom(atom, origin);
        out
    }

    /// Writes a formula in a line. One that cannot be typeset is printed as its source,
    /// and noted with what is wrong: the rest of the text is not touched.
    fn formula(&mut self, source: &str, language: &str, origin: Origin, out: &mut Content) {
        let printed =
            math::printed(source, has_decimal_comma(language), &self.options.values_in(self.texts[origin.text].block));
        // A word alone is a word of the text, in its font and its weight: the letter of a variant in a title.
        if let Some(word) = self.options.values.word_of(source) {
            out.text(word);
            return;
        }
        let message = math::formula_problem(source).or_else(|| self.options.refusal(source, &printed).cloned());
        let Some(message) = message else {
            self.mark_first_uses(source, out);
            out.math(&printed, false);
            return;
        };
        out.value(Call::new("decker.broken-math").arg(source));
        self.texts[origin.text].wrong.push(WrongFormula { source: source.to_string(), message });
    }

    /// Puts what an atom prints in a box that says which place it stands for.
    ///
    /// What Typst prints for a reference or a citation does not say where in the source it
    /// comes from; a labeled box does, and is found again on the page. A box is not cut at
    /// the end of a line, which suits these short things.
    ///
    /// When blocks are written alone, a stand-in takes its place (`alone.rs`).
    fn boxed(&mut self, content: Content, origin: Origin) -> Content {
        let name = &self.texts[origin.text].name;
        let label = format!("{ATOM_LABEL}{name}-{}", origin.offset);
        if let Some(alone) = &mut self.alone {
            return alone.stand_in(content, (name, origin.offset), label);
        }
        let mut out = content.inside("box");
        out.label(&label);
        out
    }

    /// Writes a cross-reference: the words its sentence says it with, and what each label of it prints.
    fn reference(&self, reference: &Reference, pieces: &[decker_doc::Piece], out: &mut Content) {
        for piece in pieces {
            match piece {
                decker_doc::Piece::Words(words) => out.text(words),
                decker_doc::Piece::Place { label, before, shown, after } => {
                    let place = Place { label, before, shown: *shown, after };
                    match self.written(&place) {
                        Some(number) => out.text(&format!("{before}{number}{after}")),
                        None => out.value(self.place(&place)),
                    }
                }
            }
        }
        debug_assert!(!pieces.is_empty(), "the reference to {} is in the text looked at", reference.label);
    }

    /// What a label stands for. For blocks written alone, in the document as last typeset: its numbers are those on
    /// the pages.
    fn target(&self, label: &str) -> Option<&Target> {
        self.targets.and_then(|targets| targets.get(label)).or_else(|| self.numbers.labels.get(label))
    }

    /// What is printed of a thing that Typst is not to find: one of another chapter, or one whose number waits; `None`
    /// for the others.
    fn written(&self, place: &Place) -> Option<String> {
        let other = self.options.alone.as_ref().and_then(|alone| alone.shown(place.label, place.shown));
        other.or_else(|| self.held_reference(place.label, place.shown)).or_else(|| {
            // Typst makes a link of every reference: without links, the number is written.
            let is_number = place.shown == Says::Number && self.labels.contains(place.label);
            let is_wanted = is_number && !self.layout.references.links && !self.uncounted.contains_key(place.label);
            is_wanted.then(|| self.target(place.label)).flatten().map(|target| target.number.text.clone())
        })
    }

    /// The call that prints what a label stands for. A label nothing numbered has is printed as missing: Typst would
    /// refuse the whole document for it.
    fn place(&self, place: &Place) -> Call {
        let (before, after) = (place.before, place.after);
        if let Some(target) = self.uncounted.get(place.label) {
            // Struck, as the thing is. Its page is not known once Typst counts without it.
            let shown = match place.shown {
                Says::Page => "–",
                Says::Number => &target.number.text,
                Says::Title => &target.title,
            };
            return Call::new("decker.deleted").arg(format!("{before}{shown}{after}"));
        }
        let missing = || Call::new("decker.missing").arg(place.label);
        let label = Value::Label(place.label.to_string());
        match place.shown {
            Says::Title => match self.target(place.label) {
                Some(target) if !target.title.is_empty() => Call::new("decker.title-of").arg(label),
                _ => missing(),
            },
            _ if !self.labels.contains(place.label) => missing(),
            Says::Page => Call::new("decker.page-of").arg(label),
            Says::Number => self.number_of(place, label).unwrap_or_else(missing),
        }
    }

    /// The call that prints the number of a thing with the words around it: one of Typst's own where it can say them,
    /// else a link with the number that decker counted.
    fn number_of(&self, place: &Place, label: Value) -> Option<Call> {
        let number = &self.target(place.label)?.number;
        let is_equation = number.kind == Counted::Equation;
        let as_link = || {
            let words = format!("{}{}{}", place.before, number.text, place.after);
            Call::new("link").arg(label.clone()).arg(words)
        };
        // In the margin, the word and the looks are part of what Typst takes for the number.
        let margin = self.layout.caption(Counted::Equation.key());
        if is_equation && (!margin.word.is_empty() || margin.style != NameStyle::Plain || margin.size != 1.0) {
            return Some(as_link());
        }
        // Typst puts brackets around the number of an equation by itself.
        let (word, brackets) = match (place.before.strip_suffix('('), place.after) {
            (Some(word), ")") => (word, true),
            _ => (place.before, false),
        };
        Some(match word.strip_suffix('\u{a0}') {
            None if word.is_empty() && brackets && is_equation => Call::new("decker.equation-alone").arg(label),
            None if word.is_empty() && brackets => Call::new("decker.in-parens").arg(label),
            None if word.is_empty() => Call::new("ref").arg(label).named("supplement", Value::None),
            Some(word) if brackets == is_equation && word == number.word => Call::new("ref").arg(label),
            Some(word) if brackets == is_equation => Call::new("ref").arg(label).named("supplement", word),
            _ => as_link(),
        })
    }
}

/// What a reference prints of one thing: see [`decker_doc::Piece::Place`].
struct Place<'p> {
    /// The label of the thing.
    label: &'p str,
    /// The words before.
    before: &'p str,
    /// What is printed.
    shown: Says,
    /// The words after.
    after: &'p str,
}

/// The start of the labels that say which place of which text a box on the page stands
/// for: `decker-a-12-0-3` is place 3 of the text named `12-0` ([`super::WrittenText::name`]).
pub(crate) const ATOM_LABEL: &str = "decker-a-";

/// The start of the labels of the anchors of empty texts: `decker-t-12-0`.
pub(crate) const TEXT_LABEL: &str = "decker-t-";

/// The call that prints an acronym.
fn acronym_call(acronym: &Acronym) -> Call {
    let form = match acronym.form {
        AcronymForm::Auto => "auto",
        AcronymForm::Short => "short",
        AcronymForm::Long => "long",
        AcronymForm::Plural => "plural",
    };
    Call::new("decker.acronym").arg(acronym.key.as_str()).named("form", form)
}

/// Characters in their style: each trait of the style is a function around them.
fn styled(mut content: Content, style: &CharStyle, defined: bool) -> Content {
    let color = |color: decker_text::Color| Call::new("rgb").arg(color.to_hex());
    // A document has no theme: a color of one, pasted from slides, is none here. Those of slides
    // were given their colors before.
    if style.code {
        content = content.inside("decker.code");
    }
    if let Some(name) = &style.named {
        let call = Call::new("decker.styled-text").arg(name.as_str());
        // With definitions of the document, a function of that name is the style.
        content = wrap(if defined { call.named("defs", Value::Name(DEFINITIONS_NAME.into())) } else { call }, content);
    }
    for (wanted, function) in [
        (style.bold, "strong"),
        (style.italic, "emph"),
        (style.small_caps, "smallcaps"),
        (style.script == Script::Superscript, "super"),
        (style.script == Script::Subscript, "sub"),
    ] {
        if wanted {
            content = content.inside(function);
        }
    }
    if let Some(fill) = style.color.and_then(decker_text::Paint::fixed) {
        content = wrap(Call::new("text").named("fill", color(fill)), content);
    }
    // Lines over the text come after its color, so that they take it.
    for (wanted, function) in [(style.underline, "underline"), (style.strike, "strike")] {
        if wanted {
            content = content.inside(function);
        }
    }
    if let Some(fill) = style.highlight.and_then(decker_text::Paint::fixed) {
        content = wrap(Call::new("highlight").named("fill", color(fill)), content);
    }
    if let Some(address) = &style.link {
        content = wrap(Call::new("link").arg(address.as_str()), content);
    }
    // A language is outermost: it does not change what is inside, only how it is cut.
    if let Some(call) = style.language.as_deref().and_then(language_call) {
        content = wrap(call, content);
    }
    content
}

/// A call with content as its last argument, as content.
pub(super) fn wrap(call: Call, content: Content) -> Content {
    let mut out = Content::new();
    out.value(call.arg(content));
    out
}

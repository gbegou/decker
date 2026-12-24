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

use decker_doc::Part;
use decker_text::{
    Acronym, AcronymForm, Change, CharStyle, Citation, CitationForm, Inline, InlineKind, Reference, ReferenceForm,
    Revision, Script, Text,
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

impl Writer<'_> {
    /// Writes a text. `number` is the number the text was given
    /// ([`Writer::text_number`]): the characters written are noted under it.
    pub(super) fn text(&mut self, text: &Text, number: usize) -> Content {
        self.texts[number].len = text.len();
        let mut out = Content::new();
        let mut offset = 0;
        for (inline, language) in text.inlines().iter().zip(text.languages()) {
            let origin = Origin { text: number, offset };
            let mut printed = self.inline(inline, origin);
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
                // A passage with a comment is highlighted, once however many comments.
                out.append(if inline.comments.is_empty() { printed } else { printed.inside("decker.commented") });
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

    /// Writes one element.
    fn inline(&mut self, inline: &Inline, origin: Origin) -> Content {
        let mut atom = Content::new();
        match &inline.kind {
            InlineKind::Run(run) => {
                let mut characters = Content::new();
                characters.text_from(&run.text, origin);
                return styled(characters, &run.style, self.options.definitions.is_some());
            }
            InlineKind::Math(formula) => self.formula(&formula.source, origin, &mut atom),
            InlineKind::Note(note) => {
                let of = &self.texts[origin.text];
                let (block, inside) = (of.block, Part::Note { of: Box::new(of.part.clone()), at: origin.offset });
                let number = self.text_number(block, inside);
                // The number of the note is taken before those of the notes inside it.
                let numbered = self.notes;
                if let Some(notes) = &mut self.notes {
                    notes.next += 1;
                }
                let content = self.text(&note.content, number);
                // Alone, a note prints its mark: its text is at the foot of the page already.
                if let Some(alone) = &mut self.alone {
                    let mark = alone.next_note();
                    atom.value(Call::new("decker.note-mark").arg(mark));
                    let mut out = Content::new();
                    out.atom(atom, origin);
                    return out;
                }
                // The notes of a slide are printed on it whatever the layout says.
                self.endnoted |= self.layout.notes.endnotes && numbered.is_none();
                let function = if self.layout.notes.endnotes { "decker.endnote" } else { "footnote" };
                atom.value(match numbered {
                    Some(notes) => Call::new("slides.note").arg(notes.next).arg(notes.printed).arg(content),
                    None => Call::new(function).arg(content),
                });
            }
            InlineKind::Citation(citation) => {
                self.citation(citation, &mut atom);
                atom = self.boxed(atom, origin);
            }
            InlineKind::Reference(reference) => {
                self.reference(reference, &mut atom);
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
    fn formula(&mut self, source: &str, origin: Origin, out: &mut Content) {
        let message = if math::is_sound(source) {
            self.options.refused.get(source.trim()).cloned()
        } else {
            Some(String::from("it is empty, or something in it is left open"))
        };
        let Some(message) = message else {
            out.math(source, false);
            return;
        };
        out.value(Call::new("decker.broken-math").arg(source));
        self.texts[origin.text].wrong.push(WrongFormula { source: source.to_string(), message });
    }

    /// Writes a citation: each entry it cites, one after the other. Typst prints entries
    /// cited side by side as one citation.
    fn citation(&mut self, citation: &Citation, out: &mut Content) {
        for item in &citation.items {
            if !self.options.entries.contains(&item.key) || self.document.meta.bibliography.is_empty() {
                out.value(Call::new("decker.missing").arg(item.key.as_str()));
                continue;
            }
            self.cited = true;
            let mut call = Call::new("cite").arg(Value::Label(item.key.clone()));
            call = match citation.form {
                CitationForm::Parenthetical => call,
                CitationForm::Narrative => call.named("form", "prose"),
                CitationForm::YearOnly => call.named("form", "year"),
            };
            if !item.locator.is_empty() {
                let mut locator = Content::new();
                locator.text(&item.locator);
                call = call.named("supplement", locator);
            }
            out.value(call);
        }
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

    /// Writes a cross-reference. A label nothing numbered has is printed as missing:
    /// Typst would refuse the whole document for it.
    fn reference(&self, reference: &Reference, out: &mut Content) {
        if !self.labels.contains(&reference.label) {
            out.value(Call::new("decker.missing").arg(reference.label.as_str()));
            return;
        }
        let label = Value::Label(reference.label.clone());
        out.value(match reference.form {
            ReferenceForm::Full => Call::new("ref").arg(label),
            ReferenceForm::Number => Call::new("ref").arg(label).named("supplement", Value::None),
            ReferenceForm::Page => Call::new("decker.page-of").arg(label),
        });
    }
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
    if let Some(fill) = style.color {
        content = wrap(Call::new("text").named("fill", color(fill)), content);
    }
    // Lines over the text come after its color, so that they take it.
    for (wanted, function) in [(style.underline, "underline"), (style.strike, "strike")] {
        if wanted {
            content = content.inside(function);
        }
    }
    if let Some(fill) = style.highlight {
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

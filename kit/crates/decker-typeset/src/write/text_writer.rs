//! The texts of a presentation, written as those of a document are: a slide has elements instead of
//! blocks, but its texts have the same notes, citations and formulas.

use std::ops::Range;

use decker_doc::{BlockId, Document, Part};
use decker_text::Text;

use super::{setup, Options, Writer, WrittenText};
use crate::source::{Call, Content, Value};

/// How the notes of a text are written when it is not Typst that counts them: a slide is
/// printed several times (once a click, once a layer), and its notes keep their numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NumberedNotes {
    /// The number of the next note.
    pub(crate) next: usize,
    /// Whether the note is printed at the foot of the page, or only its mark is written.
    pub(crate) printed: bool,
    /// Whether the page is of paper with several slides: a note is then at the foot of its slide.
    pub(crate) on_sheet: bool,
}

/// The writer of texts, for what is not a block of a document: the texts of the elements
/// of a presentation (`crate::slides`).
///
/// It is the document's own writer, over a document with no blocks (only a title block
/// and a layout), so that a citation, a note, a formula, an acronym or a tracked change is
/// printed in a slide exactly as in a document: that code is written once.
pub(crate) struct TextWriter<'a> {
    /// The document's writer.
    writer: Writer<'a>,
}

impl<'a> TextWriter<'a> {
    /// A writer of texts for a document that only lends its title block, layout and
    /// bibliography (its blocks are not looked at).
    pub(crate) fn new(document: &'a Document, options: &'a Options) -> TextWriter<'a> {
        TextWriter { writer: Writer::new(document, options) }
    }

    /// Writes a text, noted as the text `part` of `block`; gives it and its number (a
    /// rank in [`TextWriter::into_texts`]). An empty text is an anchor the caret can stand in.
    pub(crate) fn text(&mut self, text: &Text, block: BlockId, part: Part) -> (Content, usize) {
        let number = self.writer.text_number(block, part);
        (self.writer.text_or_anchor(text, number), number)
    }

    /// Writes stretches of a text one by one, as [`TextWriter::text`] writes it whole.
    pub(crate) fn stretches(
        &mut self,
        text: &Text,
        ranges: &[Range<usize>],
        block: BlockId,
        part: Part,
    ) -> (Vec<Content>, usize) {
        let number = self.writer.text_number(block, part);
        self.writer.texts[number].len = text.len();
        let write = |range: &Range<usize>| {
            let stretch = text.slice(range.clone()).unwrap_or_default();
            self.writer.stretch(&stretch, number, range.start)
        };
        (ranges.iter().map(write).collect(), number)
    }

    /// Says the numbers of the notes written from now on, and whether they are printed.
    pub(crate) fn number_notes(&mut self, notes: NumberedNotes) {
        self.writer.notes = Some(notes);
    }

    /// Says whether the notes written from now on are printed, or only marked; gives what
    /// it was, to put it back.
    pub(crate) fn print_notes(&mut self, printed: bool) -> bool {
        let Some(notes) = &mut self.writer.notes else { return true };
        std::mem::replace(&mut notes.printed, printed)
    }

    /// The call that lists the entries cited, when a text cited one: Typst refuses a
    /// citation without a bibliography somewhere. `None` when nothing was cited.
    pub(crate) fn bibliography(&mut self) -> Option<Call> {
        (self.writer.cited && !self.writer.listed).then(|| self.writer.bibliography())
    }

    /// The call that lists the entries cited without a title of its own, for a list placed
    /// where the person wants it (a "References" slide): `None` when the document names no
    /// bibliography file, or the list was given already (Typst prints it once).
    pub(crate) fn references(&mut self) -> Option<Call> {
        if self.writer.listed || self.writer.document.meta.bibliography.is_empty() {
            return None;
        }
        let mut call = self.writer.bibliography();
        // The title the list would have is replaced by none: the slide has its own.
        call.args.retain(|arg| arg.name.as_deref() != Some("title"));
        Some(call.named("title", Value::None))
    }

    /// The acronyms, as the template's `setup` wants them.
    pub(crate) fn acronyms(&self) -> Value {
        setup::acronyms(self.writer.options)
    }

    /// The texts written so far, by their numbers: those written by
    /// [`TextWriter::text`] and those inside them (notes).
    pub(crate) fn into_texts(self) -> Vec<WrittenText> {
        self.writer.texts
    }
}

//! Putting things in the document at the selection: text with what it holds
//! (formulas, citations), an atom edited in its panel, a whole block.

use decker_doc::edit::{Command, EditError, Span};
use decker_doc::{BlockKind, Part, Position};
use decker_text::{
    Acronym, AcronymForm, CharStyle, Citation, CitationForm, CitationItem, Inline, InlineKind, Note, Reference,
    ReferenceForm, Text,
};

use super::{Offer, Offered, Selection};
use crate::open::OpenDocument;

impl OpenDocument {
    /// Puts text over the selection, or at the caret. Typing is this, and so is
    /// inserting a formula or a citation.
    pub(super) fn put(&mut self, text: Text) -> Result<bool, EditError> {
        if text.is_empty() || matches!(self.selection, Selection::Block(_)) {
            return Ok(false);
        }
        // A selection inside one text is replaced in one command, so that undoing
        // brings back what was selected in one step.
        if let Some((from, to)) = self.range().filter(|(from, to)| from.block == to.block && from.part == to.part) {
            let span = Span { block: from.block, part: from.part, start: from.offset, end: to.offset };
            return self.command(Command::Replace { span, text });
        }
        self.delete_range()?;
        let Some(at) = self.selection.focus().cloned() else { return Ok(false) };
        self.command(Command::Insert { at, text })
    }

    /// Puts a note at the caret and the caret in it, ready for its words. A note is
    /// not put inside another note.
    pub(super) fn put_note(&mut self) -> Result<bool, EditError> {
        let in_note = |position: &Position| matches!(position.part, Part::Note { .. });
        if self.selection.focus().is_none_or(in_note) {
            return Ok(false);
        }
        let mark = Inline::new(InlineKind::Note(Note { content: Text::new() }));
        if !self.put(Text::from_inlines(vec![mark]))? {
            return Ok(false);
        }
        // The caret is now just after the mark of the note: the note is the element
        // before it.
        if let Some(after) = self.selection.focus().cloned() {
            let inside = Part::Note { of: Box::new(after.part), at: after.offset.saturating_sub(1) };
            self.selection = Selection::caret(Position { block: after.block, part: inside, offset: 0 });
        }
        Ok(true)
    }

    /// Puts what an offer of the completion names in the place of the `back`
    /// characters before the caret (what was typed to find it, `@` included).
    pub(super) fn complete(&mut self, back: usize, offer: &Offer) -> Result<bool, EditError> {
        // Only at a bare caret: with text selected there is nothing "typed so far".
        let Selection::Text { anchor, focus } = &self.selection else { return Ok(false) };
        if anchor != focus {
            return Ok(false);
        }
        let name = offer.candidate.insert.clone();
        let inline = match offer.kind {
            Offered::Label => {
                Inline::new(InlineKind::Reference(Reference { label: name, form: ReferenceForm::default() }))
            }
            Offered::Work => {
                let items = vec![CitationItem { key: name, ..CitationItem::default() }];
                Inline::new(InlineKind::Citation(Citation { items, form: CitationForm::default() }))
            }
            Offered::Acronym => Inline::new(InlineKind::Acronym(Acronym { key: name, form: AcronymForm::default() })),
            // A notation is a name in a formula: in a line of text it is its letters.
            Offered::Notation => Inline::run(&name, CharStyle::default()),
        };
        let start = focus.offset.saturating_sub(back);
        let span = Span { block: focus.block, part: focus.part.clone(), start, end: focus.offset };
        self.command(Command::Replace { span, text: Text::from_inlines(vec![inline]) })
    }

    /// The atom that is selected, with where it is: the selection covers exactly one
    /// element of a text, and that element is not plain characters.
    pub(super) fn selected_atom(&self) -> Option<(Span, InlineKind)> {
        let (from, to) = self.range()?;
        if from.block != to.block || from.part != to.part || to.offset != from.offset + 1 {
            return None;
        }
        let text = self.document.text(from.block, &from.part)?;
        let kind = &text.at(from.offset)?.kind;
        // A run is characters; everything else takes one place and is an atom.
        if matches!(kind, InlineKind::Run(_)) {
            return None;
        }
        let span = Span { block: from.block, part: from.part, start: from.offset, end: to.offset };
        Some((span, kind.clone()))
    }

    /// Gives the selected atom a new content, and keeps it selected so that its panel
    /// can go on changing it. Nothing happens when no atom is selected.
    pub(super) fn set_atom(&mut self, kind: InlineKind) -> Result<bool, EditError> {
        let Some((span, now)) = self.selected_atom() else { return Ok(false) };
        if now == kind {
            return Ok(false);
        }
        let selection = self.selection.clone();
        let text = Text::from_inlines(vec![Inline::new(kind)]);
        self.command(Command::Replace { span, text })?;
        // The new atom is where the old one was.
        self.selection = selection;
        Ok(true)
    }

    /// Adds a block after the one the selection is in, and selects it: the caret goes
    /// in its first text, or the block is selected as a whole when it has none (an
    /// equation). An empty paragraph is not left above the new block: it becomes it.
    pub(super) fn put_block(&mut self, kind: BlockKind) -> Result<bool, EditError> {
        let here = match &self.selection {
            Selection::Nothing => self.document.blocks().last().map(|block| block.id),
            Selection::Block(block) => Some(*block),
            Selection::Text { focus, .. } => Some(focus.block),
        };
        let empty_paragraph = here
            .and_then(|id| self.document.block(id))
            .is_some_and(|block| matches!(&block.kind, BlockKind::Paragraph(paragraph) if paragraph.text.is_empty()));
        let block = match here {
            Some(block) if empty_paragraph => {
                self.command(Command::ChangeBlock { block, kind: Box::new(kind) })?;
                block
            }
            _ => {
                self.command(Command::InsertBlock { after: here, kind: Box::new(kind), continues: false })?;
                // The new block is the one after `here`, or the first of the document.
                let rank = here.and_then(|id| self.document.index_of(id)).map_or(0, |rank| rank + 1);
                let Some(new) = self.document.blocks().get(rank) else { return Ok(true) };
                new.id
            }
        };
        let first_text = self.document.block(block).and_then(|block| block.kind.parts().into_iter().next());
        self.selection = match first_text {
            Some(part) => Selection::caret(Position { block, part, offset: 0 }),
            None => Selection::Block(block),
        };
        Ok(true)
    }
}

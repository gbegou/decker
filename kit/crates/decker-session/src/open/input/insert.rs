//! Putting things in the document at the selection: text with what it holds
//! (formulas, citations), an atom edited in its panel, a whole block.

use decker_doc::edit::{Command, EditError, Shape, Span};
use decker_doc::{Block, BlockId, BlockKind, Part, Position, Theorem};
use decker_text::{Inline, InlineKind, Note, Text};

use super::{insertion, Offer, Offered, Selection};
use crate::complete::formula_closed;
use crate::label_names::suggested;
use crate::notations::NotationChange;
use crate::open::bibliography::BibChange;
use crate::open::notations::insertion_of;
use crate::open::OpenDocument;

impl OpenDocument {
    /// Puts text over the selection, or at the caret. Typing is this, and so is
    /// inserting a formula or a citation.
    pub(super) fn put(&mut self, text: Text) -> Result<bool, EditError> {
        if text.is_empty() {
            return Ok(false);
        }
        let text = self.with_term(text);
        if let Selection::Block(block) = self.selection {
            return self.put_after(block, text);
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

    /// The text, its entry of the index named when it says nothing yet: in the language of the document, since the index
    /// prints it.
    fn with_term(&self, text: Text) -> Text {
        let mut inlines = text.into_inlines();
        if let [Inline { kind: InlineKind::IndexMark(mark), .. }] = inlines.as_mut_slice() {
            if mark.entry.iter().all(|level| level.trim().is_empty()) {
                mark.entry = vec![decker_layout::words(&self.document.meta.language).new_term.clone()];
            }
        }
        Text::from_inlines(inlines)
    }

    /// Types characters over the selection, in the style of the letter before or in the one set at the
    /// caret, which then goes on with the letters.
    pub(super) fn type_text(&mut self, typed: &str) -> Result<bool, EditError> {
        let style = self.typing_style();
        let set = self.style_set().is_some();
        let changed = self.put(Text::styled(typed, style.clone()))?;
        if typed == "$" {
            self.close_formula()?;
        }
        if set {
            self.caret_style = Some((self.selection.clone(), style));
        }
        Ok(changed)
    }

    /// Puts text while a whole block is selected (an equation just written, the list of
    /// references at the end): in a paragraph after it, made in the same step unless an empty
    /// one is there. Words are never lost, and never replace a block that Delete removes.
    fn put_after(&mut self, block: BlockId, text: Text) -> Result<bool, EditError> {
        let depth = self.history.depth();
        self.go_after(block)?;
        let Some(at) = self.selection.focus().cloned() else { return Ok(false) };
        self.command(Command::Insert { at, text })?;
        self.history.join_since(depth, "Typing");
        Ok(true)
    }

    /// Puts the caret in an empty paragraph after a block: one that is there, else a new one.
    fn go_after(&mut self, block: BlockId) -> Result<(), EditError> {
        let next = self.document.index_of(block).and_then(|rank| self.document.blocks().get(rank + 1));
        let empty = next.filter(|next| matches!(&next.kind, BlockKind::Paragraph(found) if found.text.is_empty()));
        match empty.map(|next| next.id) {
            Some(next) => self.selection = Selection::caret(Position::body(next, 0)),
            None => drop(self.paragraph_after(block)?),
        }
        Ok(())
    }

    /// Starts a text of a shape after a block that has none, selected as a whole: a heading chosen
    /// right after the table of contents was put in is the one that comes next. Otherwise the
    /// choice would do nothing, and the words typed then be a paragraph.
    pub(super) fn shape_after(&mut self, block: BlockId, shape: &Shape) -> Result<bool, EditError> {
        let depth = self.history.depth();
        self.go_after(block)?;
        if let (Some(at), false) = (self.selection.focus().cloned(), *shape == Shape::Paragraph) {
            self.command(Command::Reshape { block: at.block, shape: shape.clone() })?;
            self.selection = Selection::caret(at);
        }
        self.join_gesture(depth);
        Ok(true)
    }

    /// Starts the solution of the question whose words the caret is in, a numbered item or an exercise, at its end.
    /// `None` elsewhere: the words there are what becomes a solution.
    pub(super) fn solution_of_question(&mut self) -> Result<Option<bool>, EditError> {
        let Selection::Text { anchor, focus } = &self.selection else { return Ok(None) };
        let asked = self.document.block(focus.block).filter(|_| anchor.block == focus.block);
        let is_question = asked.is_some_and(|block| match &block.kind {
            BlockKind::ListItem(item) => item.ordered && !item.text.is_empty(),
            BlockKind::Theorem(one) => matches!(one.kind.as_str(), "exercise" | "problem") && !one.text.is_empty(),
            _ => false,
        });
        let Some((end, depth)) = self.end_of_question(focus.block).filter(|_| is_question) else { return Ok(None) };
        let solution = Theorem { kind: Theorem::SOLUTION.into(), ..Theorem::default() };
        self.command(insertion(Some(end), BlockKind::Theorem(solution), depth))?;
        let made = self.document.index_of(end).and_then(|rank| self.document.blocks().get(rank + 1));
        if let Some(made) = made {
            self.selection = Selection::caret(Position::body(made.id, 0));
        }
        Ok(Some(true))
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
        let start = focus.offset.saturating_sub(back);
        let span = Span { block: focus.block, part: focus.part.clone(), start, end: focus.offset };
        if offer.kind == Offered::LibraryEntry {
            return self.cite_from_library(span, &offer.candidate.insert);
        }
        if matches!(offer.kind, Offered::Notation | Offered::LibraryAcronym | Offered::LibraryNotation) {
            return self.put_notation(span, &offer.candidate.insert);
        }
        if offer.kind == Offered::Unlabelled {
            return self.label_and_refer(span, offer);
        }
        self.command(Command::Replace { span, text: Text::from_inlines(vec![offer.inline()]) })
    }

    /// Copies an entry of the person's library into the bibliography and cites it in the
    /// place of what was typed (`span`), as one step of undo.
    fn cite_from_library(&mut self, span: Span, key: &str) -> Result<bool, EditError> {
        self.typing = None;
        let depth = self.history.depth();
        self.command(Command::Replace { span, text: Text::new() })?;
        let change = BibChange::FromLibrary { keys: vec![key.to_string()], clash: crate::OnClash::Ask, cite: true };
        let done = self.change_bibliography(None, change);
        self.history.join_since(depth, "Cite from library");
        done.map(|_| true).map_err(|error| EditError::File(error.to_string()))
    }

    /// Puts a notation or an acronym in the place of what was typed (`span`), as one step of undo: what only the
    /// person's notation library has is copied into the document first.
    fn put_notation(&mut self, span: Span, name: &str) -> Result<bool, EditError> {
        if self.companions.notations.as_ref().is_some_and(|mine| mine.entry(name).is_some()) {
            let text = insertion_of(name, self.companions.notations.as_ref());
            return self.command(Command::Replace { span, text });
        }
        self.typing = None;
        let depth = self.history.depth();
        self.command(Command::Replace { span, text: Text::new() })?;
        let change = NotationChange::FromLibrary { names: vec![name.to_string()], replace: false, insert: true };
        let done = self.change_notations(change);
        self.history.join_since(depth, "Insert from library");
        done.map(|_| true).map_err(|error| EditError::File(error.to_string()))
    }

    /// Refers to something that had no label, in the place of what was typed (`span`): it gets
    /// the label that was offered, in the same step of undo.
    fn label_and_refer(&mut self, span: Span, offer: &Offer) -> Result<bool, EditError> {
        self.typing = None;
        let depth = self.history.depth();
        let wanted = &offer.candidate.insert;
        let names = suggested(&self.document, self.others(), &self.companions);
        let block = names.into_iter().find(|(_, label)| label == wanted).map(|(id, _)| id);
        self.command(Command::Replace { span, text: Text::from_inlines(vec![offer.inline()]) })?;
        let after = self.selection.clone();
        if let Some(block) = block {
            self.command(Command::SetLabel { block, picture: None, label: Some(wanted.clone()) })?;
        }
        // Naming the block does not take the caret there: the sentence goes on.
        self.selection = after;
        self.history.join_since(depth, "Insert cross-reference");
        Ok(true)
    }

    /// Makes a formula of what is between two dollars, when a `$` was just typed after
    /// the second (see [`formula_closed`]). It is a step of its own: undoing it gives the
    /// dollars back.
    pub(super) fn close_formula(&mut self) -> Result<(), EditError> {
        let Selection::Text { focus, .. } = &self.selection else { return Ok(()) };
        let found = self.document.text(focus.block, &focus.part).and_then(|text| formula_closed(text, focus.offset));
        let Some((start, source)) = found else { return Ok(()) };
        let span = Span { block: focus.block, part: focus.part.clone(), start, end: focus.offset };
        self.typing = None;
        self.command(Command::Replace { span, text: Text::from_inlines(vec![Inline::math(&source)]) })?;
        self.typing = None;
        Ok(())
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

    /// Whether the caret is before the first word of a paragraph or of a heading: a block put
    /// there comes before it, as a table of contents asked for before the first heading does.
    fn at_start_of_words(&self) -> bool {
        let Selection::Text { anchor, focus } = &self.selection else { return false };
        let words = self.document.block(focus.block).and_then(|block| match &block.kind {
            BlockKind::Paragraph(paragraph) => Some(&paragraph.text),
            BlockKind::Heading(heading) => Some(&heading.text),
            _ => None,
        });
        anchor == focus && focus.part == Part::Body && focus.offset == 0 && words.is_some_and(|text| !text.is_empty())
    }

    /// The block before another; `None` when that is the first.
    fn before(&self, block: BlockId) -> Option<BlockId> {
        let rank = self.document.index_of(block)?.checked_sub(1)?;
        self.document.blocks().get(rank).map(|block| block.id)
    }

    /// Gives a new figure of one picture the caption known of that picture, to start from: it is one the
    /// document has already, elsewhere.
    fn caption_known(&self, kind: &mut BlockKind) {
        let BlockKind::Figure(figure) = kind else { return };
        if let ([picture], true) = (figure.pictures.as_slice(), figure.caption.is_empty()) {
            let known = self.document.meta.picture(&picture.source);
            figure.caption = known.map(|info| info.caption.clone()).unwrap_or_default();
        }
    }

    /// Where the space for an answer goes when the caret is in a question, an item of a list or an exercise: after its
    /// last block, before its solution and before the parts it has. The block it comes after, and its depth.
    fn end_of_question(&self, here: BlockId) -> Option<(BlockId, u8)> {
        let blocks = self.document.blocks();
        let at = self.document.index_of(here)?;
        let depth = blocks[at].attrs.depth();
        let head = if blocks[at].kind.holds_blocks() {
            at
        } else {
            (0..at).rev().take_while(|_| depth > 0).find(|rank| blocks[*rank].attrs.depth() < depth)?
        };
        let inside = blocks[head].attrs.depth() + 1;
        let held = head + 1..decker_doc::group_end(blocks, head);
        let is_over = |block: &Block| {
            block.attrs.depth() == inside
                && (!block.readers().are_all() || matches!(block.kind, BlockKind::ListItem(_)))
        };
        let last = held.take_while(|rank| !is_over(&blocks[*rank])).last().unwrap_or(head);
        Some((blocks[last].id, inside))
    }

    /// Adds a block after the one the selection is in, or before it when the caret is at its
    /// start, and selects it: the caret goes
    /// in its first text, or the block is selected as a whole when it has none (an
    /// equation). An empty paragraph is not left above the new block: it becomes it.
    pub(super) fn put_block(&mut self, mut kind: BlockKind) -> Result<bool, EditError> {
        self.caption_known(&mut kind);
        let here = match &self.selection {
            Selection::Nothing => self.document.blocks().last().map(|block| block.id),
            Selection::Block(block) => Some(*block),
            Selection::Text { focus, .. } => Some(focus.block),
        };
        let empty_paragraph = here
            .and_then(|id| self.document.block(id))
            .is_some_and(|block| matches!(&block.kind, BlockKind::Paragraph(paragraph) if paragraph.text.is_empty()));
        // It goes inside the theorem or the solution the caret is in.
        let beside = here.and_then(|id| self.document.block(id));
        let at_start = kind.answer().is_none() && self.at_start_of_words();
        let depth = beside.map_or(0, |one| if at_start { one.attrs.depth() } else { decker_doc::depth_next_to(one) });
        let depth = if self.selection == Selection::Nothing { 0 } else { depth };
        let here = if at_start { here.and_then(|id| self.before(id)) } else { here };
        let question = here.filter(|_| kind.answer().is_some() && !empty_paragraph);
        let (here, depth) = match question.and_then(|id| self.end_of_question(id)) {
            Some((last, depth)) => (Some(last), depth),
            None => (here, depth),
        };
        let block = match here {
            Some(block) if empty_paragraph => {
                self.command(Command::ChangeBlock { block, kind: Box::new(kind) })?;
                block
            }
            _ => {
                self.command(super::insertion(here, kind, depth))?;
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

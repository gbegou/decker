//! What a window draws of the selection, and what it says of the place it is at.

use decker_doc::edit::Shape;
use decker_doc::{Block, BlockId, BlockKind, Heading, Part, Position};
use decker_text::{CharStyle, InlineKind, Text};
use decker_typeset::{Caret, CellPlace, Geometry, Spot};
use serde::Serialize;
use ts_rs::TS;

use super::{OpenDocument, Selection, TitlePart};
use crate::count::{count_section, count_text, Counts};

/// What a window draws of the selection.
#[derive(Debug, Clone, PartialEq, Default, Serialize, TS, schemars::JsonSchema)]
pub struct Shown {
    /// The selection.
    pub selection: Selection,
    /// Where the caret stands, when text is selected and its place is on the pages.
    pub caret: Option<Caret>,
    /// The boxes to paint: behind selected text, or around a selected block.
    pub boxes: Vec<Spot>,
    /// The character style at the selection: that of its first character, or the one
    /// typing would take at a bare caret. A toolbar shows it (bold is on) and knows
    /// from it what its buttons switch to.
    pub style: CharStyle,
    /// What kind of text the block of the caret is (a paragraph, a heading of a level,
    /// a list item…); `None` without a caret, or in a block that is not a plain text
    /// (a table, a figure). A window shows it as the paragraph style.
    pub shape: Option<Shape>,
    /// The atom that is selected, when the selection is exactly one (a formula, a
    /// citation, a reference, a note): a window shows its panel.
    pub atom: Option<InlineKind>,
    /// How long the selected text is; `None` for a caret, or when no text is selected.
    pub selected: Option<Counts>,
    /// How long the section of the caret is, its sub-sections included; `None` without
    /// a caret or a selected block.
    pub section: Option<Counts>,
    /// Whether the caret is in a caption that has no words yet. Nothing on the page tells
    /// where it is: a window writes there that a caption is typed.
    pub empty_caption: bool,
    /// Where a caption can be typed, when the selection is in a table or a figure that has none: a
    /// window shows the place, and a click there puts the caret in it.
    pub caption_place: Option<CaptionPlace>,
    /// The cells of the table the selection is in, and those of the tables with nothing in them: a
    /// window shows their edges, which the page does not.
    pub cells: Vec<CellPlace>,
    /// The part of the title block that was just clicked: the window goes to its field. The
    /// selection stays where it was.
    pub title_part: Option<TitlePart>,
    /// The heading of the section the caret is in: the outline marks it. `None` before the first
    /// one and without a caret.
    pub heading: Option<BlockId>,
    /// The file of the chapter the caret is in, when it has one of its own: a window can then
    /// open that chapter alone.
    pub chapter_file: Option<String>,
    /// The language of the block the caret is in, its own or that of its section; `None` when it is that
    /// of the document.
    pub language: Option<String>,
    /// The tags of the selected blocks, which say the editions they are in; `None` when they have not the same.
    pub only: Option<Vec<String>>,
}

/// Where a caption can be typed.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct CaptionPlace {
    /// The table or the figure.
    pub block: BlockId,
    /// Where the caret would stand.
    pub caret: Caret,
}

impl OpenDocument {
    /// What a window draws of the selection, on the pages as last typeset.
    pub fn shown(&self) -> Shown {
        let Some(geometry) = self.view.geometry() else {
            return Shown {
                selection: self.selection.clone(),
                style: self.selection_style(),
                shape: self.selection_shape(),
                atom: self.selected_atom().map(|(_, kind)| kind),
                selected: self.selected_counts(),
                section: self.section_counts(),
                heading: self.section_heading(),
                chapter_file: self.chapter_file_here(),
                language: self.language_here(),
                only: self.only_here(),
                ..Shown::default()
            };
        };
        let (caret, boxes) = match &self.selection {
            Selection::Nothing => (None, Vec::new()),
            Selection::Block(block) => {
                (None, geometry.block(*block).map(|found| found.boxes.clone()).unwrap_or_default())
            }
            Selection::Text { anchor, focus } => {
                let (from, to) = self.ordered(anchor, focus);
                let spans = self.stretches(&from, &to);
                let boxes =
                    spans.iter().flat_map(|span| geometry.stretch(span.block, &span.part, span.start, span.end));
                let at_end = self.line_end.as_ref().filter(|end| *end == focus);
                let caret = at_end.and_then(|end| geometry.caret_after(end)).or_else(|| geometry.caret(focus));
                (caret, boxes.collect())
            }
        };
        let (style, shape) = (self.selection_style(), self.selection_shape());
        let atom = self.selected_atom().map(|(_, kind)| kind);
        let (selected, section) = (self.selected_counts(), self.section_counts());
        let empty_caption = self.selection.focus().is_some_and(|focus| {
            focus.part == Part::Caption && self.document.text(focus.block, &focus.part).is_none_or(Text::is_empty)
        });
        let caption_place = self.caption_place(geometry).filter(|_| !empty_caption);
        let cells = self.cells(geometry);
        let (selection, title_part) = (self.selection.clone(), self.title_part);
        let (heading, chapter_file) = (self.section_heading(), self.chapter_file_here());
        Shown {
            selection,
            caret,
            boxes,
            style,
            shape,
            atom,
            selected,
            section,
            empty_caption,
            caption_place,
            cells,
            title_part,
            heading,
            chapter_file,
            language: self.language_here(),
            only: self.only_here(),
        }
    }

    /// Where the caption of the block of the selection would be typed (see [`Shown::caption_place`]).
    fn caption_place(&self, geometry: &Geometry) -> Option<CaptionPlace> {
        let block = self.block_here()?;
        let is_empty = self.document.text(block, &Part::Caption).is_some_and(Text::is_empty);
        let at = Position { block, part: Part::Caption, offset: 0 };
        let caret = is_empty.then(|| geometry.caret(&at)).flatten()?;
        Some(CaptionPlace { block, caret })
    }

    /// Where the cells to show are (see [`Shown::cells`]).
    fn cells(&self, geometry: &Geometry) -> Vec<CellPlace> {
        let here = self.block_here();
        let shows = |block: &&Block| match &block.kind {
            BlockKind::Table(table) => Some(block.id) == here || table.rows.iter().flatten().all(Text::is_empty),
            _ => false,
        };
        let tables = self.document.blocks().iter().filter(shows);
        tables.flat_map(|table| geometry.cells(&self.document, table.id)).collect()
    }

    /// The language around the caret (see [`Shown::language`]).
    fn language_here(&self) -> Option<String> {
        self.document.language_of(self.block_here()?).map(str::to_string)
    }

    /// The counts of the selected text (see [`Shown::selected`]).
    fn selected_counts(&self) -> Option<Counts> {
        let (from, to) = self.range()?;
        let mut total = Counts::default();
        for span in self.stretches(&from, &to) {
            let text = self.document.text(span.block, &span.part)?;
            let piece = text.slice(span.start..span.end).ok()?;
            let counts = count_text(&piece);
            total.words += counts.words;
            total.characters += counts.characters;
        }
        Some(total)
    }

    /// The counts of the section the selection is in (see [`Shown::section`]).
    fn section_counts(&self) -> Option<Counts> {
        Some(count_section(&self.document, self.block_here()?))
    }

    /// The block the caret is in, or the one that is selected.
    fn block_here(&self) -> Option<BlockId> {
        match &self.selection {
            Selection::Text { focus, .. } => Some(focus.block),
            Selection::Block(block) => Some(*block),
            Selection::Nothing => None,
        }
    }

    /// The headings above the caret, the nearest first, with that of its own block.
    fn headings_above(&self) -> impl Iterator<Item = (BlockId, &Heading)> {
        let here = self.block_here().and_then(|block| self.document.index_of(block));
        let blocks = here.and_then(|rank| self.document.blocks().get(..=rank)).unwrap_or_default();
        blocks.iter().rev().filter_map(|block| match &block.kind {
            BlockKind::Heading(heading) => Some((block.id, heading)),
            _ => None,
        })
    }

    /// The heading of the section the caret is in (see [`Shown::heading`]).
    fn section_heading(&self) -> Option<BlockId> {
        self.headings_above().next().map(|(block, _)| block)
    }

    /// The file of the chapter the caret is in (see [`Shown::chapter_file`]).
    fn chapter_file_here(&self) -> Option<String> {
        self.headings_above().find(|(_, heading)| heading.level == 1)?.1.file.clone()
    }

    /// The shape of the block the caret is in (see [`Shown::shape`]).
    fn selection_shape(&self) -> Option<Shape> {
        let Selection::Text { focus, .. } = &self.selection else { return None };
        // Only the body of a block has a shape: a caption or a cell is not a paragraph
        // that could become a heading.
        if focus.part != Part::Body {
            return None;
        }
        Shape::of(&self.document.block(focus.block)?.kind)
    }

    /// The style set at this very caret, if one is.
    pub(super) fn style_set(&self) -> Option<&CharStyle> {
        self.caret_style.as_ref().filter(|(caret, _)| *caret == self.selection).map(|(_, style)| style)
    }

    /// The style letters typed at the selection take: the one set at the caret, else that of the first letter
    /// selected or of the letter before the caret.
    pub(super) fn typing_style(&self) -> CharStyle {
        match &self.selection {
            Selection::Text { anchor, focus } if anchor == focus && self.style_set().is_none() => {
                let text = self.document.text(focus.block, &focus.part);
                text.map(|text| text.typing_style(focus.offset)).unwrap_or_default()
            }
            _ => self.selection_style(),
        }
    }

    /// The character style at the selection (see [`Shown::style`]).
    pub(super) fn selection_style(&self) -> CharStyle {
        if let Some(style) = self.style_set() {
            return style.clone();
        }
        let Selection::Text { anchor, focus } = &self.selection else { return CharStyle::default() };
        let (from, to) = self.ordered(anchor, focus);
        let Some(text) = self.document.text(from.block, &from.part) else { return CharStyle::default() };
        // `style_at` gives the style of the character before an offset. With a stretch
        // selected, its first character is the one after its start.
        let offset = if from == to { from.offset } else { (from.offset + 1).min(text.len()) };
        text.style_at(offset)
    }
}

//! Copying and pasting.
//!
//! What is copied is the selection **as source**: the same Markdown the document is
//! saved as. Pasted back into a document it gives the same formulas, citations and
//! styles; pasted into another program it is readable text.
//!
//! What is pasted is either such source, or plain text from another program (each of
//! its lines is then a paragraph, and none of its characters means anything special).
//! The window says which: it knows whether the text comes from decker.

use decker_doc::edit::{Command, EditError};
use decker_doc::{Block, BlockAttrs, BlockId, BlockKind, Document, Paragraph, Part, Position};
use decker_text::markdown::Names;
use decker_text::Text;
use serde::Serialize;
use ts_rs::TS;

use super::paste::cells_of_text;
use super::Selection;
use crate::open::OpenDocument;

/// The name of a paste in the Edit menu ("Undo Paste").
const PASTE: &str = "Paste";

/// What a selection is when it is copied.
#[derive(Debug, Clone, PartialEq)]
pub enum Copied {
    /// Words inside one text (a paragraph, a cell, a caption): they join the text where
    /// they are pasted.
    Words {
        /// The words.
        text: Text,
        /// The block they are in, whose exercise the HTML of the clipboard prints the points of.
        block: BlockId,
        /// The language of their block, when it has one: the HTML of the clipboard prints
        /// their notations in it.
        language: Option<String>,
    },
    /// Blocks, the first and the last cut where the selection starts and ends.
    Blocks(Vec<Block>),
}

/// What a copy says of the edition the window shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, TS, schemars::JsonSchema)]
pub struct NotCopied {
    /// How many parts were selected and not copied, because this edition leaves them out.
    pub parts: usize,
    /// Whether what was copied is itself something that this edition leaves out.
    pub is_dimmed: bool,
}

/// A copy of the selection of a document.
#[derive(Debug, Clone, PartialEq)]
pub struct CopiedPart {
    /// What it is, as the model has it.
    pub what: Copied,
    /// The same as source (Markdown), to put on the clipboard.
    pub source: String,
    /// What it says of the edition viewed.
    pub left: NotCopied,
}

impl OpenDocument {
    /// A copy of the selection; `None` when nothing is selected.
    ///
    /// Text selected inside one paragraph (or one cell, one caption) is given as that
    /// text alone; a selection over several blocks is given as those blocks, the first
    /// and the last cut where the selection starts and ends.
    ///
    /// `viewed` is the edition the window shows. What it dims is not copied, except when nothing else is selected:
    /// words chosen inside a dimmed paragraph are the ones the person wants.
    pub fn copied(&self, viewed: Option<&str>) -> Option<CopiedPart> {
        let (what, left) = self.copied_parts(viewed)?;
        let source = match &what {
            // A piece of a line: the spaces at its ends are part of it, which the text of a paragraph drops.
            Copied::Words { text, .. } => decker_text::markdown::write_on_one_line(text),
            Copied::Blocks(blocks) => {
                let mut fragment = Document::new();
                for block in blocks {
                    fragment.insert(fragment.blocks().len(), block.attrs.clone(), block.kind.clone());
                }
                // A chapter that is copied does not take its file along.
                decker_doc::format::write(&fragment.in_one_file()).ok()?
            }
        };
        Some(CopiedPart { what, source, left })
    }

    /// What the selection is, as the model has it: words of one text, or blocks.
    fn copied_parts(&self, viewed: Option<&str>) -> Option<(Copied, NotCopied)> {
        let blocks: Vec<Block> = match &self.selection {
            Selection::Nothing => return None,
            Selection::Block(block) => self.document.blocks()[self.document.group(*block)?].to_vec(),
            Selection::Text { .. } => {
                let (from, to) = self.range()?;
                if from.block == to.block && from.part == to.part {
                    let text = self.document.text(from.block, &from.part)?;
                    let language = self.document.language_of(from.block).map(str::to_string);
                    let words =
                        Copied::Words { text: text.slice(from.offset..to.offset).ok()?, block: from.block, language };
                    let block = self.document.block(from.block).cloned();
                    return Some((words, self.without_dimmed(block.into_iter().collect(), viewed).1));
                }
                let (first, last) = (self.document.index_of(from.block)?, self.document.index_of(to.block)?);
                let mut blocks = self.document.blocks().get(first..=last)?.to_vec();
                // Only the body of a paragraph is cut: a table or a figure that the
                // selection starts or ends in is taken whole.
                trim(blocks.last_mut(), &to, |text, offset| text.slice(0..offset));
                trim(blocks.first_mut(), &from, |text, offset| text.slice(offset..text.len()));
                blocks
            }
        };
        let (blocks, left) = self.without_dimmed(blocks, viewed);
        Some((Copied::Blocks(blocks), left))
    }

    /// Pastes text in the place of the selection. `source` says the text is source
    /// copied from a decker document; otherwise it is plain text.
    ///
    /// One paragraph goes into the line where the caret is. Several blocks go between
    /// the two halves of the paragraph the caret is in. Either way it is one step to
    /// undo. Plain text with tabs in it (cells copied from a spreadsheet) goes over the
    /// cells of a table when the caret is in one.
    pub(super) fn paste(&mut self, text: &str, source: bool) -> Result<bool, EditError> {
        let depth = self.history.depth();
        let pasted = match cells_of_text(text).filter(|_| !source && self.cell_focus().is_some()) {
            Some(rows) => self.paste_cells(rows)?,
            None => {
                let blocks = if source { self.read_source(text) } else { None }
                    .unwrap_or_else(|| plain(text).into_iter().map(Pasted::from).collect());
                self.paste_kinds(blocks)?
            }
        };
        self.history.join_since(depth, PASTE);
        Ok(pasted)
    }

    /// Pastes blocks the host read from another program's HTML, as one step to undo.
    pub(super) fn paste_parsed(&mut self, blocks: Vec<BlockKind>) -> Result<bool, EditError> {
        let depth = self.history.depth();
        let pasted = self.paste_kinds(blocks.into_iter().map(Pasted::from).collect())?;
        self.history.join_since(depth, PASTE);
        Ok(pasted)
    }

    /// Puts blocks where the caret is, the way their number and the caret's place ask.
    fn paste_kinds(&mut self, blocks: Vec<Pasted>) -> Result<bool, EditError> {
        Ok(match blocks.as_slice() {
            [] => false,
            // Their words would lose their tags there, and everyone would read them.
            _ if self.in_small_text() && blocks.iter().any(Pasted::has_tags) => return Err(EditError::OtherEditions),
            // A table pasted where the caret is in a cell of a table: its cells go over
            // the cells from there.
            [Pasted { kind: BlockKind::Table(table), .. }] if self.cell_focus().is_some() => {
                self.paste_cells(table.rows.clone())?
            }
            // One with tags stays a block: its words are not for every edition.
            [Pasted { kind: BlockKind::Paragraph(paragraph), tags, .. }] if tags.only.is_empty() => {
                self.put(paragraph.text.clone())?
            }
            _ if self.in_small_text() => {
                // A cell or a caption holds one text: the pasted blocks go in as their
                // words, one after the other.
                let words: Vec<String> =
                    blocks.iter().filter_map(|pasted| pasted.kind.text(&Part::Body)).map(Text::to_plain).collect();
                self.put(Text::plain(&words.join(" ")))?
            }
            _ => self.paste_blocks(blocks)?,
        })
    }

    /// The blocks a source describes; `None` when it cannot be read as a document.
    fn read_source(&self, text: &str) -> Option<Vec<Pasted>> {
        if !text.contains('\n') {
            // One line: words copied from inside a paragraph. They are read as a line
            // of text, where the spaces at the ends count; read as a document, they
            // would be dropped.
            let labels = self.others().labels_with(&self.document);
            let names = Names { labels, acronyms: self.companions.acronyms() };
            let text = decker_text::markdown::read(text, &names);
            return Some(vec![Pasted::from(BlockKind::Paragraph(Paragraph { text }))]);
        }
        let fragment = decker_doc::format::read(text, &self.companions.acronyms()).ok()?;
        let pasted = |block: &Block| Pasted {
            depth: block.attrs.depth(),
            tags: block.attrs.tags_alone(),
            kind: block.kind.clone(),
        };
        Some(fragment.blocks().iter().map(pasted).collect())
    }

    /// Whether the caret is in a text that cannot be cut in two blocks: a cell, a
    /// caption, a note.
    fn in_small_text(&self) -> bool {
        self.selection.focus().is_some_and(|focus| focus.part != Part::Body)
    }

    /// Puts several blocks where the caret is.
    fn paste_blocks(&mut self, blocks: Vec<Pasted>) -> Result<bool, EditError> {
        self.delete_range()?;
        let Room { mut after, emptied, depth } = self.make_room()?;
        // The tags of the place, for the blocks that have none of their own.
        let mut place = emptied.and_then(|id| self.document.block(id)).map(|block| block.attrs.tags_alone());
        for Pasted { depth: own, tags, kind } in blocks {
            self.command(super::insertion(after, kind, depth.saturating_add(own)))?;
            // The new block is the one after `after`, or the first of the document.
            let rank = after.and_then(|id| self.document.index_of(id)).map_or(0, |rank| rank + 1);
            let Some(made) = self.document.blocks().get(rank) else { continue };
            after = Some(made.id);
            let given = made.attrs.clone();
            // The first one is made between what was there.
            let place = place.get_or_insert_with(|| given.tags_alone());
            let wanted = match own {
                _ if !tags.only.is_empty() => tags,
                0 => place.clone(),
                _ => BlockAttrs::default(),
            };
            if !given.has_tags_of(&wanted) {
                let attrs = given.with_tags_of(&wanted);
                self.command(Command::ChangeAttrs { block: made.id, attrs })?;
            }
        }
        if let Some(empty) = emptied {
            self.command(Command::RemoveBlock { block: empty })?;
        }
        // The caret goes to the end of what was pasted.
        let Some(last) = after.and_then(|id| self.document.block(id)) else { return Ok(true) };
        self.selection = match last.kind.text(&Part::Body) {
            Some(text) => Selection::caret(Position::body(last.id, text.len())),
            None => Selection::Block(last.id),
        };
        Ok(true)
    }

    /// Makes the place where blocks are pasted.
    fn make_room(&mut self) -> Result<Room, EditError> {
        let before = |open: &OpenDocument, block: BlockId| {
            let rank = open.document.index_of(block).unwrap_or(0);
            rank.checked_sub(1).and_then(|rank| open.document.blocks().get(rank)).map(|block| block.id)
        };
        let next_to =
            |open: &OpenDocument, block: BlockId| open.document.block(block).map_or(0, decker_doc::depth_next_to);
        match self.selection.clone() {
            Selection::Nothing => {
                Ok(Room { after: self.document.blocks().last().map(|block| block.id), emptied: None, depth: 0 })
            }
            Selection::Block(block) => Ok(Room { after: Some(block), emptied: None, depth: next_to(self, block) }),
            Selection::Text { focus, .. } => {
                let length = self.document.text(focus.block, &focus.part).map_or(0, Text::len);
                let own = self.document.block(focus.block).map_or(0, |block| block.attrs.depth());
                if length == 0 {
                    Ok(Room { after: Some(focus.block), emptied: Some(focus.block), depth: own })
                } else if focus.offset == 0 {
                    Ok(Room { after: before(self, focus.block), emptied: None, depth: own })
                } else if focus.offset >= length {
                    Ok(Room { after: Some(focus.block), emptied: None, depth: next_to(self, focus.block) })
                } else {
                    // In the middle of a paragraph: it is cut in two, and the blocks go
                    // between the halves.
                    self.command(Command::Split { at: focus.clone() })?;
                    Ok(Room { after: Some(focus.block), emptied: None, depth: next_to(self, focus.block) })
                }
            }
        }
    }
}

/// A block that is pasted.
struct Pasted {
    /// How many of the pasted ones it is inside of.
    depth: u8,
    /// The tags it had where it was copied.
    tags: BlockAttrs,
    /// What it is.
    kind: BlockKind,
}

impl Pasted {
    /// Whether only some editions print it.
    fn has_tags(&self) -> bool {
        self.kind.is_solution() || !self.tags.only.is_empty()
    }
}

impl From<BlockKind> for Pasted {
    fn from(kind: BlockKind) -> Pasted {
        Pasted { depth: 0, tags: BlockAttrs::default(), kind }
    }
}

/// The place where blocks are pasted.
struct Room {
    /// The block they go after; `None` for the start of the document.
    after: Option<BlockId>,
    /// The empty paragraph the caret was in, whose place they take.
    emptied: Option<BlockId>,
    /// How many blocks they go inside of.
    depth: u8,
}

/// Cuts the body of the block an end of the selection is in. `keep` gives the part of
/// the text that is selected.
fn trim(
    block: Option<&mut Block>,
    end: &Position,
    keep: impl Fn(&Text, usize) -> Result<Text, decker_text::TextError>,
) {
    if end.part != Part::Body {
        return;
    }
    if let Some(text) = block.and_then(|block| block.kind.text_mut(&Part::Body)) {
        if let Ok(kept) = keep(text, end.offset) {
            *text = kept;
        }
    }
}

/// Plain text as paragraphs: one for each line that holds something. A few words of a line keep the spaces around
/// them, which part them from those they go between.
fn plain(text: &str) -> Vec<BlockKind> {
    let line = text.trim_matches(|sign: char| sign.is_whitespace() && sign != ' ');
    if !line.contains('\n') && !line.trim().is_empty() {
        return vec![BlockKind::Paragraph(Paragraph { text: Text::plain(line) })];
    }
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| BlockKind::Paragraph(Paragraph { text: Text::plain(line) }))
        .collect()
}

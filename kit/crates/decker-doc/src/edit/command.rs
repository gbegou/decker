//! The commands as data: what a window sends to ask for an edit.
//!
//! A command of [`Editor`] is a method; a method cannot be sent from one thread to
//! another, written in a log or replayed. [`Command`] is the same list as values: one
//! variant per method, holding its arguments. [`Editor::run`] calls the method.
//!
//! The list is closed on purpose: the compiler then checks that every command a window
//! can send is handled.

use decker_layout::Layout;
use decker_text::{StyleChange, Text};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Change, Decision, Direction, EditError, Editor, Query, Scope, Shape, Span};
use crate::block::{BlockAttrs, BlockId, BlockKind};
use crate::comment::CommentId;
use crate::document::Position;
use crate::meta::Metadata;
use crate::picture_info::PictureChange;
use crate::table::{Column, Merge};

/// One command, with its arguments. Each variant is documented by the method of
/// [`Editor`] it calls.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum Command {
    /// [`Editor::insert`]: types a text at a place.
    Insert {
        /// Where.
        at: Position,
        /// What.
        text: Text,
    },
    /// [`Editor::replace`]: types a text over a selection.
    Replace {
        /// The selection.
        span: Span,
        /// What takes its place.
        text: Text,
    },
    /// [`Editor::delete`]: deletes a selection.
    Delete {
        /// The selection.
        span: Span,
    },
    /// [`Editor::restyle`]: bold, italic and the rest, on a selection.
    Restyle {
        /// The selection.
        span: Span,
        /// What changes in its style.
        change: StyleChange,
    },
    /// [`Editor::split`]: the Enter key.
    Split {
        /// Where the block is cut.
        at: Position,
    },
    /// [`Editor::join_backward`]: Backspace at the start of a block.
    JoinBackward {
        /// The block joined to the one before it.
        block: BlockId,
    },
    /// [`Editor::join_forward`]: Delete at the end of a block.
    JoinForward {
        /// The block the next one is joined to.
        block: BlockId,
    },
    /// [`Editor::reshape`]: the Style menu.
    Reshape {
        /// The block whose kind changes; its text stays.
        block: BlockId,
        /// What it becomes.
        shape: Shape,
    },
    /// [`Editor::indent`]: Tab and Shift+Tab in a list.
    Indent {
        /// The list item.
        block: BlockId,
        /// Deeper, or back.
        deeper: bool,
    },
    /// [`Editor::insert_block`]: the Insert menu.
    InsertBlock {
        /// The block it comes after; `None` puts it first.
        after: Option<BlockId>,
        /// What it holds. Boxed (kept behind a pointer) because a kind is large and
        /// would make every command as large.
        kind: Box<BlockKind>,
        /// Whether it belongs to the block before it.
        continues: bool,
        /// How much deeper than right inside it is ([`crate::BlockAttrs::deeper`]); left out, it goes where
        /// `after` is.
        #[serde(default)]
        #[ts(optional)]
        deeper: Option<u8>,
    },
    /// [`Editor::remove_block`].
    RemoveBlock {
        /// The block taken out, with those that continue it.
        block: BlockId,
    },
    /// [`Editor::move_block`].
    MoveBlock {
        /// The block that moves, with those that continue it.
        block: BlockId,
        /// Up or down.
        direction: Direction,
    },
    /// [`Editor::delete_between`]: deletes a selection that spans blocks.
    DeleteBetween {
        /// Where the selection starts.
        from: Position,
        /// Where it ends.
        to: Position,
    },
    /// [`Editor::change_block`]: an inspector changed a field of a block.
    ChangeBlock {
        /// The block the inspector shows.
        block: BlockId,
        /// What it holds now.
        kind: Box<BlockKind>,
    },
    /// [`Editor::change_attrs`]: an inspector changed an attribute of a block.
    ChangeAttrs {
        /// The block the inspector shows.
        block: BlockId,
        /// Its attributes now.
        attrs: BlockAttrs,
    },
    /// [`Editor::set_label`]: the label changed, and every cross-reference to it.
    SetLabel {
        /// The block that takes the label, or the figure whose panel takes it.
        block: BlockId,
        /// The rank of the panel of a figure whose label it is; `None` for the label of
        /// the block.
        picture: Option<usize>,
        /// The label; `None` for none.
        label: Option<String>,
    },
    /// [`Editor::set_block_language`]: the language of a whole block, or none.
    SetBlockLanguage {
        /// The block written in that language.
        block: BlockId,
        /// Its language tag now; `None` is the document's.
        language: Option<String>,
    },
    /// [`Editor::set_only`]: the editions some blocks are in.
    SetOnly {
        /// The blocks.
        blocks: Vec<BlockId>,
        /// The tags of the editions that show them; empty for all editions.
        only: Vec<String>,
    },
    /// [`Editor::rename_tag`]: another name for a tag, everywhere.
    RenameTag {
        /// The tag.
        from: String,
        /// Its new name.
        to: String,
    },
    /// [`Editor::insert_row`].
    InsertRow {
        /// The table.
        block: BlockId,
        /// The rank the new row takes.
        at: usize,
    },
    /// [`Editor::insert_column`].
    InsertColumn {
        /// The table.
        block: BlockId,
        /// The rank the new column takes.
        at: usize,
    },
    /// [`Editor::remove_row`].
    RemoveRow {
        /// The table.
        block: BlockId,
        /// The rank of the row taken out, from 0.
        row: usize,
    },
    /// [`Editor::remove_column`].
    RemoveColumn {
        /// The table.
        block: BlockId,
        /// The rank of the column taken out, from 0.
        column: usize,
    },
    /// [`Editor::merge_cells`].
    MergeCells {
        /// The table.
        block: BlockId,
        /// The cells that become one.
        merge: Merge,
    },
    /// [`Editor::unmerge_cells`].
    UnmergeCells {
        /// The table.
        block: BlockId,
        /// The row of the merged cell.
        row: usize,
        /// The column of the merged cell.
        column: usize,
    },
    /// [`Editor::set_column`].
    SetColumn {
        /// The table.
        block: BlockId,
        /// The rank of the column that changes, from 0.
        column: usize,
        /// Its alignment and width now.
        to: Column,
    },
    /// [`Editor::set_header_rows`].
    SetHeaderRows {
        /// The table.
        block: BlockId,
        /// How many of its first rows are headers.
        rows: usize,
    },
    /// [`Editor::decide`]: accepts or rejects tracked changes.
    Decide {
        /// Which changes.
        scope: Scope,
        /// Accept or reject.
        decision: Decision,
    },
    /// [`Editor::add_comment`].
    AddComment {
        /// What the comment is about.
        span: Span,
        /// What it says.
        words: String,
    },
    /// [`Editor::remove_comment`].
    RemoveComment {
        /// The comment.
        id: CommentId,
    },
    /// [`Editor::reply`].
    Reply {
        /// The comment answered.
        id: CommentId,
        /// The answer.
        words: String,
    },
    /// [`Editor::set_resolved`].
    SetResolved {
        /// The comment.
        id: CommentId,
        /// Resolved, or open again.
        resolved: bool,
    },
    /// [`Editor::set_metadata`].
    SetMetadata(Box<Metadata>),
    /// [`Editor::propose_metadata`]: the same from a script, whose changes are tracked when those of a person are.
    ProposeMetadata(Box<Metadata>),
    /// [`Editor::set_picture_info`]: the caption and the credit of a picture, wherever it is used.
    SetPictureInfo(Box<PictureChange>),
    /// [`Editor::show_picture_caption`]: whether a figure prints the caption of a picture.
    ShowPictureCaption {
        /// The figure.
        block: BlockId,
        /// Which of its pictures, from 0.
        picture: usize,
        /// Printed, or not.
        shown: bool,
    },
    /// [`Editor::set_layout`].
    SetLayout(Box<Layout>),
    /// [`Editor::set_tracking`]: whether edits are recorded as tracked changes.
    SetTracking(bool),
    /// [`Editor::set_numbers_on_demand`]: whether the numbers wait to be updated until asked.
    SetNumbersOnDemand(bool),
    /// [`Editor::keep_in_files`]: chapters go in files of their own.
    KeepInFiles {
        /// The headings of the chapters; none means all the chapters of the document.
        chapters: Vec<BlockId>,
    },
    /// [`Editor::keep_in_main`]: chapters go back in the file of the document.
    KeepInMain {
        /// The headings of the chapters; none means all the chapters of the document.
        chapters: Vec<BlockId>,
    },
    /// [`Editor::rename_chapter_file`]: the file of a chapter takes another name.
    RenameChapterFile {
        /// The heading of the chapter.
        chapter: BlockId,
        /// The new name, from the folder of the document: `chapters/tank.md`.
        file: String,
    },
    /// [`Editor::replace_found`]: other words in the place of a find.
    ReplaceFound {
        /// The find.
        span: Span,
        /// The new words.
        with: String,
    },
    /// [`Editor::rename_citations`]: the key of an entry changed.
    RenameCitations {
        /// The key the citations have.
        from: String,
        /// The key they take.
        to: String,
    },
    /// [`Editor::rename_notation`]: the name of a notation or an acronym changed.
    RenameNotation {
        /// The name the uses have.
        from: String,
        /// The name they take.
        to: String,
    },
    /// [`Editor::rename_value`]: the name of a value changed.
    RenameValue {
        /// The name the formulas have.
        from: String,
        /// The name they take.
        to: String,
    },
    /// [`Editor::replace_all`]: other words in the place of every find.
    ReplaceAll {
        /// What is looked for.
        query: Query,
        /// The new words.
        with: String,
    },
    /// [`Editor::replace_in_title_block`]: other words in the title, the abstract and the
    /// keywords.
    ReplaceInTitleBlock {
        /// What is looked for.
        query: Query,
        /// The new words.
        with: String,
    },
}

impl Command {
    /// Whether the command is typing or deleting inside a text: commands a person makes
    /// many of in a row, which are undone together.
    pub fn is_typing(&self) -> bool {
        matches!(self, Command::Insert { .. } | Command::Replace { .. } | Command::Delete { .. })
    }
}

impl Editor<'_> {
    /// Runs a command given as data: calls the method it names.
    ///
    /// ```
    /// use decker_doc::edit::{Command, Editor, Stamp};
    /// use decker_doc::{BlockKind, Document, Paragraph, Part, Position};
    /// use decker_text::Text;
    ///
    /// let mut document = Document::new();
    /// let block = document.push(BlockKind::Paragraph(Paragraph::default()));
    /// let command = Command::Insert { at: Position::body(block, 0), text: Text::plain("Deep") };
    /// Editor::new(&mut document, Stamp::default()).run(command)?;
    /// assert_eq!(document.text(block, &Part::Body).unwrap().to_plain(), "Deep");
    /// # Ok::<(), decker_doc::edit::EditError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// The error of the method: see each.
    pub fn run(&mut self, command: Command) -> Result<Change, EditError> {
        match command {
            Command::Insert { at, text } => self.insert(&at, text),
            Command::Replace { span, text } => self.replace(&span, text),
            Command::Delete { span } => self.delete(&span),
            Command::Restyle { span, change } => self.restyle(&span, &change),
            Command::Split { at } => self.split(&at),
            Command::JoinBackward { block } => self.join_backward(block),
            Command::JoinForward { block } => self.join_forward(block),
            Command::Reshape { block, shape } => self.reshape(block, &shape),
            Command::Indent { block, deeper } => self.indent(block, deeper),
            // `*kind` takes the kind out of its box.
            Command::InsertBlock { after, kind, continues, deeper } => {
                self.insert_block(after, *kind, continues, deeper)
            }
            Command::RemoveBlock { block } => self.remove_block(block),
            Command::MoveBlock { block, direction } => self.move_block(block, direction),
            Command::DeleteBetween { from, to } => self.delete_between(&from, &to),
            Command::ChangeBlock { block, kind } => self.change_block(block, *kind),
            Command::ChangeAttrs { block, attrs } => self.change_attrs(block, attrs),
            Command::SetOnly { blocks, only } => self.set_only(&blocks, &only),
            Command::RenameTag { from, to } => self.rename_tag(&from, &to),
            Command::SetBlockLanguage { block, language } => self.set_block_language(block, language),
            Command::SetLabel { block, picture, label } => self.set_label(block, picture, label.as_deref()),
            Command::SetPictureInfo(info) => self.set_picture_info(*info),
            Command::ShowPictureCaption { block, picture, shown } => self.show_picture_caption(block, picture, shown),
            other => self.run_more(other),
        }
    }

    /// The second half of [`Editor::run`]: tables, review, the whole document. (Split in
    /// two so that neither function is long.)
    fn run_more(&mut self, command: Command) -> Result<Change, EditError> {
        match command {
            Command::InsertRow { block, at } => self.insert_row(block, at),
            Command::InsertColumn { block, at } => self.insert_column(block, at),
            Command::RemoveRow { block, row } => self.remove_row(block, row),
            Command::RemoveColumn { block, column } => self.remove_column(block, column),
            Command::MergeCells { block, merge } => self.merge_cells(block, merge),
            Command::UnmergeCells { block, row, column } => self.unmerge_cells(block, row, column),
            Command::SetColumn { block, column, to } => self.set_column(block, column, to),
            Command::SetHeaderRows { block, rows } => self.set_header_rows(block, rows),
            Command::Decide { scope, decision } => self.decide(&scope, decision),
            // The identity of the new comment is dropped here: it is read from the
            // document, where the comment now is.
            Command::AddComment { span, words } => self.add_comment(&span, &words).map(|(_, change)| change),
            Command::RemoveComment { id } => self.remove_comment(id),
            Command::Reply { id, words } => self.reply(id, &words),
            Command::SetResolved { id, resolved } => self.set_resolved(id, resolved),
            Command::SetMetadata(meta) => self.set_metadata(*meta),
            Command::ProposeMetadata(meta) => self.propose_metadata(*meta),
            Command::SetLayout(layout) => self.set_layout(*layout),
            Command::SetTracking(on) => self.set_tracking(on),
            Command::SetNumbersOnDemand(on) => self.set_numbers_on_demand(on),
            Command::KeepInFiles { chapters } => self.keep_in_files(&chapters),
            Command::KeepInMain { chapters } => self.keep_in_main(&chapters),
            Command::RenameChapterFile { chapter, file } => self.rename_chapter_file(chapter, &file),
            Command::ReplaceFound { span, with } => self.replace_found(&span, &with),
            Command::ReplaceAll { query, with } => self.replace_all(&query, &with),
            Command::ReplaceInTitleBlock { query, with } => self.replace_in_title_block(&query, &with),
            Command::RenameCitations { from, to } => self.rename_citations(&from, &to),
            Command::RenameNotation { from, to } => self.rename_notation(&from, &to),
            Command::RenameValue { from, to } => self.rename_value(&from, &to),
            // The commands of `run`. `unreachable!` stops the program with a message if
            // this line is ever run, which would be a bug: `run` handles them all.
            _ => unreachable!("run handles this command before run_more"),
        }
    }
}

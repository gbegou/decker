//! The commands as data: what a window sends to ask for an edit.
//!
//! A command of [`Editor`] is a method; a method cannot be sent from one thread to
//! another, written in a log or replayed. [`Command`] is the same list as values: one
//! variant per method, holding what it needs besides the selection. [`Editor::run`]
//! calls the method with the selection.
//!
//! The list is closed on purpose: the compiler then checks that every command a window
//! can send is handled.

use decker_doc::edit::Query;
use decker_doc::{BlockKind, Column, Crop, Merge, Metadata, PictureChange};
use decker_text::{Paint, StyleChange, Text};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    Alignment, Change, Clipboard, EditError, Editor, Field, FieldChange, Fielded, NewElement, NewSlide, Order,
    ParagraphChange, ReviewCommand, Selection, SlideChange, SlideSpan,
};
use crate::animation::Step;
use crate::element::{ElementAttrs, ElementId, ElementKind};
use crate::geometry::{Axis, Point, Rect, Size};
use crate::presentation::Settings;
use crate::reveal::Reveal;
use crate::shape::PathNode;
use crate::theme::Preset;

/// One command, with what it needs besides the selection. Each variant is documented by
/// the method of [`Editor`] it calls.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
// In TypeScript it is `SlideCommand`: a window also knows the document's `Command`, and the two
// would be written to one file.
#[ts(rename = "SlideCommand")]
#[schemars(rename = "SlideCommand")]
pub enum Command {
    /// [`Editor::place`]: elements dragged or resized to new rectangles.
    Place(Vec<(ElementId, Rect)>),
    /// [`Editor::rotate`]: the elements selected rotated to an angle, in degrees.
    Rotate(f64),
    /// [`Editor::nudge`]: the elements selected moved by an offset, in points.
    Nudge(Point),
    /// [`Editor::align`].
    Align(Alignment),
    /// [`Editor::distribute`].
    Distribute(Axis),
    /// [`Editor::flip`].
    Flip(Axis),
    /// [`Editor::align_to_slide`].
    AlignToSlide(Alignment),
    /// [`Editor::distribute_on_slide`].
    DistributeOnSlide(Axis),
    /// [`Editor::paste_style`]: the style of this element given to those selected.
    PasteStyle(ElementId),
    /// [`Editor::set_locked`].
    SetLocked(bool),
    /// [`Editor::set_hidden`].
    SetHidden(bool),
    /// [`Editor::reorder`].
    Reorder(Order),
    /// [`Editor::group`].
    Group,
    /// [`Editor::ungroup`].
    Ungroup,
    /// [`Editor::insert_element`]: the Insert menu.
    InsertElement {
        /// What kind of element.
        what: NewElement,
        /// Where; `None` for where its kind suits.
        rect: Option<Rect>,
    },
    /// [`Editor::add_field`]: the slide number, the date or a footer, on the layout.
    AddField(Field),
    /// [`Editor::share_repeated`]: the numbers and footers typed on every slide become one box of the layout.
    ShareRepeated,
    /// [`Editor::change_element`]: the whole content of an element, as a script gives it.
    /// Boxed (kept behind a pointer) because a content is large and would make every
    /// command as large.
    ChangeElement(Box<ElementKind>),
    /// [`Editor::change_attrs`]: all the attributes of an element, as a script gives them.
    ChangeAttrs(ElementAttrs),
    /// Deletes what is selected: [`Editor::delete_slides`],
    /// [`Editor::delete_elements`] or [`Editor::delete_text`].
    Delete,
    /// Deletes what is selected, named "Cut": the session takes the clipboard first,
    /// with [`Clipboard::copy`] (or calls [`Editor::cut`], which does both).
    Cut,
    /// Copies what is selected: [`Editor::duplicate_slides`] or
    /// [`Editor::duplicate_elements`].
    Duplicate,
    /// [`Editor::paste`].
    Paste(Clipboard),
    /// [`Editor::paste_plain`]: text of another program, a paragraph a line.
    PastePlain(String),
    /// [`Editor::paste_blocks`]: what the HTML of another program says.
    PasteBlocks(Vec<BlockKind>),
    /// [`Editor::insert`]: types a text over the selection.
    Insert(Text),
    /// [`Editor::split`]: the Enter key.
    Split,
    /// [`Editor::join_backward`]: Backspace at the start of a paragraph.
    JoinBackward,
    /// [`Editor::join_forward`]: Delete at the end of a paragraph.
    JoinForward,
    /// [`Editor::restyle`]: bold, italic and the rest.
    Restyle(StyleChange),
    /// [`Editor::format_paragraphs`]: alignment, bullet, size, font of paragraphs.
    FormatParagraphs(ParagraphChange),
    /// [`Editor::indent`]: Tab and Shift+Tab on bullets.
    Indent {
        /// Deeper, or back.
        deeper: bool,
    },
    /// [`Editor::insert_row`].
    InsertRow {
        /// The rank the new row takes.
        at: usize,
    },
    /// [`Editor::insert_column`].
    InsertColumn {
        /// The rank the new column takes.
        at: usize,
    },
    /// [`Editor::remove_row`].
    RemoveRow {
        /// The row.
        row: usize,
    },
    /// [`Editor::remove_column`].
    RemoveColumn {
        /// The column.
        column: usize,
    },
    /// [`Editor::merge_cells`].
    MergeCells(Merge),
    /// [`Editor::unmerge_cells`].
    UnmergeCells {
        /// The row of the merged cell.
        row: usize,
        /// Its column.
        column: usize,
    },
    /// [`Editor::set_column`].
    SetColumn {
        /// The column.
        column: usize,
        /// Its alignment and width now.
        to: Column,
    },
    /// [`Editor::set_row_height`].
    SetRowHeight {
        /// The row.
        row: usize,
        /// Its share of the height of the table; `None` for rows as high as one another.
        share: Option<f64>,
    },
    /// [`Editor::set_header_rows`]: how many of the first rows are headers.
    SetHeaderRows(usize),
    /// [`Editor::fill_cell`].
    FillCell {
        /// The row.
        row: usize,
        /// The column.
        column: usize,
        /// The color; `None` for none.
        color: Option<Paint>,
    },
    /// [`Editor::crop_picture`].
    CropPicture {
        /// All that is cut off its edges.
        crop: Crop,
        /// The natural size of the picture, in points: a presentation knows the names of its
        /// pictures, not what is in them.
        natural: Size,
    },
    /// [`Editor::draw_path`].
    DrawPath {
        /// Its nodes, in points of the slide.
        nodes: Vec<PathNode>,
        /// Whether the last joins the first.
        closed: bool,
    },
    /// [`Editor::set_path`].
    SetPath {
        /// Its nodes now, in points of the slide.
        nodes: Vec<PathNode>,
        /// Whether the last joins the first.
        closed: bool,
    },
    /// [`Editor::appear_next`].
    AppearNext,
    /// [`Editor::add_step`].
    AddStep(Step),
    /// [`Editor::remove_step`]: by its rank among the element's steps.
    RemoveStep(usize),
    /// [`Editor::move_step`].
    MoveStep {
        /// The rank of the step.
        from: usize,
        /// The rank it takes.
        to: usize,
    },
    /// [`Editor::change_step`].
    ChangeStep {
        /// The rank of the step.
        index: usize,
        /// What takes its place.
        step: Step,
    },
    /// [`Editor::place_at`]: elements dragged or resized while the canvas shows a click.
    PlaceAt {
        /// The click the canvas shows.
        click: u32,
        /// Where each goes at that click.
        rects: Vec<(ElementId, Rect)>,
    },
    /// [`Editor::rotate_at`]: the elements selected rotated while the canvas shows a click.
    RotateAt {
        /// The click the canvas shows.
        click: u32,
        /// The angle, in degrees.
        degrees: f64,
    },
    /// [`Editor::set_reveal`]: the element selected comes part by part, or all at once.
    SetReveal(Option<Reveal>),
    /// [`Editor::set_reveal_clicks`]: the paragraphs of the element selected each come at a click.
    SetRevealClicks(Vec<u32>),
    /// [`Editor::add_slide`].
    AddSlide {
        /// The layout or theme it uses, by name; `None` for none.
        layout: Option<String>,
    },
    /// [`Editor::add_preset_slide`]: an outline, the start of a section, the references.
    AddPresetSlide {
        /// The layout or theme it uses, by name; `None` for none.
        layout: Option<String>,
        /// What it is made for.
        what: NewSlide,
    },
    /// [`Editor::move_slides`].
    MoveSlides {
        /// The rank the first of them takes.
        to: usize,
    },
    /// [`Editor::use_layout`]: a layout, a theme, or none, by name.
    UseLayout(Option<String>),
    /// [`Editor::change_slides`].
    ChangeSlides(SlideChange),
    /// [`Editor::set_notes`].
    SetNotes(Text),
    /// [`Editor::replace_found`]: other words in the place of a find.
    ReplaceFound {
        /// The find.
        span: SlideSpan,
        /// The words that take its place.
        with: String,
    },
    /// [`Editor::replace_all`]: other words in the place of every find.
    ReplaceAll {
        /// What is looked for.
        query: Query,
        /// The words that take its place.
        with: String,
    },
    /// [`Editor::rename_notation`]: another name for a notation or an acronym, wherever it is used.
    RenameNotation {
        /// The name it has.
        from: String,
        /// The name it takes.
        to: String,
    },
    /// [`Editor::add_layout`].
    AddLayout {
        /// Its name.
        name: String,
        /// The placeholders it starts with.
        preset: Preset,
        /// The theme it belongs to; `None` for none.
        theme: Option<String>,
    },
    /// [`Editor::remove_layout`], by name.
    RemoveLayout(String),
    /// [`Editor::rename_layout`].
    RenameLayout {
        /// The name it has.
        old: String,
        /// The name it takes.
        new: String,
    },
    /// [`Editor::change_fields`]: an inspector changed fields of a layout, a theme or the element
    /// selected.
    ChangeFields {
        /// What they are of.
        of: Fielded,
        /// The fields that differ.
        changes: Vec<FieldChange>,
    },
    /// [`Editor::add_theme`], by name.
    AddTheme(String),
    /// [`Editor::remove_theme`], by name.
    RemoveTheme(String),
    /// [`Editor::rename_theme`].
    RenameTheme {
        /// The name it has.
        old: String,
        /// The name it takes.
        new: String,
    },
    /// [`Editor::set_settings`].
    SetSettings(Settings),
    /// [`Editor::resize_slides`]: another size for the slides, with everything on them.
    ResizeSlides(Size),
    /// [`Editor::set_metadata`].
    SetMetadata(Box<Metadata>),
    /// [`Editor::rename_tag`]: another name for a tag, on every slide and in the editions.
    RenameTag {
        /// The tag.
        from: String,
        /// Its new name.
        to: String,
    },
    /// [`Editor::set_picture_info`]: the caption and the credit of a picture, wherever it is used.
    SetPictureInfo(Box<PictureChange>),
    /// [`Editor::show_picture_caption`]: whether the pictures selected have their caption under them.
    ShowPictureCaption(bool),
    /// [`Editor::run_review`]: a comment, or a decision on what was proposed.
    Review(ReviewCommand),
}

impl Command {
    /// Whether the command is typing or deleting inside a text: commands a person makes
    /// many of in a row, which a session undoes together.
    pub fn is_typing(&self, selection: &Selection) -> bool {
        let in_text = matches!(selection, Selection::Text { .. });
        in_text && matches!(self, Command::Insert(_) | Command::Delete)
    }
}

impl Editor<'_> {
    /// Runs a command given as data on a selection: calls the method it names.
    ///
    /// ```
    /// use decker_slides::edit::{Alignment, Command, Editor, Selection, Stamp};
    /// use decker_slides::{Container, ElementAttrs, ElementKind, Formula, Presentation, Rect, SlideAttrs};
    ///
    /// let mut presentation = Presentation::new();
    /// let slide = presentation.push_slide(SlideAttrs::default());
    /// let attrs = ElementAttrs { rect: Rect::new(100.0, 100.0, 60.0, 20.0), ..ElementAttrs::default() };
    /// let kind = ElementKind::Formula(Formula::default());
    /// let formula = presentation.push_element(&Container::Slide(slide), attrs, kind).unwrap();
    ///
    /// let selection = Selection::elements(Container::Slide(slide), vec![formula]);
    /// let change = Editor::new(&mut presentation, Stamp::default()).run(Command::Align(Alignment::Left), &selection)?;
    /// assert_eq!(presentation.element(formula).unwrap().attrs.rect.x, 0.0);
    /// assert_eq!(change.selection, selection);
    /// # Ok::<(), decker_slides::edit::EditError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// The error of the method: see each. Nothing is changed then.
    pub fn run(&mut self, command: Command, selection: &Selection) -> Result<Change, EditError> {
        match command {
            Command::Place(rects) => self.place(selection, &rects),
            Command::Rotate(degrees) => self.rotate(selection, degrees),
            Command::Nudge(by) => self.nudge(selection, by),
            Command::Align(alignment) => self.align(selection, alignment),
            Command::Distribute(axis) => self.distribute(selection, axis),
            Command::Flip(axis) => self.flip(selection, axis),
            Command::AlignToSlide(alignment) => self.align_to_slide(selection, alignment),
            Command::DistributeOnSlide(axis) => self.distribute_on_slide(selection, axis),
            Command::PasteStyle(from) => self.paste_style(selection, from),
            Command::SetLocked(locked) => self.set_locked(selection, locked),
            Command::SetHidden(hidden) => self.set_hidden(selection, hidden),
            Command::Reorder(order) => self.reorder(selection, order),
            Command::Group => self.group(selection),
            Command::Ungroup => self.ungroup(selection),
            Command::InsertElement { what, rect } => self.insert_element(selection, what, rect),
            Command::AddField(field) => self.add_field(selection, &field),
            Command::ShareRepeated => self.share_repeated(selection),
            // `*kind` takes the content out of its box.
            Command::ChangeElement(kind) => self.change_element(selection, *kind),
            Command::ChangeAttrs(attrs) => self.change_attrs(selection, attrs),
            Command::Delete => self.remove(selection, "Delete"),
            Command::Cut => self.remove(selection, "Cut"),
            Command::Duplicate => match selection {
                Selection::Slides(_) => self.duplicate_slides(selection),
                _ => self.duplicate_elements(selection),
            },
            Command::Paste(clipboard) => self.paste(selection, clipboard),
            Command::PastePlain(plain) => self.paste_plain(selection, &plain),
            Command::PasteBlocks(blocks) => self.paste_blocks(selection, blocks),
            other => self.run_text(other, selection),
        }
    }

    /// The commands on text and tables, the second part of [`Editor::run`]. (Split in
    /// parts so that no function is long.)
    fn run_text(&mut self, command: Command, selection: &Selection) -> Result<Change, EditError> {
        match command {
            Command::Insert(text) => self.insert(selection, text),
            Command::Split => self.split(selection),
            Command::JoinBackward => self.join_backward(selection),
            Command::JoinForward => self.join_forward(selection),
            Command::Restyle(change) => self.restyle(selection, &change),
            Command::ReplaceFound { span, with } => self.replace_found(&span, &with),
            Command::RenameNotation { from, to } => self.rename_notation(selection, &from, &to),
            Command::ReplaceAll { query, with } => self.replace_all(selection, &query, &with),
            Command::FormatParagraphs(change) => self.format_paragraphs(selection, &change),
            Command::Indent { deeper } => self.indent(selection, deeper),
            Command::InsertRow { at } => self.insert_row(selection, at),
            Command::InsertColumn { at } => self.insert_column(selection, at),
            Command::RemoveRow { row } => self.remove_row(selection, row),
            Command::RemoveColumn { column } => self.remove_column(selection, column),
            Command::MergeCells(merge) => self.merge_cells(selection, merge),
            Command::UnmergeCells { row, column } => self.unmerge_cells(selection, row, column),
            Command::SetColumn { column, to } => self.set_column(selection, column, to),
            Command::SetRowHeight { row, share } => self.set_row_height(selection, row, share),
            Command::SetHeaderRows(rows) => self.set_header_rows(selection, rows),
            Command::FillCell { row, column, color } => self.fill_cell(selection, row, column, color),
            Command::CropPicture { crop, natural } => self.crop_picture(selection, crop, natural),
            Command::DrawPath { nodes, closed } => self.draw_path(selection, &nodes, closed),
            Command::SetPath { nodes, closed } => self.set_path(selection, &nodes, closed),
            other => self.run_builds(other, selection),
        }
    }

    /// The commands on builds, the third part of [`Editor::run`].
    fn run_builds(&mut self, command: Command, selection: &Selection) -> Result<Change, EditError> {
        match command {
            Command::AppearNext => self.appear_next(selection),
            Command::AddStep(step) => self.add_step(selection, &step),
            Command::RemoveStep(index) => self.remove_step(selection, index),
            Command::MoveStep { from, to } => self.move_step(selection, from, to),
            Command::ChangeStep { index, step } => self.change_step(selection, index, step),
            Command::PlaceAt { click, rects } => self.place_at(selection, click, &rects),
            Command::RotateAt { click, degrees } => self.rotate_at(selection, click, degrees),
            Command::SetReveal(reveal) => self.set_reveal(selection, reveal),
            Command::SetRevealClicks(clicks) => self.set_reveal_clicks(selection, &clicks),
            other => self.run_slides(other, selection),
        }
    }

    /// The commands on slides and the design, the last part of [`Editor::run`].
    fn run_slides(&mut self, command: Command, selection: &Selection) -> Result<Change, EditError> {
        match command {
            Command::AddSlide { layout } => self.add_slide(selection, layout.as_deref()),
            Command::AddPresetSlide { layout, what } => self.add_preset_slide(selection, layout.as_deref(), &what),
            Command::MoveSlides { to } => self.move_slides(selection, to),
            Command::UseLayout(name) => self.use_layout(selection, name.as_deref()),
            Command::ChangeSlides(change) => self.change_slides(selection, &change),
            Command::SetNotes(notes) => self.set_notes(selection, notes),
            Command::AddLayout { name, preset, theme } => self.add_layout(selection, &name, preset, theme.as_deref()),
            Command::RemoveLayout(name) => self.remove_layout(selection, &name),
            Command::RenameLayout { old, new } => self.rename_layout(selection, &old, &new),
            Command::ChangeFields { of, changes } => self.change_fields(selection, &of, &changes),
            Command::AddTheme(name) => self.add_theme(selection, &name),
            Command::RemoveTheme(name) => self.remove_theme(selection, &name),
            Command::RenameTheme { old, new } => self.rename_theme(selection, &old, &new),
            Command::SetSettings(settings) => self.set_settings(selection, settings),
            Command::ResizeSlides(size) => self.resize_slides(selection, size),
            Command::RenameTag { from, to } => self.rename_tag(selection, &from, &to),
            Command::SetMetadata(meta) => self.set_metadata(selection, *meta),
            Command::SetPictureInfo(info) => self.set_picture_info(selection, *info),
            Command::ShowPictureCaption(shown) => self.show_picture_caption(selection, shown),
            // The commands of the parts before. Each part hands on only what it does not
            // handle, so this arm is never reached; it answers rather than stopping.
            Command::Review(review) => self.run_review(review, selection),
            _ => Err(EditError::Unfit("The editor does not know this command.")),
        }
    }
}

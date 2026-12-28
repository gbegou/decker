//! The file as written: one structure per table of the TOML.
//!
//! These mirror the model with what the file wants different: texts as Markdown, colors
//! as `#rrggbb`, rectangles as `[x, y, width, height]`, nothing written for what is empty,
//! no ids. `serde` turns them into TOML and back; the `#[serde(...)]` lines say how:
//! `default` lets a field be absent from the file, and `skip_serializing_if` leaves out what
//! is empty. A name no record has is kept and written again: each record has a place for those, `unread`
//! (see `unread.rs`).
//!
//! A field that is absent means what the field of the model means when it is empty: for a slide or a
//! layout, often "as the layout" or "as the theme"; for a theme, decker's own. Lengths and places are
//! in points, those of an element in a group in fractions of the group; rotations in degrees,
//! clockwise; times in seconds.
//!
//! To add a field: here, with its `#[serde(...)]` line; in `write.rs` and in `read.rs`, with a test that
//! writes it and reads it back, since the compiler does not always notice a field nobody fills.
//!
//! An element is one flat structure for every kind ([`ElementRecord`]): its `type` says
//! which fields mean something. It is plainer to read than one structure per kind, and
//! the file stays flat.

use decker_doc::{Align, FileMetadataEntry, PictureEntry};
use serde::{Deserialize, Serialize};

use super::review::{CommentRecord, ProposalRecord};
use crate::animation::{Easing, Trigger};
use crate::kinds::Play;
use crate::reveal::{Reveal, RevealBy};
use crate::shape::{Arrowheads, ShapeKind};
use crate::slide::Effect;
use crate::style::Dash;
use crate::text::VerticalAlign;
use crate::visibility::SlideNumbers;
use crate::visibility::Visibility;

/// Whether a value is the default of its type: what is not written.
///
/// `T: Default + PartialEq` reads "for any type `T` that has a default value and can be
/// compared".
pub(super) fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

/// The whole file.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
#[schemars(deny_unknown_fields)]
pub(super) struct FileRecord {
    /// The number of the format, when the first one does not do. It comes first, and is not for a person
    /// or an assistant to set.
    #[serde(skip_serializing_if = "is_default")]
    #[schemars(skip)]
    pub format: Option<u32>,
    /// The title, as Markdown.
    #[serde(skip_serializing_if = "is_default")]
    pub title: String,
    /// The date, as printed.
    #[serde(skip_serializing_if = "is_default")]
    pub date: String,
    /// The language, as a BCP 47 tag (`en-GB`).
    #[serde(skip_serializing_if = "is_default")]
    pub language: String,
    /// The keywords.
    #[serde(skip_serializing_if = "is_default")]
    pub keywords: Vec<String>,
    /// The institutions of the authors.
    #[serde(skip_serializing_if = "is_default")]
    pub affiliations: Vec<String>,
    /// The abstract, as Markdown.
    #[serde(rename = "abstract", skip_serializing_if = "is_default")]
    pub summary: String,
    /// The files of the bibliography.
    #[serde(skip_serializing_if = "is_default")]
    pub bibliography: Vec<String>,
    /// Whether edits are tracked.
    #[serde(skip_serializing_if = "is_default")]
    pub track_changes: bool,
    /// Whether the pages leave the authors out.
    #[serde(skip_serializing_if = "is_default")]
    pub hide_authors: bool,
    /// The width of the slides, in points; without it, that of 16:9 slides.
    pub width: Option<f64>,
    /// The height of the slides, in points; without it, that of 16:9 slides.
    pub height: Option<f64>,
    /// The Typst put before formulas and Typst elements.
    #[serde(skip_serializing_if = "is_default")]
    pub preamble: String,
    /// The style of citations: a name Typst knows, or a CSL file of the folder.
    #[serde(skip_serializing_if = "is_default")]
    pub citation_style: String,
    /// The standard its PDF meets: `a-2b`, `ua-1`…
    #[serde(skip_serializing_if = "is_default")]
    pub pdf_standard: String,
    /// The slides its PDF is made of: `talk`, `everything`, `notes`, `handout-4` (4 slides on a page of paper, or 2
    /// or 6), `handout-4-lines` (with lines to write on); nothing for the handout, a page for each slide.
    #[serde(skip_serializing_if = "is_default")]
    pub pdf_slides: String,
    /// How the slides are numbered: `each` when the handout counts its own; nothing for the numbers of the talk.
    #[serde(skip_serializing_if = "is_default")]
    pub slide_numbers: SlideNumbers,
    /// The metadata of its PDFs; what is left out is as the title block.
    #[serde(skip_serializing_if = "is_default")]
    pub file: FileMetadataEntry,
    /// What is known of the pictures, by file.
    #[serde(skip_serializing_if = "is_default")]
    pub pictures: Vec<PictureEntry>,
    /// The authors, in the order printed.
    #[serde(skip_serializing_if = "is_default")]
    pub authors: Vec<AuthorRecord>,
    /// The themes.
    #[serde(skip_serializing_if = "is_default")]
    pub themes: Vec<ThemeRecord>,
    /// The layouts.
    #[serde(skip_serializing_if = "is_default")]
    pub layouts: Vec<LayoutRecord>,
    /// The slides, in order.
    #[serde(skip_serializing_if = "is_default")]
    pub slides: Vec<SlideRecord>,
    /// The comments.
    #[serde(skip_serializing_if = "is_default")]
    pub comments: Vec<CommentRecord>,
    /// The changes that wait for a decision.
    #[serde(skip_serializing_if = "is_default")]
    pub proposals: Vec<ProposalRecord>,
    /// What it says that decker does not know, by name; [`super::unread`] fills it.
    #[serde(flatten, skip_deserializing)]
    #[schemars(skip)]
    pub unread: toml::Table,
}

/// An author as written.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
#[schemars(deny_unknown_fields)]
pub(super) struct AuthorRecord {
    /// The name.
    pub name: String,
    /// The author's institutions, counted from 1.
    #[serde(skip_serializing_if = "is_default")]
    pub affiliations: Vec<usize>,
    /// The e-mail address.
    #[serde(skip_serializing_if = "is_default")]
    pub email: String,
    /// The ORCID identifier.
    #[serde(skip_serializing_if = "is_default")]
    pub orcid: String,
    /// Whether this is the author to write to.
    #[serde(skip_serializing_if = "is_default")]
    pub corresponding: bool,
    /// What it says that decker does not know, by name; [`super::unread`] fills it.
    #[serde(flatten, skip_deserializing)]
    #[schemars(skip)]
    pub unread: toml::Table,
}

/// The fonts and colors of a theme or a layout, as written.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
#[schemars(deny_unknown_fields)]
pub(super) struct StyleRecord {
    /// The font of the text.
    #[serde(skip_serializing_if = "is_default")]
    pub font: Option<String>,
    /// The size, in points.
    #[serde(skip_serializing_if = "is_default")]
    pub size: Option<f64>,
    /// The color of text.
    #[serde(skip_serializing_if = "is_default")]
    pub color: Option<String>,
    /// The color of what stands out: the current section of an outline, the header of a table.
    #[serde(skip_serializing_if = "is_default")]
    pub accent: Option<String>,
    /// The color of what is said quietly: the foot, a subtitle.
    #[serde(skip_serializing_if = "is_default")]
    pub quiet: Option<String>,
    /// Other colors of the theme, `color1` to `color5` for what is painted with them.
    #[serde(skip_serializing_if = "is_default")]
    pub palette: Vec<String>,
    /// What it says that decker does not know, by name; [`super::unread`] fills it.
    #[serde(flatten, skip_deserializing)]
    #[schemars(skip)]
    pub unread: toml::Table,
}

/// A placeholder as written.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
#[schemars(deny_unknown_fields)]
pub(super) struct PlaceholderRecord {
    /// Its name.
    pub name: String,
    /// Its rectangle, `[x, y, width, height]`.
    #[serde(skip_serializing_if = "is_default")]
    pub rect: Option<[f64; 4]>,
    /// The size of its text.
    #[serde(skip_serializing_if = "is_default")]
    pub size: Option<f64>,
    /// Whether its text is bold.
    #[serde(skip_serializing_if = "is_default")]
    pub bold: Option<bool>,
    /// The color of its text.
    #[serde(skip_serializing_if = "is_default")]
    pub color: Option<String>,
    /// The font of its text.
    #[serde(skip_serializing_if = "is_default")]
    pub font: Option<String>,
    /// How its lines are aligned.
    #[serde(skip_serializing_if = "is_default")]
    pub align: Option<Align>,
    /// Whether its paragraphs have bullets.
    #[serde(skip_serializing_if = "is_default")]
    pub bullets: Option<bool>,
    /// Where its text sits.
    #[serde(skip_serializing_if = "is_default")]
    pub vertical: Option<VerticalAlign>,
    /// The space above each paragraph, in points.
    #[serde(skip_serializing_if = "is_default")]
    pub space_before: Option<f64>,
    /// The space under each paragraph, in points.
    #[serde(skip_serializing_if = "is_default")]
    pub space_after: Option<f64>,
    /// How far its lines are from one another, 1 for the usual distance.
    #[serde(skip_serializing_if = "is_default")]
    pub line_spacing: Option<f64>,
    /// The sign before a point of the first level.
    #[serde(skip_serializing_if = "is_default")]
    pub mark: Option<String>,
    /// The looks of the levels of a list, from the second.
    #[serde(skip_serializing_if = "is_default")]
    pub levels: Vec<LevelRecord>,
    /// The text shown before the slide's own.
    #[serde(skip_serializing_if = "is_default")]
    pub prefix: String,
    /// What it says that decker does not know, by name; [`super::unread`] fills it.
    #[serde(flatten, skip_deserializing)]
    #[schemars(skip)]
    pub unread: toml::Table,
}

/// The look of a level of a list as written.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
#[schemars(deny_unknown_fields)]
pub(super) struct LevelRecord {
    /// The size of its text.
    #[serde(skip_serializing_if = "is_default")]
    pub size: Option<f64>,
    /// The color of its text.
    #[serde(skip_serializing_if = "is_default")]
    pub color: Option<String>,
    /// The sign before each point.
    #[serde(skip_serializing_if = "is_default")]
    pub mark: Option<String>,
    /// What it says that decker does not know, by name; [`super::unread`] fills it.
    #[serde(flatten, skip_deserializing)]
    #[schemars(skip)]
    pub unread: toml::Table,
}

/// A theme as written.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
#[schemars(deny_unknown_fields)]
pub(super) struct ThemeRecord {
    /// Its name.
    pub name: String,
    /// Its background.
    #[serde(skip_serializing_if = "is_default")]
    pub background: Option<String>,
    /// Its fonts and colors.
    #[serde(skip_serializing_if = "is_default")]
    pub style: StyleRecord,
    /// Its placeholders.
    #[serde(skip_serializing_if = "is_default")]
    pub placeholders: Vec<PlaceholderRecord>,
    /// Its elements.
    #[serde(skip_serializing_if = "is_default")]
    pub elements: Vec<ElementRecord>,
    /// What it says that decker does not know, by name; [`super::unread`] fills it.
    #[serde(flatten, skip_deserializing)]
    #[schemars(skip)]
    pub unread: toml::Table,
}

/// A layout as written.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
#[schemars(deny_unknown_fields)]
pub(super) struct LayoutRecord {
    /// Its name.
    pub name: String,
    /// The name of its theme; absent for a layout of its own.
    #[serde(skip_serializing_if = "is_default")]
    pub theme: Option<String>,
    /// Its background.
    #[serde(skip_serializing_if = "is_default")]
    pub background: Option<String>,
    /// Whether the theme's elements are hidden.
    #[serde(skip_serializing_if = "is_default")]
    pub hide_theme_elements: bool,
    /// What it changes of the theme's fonts and colors.
    #[serde(skip_serializing_if = "is_default")]
    pub style: StyleRecord,
    /// Its placeholders.
    #[serde(skip_serializing_if = "is_default")]
    pub placeholders: Vec<PlaceholderRecord>,
    /// Its elements.
    #[serde(skip_serializing_if = "is_default")]
    pub elements: Vec<ElementRecord>,
    /// What it says that decker does not know, by name; [`super::unread`] fills it.
    #[serde(flatten, skip_deserializing)]
    #[schemars(skip)]
    pub unread: toml::Table,
}

/// A slide as written.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
#[schemars(deny_unknown_fields)]
pub(super) struct SlideRecord {
    /// Its name.
    #[serde(skip_serializing_if = "is_default")]
    pub name: String,
    /// The name of its layout, or of a theme used as one.
    #[serde(skip_serializing_if = "is_default")]
    pub layout: Option<String>,
    /// The section it starts.
    #[serde(skip_serializing_if = "is_default")]
    pub section: Option<String>,
    /// The subsection it starts.
    #[serde(skip_serializing_if = "is_default")]
    pub subsection: Option<String>,
    /// Its background.
    #[serde(skip_serializing_if = "is_default")]
    pub background: Option<String>,
    /// How it comes in.
    #[serde(skip_serializing_if = "is_default")]
    pub transition: Effect,
    /// How long that takes, in seconds.
    #[serde(skip_serializing_if = "is_default")]
    pub transition_duration: f64,
    /// Where it is shown.
    #[serde(skip_serializing_if = "is_default")]
    pub visibility: VisibilityRecord,
    /// The key of older files: `hidden = true` is read as a draft, never written.
    #[serde(skip_serializing)]
    pub hidden: bool,
    /// The speaker notes, as Markdown, one sentence per line.
    #[serde(skip_serializing_if = "is_default")]
    pub notes: String,
    /// Its elements.
    #[serde(skip_serializing_if = "is_default")]
    pub elements: Vec<ElementRecord>,
    /// What it says that decker does not know, by name; [`super::unread`] fills it.
    #[serde(flatten, skip_deserializing)]
    #[schemars(skip)]
    pub unread: toml::Table,
}

/// A slide's visibility as written: `visibility = "talk"`, `"handout"` or `"draft"`.
// `rename_all` writes the names of the variants in small letters.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(super) enum VisibilityRecord {
    /// In the talk and the handout: not written.
    #[default]
    Everywhere,
    /// In the talk only.
    Talk,
    /// In the handout only.
    Handout,
    /// In neither.
    Draft,
}

impl VisibilityRecord {
    /// The visibility of a slide, as written.
    pub(super) fn of(visibility: Visibility) -> VisibilityRecord {
        match visibility {
            Visibility::Everywhere => VisibilityRecord::Everywhere,
            Visibility::TalkOnly => VisibilityRecord::Talk,
            Visibility::HandoutOnly => VisibilityRecord::Handout,
            Visibility::Draft => VisibilityRecord::Draft,
        }
    }

    /// The visibility read, with the `hidden` key of older files: a hidden slide was in
    /// neither output, so it is a draft.
    pub(super) fn read(self, hidden: bool) -> Visibility {
        match self {
            VisibilityRecord::Everywhere if hidden => Visibility::Draft,
            VisibilityRecord::Everywhere => Visibility::Everywhere,
            VisibilityRecord::Talk => Visibility::TalkOnly,
            VisibilityRecord::Handout => Visibility::HandoutOnly,
            VisibilityRecord::Draft => Visibility::Draft,
        }
    }
}

/// A paragraph of a text box or a shape, as written.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
#[schemars(deny_unknown_fields)]
pub(super) struct ParagraphRecord {
    /// Its text, as Markdown on one line.
    pub text: String,
    /// How its lines are aligned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align: Option<Align>,
    /// Its bullet level.
    #[serde(skip_serializing_if = "is_default")]
    pub bullet: Option<u8>,
    /// Its number instead of a bullet: `1.`, `a)`, `(i)`.
    #[serde(skip_serializing_if = "is_default")]
    pub numbers: Option<String>,
    /// The number it starts at.
    #[serde(skip_serializing_if = "is_default")]
    pub start: Option<u32>,
    /// Its sign.
    #[serde(skip_serializing_if = "is_default")]
    pub mark: Option<String>,
    /// Whether it is written from right to left.
    #[serde(skip_serializing_if = "is_default")]
    pub rtl: Option<bool>,
    /// The space above it, in points.
    #[serde(skip_serializing_if = "is_default")]
    pub space_before: Option<f64>,
    /// The space under it, in points.
    #[serde(skip_serializing_if = "is_default")]
    pub space_after: Option<f64>,
    /// How far its lines are from one another, 1 for the usual distance.
    #[serde(skip_serializing_if = "is_default")]
    pub line_spacing: Option<f64>,
    /// Its size.
    #[serde(skip_serializing_if = "is_default")]
    pub size: Option<f64>,
    /// Its font.
    #[serde(skip_serializing_if = "is_default")]
    pub font: Option<String>,
    /// The click it comes at.
    #[serde(skip_serializing_if = "is_default")]
    pub click: Option<u32>,
    /// What it says that decker does not know, by name; [`super::unread`] fills it.
    #[serde(flatten, skip_deserializing)]
    #[schemars(skip)]
    pub unread: toml::Table,
}

/// A line around something, as written.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
#[schemars(deny_unknown_fields)]
pub(super) struct StrokeRecord {
    /// Its color.
    pub color: String,
    /// Its width.
    pub width: f64,
    /// Whether it is dashed or dotted; nothing for a line in one piece.
    #[serde(skip_serializing_if = "is_default")]
    pub dash: Dash,
    /// What it says that decker does not know, by name; [`super::unread`] fills it.
    #[serde(flatten, skip_deserializing)]
    #[schemars(skip)]
    pub unread: toml::Table,
}

/// A build step, as written.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
#[schemars(deny_unknown_fields)]
pub(super) struct StepRecord {
    /// The click.
    pub at: u32,
    /// The rectangle the element moves to; absent when it stays. The fields below are alike.
    #[serde(skip_serializing_if = "is_default")]
    pub rect: Option<[f64; 4]>,
    /// The rotation it rotates to.
    #[serde(skip_serializing_if = "is_default")]
    pub rotation: Option<f64>,
    /// The opacity it goes to.
    #[serde(skip_serializing_if = "is_default")]
    pub opacity: Option<f64>,
    /// The fill it takes.
    #[serde(skip_serializing_if = "is_default")]
    pub fill: Option<String>,
    /// The color of text it takes.
    #[serde(skip_serializing_if = "is_default")]
    pub color: Option<String>,
    /// How long it takes, in seconds.
    #[serde(skip_serializing_if = "is_default")]
    pub duration: f64,
    /// How long it waits before it starts, in seconds.
    #[serde(skip_serializing_if = "is_default")]
    pub delay: f64,
    /// How it goes.
    #[serde(skip_serializing_if = "is_default")]
    pub easing: Easing,
    /// When it starts in its click.
    #[serde(skip_serializing_if = "is_default")]
    pub trigger: Trigger,
    /// Its rank among the steps of its click.
    #[serde(skip_serializing_if = "is_default")]
    pub order: u32,
    /// What it says that decker does not know, by name; [`super::unread`] fills it.
    #[serde(flatten, skip_deserializing)]
    #[schemars(skip)]
    pub unread: toml::Table,
}

/// What the parts of an element revealed one by one are, as written.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(super) enum RevealByRecord {
    /// Its paragraphs.
    #[default]
    Paragraphs,
    /// The rows of a table.
    Rows,
    /// The columns of a table.
    Columns,
    /// The steps of a Typst element, counted by `steps`.
    Steps,
}

/// That an element comes part by part, as written: `reveal = { by = "rows", from = 1 }`.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
#[schemars(deny_unknown_fields)]
pub(super) struct RevealRecord {
    /// What its parts are.
    pub by: RevealByRecord,
    /// How many steps a Typst element has.
    #[serde(skip_serializing_if = "is_default")]
    pub steps: u32,
    /// The click the first part comes at.
    pub from: u32,
    /// What it says that decker does not know, by name; [`super::unread`] fills it.
    #[serde(flatten, skip_deserializing)]
    #[schemars(skip)]
    pub unread: toml::Table,
}

impl RevealRecord {
    /// A reveal, as written.
    pub(super) fn of(reveal: Reveal, unread: toml::Table) -> RevealRecord {
        let (by, steps) = match reveal.by {
            RevealBy::Paragraphs => (RevealByRecord::Paragraphs, 0),
            RevealBy::Rows => (RevealByRecord::Rows, 0),
            RevealBy::Columns => (RevealByRecord::Columns, 0),
            RevealBy::Steps(steps) => (RevealByRecord::Steps, steps),
        };
        RevealRecord { by, steps, from: reveal.from, unread }
    }

    /// The reveal read.
    pub(super) fn read(&self) -> Reveal {
        let by = match self.by {
            RevealByRecord::Paragraphs => RevealBy::Paragraphs,
            RevealByRecord::Rows => RevealBy::Rows,
            RevealByRecord::Columns => RevealBy::Columns,
            RevealByRecord::Steps => RevealBy::Steps(self.steps),
        };
        Reveal { by, from: self.from }
    }
}

/// A node of a path, as written: the point and its handles, `[x, y]`.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
#[schemars(deny_unknown_fields)]
pub(super) struct NodeRecord {
    /// The point.
    pub point: [f64; 2],
    /// The handle before it.
    #[serde(skip_serializing_if = "is_default")]
    pub before: Option<[f64; 2]>,
    /// The handle after it.
    #[serde(skip_serializing_if = "is_default")]
    pub after: Option<[f64; 2]>,
    /// What it says that decker does not know, by name; [`super::unread`] fills it.
    #[serde(flatten, skip_deserializing)]
    #[schemars(skip)]
    pub unread: toml::Table,
}

/// A column of a table, as written.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
#[schemars(deny_unknown_fields)]
pub(super) struct ColumnRecord {
    /// How its cells are aligned.
    #[serde(skip_serializing_if = "is_default")]
    pub align: Align,
    /// Its width, as a fraction of the table's.
    #[serde(skip_serializing_if = "is_default")]
    pub width: Option<f64>,
    /// What it says that decker does not know, by name; [`super::unread`] fills it.
    #[serde(flatten, skip_deserializing)]
    #[schemars(skip)]
    pub unread: toml::Table,
}

/// The color of a cell, as written.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
#[schemars(deny_unknown_fields)]
pub(super) struct FillRecord {
    /// The row, from 0.
    pub row: usize,
    /// The column, from 0.
    pub column: usize,
    /// The color.
    pub color: String,
    /// What it says that decker does not know, by name; [`super::unread`] fills it.
    #[serde(flatten, skip_deserializing)]
    #[schemars(skip)]
    pub unread: toml::Table,
}

/// An element as written: its `type` says which of the other fields mean something.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
#[schemars(deny_unknown_fields)]
pub(super) struct ElementRecord {
    /// The kind: `text`, `picture`, `video`, `shape`, `table`, `formula`, `typst`,
    /// `outline`, `references`, `credits`, `group`.
    #[serde(rename = "type")]
    pub kind: String,
    /// Its name.
    #[serde(skip_serializing_if = "is_default")]
    pub name: String,
    /// Its rectangle, `[x, y, width, height]`. Without it, the place of its placeholder, else where a new one
    /// is put.
    pub rect: Option<[f64; 4]>,
    /// Its rotation, in degrees, clockwise.
    #[serde(skip_serializing_if = "is_default")]
    pub rotation: f64,
    /// The language of the texts of the element, as a BCP 47 tag; none for the
    /// presentation's.
    #[serde(skip_serializing_if = "is_default")]
    pub language: Option<String>,
    /// Whether the canvas keeps it where it is.
    #[serde(skip_serializing_if = "is_default")]
    pub locked: bool,
    /// Whether it is left out of the pages.
    #[serde(skip_serializing_if = "is_default")]
    pub hidden: bool,
    /// Text box: the placeholder it fills.
    #[serde(skip_serializing_if = "is_default")]
    pub placeholder: Option<String>,
    /// Shape: what it is.
    #[serde(skip_serializing_if = "is_default")]
    pub shape: ShapeKind,
    /// Text box, shape: where the text sits.
    #[serde(skip_serializing_if = "is_default")]
    pub vertical: Option<VerticalAlign>,
    /// Text box, shape: whether the text shrinks to fit.
    #[serde(skip_serializing_if = "is_default")]
    pub shrink: bool,
    /// Text box, shape: whether a long line goes past the sides of the box instead of going on under itself.
    #[serde(skip_serializing_if = "is_default")]
    pub no_wrap: bool,
    /// Text box: whether its words are bold only where they say so, when its placeholder makes them all bold.
    #[serde(skip_serializing_if = "is_default")]
    pub not_bold: bool,
    /// Text box, shape: the color inside.
    #[serde(skip_serializing_if = "is_default")]
    pub fill: Option<String>,
    /// Text box, shape, table: the line around, or between the cells.
    #[serde(skip_serializing_if = "is_default")]
    pub stroke: Option<StrokeRecord>,
    /// Shape: a line from the bottom-left corner.
    #[serde(skip_serializing_if = "is_default")]
    pub flip: bool,
    /// Shape: the arrowhead at the start.
    #[serde(skip_serializing_if = "is_default")]
    pub reverse: bool,
    /// Shape: the path is closed.
    #[serde(skip_serializing_if = "is_default")]
    pub closed: bool,
    /// Shape: where an open path has arrowheads, `end`, `start` or `both`; `both` for an arrow with two.
    #[serde(skip_serializing_if = "is_default")]
    pub heads: Arrowheads,
    /// Shape: the part of its rectangle its text is in, `[x, y, width, height]` in fractions; nothing for all of it.
    #[serde(skip_serializing_if = "is_default")]
    pub area: Option<[f64; 4]>,
    /// Picture, video, formula, Typst: the file, or the formula, or the markup.
    #[serde(skip_serializing_if = "is_default")]
    pub source: String,
    /// Picture, table: the caption, as Markdown.
    #[serde(skip_serializing_if = "is_default")]
    pub caption: String,
    /// Picture: what it shows. Formula: what it says in words, when decker's do not do.
    #[serde(skip_serializing_if = "is_default")]
    pub alt: String,
    /// Picture: what is cut off each side, `[left, bottom, right, top]` in points.
    #[serde(skip_serializing_if = "is_default")]
    pub crop: Option<[f64; 4]>,
    /// Picture: where its credit is printed, `under`, `corner` or `footer`; nothing for nowhere.
    #[serde(skip_serializing_if = "is_default")]
    pub credit: String,
    /// Picture: `ellipse`, `rounded` with `radius`, or `path` with `path`; nothing for a rectangle.
    #[serde(skip_serializing_if = "is_default")]
    pub mask: String,
    /// Picture: the radius of rounded corners.
    #[serde(skip_serializing_if = "is_default")]
    pub radius: f64,
    /// Picture: flipped left to right.
    #[serde(skip_serializing_if = "is_default")]
    pub flip_horizontal: bool,
    /// Picture: flipped top to bottom.
    #[serde(skip_serializing_if = "is_default")]
    pub flip_vertical: bool,
    /// Picture: whether it is on a white plate; nothing for "on a dark slide".
    #[serde(skip_serializing_if = "is_default")]
    pub plate: Option<bool>,
    /// Picture: how much of it is seen, from 0 to 1.
    #[serde(skip_serializing_if = "is_default")]
    pub opacity: Option<f64>,
    /// Video: the still shown before it plays.
    #[serde(skip_serializing_if = "is_default")]
    pub poster: Option<String>,
    /// Video: when it plays.
    #[serde(skip_serializing_if = "is_default")]
    pub play: Play,
    /// Video: whether it starts again.
    #[serde(skip_serializing_if = "is_default")]
    pub looping: bool,
    /// Video: its length.
    #[serde(skip_serializing_if = "is_default")]
    pub duration: Option<f64>,
    /// Video: whether its sound is heard.
    #[serde(skip_serializing_if = "is_default")]
    pub sound: bool,
    /// Table, formula, outline: the size of the text.
    #[serde(skip_serializing_if = "is_default")]
    pub size: Option<f64>,
    /// Formula, outline: the color of the text.
    #[serde(skip_serializing_if = "is_default")]
    pub color: Option<String>,
    /// Outline: the color of the current section.
    #[serde(skip_serializing_if = "is_default")]
    pub highlight: Option<String>,
    /// Outline: `false` when the subsections are not listed.
    #[serde(skip_serializing_if = "is_default")]
    pub subsections: Option<bool>,
    /// Table: the number of header rows.
    #[serde(skip_serializing_if = "is_default")]
    pub header_rows: usize,
    /// Table: the merged cells, `[row, column, rows, columns]`.
    #[serde(skip_serializing_if = "is_default")]
    pub merges: Vec<[usize; 4]>,
    /// Table: the rows, each a list of cells as Markdown. A line of a cell starting `• ` or `1. ` is a point.
    #[serde(skip_serializing_if = "is_default")]
    pub rows: Vec<Vec<String>>,
    /// Table: the columns.
    #[serde(skip_serializing_if = "is_default")]
    pub columns: Vec<ColumnRecord>,
    /// Table: the share of its height of each row.
    #[serde(skip_serializing_if = "is_default")]
    pub heights: Vec<f64>,
    /// Table: whether its first column is at the right.
    #[serde(skip_serializing_if = "is_default")]
    pub rtl: bool,
    /// Table: the cells with a color.
    #[serde(skip_serializing_if = "is_default")]
    pub fills: Vec<FillRecord>,
    /// Text box, shape: the paragraphs.
    #[serde(skip_serializing_if = "is_default")]
    pub paragraphs: Vec<ParagraphRecord>,
    /// Shape, picture with a mask: the nodes of the path.
    #[serde(skip_serializing_if = "is_default")]
    pub path: Vec<NodeRecord>,
    /// The build steps.
    #[serde(skip_serializing_if = "is_default")]
    pub steps: Vec<StepRecord>,
    /// That it comes part by part.
    #[serde(skip_serializing_if = "is_default")]
    pub reveal: Option<RevealRecord>,
    /// Group: its elements.
    #[serde(skip_serializing_if = "is_default")]
    pub elements: Vec<ElementRecord>,
    /// What it says that decker does not know, by name; [`super::unread`] fills it.
    #[serde(flatten, skip_deserializing)]
    #[schemars(skip)]
    pub unread: toml::Table,
}

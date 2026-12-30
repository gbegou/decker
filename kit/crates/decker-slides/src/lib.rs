//! The presentation: the model decker Stage edits and decker Talk shows.
//!
//! A [`Presentation`] is a list of [`Slide`]s, its [`Layout`]s and [`Theme`]s, its title
//! block (a [`decker_doc::Metadata`], as a document's) and its [`Settings`] (the size of
//! the slides…). A slide holds [`Element`]s: text boxes, pictures, videos, shapes, tables,
//! formulas, Typst drawings, outlines and groups. An element is `Element { id, attrs, kind }`,
//! as a block of a document is: [`ElementAttrs`] holds what any element has (its
//! rectangle, its rotation, its builds), [`ElementKind`] what it is.
//!
//! It shares with documents what they have in common: the text of a text box is a
//! [`decker_text::Text`], a table is a [`decker_doc::Table`], a picture a
//! [`decker_doc::Picture`]. It knows nothing of Typst or of windows.
//!
//! Every change is an [`Operation`], and applying one gives back its inverse
//! ([`Presentation::apply`]). What a person does in one go (type a word, align, group,
//! paste, add a slide from its layout) is a command of [`edit::Editor`], run on what is
//! selected ([`edit::Selection`]): it applies a [`Transaction`] and gives back the one
//! that undoes it. A window sends the commands as data ([`edit::Command`]). This is the
//! editing layer of documents (`decker_doc::edit`) again, with the same names.
//!
//! The model, the operations and the commands turn into JSON and into TypeScript types
//! (with `serde` and `ts-rs`), so that they can travel to a window.
//!
//! A presentation is saved as `presentation.toml` ([`mod@format`]). A drawing inside a
//! document is a presentation of one slide, saved the same way.
//!
//! # Where to start reading
//!
//! | File | What it holds |
//! |---|---|
//! | `presentation.rs` | the presentation, where elements are kept ([`Container`]) and found |
//! | `sample.rs` | a slide for each layout, with sample words: what its picture shows |
//! | `slide.rs` | slides |
//! | `editions.rs` | which slides are in the talk, in the handout, and in the editions of the presentation's own |
//! | `element.rs` | elements, and the texts inside them ([`Part`]) |
//! | `kinds.rs`, `shape.rs`, `text.rs` | the kinds of elements |
//! | `theme.rs` | themes, layouts, placeholders |
//! | `animation.rs` | builds: how elements change at each click |
//! | `reveal.rs` | builds part by part: a paragraph, a row, a column, a step of a plot a click |
//! | `operation.rs`, `apply.rs` | the operations, and how each is applied |
//! | `review.rs` | comments, and changes proposed to the slides |
//! | `edit/` | the editor: the selection, the commands and what they change (see [`edit`]) |
//! | `format/` | the file |
//! | `drawing.rs` | a drawing of a document: a presentation of one slide of its own size |
//!
//! ```
//! use decker_slides::{Container, ElementAttrs, ElementKind, Presentation, Rect, SlideAttrs, TextBody, TextBox};
//!
//! let mut presentation = Presentation::new();
//! let slide = presentation.push_slide(SlideAttrs { section: Some("Tides".into()), ..SlideAttrs::default() });
//! let attrs = ElementAttrs { rect: Rect::new(60.0, 40.0, 840.0, 80.0), ..ElementAttrs::default() };
//! let title = ElementKind::Text(TextBox { body: TextBody::plain(&["Why the sea rises"]), ..TextBox::default() });
//! presentation.push_element(&Container::Slide(slide), attrs, title);
//!
//! assert_eq!(presentation.slides()[0].title(), "Why the sea rises");
//! ```

mod animation;
mod apply;
pub mod cell;
mod colors;
mod compare;
mod credits;
mod design_changes;
mod drawing;
pub mod edit;
mod editions;
mod element;
pub mod format;
mod formula_colors;
mod geometry;
mod kinds;
mod look;
mod notations;
mod operation;
mod presentation;
mod printed;
mod reuse;
mod reveal;
mod review;
mod sample;
mod shape;
mod sheets;
mod site;
mod slide;
mod style;
mod text;
mod theme;
mod tone;
mod values;

pub use animation::{Appearance, Changes, Easing, Step, Trigger};
pub use colors::{contrast, Colors, BLACK, DEFAULT_ACCENT, DEFAULT_QUIET, WHITE};
pub use compare::{compare_slides, without_ids, SlidePair};
pub use credits::picture_credits;
pub use drawing::{new_drawing, DRAWING_MIN_SIDE, DRAWING_SIZE};
pub use editions::{
    is_built_in, slide_count, slide_label, EditionSlides, Output, SlideNumber, SlideNumbers, SlidesShown, DRAFT,
};
pub use element::{Element, ElementAttrs, ElementId, ElementKind, Part};
pub use geometry::{Axis, Point, Rect, Size};
pub use kinds::{
    CellFill, Credits, Formula, Group, Mask, Outline, PictureBox, Play, References, SymbolList, TableBox, TextBox,
    TypstBox, Video,
};
pub use look::Look;
pub use notations::{shown_notations, SlideNotationUse};
pub use operation::{Operation, OperationError, Transaction};
pub use presentation::{Container, Presentation, Section, Settings};
pub use reuse::{Brought, BroughtFormatting, Needs};
pub use reveal::{Reveal, RevealBy, REVEAL_SECONDS};
pub use review::{merged, CommentOn, Proposal, Proposed, Review, SlideComment, Stale};
pub use sample::{sample_slides, SampleWords};
pub use shape::{Arrowheads, PathNode, Polygon, Shape, ShapeKind};
pub use sheets::{Sheets, SlidesPages};
pub use site::{SiteText, SlideSite};
pub use slide::{Effect, Slide, SlideAttrs, SlideId, Transition};
pub use style::{Dash, Stroke, Style};
pub use text::{Paragraph, TextBody, VerticalAlign};
pub use theme::{Layout, LevelStyle, Placeholder, PlaceholderStyle, Preset, Theme, BETWEEN_POINTS};
pub use tone::{from_hsl, to_hsl, toned};

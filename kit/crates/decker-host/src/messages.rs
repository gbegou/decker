//! The messages between a window and the sessions.
//!
//! This file is the contract between Rust and the windows: [`Call`] is everything a window can
//! ask, [`Reply`] every answer, [`Push`] what a session says by itself. The TypeScript types
//! in `kit/apps/ui/src/wire/` and the Python ones are written from it, so a window cannot ask
//! for what does not exist.
//!
//! The two lists are in `messages/call.rs` and `messages/reply.rs`; here is what they and the
//! pushes are made of. To add a call, follow "Add a request to the session" in
//! `docs/dev/recipes.md`.

mod call;
mod reply;

pub use call::Call;
pub use reply::{Bank, Reply, SlidesModel};

use decker_doc::BlockId;
use decker_session::{Event, Shown, SlideShown};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The number a session is known by in the messages. Given by [`Reply::Opened`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct SessionId(pub u32);

/// What kind of file a session holds: what [`Reply::Opened`] says, so that a window
/// knows which calls to make.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum OpenedKind {
    /// A decker document: edited in its pages or as source.
    Document,
    /// A Typst project: edited as source only.
    Project,
    /// A presentation: edited with the calls that start with `Slides`.
    Presentation,
    /// A PDF made elsewhere, opened by decker Talk to present it (the calls that start
    /// with `Pdf`).
    Pdf,
}

/// Whether an export to LaTeX may run the LaTeX of this computer, on the drawings the document has in LaTeX's own
/// words (TikZ). They are programs, and may come from anybody.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Deserialize, ts_rs::TS, schemars::JsonSchema)]
pub enum DrawingsAsked {
    /// No: they are left as they are, and it is said.
    #[default]
    Leave,
    /// If the person agreed for this document before. Otherwise nothing is written, and the answer is
    /// [`Reply::DrawingsNeedConsent`].
    Ask,
    /// Yes: the person has just agreed, for this document and for good.
    Agreed,
}

/// A format a document can be written in, besides PDF.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum ExportFormat {
    /// A Typst project: a folder with the source, decker's template and the files
    /// the document reads, that Typst alone can typeset.
    TypstProject,
    /// LaTeX: a folder with `main.tex`, the notations as commands, the bibliography
    /// and the pictures.
    Latex,
    /// pandoc Markdown: a folder with `main.md`, the bibliography and the pictures,
    /// for pandoc to turn into what it writes (Word, HTML, EPUB…).
    Pandoc,
    /// A Word file (`.docx`), with the tracked changes and the comments as Word's own.
    Word,
    /// A PowerPoint file (`.pptx`), with the builds and the transitions as
    /// PowerPoint's own. For presentations only.
    PowerPoint,
    /// A folder with a drawing of each slide of the handout. For presentations only.
    Svg,
    /// A folder with a picture in pixels of each slide of the handout. For presentations
    /// only.
    Png,
}

/// One heading of an outline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct OutlineEntry {
    /// The block of the heading.
    pub block: BlockId,
    /// Its level: 1 for a section.
    pub level: u8,
    /// Its title, as plain words.
    pub title: String,
    /// Whether it starts a chapter, which can be kept in a file of its own.
    pub chapter: bool,
    /// How many blocks this chapter has, its heading among them; 0 when it starts none.
    pub length: usize,
    /// The file its chapter is kept in, if it has one.
    pub file: Option<String>,
}

/// What a session tells its window without being asked.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct Push {
    /// Which open document, presentation or other session it is about.
    pub session: SessionId,
    /// What it has to say.
    pub event: Event,
}

/// What is selected in an open document or presentation at a moment, and what can be done
/// next: the answer to [`Call::Now`]. The pages may not show it yet.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct Now {
    /// The selection of a document; `None` for a presentation.
    pub shown: Option<Shown>,
    /// The selection of a presentation; `None` for a document.
    pub slides: Option<SlideShown>,
    /// Whether there are changes that are not saved.
    pub modified: bool,
    /// The name of the command that can be undone, if any.
    pub undo: Option<String>,
    /// The name of the command that can be redone, if any.
    pub redo: Option<String>,
}

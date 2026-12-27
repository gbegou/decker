//! Diagnostics: what decker has to say about a document, as data.
//!
//! A check of the document, an import, an export and the typesetter all report the same
//! way: a list of [`Diagnostic`]s. A diagnostic is not a Rust error (nothing failed); it
//! is a problem for the person, with the place it is about, which a window can list and
//! jump to. The libraries never mention menus or windows in them.

use serde::{Deserialize, Serialize};
use std::fmt;
use ts_rs::TS;

use crate::block::{BlockId, Part};

/// How much a diagnostic matters.
// The order of the variants is their order when sorted (`PartialOrd`, `Ord`): errors
// first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum Severity {
    /// Something is not printed as written: a block Typst refuses, a citation of an entry
    /// that is not in the bibliography.
    Error,
    /// Something a reader would call a mistake, though it is printed: a label nothing
    /// refers to twice, a picture without a description.
    Warning,
    /// Something done for the person, that they may want to know: an entry of the
    /// bibliography mended.
    Note,
}

/// What a diagnostic is about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum Place {
    /// The document as a whole.
    Document,
    /// A block.
    Block(BlockId),
    /// A stretch of one text of a block. Offsets are those of [`crate::Position`].
    Text {
        /// The block whose text it is in.
        block: BlockId,
        /// Which of its texts.
        part: Part,
        /// Where the stretch starts.
        start: usize,
        /// Where it ends.
        end: usize,
    },
    /// A file of the document's folder, or of an import.
    File {
        /// Its name, relative to the folder.
        name: String,
        /// The line, counted from 1, when it is known.
        line: Option<usize>,
    },
    /// A slide of a presentation, or an element on it. The ids are those of
    /// `decker_slides` (`SlideId`, `ElementId`) as plain numbers: this crate comes
    /// before the presentation's and cannot name its types.
    Slide {
        /// The id of the slide, which stays the same when the slides are put in another order.
        slide: u64,
        /// The element of the slide, when the problem is about one.
        element: Option<u64>,
    },
    /// Elements of one slide or of several, when one problem is said once for all of them.
    Elements(Vec<ElementsOn>),
}

/// Some elements of a slide, by their ids (see [`Place::Slide`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct ElementsOn {
    /// The id of the slide.
    pub slide: u64,
    /// The ids of the elements.
    pub elements: Vec<u64>,
}

impl Place {
    /// The block the place is in, when it is in one.
    pub fn block(&self) -> Option<BlockId> {
        match self {
            Place::Block(block) | Place::Text { block, .. } => Some(*block),
            Place::Document | Place::File { .. } | Place::Slide { .. } | Place::Elements(_) => None,
        }
    }
}

/// One problem about a document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct Diagnostic {
    /// How much it matters.
    pub severity: Severity,
    /// A short name that does not change, for the kind of problem: `citation.unknown`.
    /// A window can use it to offer a fix or to let the person silence the kind.
    pub code: &'static str,
    /// The problem, as a sentence.
    pub message: String,
    /// What it is about.
    pub place: Place,
    /// What the person can do about it, when there is something to say.
    pub hint: Option<String>,
}

impl Diagnostic {
    /// An error at a place.
    pub fn error(code: &'static str, place: Place, message: impl Into<String>) -> Diagnostic {
        Diagnostic { severity: Severity::Error, code, message: message.into(), place, hint: None }
    }

    /// A warning at a place.
    pub fn warning(code: &'static str, place: Place, message: impl Into<String>) -> Diagnostic {
        Diagnostic { severity: Severity::Warning, code, message: message.into(), place, hint: None }
    }

    /// A note at a place.
    pub fn note(code: &'static str, place: Place, message: impl Into<String>) -> Diagnostic {
        Diagnostic { severity: Severity::Note, code, message: message.into(), place, hint: None }
    }

    /// The same diagnostic with a hint.
    ///
    /// ```
    /// use decker_doc::{Diagnostic, Place};
    ///
    /// let one = Diagnostic::warning("figure.no-alt", Place::Document, "A picture has no description.")
    ///     .with_hint("Describe it in the figure's panel.");
    /// assert_eq!(one.to_string(), "warning: A picture has no description. (Describe it in the figure's panel.)");
    /// ```
    #[must_use]
    pub fn with_hint(mut self, hint: impl Into<String>) -> Diagnostic {
        self.hint = Some(hint.into());
        self
    }
}

// How a diagnostic reads at a terminal. The place is left to the caller, who knows how
// to name a block for the person (its number, its first words).
impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let severity = match self.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Note => "note",
        };
        write!(f, "{severity}: {}", self.message)?;
        match &self.hint {
            Some(hint) => write!(f, " ({hint})"),
            None => Ok(()),
        }
    }
}

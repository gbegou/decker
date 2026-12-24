//! What a document says about itself: its title, its authors, its abstract.

use decker_text::Text;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The title block of a document, and what applies to the whole of it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Metadata {
    /// The title.
    pub title: Text,
    /// The authors, in the order they sign.
    pub authors: Vec<Author>,
    /// The institutions the authors belong to; authors point at them by rank.
    pub affiliations: Vec<String>,
    /// The abstract.
    pub summary: Text,
    /// The keywords.
    pub keywords: Vec<String>,
    /// The date, as it is to be printed; empty for none.
    pub date: String,
    /// The language of the text, as a code (`en`, `fr`): hyphenation, the words decker
    /// prints ("Figure", "Contents"), the language of the notations.
    pub language: String,
    /// The files of the entries that can be cited (`references.bib`), in the document's
    /// folder.
    pub bibliography: Vec<String>,
    /// Whether edits are recorded as tracked changes. Kept in the document, as Word does,
    /// so that whoever opens it next keeps tracking.
    pub track_changes: bool,
}

/// An author.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Author {
    /// The name, as it is to be printed.
    pub name: String,
    /// The author's institutions, as ranks in [`Metadata::affiliations`], from 0.
    pub affiliations: Vec<usize>,
    /// An e-mail address; empty for none.
    pub email: String,
    /// The ORCID identifier (`0000-0002-1825-0097`); empty for none.
    pub orcid: String,
    /// Whether this is the author to write to.
    pub corresponding: bool,
}

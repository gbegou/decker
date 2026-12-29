//! What a document says about itself: its title, its authors, its abstract.
//!
//! [`Metadata`] is what the person wrote. What the pages show of it goes through
//! [`Metadata::printed_authors`] and [`Metadata::printed_affiliations`], and what the exported files
//! say of themselves through [`Metadata::written`]: these leave out what is hidden for a blind
//! review, so whoever prints asks them rather than reading `authors`. (The Word and LaTeX exports
//! read a copy of the document with the authors already taken out: `decker-convert/src/anonymous`.)

use decker_layout::unread::Unread;
use decker_text::Text;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::editions::{Edition, TagSettings};
use crate::picture_info::PictureInfo;
use crate::properties::FileMetadata;

/// The title block of a document, and what applies to the whole of it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Metadata {
    /// The title to print; the files made of the document take it too, unless [`Metadata::file`]
    /// gives another.
    pub title: Text,
    /// The authors, in the order they sign.
    pub authors: Vec<Author>,
    /// The institutions the authors belong to; authors point at them by rank.
    pub affiliations: Vec<String>,
    /// The abstract.
    pub summary: Text,
    /// The keywords, one per entry, as plain text, in the order they are printed.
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
    /// Whether the numbers of sections, formulas, figures and tables, and the references to them,
    /// wait to be updated until somebody asks, rather than following each edit: in a long
    /// document the pages then settle sooner after a change. Exports are always up to date.
    #[serde(default)]
    pub numbers_on_demand: bool,
    /// Whether the authors are left out of the pages, for a blind review: their names, their
    /// institutions and their addresses, in the title block and the running heads. They stay
    /// in the document. Text that names them is not looked for.
    #[serde(default)]
    pub hide_authors: bool,
    /// The editions made from the document, the one used when nobody chooses first (see [`Edition`]).
    #[serde(default)]
    pub editions: Vec<Edition>,
    /// How what has a tag is numbered, for the tags that say it.
    #[serde(default)]
    pub tags: Vec<TagSettings>,
    /// The metadata of the files made of the document.
    #[serde(default)]
    pub file: FileMetadata,
    /// What is known of the pictures, by file: captions and credits (see [`PictureInfo`]).
    #[serde(default)]
    pub pictures: Vec<PictureInfo>,
    /// The fields decker does not know: see [`decker_layout::unread`].
    #[serde(default, skip_serializing_if = "Unread::is_empty")]
    #[ts(as = "Option<Unread>", optional)]
    pub unread: Unread,
}

impl Metadata {
    /// The authors the pages show: those that have a name (one being added has none yet, and
    /// would print as a lone comma), and nobody when they are hidden.
    pub fn printed_authors(&self) -> impl Iterator<Item = &Author> {
        self.authors.iter().filter(|author| !self.hide_authors && !author.name.trim().is_empty())
    }

    /// The institutions the pages show: none when the authors are hidden, since they would tell
    /// who wrote.
    pub fn printed_affiliations(&self) -> &[String] {
        if self.hide_authors {
            return &[];
        }
        &self.affiliations
    }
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
    /// The fields decker does not know: see [`decker_layout::unread`].
    #[serde(default, skip_serializing_if = "Unread::is_empty")]
    #[ts(as = "Option<Unread>", optional)]
    pub unread: Unread,
}

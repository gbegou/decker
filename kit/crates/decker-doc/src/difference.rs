//! What two people changed differently outside the text, until somebody chooses.
//!
//! Where both changed the same words, the text itself shows it, as a tracked change. An entry of the bibliography,
//! a notation, a picture file or a line of the title block has no place for one: the document goes on with ours, and
//! theirs is kept here, in the header of the file, with the name of who wrote it. Nothing of theirs is lost by
//! receiving it, and the choice can wait.
//!
//! Choosing may change files beside the document, which this crate does not touch: `decker-session` does it for the
//! kinds that need it. The title block and the pictures are changed here ([`Document::meta_with_theirs`]).

use std::collections::BTreeSet;

use decker_layout::unread::Unread;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::document::Document;
use crate::edit::Stamp;
use crate::format::field;
use crate::meta::Metadata;
use crate::readable::{self, Readable};

/// What kind of thing two people changed differently.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum DifferenceOf {
    /// An entry of a bibliography file, by its key.
    Entry,
    /// A notation, an acronym, a style or a section of the notation file, by its name.
    Notation,
    /// A whole file, by its name: a picture, or a text where both changed the same lines.
    #[default]
    File,
    /// A line of the title block, by its name in the header of the file: `title`, `authors`.
    Title,
    /// The caption and the credit of a picture, by the name of the file of the picture.
    Picture,
}

/// Something two people changed differently. The document has ours.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(default)]
pub struct Difference {
    /// What tells it from the others of this document.
    pub id: u64,
    /// The kind of thing.
    pub of: DifferenceOf,
    /// The bibliography file an entry is in; empty for the other kinds.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub file: String,
    /// Its name: the key of an entry, the name of a notation or of a file.
    pub name: String,
    /// Who changed it otherwise.
    pub author: String,
    /// When it was received, as an ISO 8601 date and time in UTC.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub date: String,
    /// Theirs: the text of the entry, of the notation or of the line as a file has it; for a whole file, the name of
    /// the copy kept beside ours. `None` when they deleted it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theirs: Option<String>,
    /// Whether nobody changed ours meanwhile: a line of the title block was changed while changes are tracked, and
    /// waits to be accepted or rejected.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub proposed: bool,
    /// The fields decker does not know, to be written again.
    #[serde(flatten, with = "decker_layout::unread::among")]
    #[ts(skip)]
    #[schemars(skip)]
    pub unread: Unread,
}

/// A difference as a window shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct ShownDifference {
    /// The difference.
    pub difference: Difference,
    /// Ours, as text; `None` when we do not have it, or when it is a file.
    pub ours: Option<String>,
    /// Ours, to be read; `None` when we do not have it, or when it is a file.
    pub ours_read: Option<Readable>,
    /// Theirs, to be read; `None` when they deleted it, or when it is a file.
    pub theirs_read: Option<Readable>,
}

impl Difference {
    /// Whether another difference is about the same thing. What is proposed and what two people changed differently
    /// are two questions.
    fn is_about(&self, other: &Difference) -> bool {
        (self.of, &self.file, &self.name, self.proposed) == (other.of, &other.file, &other.name, other.proposed)
    }
}

impl Document {
    /// Adds differences, numbered after those there are. One about a thing that has one already takes its place: they
    /// changed it once more.
    pub fn add_differences(&mut self, new: Vec<Difference>) {
        for one in new {
            self.differences.retain(|old| !old.is_about(&one));
            let id = self.differences.iter().map(|old| old.id).max().unwrap_or(0) + 1;
            self.differences.push(Difference { id, ..one });
        }
    }

    /// The title block `wanted` as far as it is used at once, and the lines a reader sees that would change, to be
    /// proposed.
    pub(crate) fn proposed_lines(&self, wanted: &Metadata, stamp: &Stamp) -> (Metadata, Vec<Difference>) {
        let mut now = wanted.clone();
        now.title.clone_from(&self.meta.title);
        now.summary.clone_from(&self.meta.summary);
        now.authors.clone_from(&self.meta.authors);
        now.affiliations.clone_from(&self.meta.affiliations);
        now.date.clone_from(&self.meta.date);
        now.keywords.clone_from(&self.meta.keywords);
        let lines = ["title", "abstract", "authors", "date", "keywords"].into_iter().filter_map(|name| {
            let line = |meta: &Metadata| field::text(meta, DifferenceOf::Title, name);
            let theirs = line(wanted);
            (theirs != line(&self.meta)).then(|| Difference {
                of: DifferenceOf::Title,
                name: name.to_string(),
                author: stamp.author.clone(),
                date: stamp.date.clone(),
                theirs,
                proposed: true,
                ..Difference::default()
            })
        });
        (now, lines.collect())
    }

    /// The title block with theirs in the place of ours, for a line of it or a picture. `None` when theirs cannot be
    /// read, or for another kind of thing. The names of the acronyms tell an acronym from a citation.
    pub fn meta_with_theirs(&self, one: &Difference, acronyms: &BTreeSet<String>) -> Option<Metadata> {
        let names = (self.labels(), acronyms.clone());
        match one.of {
            DifferenceOf::Title | DifferenceOf::Picture => {
                field::put(&self.meta, one.of, &one.name, one.theirs.as_deref(), names)
            }
            _ => None,
        }
    }

    /// The differences as a window shows them. Ours is told for what the document holds itself.
    pub(crate) fn shown_differences(&self) -> Vec<ShownDifference> {
        let ours = |one: &Difference| match one.of {
            DifferenceOf::Title | DifferenceOf::Picture => field::text(&self.meta, one.of, &one.name),
            _ => None,
        };
        let shown = self.differences.iter().map(|one| {
            let read = |text: &Option<String>| match one.of {
                DifferenceOf::Title | DifferenceOf::Picture => {
                    text.as_ref().map(|text| readable::of_header(one.of, text))
                }
                _ => None,
            };
            let ours = ours(one);
            let (mut ours_read, mut theirs_read) = (read(&ours), read(&one.theirs));
            if let (Some(ours), Some(theirs)) = (&mut ours_read, &mut theirs_read) {
                readable::without_shared(ours, theirs);
            }
            ShownDifference { difference: one.clone(), ours, ours_read, theirs_read }
        });
        shown.collect()
    }
}

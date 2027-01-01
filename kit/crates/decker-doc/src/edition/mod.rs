//! Editions: the copies made from one file, such as a paper and its key, a report for the client and one for the
//! company, or a talk and its handout.
//!
//! # The model
//!
//! There are two things. A **tag** is a word that an author puts on something: `only="internal"` on a block, `only =
//! ["short"]` on a slide. An **edition** is a copy with a name and a list of the tags it shows. Three rules say who
//! reads what:
//!
//! 1. What has no tag is in every edition. What has several tags is in the editions that show **any** of them.
//! 2. What is inside something else needs **both**: its own tags, and those of what it is in. So it goes, all of it,
//!    when the thing around it goes.
//! 3. A solution, `::: {.solution}`, is a container with the tag `solution`. Nothing else about it is special here.
//!
//! What an edition does not show is not in its files at all, in any format, nor any sign that there was more. The window
//! always shows all, since that is where it is written.
//!
//! # Where each part is
//!
//! - `tags.rs`: the words themselves, and the letter that numbers what has one (S1, S2… in the solutions).
//! - `readers.rs`: [`Readers`], the three rules above as a type, and [`hidden_from`], which applies them to a list of
//!   blocks. A slide has [`Readers`] too: whatever asks "is this in that edition?", in any program, asks here.
//! - `built_in.rs`: the editions nobody has to make (the talk, the answer booklet, everything), and which edition is
//!   used when nobody chooses.
//! - `printed.rs`: [`Printed`], a document or a presentation as the files of an edition have it. Everything that writes
//!   a file takes one: **start there to write an exporter.**
//! - `leaving_out.rs`: the leaving out itself, for a document. For slides it is in `decker-slides/src/editions.rs`.
//! - `report.rs`: what to say of what a file leaves out.
//! - `named.rs`: the entries and the notations that only the hidden parts name, which must not be in a file either.
//!
//! The first edition of `meta.editions` is the one used by itself. Another is chosen for one file: [`Asked::edition`].

mod built_in;
mod leaving_out;
mod named;
mod printed;
mod readers;
mod report;
mod tags;

use decker_layout::unread::Unread;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use built_in::{to_hand_out, usual_of_slides, Audience, EVERYTHING, HANDOUT, TALK};
pub use named::Named;
pub use printed::{Asked, Kept, Printed, Prints, ValuesOf};
pub use readers::{hidden_from, Readers, Why};
pub use report::references_left_out;
pub use tags::{renamed_tag, tags_in, tags_of, Letters, TagSettings};

use crate::answers::Answers;

/// One of the copies made from a document or a presentation: `[editions.key]` in the file.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Edition {
    /// Its name in the file and on the command line: `key`.
    pub id: String,
    // An edition nobody made has none, and the window has the words for its id.
    /// What people read: "Key"; empty to read the id.
    #[serde(default)]
    pub name: String,
    /// The tags it shows.
    #[serde(default)]
    pub shows: Vec<String>,
    /// The file of its named values, `values-B.toml`; empty for `values.toml`.
    #[serde(default)]
    pub values: String,
    // Only a document has answer spaces.
    /// For an exam.
    #[serde(default)]
    pub exam: ExamPart,
    /// The fields decker does not know: see [`decker_layout::unread`].
    #[serde(default, skip_serializing_if = "Unread::is_empty")]
    #[ts(as = "Option<Unread>", optional)]
    pub unread: Unread,
}

/// What an edition of an exam does with its questions and its answer spaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct ExamPart {
    /// Its answer spaces.
    #[serde(default)]
    pub answers: Answers,
    /// Whether an answer booklet has the words of the questions too.
    #[serde(default)]
    pub question_text: bool,
}

impl Edition {
    /// What people read.
    pub fn title(&self) -> &str {
        if self.name.trim().is_empty() {
            &self.id
        } else {
            &self.name
        }
    }

    /// One that nobody made, with the tags it shows.
    pub fn built_in(id: &str, shows: impl IntoIterator<Item = impl Into<String>>) -> Edition {
        Edition { id: id.into(), shows: shows.into_iter().map(Into::into).collect(), ..Edition::default() }
    }
}

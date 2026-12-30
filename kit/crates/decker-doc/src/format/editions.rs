//! The editions and the tags of the header: a table for each, named after it. A presentation writes its editions the
//! same way, but for what is about an exam.
//!
//! ```toml
//! [editions.client]
//!
//! [editions.internal]
//! name = "Internal"
//! shows = ["internal"]
//! values = "values-B.toml"
//! answers = "none"
//!
//! [tags.internal]
//! letter = "N"
//! apart = false
//! ```

use decker_layout::unread;
use serde::{Deserialize, Serialize};
use toml::{Table, Value};

use crate::answers::Answers;
use crate::edition::{Edition, ExamPart, TagSettings};

/// An edition of a presentation as written: its id is the name of the table.
#[derive(Default, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct EditionEntry {
    /// What people read.
    #[serde(skip_serializing_if = "String::is_empty")]
    name: String,
    /// The tags it shows.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    shows: Vec<String>,
    /// The file of its named values.
    #[serde(skip_serializing_if = "String::is_empty")]
    values: String,
    /// The fields decker does not know.
    #[serde(flatten)]
    #[schemars(skip)]
    unread: Table,
}

/// An edition of a document as written: the same fields, and what it does with an exam.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct ExamEditionEntry {
    /// What a presentation has too.
    #[serde(flatten)]
    entry: EditionEntry,
    /// What it does with the answer spaces.
    #[serde(skip_serializing_if = "Option::is_none")]
    answers: Option<Answers>,
    /// Whether an answer booklet has the words of the questions.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    question_text: bool,
}

impl EditionEntry {
    /// An edition as its table.
    fn of(edition: &Edition) -> EditionEntry {
        EditionEntry {
            name: edition.name.clone(),
            shows: edition.shows.clone(),
            values: edition.values.clone(),
            unread: unread::table(&edition.unread),
        }
    }

    /// The edition of a table with this name.
    fn into_edition(self, id: String, exam: ExamPart) -> Edition {
        let unread = unread::kept(&self.unread);
        Edition { id, name: self.name, shows: self.shows, values: self.values, exam, unread }
    }
}

/// How a tag is numbered, as written.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct TagEntry {
    /// The letter before the numbers.
    #[serde(skip_serializing_if = "String::is_empty")]
    letter: String,
    /// `false` when it is counted with the rest.
    #[serde(skip_serializing_if = "Option::is_none")]
    apart: Option<bool>,
    /// The fields decker does not know.
    #[serde(flatten)]
    unread: Table,
}

/// Each entry of `tables` read, with its name.
fn each<T: for<'de> Deserialize<'de>>(tables: Table) -> Result<Vec<(String, T)>, toml::de::Error> {
    tables.into_iter().map(|(name, value)| Ok((name, value.try_into()?))).collect()
}

/// The entries as tables, by their names.
fn tables<T: Serialize>(entries: impl Iterator<Item = (String, T)>) -> Table {
    entries.filter_map(|(name, entry)| Some((name, Value::try_from(entry).ok()?))).collect()
}

/// Writes the editions of a presentation.
pub fn written(editions: &[Edition]) -> Table {
    tables(editions.iter().map(|edition| (edition.id.clone(), EditionEntry::of(edition))))
}

/// Reads the editions of a presentation.
///
/// # Errors
///
/// When one has a value that is not what its field takes.
pub fn read(tables: Table) -> Result<Vec<Edition>, toml::de::Error> {
    let entries = each::<EditionEntry>(tables)?.into_iter();
    Ok(entries.map(|(id, entry)| entry.into_edition(id, ExamPart::default())).collect())
}

/// Writes the editions of a document.
pub(super) fn written_with_exam(editions: &[Edition]) -> Table {
    tables(editions.iter().map(|edition| {
        let ExamPart { answers, question_text } = edition.exam;
        let answers = Some(answers).filter(|answers| *answers != Answers::default());
        (edition.id.clone(), ExamEditionEntry { entry: EditionEntry::of(edition), answers, question_text })
    }))
}

/// Reads the editions of a document.
///
/// # Errors
///
/// As [`read`].
pub(super) fn read_with_exam(tables: Table) -> Result<Vec<Edition>, toml::de::Error> {
    let entries = each::<ExamEditionEntry>(tables)?.into_iter().map(|(id, one)| {
        let exam = ExamPart { answers: one.answers.unwrap_or_default(), question_text: one.question_text };
        one.entry.into_edition(id, exam)
    });
    Ok(entries.collect())
}

/// Writes how the tags are numbered.
pub(super) fn written_tags(tags: &[TagSettings]) -> Table {
    tables(tags.iter().map(|one| {
        let entry = TagEntry {
            letter: one.letter.clone(),
            apart: one.with_the_rest.then_some(false),
            unread: unread::table(&one.unread),
        };
        (one.tag.clone(), entry)
    }))
}

/// Reads how the tags are numbered.
pub(super) fn read_tags(tables: Table) -> Result<Vec<TagSettings>, toml::de::Error> {
    let tags = each::<TagEntry>(tables)?.into_iter().map(|(tag, entry)| TagSettings {
        tag,
        letter: entry.letter,
        with_the_rest: entry.apart == Some(false),
        unread: unread::kept(&entry.unread),
    });
    Ok(tags.collect())
}

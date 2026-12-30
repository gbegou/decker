//! The editions and the tags of the header: a table for each, named after it. A presentation writes its editions the
//! same way.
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
use crate::editions::{Edition, TagSettings};

/// An edition as written: its id is the name of the table.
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
    /// What it does with the answer spaces.
    #[serde(skip_serializing_if = "Option::is_none")]
    answers: Option<Answers>,
    /// Whether an answer booklet has the words of the questions.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    question_text: bool,
    /// The fields decker does not know.
    #[serde(flatten)]
    #[schemars(skip)]
    unread: Table,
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

/// Writes the editions.
pub fn written(editions: &[Edition]) -> Table {
    tables(editions.iter().map(|edition| {
        let entry = EditionEntry {
            name: edition.name.clone(),
            shows: edition.shows.clone(),
            values: edition.values.clone(),
            answers: Some(edition.answers).filter(|answers| *answers != Answers::default()),
            question_text: edition.question_text,
            unread: unread::table(&edition.unread),
        };
        (edition.id.clone(), entry)
    }))
}

/// Reads the editions.
///
/// # Errors
///
/// When one has a value that is not what its field takes.
pub fn read(tables: Table) -> Result<Vec<Edition>, toml::de::Error> {
    let editions = each::<EditionEntry>(tables)?.into_iter().map(|(id, entry)| Edition {
        id,
        name: entry.name,
        shows: entry.shows,
        values: entry.values,
        answers: entry.answers.unwrap_or_default(),
        question_text: entry.question_text,
        unread: unread::kept(&entry.unread),
    });
    Ok(editions.collect())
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

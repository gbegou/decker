//! The fields a file has that decker does not know: found while the records are read, and put in them.
//!
//! A record has no place for a name that is not one of its fields: `serde` skips it. [`read`] notes the way to each one
//! skipped (`slides.0.elements.2.glow`), and [`keep`] puts its value in the `unread` of the record it was in, from
//! where it goes to the model and back (`read.rs`, `write.rs`). The error of a value that cannot be read still says its
//! line, which reading a table made beforehand would lose.
//!
//! A part that the model does not keep as a thing of its own (a line, a column of a table, a node of a path) has no
//! `unread` there: its owner keeps its fields under the way to them, `stroke.glow` or `columns.1.glow`, and
//! [`part`] and [`ranked`] give them back to it.

use serde::de::{DeserializeOwned, Deserializer};
use serde_ignored::Path;
use toml::{Table, Value};

use super::records::{ElementRecord, FileRecord, LayoutRecord, PlaceholderRecord, SlideRecord, ThemeRecord};
use super::review::{CommentRecord, ProposalRecord};

/// The way to a field from the top: names, and ranks from 0 in the lists.
pub(super) type Way = Vec<String>;

/// The names and the ranks of a path.
fn way(path: &Path<'_>) -> Way {
    let (mut way, last) = match path {
        Path::Root => return Way::new(),
        Path::Seq { parent, index } => (self::way(parent), index.to_string()),
        Path::Map { parent, key } => (self::way(parent), key.clone()),
        Path::Some { parent } | Path::NewtypeStruct { parent } | Path::NewtypeVariant { parent } => {
            return self::way(parent)
        }
    };
    way.push(last);
    way
}

/// Reads a record, with the way to each field it has no place for.
///
/// # Errors
///
/// When a field that is known has a value that cannot be read.
pub(super) fn read<'de, T: DeserializeOwned, D: Deserializer<'de>>(from: D) -> Result<(T, Vec<Way>), D::Error> {
    let mut ways = Vec::new();
    let record = serde_ignored::deserialize(from, |path| ways.push(way(&path)))?;
    Ok((record, ways))
}

/// A record that keeps what is not known in it.
pub(super) trait Keeps {
    /// Its fields that decker does not know.
    fn unread(&mut self) -> &mut Table;

    /// The record in it a way goes through, with what is left of the way.
    fn inside<'a>(&mut self, _way: &'a [String]) -> Option<(&mut dyn Keeps, &'a [String])> {
        None
    }
}

/// The record at a rank of a list.
fn at<'l, 'a, T: Keeps>(list: &'l mut [T], way: &'a [String]) -> Option<(&'l mut dyn Keeps, &'a [String])> {
    let (rank, rest) = way.split_first()?;
    list.get_mut(rank.parse::<usize>().ok()?).map(|one| (one as &mut dyn Keeps, rest))
}

/// Writes that a record keeps what is not known: in itself, or in the records of its lists.
macro_rules! keeps {
    ($($record:ty { $($name:literal: $list:ident),* })*) => {
        $(impl Keeps for $record {
            fn unread(&mut self) -> &mut Table {
                &mut self.unread
            }

            fn inside<'a>(&mut self, way: &'a [String]) -> Option<(&mut dyn Keeps, &'a [String])> {
                match way.split_first()? {
                    $((name, rest) if name == $name => at(&mut self.$list, rest),)*
                    _ => None,
                }
            }
        })*
    };
}

keeps! {
    FileRecord {
        "authors": authors, "themes": themes, "layouts": layouts, "slides": slides, "comments": comments,
        "proposals": proposals
    }
    super::records::AuthorRecord {}
    ThemeRecord { "placeholders": placeholders, "elements": elements }
    LayoutRecord { "placeholders": placeholders, "elements": elements }
    PlaceholderRecord {}
    SlideRecord { "elements": elements }
    ElementRecord { "elements": elements, "paragraphs": paragraphs, "steps": steps }
    super::records::ParagraphRecord {}
    super::records::StepRecord {}
    CommentRecord { "replies": replies }
    super::review::ReplyRecord {}
}

impl Keeps for ProposalRecord {
    fn unread(&mut self) -> &mut Table {
        &mut self.unread
    }

    fn inside<'a>(&mut self, way: &'a [String]) -> Option<(&mut dyn Keeps, &'a [String])> {
        let (name, rest) = way.split_first()?;
        let slide = match name.as_str() {
            "before" => self.before.as_mut(),
            "to" => self.to.as_mut(),
            _ => None,
        };
        slide.map(|slide| (slide as &mut dyn Keeps, rest))
    }
}

/// Puts the value of a field that is not known in the record it was in.
pub(super) fn keep(record: &mut dyn Keeps, way: &[String], value: Value) {
    // Asked twice: a loan given back by a function in one branch would last in the other too.
    if record.inside(way).is_some() {
        if let Some((inner, rest)) = record.inside(way) {
            keep(inner, rest, value);
        }
        return;
    }
    let Some((name, groups)) = way.split_last() else { return };
    let mut table = record.unread();
    for group in groups {
        let next = table.entry(group.clone()).or_insert_with(|| Value::Table(Table::new()));
        let Value::Table(next) = next else { return };
        table = next;
    }
    table.insert(name.clone(), value);
}

/// Takes the fields of a part out of those of its owner.
pub(super) fn part(unread: &mut Table, name: &str) -> Table {
    match unread.remove(name) {
        Some(Value::Table(part)) => part,
        _ => Table::new(),
    }
}

/// The records of a list whose fields that are not known were kept by its owner, each with its own.
pub(super) fn ranked<T, R>(unread: &mut Table, name: &str, list: &[T], record: impl Fn(&T, Table) -> R) -> Vec<R> {
    let mut parts = part(unread, name);
    list.iter().enumerate().map(|(rank, one)| record(one, part(&mut parts, &rank.to_string()))).collect()
}

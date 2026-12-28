//! What each of two people wrote, as it is read rather than as a file has it.
//!
//! A choice between ours and theirs is between two things a person knows: a title, a reference, a symbol. The lines of
//! the title block are made readable here; the entries of the bibliography and the notations in `decker-session`,
//! which knows their formats.

use std::collections::BTreeSet;

use decker_text::markdown::{self, Names};
use serde::Serialize;
use toml::{Table, Value};
use ts_rs::TS;

use crate::difference::DifferenceOf;

/// One side of a choice, to be read.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, TS, schemars::JsonSchema)]
pub struct Readable {
    /// The reference of an entry as a bibliography prints it, as HTML that is safe to show; empty for the other kinds.
    pub reference: String,
    /// The symbol of a notation.
    pub symbol: Option<ReadableSymbol>,
    /// What it says, name by name, without what both sides have.
    pub lines: Vec<ReadableLine>,
}

/// A symbol, to be drawn.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, TS, schemars::JsonSchema)]
pub struct ReadableSymbol {
    /// The symbol in Typst.
    pub typst: String,
    /// The symbol in LaTeX.
    pub latex: String,
    /// How many arguments it takes.
    pub arguments: u8,
}

/// A name and what it has.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, TS, schemars::JsonSchema)]
pub struct ReadableLine {
    /// The name of the field, as the file has it: `year`, `title`.
    pub name: String,
    /// Its value, in plain words.
    pub value: String,
}

impl ReadableLine {
    /// A line.
    pub fn new(name: &str, value: &str) -> ReadableLine {
        ReadableLine { name: name.to_string(), value: value.to_string() }
    }
}

/// Leaves out of both sides the lines they share: what is to be chosen is then all there is to read. Sides that have
/// the same lines, in another order, keep them.
pub fn without_shared(ours: &mut Readable, theirs: &mut Readable) {
    let only = |mine: &[ReadableLine], other: &[ReadableLine]| -> Vec<ReadableLine> {
        mine.iter().filter(|line| !other.contains(line)).cloned().collect()
    };
    let (our_own, their_own) = (only(&ours.lines, &theirs.lines), only(&theirs.lines, &ours.lines));
    if !our_own.is_empty() || !their_own.is_empty() {
        (ours.lines, theirs.lines) = (our_own, their_own);
    }
}

/// Any other text of a file in TOML, all its fields one by one. Empty when it cannot be read.
pub fn of_text(text: &str) -> Readable {
    let mut lines = Vec::new();
    fields(&text.parse().unwrap_or_default(), &mut lines);
    Readable { lines, ..Readable::default() }
}

/// A line of the title block, or what is known of a picture, from the text the header has. Empty when it cannot be
/// read.
pub(crate) fn of_header(of: DifferenceOf, text: &str) -> Readable {
    let Ok(mut table) = text.parse::<Table>() else { return Readable::default() };
    let institutions: Vec<String> = match table.remove("affiliations") {
        Some(Value::Array(names)) => names.iter().map(plain).collect(),
        _ => Vec::new(),
    };
    let mut lines = Vec::new();
    for (name, value) in &table {
        match value {
            Value::Array(authors) if name == "authors" => {
                lines.extend(authors.iter().map(|author| ReadableLine::new(name, &author_line(author, &institutions))));
            }
            Value::Array(pictures) if of == DifferenceOf::Picture => {
                pictures.iter().filter_map(Value::as_table).for_each(|picture| fields(picture, &mut lines));
            }
            Value::Table(inside) => fields(inside, &mut lines),
            other => lines.push(ReadableLine::new(name, &words(name, other))),
        }
    }
    if table.is_empty() {
        lines.extend(institutions.iter().map(|name| ReadableLine::new("institutions", name)));
    }
    Readable { lines, ..Readable::default() }
}

/// The fields of a table, line by line, those of the tables in it too.
fn fields(table: &Table, lines: &mut Vec<ReadableLine>) {
    for (name, value) in table {
        match value {
            Value::Table(inside) => fields(inside, lines),
            // It is the name of the picture, which the card has as its title.
            _ if name == "file" => {}
            other => lines.push(ReadableLine::new(name, &words(name, other))),
        }
    }
}

/// An author: the name, the institutions, then the rest.
fn author_line(author: &Value, institutions: &[String]) -> String {
    let Some(table) = author.as_table() else { return plain(author) };
    let mut parts: Vec<String> = table.get("name").map(plain).into_iter().collect();
    let ranks = table.get("affiliations").and_then(Value::as_array).into_iter().flatten();
    let places = ranks.filter_map(|rank| usize::try_from(rank.as_integer()?).ok()?.checked_sub(1));
    parts.extend(places.filter_map(|place| institutions.get(place).cloned()));
    let rest = table.iter().filter(|(name, _)| !["name", "affiliations"].contains(&name.as_str()));
    parts.extend(rest.map(|(name, value)| match value {
        Value::Boolean(true) => name.clone(),
        other => plain(other),
    }));
    parts.retain(|part| !part.is_empty() && part != "false");
    parts.join(", ")
}

/// The value of a field in plain words. A title, an abstract and a caption are written in Markdown.
fn words(name: &str, value: &Value) -> String {
    match value.as_str() {
        Some(text) if ["title", "abstract", "caption"].contains(&name) => {
            markdown::read(text, &Names { labels: BTreeSet::new(), acronyms: BTreeSet::new() }).to_plain()
        }
        _ => plain(value),
    }
}

/// A value without the marks of the format: a list with commas between its items.
fn plain(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Array(items) => items.iter().map(plain).collect::<Vec<_>>().join(", "),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lines of a text, as `name: value`.
    fn read(of: DifferenceOf, text: &str) -> Vec<String> {
        let lines = of_header(of, text).lines;
        let mut read: Vec<String> = lines.iter().map(|line| format!("{}: {}", line.name, line.value)).collect();
        // Some builds of the TOML reader keep the order of the file, others sort.
        read.sort();
        read
    }

    #[test]
    fn a_line_of_the_title_block_is_read_without_the_marks_of_the_format() {
        assert_eq!(read(DifferenceOf::Title, "title = \"The *long* beam\"\n"), ["title: The long beam"]);
        assert_eq!(read(DifferenceOf::Title, "hide_authors = true\n"), ["hide_authors: true"]);
        let authors = "affiliations = [\"Brest\", \"Delft\"]\n[[authors]]\nname = \"Ana\"\naffiliations = [2]\n\
                       corresponding = true\n[[authors]]\nname = \"Ben\"\nemail = \"b@x.org\"\n";
        assert_eq!(read(DifferenceOf::Title, authors), ["authors: Ana, Delft, corresponding", "authors: Ben, b@x.org"]);
        let picture = "[[pictures]]\nfile = \"a.png\"\ncaption = \"A **beam**\"\nauthor = \"NASA\"\n";
        assert_eq!(read(DifferenceOf::Picture, picture), ["author: NASA", "caption: A beam"]);
        assert_eq!(read(DifferenceOf::Title, "title = "), [""; 0]);
    }

    #[test]
    fn what_both_sides_have_is_left_out() {
        let of = |year: &str| Readable {
            lines: vec![ReadableLine::new("title", "Waves"), ReadableLine::new("year", year)],
            ..Readable::default()
        };
        let (mut ours, mut theirs) = (of("2002"), of("2003"));
        without_shared(&mut ours, &mut theirs);
        assert_eq!(
            (ours.lines, theirs.lines),
            (vec![ReadableLine::new("year", "2002")], vec![ReadableLine::new("year", "2003")])
        );
    }
}

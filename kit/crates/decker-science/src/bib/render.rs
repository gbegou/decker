//! Writing one entry again after it changed, in the way the file already writes entries.
//!
//! A field that did not change keeps its text exactly. The line ending, the indentation,
//! the quotes or braces, the brackets and the comma after the last field follow the entry
//! as it was; a new entry follows the file.

use super::parse::Read;
use super::{BibEntry, BibField};

/// How the entries of a file look, as far as a new or rewritten entry should copy.
#[derive(Debug, Clone)]
pub(super) struct Style {
    /// The line ending of the file: `\n` or `\r\n`.
    pub eol: String,
    /// What starts a field line: two spaces, or what the entry had.
    pub indent: String,
    /// Whether values written new are in quotes and not in braces.
    pub quotes: bool,
    /// Whether the last field is followed by a comma.
    pub trailing_comma: bool,
    /// Whether the entry is written on one line.
    pub compact: bool,
    /// Whether the fields are written `name=value`, without spaces around the sign.
    pub tight: bool,
}

impl Style {
    /// The style of the file: the line ending it uses, two spaces, braces, a trailing
    /// comma.
    pub fn of_file(text: &str) -> Style {
        let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
        Style {
            eol: eol.to_string(),
            indent: "  ".to_string(),
            quotes: false,
            trailing_comma: true,
            compact: false,
            tight: false,
        }
    }

    /// The style of an entry as written: what the file's style says, changed where the
    /// entry itself shows another way.
    pub fn of_entry(file: &Style, source: &str, read: &Read) -> Style {
        let mut style = file.clone();
        // The space before the first field of the second line.
        if let Some(line) = source.lines().nth(1) {
            let indent: String = line.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
            if !indent.is_empty() && line.trim().len() > 1 {
                style.indent = indent;
            }
        }
        style.quotes =
            read.fields.iter().any(|field| field.split_once('=').is_some_and(|(_, v)| v.trim().starts_with('"')));
        let body = source.trim_end().trim_end_matches(['}', ')']).trim_end();
        style.tight = read.fields.first().is_some_and(|field| !field.contains(" ="));
        style.compact = !source.contains('\n');
        style.trailing_comma = body.ends_with(',') || read.fields.is_empty();
        style
    }
}

/// The text of a field written new: `name = {value}`. `like` is the old text of the field
/// when it had one: its name, the spaces around the sign and its quotes or braces are kept.
fn new_field(field: &BibField, style: &Style, like: Option<&str>) -> String {
    let old = like.and_then(|text| text.split_once('='));
    let start = match old {
        // `file   = `: columns that somebody aligned stay aligned.
        Some((name, value)) => format!("{name}={}", &value[..value.len() - value.trim_start().len()]),
        None => format!("{}{}", field.name, if style.tight { "=" } else { " = " }),
    };
    let value = field.value.replace('\n', &style.eol);
    if field.raw {
        return format!("{start}{value}");
    }
    let quoted = old.map_or(style.quotes, |(_, value)| value.trim().starts_with('"'));
    if quoted && !field.value.contains('"') {
        format!("{start}\"{value}\"")
    } else {
        format!("{start}{{{value}}}")
    }
}

/// The text of a field of `entry`: its old text when the old entry had the same field,
/// else a new one.
fn field_text(old: Option<&Read>, used: &mut Vec<usize>, field: &BibField, style: &Style) -> String {
    let Some(read) = old else { return new_field(field, style, None) };
    let same = (0..read.entry.fields.len()).find(|at| !used.contains(at) && read.entry.fields[*at] == *field);
    if let Some(at) = same {
        used.push(at);
        return read.fields.get(at).cloned().unwrap_or_else(|| new_field(field, style, None));
    }
    // The same name with another value: written as the old one was.
    let named = (0..read.entry.fields.len()).find(|at| !used.contains(at) && read.entry.fields[*at].name == field.name);
    new_field(field, style, named.and_then(|at| read.fields.get(at)).map(String::as_str))
}

/// The text of `entry`, and what is read from it, for an entry that is new (`old` is
/// `None`) or changed from `old`. Fields left empty are not written.
pub(super) fn render(old: Option<&Read>, entry: &BibEntry, style: &Style) -> (String, Read) {
    let entry = BibEntry {
        fields: entry.fields.iter().filter(|field| !field.value.trim().is_empty()).cloned().collect(),
        ..entry.clone()
    };
    // The old head (`@Article{`) is kept while the type is the same.
    let head = match old {
        Some(read) if read.entry.kind == entry.kind => read.head.clone(),
        _ => format!("@{}{{", entry.kind),
    };
    let close = if head.trim_end().ends_with('(') { ')' } else { '}' };
    let mut used = vec![];
    let fields: Vec<String> = entry.fields.iter().map(|field| field_text(old, &mut used, field, style)).collect();
    if style.compact && !fields.is_empty() {
        let comma = if style.trailing_comma { "," } else { "" };
        return (format!("{head}{}, {}{comma}{close}", entry.key, fields.join(", ")), Read { entry, head, fields });
    }
    let mut text = format!("{head}{},{}", entry.key, style.eol);
    for (at, field) in fields.iter().enumerate() {
        let comma = if at + 1 < fields.len() || style.trailing_comma { "," } else { "" };
        text.push_str(&format!("{}{field}{comma}{}", style.indent, style.eol));
    }
    text.push(close);
    (text, Read { entry, head, fields })
}

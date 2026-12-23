//! The abbreviations of a file: `@string{jfm = "J. Fluid Mech."}`, used as `journal = jfm`.
//!
//! An entry that leaves its file (for a document, for a colleague) cannot take the
//! abbreviations along without the risk of a clash there, so they are written out:
//! `journal = {J. Fluid Mech.}`. The names of the months, which every BibTeX style knows, stay.

use std::collections::HashMap;

use super::source::{BibSource, Piece};
use super::BibEntry;

impl BibSource {
    /// The abbreviations the file defines.
    #[must_use]
    pub fn abbreviations(&self) -> Abbreviations {
        let mut found = HashMap::new();
        for piece in &self.pieces {
            let Piece::Gap(text) = piece else { continue };
            let lower = text.to_ascii_lowercase();
            for (at, word) in lower.match_indices("@string") {
                let rest = text[at + word.len()..].trim_start();
                let Some(body) = rest.strip_prefix(['{', '(']) else { continue };
                let open = &rest[..1];
                // Written as an entry, a definition is read by what reads entries.
                let entry = BibSource::parse(&format!("@misc{open}x, {body}"));
                for field in entry.entries().take(1).flat_map(|entry| &entry.fields) {
                    found.insert(field.name.clone(), (field.value.clone(), field.raw));
                }
            }
        }
        Abbreviations(found)
    }

    /// The entry with the abbreviations of this file written out in its fields.
    #[must_use]
    pub fn written_out(&self, entry: &BibEntry) -> BibEntry {
        self.abbreviations().written_out(entry)
    }
}

/// The abbreviations of a file, by name in lower case, as they are written. Read once for many
/// entries: a list of thousands is written out at once.
#[derive(Debug, Clone, Default)]
pub struct Abbreviations(HashMap<String, (String, bool)>);

impl Abbreviations {
    /// An entry with the abbreviations written out in its fields.
    #[must_use]
    pub fn written_out(&self, entry: &BibEntry) -> BibEntry {
        let mut entry = entry.clone();
        let named = |value: &str| value.chars().any(char::is_alphabetic);
        for field in entry.fields.iter_mut().filter(|field| field.raw && named(&field.value)) {
            if let Some(value) = joined(&field.value, &self.0, 0) {
                field.value = value;
                field.raw = false;
            }
        }
        entry
    }
}

/// The value of `a # {b} # "c"`; `None` when it names something the file does not define.
fn joined(value: &str, known: &HashMap<String, (String, bool)>, depth: usize) -> Option<String> {
    let mut whole = String::new();
    for part in parts(value) {
        let part = part.trim();
        let inside = |open, close| part.strip_prefix(open).and_then(|rest| rest.strip_suffix(close));
        if let Some(text) = inside('{', '}').or_else(|| inside('"', '"')) {
            whole.push_str(text);
        } else if part.chars().all(|c| c.is_ascii_digit()) {
            whole.push_str(part);
        } else {
            let (text, raw) = known.get(&part.to_lowercase())?;
            match *raw && text.chars().any(char::is_alphabetic) {
                // An abbreviation may be made of others; one made of itself is given up.
                true if depth < 8 => whole.push_str(&joined(text, known, depth + 1)?),
                true => return None,
                false => whole.push_str(text),
            }
        }
    }
    Some(whole)
}

/// The parts of a concatenation: cut at each `#` that is in no braces or quotes.
fn parts(value: &str) -> Vec<String> {
    let mut parts = vec![String::new()];
    let (mut depth, mut quoted) = (0i32, false);
    for c in value.chars() {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            '"' if depth == 0 => quoted = !quoted,
            '#' if depth == 0 && !quoted => {
                parts.push(String::new());
                continue;
            }
            _ => {}
        }
        if let Some(last) = parts.last_mut() {
            last.push(c);
        }
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A field of the entry `a` of a file, abbreviations written out.
    fn field(text: &str, name: &str) -> String {
        let source = BibSource::parse(text);
        source.written_out(source.entry("a").expect("there")).get(name).unwrap_or("").to_string()
    }

    #[test]
    fn abbreviations_are_written_out_and_months_stay() {
        let text = "@STRING(jmu = \"J. Made \" # up)\n@string{up = {Up}}\n@misc{a, journal = jmu # { B}, month = jan, year = 2001}";
        assert_eq!(field(text, "journal"), "J. Made Up B");
        assert_eq!((field(text, "month"), field(text, "year")), ("jan".into(), "2001".into()));
    }

    #[test]
    fn an_abbreviation_made_of_itself_is_left() {
        assert_eq!(field("@string{x = x}\n@misc{a, note = x}", "note"), "x");
    }
}

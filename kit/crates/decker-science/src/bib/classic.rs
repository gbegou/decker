//! A bibliography for BibTeX itself, from one written for its successor.
//!
//! Zotero, JabRef and others write files for BibLaTeX: `journaltitle` for the journal, `date` for the year,
//! `@thesis` and `@report`. decker reads them, but the BibTeX styles of the journals do not: they print
//! such an entry without its journal and its year, and say so only in a log. So the LaTeX export writes
//! the bibliography with the names BibTeX knows ([`BibSource::for_bibtex`]). The person's own file is not
//! touched, and an entry that BibTeX reads already is copied as it is, letter for letter.

use std::collections::BTreeSet;

use super::source::Piece;
use super::{BibEntry, BibField, BibSource};

/// The entry types BibTeX has under another name. The others it does not know (`@online`,
/// `@software`) its styles print as `@misc`, which suits them.
const KINDS: [(&str, &str); 6] = [
    ("report", "techreport"),
    ("mvbook", "book"),
    ("collection", "book"),
    ("mvcollection", "book"),
    ("inreference", "incollection"),
    ("mvproceedings", "proceedings"),
];

/// The fields BibTeX has under another name.
const FIELDS: [(&str, &str); 2] = [("journaltitle", "journal"), ("location", "address")];

/// The names of the months in BibTeX: words its styles define, written without braces.
const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];

/// The start of a date as BibLaTeX writes it (`2020`, `2020-03-15`, `2020-03/2020-05`): its year,
/// and its month from 1.
fn start_of(date: &str) -> Option<(String, Option<usize>)> {
    let start = date.split('/').next()?.trim();
    let mut parts = start.split('-');
    let year = parts.next().filter(|year| year.len() == 4 && year.chars().all(|c| c.is_ascii_digit()))?;
    let month = parts.next().and_then(|month| month.parse().ok()).filter(|month| (1..=12).contains(month));
    Some((year.to_string(), month))
}

/// A field with a value that is not between braces: a number, a word BibTeX defines.
fn raw(name: &str, value: &str) -> BibField {
    BibField { name: name.to_string(), value: value.to_string(), raw: true }
}

/// The entry with the types and the fields BibTeX's own styles read. A field that is there under
/// both names keeps the one BibTeX knows.
fn classic(entry: &BibEntry) -> BibEntry {
    let mut out = entry.clone();
    if let Some((_, known)) = KINDS.iter().find(|(name, _)| *name == entry.kind) {
        out.kind = (*known).to_string();
    }
    if entry.kind == "thesis" {
        // `type` says which thesis: `phdthesis`, `mathesis`, or words of the person's own.
        let master = entry.get("type").is_some_and(|kind| kind.to_lowercase().starts_with("ma"));
        out.kind = String::from(if master { "mastersthesis" } else { "phdthesis" });
        out.fields.retain(|field| field.name != "type" || !matches!(field.value.as_str(), "phdthesis" | "mathesis"));
    }
    if out.kind.ends_with("thesis") && entry.get("school").is_none() {
        rename(&mut out, "institution", "school");
    }
    for (name, known) in FIELDS {
        if entry.get(known).is_none() {
            rename(&mut out, name, known);
        }
    }
    for field in out.fields.iter_mut().filter(|field| matches!(field.name.as_str(), "author" | "editor")) {
        let people: Vec<String> = field.value.split(" and ").map(family_first).collect();
        field.value = people.join(" and ");
    }
    if let (None, Some((year, month))) = (entry.get("year"), entry.get("date").and_then(start_of)) {
        out.fields.retain(|field| field.name != "date");
        out.fields.push(raw("year", &year));
        if let (Some(month), None) = (month, entry.get("month")) {
            out.fields.push(raw("month", MONTHS[month - 1]));
        }
    }
    out
}

/// A person with the family name first, when BibTeX would not find it. BibTeX reads bytes: it does not see
/// that `Ż` is a capital, goes on to the next letter, and takes `Łukasz Żak` whole for a family name with a
/// particle, as in "von Neumann".
fn family_first(person: &str) -> String {
    let words: Vec<&str> = person.split_whitespace().collect();
    let starts = |word: &str, test: fn(char) -> bool| word.chars().next().is_some_and(test);
    let unseen = |word: &&str| starts(word, |first| !first.is_ascii() && !first.is_lowercase());
    if person.contains([',', '{', '\\']) || words.len() < 2 || !words.iter().any(unseen) {
        return person.to_string();
    }
    // The family name starts at a particle (`van den Berg`), or is the last word.
    let particle = words.iter().position(|word| starts(word, char::is_lowercase)).filter(|at| *at > 0);
    let (given, family) = words.split_at(particle.unwrap_or(words.len() - 1));
    format!("{}, {}", family.join(" "), given.join(" "))
}

/// Gives a field another name, if the entry has it.
fn rename(entry: &mut BibEntry, name: &str, new: &str) {
    if let Some(field) = entry.fields.iter_mut().find(|field| field.name == name) {
        field.name = new.to_string();
    }
}

impl BibSource {
    /// Makes the file one BibTeX's own styles read: entries written for BibLaTeX take the names BibTeX
    /// knows, and `tidy` may change each value (the export writes the letters LaTeX has no font for).
    ///
    /// `seen` holds the keys of the files before this one. An entry whose key is taken already is left out:
    /// BibTeX stops at a key given twice, and decker cites the first. The keys left out are given back.
    ///
    /// ```
    /// use std::collections::BTreeSet;
    ///
    /// use decker_science::bib::BibSource;
    ///
    /// let mut file = BibSource::parse("@article{a, journaltitle = {Tides}, date = {2020-03-15}}\n");
    /// file.for_bibtex(&mut BTreeSet::new(), &|_, _| None);
    /// let entry = file.entry("a").expect("still there");
    /// assert_eq!((entry.get("journal"), entry.get("year")), (Some("Tides"), Some("2020")));
    /// ```
    pub fn for_bibtex(
        &mut self,
        seen: &mut BTreeSet<String>,
        tidy: &dyn Fn(&str, &str) -> Option<String>,
    ) -> Vec<String> {
        let mut doubles = Vec::new();
        self.pieces.retain(|piece| match piece {
            Piece::Entry { read, .. } if !seen.insert(read.entry.key.clone()) => {
                doubles.push(read.entry.key.clone());
                false
            }
            _ => true,
        });
        let entries: Vec<BibEntry> = self.entries().cloned().collect();
        for entry in entries {
            let mut known = classic(&entry);
            for field in known.fields.iter_mut().filter(|field| !field.raw) {
                if let Some(value) = tidy(&field.name, &field.value) {
                    field.value = value;
                }
            }
            if known != entry {
                // The key and the braces were read from this file: they can be written in it.
                let _ = self.put(Some(&entry.key), known);
            }
        }
        doubles
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file made ready for BibTeX, and the keys left out.
    fn ready(text: &str) -> (String, Vec<String>) {
        let mut file = BibSource::parse(text);
        let doubles = file.for_bibtex(&mut BTreeSet::new(), &|_, _| None);
        (file.text(), doubles)
    }

    #[test]
    fn an_entry_of_zotero_keeps_its_journal_its_year_and_its_place() {
        let (text, _) = ready(
            "@article{a, journaltitle = {Tides}, date = {2020-03-15}, location = {Brest}}\n\
             @thesis{t, type = {phdthesis}, institution = {UBO}, date = {2019}}\n\
             @software{s, date = {2022-02/2022-04}}\n",
        );
        let file = BibSource::parse(&text);
        let get = |key: &str, field: &str| file.entry(key).and_then(|entry| entry.get(field)).map(String::from);
        assert_eq!(get("a", "journal").as_deref(), Some("Tides"), "{text}");
        assert_eq!(get("a", "month").as_deref(), Some("mar"));
        assert_eq!(get("a", "address").as_deref(), Some("Brest"));
        assert_eq!(file.entry("t").map(|entry| entry.kind.as_str()), Some("phdthesis"));
        assert_eq!(get("t", "school").as_deref(), Some("UBO"));
        assert_eq!(get("s", "year").as_deref(), Some("2022"));
    }

    #[test]
    fn a_name_that_starts_with_an_accented_capital_is_written_family_first() {
        assert_eq!(family_first("Łukasz Żak"), "Żak, Łukasz");
        assert_eq!(family_first("Élie de la Tour"), "de la Tour, Élie");
        for kept in ["Donald Knuth", "Żak, Łukasz", "José García", "{Équipe Rivage}", "Ångström"] {
            assert_eq!(family_first(kept), kept);
        }
    }

    #[test]
    fn a_file_for_bibtex_is_left_as_it_is_but_for_keys_given_twice() {
        let kept = "% Mine\n@article{a, journal = jfm, year = 1999, date = {2001}}\n";
        assert_eq!(ready(kept).0, kept);
        let (text, doubles) = ready("@misc{a, title = {First}}\n@misc{a, title = {Second}}\n");
        assert_eq!(doubles, ["a"]);
        assert!(text.contains("First") && !text.contains("Second"), "{text}");
    }
}

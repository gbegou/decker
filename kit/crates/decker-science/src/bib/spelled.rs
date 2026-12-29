//! What two citation styles leave out: they print neither the university of a thesis nor the edition of a book, though
//! their publisher asks authors for both. The entries they are given have them in fields those styles do print.

use super::{plain, BibEntry, BibSource};

/// The styles that leave them out, among those Typst has.
const SILENT: [&str; 2] = ["springer-lecture-notes-in-computer-science", "springer-mathphys"];

/// Whether a citation style prints neither the university of a thesis nor the edition of a book.
#[must_use]
pub fn style_needs_words(style: &str) -> bool {
    SILENT.contains(&style)
}

/// An edition in words, with the abbreviation a style wants: "2" is "2nd ed.", "Second" is "Second ed.".
///
/// ```
/// assert_eq!(decker_science::bib::edition_words("2", "ed."), "2nd ed.");
/// assert_eq!(decker_science::bib::edition_words("Revised edition", "ed."), "Revised edition");
/// ```
#[must_use]
pub fn edition_words(edition: &str, word: &str) -> String {
    let Ok(number) = edition.parse::<u32>() else {
        let has_word =
            edition.to_lowercase().split(|sign: char| !sign.is_alphabetic()).any(|one| one.starts_with("ed"));
        return if has_word { edition.to_string() } else { format!("{edition} {word}") };
    };
    let ending = match (number % 10, number % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{number}{ending} {word}")
}

impl BibSource {
    /// Puts the kind and the university of each thesis in the place of a publisher, and the edition of each book after
    /// its title, as Springer writes them: "Heat. 2nd edn. Imaginary (2005)". `None` when no entry has either.
    ///
    /// It comes after [`BibSource::for_typst`], which finds the university.
    #[must_use]
    pub fn in_words(&self) -> Option<BibSource> {
        let changed: Vec<BibEntry> = self.entries().filter_map(spelled).collect();
        if changed.is_empty() {
            return None;
        }
        let mut out = self.clone();
        for entry in changed {
            let key = entry.key.clone();
            // The key and the braces were read from this file: they can be written in it.
            let _ = out.put(Some(&key), entry);
        }
        Some(out)
    }
}

/// See [`BibSource::in_words`].
fn spelled(entry: &BibEntry) -> Option<BibEntry> {
    let mut out = entry.clone();
    if let Some(thesis) = entry.thesis() {
        let whole = entry.get("publisher").map_or(thesis.clone(), |school| format!("{thesis}, {school}"));
        out.set("publisher", &whole);
        out.kind = String::from("book");
    } else if let (Some(title), Some(edition)) = (entry.get("title"), entry.get("edition")) {
        out.set(
            "title",
            &format!("{title}. {{{}}}", edition_words(plain(edition).trim(), "edn").trim_end_matches('.')),
        );
    }
    (out != *entry).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thesis_and_an_edition_are_put_where_they_are_printed() {
        let file = BibSource::parse(
            "@phdthesis{a, title = {Beds}, publisher = {Nowhere}}\n@book{b, title = {Heat}, edition = {2}}\n@book{c, title = {Air}}\n",
        );
        let spelled = file.in_words().expect("two change");
        let get = |key: &str, field: &str| spelled.entry(key).and_then(|entry| entry.get(field).map(String::from));
        assert_eq!(get("a", "publisher").as_deref(), Some("Doctoral dissertation, Nowhere"));
        assert_eq!(get("b", "title").as_deref(), Some("Heat. {2nd edn}"));
        assert_eq!(get("c", "title").as_deref(), Some("Air"));
        assert!(BibSource::parse("@book{c, title = {Air}}\n").in_words().is_none());
    }
}

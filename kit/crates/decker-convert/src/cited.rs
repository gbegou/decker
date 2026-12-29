//! Citations and the list of entries cited, as text, for Word and PowerPoint.
//!
//! Neither has citation styles to hand a citation to, so the exports print them themselves,
//! in the manner of the document's style: by number (`[1, 3]`, in the order entries are
//! first cited) for the numbered styles, by author and year (`(Knuth, 1984)`) for the
//! others.
//!
//! This is not the full CSL rendering Typst does: the list is one plain form for every
//! style (authors, title, journal or publisher, volume, pages, year, DOI), and a CSL file
//! of one's own only says whether it is numbered (see
//! [`decker_science::csl::nearest_style`]). Only BibTeX bibliographies are read.

use std::collections::HashMap;
use std::path::Path;

use decker_doc::{Diagnostic, Place};
use decker_science::bib::{edition_words, plain, BibEntry};
use decker_science::BibFile;
use decker_text::{Citation, CitationForm, CitationItem};

/// The bibliography of a document and how its citations are printed.
pub(crate) struct Bibliography {
    /// The entries read, by key.
    entries: HashMap<String, BibEntry>,
    /// The keys cited, in the order of their first citation.
    cited: Vec<String>,
    /// Citations by author and year, rather than by number.
    author_year: bool,
    /// The brackets of a citation.
    brackets: (char, char),
    /// Whether they are around the whole citation, so that the words before an entry are inside:
    /// `(see Knuth, 1984)`. Around each entry, the words are before them: `see [1], also [2]`.
    words_inside: bool,
    /// The word between two authors, in the language of the document.
    and: String,
}

impl Bibliography {
    /// Reads the bibliographies `files` from `folder`. `cited` are the keys cited, in order, `style` the
    /// citation style, `and` the word between two authors. A file that cannot be read is reported, under
    /// `code`; its entries are then cited by their keys.
    pub(crate) fn read(
        files: &[String],
        folder: &Path,
        cited: Vec<String>,
        (style, and): (&str, &str),
        code: &'static str,
    ) -> (Bibliography, Vec<Diagnostic>) {
        let mut diagnostics = Vec::new();
        let mut entries = HashMap::new();
        for name in files {
            let place = Place::File { name: name.clone(), line: None };
            if !name.to_lowercase().ends_with(".bib") {
                let message = format!(
                    "The bibliography {name} is not a BibTeX file: Word and PowerPoint exports read only \
                 BibTeX."
                );
                diagnostics.push(Diagnostic::warning(code, place, message));
                continue;
            }
            match crate::files::own_text(folder, name) {
                Ok(text) => {
                    let file = BibFile::parse(&text);
                    // A key given twice names the first entry, as in the PDF.
                    for entry in file.entries() {
                        let key = &entry.key;
                        if entries.contains_key(key) {
                            let message = format!("The key {key} is given twice. Citations use its first entry.");
                            diagnostics.push(Diagnostic::warning(code, place.clone(), message));
                            continue;
                        }
                        entries.insert(key.clone(), entry.clone());
                    }
                }
                Err(error) => {
                    let message =
                        format!("Could not read the bibliography {name}: {}.", decker_disk::why(name, &error));
                    diagnostics.push(Diagnostic::warning(code, place, message));
                }
            }
        }
        // As the pages have them, which know nothing of the brackets of a style of the person's own.
        let around = decker_typeset::citation_brackets(style);
        let style = decker_science::csl::nearest_style(style, folder);
        let author_year = decker_typeset::cites_by_author(&style).unwrap_or(false);
        let brackets = around.unwrap_or(if author_year { ('(', ')') } else { ('[', ']') });
        let words_inside = around.is_some();
        (Bibliography { entries, cited, author_year, brackets, words_inside, and: and.to_string() }, diagnostics)
    }

    /// Whether an entry of the bibliography is cited.
    pub(crate) fn any(&self) -> bool {
        self.cited.iter().any(|key| self.entries.contains_key(key))
    }

    /// The number of an entry in a numbered style: its rank among the entries cited.
    fn number(&self, key: &str) -> usize {
        self.cited.iter().position(|cited| cited == key).map_or(0, |rank| rank + 1)
    }

    /// "Knuth", "Knuth and Lamport", "Knuth et al.": the authors of an entry as a citation
    /// names them.
    fn authors(&self, key: &str) -> String {
        let named = self.entries.get(key).map(|entry| entry.named(&self.and)).unwrap_or_default();
        if named.is_empty() {
            key.to_string()
        } else {
            named
        }
    }

    /// The year of an entry, or "n.d." when it has none.
    fn year(&self, key: &str) -> String {
        let year = self.entries.get(key).map(BibEntry::year).unwrap_or_default();
        if year.is_empty() {
            String::from("n.d.")
        } else {
            year
        }
    }

    /// A citation, as pieces of text in reading order: `[`, `1`, `, p. 3`, `]`.
    pub(crate) fn citation(&self, citation: &Citation) -> Vec<Cited> {
        let (open, close) = self.brackets;
        let separator = if self.author_year { "; " } else { ", " };
        let is_narrative = citation.form == CitationForm::Narrative;
        let mut out = Vec::new();
        if !is_narrative {
            // The words before the bracket are linked with it to their entry, which is how the import of a Word
            // file tells them from those of the sentence.
            let first = citation.items.first().filter(|item| !self.words_inside && !item.prefix.is_empty());
            out.push(match first {
                Some(item) => Cited {
                    text: format!("{} {open}", item.prefix),
                    key: Some(item.key.clone()).filter(|key| self.entries.contains_key(key)),
                },
                None => Cited { text: open.to_string(), key: None },
            });
        }
        let mut pieces = Vec::new();
        for (rank, item) in citation.items.iter().enumerate() {
            let before = if item.prefix.is_empty() { String::new() } else { format!("{} ", item.prefix) };
            let after = if item.locator.is_empty() { String::new() } else { format!(", {}", item.locator) };
            let between = match (rank, is_narrative) {
                (0, _) => "",
                (_, true) => "; ",
                (_, false) => separator,
            };
            // In the sentence: the authors, then the year or the number in brackets.
            let (start, end) = if is_narrative {
                (format!("{between}{} {open}{before}", self.authors(&item.key)), format!("{after}{close}"))
            } else if self.words_inside || before.is_empty() {
                (format!("{between}{before}"), after)
            } else if rank == 0 {
                (String::new(), after)
            } else {
                // The brackets of the entry before end, and others open after the words.
                (format!("{close}{between}{before}{open}"), after)
            };
            pieces.push(Cited { text: start, key: None });
            pieces.push(self.label(item, citation.form));
            pieces.push(Cited { text: end, key: None });
        }
        out.extend(pieces.into_iter().filter(|piece| !piece.text.is_empty()));
        if !is_narrative {
            out.push(Cited { text: close.to_string(), key: None });
        }
        out
    }

    /// What names an entry inside brackets: its number, or its authors and year (its year alone when the
    /// sentence names the authors); its key after a question mark when it is in no bibliography.
    fn label(&self, item: &CitationItem, form: CitationForm) -> Cited {
        let key = &item.key;
        if !self.entries.contains_key(key) {
            return Cited { text: format!("?{key}"), key: None };
        }
        let text = match (self.author_year, form) {
            (false, _) => self.number(key).to_string(),
            (true, CitationForm::YearOnly | CitationForm::Narrative) => self.year(key),
            (true, _) => format!("{}, {}", self.authors(key), self.year(key)),
        };
        Cited { text, key: Some(key.clone()) }
    }

    /// The keys a citation names that are in no bibliography.
    pub(crate) fn unknown<'c>(&self, citation: &'c Citation) -> Vec<&'c str> {
        let keys = citation.items.iter().map(|item| item.key.as_str());
        keys.filter(|key| !self.entries.contains_key(*key)).collect()
    }

    /// The list of the entries cited, in its order: by number, or sorted by author and year.
    pub(crate) fn list(&self) -> Vec<Listed> {
        let mut keys: Vec<&String> = self.cited.iter().filter(|key| self.entries.contains_key(*key)).collect();
        if self.author_year {
            keys.sort_by_key(|key| (self.authors(key).to_lowercase(), self.year(key)));
        }
        let listed = |key: &String| {
            let entry = self.entries.get(key)?;
            let number = (!self.author_year).then(|| self.number(key));
            Some(Listed { key: key.clone(), number, pieces: reference(entry) })
        };
        keys.into_iter().filter_map(listed).collect()
    }
}

/// A piece of a printed citation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Cited {
    /// Its characters.
    pub(crate) text: String,
    /// The key of the entry it names, for a link; `None` for the words around.
    pub(crate) key: Option<String>,
}

/// An entry in the list of those cited.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Listed {
    /// Its key.
    pub(crate) key: String,
    /// Its number, in a numbered style.
    pub(crate) number: Option<usize>,
    /// Its text, in pieces with whether each is in italics.
    pub(crate) pieces: Vec<(String, bool)>,
}

/// The people of a BibTeX list of names (`A and B and C`).
fn split_people(people: &str) -> Vec<String> {
    people.split(" and ").map(str::trim).filter(|person| !person.is_empty()).map(String::from).collect()
}

/// A person given name first: `Knuth, Donald E.` is `Donald E. Knuth`.
fn given_first(person: &str) -> String {
    match person.split_once(',') {
        Some((family, given)) => format!("{} {}", clean(given), clean(family)),
        None => clean(person),
    }
}

/// A BibTeX value as text: without braces, the commands of TeX as the characters they stand for, and one
/// space between words.
fn clean(value: &str) -> String {
    plain(value).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// An entry of the list, as pieces of text with whether each is in italics.
fn reference(entry: &BibEntry) -> Vec<(String, bool)> {
    let get = |name: &str| entry.get(name).map(clean).filter(|value| !value.is_empty());
    let mut out: Vec<(String, bool)> = Vec::new();
    let people = entry.get("author").or_else(|| entry.get("editor")).map(split_people).unwrap_or_default();
    let names: Vec<String> = people.iter().map(|person| given_first(person)).collect();
    match names.as_slice() {
        [] => {}
        [one] => out.push((format!("{one}. "), false)),
        [first @ .., last] if last == "others" => out.push((format!("{} et al. ", first.join(", ")), false)),
        [first @ .., last] => out.push((format!("{} and {last}. ", first.join(", ")), false)),
    }
    let container =
        get("journal").or_else(|| get("journaltitle")).or_else(|| get("booktitle")).or_else(|| get("series"));
    if let Some(title) = get("title") {
        // A book's title is the work, in italics; an article's is in its journal.
        out.push((format!("{title}. "), container.is_none()));
    }
    // What the PDF says too, in the same words: which thesis it is, and which edition of a book.
    let mut details = Vec::new();
    details.extend(entry.thesis().map(|thesis| clean(&thesis)));
    details.extend(get("edition").map(|edition| edition_words(&edition, "ed.")));
    if let Some(volume) = get("volume") {
        details.push(match get("number") {
            Some(number) => format!("{volume}({number})"),
            None => volume,
        });
    }
    details.extend(get("pages"));
    for field in ["publisher", "school", "institution", "address", "location"] {
        details.extend(get(field));
    }
    // The year alone, whether the entry gives a `year` or a whole `date`.
    details.extend(Some(entry.year()).filter(|year| !year.is_empty()));
    match container {
        Some(container) => {
            out.push((container, true));
            out.push((
                if details.is_empty() { String::from(".") } else { format!(", {}.", details.join(", ")) },
                false,
            ));
        }
        None if !details.is_empty() => out.push((format!("{}.", details.join(", ")), false)),
        None => {}
    }
    if let Some(doi) = get("doi") {
        out.push((format!(" doi:{doi}"), false));
    } else if let Some(url) = get("url") {
        out.push((format!(" {url}"), false));
    }
    if out.is_empty() {
        out.push((entry.key.clone(), false));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a citation of two works prints, in a style.
    fn printed(style: &str, form: CitationForm) -> String {
        let folder = tempfile::tempdir().expect("a folder");
        let works = "@book{a, author={Stokes, G.}, title={W}, year={1847}}\n@book{a, title={Second}}\n\
                     @book{b, author={Airy, G. and Lamb, H.}, title={T}, year={1845}}";
        std::fs::write(folder.path().join("w.bib"), works).expect("written");
        let cited = vec!["b".to_string(), "a".to_string()];
        let (works, said) = Bibliography::read(&["w.bib".into()], folder.path(), cited, (style, "and"), "docx.x");
        assert_eq!(said.len(), 1, "a key given twice: {said:?}");
        let item = |key: &str, prefix: &str, locator: &str| CitationItem {
            key: key.into(),
            prefix: prefix.into(),
            locator: locator.into(),
        };
        let items = vec![item("a", "see", "p. 3"), item("b", "", ""), item("none", "", "")];
        works.citation(&Citation { items, form }).into_iter().map(|piece| piece.text).collect()
    }

    #[test]
    fn a_citation_reads_as_its_style_says() {
        assert_eq!(printed("ieee", CitationForm::Parenthetical), "see [2, p. 3, 1, ?none]");
        assert_eq!(printed("vancouver", CitationForm::Parenthetical), "(see 2, p. 3, 1, ?none)");
        assert_eq!(printed("apa", CitationForm::Parenthetical), "(see Stokes, 1847, p. 3; Airy and Lamb, 1845; ?none)");
        assert_eq!(
            printed("apa", CitationForm::Narrative),
            "Stokes (see 1847, p. 3); Airy and Lamb (1845); none (?none)"
        );
        assert_eq!(printed("ieee", CitationForm::Narrative), "Stokes [see 2, p. 3]; Airy and Lamb [1]; none [?none]");
    }

    #[test]
    fn words_between_two_entries_are_between_their_brackets() {
        let brackets = |style: &str| {
            let (mut works, _) =
                Bibliography::read(&[], Path::new("."), vec!["a".into(), "b".into()], (style, "and"), "x");
            for key in ["a", "b"] {
                let file = BibFile::parse(&format!("@book{{{key}, author={{Doe, J.}}, year={{1999}}}}"));
                works.entries.insert(key.into(), file.entry(key).expect("read").clone());
            }
            let item = |key: &str, prefix: &str| CitationItem {
                key: key.into(),
                prefix: prefix.into(),
                locator: String::new(),
            };
            let items = vec![item("a", ""), item("b", "also")];
            let citation = Citation { items, form: CitationForm::Parenthetical };
            works.citation(&citation).into_iter().map(|piece| piece.text).collect::<String>()
        };
        assert_eq!(brackets("ieee"), "[1], also [2]");
        assert_eq!(brackets("apa"), "(Doe, 1999; also Doe, 1999)");
    }

    #[test]
    fn names_and_values_are_read_as_bibtex_writes_them() {
        assert_eq!(given_first("Le Gall, Ana"), "Ana Le Gall");
        assert_eq!(given_first("Dvo\\v{r}\\'ak, Anton\\'in"), "Antonín Dvořák");
        assert_eq!(clean("{T}he \\'{e}t\\'e -- 50\\% ---"), "The été – 50% —");
    }

    #[test]
    fn a_thesis_has_its_kind_and_a_book_its_edition() {
        let file = BibFile::parse(
            "@phdthesis{a, author={Lind, T.}, title={Beds}, school={Nowhere}, year={2018}}\n\
             @book{b, author={Sorrel, R.}, title={Heat}, publisher={Press}, edition={2}, year={2005}}",
        );
        let said = |key: &str| {
            let pieces = reference(file.entry(key).expect("read"));
            pieces.into_iter().map(|(text, _)| text).collect::<String>()
        };
        assert_eq!(said("a"), "T. Lind. Beds. Doctoral dissertation, Nowhere, 2018.");
        assert_eq!(said("b"), "R. Sorrel. Heat. 2nd ed., Press, 2005.");
        let editions = ["1", "3", "11", "22", "Second", "4th edition"].map(|one| edition_words(one, "ed."));
        assert_eq!(editions, ["1st ed.", "3rd ed.", "11th ed.", "22nd ed.", "Second ed.", "4th edition"]);
    }

    #[test]
    fn an_entry_is_listed_with_its_journal_in_italics() {
        let file = BibFile::parse(
            "@article{a, author={Stokes, G. G. and Airy, G.}, title={Waves}, journal={Phil}, \
             volume={1}, pages={1--5}, year={1847}}",
        );
        let entry = file.entry("a").expect("read");
        let pieces = reference(entry);
        assert_eq!(pieces[0], ("G. G. Stokes and G. Airy. ".to_string(), false));
        assert_eq!(pieces[1], ("Waves. ".to_string(), false));
        assert_eq!(pieces[2], ("Phil".to_string(), true));
        assert_eq!(pieces[3], (", 1, 1–5, 1847.".to_string(), false));
    }
}

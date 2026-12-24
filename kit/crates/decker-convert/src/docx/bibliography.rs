//! Citations and the list of entries cited, written as text.
//!
//! Word has no citation styles to hand a citation to, so the export prints them itself,
//! in the manner of the document's style: by number (`[1, 3]`, in the order entries are
//! first cited) for the numbered styles, by author and year (`(Knuth, 1984)`) for the
//! others. Each citation links to its work in the list.
//!
//! This is not the full CSL rendering Typst does: the list is one plain form for every
//! style (authors, title, journal or publisher, volume, pages, year, DOI), and a CSL file
//! of one's own only says whether it is numbered (see
//! [`decker_science::csl::nearest_style`]). Only BibTeX bibliographies are read.

use std::collections::HashMap;
use std::path::Path;

use decker_doc::{Diagnostic, Document, Place};
use decker_layout::ResolvedLayout;
use decker_science::bib::BibEntry;
use decker_science::BibFile;
use decker_text::{Citation, CitationForm, CitationItem};

use super::markup::{bookmark_name, paragraph, plain_run, style};
use super::Writer;

/// The styles of [`decker_science::csl::STYLES`] that cite by author and year.
const AUTHOR_YEAR: [&str; 5] = ["apa", "chicago-author-date", "chicago-notes", "mla", "harvard-cite-them-right"];

/// The bibliography of a document and how its citations are printed.
pub(super) struct Bibliography {
    /// The entries read, by key.
    entries: HashMap<String, BibEntry>,
    /// The keys cited, in the order of their first citation.
    cited: Vec<String>,
    /// The name of the bookmark of each entry cited, in the list.
    bookmarks: HashMap<String, String>,
    /// Citations by author and year, rather than by number.
    author_year: bool,
    /// Whether the list has been written: a document that does not say where gets it at
    /// its end.
    pub(super) listed: bool,
}

impl Bibliography {
    /// The bookmark of each entry cited, by the entry's key.
    pub(super) fn bookmarks(&self) -> &HashMap<String, String> {
        &self.bookmarks
    }

    /// Reads the bibliographies of a document from its folder. A file that cannot be read
    /// is reported; its entries are then cited by their keys.
    pub(super) fn read(
        document: &Document,
        layout: &ResolvedLayout,
        folder: &Path,
        cited: &[String],
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Bibliography {
        let mut entries = HashMap::new();
        for name in &document.meta.bibliography {
            let place = Place::File { name: name.clone(), line: None };
            if !name.to_lowercase().ends_with(".bib") {
                let message = format!(
                    "The bibliography {name} is not a BibTeX file: the Word export reads only \
                 BibTeX."
                );
                diagnostics.push(Diagnostic::warning("docx.bibliography", place, message));
                continue;
            }
            match std::fs::read_to_string(folder.join(name)) {
                Ok(text) => {
                    let file = BibFile::parse(&text);
                    entries.extend(file.entries().map(|entry| (entry.key.clone(), entry.clone())));
                }
                Err(error) => {
                    let message =
                        format!("Could not read the bibliography {name}: {}.", decker_disk::why(name, &error));
                    diagnostics.push(Diagnostic::warning("docx.bibliography", place, message));
                }
            }
        }
        let style = decker_science::csl::nearest_style(&layout.citation_style, folder);
        let bookmarks =
            cited.iter().enumerate().map(|(rank, key)| (key.clone(), bookmark_name("_Cite", key, rank + 1))).collect();
        Bibliography {
            entries,
            cited: cited.to_vec(),
            bookmarks,
            author_year: AUTHOR_YEAR.contains(&style.as_str()),
            listed: false,
        }
    }

    /// Whether the document cites an entry of its bibliography.
    pub(super) fn any(&self) -> bool {
        self.cited.iter().any(|key| self.entries.contains_key(key))
    }

    /// The number of a work in a numbered style: its rank among the entries cited.
    fn number(&self, key: &str) -> usize {
        self.cited.iter().position(|cited| cited == key).map_or(0, |rank| rank + 1)
    }

    /// "Knuth", "Knuth and Lamport", "Knuth et al.": the authors of a work as a citation
    /// names them.
    fn authors(&self, key: &str) -> String {
        let Some(entry) = self.entries.get(key) else { return key.to_string() };
        let people = entry.get("author").or_else(|| entry.get("editor")).unwrap_or_default();
        let families: Vec<String> = split_people(people).iter().map(|person| family(person)).collect();
        match families.as_slice() {
            [] => key.to_string(),
            [one] => one.clone(),
            [one, two] => format!("{one} and {two}"),
            [one, ..] => format!("{one} et al."),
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
}

impl Writer<'_> {
    /// A citation, as text, each entry linked to its entry in the list.
    pub(super) fn citation(&mut self, citation: &Citation) -> String {
        let author_year = self.bibliography.author_year;
        let (open, close) = if author_year { ("(", ")") } else { ("[", "]") };
        let mut pieces = Vec::new();
        for item in &citation.items {
            if !self.bibliography.entries.contains_key(&item.key) {
                let message = format!(
                    "The entry {} is not in the bibliography: the citation key is written \
                 instead.",
                    item.key
                );
                self.warn("docx.citation", message);
            }
            let before = if item.prefix.is_empty() { String::new() } else { format!("{} ", item.prefix) };
            let after = if item.locator.is_empty() { String::new() } else { format!(", {}", item.locator) };
            let piece = match citation.form {
                // In the sentence: the authors, then the year or the number in brackets.
                CitationForm::Narrative => {
                    let label = if author_year {
                        self.bibliography.year(&item.key)
                    } else {
                        self.bibliography.number(&item.key).to_string()
                    };
                    let authors = self.bibliography.authors(&item.key);
                    let start = self.words(&format!("{authors} {open}{before}"));
                    let link = self.cited_link(item, &label);
                    format!("{start}{link}{}", self.words(&format!("{after}{close}")))
                }
                _ => {
                    let label = self.label(item, citation.form);
                    let start = self.words(&before);
                    let link = self.cited_link(item, &label);
                    format!("{start}{link}{}", self.words(&after))
                }
            };
            pieces.push(piece);
        }
        if citation.form == CitationForm::Narrative {
            return pieces.join(self.words("; ").as_str());
        }
        let separator = if author_year { "; " } else { ", " };
        let joined = pieces.join(self.words(separator).as_str());
        format!("{}{joined}{}", self.words(open), self.words(close))
    }

    /// What names an entry inside brackets: its number, or its authors and year (its year
    /// alone when the sentence names the authors).
    fn label(&self, item: &CitationItem, form: CitationForm) -> String {
        match (self.bibliography.author_year, form) {
            (false, _) => self.bibliography.number(&item.key).to_string(),
            (true, CitationForm::YearOnly) => self.bibliography.year(&item.key),
            (true, _) => format!("{}, {}", self.bibliography.authors(&item.key), self.bibliography.year(&item.key)),
        }
    }

    /// `label` linked to the entry of a work in the list; plain for an entry not there.
    fn cited_link(&mut self, item: &CitationItem, label: &str) -> String {
        if !self.bibliography.entries.contains_key(&item.key) {
            return self.words(&format!("?{}", item.key));
        }
        match self.bibliography.bookmarks.get(&item.key).cloned() {
            Some(bookmark) => self.link(&bookmark, label),
            None => self.words(label),
        }
    }

    /// The list of the entries cited, under its title: numbered in the order of their first
    /// citation, or sorted by author and year.
    pub(super) fn bibliography(&mut self) -> String {
        self.bibliography.listed = true;
        let mut keys: Vec<String> = self
            .bibliography
            .cited
            .iter()
            .filter(|key| self.bibliography.entries.contains_key(*key))
            .cloned()
            .collect();
        if keys.is_empty() {
            return String::new();
        }
        if self.bibliography.author_year {
            keys.sort_by_key(|key| (self.bibliography.authors(key).to_lowercase(), self.bibliography.year(key)));
        }
        // The title is a heading without a number, as in Typst's output.
        let properties = format!("{}<w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"0\"/></w:numPr>", style("Heading1"));
        let mut out = paragraph(&properties, &plain_run("", &self.layout.words.references));
        for key in keys {
            let Some(entry) = self.bibliography.entries.get(&key) else { continue };
            let mut content = String::new();
            if !self.bibliography.author_year {
                content.push_str(&plain_run("", &format!("[{}]", self.bibliography.number(&key))));
                content.push_str("<w:r><w:tab/></w:r>");
            }
            for (words, italic) in reference(entry) {
                content.push_str(&plain_run(if italic { "<w:i/>" } else { "" }, &words));
            }
            let bookmark = self.bibliography.bookmarks.get(&key).cloned().unwrap_or_default();
            let id = self.next_id();
            let marked = format!(
                "<w:bookmarkStart w:id=\"{id}\" w:name=\"{bookmark}\"/>{content}<w:bookmarkEnd w:id=\"{id}\"/>"
            );
            out.push_str(&paragraph(&style("Bibliography"), &marked));
        }
        out
    }
}

/// The people of a BibTeX list of names (`A and B and C`).
fn split_people(people: &str) -> Vec<String> {
    people.split(" and ").map(str::trim).filter(|person| !person.is_empty()).map(String::from).collect()
}

/// The family name of a person as BibTeX writes them: `Knuth, Donald` or `Donald Knuth`,
/// a braced name being one word.
fn family(person: &str) -> String {
    let family = match person.split_once(',') {
        Some((family, _)) => family.trim(),
        None if person.ends_with('}') => &person[person.rfind('{').unwrap_or(0)..],
        None => person.rsplit(' ').next().unwrap_or(person),
    };
    clean(family)
}

/// A person given name first: `Knuth, Donald E.` is `Donald E. Knuth`.
fn given_first(person: &str) -> String {
    match person.split_once(',') {
        Some((family, given)) => format!("{} {}", clean(given), clean(family)),
        None => clean(person),
    }
}

/// A BibTeX value as text: without braces, with the usual escapes of TeX undone.
fn clean(value: &str) -> String {
    let mut out = String::new();
    // `peekable` lets the loop look at the next character without taking it.
    let mut characters = value.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '{' | '}' => {}
            '~' => out.push('\u{a0}'),
            '-' if characters.peek() == Some(&'-') => {
                characters.next();
                if characters.peek() == Some(&'-') {
                    characters.next();
                    out.push('—');
                } else {
                    out.push('–');
                }
            }
            '\\' => match characters.peek() {
                Some(&next) if "&%$#_{}".contains(next) => {
                    out.push(next);
                    characters.next();
                }
                // An accent command (`\'e` or `\'{e}`): the accented letter when it is a common one.
                Some(&accent) if "'`^\"~".contains(accent) => {
                    characters.next();
                    let letter = characters.by_ref().find(|letter| *letter != '{');
                    if let Some(letter) = letter {
                        out.push(accented(accent, letter));
                    }
                }
                _ => {}
            },
            other => out.push(other),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A letter with the accent a BibTeX command names (`'` acute, `` ` `` grave, `^` circumflex, `"` diaeresis,
/// `~` tilde), for the letters of the Latin alphabets of Western Europe; other letters stay plain.
fn accented(accent: char, letter: char) -> char {
    // Each row: the plain letters, then the same letters with the accent, in the same order.
    let (plain, marked) = match accent {
        '\'' => ("aeiouyAEIOUYcnCN", "áéíóúýÁÉÍÓÚÝćńĆŃ"),
        '`' => ("aeiouAEIOU", "àèìòùÀÈÌÒÙ"),
        '^' => ("aeiouAEIOU", "âêîôûÂÊÎÔÛ"),
        '"' => ("aeiouyAEIOU", "äëïöüÿÄËÏÖÜ"),
        '~' => ("anoANO", "ãñõÃÑÕ"),
        _ => ("", ""),
    };
    plain.chars().position(|each| each == letter).and_then(|at| marked.chars().nth(at)).unwrap_or(letter)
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
        [first @ .., last] => out.push((format!("{} and {last}. ", first.join(", ")), false)),
    }
    let container = get("journal").or_else(|| get("booktitle")).or_else(|| get("series"));
    if let Some(title) = get("title") {
        // A book's title is the work, in italics; an article's is in its journal.
        out.push((format!("{title}. "), container.is_none()));
    }
    let mut details = Vec::new();
    if let Some(volume) = get("volume") {
        details.push(match get("number") {
            Some(number) => format!("{volume}({number})"),
            None => volume,
        });
    }
    details.extend(get("pages"));
    for field in ["publisher", "school", "institution", "address"] {
        details.extend(get(field));
    }
    details.extend(get("year").or_else(|| get("date")));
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

    #[test]
    fn names_and_values_are_read_as_bibtex_writes_them() {
        assert_eq!(family("Knuth, Donald E."), "Knuth");
        assert_eq!(family("Jan {van der Berg}"), "van der Berg");
        assert_eq!(given_first("Le Gall, Ana"), "Ana Le Gall");
        assert_eq!(clean("{T}he \\'{e}t\\'e -- 50\\% ---"), "The été – 50% —");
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

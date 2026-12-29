//! Citations and the list of entries cited, as text, for Word and PowerPoint.
//!
//! Neither has citation styles to hand a citation to, so the exports print them themselves. The library that applies
//! the style is the one Typst uses ([`decker_typeset::works`]): the numbers, the names and the list are those of the
//! PDF.
//!
//! What it can't print has a plain form of decker's: a citation of an entry that is in no bibliography, those of a
//! style that prints notes, an entry it can't read. They are by number (`[1, 3]`) for the numbered styles and by
//! author and year (`(Knuth, 1984)`) for the others. Only BibTeX bibliographies are read.

use std::collections::HashMap;
use std::path::Path;

use decker_doc::{Diagnostic, Place};
use decker_science::bib::{edition_words, plain, style_needs_words, BibEntry, BibSource};
use decker_science::BibFile;
use decker_text::{CharStyle, Citation, CitationForm, CitationItem};
use decker_typeset::{Citing, Printed, PrintedAs, Works, WorksStyle};

/// What the citations of a document are printed from.
pub(crate) struct Sources<'a> {
    /// The bibliography files of the document.
    pub(crate) files: &'a [String],
    /// The folder they are in, and the CSL file of its style.
    pub(crate) folder: &'a Path,
    /// The citation style: a name, or a CSL file.
    pub(crate) style: &'a str,
    /// The word between two authors.
    pub(crate) and: &'a str,
    /// The language of the document.
    pub(crate) language: &'a str,
    /// What the problems are reported under: `docx.bibliography`.
    pub(crate) code: &'static str,
}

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
    /// What the style prints; `None` when the library doesn't know it or can't read the bibliography.
    works: Option<Works>,
}

impl Bibliography {
    /// Reads the bibliographies of a document and prints its `citations`, given in the order they are read. A file
    /// that cannot be read is reported; its entries are then cited by their keys.
    pub(crate) fn read(sources: &Sources<'_>, citations: &[&Citation]) -> (Bibliography, Vec<Diagnostic>) {
        let Sources { files, folder, style, and, code, .. } = *sources;
        let mut cited: Vec<String> = Vec::new();
        for item in citations.iter().flat_map(|citation| &citation.items) {
            if !cited.contains(&item.key) {
                cited.push(item.key.clone());
            }
        }
        let mut diagnostics = Vec::new();
        let mut entries = HashMap::new();
        // The files as Typst is given them, one after the other.
        let (mut given, mut keys) = (String::new(), Default::default());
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
                    let mut source = BibSource::parse(&text);
                    source.for_typst(&mut keys);
                    given.push_str(&in_words(source, style).text());
                    given.push('\n');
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
        let nearest = decker_science::csl::nearest_style(style, folder);
        let author_year = decker_typeset::cites_by_author(&nearest).unwrap_or(false);
        let brackets = around.unwrap_or(if author_year { ('(', ')') } else { ('[', ']') });
        let words_inside = around.is_some();
        let and = and.to_string();
        let mut read = Bibliography { entries, cited, author_year, brackets, words_inside, and, works: None };
        if read.any() {
            read.works = read.printed(sources, &given, citations);
            diagnostics.extend(read.told(sources));
        }
        (read, diagnostics)
    }

    /// What the style prints of the `citations`; `bib` is the text of the bibliographies.
    fn printed(&mut self, sources: &Sources<'_>, bib: &str, citations: &[&Citation]) -> Option<Works> {
        let own = decker_science::csl::is_csl_file(sources.style)
            .then(|| crate::files::own_text(sources.folder, sources.style).unwrap_or_default());
        let style = own.as_deref().map_or(WorksStyle::Named(sources.style), WorksStyle::Csl);
        let authors = |key: &str| self.authors(key);
        let works =
            decker_typeset::works(&Citing { bib, style, language: sources.language, citations, authors: &authors })?;
        if !works.in_notes || self.author_year {
            // The entries in the order of the list: the numbers of a style that sorts it are those of the list.
            let rank = |key: &String| works.list.iter().position(|work| work.key == *key).unwrap_or(usize::MAX);
            self.cited.sort_by_key(rank);
        }
        Some(works)
    }

    /// What to say of a style whose citations are not those of the PDF.
    fn told(&self, sources: &Sources<'_>) -> Option<Diagnostic> {
        let message = match &self.works {
            Some(works) if works.in_notes => format!(
                "The style {} cites in notes at the foot of the page. This file has {} in brackets instead.",
                sources.style,
                if self.author_year { "the authors and the year" } else { "numbers" }
            ),
            Some(_) => return None,
            None => format!(
                "decker can't use the citation style {} here: this file has a plain form of the citations and of \
                 their list.",
                sources.style
            ),
        };
        Some(Diagnostic::note(sources.code, Place::Document, message))
    }

    /// The keys cited, in the order of the list for those in it.
    pub(crate) fn keys(&self) -> &[String] {
        &self.cited
    }

    /// The authors as the citations printed in a sentence name them, by key, where the style writes them its own way.
    pub(crate) fn named(&self, citations: &[&Citation]) -> Vec<(String, String)> {
        let narrative = citations.iter().filter(|citation| citation.form == CitationForm::Narrative);
        let mut out: Vec<(String, String)> = Vec::new();
        for piece in narrative.filter_map(|citation| self.works.as_ref()?.citation(citation)).flatten() {
            let names = piece.text.trim_end_matches(['(', '[']).trim_end();
            let Some(key) = piece.key.as_ref().filter(|_| piece.role == PrintedAs::Around) else { continue };
            let new = names.chars().any(char::is_alphabetic) && !out.iter().any(|(known, _)| known == key);
            if new && names != self.authors(key) {
                out.push((key.clone(), names.to_string()));
            }
        }
        out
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
        match self.works.as_ref().and_then(|works| works.citation(citation)) {
            Some(printed) if citation.form == CitationForm::Narrative => in_a_sentence(printed),
            Some(printed) => aside(printed),
            None => self.plain_citation(citation),
        }
    }

    /// A citation in decker's plain form.
    fn plain_citation(&self, citation: &Citation) -> Vec<Cited> {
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
                    style: CharStyle::default(),
                },
                None => Cited::words(open.to_string()),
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
            pieces.push(Cited::words(start));
            pieces.push(self.label(item, citation.form));
            pieces.push(Cited::words(end));
        }
        out.extend(pieces.into_iter().filter(|piece| !piece.text.is_empty()));
        if !is_narrative {
            out.push(Cited::words(close.to_string()));
        }
        out
    }

    /// What names an entry inside brackets: its number, or its authors and year (its year alone when the
    /// sentence names the authors); its key after a question mark when it is in no bibliography.
    fn label(&self, item: &CitationItem, form: CitationForm) -> Cited {
        let key = &item.key;
        if !self.entries.contains_key(key) {
            return Cited::words(format!("?{key}"));
        }
        let text = match (self.author_year, form) {
            (false, _) => self.number(key).to_string(),
            (true, CitationForm::YearOnly | CitationForm::Narrative) => self.year(key),
            (true, _) => format!("{}, {}", self.authors(key), self.year(key)),
        };
        Cited { text, key: Some(key.clone()), style: CharStyle::default() }
    }

    /// The keys a citation names that are in no bibliography.
    pub(crate) fn unknown<'c>(&self, citation: &'c Citation) -> Vec<&'c str> {
        let keys = citation.items.iter().map(|item| item.key.as_str());
        keys.filter(|key| !self.entries.contains_key(*key)).collect()
    }

    /// The list of the entries cited, in its order: by number, or sorted by author and year.
    pub(crate) fn list(&self) -> Vec<Listed> {
        let works = self.works.as_ref().filter(|works| !works.in_notes || self.author_year);
        let printed: Vec<Listed> = works.into_iter().flat_map(|works| &works.list).map(Listed::of).collect();
        // Those the library can't read, after the others.
        let left = |key: &&String| !printed.iter().any(|entry| entry.key == **key);
        let mut keys: Vec<&String> =
            self.cited.iter().filter(|key| self.entries.contains_key(*key)).filter(left).collect();
        if self.author_year {
            keys.sort_by_key(|key| (self.authors(key).to_lowercase(), self.year(key)));
        }
        let listed = |key: &String| {
            let entry = self.entries.get(key)?;
            let number = (!self.author_year).then(|| (format!("[{}]", self.number(key)), CharStyle::default()));
            let styled = |(text, italic)| (text, CharStyle { italic, ..CharStyle::default() });
            let pieces = reference(entry).into_iter().map(styled).collect();
            Some(Listed { key: key.clone(), mark: number.into_iter().collect(), pieces })
        };
        let others: Vec<Listed> = keys.into_iter().filter_map(listed).collect();
        printed.into_iter().chain(others).collect()
    }
}

/// A piece of a printed citation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Cited {
    /// Its characters.
    pub(crate) text: String,
    /// The key of the entry it names or belongs to, for a link; `None` for the words around.
    pub(crate) key: Option<String>,
    /// Its look.
    pub(crate) style: CharStyle,
}

impl Cited {
    /// Words around, in the look of the text.
    fn words(text: String) -> Cited {
        Cited { text, key: None, style: CharStyle::default() }
    }
}

/// The entries of a `.bib` with, in the styles that leave them out, the university of a thesis and the edition of a
/// book where they are printed, as in the PDF.
fn in_words(source: BibSource, style: &str) -> BibSource {
    if !style_needs_words(style) {
        return source;
    }
    let mended = BibSource::parse(&decker_typeset::readable_bib(&source.text()).text);
    mended.in_words().unwrap_or(source)
}

/// The pieces of a citation aside from the sentence. The import of the Word file (`from_docx/citations.rs`) knows
/// what belongs to it by its links: what is between two entries leads to the second, words before a citation
/// (`see [`) to the first, a place after the bracket (` (p. 3)`) to its own.
fn aside(printed: &[Printed]) -> Vec<Cited> {
    let is_label = |piece: &Printed| piece.role == PrintedAs::Label;
    let mut out: Vec<Cited> = Vec::new();
    let mut rest = printed;
    let mut after_label = false;
    while !rest.is_empty() {
        let end = rest.iter().position(is_label).unwrap_or(rest.len());
        let (around, from) = rest.split_at(end);
        let next = from.first().and_then(|label| label.key.clone());
        match (after_label, next) {
            (false, next) => out.extend(opening(around, next)),
            (true, next) => between(around, next, &mut out),
        }
        let Some((label, after)) = from.split_first() else { break };
        out.push(Cited { text: label.text.clone(), key: label.key.clone(), style: label.style.clone() });
        after_label = true;
        rest = after;
    }
    out
}

/// What is before the first entry `next`: its bracket, words inside it, or words before it.
fn opening(around: &[Printed], next: Option<String>) -> Vec<Cited> {
    let has_words = |piece: &Printed| !piece.text.trim_matches(['(', '[', ' ', '\u{a0}']).is_empty();
    let one = |piece: &Printed| Cited { text: piece.text.clone(), key: None, style: piece.style.clone() };
    if around.first().is_some_and(has_words) {
        let text = around.iter().map(|piece| piece.text.as_str()).collect();
        vec![Cited { text, key: next, style: CharStyle::default() }]
    } else {
        around.iter().map(one).collect()
    }
}

/// What is after an entry: its place, the bracket that closes, and what leads to the entry `next`.
fn between(around: &[Printed], next: Option<String>, out: &mut Vec<Cited>) {
    let place = around.iter().position(|piece| piece.role == PrintedAs::Place).map_or(0, |at| at + 1);
    let (own, joiner) = around.split_at(place);
    for piece in own {
        // ` (p. 3)`, after the bracket.
        let key = piece.key.clone().filter(|_| piece.text.starts_with(" ("));
        out.push(Cited { text: piece.text.clone(), key, style: piece.style.clone() });
    }
    if let Some(first) = joiner.first() {
        let text = joiner.iter().map(|piece| piece.text.as_str()).collect();
        out.push(Cited { text, key: next, style: first.style.clone() });
    }
}

/// The pieces of a citation that is part of the sentence: `Roe [`, its number or its year, `, p. 3]`. The names
/// before a raised number, which has no bracket, are a link too, by which the import knows them.
fn in_a_sentence(printed: &[Printed]) -> Vec<Cited> {
    let mut out: Vec<Cited> = Vec::new();
    let mut entry: Option<&String> = None;
    for piece in printed {
        let is_linked =
            piece.role == PrintedAs::Label || piece.text.ends_with('\u{a0}') || piece.text.starts_with(" (");
        let key = piece.key.clone().filter(|_| is_linked);
        let belongs = piece.key.as_ref().is_some_and(|key| Some(key) == entry);
        match out.last_mut() {
            // What ends an entry is one piece, and what starts the next another.
            Some(last) if last.key.is_none() && key.is_none() && (belongs || !last.text.ends_with([')', ']'])) => {
                last.text.push_str(&piece.text);
            }
            _ => out.push(Cited { text: piece.text.clone(), key, style: piece.style.clone() }),
        }
        if piece.role == PrintedAs::Label {
            entry = piece.key.as_ref();
        }
    }
    out
}

/// An entry in the list of those cited.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Listed {
    /// Its key.
    pub(crate) key: String,
    /// What stands before it, `[1]`; empty in a style without numbers.
    pub(crate) mark: Vec<(String, CharStyle)>,
    /// Its text, in pieces with their look.
    pub(crate) pieces: Vec<(String, CharStyle)>,
}

impl Listed {
    /// An entry the library printed.
    fn of(work: &decker_typeset::PrintedWork) -> Listed {
        // The address of an entry may come from anybody: it's a link when it's one of the web.
        let web = |link: &String| link.starts_with("https://") || link.starts_with("http://");
        let look = |style: &CharStyle| CharStyle { link: style.link.clone().filter(web), ..style.clone() };
        let styled = |pieces: &[Printed]| pieces.iter().map(|one| (one.text.clone(), look(&one.style))).collect();
        Listed { key: work.key.clone(), mark: styled(&work.mark), pieces: styled(&work.pieces) }
    }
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

    /// One entry of a citation.
    fn item(key: &str, prefix: &str, locator: &str) -> CitationItem {
        CitationItem { key: key.into(), prefix: prefix.into(), locator: locator.into() }
    }

    /// What the last of these citations prints, in a style, with a bibliography; and what was said of it.
    fn cited(bib: &str, style: &str, citations: &[Citation]) -> (Vec<Cited>, Vec<Diagnostic>) {
        let folder = tempfile::tempdir().expect("a folder");
        std::fs::write(folder.path().join("w.bib"), bib).expect("written");
        let sources = Sources {
            files: &["w.bib".into()],
            folder: folder.path(),
            style,
            and: "and",
            language: "en",
            code: "docx.x",
        };
        let all: Vec<&Citation> = citations.iter().collect();
        let (works, said) = Bibliography::read(&sources, &all);
        (works.citation(all[all.len() - 1]), said)
    }

    const TWO: &str = "@book{a, author={Stokes, G.}, title={W}, year={1847}}\n@book{a, title={Second}}\n\
                       @book{b, author={Airy, G. and Lamb, H.}, title={T}, year={1845}}";

    /// What a citation prints after one of `b`, in a style.
    fn printed(style: &str, form: CitationForm, items: Vec<CitationItem>) -> String {
        let first = Citation { items: vec![item("b", "", "")], form: CitationForm::Parenthetical };
        let (pieces, said) = cited(TWO, style, &[first, Citation { items, form }]);
        assert_eq!(said.len(), 1, "a key given twice: {said:?}");
        pieces.into_iter().map(|piece| piece.text).collect()
    }

    #[test]
    fn a_citation_of_an_unknown_entry_reads_as_its_style_says() {
        let all = || vec![item("a", "see", "p. 3"), item("b", "", ""), item("none", "", "")];
        let aside = CitationForm::Parenthetical;
        assert_eq!(printed("ieee", aside, all()), "see [2, p. 3, 1, ?none]");
        assert_eq!(printed("vancouver", aside, all()), "(see 2, p. 3, 1, ?none)");
        assert_eq!(printed("apa", aside, all()), "(see Stokes, 1847, p. 3; Airy and Lamb, 1845; ?none)");
        assert_eq!(
            printed("apa", CitationForm::Narrative, all()),
            "Stokes (see 1847, p. 3); Airy and Lamb (1845); none (?none)"
        );
    }

    #[test]
    fn a_citation_is_that_of_the_pages() {
        let two = || vec![item("a", "", "p. 3"), item("b", "", "")];
        let aside = CitationForm::Parenthetical;
        assert_eq!(printed("ieee", aside, two()), "[1], [2, p. 3]");
        assert_eq!(printed("apa", aside, two()), "(Airy & Lamb, 1845; Stokes, 1847, p. 3)");
        assert_eq!(printed("ieee", CitationForm::Narrative, two()), "Stokes [2, p. 3]; Airy and Lamb [1]");
        assert_eq!(printed("apa", CitationForm::Narrative, two()), "Airy and Lamb (1845); Stokes (1847, p. 3)");
        // A style with no place for the page has it after.
        assert_eq!(printed("nature", CitationForm::Narrative, two()), "Stokes\u{a0}2 (p. 3); Airy and Lamb\u{a0}1");
    }

    #[test]
    fn a_style_that_prints_notes_is_said_to() {
        let one = Citation { items: vec![item("b", "", "")], form: CitationForm::Parenthetical };
        let (pieces, said) = cited(&TWO.replace("@book{a, title={Second}}", ""), "chicago-notes", &[one]);
        assert_eq!(pieces.iter().map(|piece| piece.text.as_str()).collect::<String>(), "(Airy and Lamb, 1845)");
        assert!(said[0].message.contains("in notes"), "{said:?}");
    }

    #[test]
    fn what_is_around_an_entry_leads_to_it() {
        let bib =
            "@book{a, author={Doe, J.}, title={A}, year={1999}}\n@book{b, author={Doe, J.}, title={B}, year={1999}}";
        let pieces = |style: &str| {
            let items = vec![item("a", "see", ""), item("b", "also", "")];
            let (pieces, _) = cited(bib, style, &[Citation { items, form: CitationForm::Parenthetical }]);
            let piece =
                |one: Cited| format!("{}{}", one.key.map(|key| format!("{key}:")).unwrap_or_default(), one.text);
            pieces.into_iter().map(piece).collect::<Vec<_>>()
        };
        assert_eq!(pieces("ieee"), ["a:see [", "a:1", "b:], also [", "b:2", "]"]);
        assert_eq!(pieces("apa"), ["(", "see ", "a:Doe, 1999a", "b:; also ", "b:Doe, 1999b", ")"]);
        assert_eq!(pieces("nature"), ["a:see ", "a:1", "b:, also ", "b:2"]);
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

//! The title block: the title, the authors and their institutions, the date, the
//! abstract and the keywords.
//!
//! decker's export gives each a paragraph style (`Title`, `Author`, `Affiliation`,
//! `Date`, `Abstract`), and writes them as [`crate::docx`]'s `title.rs` says: the names
//! of the authors set apart by commas, each followed by the numbers of its institutions
//! raised; each institution after its number raised; the address to write to after a
//! raised `*`; the abstract after "Abstract. " in bold, the keywords after
//! "Keywords: ". A co-author's file has the same, or "Abstract" as a heading, or
//! "Abstract." and "Keywords:" typed at the start of a paragraph, before the first
//! heading.

use decker_doc::Author;
use decker_text::{InlineKind, Script, Text};

use super::inline::Line;
use super::styles::Role;
use super::{text, Importer};

/// The words that start an abstract, in English, besides the document's language's.
const ABSTRACT_WORDS: [&str; 3] = ["abstract", "summary", "résumé"];

/// The words that start the keywords.
const KEYWORD_WORDS: [&str; 4] = ["keywords", "key words", "index terms", "mots-clés"];

/// A text without the words that decker prints at its start; `None` when it does not start with them.
pub(super) fn without_start(text: &Text, words: &str) -> Option<Text> {
    // The space before a French colon may be read as an ordinary one: one character for the other.
    let plain = |words: &str| words.replace('\u{a0}', " ");
    let start = plain(words.trim_end());
    plain(&text.to_plain()).starts_with(&start).then(|| text.slice(start.chars().count()..text.len()).ok())?
}

impl Importer<'_> {
    /// Reads a paragraph of the title block into the document's metadata: `false` when
    /// the paragraph is not one.
    pub(super) fn front(&mut self, role: &Role, line: &Line) -> bool {
        match role {
            Role::Title => {
                let title = text::trimmed(line.text());
                if self.document.meta.title.is_empty() {
                    self.document.meta.title = title;
                } else {
                    self.document.meta.title.append(Text::plain(" "));
                    self.document.meta.title.append(title);
                }
            }
            Role::Subtitle => {
                self.document.meta.title.append(Text::plain(": "));
                self.document.meta.title.append(text::trimmed(line.text()));
            }
            Role::Author => self.authors(line),
            Role::Affiliation => self.affiliation(line),
            Role::Date => self.document.meta.date = line.plain(),
            Role::AbstractTitle => self.in_abstract = true,
            Role::Abstract => {
                if !self.keywords(line) {
                    let summary = self.without_word(line, &ABSTRACT_WORDS).unwrap_or_else(|| line.text());
                    self.summary(summary);
                }
            }
            // The subject line of a letter that decker wrote, which is the title of the document.
            Role::Own(name) if name == "Subject" => {
                let subject = &decker_layout::words(&self.document.meta.language).letter.subject;
                let Some(title) = without_start(&line.text(), subject) else { return false };
                self.document.meta.title = text::trimmed(title);
                if let Some(letter) = decker_layout::newest_base("Letter") {
                    self.document.layout = letter.clone();
                }
            }
            Role::Normal if !self.headings_seen => return self.typed_front(line),
            Role::Normal if self.in_abstract => self.summary(line.text()),
            _ => return false,
        }
        true
    }

    /// A paragraph before the first heading that starts with "Abstract." or
    /// "Keywords:".
    fn typed_front(&mut self, line: &Line) -> bool {
        if self.bold_heading(line).is_some() {
            return false;
        }
        if self.keywords(line) {
            return true;
        }
        // "Abstract" alone, as a title over the abstract.
        if self.abstract_heading(&line.plain()) {
            self.in_abstract = true;
            return true;
        }
        if let Some(summary) = self.without_word(line, &ABSTRACT_WORDS) {
            self.summary(summary);
            self.in_abstract = true;
            return true;
        }
        if self.in_abstract {
            self.summary(line.text());
            return true;
        }
        false
    }

    /// Whether a heading's title is "Abstract": its paragraphs are the abstract.
    pub(super) fn abstract_heading(&self, title: &str) -> bool {
        let title = title.trim().trim_end_matches(['.', ':']).to_lowercase();
        let own = decker_layout::words(&self.document.meta.language).summary.to_lowercase();
        title == own || ABSTRACT_WORDS.contains(&title.as_str())
    }

    /// Adds a paragraph to the abstract.
    fn summary(&mut self, more: Text) {
        let more = text::trimmed(more);
        if more.is_empty() {
            return;
        }
        let summary = &mut self.document.meta.summary;
        if !summary.is_empty() {
            summary.append(Text::plain(" "));
        }
        summary.append(more);
    }

    /// Reads the keywords of a paragraph that starts with "Keywords:": `false` when it
    /// does not.
    fn keywords(&mut self, line: &Line) -> bool {
        let Some(rest) = self.without_word(line, &KEYWORD_WORDS) else { return false };
        let words = rest.to_plain();
        let found = words.split([',', ';']).map(|word| word.trim().trim_end_matches('.').trim());
        self.document.meta.keywords.extend(found.filter(|word| !word.is_empty()).map(str::to_string));
        true
    }

    /// The text of a paragraph after a word that starts it ("Abstract." or
    /// "Keywords:"), in the document's language or among `words`; `None` when it does
    /// not start with one.
    fn without_word(&self, line: &Line, words: &[&str]) -> Option<Text> {
        let own = decker_layout::words(&self.document.meta.language);
        let own = if words == ABSTRACT_WORDS { own.summary.to_lowercase() } else { own.keywords.to_lowercase() };
        let text = line.text();
        let plain = text.to_plain();
        let lower = plain.trim_start().to_lowercase();
        let lead = plain.len() - plain.trim_start().len();
        let word = std::iter::once(own.as_str()).chain(words.iter().copied()).find(|word| {
            lower.starts_with(word) && lower[word.len()..].trim_start().starts_with(['.', ':', '—', '–'])
        })?;
        // The word and its stop, in characters.
        let rest = &lower[word.len()..];
        let stop = rest.len() - rest.trim_start().len() + 1;
        let places = plain[..lead].chars().count() + lower[..word.len()].chars().count() + stop;
        text::cut_head(&text, |_| Some(places))
    }

    /// The names of the authors, each with the numbers of its institutions raised.
    fn authors(&mut self, line: &Line) {
        let mut name = String::new();
        let mut marks = String::new();
        let mut authors: Vec<(String, String)> = Vec::new();
        for inline in &line.inlines {
            let InlineKind::Run(run) = &inline.kind else { continue };
            if run.style.script == Script::Superscript {
                marks.push_str(&run.text);
                continue;
            }
            for (rank, piece) in run.text.split([',', ';', '&']).enumerate() {
                if rank > 0 || (!marks.is_empty() && !piece.trim().is_empty()) {
                    authors.push((std::mem::take(&mut name), std::mem::take(&mut marks)));
                }
                name.push_str(piece);
            }
        }
        authors.push((name, marks));
        for (name, marks) in authors {
            let names = name.split(" and ").map(str::trim).filter(|name| !name.is_empty()).collect::<Vec<_>>();
            for (rank, name) in names.iter().enumerate() {
                let mut author = Author { name: (*name).to_string(), ..Author::default() };
                if rank + 1 == names.len() {
                    for mark in marks.split(',').map(str::trim) {
                        match mark.parse::<usize>() {
                            Ok(number) if number > 0 => author.affiliations.push(number - 1),
                            _ if mark.contains('*') => author.corresponding = true,
                            _ => {}
                        }
                    }
                }
                self.document.meta.authors.push(author);
            }
        }
    }

    /// An institution after its number, or the address to write to after `*`.
    fn affiliation(&mut self, line: &Line) {
        let mut mark = String::new();
        let mut words = String::new();
        for inline in &line.inlines {
            match &inline.kind {
                InlineKind::Run(run) if run.style.script == Script::Superscript && words.trim().is_empty() => {
                    mark.push_str(&run.text);
                }
                InlineKind::Run(run) => words.push_str(&run.text),
                _ => {}
            }
        }
        let words = words.trim().to_string();
        let meta = &mut self.document.meta;
        if mark.trim() == "*" || (mark.is_empty() && words.contains('@') && !words.contains(' ')) {
            let author = meta.authors.iter_mut().find(|author| author.corresponding && author.email.is_empty());
            if let Some(author) = author {
                author.email = words;
                return;
            }
        }
        if !words.is_empty() {
            meta.affiliations.push(words);
        }
    }

    /// Gives the one institution to the authors when no number said whose it is.
    pub(super) fn one_affiliation(&mut self) {
        let meta = &mut self.document.meta;
        if meta.affiliations.len() == 1 && meta.authors.iter().all(|author| author.affiliations.is_empty()) {
            for author in &mut meta.authors {
                author.affiliations.push(0);
            }
        }
    }
}

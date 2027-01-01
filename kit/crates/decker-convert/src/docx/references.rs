//! Cross-references, acronyms and index marks.
//!
//! A cross-reference is written the way Word writes its own: the target has a bookmark
//! (around "Figure 2" in its caption, around the number of an equation, around the title
//! of a section), and the reference is a `REF` field to that bookmark, whose result is the
//! text [`decker_doc::numbers`] worked out. Word shows that text, and computes it again when the
//! reader updates the fields, so a figure added in Word renumbers the references to the
//! others. A reference to a panel ("Figure 2b"), which Word cannot compute, and a reference
//! to the number alone are links to the bookmark, with the text as it is.

use decker_doc::{Counted, Said};
use decker_text::{Acronym, AcronymForm, CharStyle, Reference, ReferenceForm};

use super::markup::xml;
use super::Writer;

/// A space that does not break, between a word and its number.
const NO_BREAK: char = '\u{a0}';

/// The switch that has Word keep small letters when it computes a field again. It would change the letters of the
/// number too: a number with a capital, `A.1` or `II`, goes without it.
fn lower(number: &str) -> &'static str {
    if number.chars().any(char::is_uppercase) {
        ""
    } else {
        "\\* Lower "
    }
}

impl Writer<'_> {
    /// A cross-reference; `how` is how its sentence says it, when that is not by the word of the thing as it is.
    pub(super) fn reference(&mut self, reference: &Reference, how: Option<&Said>) -> String {
        let in_sentence = |word: &str| how.map_or_else(|| word.to_string(), |how| how.word(word));
        let found = self.numbers.labels.get(&reference.label).cloned();
        let bookmark = self.bookmarks.get(&reference.label).cloned();
        let (Some(target), Some(bookmark)) = (found, bookmark) else {
            let message = format!("The cross-reference to {} has no target: nothing has this label.", reference.label);
            self.warn("docx.reference", message);
            return self.words(&format!("??{}", reference.label));
        };
        let number = target.number;
        // Said in the language of the sentence. A figure or a table is said as at its caption, where Word finds the word again.
        let language = self.atom_language.clone().or_else(|| self.block_language.clone());
        let layout = self.layout.in_language(language.as_deref().unwrap_or(&self.document.meta.language));
        let said = in_sentence(number.word_in(&layout));
        match reference.form {
            ReferenceForm::Page => {
                self.update_fields = true;
                let result = self.words("?");
                self.field(&format!("PAGEREF {bookmark} \\h"), &result)
            }
            ReferenceForm::Number => self.link(&bookmark, &number.text),
            ReferenceForm::Parens => self.link(&bookmark, &format!("({})", number.text)),
            ReferenceForm::Full => match number.kind {
                Counted::Panel => {
                    self.link(&bookmark, &format!("{}{NO_BREAK}{}", in_sentence(&number.word), number.text))
                }
                Counted::Figure | Counted::Table | Counted::Code | Counted::Theorem => {
                    // The bookmark holds the word and the number, as Word's own captions do.
                    let article = self.words(how.map_or("", |how| how.article));
                    let is_lower = how.is_some_and(|how| how.is_lower);
                    let word = if is_lower { number.word.to_lowercase() } else { number.word.clone() };
                    let case = if is_lower { lower(&number.text) } else { "" };
                    let result = self.words(&format!("{word} {}", number.text));
                    // `CHARFORMAT` gives the result the style of the reference, not that of the caption,
                    // which may be in capitals.
                    let field = self.field(&format!("REF {bookmark} \\h {case}\\* CHARFORMAT"), &result);
                    format!("{article}{field}")
                }
                Counted::Equation => {
                    let word = self.words(&format!("{said}{NO_BREAK}("));
                    let result = self.words(&number.text);
                    let field = self.field(&format!("REF {bookmark} \\h"), &result);
                    format!("{word}{field}{}", self.words(")"))
                }
                Counted::Section | Counted::Chapter | Counted::Appendix if number.text.is_empty() => {
                    // A heading without a number is named by its title, which its bookmark
                    // holds.
                    let title = self.heading_title(target.block);
                    let result = self.words(&title);
                    self.field(&format!("REF {bookmark} \\h"), &result)
                }
                Counted::Section | Counted::Chapter | Counted::Appendix => {
                    let case = if how.is_some_and(|how| how.is_lower) { lower(&number.text) } else { "" };
                    let word = format!("{said}{NO_BREAK}");
                    // The number of a chapter has the word in it (`numbering.rs`), and so does the field.
                    let (before, inside) =
                        if self.is_chapter(target.block) { ("", word.as_str()) } else { (word.as_str(), "") };
                    let before = self.words(before);
                    let result = self.words(&format!("{inside}{}", number.text));
                    // `\r` asks for the number of the paragraph the bookmark is in.
                    format!("{before}{}", self.field(&format!("REF {bookmark} \\r \\h {case}"), &result))
                }
            },
        }
    }

    /// A link inside the document, to a bookmark, showing `words`.
    pub(super) fn link(&mut self, bookmark: &str, words: &str) -> String {
        self.link_styled(bookmark, words, &CharStyle::default())
    }

    /// As [`Writer::link`], for words in a look of their own.
    pub(super) fn link_styled(&mut self, bookmark: &str, words: &str, look: &CharStyle) -> String {
        let runs = self.styled(words, look);
        format!("<w:hyperlink w:anchor=\"{}\" w:history=\"1\">{runs}</w:hyperlink>", xml(bookmark))
    }

    /// Whether a heading prints its word before its number: "Chapter 1", "Appendix A".
    fn is_chapter(&self, block: decker_doc::BlockId) -> bool {
        let first = matches!(self.document.block(block).map(|block| &block.kind),
            Some(decker_doc::BlockKind::Heading(heading)) if heading.level <= 1);
        first && self.layout.headings.chapters
    }

    /// The title of a heading, as plain text.
    fn heading_title(&self, block: decker_doc::BlockId) -> String {
        match self.document.block(block).map(|block| &block.kind) {
            Some(decker_doc::BlockKind::Heading(heading)) => crate::words::words(&heading.text),
            _ => String::new(),
        }
    }

    /// An acronym of the notations, in the form asked for: the long form with the short
    /// one in brackets at its first use, the short form after that.
    pub(super) fn acronym(&mut self, acronym: &Acronym) -> String {
        let place = self.atom_language.clone().or_else(|| self.block_language.clone());
        let document = self.document.meta.language.clone();
        let found = self.notations.and_then(|set| {
            let entry = set.acronyms.iter().find(|known| known.name == acronym.key)?;
            // The forms of the language of the place: a French passage prints French ones.
            let language = set.language_at(place.as_deref(), &document);
            let form = |text: &decker_science::notations::Translated| {
                set.text_in(text, language).map(|rendered| rendered.typst.clone())
            };
            Some((form(&entry.short).unwrap_or_default(), form(&entry.long).unwrap_or_default(), entry.abbreviation))
        });
        let Some((short, long, abbreviation)) = found else {
            let message = format!("The acronym {} is not in the notations: the name is written instead.", acronym.key);
            self.warn("docx.acronym", message);
            return self.words(&acronym.key);
        };
        let first = !abbreviation && !long.is_empty() && self.expanded.insert(acronym.key.clone());
        let shown = match acronym.form {
            AcronymForm::Short => short,
            AcronymForm::Long => long,
            AcronymForm::Auto if first => format!("{long} ({short})"),
            AcronymForm::Auto => short,
            AcronymForm::Plural if first => format!("{long}s ({short}s)"),
            AcronymForm::Plural => format!("{short}s"),
        };
        self.words(&shown)
    }

    /// An index mark: an `XE` field, which shows nothing and puts its entry in the index
    /// Word makes. The levels of the entry are set apart by `:`.
    pub(super) fn index_mark(&mut self, entry: &[String]) -> String {
        let quoted: Vec<String> = entry.iter().map(|level| level.replace('"', "'").replace(':', "\\:")).collect();
        self.field(&format!("XE \"{}\"", quoted.join(":")), "")
    }
}

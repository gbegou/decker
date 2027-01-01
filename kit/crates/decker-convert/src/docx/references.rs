//! Cross-references, acronyms and index marks.
//!
//! A cross-reference is written the way Word writes its own: the target has a bookmark
//! (around "Figure 2" in its caption, around the number of an equation, around the title
//! of a section), and the reference is a `REF` field to that bookmark, whose result is the
//! text [`decker_doc::numbers`] worked out. Word shows that text, and computes it again when the
//! reader updates the fields, so a figure added in Word renumbers the references to the
//! others. A reference that says another word ("Fig. 2") has it as text, before a field for the number, which has a
//! bookmark of its own inside the first. A reference to a panel ("Figure 2b"), which Word cannot compute, is a link to
//! the bookmark, with the text as it is.

use decker_doc::{Piece, Says, Target};
use decker_layout::Counted;
use decker_text::{Acronym, AcronymForm, CharStyle};

use super::markup::{number_bookmark, xml};
use super::Writer;

/// A space that does not break, between a word and its number.
const NO_BREAK: char = '\u{a0}';

/// The switch that has Word keep small letters when it computes a field again. It would change the letters of the
/// number too: a number with a capital, `A.1` or `II`, goes without it.
fn lower(number: &str) -> &'static str {
    if number.chars().any(char::is_uppercase) {
        ""
    } else {
        " \\* Lower"
    }
}

impl Writer<'_> {
    /// A cross-reference, as the pieces its sentence says it with.
    pub(super) fn reference(&mut self, pieces: &[Piece]) -> String {
        let mut out = String::new();
        for piece in pieces {
            out.push_str(&match piece {
                Piece::Words(words) => self.words(words),
                Piece::Place { label, before, shown, after } => self.place(label, before, *shown, after),
            });
        }
        out
    }

    /// What a reference prints of one thing, between the words around it.
    fn place(&mut self, label: &str, before: &str, shown: Says, after: &str) -> String {
        let found = self.numbers.labels.get(label).cloned();
        let bookmark = self.bookmarks.get(label).cloned();
        let (Some(target), Some(bookmark)) = (found, bookmark) else {
            let message = format!("The cross-reference to {label} has no target: nothing has this label.");
            self.warn("docx.reference", message);
            return self.words(&format!("??{label}"));
        };
        let (instruction, before, result) = match shown {
            Says::Page => {
                self.update_fields = true;
                (format!("PAGEREF {bookmark} \\h"), before, String::from("?"))
            }
            // The bookmark of a heading holds its title.
            Says::Title => (format!("REF {bookmark} \\h"), before, self.heading_title(target.block)),
            Says::Number => match self.number_field(&target, &bookmark, before, after) {
                Some((instruction, inside)) => {
                    let (before, word) = before.split_at(before.len() - inside);
                    // The field finds the space of the caption, which is that of Word.
                    let space = if self.is_chapter(target.block) { "\u{a0}" } else { " " };
                    (instruction, before, format!("{}{}", word.replace(NO_BREAK, space), target.number.text))
                }
                None => return self.linked(&bookmark, &format!("{before}{}{after}", target.number.text)),
            },
        };
        // `\h` makes a link of a field.
        let instruction = if self.layout.references.links { instruction } else { instruction.replacen(" \\h", "", 1) };
        let (before, result, after) = (self.words(before), self.words(&result), self.words(after));
        format!("{before}{}{after}", self.field(&instruction, &result))
    }

    /// The field that computes the number of a thing again, and how many bytes of the words before it the field prints
    /// too; `None` when Word has no such field.
    fn number_field(&self, target: &Target, bookmark: &str, before: &str, after: &str) -> Option<(String, usize)> {
        let number = &target.number;
        // The word printed with the number where it stands, when the reference says it too: one field for both, as Word
        // makes them.
        let said = |word: &str| -> Option<(usize, bool)> {
            let length = word.len() + NO_BREAK.len_utf8();
            let own = before.get(before.len().checked_sub(length)?..)?.strip_suffix(NO_BREAK)?;
            let is_lower = own != word && own == word.to_lowercase();
            let is_whole = after.is_empty() && !word.is_empty() && (own == word || is_lower);
            is_whole.then_some((length, is_lower))
        };
        match number.kind {
            Counted::Panel => None,
            Counted::Figure | Counted::Table | Counted::Code | Counted::Theorem => {
                let (word, look) = self.look_of(target.block, &number.key);
                // `CHARFORMAT` gives the result the style of the reference, not that of the caption.
                match said(&word) {
                    _ if !look.number => None,
                    Some((length, false)) => Some((format!("REF {bookmark} \\h \\* CHARFORMAT"), length)),
                    // A word with a small letter is text before the number: LibreOffice does not know `\* Lower`.
                    _ => Some((format!("REF {} \\h \\* CHARFORMAT", number_bookmark(bookmark)), 0)),
                }
            }
            Counted::Equation => Some((format!("REF {bookmark} \\h"), 0)),
            // `\r` asks for the number of the paragraph the bookmark is in. That of a chapter has the word in it
            // (`numbering.rs`).
            _ if self.is_chapter(target.block) => said(&number.word).map(|(length, is_lower)| {
                let case = if is_lower { lower(&number.text) } else { "" };
                (format!("REF {bookmark} \\r \\h{case}"), length)
            }),
            _ => Some((format!("REF {bookmark} \\r \\h"), 0)),
        }
    }

    /// Words that lead to a bookmark, or nowhere when the layout wants no links.
    fn linked(&mut self, bookmark: &str, words: &str) -> String {
        if self.layout.references.links {
            self.link(bookmark, words)
        } else {
            self.words(words)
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

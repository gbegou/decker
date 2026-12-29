//! What a paragraph's start says it is: a heading's typed number ("2.1 Results"), a
//! theorem's head ("Lemma 3 (Fourier)."), a title set in bold as a heading.
//!
//! decker's export sets a theorem in the style `Theorem`, `Definition` or `Proof`, after
//! its head in bold: the word of its kind, its number (a `SEQ Theorem` field), its name
//! in brackets, a full stop. A proof's head is in italics: "Proof." or its name. A
//! co-author's file has the same heads typed in an ordinary paragraph, which are read
//! when they are in bold (italics for a proof) and their word is one of a kind of
//! theorem, in the document's language or in English.

use decker_doc::{BlockAttrs, BlockKind, Heading, Paragraph, Theorem};
use decker_text::{InlineKind, Text};
use roxmltree::Node;

use super::inline::Line;
use super::styles::Role;
use super::{lists, text, Container, Importer};

/// The longest a paragraph set in bold can be to be taken for a heading.
const LONGEST_HEADING: usize = 90;

/// A theorem's head read: its kind, its name, and how many places it takes.
struct Head {
    /// The kind: `lemma`.
    kind: String,
    /// The name in brackets, if any.
    name: String,
    /// The places of the head, to take off the text.
    places: usize,
}

impl Importer<'_> {
    /// A heading: its typed number taken off, its numbering, and whether the appendices
    /// start with it. A heading "Abstract" starts the abstract instead.
    pub(super) fn heading(
        &mut self,
        level: u8,
        text: Text,
        properties: Option<Node<'_, '_>>,
        attrs: BlockAttrs,
        bookmarks: Vec<String>,
    ) {
        let plain = text.to_plain();
        self.in_abstract = false;
        // A document that has its abstract may have a chapter of that name, in another language say.
        if !self.headings_seen && self.document.meta.summary.is_empty() && self.abstract_heading(&plain) {
            self.in_abstract = true;
            return;
        }
        self.headings_seen = true;
        let (text, typed) = match typed_number(&plain) {
            Some((places, _)) => (text::after(&text, places), true),
            None => (text, false),
        };
        let numbering = properties.and_then(|properties| super::package::child(properties, "numPr"));
        let numbering = numbering.and_then(super::styles::numbering);
        let unnumbered = lists::unnumbered(properties) && !typed;
        let lettered = numbering.as_ref().is_some_and(|(id, level)| {
            id == "1000" || self.numbering.format(id, *level).is_some_and(|format| format == "upperLetter")
        });
        let appendix = lettered && !self.appendix;
        self.appendix |= lettered;
        let heading = Heading { level: level.clamp(1, 6), text, numbered: !unnumbered, appendix, ..Heading::default() };
        self.push(attrs, BlockKind::Heading(heading), bookmarks);
    }

    /// A paragraph of no particular style: a heading set in bold, a theorem, a
    /// paragraph continuing a theorem, or a paragraph.
    pub(super) fn paragraph_or_theorem(&mut self, role: &Role, line: &Line, text: Text, attrs: BlockAttrs) {
        let bookmarks = line.bookmarks.clone();
        let style = match role {
            Role::Theorem(style) => Some(*style),
            _ => None,
        };
        if let Some(head) = self.theorem_head(line, style) {
            let mut body = text::trimmed(text::after(&text, head.places));
            if head.kind == "proof" {
                body = without_end_mark(body);
            }
            let theorem = Theorem { kind: head.kind, name: head.name, text: body, ..Theorem::default() };
            self.push(attrs, BlockKind::Theorem(theorem), bookmarks);
            return;
        }
        if matches!(style, Some(style) if self.container == Container::Theorem(style)) {
            let text = if self.container == Container::Theorem("Proof") { without_end_mark(text) } else { text };
            self.continued(text, attrs, bookmarks);
            return;
        }
        if *role == Role::Normal {
            if let Some(level) = self.bold_heading(line) {
                self.heading(level, text::unbolded(text), None, attrs, bookmarks);
                return;
            }
        }
        self.push(attrs, BlockKind::Paragraph(Paragraph { text }), bookmarks);
    }

    /// The head of a theorem at the start of a paragraph: in a theorem's style, or in
    /// bold (italics for a proof) in an ordinary paragraph.
    fn theorem_head(&self, line: &Line, style: Option<&'static str>) -> Option<Head> {
        let text = line.text();
        let plain = text.to_plain();
        let leading = plain.len() - plain.trim_start().len();
        let set_off = leading_set_off(line);
        if style.is_none() && set_off == 0 {
            return None;
        }
        if style == Some("Proof") {
            if set_off == 0 {
                return None;
            }
            // The head is in italics: "Proof." or the name of the proof.
            let head: String = plain.chars().take(set_off).collect();
            let name = head.trim().strip_suffix('.')?.trim().to_string();
            let word = self.theorem_word("proof");
            let name = if name.eq_ignore_ascii_case(&word) { String::new() } else { name };
            return Some(Head { kind: String::from("proof"), name, places: set_off });
        }
        let parsed = parse_head(&plain[leading..])?;
        let kind = self.theorem_kind(&parsed.0)?;
        if style.is_none() && parsed.2 > set_off + 1 {
            return None;
        }
        let places = plain[..leading].chars().count() + parsed.2;
        Some(Head { kind, name: parsed.1, places })
    }

    /// The word of a kind of theorem in the document's language.
    fn theorem_word(&self, kind: &str) -> String {
        decker_layout::words(&self.document.meta.language).theorem(kind)
    }

    /// The kind of theorem a word names, in the document's language or in English.
    fn theorem_kind(&self, word: &str) -> Option<String> {
        let word = word.to_lowercase();
        for language in [self.document.meta.language.as_str(), "en"] {
            let words = decker_layout::words(language);
            let found = words.theorems.iter().find(|(_, name)| name.to_lowercase() == word);
            if let Some((kind, _)) = found {
                return Some(kind.clone());
            }
        }
        None
    }

    /// The level of a paragraph set all in bold that reads as a heading: "2.1 Scope"
    /// (level 2), or a title such as "References" or "Acknowledgements" (level 1).
    pub(super) fn bold_heading(&self, line: &Line) -> Option<u8> {
        let plain = line.plain();
        let all_bold = line.inlines.iter().all(|inline| match &inline.kind {
            InlineKind::Run(run) => run.style.bold || run.text.trim().is_empty(),
            _ => false,
        });
        if !all_bold || plain.is_empty() || plain.chars().count() > LONGEST_HEADING || plain.ends_with('.') {
            return None;
        }
        if let Some((_, depth)) = typed_number(&plain) {
            return u8::try_from(depth).ok().map(|depth| depth.clamp(1, 6));
        }
        let lower = plain.to_lowercase();
        let titles = ["acknowledgements", "acknowledgments", "conclusion", "conclusions", "introduction"];
        (self.is_references_title(&plain) || titles.contains(&lower.as_str())).then_some(1)
    }
}

/// The places at the start of a paragraph set in bold or in italics, as a theorem's head
/// is.
fn leading_set_off(line: &Line) -> usize {
    let mut places = 0;
    for inline in &line.inlines {
        match &inline.kind {
            InlineKind::Run(run) if run.style.bold || run.style.italic => places += run.text.chars().count(),
            // The number of a theorem is a field whose result decker's export sets in bold.
            InlineKind::Run(run) if places > 0 && run.text.trim().chars().all(|c| c.is_ascii_digit()) => {
                places += run.text.chars().count();
            }
            _ => break,
        }
    }
    places
}

/// A theorem's head: "Lemma 3 (Fourier). " is the word, the name, and the number of
/// characters of the head with the space after it.
fn parse_head(plain: &str) -> Option<(String, String, usize)> {
    let characters: Vec<char> = plain.chars().collect();
    let word = characters.iter().take_while(|c| c.is_alphabetic()).count();
    if word == 0 {
        return None;
    }
    let mut at = word;
    let spaces = |from: usize| characters[from..].iter().take_while(|c| c.is_whitespace()).count();
    let gap = spaces(at);
    let number = characters[at + gap..].iter().take_while(|c| c.is_ascii_alphanumeric() || **c == '.').count();
    let number_text: String = characters[at + gap..at + gap + number].iter().collect();
    if gap > 0 && number > 0 && super::fields::is_number(number_text.trim_end_matches('.')) {
        at += gap + number;
    }
    let mut name = String::new();
    let gap = spaces(at);
    if characters.get(at + gap) == Some(&'(') {
        let close = characters[at + gap..].iter().position(|c| *c == ')')?;
        name = characters[at + gap + 1..at + gap + close].iter().collect();
        at += gap + close + 1;
    }
    // The number may have taken the full stop.
    let stopped = characters[..at].last() == Some(&'.');
    if !stopped {
        if characters.get(at) != Some(&'.') {
            return None;
        }
        at += 1;
    }
    let after = spaces(at);
    if after == 0 && at < characters.len() {
        return None;
    }
    Some((characters[..word].iter().collect(), name.trim().to_string(), at + after))
}

/// A number typed at the start of a title, "2.1 " or "3. ": its places with the space
/// after it, and its depth (2 for "2.1").
pub(super) fn typed_number(plain: &str) -> Option<(usize, usize)> {
    let characters: Vec<char> = plain.chars().collect();
    let number = characters.iter().take_while(|c| c.is_ascii_digit() || **c == '.').count();
    if number == 0 || !characters[0].is_ascii_digit() {
        return None;
    }
    let digits: String = characters[..number].iter().collect();
    let depth = digits.trim_end_matches('.').split('.').count();
    let spaces = characters[number..].iter().take_while(|c| c.is_whitespace()).count();
    let next = characters.get(number + spaces)?;
    // "2021 was hot" is not a heading's number: a title starts with a capital.
    (spaces > 0 && next.is_uppercase() && digits.len() <= 8 && !digits.trim_end_matches('.').contains(".."))
        .then_some((number + spaces, depth))
}

/// A proof's text without the mark that ends it ("∎", "□").
fn without_end_mark(text: Text) -> Text {
    let plain = text.to_plain();
    let trimmed = plain.trim_end().trim_end_matches(['∎', '□', '■']).trim_end();
    if trimmed.len() == plain.trim_end().len() {
        return text;
    }
    text::before(&text, trimmed.chars().count())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heads_are_read() {
        assert_eq!(parse_head("Lemma 3 (Fourier). Every wave."), Some(("Lemma".into(), "Fourier".into(), 19)));
        assert_eq!(parse_head("Definition 4. A wave."), Some(("Definition".into(), String::new(), 14)));
        assert_eq!(parse_head("Theorem holds."), None);
        assert_eq!(typed_number("2.1 Scope"), Some((4, 2)));
        assert_eq!(typed_number("1. Introduction"), Some((3, 1)));
        assert_eq!(typed_number("2021 was hot."), None);
        assert_eq!(without_end_mark(Text::plain("Clear.\u{a0}∎")).to_plain(), "Clear.");
    }
}

//! A citation in a text: what the style prints, and what it leaves out.
//!
//! Typst prints a citation as its CSL style says. Three things are missing from that:
//!
//! - **The words before** ("see"): Typst has no place for them. A style that puts its brackets around the
//!   whole citation has them inside, "(see Smith, 2022; also Doe, 1999)": the brackets are then written
//!   here, and those of Typst taken away. One that puts them around each entry, or has none, has them
//!   before: "see \[1, p. 3\], also \[2\]".
//! - **The place in the work** ("p. 3"), which many numbered styles have no place for, those of the
//!   American Physical Society, of Nature and of Elsevier among them: they drop it. It is then printed
//!   after, "\[1\] (p. 3)".
//! - **The authors in the sentence**, in a style of numbers or of notes: such a style names them only in
//!   its list, all of them with their initials, and this is what Typst prints. The short form of the other
//!   styles and of the Word export is written instead: "Smith et al. \[1\]".

use decker_science::bib::BibEntry;
use decker_text::{Citation, CitationForm, CitationItem};

use super::Writer;
use crate::formatted::{ways_of, Ways};
use crate::source::{Call, Content, Value};

impl Writer<'_> {
    /// Writes a citation, in two parts: the words before it, which are text like any other, and the
    /// citation itself, which is kept on one line. Typst prints entries cited side by side as one
    /// citation, so nothing is written between two entries unless one of them has words of its own.
    pub(super) fn citation(&mut self, citation: &Citation) -> (Content, Content) {
        let ways = ways_of(&self.layout.citation_style);
        let has_words = citation.items.iter().any(|item| !item.prefix.is_empty());
        if let (Some(brackets), true) = (ways.brackets, has_words && citation.form != CitationForm::Narrative) {
            return self.with_words_inside(citation, ways, brackets);
        }
        let (mut before, mut out) = (Content::new(), Content::new());
        // Whether what was written last ends an entry that the next cannot be grouped with.
        let mut apart = false;
        for (rank, item) in citation.items.iter().enumerate() {
            let known = self.is_known(&item.key);
            // In the sentence, and in brackets written here, each entry stands alone.
            let alone = known && (!item.prefix.is_empty() || !self.is_plain(citation.form, item, ways));
            if rank > 0 && (alone || apart) {
                out.text(if ways.by_author || citation.form == CitationForm::Narrative { "; " } else { ", " });
            }
            if !item.prefix.is_empty() {
                let words = if rank == 0 { &mut before } else { &mut out };
                words.text(&format!("{} ", item.prefix));
            }
            if known {
                self.cited = true;
                self.cite(citation.form, item, ways, &mut out);
            } else {
                out.value(Call::new("decker.missing").arg(item.key.as_str()));
            }
            apart = alone;
        }
        (before, out)
    }

    /// Whether an entry is in the bibliography.
    pub(super) fn is_known(&self, key: &str) -> bool {
        self.options.entries.contains(key) && !self.document.meta.bibliography.is_empty()
    }

    /// Writes a citation whose words are inside its brackets. Entries that follow each other without words are
    /// left together, for Typst to sort and to group as the style says. The bracket that opens and the first
    /// words are text like any other; what follows is kept on one line.
    fn with_words_inside(
        &mut self,
        citation: &Citation,
        ways: Ways,
        (open, close): (char, char),
    ) -> (Content, Content) {
        let (mut before, mut out) = (Content::new(), Content::new());
        before.text(&open.to_string());
        // The entries Typst is given together, not written yet.
        let mut together = Content::new();
        // Whether what is written ends an entry that the next cannot join.
        let mut apart = false;
        for (rank, item) in citation.items.iter().enumerate() {
            let known = self.is_known(&item.key);
            let year_alone = citation.form == CitationForm::YearOnly && ways.by_author;
            let has_place = !item.locator.is_empty();
            let alone = !known || year_alone || (has_place && !ways.has_locators);
            if alone || apart || !item.prefix.is_empty() {
                bare(&mut together, &mut out);
                if rank > 0 {
                    out.text(if ways.by_author { "; " } else { ", " });
                }
            }
            if !item.prefix.is_empty() {
                let words = if rank == 0 { &mut before } else { &mut out };
                words.text(&format!("{} ", item.prefix));
            }
            apart = alone;
            if !known {
                out.value(Call::new("decker.missing").arg(item.key.as_str()));
                continue;
            }
            self.cited = true;
            let mut cite = Call::new("cite").arg(Value::Label(item.key.clone()));
            if year_alone {
                // The style gives the bare year.
                out.value(cite.named("form", "year"));
            } else {
                if has_place && ways.has_locators {
                    let mut locator = Content::new();
                    locator.text(&guarded(&item.locator));
                    cite = cite.named("supplement", locator);
                }
                together.value(cite);
                if alone {
                    bare(&mut together, &mut out);
                }
            }
            if has_place && alone {
                out.text(&format!(", {}", item.locator));
            }
        }
        bare(&mut together, &mut out);
        out.text(&close.to_string());
        (before, out)
    }

    /// Whether Typst's own call prints all there is to say of an entry, brackets included.
    fn is_plain(&self, form: CitationForm, item: &CitationItem, ways: Ways) -> bool {
        let form_is = match form {
            CitationForm::Parenthetical => true,
            CitationForm::Narrative => ways.by_author || !self.options.authors.contains_key(&item.key),
            // A number has no year to print alone.
            CitationForm::YearOnly => !ways.by_author,
        };
        form_is && (item.locator.is_empty() || ways.has_locators)
    }

    /// Writes one entry of a citation.
    fn cite(&self, form: CitationForm, item: &CitationItem, ways: Ways, out: &mut Content) {
        let call = || Call::new("cite").arg(Value::Label(item.key.clone()));
        let year_alone = form == CitationForm::YearOnly && ways.by_author;
        if year_alone {
            // The style gives the bare year.
            let place = if item.locator.is_empty() { String::new() } else { format!(", {}", item.locator) };
            out.text("(");
            out.value(call().named("form", "year"));
            out.text(&format!("{place})"));
            return;
        }
        let mut cite = call();
        if form == CitationForm::Narrative {
            match self.options.authors.get(&item.key).filter(|_| !ways.by_author) {
                Some(entry) => out.text(&format!("{}\u{a0}", entry.named(&self.layout.words.and))),
                None => cite = cite.named("form", "prose"),
            }
        }
        let joined = form == CitationForm::Narrative
            && ways.ampersand
            && self.options.authors.get(&item.key).is_some_and(BibEntry::has_two_authors);
        let mut entry = |cite: Call| {
            let and = self.layout.words.and.as_str();
            out.value(if joined { Call::new("decker.joined-by").arg(and).arg(cite) } else { cite });
        };
        if item.locator.is_empty() {
            entry(cite);
        } else if ways.has_locators {
            let mut locator = Content::new();
            locator.text(&item.locator);
            entry(cite.named("supplement", locator));
        } else {
            out.value(cite);
            out.text(&format!(" ({})", item.locator));
        }
    }
}

/// Moves entries to `out`, without the brackets the style puts around them; nothing when there are none.
fn bare(together: &mut Content, out: &mut Content) {
    let cited = std::mem::take(together);
    if !cited.is_empty() {
        out.value(Call::new("decker.bare").arg(cited));
    }
}

/// A place in a work whose own brackets are not at its ends, where they would be taken for those of the style:
/// `p. 3 (top)`, with a sign that prints nothing after it.
fn guarded(locator: &str) -> String {
    let mut out = locator.to_string();
    if out.starts_with(['(', '[']) {
        out.insert(0, '\u{2060}');
    }
    if out.ends_with([')', ']']) {
        out.push('\u{2060}');
    }
    out
}

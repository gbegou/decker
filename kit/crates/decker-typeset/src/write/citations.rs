//! A citation in a text: what the style prints, and what it leaves out.
//!
//! Typst prints a citation as its CSL style says. Three things are missing from that:
//!
//! - **The words before** ("see"): Typst has no place for them. They are printed before the brackets,
//!   "see \[1, p. 3\]".
//! - **The place in the work** ("p. 3"), which many numbered styles have no place for, those of the
//!   American Physical Society, of Nature and of Elsevier among them: they drop it. It is then printed
//!   after, "\[1\] (p. 3)".
//! - **The authors in the sentence**, in a style of numbers or of notes: such a style names them only in
//!   its list, all of them with their initials, and this is what Typst prints. The short form of the other
//!   styles and of the Word export is written instead: "Smith et al. \[1\]".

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
        let (mut before, mut out) = (Content::new(), Content::new());
        // Whether what was written last ends an entry that the next cannot be grouped with.
        let mut apart = false;
        for (rank, item) in citation.items.iter().enumerate() {
            let known = self.options.entries.contains(&item.key) && !self.document.meta.bibliography.is_empty();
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
        if item.locator.is_empty() {
            out.value(cite);
        } else if ways.has_locators {
            let mut locator = Content::new();
            locator.text(&item.locator);
            out.value(cite.named("supplement", locator));
        } else {
            out.value(cite);
            out.text(&format!(" ({})", item.locator));
        }
    }
}

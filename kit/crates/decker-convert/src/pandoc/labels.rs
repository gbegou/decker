//! Labels, cross-references and headings of theorems, as pandoc-crossref has them.
//!
//! pandoc-crossref tells what a label is of by how it starts, and knows five kinds:
//!
//! | Of | In decker, for example | For pandoc-crossref |
//! |---|---|---|
//! | a figure, a panel | `fig:tank` | `fig:tank` |
//! | a table | `tab:runs` | `tbl:runs` |
//! | a formula, a listing, a heading | `eq:energy`, `lst:speed`, `sec:method` | the same |
//! | a theorem, an appendix, a heading without a number, what is counted apart | `thm:stokes` | nothing |
//!
//! A label that starts otherwise is written in its way. What it has nothing for is written here: a theorem gets
//! its heading, "Theorem 1 (Stokes).", and a reference to it is a link that shows its word and its number.

use std::collections::{BTreeMap, BTreeSet};

use decker_doc::{numbers, Block, Counted, Diagnostic, Document, Number, Numbers, Place, Theorem};
use decker_layout::{resolve, Words};
use decker_text::{
    CharStyle, Citation, CitationForm, CitationItem, Inline, InlineKind, Reference, ReferenceForm, Run, Text,
};

/// What the labels of a document stand for, and their names in the file.
pub(super) struct Labels {
    /// The numbers decker prints.
    numbers: Numbers,
    /// The words of the document's language: "Figure", "Theorem".
    pub(super) words: Words,
    /// The name in the file of each label.
    names: BTreeMap<String, String>,
    /// The title of each heading that has a label.
    titles: BTreeMap<String, String>,
}

impl Labels {
    /// The labels of a document.
    pub(super) fn of(document: &Document) -> Labels {
        let layout = resolve(&document.layout, &document.meta.language);
        let numbers = numbers(document, &layout);
        // In the order of the names, so that the file is the same at each export.
        let ordered: BTreeMap<&String, &Number> =
            numbers.labels.iter().map(|(label, target)| (label, &target.number)).collect();
        let mut taken = BTreeSet::new();
        let mut names = BTreeMap::new();
        // Those that keep their name take it first.
        for keeps in [true, false] {
            for (label, number) in &ordered {
                let wanted = named_for(number, label);
                if (wanted == **label) != keeps {
                    continue;
                }
                let mut name = wanted.clone();
                let mut rank = 2;
                while !taken.insert(name.clone()) {
                    name = format!("{wanted}-{rank}");
                    rank += 1;
                }
                names.insert((*label).clone(), name);
            }
        }
        let title = |block: &Block| {
            let decker_doc::BlockKind::Heading(heading) = &block.kind else { return None };
            Some((block.attrs.label.clone()?, crate::words::words(&heading.text)))
        };
        let titles = document.blocks().iter().filter_map(title).collect();
        Labels { numbers, words: layout.words.clone(), names, titles }
    }

    /// Whether a block is counted apart from the text.
    pub(super) fn is_apart(&self, block: &Block) -> bool {
        self.numbers.letters.get(block.id).is_some()
    }

    /// What to say of a document where parts counted apart cite or have notes: pandoc has no footnote with a mark of
    /// its own, and numbers the entries as they come.
    pub(super) fn counted_together(&self, document: &Document) -> Option<Diagnostic> {
        let has_note = |text: &Text| text.inlines().iter().any(|inline| matches!(inline.kind, InlineKind::Note(_)));
        let counts = |text: &Text| has_note(text) || !decker_doc::citations(text).is_empty();
        let texts = |block: &Block| block.kind.parts().iter().filter_map(|part| block.kind.text(part)).any(counts);
        let first = document.blocks().iter().find(|block| self.is_apart(block) && texts(block))?;
        let message = "pandoc numbers the footnotes and the citations of every part together: their numbers may \
                       differ from those in another edition.";
        Some(Diagnostic::note("pandoc.edition-numbers", Place::Block(first.id), message))
    }

    /// The name of a label in the file.
    pub(super) fn name(&self, label: &str) -> String {
        self.names.get(label).cloned().unwrap_or_else(|| label.to_string())
    }

    /// The file, with its references to a number alone as pandoc-crossref reads them, `[-@fig:tank]`. They are
    /// citations in the copy that is written (see [`Labels::reference`]), and decker puts one whose key looks like
    /// a label in a span.
    pub(super) fn numbers_alone(&self, mut markdown: String) -> String {
        for name in self.names.values().filter(|name| decker_text::kind_of_label(name).is_some()) {
            let in_span = format!("[[-@{name}]]{{.cite}}");
            if markdown.contains(&in_span) {
                markdown = markdown.replace(&in_span, &format!("[-@{name}]"));
            }
        }
        markdown
    }

    /// A cross-reference, with what could not be said of it.
    pub(super) fn reference(&self, reference: &Reference, place: &Place) -> (InlineKind, Option<Diagnostic>) {
        let label = self.name(&reference.label);
        let Some(target) = self.numbers.labels.get(&reference.label) else {
            // pandoc-crossref says itself that it leads nowhere.
            return (InlineKind::Reference(Reference { label, form: ReferenceForm::Full }), None);
        };
        let warning = (reference.form == ReferenceForm::Page).then(|| {
            let message = format!("Pandoc has no page numbers: the reference to the page of {label} gives its number.");
            Diagnostic::warning("pandoc.page", place.clone(), message)
        });
        let number = &target.number;
        let kind = match (number.kind, reference.form) {
            (kind, _)
                if number.apart || number.text.is_empty() || matches!(kind, Counted::Theorem | Counted::Appendix) =>
            {
                let words = match reference.form {
                    _ if number.text.is_empty() => self.titles.get(&reference.label).cloned().unwrap_or_default(),
                    ReferenceForm::Full => format!("{}\u{a0}{}", number.word, number.text),
                    ReferenceForm::Parens => format!("({})", number.text),
                    ReferenceForm::Number | ReferenceForm::Page => number.text.clone(),
                };
                // A formula counted apart has its number in it, and no label to go to.
                let has_place = !(number.apart && kind == Counted::Equation);
                let style = CharStyle { link: has_place.then(|| format!("#{label}")), ..CharStyle::default() };
                InlineKind::Run(Run { text: words, style })
            }
            (_, ReferenceForm::Full) => InlineKind::Reference(Reference { label, form: ReferenceForm::Full }),
            // `[-@fig:tank]`, the number alone, is written as a citation without its authors is.
            _ => InlineKind::Citation(Citation {
                items: vec![CitationItem { key: label, prefix: String::new(), locator: String::new() }],
                form: CitationForm::YearOnly,
            }),
        };
        (kind, warning)
    }

    /// The number of a block that is counted apart; `None` for any other.
    pub(super) fn apart(&self, block: &Block) -> Option<&Number> {
        self.numbers.blocks.get(&block.id).filter(|number| number.apart)
    }

    /// The heading of a theorem, "Theorem 1 (Stokes). ", in bold; that of a proof in italics.
    pub(super) fn theorem_heading(&self, block: &Block, theorem: &Theorem) -> Inline {
        let name = theorem.name.trim();
        if theorem.kind == "proof" {
            let word = if name.is_empty() { self.words.theorem("proof") } else { name.to_string() };
            return Inline::run(&format!("{word}."), CharStyle { italic: true, ..CharStyle::default() });
        }
        let number = |number: &Number| format!("{} {}", number.word, number.text);
        let mut words = self.numbers.blocks.get(&block.id).map_or_else(|| self.words.theorem(&theorem.kind), number);
        if !name.is_empty() {
            words.push_str(&format!(" ({name})"));
        }
        Inline::run(&format!("{words}."), CharStyle { bold: true, ..CharStyle::default() })
    }
}

/// How a label is named for pandoc-crossref to know what it is of.
fn named_for(number: &Number, label: &str) -> String {
    if number.apart {
        // One counted apart has its number written: pandoc-crossref is not to count it.
        return format!("apart-{}", label.replace(':', "-"));
    }
    let start = match number.kind {
        Counted::Figure | Counted::Panel => "fig:",
        Counted::Table => "tbl:",
        Counted::Code => "lst:",
        Counted::Equation => "eq:",
        Counted::Section | Counted::Chapter => "sec:",
        Counted::Theorem | Counted::Appendix => return label.to_string(),
    };
    if label.starts_with(start) {
        return label.to_string();
    }
    format!("{start}{}", label.split_once(':').map_or(label, |(_, name)| name))
}

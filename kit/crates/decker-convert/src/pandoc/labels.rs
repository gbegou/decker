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

use decker_doc::{numbers, Block, Diagnostic, Document, Number, Numbers, Piece, Place, Says, Theorem};
use decker_layout::{resolve, Counted, NameStyle, ResolvedLayout, Words};
use decker_text::{
    CharStyle, Citation, CitationForm, CitationItem, Inline, InlineKind, Reference, ReferenceForm, Run, Text,
};

use super::captions::prefix;

/// The space between a word and its number, that no line is cut at.
const NO_BREAK: &str = "\u{a0}";

/// What the labels of a document stand for, and their names in the file.
pub(super) struct Labels {
    /// The numbers decker prints.
    pub(super) numbers: Numbers,
    /// The words of the document's language: "Figure", "Theorem".
    pub(super) words: Words,
    /// The name in the file of each label.
    names: BTreeMap<String, String>,
    /// What is printed of a caption and a reference.
    pub(super) layout: ResolvedLayout,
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
        Labels { numbers, words: layout.words.clone(), layout, names }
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

    /// A cross-reference, as the pieces its sentence says it with, and what could not be said of it.
    pub(super) fn reference(&self, pieces: &[Piece], place: &Place) -> (Vec<InlineKind>, Option<Diagnostic>) {
        let mut out = Vec::new();
        let mut warning = None;
        for piece in pieces {
            match piece {
                Piece::Words(words) => out.push(run(words, None)),
                Piece::Place { label, before, shown: Says::Page, after } => {
                    let message = format!("Pandoc has no page numbers: the page of {label} is written \"?\".");
                    warning = Some(Diagnostic::warning("pandoc.page", place.clone(), message));
                    out.push(run(&format!("{before}?{after}"), None));
                }
                Piece::Place { label, before, shown, after } => self.place(label, before, *shown, after, &mut out),
            }
        }
        (out, warning)
    }

    /// The number or the title of a thing, between the words around it.
    fn place(&self, label: &str, before: &str, shown: Says, after: &str, out: &mut Vec<InlineKind>) {
        let name = self.name(label);
        let whole = || InlineKind::Reference(Reference::to(&name, ReferenceForm::Auto));
        let Some(target) = self.numbers.labels.get(label) else {
            // pandoc-crossref says itself that it leads nowhere.
            out.push(whole());
            return;
        };
        let number = &target.number;
        let is_unknown = matches!(number.kind, Counted::Theorem | Counted::Appendix);
        if shown == Says::Title || number.apart || number.text.is_empty() || is_unknown {
            let words = if shown == Says::Title { &target.title } else { &number.text };
            // A formula counted apart has its number in it, and no label to go to.
            let has_place = self.layout.references.links && !(number.apart && number.kind == Counted::Equation);
            out.push(run(&format!("{before}{words}{after}"), has_place.then(|| format!("#{name}"))));
            return;
        }
        // What the header says is before the number (`captions.rs`).
        let key = if number.kind == Counted::Panel { Counted::Figure.key() } else { &number.key };
        let usual = prefix(&self.layout.reference(key)) + NO_BREAK;
        let usual = if number.kind == Counted::Equation { (usual + "(", ")") } else { (usual, "") };
        if usual == (before.to_string(), after) && number.kind != Counted::Chapter {
            out.push(whole());
            return;
        }
        // `[-@fig:tank]`, the number alone, is written as a citation without its authors is.
        let alone = Citation {
            items: vec![CitationItem { key: name.clone(), prefix: String::new(), locator: String::new() }],
            form: CitationForm::YearOnly,
        };
        out.extend((!before.is_empty()).then(|| run(before, None)));
        out.push(InlineKind::Citation(alone));
        out.extend((!after.is_empty()).then(|| run(after, None)));
    }

    /// The number of a block that is counted apart; `None` for any other.
    pub(super) fn apart(&self, block: &Block) -> Option<&Number> {
        self.numbers.blocks.get(&block.id).filter(|number| number.apart)
    }

    /// The heading of a theorem, "Theorem 1 (Stokes). ", in bold; that of a proof in italics.
    pub(super) fn theorem_heading(&self, block: &Block, theorem: &Theorem) -> Inline {
        let name = theorem.name.trim();
        let look = self.layout.caption(&theorem.kind);
        let style = CharStyle {
            bold: look.style == NameStyle::Bold,
            italic: look.style == NameStyle::Italic,
            small_caps: look.style == NameStyle::SmallCaps,
            ..CharStyle::default()
        };
        let number = self.numbers.blocks.get(&block.id).map_or("", |number| number.text.as_str());
        let words = match (theorem.kind.as_str(), name) {
            ("proof", "") => look.word.clone(),
            ("proof", name) => name.to_string(),
            (_, "") => look.name(number),
            (_, name) => format!("{} ({name})", look.name(number)),
        };
        Inline::run(&format!("{}{}", words.trim(), look.separator.trim_end()), style)
    }
}

/// Words of the text, which lead to a place of the file when there is one.
fn run(words: &str, link: Option<String>) -> InlineKind {
    InlineKind::Run(Run { text: words.to_string(), style: CharStyle { link, ..CharStyle::default() } })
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

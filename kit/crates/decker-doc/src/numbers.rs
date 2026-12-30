//! The numbers of a document, worked out once: sections, figures and their panels, tables,
//! equations, listings of code and theorems; what each label stands for; the entries cited,
//! in the order of their first citation.
//!
//! On the pages, Typst counts. Two others need the same numbers without typesetting: the
//! Word export, which writes every number as text (Word counts only once the reader
//! updates the fields), and the list after `@`, which says which equation is number 2.
//! This walk numbers the blocks the way the pages do:
//!
//! - headings by the pattern of the layout (`1.1`), the appendices lettered (A, A.1);
//! - equations, figures and tables through the document, or within the sections of
//!   level 1 when the layout says so (2.1, 2.2…); tables in Roman numerals if asked;
//! - a row of equations with letters by one number (2.1a, 2.1b);
//! - the panels of a figure by its number and a letter (2a, 2b);
//! - a table or a listing of code only when it has a caption or a label;
//! - each kind of theorem apart (Theorem 1, Lemma 1), and proofs, remarks and examples
//!   not at all;
//! - what is in a solution apart from the rest, S1, S2…: the paper without its solutions and the key with them
//!   number everything else alike;
//!   Likewise the entries that the text cites are numbered before those that only solutions cite;
//! - what a tracked change removes is not counted: the others have the numbers they will have once it is
//!   accepted. It has the number it had before the changes, for the references to it, which are shown struck.
//!
//! A cross-reference is a lookup in [`Numbers::labels`].

use std::collections::{BTreeMap, HashMap, HashSet};

use decker_layout::{roman, Numeral, Pattern, ResolvedLayout};
use decker_text::{Citation, InlineKind, ReferenceForm, Text};

use crate::block::{Block, BlockId, BlockKind};
use crate::document::Document;
use crate::edition::Letters;
use crate::equation_row::EquationRows;
use crate::figure::Picture;
use crate::meta::Metadata;
use crate::section_language::SectionLanguages;

/// What a number counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Counted {
    /// A section, of any level.
    Section,
    /// A heading of level 1 when the layout has chapters.
    Chapter,
    /// A section of the appendices.
    Appendix,
    /// A displayed equation.
    Equation,
    /// A figure.
    Figure,
    /// A panel of a figure ("Figure 2b").
    Panel,
    /// A table.
    Table,
    /// A listing of code.
    Code,
    /// A theorem, a lemma, a definition… (not a proof, a remark or an example, which have no number).
    Theorem,
}

/// The number of a block, or of a panel of a figure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Number {
    /// What it counts.
    pub kind: Counted,
    /// The number as it is printed: `2`, `2.1`, `B.1`, `IV`, `2b`. Empty for a heading
    /// that has no number.
    pub text: String,
    /// The number as it is printed over the thing itself: `2.` or, in a layout whose headings
    /// print their own level only, `B.`; as `text` for all but headings.
    pub over: String,
    /// The number as a table of contents prints it: `2.1.`; as `text` for all but headings.
    pub listed: String,
    /// The plain count in its sequence through the document (the 4th table is 4, even
    /// when it is printed IV or 2.1): what a counting field of Word starts from.
    pub count: usize,
    /// The word printed before the number: "Figure", "Section", "Lemma".
    pub word: String,
    /// Whether it is counted with those of the solutions, S1, S2…, and not with the others.
    pub apart: bool,
}

impl Number {
    /// A number printed in the same way everywhere.
    fn new(kind: Counted, text: String, count: usize, word: String) -> Number {
        Number { kind, over: text.clone(), listed: text.clone(), text, count, word, apart: false }
    }
}

/// What a label of the document stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    /// The block that has the label.
    pub block: BlockId,
    /// For the label of a panel, its rank in the figure; `None` otherwise.
    pub panel: Option<usize>,
    /// The number a reference to the label prints.
    pub number: Number,
}

impl Target {
    /// The words of a reference to it, when its number, with the letter of its panel, is `number`. `layout` has the
    /// words of the language of the sentence.
    pub fn words(&self, number: &str, form: ReferenceForm, layout: &ResolvedLayout) -> String {
        let word = self.number.word_in(layout);
        match (form, self.number.kind) {
            // The number alone has no brackets, as in the template.
            (ReferenceForm::Number, _) => number.to_string(),
            (ReferenceForm::Parens, _) => format!("({number})"),
            (_, Counted::Equation) => format!("{word}\u{a0}({number})"),
            _ => format!("{word}\u{a0}{number}"),
        }
    }
}

/// The numbers of a document.
#[derive(Debug, Clone, Default)]
pub struct Numbers {
    /// The number of each block that has one, headings without a number included (with
    /// an empty text), so that a reference to them still knows their kind.
    pub blocks: HashMap<BlockId, Number>,
    /// What each label stands for.
    pub labels: HashMap<String, Target>,
    /// The keys of the entries cited, each once, in the order of their first citation
    /// (notes included), those that only solutions cite last: what a numbered style numbers them by.
    pub cited: Vec<String>,
    /// The entries to cite unseen, in this order, before the first part counted apart that cites something: those of
    /// the text. Whoever counts them as they come then gives them the numbers they have without that part. Empty when
    /// no such part cites anything.
    pub cited_first: Vec<String>,
    /// The letters of the blocks counted apart.
    pub letters: Letters,
    /// The rank of each equation among those of its row that share a number, from 0: 3a, 3b. Those of no such row have
    /// none.
    pub ranks: BTreeMap<BlockId, usize>,
}

impl Numbers {
    /// The citations of a document that has these numbers, in the order they are numbered by: those of the text, then
    /// those of what is counted apart.
    pub fn citations<'d>(&self, document: &'d Document) -> Vec<&'d Citation> {
        let (mut found, mut apart) = (Vec::new(), Vec::new());
        for block in document.blocks() {
            let to = if self.letters.get(block.id).is_some() { &mut apart } else { &mut found };
            to.extend(block.kind.parts().iter().filter_map(|part| block.kind.text(part)).flat_map(citations));
        }
        found.append(&mut apart);
        found
    }
}

/// The counters while the document is walked.
#[derive(Default)]
struct Counters {
    /// The numbers of the headings of each level, the current section.
    sections: [usize; 6],
    /// Whether the appendices have started.
    appendix: bool,
    /// Equations so far (in the section, when they are numbered within sections).
    equations: usize,
    /// Figures so far, likewise.
    figures: usize,
    /// Tables so far, likewise.
    tables: usize,
    /// Equations, figures and tables through the whole document, for Word's fields.
    totals: [usize; 3],
    /// Listings of code so far.
    codes: usize,
    /// Theorems so far, each kind apart.
    theorems: HashMap<String, usize>,
}

/// The counters of the text, and those of what is counted apart.
#[derive(Default)]
struct Counting {
    /// Those of the text.
    main: Counters,
    /// Those of what is counted apart, by the letter before its numbers.
    apart: HashMap<String, Counters>,
}

impl Counting {
    /// The number of the next block, with the letter of what is counted apart; `None` for one that has none. `rank` is
    /// that of an equation, as [`Counters::equation`] takes it.
    fn number(
        &mut self,
        block: &Block,
        letter: Option<&str>,
        rank: Option<usize>,
        layout: &ResolvedLayout,
    ) -> Option<Number> {
        let Some(letter) = letter else { return self.main.number(block, layout, rank) };
        let counters = self.apart.entry(letter.to_string()).or_default();
        // A heading there starts no section of what every edition has: it has no number.
        if let BlockKind::Heading(heading) = &block.kind {
            return Some(heading_number(counters, layout, heading.level, false, false));
        }
        let number = counters.number(block, layout, rank)?;
        let text = format!("{letter}{}{}", number.count, rank.map(panel_letter).unwrap_or_default());
        Some(Number { apart: true, ..Number::new(number.kind, text, number.count, number.word) })
    }
}

/// Numbers the blocks of a document as its layout says.
///
/// ```
/// use decker_doc::{numbers, BlockKind, Document, Equation};
///
/// let mut document = Document::new();
/// let block = document.push(BlockKind::Equation(Equation { source: "E = m c^2".into(), ..Equation::default() }));
/// let layout = decker_layout::resolve(&document.layout, "en");
/// assert_eq!(numbers(&document, &layout).blocks[&block].text, "1");
/// ```
pub fn numbers(document: &Document, layout: &ResolvedLayout) -> Numbers {
    numbers_of(document.blocks().iter(), &document.meta, layout)
}

/// As [`numbers`], for blocks that are not in one document: a chapter open alone and the others. `meta` is the title
/// block of the whole.
pub fn numbers_of<'a>(
    blocks: impl Iterator<Item = &'a Block> + Clone,
    meta: &Metadata,
    layout: &ResolvedLayout,
) -> Numbers {
    let mut numbers = Numbers { letters: Letters::of(blocks.clone(), meta), ..Numbers::default() };
    // What a tracked change removes is counted apart, among the blocks there were before the changes.
    let (mut now, mut before) = (Counting::default(), Counting::default());
    // The labels found so far on nothing but blocks that a tracked change removes: another block takes them.
    let mut struck: HashSet<String> = HashSet::new();
    // The words of the block: those of its language, "Table" in an English chapter of a French thesis.
    let mut sections = SectionLanguages::default();
    let mut others: HashMap<String, ResolvedLayout> = HashMap::new();
    let whole = layout;
    // The rows of equations as they are, and as they were before the changes.
    let (mut rows, mut rows_before) = (EquationRows::default(), EquationRows::default());
    let mut cited_apart = Vec::new();
    for block in blocks {
        let layout = match sections.next(block) {
            Some(language) if whole.has_other_words(language) => {
                &*others.entry(language.to_string()).or_insert_with(|| whole.in_language(language))
            }
            _ => whole,
        };
        let letter = numbers.letters.get(block.id).map(String::from);
        let letter = letter.as_deref();
        // Its place in a row of equations that share a number: 3a, 3b.
        let rank = rows.next(block, letter);
        numbers.ranks.extend(rank.map(|rank| (block.id, rank)));
        let was = if block.is_added() {
            None
        } else {
            let rank = rows_before.take(block, letter, true);
            before.number(block, letter, rank, layout)
        };
        let found = if block.is_struck() { was } else { now.number(block, letter, rank, layout) };
        if let (BlockKind::Figure(figure), Some(number)) = (&block.kind, &found) {
            panels(block, &figure.pictures, number, &mut numbers, &mut struck);
        }
        if let Some(number) = found {
            if let Some(label) = &block.attrs.label {
                let target = Target { block: block.id, panel: None, number: number.clone() };
                stands_for(&mut numbers, &mut struck, label, target, block.is_struck());
            }
            numbers.blocks.insert(block.id, number);
        }
        for part in block.kind.parts() {
            if let Some(text) = block.kind.text(&part) {
                cite(text, if letter.is_some() { &mut cited_apart } else { &mut numbers.cited });
            }
        }
    }
    if !cited_apart.is_empty() {
        numbers.cited_first.clone_from(&numbers.cited);
    }
    for key in cited_apart {
        if !numbers.cited.contains(&key) {
            numbers.cited.push(key);
        }
    }
    numbers
}

/// Notes what the labels of a figure's pictures stand for, when it has several: its number and a letter.
fn panels(block: &Block, pictures: &[Picture], figure: &Number, numbers: &mut Numbers, struck: &mut HashSet<String>) {
    for (rank, picture) in pictures.iter().enumerate().filter(|_| pictures.len() > 1) {
        let Some(label) = &picture.label else { continue };
        let text = format!("{}{}", figure.text, panel_letter(rank));
        let number =
            Number { apart: figure.apart, ..Number::new(Counted::Panel, text, figure.count, figure.word.clone()) };
        stands_for(numbers, struck, label, Target { block: block.id, panel: Some(rank), number }, block.is_struck());
    }
}

/// Notes what a label stands for. The first block that has it keeps it, unless that one is struck and this one is
/// not. `struck` has the labels of struck blocks alone.
fn stands_for(numbers: &mut Numbers, struck: &mut HashSet<String>, label: &str, target: Target, is_struck: bool) {
    if numbers.labels.contains_key(label) && (is_struck || !struck.remove(label)) {
        return;
    }
    if is_struck {
        struck.insert(label.to_string());
    }
    numbers.labels.insert(label.to_string(), target);
}

/// The number of a heading, and the counters moved on. A heading without a number keeps
/// the counters as they are.
fn heading_number(
    counters: &mut Counters,
    layout: &ResolvedLayout,
    level: u8,
    numbered: bool,
    appendix: bool,
) -> Number {
    if appendix && !counters.appendix {
        // The appendices count again from A.
        counters.appendix = true;
        counters.sections = [0; 6];
    }
    let depth = usize::from(level.clamp(1, 6));
    let words = layout.words;
    let (kind, word) = match (counters.appendix, depth == 1 && layout.headings.chapters) {
        (true, _) => (Counted::Appendix, words.appendix.clone()),
        (false, true) => (Counted::Chapter, words.chapter.clone()),
        (false, false) => (Counted::Section, words.section.clone()),
    };
    let Some(pattern) = layout.headings.numbering.as_ref().filter(|_| numbered) else {
        return Number::new(kind, String::new(), 0, word);
    };
    counters.sections[depth - 1] += 1;
    counters.sections[depth..].fill(0);
    if depth == 1 {
        if layout.numbering.equations_by_section {
            counters.equations = 0;
        }
        if layout.numbering.figures_by_section {
            (counters.figures, counters.tables) = (0, 0);
        }
    }
    let pattern = if counters.appendix { &layout.headings.appendices } else { pattern };
    let own = counters.sections[depth - 1];
    let listed = pattern.format(&counters.sections[..depth]);
    let alone = layout.headings.own_number_only && !counters.appendix;
    let over = if alone { pattern.own(depth - 1).format(&[own]) } else { listed.clone() };
    // "Section 2" and not "Section 2.": what the pattern prints around the numbers is for the heading, not for
    // a reference to it. A word of its own takes the place of "Section".
    let text = pattern.reference(&counters.sections[..depth]);
    let word = pattern.word().map_or(word, String::from);
    Number { kind, text, over, listed, count: own, word, apart: false }
}

impl Number {
    /// The word before the number in a sentence of another language than that of the thing: `layout` is
    /// the one [`ResolvedLayout::in_language`] gives for it.
    pub fn word_in<'a>(&'a self, layout: &'a ResolvedLayout) -> &'a str {
        let words = layout.words;
        // Numbers may bring a word of their own ("Exercise 2"), which is said in every language.
        let own = layout.headings.numbering.as_ref().and_then(Pattern::word);
        match self.kind {
            Counted::Section | Counted::Chapter if own.is_some() => &self.word,
            Counted::Section => &words.section,
            Counted::Chapter => &words.chapter,
            Counted::Appendix => &words.appendix,
            Counted::Equation => &words.equation,
            Counted::Figure | Counted::Panel => &layout.captions.figure,
            Counted::Table => &layout.captions.table,
            Counted::Code => &words.listing,
            // A theorem is called what it is called where it stands.
            Counted::Theorem => &self.word,
        }
    }
}

impl Counters {
    /// The number of the next listing.
    fn code(&mut self, layout: &ResolvedLayout) -> Number {
        self.codes += 1;
        Number::new(Counted::Code, self.codes.to_string(), self.codes, layout.words.listing.clone())
    }

    /// The number of the next theorem of a kind: each kind counts its own.
    fn theorem(&mut self, kind: &str, layout: &ResolvedLayout) -> Number {
        // `entry` gives the count of the kind, made at 0 the first time.
        let count = self.theorems.entry(kind.to_string()).or_default();
        *count += 1;
        Number::new(Counted::Theorem, count.to_string(), *count, layout.words.theorem(kind))
    }

    /// The number of the next block; `None` for one that has none. `letter` is that of an equation, as
    /// [`Counters::equation`] takes it.
    fn number(&mut self, block: &Block, layout: &ResolvedLayout, letter: Option<usize>) -> Option<Number> {
        match &block.kind {
            BlockKind::Heading(heading) => {
                Some(heading_number(self, layout, heading.level, heading.numbered, heading.appendix))
            }
            BlockKind::Equation(equation) if equation.numbered => Some(self.equation(layout, letter)),
            BlockKind::Figure(_) => Some(self.figure(layout)),
            BlockKind::Table(table) if !table.caption.is_empty() || block.attrs.label.is_some() => {
                Some(self.table(layout))
            }
            // A listing is numbered when it has a caption or a label, as a figure of code.
            BlockKind::Code(code) if !code.caption.is_empty() || block.attrs.label.is_some() => Some(self.code(layout)),
            BlockKind::Theorem(theorem) if theorem.is_numbered() => Some(self.theorem(&theorem.kind, layout)),
            _ => None,
        }
    }

    /// The number of the current section of level 1 as it is printed in a number within
    /// sections: `2`, or `B` in the appendices.
    fn section(&self) -> String {
        let numeral = if self.appendix { Numeral::UpperLetter } else { Numeral::Arabic };
        numeral.write(self.sections[0])
    }

    /// A number within sections (`2.3`) when `within`, else the count alone.
    fn within(&self, within: bool, count: &str) -> String {
        if within {
            format!("{}.{count}", self.section())
        } else {
            count.to_string()
        }
    }

    /// The number of the next equation. `letter` is the rank of its letter in a row that shares one number,
    /// which its first equation takes.
    fn equation(&mut self, layout: &ResolvedLayout, letter: Option<usize>) -> Number {
        if letter.is_none_or(|rank| rank == 0) {
            self.equations += 1;
            self.totals[0] += 1;
        }
        let letter = letter.map(panel_letter).unwrap_or_default();
        let text = self.within(layout.numbering.equations_by_section, &format!("{}{letter}", self.equations));
        Number::new(Counted::Equation, text, self.totals[0], layout.words.equation.clone())
    }

    /// The number of the next figure.
    fn figure(&mut self, layout: &ResolvedLayout) -> Number {
        self.figures += 1;
        self.totals[1] += 1;
        let text = self.within(layout.numbering.figures_by_section, &self.figures.to_string());
        Number::new(Counted::Figure, text, self.totals[1], layout.captions.figure.clone())
    }

    /// The number of the next table.
    fn table(&mut self, layout: &ResolvedLayout) -> Number {
        self.tables += 1;
        self.totals[2] += 1;
        let count = if layout.numbering.roman_tables { roman(self.tables) } else { self.tables.to_string() };
        let text = self.within(layout.numbering.figures_by_section, &count);
        Number::new(Counted::Table, text, self.totals[2], layout.captions.table.clone())
    }
}

/// The letter of a panel from its rank in the figure, or of an equation in its row: `a`, `b`.
pub fn panel_letter(rank: usize) -> String {
    Numeral::LowerLetter.write(rank + 1)
}

/// The citations of a text, notes included, in the order they are read.
///
/// ```
/// let text = decker_text::markdown::read("As [@a; @b] and @c say.", &Default::default());
/// assert_eq!(decker_doc::citations(&text).len(), 2);
/// ```
pub fn citations(text: &Text) -> Vec<&Citation> {
    let mut found = Vec::new();
    for inline in text.inlines() {
        match &inline.kind {
            InlineKind::Citation(citation) => found.push(citation),
            InlineKind::Note(note) => found.extend(citations(&note.content)),
            _ => {}
        }
    }
    found
}

/// Adds the keys a text cites, notes included, to `cited`, each once.
fn cite(text: &Text, cited: &mut Vec<String>) {
    for item in citations(text).into_iter().flat_map(|citation| &citation.items) {
        if !cited.contains(&item.key) {
            cited.push(item.key.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    /// The numbers of a document given as its file.
    fn numbered(source: &str) -> Numbers {
        let document = crate::format::read(source, &BTreeSet::new()).expect("a document");
        numbers(&document, &decker_layout::resolve(&document.layout, "en"))
    }

    /// The printed number of a label.
    fn text(numbers: &Numbers, label: &str) -> String {
        numbers.labels.get(label).map(|target| target.number.text.clone()).unwrap_or_default()
    }

    #[test]
    fn the_label_of_a_replaced_figure_goes_to_the_new_one() {
        let removed = "::: {.deletion author=\"Ben\" date=\"2026-12-01T10:00:00Z\"}\n![Old.](a.png){#fig:a}\n:::\n";
        let numbers = numbered(&format!("{removed}\n![New.](b.png){{#fig:a}}\n"));
        assert_eq!(text(&numbers, "fig:a"), "1");
        assert_eq!(text(&numbered(removed), "fig:a"), "1", "alone, it still has it");
    }

    #[test]
    fn the_entries_of_the_text_are_cited_before_those_of_a_solution() {
        let numbers = numbered("As [@a].\n\n::: {.solution}\nSee [@c].\n:::\n\nAnd [@b].\n");
        assert_eq!(
            (numbers.cited, numbers.cited_first),
            (["a", "b", "c"].map(String::from).into(), vec!["a".into(), "b".into()])
        );
        assert!(numbered("As [@a].\n").cited_first.is_empty());
    }

    #[test]
    fn equations_in_a_row_share_a_number() {
        let row = "$$ a = b $$ {#eq:a .lettered}\n\n$$ c = d $$ {.aligned .unnumbered}\n\n\
                   ::: {.deletion author=\"Ben\"}\n$$ x = y $$ {.aligned}\n:::\n\n$$ e = f $$ {#eq:e .aligned}\n\n";
        let numbers =
            numbered(&format!("{row}$$ g = h $$ {{#eq:g}}\n\n{row}Text.\n\n$$ i = j $$ {{#eq:i .aligned}}\n"));
        let of = |label| text(&numbers, label);
        assert_eq!([of("eq:a"), of("eq:e"), of("eq:g"), of("eq:i")], ["1a", "1b", "2", "4"]);
        // What is removed keeps the letter it had, and what is added has none among the old ones.
        let changed =
            "$$ a = b $$ {.lettered}\n\n::: {.insertion author=\"Ben\"}\n$$ n = m $$ {#eq:new .aligned}\n:::\n\n\
                       ::: {.deletion author=\"Ben\"}\n$$ x = y $$ {#eq:old .aligned}\n:::\n";
        let numbers = numbered(changed);
        assert_eq!([text(&numbers, "eq:new"), text(&numbers, "eq:old")], ["1b", "1b"]);
    }

    #[test]
    fn what_a_tracked_change_removes_is_not_counted() {
        let struck = |block: &str| format!("::: {{.deletion author=\"Ben\"}}\n{block}\n:::\n\n");
        let source = "# One\n\n## Two\n\n".to_string()
            + &struck("# Gone {#sec:gone}")
            + &struck("$$ x $$ {#eq:gone}")
            + "::: {.insertion author=\"Ben\"}\n$$ z $$\n:::\n\n"
            + &struck("$$ x $$ {#eq:last}")
            + &struck("# More {.appendix}")
            + "## Three {#sec:three}\n\n$$ y $$ {#eq:y}\n";
        let numbers = numbered(&source);
        assert_eq!(text(&numbers, "sec:three"), "1.2");
        assert_eq!(numbers.labels["sec:three"].number.kind, Counted::Section);
        assert_eq!(text(&numbers, "eq:y"), "2");
        // What is removed has the number it had before the changes.
        assert_eq!(text(&numbers, "sec:gone"), "2");
        assert_eq!((text(&numbers, "eq:gone"), text(&numbers, "eq:last")), ("1".into(), "2".into()));
    }

    #[test]
    fn what_is_in_a_solution_is_numbered_apart_so_that_the_paper_and_the_key_agree() {
        let source = "+++\n[layout.numbering]\nequations_by_section = true\n+++\n\n# One\n\n$$ x $$ {#eq:a}\n\n\
                      1. Question.\n\n    ::: {.solution}\n    So:\n\n    $$ y $$ {#eq:s}\n\n    \
                      ![A](a.png){#fig:s}\n    :::\n\n$$ z $$ {#eq:b}\n\n![B](b.png){#fig:b}\n";
        let key = numbered(source);
        let texts = ["eq:a", "eq:s", "eq:b", "fig:s", "fig:b"].map(|label| text(&key, label));
        assert_eq!(texts, ["1.1", "S1", "1.2", "S1", "1"]);
        assert!(key.labels["eq:s"].number.apart);
        let document = crate::format::read(source, &BTreeSet::new()).expect("a document");
        let printed = crate::Printed::of(&document);
        let paper = numbers(printed.with_names(), &decker_layout::resolve(&document.layout, "en"));
        assert_eq!((text(&paper, "eq:b"), text(&paper, "fig:b")), ("1.2".into(), "1".into()));
        assert!(!paper.labels.contains_key("eq:s"));
    }

    #[test]
    fn blocks_are_numbered_through_the_document_and_panels_by_letter() {
        let source = "# One {#sec:one}\n\n## Two {#sec:two}\n\n$$ x $$ {#eq:x}\n\n![A](a.png){#fig:a}\n\n\
                      ::: {#fig:b .subfigures}\n![P](a.png){#fig:p}\n![Q](a.png){#fig:q}\n\nTwo.\n:::\n\n\
                      # Three {.unnumbered #sec:three}\n\n::: {#thm:t .lemma}\nTrue.\n:::\n";
        let numbers = numbered(source);
        assert_eq!(text(&numbers, "sec:one"), "1");
        assert_eq!(text(&numbers, "sec:two"), "1.1");
        assert_eq!(text(&numbers, "sec:three"), "");
        assert_eq!(text(&numbers, "eq:x"), "1");
        assert_eq!(text(&numbers, "fig:b"), "2");
        assert_eq!(text(&numbers, "fig:q"), "2b");
        assert_eq!(numbers.labels["thm:t"].number.word, "Lemma");
    }

    #[test]
    fn appendices_are_lettered_and_numbers_can_go_by_section() {
        let source = "+++\n[layout.numbering]\nequations_by_section = true\nroman_tables = true\n+++\n\n\
                      # One\n\n$$ x $$\n\n# Extra {.appendix}\n\n$$ y $$ {#eq:y}\n\n## More {#sec:more}\n\n\
                      | a |\n|---|\n| b |\n\n: T. {#tab:t}\n";
        let numbers = numbered(source);
        assert_eq!(text(&numbers, "eq:y"), "A.1");
        assert_eq!(text(&numbers, "sec:more"), "A.1");
        assert_eq!(numbers.labels["sec:more"].number.kind, Counted::Appendix);
        assert_eq!(text(&numbers, "tab:t"), "I");
    }

    #[test]
    fn each_kind_of_theorem_is_counted_apart_and_a_table_without_a_caption_not_at_all() {
        let source =
            "::: {#thm:a .theorem}\nA.\n:::\n\n::: {#thm:b .lemma}\nB.\n:::\n\n::: {#thm:c .remark}\nC.\n:::\n\n\
                      ::: {#thm:d .theorem}\nD.\n:::\n\n| a |\n|---|\n| b |\n\n| a |\n|---|\n| b |\n\n: T. {#tab:t}\n";
        let numbers = numbered(source);
        let texts = ["thm:a", "thm:b", "thm:c", "thm:d", "tab:t"].map(|label| text(&numbers, label));
        assert_eq!(texts, ["1", "1", "", "2", "1"]);
    }

    #[test]
    fn entries_are_cited_in_the_order_they_first_appear_notes_included() {
        let numbers = numbered("See [@b; @a].^[As in @c.]\n\nAgain @a.\n");
        assert_eq!(numbers.cited, ["b", "a", "c"]);
    }
}

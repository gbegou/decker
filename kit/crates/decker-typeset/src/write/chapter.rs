//! A chapter typeset alone, with the numbers it has in the whole document: for the window of one
//! chapter of a thesis (`docs/dev/architecture/chapters.md`).
//!
//! The other chapters are read, not typeset. What they decide is worked out here
//! ([`ChapterAlone::new`]) and written at the start of the source of the chapter:
//!
//! | | How |
//! |---|---|
//! | sections, formulas, figures, theorems, notes | the counters of Typst start where the chapter does ([`Counted`]) |
//! | a reference out of the chapter | its words are written as text: "Section 3" |
//! | the works cited, numbered or told apart (2020a) in the order of the whole | those of the other chapters are cited without printing anything |
//! | the acronyms spelled out before | the template is told |
//! | the pages | [`ChapterPlaces`], which the last whole typesetting gave |
//!
//! The template of the document's own, when it has one, is applied as in the whole. It prints the title
//! block, and only it knows where: the chapter starts on the page after, and the pages before are
//! dropped once typeset ([`ChapterAlone`] and `typeset.rs`).
//!
//! The title block and the list of works cited are not printed. The notes kept for the end are,
//! since it is on the page that a person changes them.

use std::collections::{BTreeMap, BTreeSet};

use decker_doc::{numbers_of, ApartParts, Block, Document, Numbers, Target};
use decker_layout::{resolve, ResolvedLayout};
use decker_text::{AcronymForm, InlineKind, ReferenceForm, Text};

use super::alone::Counted;
use super::held::{reference_words, NEW};
use super::{Content, Piece, Writer};
use crate::source::{Call, Value};

/// The label of where a chapter alone starts, after what its document's own template prints.
pub(crate) const STARTS_HERE: &str = "decker-chapter-starts";

/// On which pages things are in the whole document, as last typeset.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChapterPlaces {
    /// The number of the first page of the chapter; `None` when the document was never typeset whole.
    pub first: Option<usize>,
    /// The number of the last page of the document.
    pub pages: Option<usize>,
    /// How many lines have a number before the chapter, when lines have one.
    pub lines: usize,
    /// The number of the page of each label.
    pub labels: BTreeMap<String, usize>,
}

/// What the other chapters decide of one typeset alone (see the top of this file).
#[derive(Debug, Clone, Default)]
pub struct ChapterAlone {
    /// How many of each numbered thing come before.
    pub(super) counted: Counted,
    /// Whether the pages of the front matter are numbered i, ii, iii.
    pub(super) front: bool,
    /// Whether the main matter starts before the chapter, or with it.
    pub(super) in_main_matter: bool,
    /// The works cited in the whole document, in the order of their first citation: those cited
    /// before the chapter, then all the others.
    cited: (Vec<String>, Vec<String>),
    /// The acronyms spelled out before.
    acronyms: BTreeSet<String>,
    /// What each label of another chapter stands for.
    outside: BTreeMap<String, Target>,
    /// The entries that only what is left out cites, in the whole document: they are not to be exported.
    pub left_out: BTreeSet<String>,
    /// The numbers of the whole document.
    pub(super) numbers: Numbers,
    /// The pages.
    pub(super) places: ChapterPlaces,
}

impl ChapterAlone {
    /// What the blocks `before` and `after` decide of `chapter`, which has the title block and the
    /// layout of the whole document. No two blocks may have the same id.
    ///
    /// ```
    /// use decker_doc::format::read;
    /// use decker_typeset::{typeset, ChapterAlone, Engine, Files, Options};
    ///
    /// let thesis = read("# One {#sec:one}\n\n# Two\n\nAfter @sec:one.\n", &Default::default())?;
    /// let (before, own) = thesis.blocks().split_at(1);
    /// let chapter = thesis.excerpt(own);
    /// let alone = Some(ChapterAlone::new(before, &chapter, &[], Default::default()).into());
    /// let done = typeset(&Engine::new(), &chapter, &Files::none(), &Options { alone, ..Options::default() })?;
    /// let printed = done.compiled.page_text(0).unwrap_or_default();
    /// assert!(printed.contains("2") && printed.contains("After Section 1."), "{printed}");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn new(before: &[Block], chapter: &Document, after: &[Block], places: ChapterPlaces) -> ChapterAlone {
        let layout = resolve(&chapter.layout, &chapter.meta.language);
        let whole = || before.iter().chain(chapter.blocks()).chain(after);
        let numbers = numbers_of(whole(), &chapter.meta, &layout);
        let own: BTreeSet<_> = chapter.blocks().iter().map(|block| block.id).collect();
        let outside = numbers.labels.iter().filter(|(_, target)| !own.contains(&target.block));
        let outside = outside.filter(|(_, target)| !target.number.text.is_empty());
        let outside = outside.map(|(label, target)| (label.clone(), target.clone())).collect();
        // With parts counted apart that cite, the order is not that of the text: all are cited before.
        let mut parts = ApartParts::of(&chapter.meta);
        let is_other = whole().filter(|block| parts.next(block).is_some()).any(super::blocks::cites);
        let cited_before = || numbers_of(before.iter(), &chapter.meta, &layout).cited.len();
        let earlier = if is_other { numbers.cited.len() } else { cited_before() };
        let mut first = numbers.cited.clone();
        // Those of the chapter are cited where they are, before being cited unseen with the others.
        let last = first.split_off(earlier.min(first.len()));
        let starts = |block: &Block| block.kind.starts_main_matter() && !block.is_struck();
        let roman = chapter.layout.numbering.roman_front_matter;
        ChapterAlone {
            counted: Counted::default().and(before, &chapter.meta, &layout),
            front: roman && whole().any(starts),
            in_main_matter: roman && before.iter().chain(chapter.blocks().first()).any(starts),
            cited: (first, last),
            acronyms: spelled_out(before),
            outside,
            left_out: BTreeSet::new(),
            numbers,
            places,
        }
    }

    /// How many of each numbered thing come before the chapter.
    pub(crate) fn counted(&self) -> &Counted {
        &self.counted
    }

    /// The words of a reference to a label of another chapter; `None` for any other label. `layout`
    /// has the words of the language of the sentence.
    pub(super) fn reference(&self, label: &str, form: ReferenceForm, layout: &ResolvedLayout) -> Option<String> {
        let target = self.outside.get(label)?;
        Some(match form {
            ReferenceForm::Page => self.places.labels.get(label).map_or(NEW.to_string(), ToString::to_string),
            _ => reference_words(target, &target.number.text, form, layout),
        })
    }

    /// What the template is told: see `among` in `template/decker.typ`.
    pub(super) fn among(&self) -> Value {
        let mut told = vec![
            (String::from("notes"), Value::from(self.counted.notes)),
            (String::from("acronyms"), Value::Array(self.acronyms.iter().map(|key| Value::string(key)).collect())),
        ];
        if self.places.lines > 0 {
            told.push((String::from("lines"), Value::from(self.places.lines)));
        }
        if let Some(pages) = self.places.pages {
            told.push((String::from("pages"), Value::from(pages)));
        }
        Value::Dict(told)
    }
}

/// The acronyms these blocks spell out, or would had it not been done before.
fn spelled_out(blocks: &[Block]) -> BTreeSet<String> {
    fn of(text: &Text, found: &mut BTreeSet<String>) {
        for inline in text.inlines() {
            match &inline.kind {
                InlineKind::Acronym(acronym) if matches!(acronym.form, AcronymForm::Auto | AcronymForm::Plural) => {
                    found.insert(acronym.key.clone());
                }
                InlineKind::Note(note) => of(&note.content, found),
                _ => {}
            }
        }
    }
    let mut found = BTreeSet::new();
    let texts = blocks.iter().flat_map(|block| block.kind.parts().into_iter().map(move |part| (block, part)));
    texts.filter_map(|(block, part)| block.kind.text(&part)).for_each(|text| of(text, &mut found));
    found
}

impl Writer<'_> {
    /// Writes what comes before a chapter typeset alone: the rules in force where it starts, and
    /// what is counted already.
    pub(super) fn start_alone(&mut self, alone: &ChapterAlone, content: &mut Content) {
        if alone.in_main_matter {
            self.front = false;
            content.rule(Call::new("decker.in-main-matter"));
        }
        if alone.counted.appendices {
            self.appendices = true;
            content.rule(super::setup::numbered_as_appendices("decker.among-appendices", &self.layout));
        }
        let mut markup = String::new();
        if self.options.template.is_some() {
            // What the template printed is on the pages before.
            markup.push_str(&format!("#pagebreak(weak: true)\n#metadata(none)<{STARTS_HERE}>\n"));
        }
        markup.push_str(&alone.counted.markup());
        if alone.counted.appendices {
            markup.push_str("#decker.in-appendix.update(true)\n");
        }
        if alone.counted.notes > 0 {
            markup.push_str(&format!("#counter(footnote).update({})\n", alone.counted.notes));
        }
        if let Some(first) = alone.places.first {
            markup.push_str(&format!("#counter(page).update({first})\n"));
        }
        content.pieces.push(Piece::Markup(markup));
        self.notes_apart.clone_from(&alone.counted.notes_apart);
        self.cite_unseen(&alone.cited.0, content);
    }

    /// Writes what comes after it: the works cited in the chapters that follow, and the list of
    /// works, without which Typst cites nothing. Neither is printed.
    pub(super) fn end_alone(&mut self, alone: &ChapterAlone, content: &mut Content) {
        self.cite_unseen(&alone.cited.1, content);
        if self.cited && !self.listed {
            content.pieces.push(Piece::Markup(String::from("#show bibliography: none\n")));
            content.value(self.bibliography());
            content.paragraph_break();
        }
        self.write_endnotes(content);
    }

    /// Cites works for the numbers of the others only. Nothing is printed, and what follows is
    /// where it would be.
    pub(super) fn cite_unseen(&mut self, keys: &[String], content: &mut Content) {
        let known = keys.iter().filter(|key| self.is_known(key));
        let cites: Vec<Call> =
            known.map(|key| Call::new("cite").arg(Value::Label(key.clone())).named("form", Value::None)).collect();
        if cites.is_empty() {
            return;
        }
        self.cited = true;
        let mut unseen = Content::new();
        cites.into_iter().for_each(|cite| unseen.value(cite));
        content.value(Call::new("place").arg(unseen));
        content.paragraph_break();
    }
}

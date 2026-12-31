//! What a document is written with besides its own text: its notations, its entries, its template,
//! and what was found out while it was typeset.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use decker_doc::{BlockId, Metadata};
use decker_layout::Layout;
use decker_science::bib::BibEntry;
use decker_science::values::EXERCISE_POINTS;
use decker_science::{NotationSet, Values};

use super::{formula_as_typed, ChapterAlone, Held};
#[cfg(doc)]
use super::{write, DEFINITIONS_FILE};

/// How tracked changes are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Changes {
    /// What was added is marked, what was removed is struck.
    #[default]
    Marked,
    /// As if every change were accepted.
    Final,
    /// As if every change were rejected.
    Original,
}

/// Whether each chapter of a document is typeset apart, which makes a long one much quicker to
/// bring up to date after a key. The pages are the same, and so is a PDF of them
/// ([`crate::Compiled::is_by_parts`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ByParts {
    /// Never: for what is typeset once.
    #[default]
    Never,
    /// When the document is long enough to gain by it: for a window.
    WhenLong,
    /// Whenever it can be: for the tests.
    Always,
}

/// What [`write()`] is told besides the document.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// How tracked changes are shown.
    pub changes: Changes,
    /// The keys of the entries that can be cited: those of the bibliography.
    pub entries: BTreeSet<String>,
    /// The entries of the BibTeX files, by key: who their authors are, to name them in a sentence.
    /// Shared, as these options are copied at each key.
    pub authors: Arc<BTreeMap<String, BibEntry>>,
    /// The acronyms that can be used, by key.
    pub acronyms: BTreeMap<String, AcronymForms>,
    /// The Typst module of the document's notations (the first file of
    /// `decker_science::NotationSet::to_typst_files`): formulas can then use their
    /// names. `None` for a document without notations.
    pub notations: Option<String>,
    /// The files that module imports, by name: the definitions and a module for each prefix, when
    /// some names have one (`blq.thickness`). They count only when `notations` is there.
    pub notation_files: Vec<(String, String)>,
    /// The names of the notations that are symbols.
    pub symbols: Arc<BTreeSet<String>>,
    /// The named values of the document: a formula with `val.D1` is given to Typst with the number in its place.
    /// Shared, as these options are copied at each key.
    pub values: Arc<Values>,
    /// What `val.exercisePoints` is in each block that prints it (`decker_doc::exercise_points`).
    pub by_exercise: Arc<BTreeMap<BlockId, f64>>,
    /// The text of the file of Typst definitions of the document ([`DEFINITIONS_FILE`]):
    /// its functions and `#let`s are usable in formulas and Typst blocks, and a function
    /// named like a paragraph style or a character style is that style. `None` for a
    /// document without. Given to Typst as a module of the source.
    pub definitions: Option<String>,
    /// The template of the document's own that typesets it, when its layout names one.
    pub template: Option<UserTemplate>,
    /// The blocks Typst could not typeset, with what it said: they are written as a box
    /// that says so, so that the rest of the document is shown.
    pub failed: BTreeMap<BlockId, String>,
    /// The formulas inside texts that Typst could not typeset, by their source, with what
    /// it said: each is printed as its source, in red, and the text around it as usual.
    /// By source, because the same formula is refused wherever it is.
    pub refused: BTreeMap<String, String>,
    /// Whether each chapter is typeset apart.
    pub by_parts: ByParts,
    /// The numbers to print, in a document whose numbers wait to be updated; `None` for those the
    /// document has, which Typst counts.
    pub held: Option<Held>,
    /// What the other chapters decide, when the document is one chapter of another typeset alone.
    /// Shared, as these options are copied at each key.
    pub alone: Option<Arc<ChapterAlone>>,
    /// For a comparison, the document it is compared with: what changed in the lines of its title block and
    /// in its running heads is marked, which no tracked change says.
    pub earlier: Option<Arc<Earlier>>,
    /// The letters of other scripts, by the font they are printed with: a source to export names it
    /// for them. What decker typesets itself finds that font again.
    pub scripts: BTreeMap<String, BTreeSet<char>>,
}

/// What a comparison marks of the document it starts from, besides its text.
#[derive(Debug, Clone, PartialEq)]
pub struct Earlier {
    /// Its title block.
    pub meta: Metadata,
    /// Its layout.
    pub layout: Layout,
}

/// The forms of an acronym: its short and long form in the document's language, and in
/// each other language of the notations where they read differently. The template picks
/// the forms of the language where the acronym is printed (a passage in French prints the
/// French forms).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AcronymForms {
    /// The short form.
    pub short: String,
    /// The long form; empty for an abbreviation, which is never spelled out.
    pub long: String,
    /// The other languages (as the notations name them: `fr`, `pt-BR`), each with its
    /// short and long form.
    pub languages: Vec<(String, String, String)>,
}

/// A Typst template of the document's folder, named by the layout and applied as it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserTemplate {
    /// Its file, as the folder names it: `journal.typ`.
    pub file: String,
    /// Its text, given to Typst as a module of the source.
    pub text: String,
}

impl Options {
    /// Adds the notations of a document: its formulas can use their names, its texts
    /// their acronyms. `language` is that of the document.
    ///
    /// `mut self` takes the options, changes them and gives them back, so that calls
    /// chain: `Options::default().with_notations(&set, "en").with_bibliography(&bib)`.
    #[must_use]
    pub fn with_notations(mut self, set: &NotationSet, language: &str) -> Options {
        let here = set.language_at(None, language);
        for acronym in &set.acronyms {
            // The two forms in one language of the set.
            let forms = |one: &str| {
                let form = |text| set.text_in(text, one).map(|found| found.typst.clone()).unwrap_or_default();
                (form(&acronym.short), if acronym.abbreviation { String::new() } else { form(&acronym.long) })
            };
            let (short, long) = forms(here);
            let languages = set
                .languages
                .iter()
                .filter(|one| *one != here)
                .map(|one| (one, forms(one)))
                .filter(|(_, other)| *other != (short.clone(), long.clone()))
                .map(|(one, (short, long))| (one.clone(), short, long))
                .collect();
            self.acronyms.insert(acronym.name.clone(), AcronymForms { short, long, languages });
        }
        self.symbols = Arc::new(set.notations.iter().map(|notation| notation.name.clone()).collect());
        // The first file is the module the source imports; there is always one.
        let mut files = set.to_typst_files(language).into_iter();
        self.notations = files.next().map(|(_, text)| text);
        self.notation_files = files.collect();
        self
    }

    /// The values as the formulas of a block have them.
    pub(super) fn values_in(&self, block: BlockId) -> Cow<'_, Values> {
        match self.by_exercise.get(&block) {
            Some(points) => Cow::Owned(self.values.with_number(EXERCISE_POINTS, *points)),
            None => Cow::Borrowed(&*self.values),
        }
    }

    /// What Typst said of a formula in a line, when it refused it: noted by its source, or by what was given to
    /// Typst when that has the numbers of values.
    pub(super) fn refusal(&self, source: &str, printed: &str) -> Option<&String> {
        let given = || self.refused.get(formula_as_typed(printed.trim()).as_str());
        self.refused.get(source.trim()).or_else(given)
    }

    /// Adds the entries of a bibliography file, given as its text: they can be cited.
    #[must_use]
    pub fn with_bibliography(mut self, bib: &str) -> Options {
        self.entries.extend(decker_science::bib::bib_keys(bib));
        let authors = Arc::make_mut(&mut self.authors);
        for entry in decker_science::BibFile::parse(bib).entries().filter(|entry| !entry.authors().is_empty()) {
            let mut people = BibEntry::default();
            for field in ["author", "editor"] {
                entry.get(field).into_iter().for_each(|names| people.set(field, names));
            }
            authors.entry(entry.key.clone()).or_insert(people);
        }
        self
    }
}

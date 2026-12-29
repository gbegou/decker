//! Journals: what decker knows of a journal's LaTeX class, in one record per journal.
//!
//! A journal is described once, in a file under `journals/` (one TOML file each), and
//! both directions read it: the LaTeX importer, to give a document the journal's page
//! and to know the commands of its title block; the LaTeX export, to write the title
//! block with the journal's own commands. Adding a journal is adding a file, and a line
//! to [`FILES`].
//!
//! A record says:
//!
//! - its **name**, and the **classes** (and options) it is found by;
//! - its **page**: the base layout it starts from (`bases.rs`), and the class options
//!   that set the text in one column or in two;
//! - its **title block**: how the export writes the title, the authors, their
//!   institutions, the abstract and the keywords, as small templates;
//! - what the importer **reads** as an institution, an e-mail address, keywords;
//! - its **bibliography**: the style on screen, and the one BibTeX uses.
//!
//! The first record, `article`, is LaTeX's own class and the default: a class no record
//! names is treated as it. Every field a record leaves out takes the value of `article`
//! (the [`Default`] values below), so a record states only what differs.
//!
//! ## Templates
//!
//! A template is LaTeX with holes, written as LaTeX itself writes the parameters of a
//! command: `#1`, `#2`, `#3`. The doc comment of each template says what fills its
//! holes. `\author[#2]{#1}`, given the name `Ana` and the mark `[1]`, is
//! `\author[1]{Ana}`. A line that a template leaves empty (an author with no e-mail
//! address) is not written.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::bases::newest_base;
use crate::length::Length;
use crate::model::{LatexClass, Layout};

/// The files of the records, `article` first.
const FILES: [&str; 16] = [
    include_str!("../journals/article.toml"),
    include_str!("../journals/revtex-aps.toml"),
    include_str!("../journals/revtex-prl.toml"),
    include_str!("../journals/revtex-aip.toml"),
    include_str!("../journals/elsarticle.toml"),
    include_str!("../journals/aa.toml"),
    include_str!("../journals/mnras.toml"),
    include_str!("../journals/jhep.toml"),
    include_str!("../journals/acmart.toml"),
    include_str!("../journals/ieeetran.toml"),
    include_str!("../journals/svjour3.toml"),
    include_str!("../journals/llncs.toml"),
    include_str!("../journals/jfm.toml"),
    include_str!("../journals/amsart.toml"),
    include_str!("../journals/aastex.toml"),
    include_str!("../journals/epl2.toml"),
];

/// A journal, or a family of journals that share a LaTeX class.
///
/// ```
/// use decker_layout::journal;
///
/// let aps = journal("revtex4-2", &["aps".to_string(), "prl".to_string()]);
/// assert_eq!(aps.name, "Physical Review Letters");
/// assert_eq!(aps.title_block.affiliation, "\\affiliation{#1}");
/// // A class no record names is LaTeX's own `article`.
/// assert_eq!(journal("labreport", &[]).name, "Article");
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Journal {
    /// The name of the journal, or of its publisher, as a person says it.
    pub name: String,
    /// The base layout that gives its page (a name of [`bases()`](crate::bases())). The
    /// page is approximate: the LaTeX export uses the class itself.
    pub base: String,
    /// The class, and what it decides.
    pub latex: JournalClass,
    /// How the export writes the title block.
    pub title_block: TitleBlock,
    /// What the importer reads in the title block.
    pub reading: Reading,
    /// How the entries cited are listed.
    pub bibliography: Bibliography,
}

impl Default for Journal {
    /// LaTeX's `article`.
    fn default() -> Journal {
        Journal {
            name: String::from("Article"),
            base: String::from(crate::model::DEFAULT_BASE),
            latex: JournalClass::default(),
            title_block: TitleBlock::default(),
            reading: Reading::default(),
            bibliography: Bibliography::default(),
        }
    }
}

/// The LaTeX class of a journal, and what it decides.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct JournalClass {
    /// The names of the class: a journal is found by any of them (`revtex4-2`,
    /// `revtex4-1`).
    pub classes: Vec<String>,
    /// A package that makes a plain class this journal's (`jheppub`, loaded by an
    /// `article`); empty for none.
    pub package: String,
    /// The class options this record is chosen by: all of them must be given. Among the
    /// records of a class, the one that asks for the most options that are given wins;
    /// the one that asks for none is the class's usual one.
    pub when: Vec<String>,
    /// The class options that set the text in one column.
    pub one_column: Vec<String>,
    /// The class options that set the text in two columns.
    pub two_columns: Vec<String>,
    /// The class options that put the text on another page than the record's base,
    /// each with the name of the base layout of that page: `acmsmall = "ACM small"`,
    /// `5p = "Elsevier 5p"`. The first option given that is named here wins.
    pub pages: BTreeMap<String, String>,
    /// The packages the export must not load: the class loads them itself, with its own
    /// options, or clashes with them.
    pub not_loaded: Vec<String>,
    /// The class loads `babel` itself: the languages of the document have to be said before it.
    pub loads_babel: bool,
    /// The lines that load a package for this class, by the name of the package, in place of the usual
    /// one: some packages clash with a class unless they are told so.
    pub package_lines: BTreeMap<String, String>,
    /// The environments the class defines itself (`theorem`, `lemma`): the export does
    /// not declare them again.
    pub defines: Vec<String>,
    /// How many levels of headings a class has that numbers none: it knows neither a starred heading nor a
    /// deeper level, and has no appendix; a cross-reference to a heading is its title. 0 for the usual classes.
    pub bare_headings: usize,
    /// Whether the number of an appendix has the word in it, "Appendix A": a reference does not write it again.
    pub says_appendix: bool,
    /// Lines the export writes after the packages, for what they expect of a class and this one has not;
    /// empty for none.
    pub preamble: String,
}

/// How the export writes the authors and their institutions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AuthorsForm {
    /// The way of `article`: the names joined by `\and` in one `\author`, raised numbers
    /// pointing at the institutions written under them. Written by the export's own code;
    /// the templates of authors and institutions are not used.
    #[default]
    Article,
    /// Each author followed by their own institutions (`revtex`, `amsart`, `acmart`):
    /// the template `affiliation` is written after each author, once for each of their
    /// institutions.
    Each,
    /// Authors marked with the numbers of their institutions, which are listed once,
    /// after them (`elsarticle`, `llncs`, `aa`, `jfm`).
    Listed,
}

/// How the export writes the title block: templates, each with its holes (see the
/// module's documentation). The title block is written after `\begin{document}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TitleBlock {
    /// How authors and institutions are written.
    pub form: AuthorsForm,
    /// A line before the whole block (`\begin{frontmatter}`); empty for none.
    pub begin: String,
    /// A line after it (`\end{frontmatter}`); empty for none.
    pub end: String,
    /// How the title is written; `#1` is the title.
    pub title: String,
    /// A footnote of the title, where it is called in it: `#1` its text, `#2` its number, from 1. Empty when the class
    /// takes none there.
    pub title_note: String,
    /// The same footnote, on a line of its own after the title; empty when it is all in `title_note`.
    pub title_note_text: String,
    /// One author: `#1` the name, `#2` the mark of their institutions (template `mark`),
    /// `#3` their e-mail address (template `email`).
    pub author: String,
    /// What marks an author with the numbers of their institutions (`\inst{#1}`): `#1`
    /// the numbers, `1,2`. Empty for authors without institutions.
    pub mark: String,
    /// An e-mail address: `#1` the address.
    pub email: String,
    /// All the authors: `#1` each of them (template `author`), joined by
    /// `author_separator`.
    pub authors: String,
    /// What is between two authors in `authors`.
    pub author_separator: String,
    /// One institution: `#1` its name, `#2` its mark (template `mark`, given its
    /// number); in the form `each`, `#2` is empty.
    pub affiliation: String,
    /// All the institutions, in the form `listed`: `#1` each of them (template
    /// `affiliation`), joined by `affiliation_separator`.
    pub affiliations: String,
    /// What is between two institutions in `affiliations`.
    pub affiliation_separator: String,
    /// The authors and the institutions together: `#1` the authors (template
    /// `authors`), `#2` the institutions (template `affiliations`; empty in the form
    /// `each`), `#3` the names alone, for the top of the pages: "Ana Le Gall and Ben O'Neil", or the
    /// first with "et al." when they are more than two.
    pub people: String,
    /// The date: `#1` the date. Empty when the class has none.
    pub date: String,
    /// The abstract: `#1` its text, `#2` the keywords when `keywords_in_abstract`.
    #[serde(rename = "abstract")]
    pub summary: String,
    /// The keywords: `#1` the words, joined by `keyword_separator`. Empty for a line
    /// that starts with the word "Keywords" in the document's language.
    pub keywords: String,
    /// What is between two keywords.
    pub keyword_separator: String,
    /// The keywords are written inside the abstract (`#2` of its template) rather than
    /// after it.
    pub keywords_in_abstract: bool,
    /// The abstract and the keywords come before `\maketitle`, as the class reads them
    /// there.
    pub abstract_first: bool,
    /// The command that prints the title block; empty when `end` does it.
    pub maketitle: String,
}

impl Default for TitleBlock {
    /// The title block of `article`.
    fn default() -> TitleBlock {
        TitleBlock {
            form: AuthorsForm::Article,
            begin: String::new(),
            end: String::new(),
            title: String::from("\\title{#1}"),
            title_note: String::from("\\footnote{#1}"),
            title_note_text: String::new(),
            author: String::from("\\author{#1}#2#3"),
            mark: String::from("\\textsuperscript{#1}"),
            email: String::from("\\thanks{\\texttt{#1}}"),
            authors: String::from("#1"),
            author_separator: String::from("\n"),
            affiliation: String::from("#2#1"),
            affiliations: String::from("#1"),
            affiliation_separator: String::from("\n"),
            people: String::from("#1\n#2"),
            date: String::from("\\date{#1}"),
            summary: String::from("\\begin{abstract}\n#1\n\\end{abstract}"),
            keywords: String::new(),
            keyword_separator: String::from(", "),
            keywords_in_abstract: false,
            abstract_first: false,
            maketitle: String::from("\\maketitle"),
        }
    }
}

/// What the importer reads in the title block: the names of the commands that mean
/// each thing, without their backslash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Reading {
    /// The commands that name an institution (`affiliation`, `address`).
    pub affiliation: Vec<String>,
    /// The commands that give an author's e-mail address (`email`, `ead`).
    pub email: Vec<String>,
    /// The commands that give the keywords (`keywords`).
    pub keywords: Vec<String>,
    /// The commands written beside an author's name that are not part of it (`inst`,
    /// `corref`). Notes (`\thanks`) and raised text are never part of it either.
    pub marks: Vec<String>,
    /// The arguments of the class's own commands, which the LaTeX reader must know to
    /// read them (it gives a command it does not know no argument): the name of each,
    /// and its signature in the letters of `decker-tex` (`ead = "om"`: an optional
    /// argument, then a mandatory one).
    pub signatures: BTreeMap<String, String>,
}

impl Default for Reading {
    /// What `article` and the classes no record describes are read with: the commands
    /// of the usual packages and of the most common classes.
    fn default() -> Reading {
        let words = |list: &[&str]| list.iter().map(|word| word.to_string()).collect();
        let signatures = [("affil", "om"), ("inst", "m")];
        Reading {
            affiliation: words(&["affiliation", "affil", "address", "institute"]),
            email: words(&["email"]),
            keywords: words(&["keywords"]),
            marks: words(&["inst"]),
            signatures: signatures.iter().map(|(name, letters)| (name.to_string(), letters.to_string())).collect(),
        }
    }
}

/// How the entries cited are listed.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Bibliography {
    /// The citation style on screen, a name Typst knows (`american-physics-society`);
    /// empty to keep the document's.
    pub style: String,
    /// The BibTeX style the export names (`\bibliographystyle{elsarticle-num}`); empty
    /// when the class chooses it itself.
    pub latex: String,
    /// The options of `natbib` when the export loads it (`numbers`); the export does
    /// not load it when `not_loaded` names it.
    pub natbib: String,
    /// The BibTeX style does not tell `natbib` the names and the years of the entries: a citation in the
    /// sentence is written with the names as text, or it would print "(author?)".
    pub nameless: bool,
}

/// The records, `article` first. They are read once.
pub fn journals() -> &'static [Journal] {
    static JOURNALS: OnceLock<Vec<Journal>> = OnceLock::new();
    JOURNALS.get_or_init(|| {
        // A file that cannot be read is left out; a test makes sure none is.
        let mut list: Vec<Journal> = FILES.iter().filter_map(|file| toml::from_str::<Journal>(file).ok()).collect();
        if list.first().is_none_or(|first| !first.latex.classes.iter().any(|class| class == "article")) {
            list.insert(0, Journal::default());
        }
        list
    })
}

/// The record of `article`, used for a class no record names.
pub fn default_journal() -> &'static Journal {
    static DEFAULT: OnceLock<Journal> = OnceLock::new();
    DEFAULT.get_or_init(|| journals().first().cloned().unwrap_or_default())
}

/// The record of a class, given with its options; `article`'s when no record names
/// the class.
pub fn journal(class: &str, options: &[String]) -> &'static Journal {
    let given = |option: &String| options.iter().any(|one| one.trim() == option);
    journals()
        .iter()
        // A journal that is a package is found by its package only.
        .filter(|record| record.latex.package.is_empty())
        .filter(|record| record.latex.classes.iter().any(|name| name == class))
        .filter(|record| record.latex.when.iter().all(given))
        // `max_by_key` keeps the last of equals: `rev` makes it the first in `FILES`.
        .rev()
        .max_by_key(|record| record.latex.when.len())
        .unwrap_or_else(|| default_journal())
}

/// The record of a journal that is a package loaded by a plain class (`jheppub`).
pub fn journal_of_package(package: &str) -> Option<&'static Journal> {
    journals().iter().find(|record| !record.latex.package.is_empty() && record.latex.package == package)
}

impl LatexClass {
    /// The record of the journal this class is: that of a journal package its preamble
    /// loads, else that of its name and options.
    ///
    /// ```
    /// use decker_layout::LatexClass;
    ///
    /// let jhep = LatexClass { name: "article".into(), preamble: "\\usepackage{jheppub}".into(), ..LatexClass::default() };
    /// assert_eq!(jhep.journal().name, "Journal of High Energy Physics");
    /// assert_eq!(LatexClass::default().journal().name, "Article");
    /// ```
    pub fn journal(&self) -> &'static Journal {
        let loaded = journals().iter().find(|record| {
            let package = &record.latex.package;
            !package.is_empty() && self.preamble.contains(&format!("{{{package}}}"))
        });
        loaded.unwrap_or_else(|| journal(&self.name, &self.options))
    }
}

impl Journal {
    /// Whether this is the record of `article`, the default.
    pub fn is_default(&self) -> bool {
        self == default_journal()
    }

    /// The layout of a document written with this journal's class: the journal's base,
    /// its columns and its size of type as the options of `class` set them, and the
    /// class kept for the LaTeX export.
    ///
    /// ```
    /// use decker_layout::{journal, LatexClass};
    ///
    /// let class = LatexClass { name: "revtex4-2".into(), options: vec!["aps".into(), "preprint".into()], ..LatexClass::default() };
    /// let layout = journal(&class.name, &class.options).layout(&class);
    /// assert_eq!((layout.base.as_str(), layout.page.columns), ("APS (REVTeX)", 1));
    /// assert_eq!(layout.output.latex_class, class);
    /// ```
    pub fn layout(&self, class: &LatexClass) -> Layout {
        // An option may choose another page of the class (`acmsmall`).
        let page = class.options.iter().find_map(|option| self.latex.pages.get(option.trim()));
        let mut layout = newest_base(page.unwrap_or(&self.base)).cloned().unwrap_or_default();
        let given = |list: &[String]| class.options.iter().any(|option| list.contains(&option.trim().to_string()));
        if given(&self.latex.one_column) {
            layout.page.columns = 1;
        } else if given(&self.latex.two_columns) {
            layout.page.columns = 2;
        }
        // `10pt`, `11pt`, `12pt`: the options of size every class knows.
        let size = class.options.iter().find_map(|option| option.trim().strip_suffix("pt")?.parse::<f64>().ok());
        if let Some(size) = size {
            layout.text.size = Length::points_of(size);
        }
        if !self.bibliography.style.is_empty() {
            layout.citations.style = self.bibliography.style.clone();
        }
        layout.output.latex_class = class.clone();
        layout
    }
}

/// Fills the holes `#1`, `#2`, `#3`… of a template with `values`, in one pass, so
/// that a `#` inside a value is left as it is. A hole with no value is left empty.
///
/// ```
/// use decker_layout::fill;
///
/// assert_eq!(fill("\\author[#2]{#1}", &["Ana", "1,2"]), "\\author[1,2]{Ana}");
/// assert_eq!(fill("#1#2", &["Issue \\#2"]), "Issue \\#2");
/// ```
pub fn fill(template: &str, values: &[&str]) -> String {
    let mut out = String::with_capacity(template.len());
    // `peekable` lets the loop look at the character after a `#` without taking it.
    let mut characters = template.chars().peekable();
    while let Some(character) = characters.next() {
        let hole = characters.peek().and_then(|next| next.to_digit(10)).filter(|_| character == '#');
        match hole {
            Some(number) => {
                characters.next();
                // The holes count from 1; the values from 0.
                let index = (number as usize).saturating_sub(1);
                out.push_str(values.get(index).copied().unwrap_or_default());
            }
            None => out.push(character),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bases::base;

    /// The records are put inside the program as they are in the checkout. Git for Windows
    /// writes text files with Windows line ends (`\r\n`) unless told otherwise, which put a
    /// `\r` at the end of every line the LaTeX export writes from a template. The repository
    /// says otherwise (`kit/.gitattributes`); this says when a checkout did not listen.
    #[test]
    fn the_records_have_plain_line_ends() {
        for text in FILES {
            assert!(
                !text.contains('\r'),
                "a record has Windows line ends: the checkout ignored kit/.gitattributes (see docs/dev/installer.md)"
            );
        }
    }

    #[test]
    fn every_file_is_a_record_with_a_base_and_a_class() {
        for file in FILES {
            let record: Journal = toml::from_str(file).unwrap_or_else(|error| panic!("{error}\nin:\n{file}"));
            assert!(base(&record.base, 1).is_some(), "{}: no base `{}`", record.name, record.base);
            for (option, page) in &record.latex.pages {
                assert!(base(page, 1).is_some(), "{}: no base `{page}` for `{option}`", record.name);
            }
            assert!(!record.latex.classes.is_empty(), "{}: no class", record.name);
            for (name, letters) in &record.reading.signatures {
                // The letters of `decker-tex`: a star, optional and mandatory arguments.
                assert!(letters.chars().all(|letter| "som".contains(letter)), "{}: `{name} = {letters}`", record.name);
            }
        }
        assert_eq!(journals().len(), FILES.len());
        assert!(journals()[0].is_default() && journals()[0].latex.classes[0] == "article");
    }

    #[test]
    fn every_file_of_the_folder_is_listed() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("journals");
        let count = std::fs::read_dir(folder).unwrap().filter(|entry| entry.is_ok()).count();
        assert_eq!(count, FILES.len(), "a file of `journals/` is missing from `FILES`");
    }

    #[test]
    fn a_class_is_found_with_the_options_that_matter() {
        let options = |list: &[&str]| list.iter().map(|option| option.to_string()).collect::<Vec<String>>();
        assert_eq!(journal("revtex4-2", &options(&["aps", "reprint"])).name, "Physical Review (APS)");
        assert_eq!(journal("revtex4-1", &options(&["aps", "prl"])).name, "Physical Review Letters");
        assert_eq!(journal("revtex4-2", &options(&["aip"])).name, "AIP Publishing");
        assert_eq!(journal("elsarticle", &[]).base, "Elsevier article");
        assert!(journal("article", &options(&["twocolumn"])).is_default());
        assert!(journal("nothing-known", &[]).is_default());
        assert_eq!(
            journal_of_package("jheppub").map(|record| record.name.as_str()),
            Some("Journal of High Energy Physics")
        );
    }

    #[test]
    fn the_options_of_the_class_set_the_columns_and_the_size() {
        let class = |name: &str, options: &[&str]| LatexClass {
            name: name.to_string(),
            options: options.iter().map(|option| option.to_string()).collect(),
            preamble: String::new(),
        };
        let elsevier = class("elsarticle", &["5p", "10pt"]);
        let layout = elsevier.journal().layout(&elsevier);
        assert_eq!((layout.page.columns, layout.text.size), (2, Length::points_of(10.0)));
        let mnras = class("mnras", &["onecolumn"]);
        assert_eq!(mnras.journal().layout(&mnras).page.columns, 1);
        let aps = class("revtex4-2", &[]);
        let layout = aps.journal().layout(&aps);
        assert_eq!((layout.page.columns, layout.citations.style.as_str()), (2, "american-physics-society"));
    }

    #[test]
    fn an_option_of_the_class_may_choose_another_page() {
        let class = |name: &str, options: &[&str]| LatexClass {
            name: name.to_string(),
            options: options.iter().map(|option| option.to_string()).collect(),
            preamble: String::new(),
        };
        let small = class("acmart", &["acmsmall"]);
        let layout = small.journal().layout(&small);
        assert_eq!((layout.base.as_str(), layout.page.columns), ("ACM small", 1));
        assert_eq!(layout.output.latex_class, small);
        let elsevier = class("elsarticle", &["final", "5p", "times"]);
        let layout = elsevier.journal().layout(&elsevier);
        assert_eq!((layout.base.as_str(), layout.page.columns), ("Elsevier 5p", 2));
        assert_eq!(layout.text.size, Length::points_of(10.0));
    }

    #[test]
    fn a_template_is_filled_once() {
        assert_eq!(fill("\\inst{#1}", &["1,2"]), "\\inst{1,2}");
        assert_eq!(fill("#1 and #3", &["a"]), "a and ");
        assert_eq!(fill("50\\# of #1", &["#1"]), "50\\# of #1");
    }
}

//! What a LaTeX class wants: how its title block is written, where
//! `\maketitle` goes, how it cites, how its floats are laid out. One
//! [`DocumentClass`] per class; [`class_named`] picks it. A new class
//! is a type implementing the trait and a line in [`class_named`]; the
//! journal classes are in [`super::journals`].

use super::journals::{Acmart, Amsart, Elsarticle, Ieeetran, Llncs, Revtex, Svjour3};
use super::text::escape;

/// An author, ready to be written.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TitleAuthor {
    /// The name, as LaTeX.
    pub name: String,
    /// The name as typed (for a running head).
    pub plain: String,
    /// Numbers of the affiliations, from 1.
    pub affiliations: Vec<usize>,
    /// The address, as LaTeX; empty for none.
    pub email: String,
    pub corresponding: bool,
}

/// The title block, its texts already LaTeX (escaped, maths and
/// citations converted).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TitleBlock {
    pub title: String,
    /// The title as typed (for a running head).
    pub plain_title: String,
    pub authors: Vec<TitleAuthor>,
    pub affiliations: Vec<String>,
    pub abstract_text: String,
    pub keywords: Vec<String>,
    /// Empty for none.
    pub date: String,
    /// `en`, `fr`…; empty when not given.
    pub language: String,
}

/// A package to load, with its options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    pub name: &'static str,
    pub options: &'static str,
}

impl Package {
    pub fn new(name: &'static str) -> Self {
        Self { name, options: "" }
    }

    pub fn with(name: &'static str, options: &'static str) -> Self {
        Self { name, options }
    }

    /// Its `\usepackage` line.
    pub fn line(&self) -> String {
        if self.options.is_empty() {
            format!("\\usepackage{{{}}}", self.name)
        } else {
            format!("\\usepackage[{}]{{{}}}", self.options, self.name)
        }
    }
}

/// How a class cites.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Citations {
    /// The package citing needs, if the class does not bring it.
    pub package: Option<Package>,
    /// The command of a citation in a text: `cite`, `citep`.
    pub command: &'static str,
    /// The BibTeX style (`\bibliographystyle`).
    pub style: &'static str,
    /// A line of the preamble citing needs (`\biboptions{authoryear}`);
    /// empty for none.
    pub setup: &'static str,
}

/// The document's style puts authors and years in the text, not numbers.
pub(super) fn author_date(style: &str) -> bool {
    matches!(style, "apa" | "chicago-author-date" | "chicago-notes" | "mla" | "harvard-cite-them-right")
}

/// What a block refers to: the word a class may want before its number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Referred {
    Section,
    /// A level 1 heading when they are chapters.
    Chapter,
    /// A section of the appendices.
    Appendix,
    Equation,
    Figure,
    Table,
    Listing,
    /// A theorem-like block, by its kind (`lemma`).
    Theorem(&'static str),
}

/// A LaTeX class, as the export needs to know it.
pub trait DocumentClass {
    /// The class name (`\documentclass{name}`).
    fn name(&self) -> &str;

    /// The packages its title block and structure need.
    fn packages(&self, _title: &TitleBlock) -> Vec<Package> {
        vec![]
    }

    /// The packages the class loads itself, or that clash with what it
    /// loads: they are not loaded again.
    fn brings(&self) -> &'static [&'static str] {
        &[]
    }

    /// What the class asks of the title block that the document lacks.
    fn warnings(&self, _title: &TitleBlock) -> Vec<String> {
        vec![]
    }

    /// The class chooses its fonts and their encoding itself.
    fn sets_fonts(&self) -> bool {
        false
    }

    /// The text's language is given to babel.
    fn babel(&self) -> bool {
        true
    }

    /// hyperref is loaded (links for references and citations).
    fn hyperref(&self) -> bool {
        true
    }

    /// How it cites, for the document's citation style (a Typst style
    /// name, see `deck_core::cite::STYLES`).
    fn citations(&self, style: &str) -> Citations;

    /// The title block's lines of the preamble.
    fn title(&self, title: &TitleBlock) -> String;

    /// What starts the document, after `\begin{document}`: `\maketitle`,
    /// the abstract, the keywords.
    fn front(&self, title: &TitleBlock) -> String;

    /// The command of a heading of `level` (1 is the highest).
    fn heading(&self, level: u8) -> &'static str {
        match level {
            0 | 1 => "section",
            2 => "subsection",
            3 => "subsubsection",
            4 => "paragraph",
            _ => "subparagraph",
        }
    }

    /// What starts the appendices, before their first section.
    fn appendix(&self) -> &'static str {
        "\\appendix"
    }

    /// Where floats may go (`[htbp]`); empty for the class's own choice.
    fn float_placement(&self) -> &'static str {
        "[htbp]"
    }

    /// A table's caption is above it.
    fn table_caption_above(&self) -> bool {
        true
    }

    /// A reference to a labelled block (`label` is ready for `\ref`), with
    /// its name as on the typeset page (Section 1, Figure 2, Table 3; an
    /// equation is its number in parentheses), in the document's language.
    fn reference(&self, to: Referred, label: &str, language: &str) -> String {
        let french = language.starts_with("fr");
        let word = match to {
            Referred::Equation => return format!("\\eqref{{{label}}}"),
            Referred::Section => "Section",
            Referred::Chapter => deck_core::paper::chapter_word(language),
            Referred::Appendix => deck_core::paper::appendix_word(language),
            Referred::Figure => "Figure",
            Referred::Table if french => "Tableau",
            Referred::Table => "Table",
            Referred::Listing => "Listing",
            Referred::Theorem(kind) => {
                return format!("{}~\\ref{{{label}}}", deck_core::paper::theorem_word(kind, language));
            }
        };
        format!("{word}~\\ref{{{label}}}")
    }
}

/// The class of a name: the ones known, else one written like `article`
/// under that name.
pub fn class_named(name: &str, options: &[String]) -> Box<dyn DocumentClass> {
    match name {
        "jfm" => Box::new(Jfm),
        "elsarticle" => Box::new(Elsarticle),
        "revtex4" | "revtex4-1" | "revtex4-2" => Box::new(Revtex { name: name.into() }),
        "IEEEtran" => Box::new(Ieeetran { conference: options.iter().any(|o| o.trim() == "conference") }),
        "llncs" => Box::new(Llncs),
        "amsart" | "amsproc" => Box::new(Amsart { name: name.into() }),
        "acmart" => Box::new(Acmart),
        "svjour3" => Box::new(Svjour3),
        "" => Box::new(Article { name: "article".into() }),
        other => Box::new(Article { name: other.into() }),
    }
}

/// The word before the keywords, in the text's language.
fn keywords_word(language: &str) -> &'static str {
    match language.split(['-', '_']).next().unwrap_or("") {
        "fr" => "Mots-clés :",
        "de" => "Schlagwörter:",
        "es" => "Palabras clave:",
        "it" => "Parole chiave:",
        _ => "Keywords:",
    }
}

pub(super) fn numbers(list: &[usize]) -> String {
    list.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(",")
}

/// `article` and the classes written like it (`report`, an unknown one):
/// `\title`, authors and affiliations with authblk, `\date`, `\maketitle`,
/// then the `abstract` environment and a line of keywords.
pub struct Article {
    pub name: String,
}

impl DocumentClass for Article {
    fn name(&self) -> &str {
        &self.name
    }

    fn packages(&self, title: &TitleBlock) -> Vec<Package> {
        if title.affiliations.is_empty() {
            vec![]
        } else {
            vec![Package::new("authblk")]
        }
    }

    /// Numbered styles cite with LaTeX's `\cite`; author–date ones with
    /// natbib's `\citep`.
    fn citations(&self, style: &str) -> Citations {
        let natbib =
            |style| Citations { package: Some(Package::with("natbib", "round")), command: "citep", style, setup: "" };
        let numbered = |style| Citations { package: None, command: "cite", style, setup: "" };
        match style {
            "apa" => natbib("apalike"),
            other if author_date(other) => natbib("plainnat"),
            "ieee" => numbered("ieeetr"),
            _ => numbered("unsrt"),
        }
    }

    fn title(&self, title: &TitleBlock) -> String {
        let mut out = format!("\\title{{{}}}\n", title.title);
        let with_affiliations = !title.affiliations.is_empty();
        let mut names = vec![];
        for a in &title.authors {
            let mut name = a.name.clone();
            if !a.email.is_empty() {
                let what = if a.corresponding { "Corresponding author: " } else { "" };
                name.push_str(&format!("\\thanks{{{what}\\texttt{{{}}}}}", a.email));
            }
            if !with_affiliations {
                names.push(name);
            } else if a.affiliations.is_empty() {
                out.push_str(&format!("\\author{{{name}}}\n"));
            } else {
                out.push_str(&format!("\\author[{}]{{{name}}}\n", numbers(&a.affiliations)));
            }
        }
        if !with_affiliations {
            out.push_str(&format!("\\author{{{}}}\n", names.join(" \\and ")));
        }
        for (i, text) in title.affiliations.iter().enumerate() {
            out.push_str(&format!("\\affil[{}]{{{text}}}\n", i + 1));
        }
        out.push_str(&format!("\\date{{{}}}\n", title.date));
        out
    }

    fn front(&self, title: &TitleBlock) -> String {
        let mut out = String::new();
        if !title.title.is_empty() || !title.authors.is_empty() {
            out.push_str("\\maketitle\n\n");
        }
        if !title.abstract_text.is_empty() {
            out.push_str(&format!("\\begin{{abstract}}\n{}\n\\end{{abstract}}\n\n", title.abstract_text));
        }
        if !title.keywords.is_empty() {
            out.push_str(&format!(
                "\\noindent\\textbf{{{}}} {}\n\n",
                escape(keywords_word(&title.language)),
                title.keywords.join(", ")
            ));
        }
        out
    }
}

/// The Journal of Fluid Mechanics (`jfm.cls`, Cambridge University
/// Press), after the journal's template: one `\author` with `\aff` marks
/// and `\corresp`, one `\affiliation`, `\maketitle` before the abstract,
/// a `keywords` environment, natbib citations in the `jfm` style.
pub struct Jfm;

impl Jfm {
    /// `A. Lovelace` for `Ada Lovelace`: the running head's names.
    pub(super) fn short_name(name: &str) -> String {
        let words: Vec<&str> = name.split_whitespace().collect();
        let Some((last, first)) = words.split_last() else { return String::new() };
        let mut out = String::new();
        for w in first {
            // `Jean-Pierre` is `J.-P.`.
            let initials: Vec<String> =
                w.split('-').filter_map(|p| p.chars().next()).map(|c| format!("{c}.")).collect();
            out.push_str(&initials.join("-"));
            out.push(' ');
        }
        out.push_str(last);
        out
    }

    /// Names in a sentence: `A, B and C`, with what goes between two names
    /// and before the last one.
    pub(super) fn enumerate(names: &[String], comma: &str, and: &str) -> String {
        match names.split_last() {
            None => String::new(),
            Some((last, [])) => last.clone(),
            Some((last, others)) => format!("{}{and}{last}", others.join(comma)),
        }
    }
}

impl DocumentClass for Jfm {
    fn name(&self) -> &str {
        "jfm"
    }

    fn sets_fonts(&self) -> bool {
        true
    }

    fn babel(&self) -> bool {
        false
    }

    fn hyperref(&self) -> bool {
        false
    }

    /// The journal's own style, whatever the document's.
    fn citations(&self, _style: &str) -> Citations {
        Citations { package: Some(Package::new("natbib")), command: "citep", style: "jfm", setup: "" }
    }

    fn title(&self, title: &TitleBlock) -> String {
        let mut out = String::new();
        if !title.plain_title.is_empty() {
            out.push_str(&format!("\\shorttitle{{{}}}\n", escape(&title.plain_title)));
        }
        if !title.authors.is_empty() {
            let short: Vec<String> = title.authors.iter().map(|a| Self::short_name(&a.plain)).collect();
            out.push_str(&format!("\\shortauthor{{{}}}\n", escape(&Self::enumerate(&short, ", ", " and "))));
        }
        out.push_str(&format!("\n\\title{{{}}}\n\n", title.title));
        let authors: Vec<String> = title
            .authors
            .iter()
            .map(|a| {
                let mut name = a.name.clone();
                if !a.affiliations.is_empty() {
                    name.push_str(&format!("\\aff{{{}}}", numbers(&a.affiliations)));
                }
                if a.corresponding && !a.email.is_empty() {
                    name.push_str(&format!("\n  \\corresp{{\\email{{{}}}}}", a.email));
                }
                name
            })
            .collect();
        out.push_str(&format!("\\author{{{}}}\n\n", Self::enumerate(&authors, ",\n  ", "\n  \\and ")));
        if !title.affiliations.is_empty() {
            let lines: Vec<String> =
                title.affiliations.iter().enumerate().map(|(i, text)| format!("\\aff{{{}}}{text}", i + 1)).collect();
            out.push_str(&format!("\\affiliation{{{}}}\n", lines.join("\n")));
        }
        if !title.date.is_empty() {
            out.push_str(&format!("\\date{{{}}}\n", title.date));
        }
        out
    }

    fn front(&self, title: &TitleBlock) -> String {
        let mut out = String::from("\\maketitle\n\n");
        if !title.abstract_text.is_empty() {
            out.push_str(&format!("\\begin{{abstract}}\n{}\n\\end{{abstract}}\n\n", title.abstract_text));
        }
        if !title.keywords.is_empty() {
            out.push_str(&format!("\\begin{{keywords}}\n{}\n\\end{{keywords}}\n\n", title.keywords.join(", ")));
        }
        out
    }

    fn heading(&self, level: u8) -> &'static str {
        match level {
            0 | 1 => "section",
            2 => "subsection",
            _ => "subsubsection",
        }
    }

    fn float_placement(&self) -> &'static str {
        ""
    }

    fn table_caption_above(&self) -> bool {
        false
    }
}

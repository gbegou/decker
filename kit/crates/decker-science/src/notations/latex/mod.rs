//! The LaTeX file made from a set of notations.
//!
//! [`NotationSet::to_latex`] writes a file to `\input` in a preamble: each style a command
//! of one argument, each notation a command usable in text and in math, and the lists for
//! one of two families of packages ([`LatexTarget`]):
//!
//! | File | Writes |
//! |---|---|
//! | `mod.rs` (this file) | the commands, and what both targets share |
//! | `nomencl.rs` | the nomenclature for `nomencl`, the acronyms for `acro` |
//! | `glossaries.rs` | everything for `glossaries-extra` |

mod glossaries;
mod nomencl;

use std::fmt::Write as _;

use super::lists::Section;
use super::model::{Notation, NotationSet, Translated};
use super::names::flat_name;
use super::references::{next_reference, Item};
use super::{NotationError, NOTATIONS_FILE};

/// The LaTeX packages the lists are written for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LatexTarget {
    /// `nomencl` for the notations, `acro` for the acronyms.
    // `#[default]` marks the variant `LatexTarget::default()` gives.
    #[default]
    NomenclAcro,
    /// `glossaries-extra` for everything, one glossary per group.
    Glossaries,
}

/// The commands that print the headings of the lists; `\providecommand` lets a document
/// define its own before the file is read.
const HEADINGS: &str = r"\providecommand{\notationtoplevel}{section}
\providecommand{\notationsublevel}{subsection}
\providecommand{\notationheading}[2]{\csname #1\endcsname*{#2}}";

/// A section that is printed, with where it stands in the list.
///
/// LaTeX lists have two levels: the top-level sections, and the subsections of each.
struct Leaf<'a> {
    /// The section.
    section: &'a Section<'a>,
    /// 1 for a top-level section, 2 for a subsection.
    depth: u8,
    /// For a subsection: whether it is the first thing printed of its parent, which then
    /// has no entries of its own, so that the parent's title is still to print.
    first: bool,
}

/// The sections to print, in order: each top-level section that has entries of its own,
/// then its subsections.
fn leaves<'a>(sections: &'a [Section<'a>]) -> Vec<Leaf<'a>> {
    let mut out = vec![];
    for section in sections {
        if !section.entries.is_empty() {
            out.push(Leaf { section, depth: 1, first: true });
        }
        // `enumerate` numbers the subsections from 0 as it goes through them.
        for (index, sub) in section.subsections.iter().enumerate() {
            out.push(Leaf { section: sub, depth: 2, first: index == 0 && section.entries.is_empty() });
        }
    }
    out
}

/// The name of the list of a section for the packages (an `acro` tag, a glossary).
fn group_tag(section: &Section<'_>) -> String {
    format!("notation-{}", section.group.map_or("none", |group| group.key.as_str()))
}

/// A notation as used in a list: its command, with a dot for each argument.
fn call(notation: &Notation) -> String {
    format!("\\{}{}", flat_name(&notation.name), "{\\cdot}".repeat(usize::from(notation.arguments)))
}

/// A set being written in one language for one target.
struct Writer<'a> {
    /// The set.
    set: &'a NotationSet,
    /// The language of the descriptions, titles and acronyms.
    language: &'a str,
    /// The language used where a text is not translated.
    default: &'a str,
    /// The command that prints an acronym: `ac` (acro) or `gls` (glossaries).
    acronym_command: &'static str,
    /// The command that defines the commands: `newcommand`, `renewcommand`…
    definition: &'a str,
}

impl Writer<'_> {
    /// `text` (LaTeX) with its references `@{name}` written for LaTeX: the command
    /// (`{\delta}`, `\norm` for one with arguments) or the acronym (`\ac{cfd}`,
    /// `\gls{cfd}`).
    fn expand(&self, text: &str) -> String {
        let mut out = String::new();
        let mut rest = text;
        while let Some((before, name, after)) = next_reference(rest) {
            out.push_str(before);
            rest = after;
            let flat = flat_name(name);
            match self.set.item(name) {
                Some(Item::Acronym(_)) => {
                    let _ = write!(out, "\\{}{{{flat}}}", self.acronym_command);
                }
                // Arguments follow a command that takes some; braces keep the spaces
                // after the others.
                Some(item) if item.takes_arguments() => {
                    let _ = write!(out, "\\{flat}");
                }
                _ => {
                    let _ = write!(out, "{{\\{flat}}}");
                }
            }
        }
        out.push_str(rest);
        out
    }

    /// The symbol of a notation in the language of the writer, else in the default one.
    fn symbol(&self, notation: &Notation) -> String {
        notation.symbol.resolve(self.language, self.default).map(|found| self.expand(&found.latex)).unwrap_or_default()
    }

    /// A translated text in the language of the writer; empty without one.
    fn text(&self, text: &Translated) -> String {
        text.resolve(self.language, self.default).map(|found| self.expand(&found.latex)).unwrap_or_default()
    }

    /// The title of a section; empty for the section without a group.
    fn title(&self, section: &Section<'_>) -> String {
        section.group.map(|group| self.text(&group.title)).unwrap_or_default()
    }

    /// The title of the top-level section a subsection belongs to.
    fn parent_title(&self, sections: &[Section<'_>], section: &Section<'_>) -> String {
        let parent = section.key().rsplit_once('.').map_or("", |(parent, _)| parent);
        let found = sections.iter().find(|s| s.group.is_some_and(|group| group.key == parent));
        found.map(|s| self.title(s)).unwrap_or_default()
    }

    /// The comment that opens the file: what it is and how to use it.
    fn header(&self, target: LatexTarget) -> Vec<String> {
        let language = self.language;
        let (packages, usage): (&str, &[&str]) = match target {
            LatexTarget::NomenclAcro => (
                "nomencl and acro",
                &[
                    r"% In the preamble, after \usepackage{nomencl}, \makenomenclature and",
                    r"% \usepackage{acro}: \input{<this file>}. In the document: \velocity,",
                    r"% \ac{cfd}, and where the lists go: \notationnomenclature\printnomenclature",
                    r"% and \notationacronyms.",
                ],
            ),
            LatexTarget::Glossaries => (
                "glossaries-extra",
                &[
                    r"% In the preamble, after \usepackage[nomain]{glossaries-extra}:",
                    r"% \input{<this file>}. In the document: \velocity, \gls{cfd}, and where the",
                    r"% lists go: \notationglossaries.",
                ],
            ),
        };
        let mut lines = vec![format!(
            "% Notations in {language}, for {packages}, generated by decker from {NOTATIONS_FILE}: edit that file, not this one."
        )];
        lines.extend(usage.iter().map(|line| line.to_string()));
        lines
    }

    /// The commands of the styles and of the notations, each after those it uses.
    fn definitions(&self, lines: &mut Vec<String>) {
        let definition = self.definition;
        for item in self.set.ordered() {
            match item {
                Item::Style(style) => lines.push(format!(
                    "\\{definition}{{\\{}}}[1]{{\\ensuremath{{{}}}}}",
                    flat_name(&style.name),
                    self.expand(&style.template.latex)
                )),
                Item::Notation(notation) => {
                    let body = self.symbol(notation);
                    let body = if notation.style.is_empty() {
                        body
                    } else {
                        format!("\\{}{{{body}}}", flat_name(&notation.style))
                    };
                    let arguments =
                        if notation.arguments > 0 { format!("[{}]", notation.arguments) } else { String::new() };
                    lines.push(format!(
                        "\\{definition}{{\\{}}}{arguments}{{\\ensuremath{{{body}}}}}",
                        flat_name(&notation.name)
                    ));
                }
                // An acronym is not a command: the packages define it, with the lists.
                Item::Acronym(_) => {}
            }
        }
    }

    /// The headings printed before the list of `leaf`, in the command that prints the
    /// lists: the title of its section, after the title of its parent when the parent
    /// has printed nothing yet.
    fn headings(&self, sections: &[Section<'_>], leaf: &Leaf<'_>, lines: &mut Vec<String>) {
        if leaf.section.group.is_none() {
            return;
        }
        if leaf.depth == 2 && leaf.first {
            let title = self.parent_title(sections, leaf.section);
            lines.push(format!("  \\notationheading{{\\notationtoplevel}}{{{title}}}%"));
        }
        let level = if leaf.depth == 1 { r"\notationtoplevel" } else { r"\notationsublevel" };
        lines.push(format!("  \\notationheading{{{level}}}{{{}}}%", self.title(leaf.section)));
    }
}

impl NotationSet {
    /// The LaTeX file of the set, in `language` (the default one when empty or unknown):
    /// each style a command of one argument, each notation a command usable in text and
    /// math (`\newcommand{\velocity}{\ensuremath{\vect{u}}}`), and the lists for `target`.
    ///
    /// With nomencl and acro: `\notationnomenclature` declares the nomenclature entries
    /// (before `\printnomenclature`), acronyms are `\ac{cfd}` and `\notationacronyms`
    /// prints their lists. With glossaries-extra: acronyms are `\gls{cfd}` and
    /// `\notationglossaries` prints every list. `definition` is the defining command
    /// (`newcommand` when empty, `renewcommand`, `providecommand`…).
    ///
    /// ```
    /// use decker_science::notations::{LatexTarget, NotationSet};
    ///
    /// let set = NotationSet::from_toml("[notations.depth]\nsymbol = 'h'\ndescription = 'Depth'\n")?;
    /// let latex = set.to_latex("en", LatexTarget::NomenclAcro, "")?;
    /// assert!(latex.contains(r"\newcommand{\depth}{\ensuremath{h}}"));
    /// assert!(latex.contains(r"\nomenclature[depth]{$\depth$}{Depth}%"));
    /// # Ok::<(), decker_science::NotationError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`NotationError::TooManyGroups`] for nomencl when more than 25 groups have
    /// notations: it tells groups apart by one letter.
    pub fn to_latex(&self, language: &str, target: LatexTarget, definition: &str) -> Result<String, NotationError> {
        let default = self.default_language();
        let writer = Writer {
            set: self,
            language: if self.languages.iter().any(|l| l == language) { language } else { default },
            default,
            acronym_command: if target == LatexTarget::NomenclAcro { "ac" } else { "gls" },
            definition: if definition.is_empty() { "newcommand" } else { definition },
        };
        let mut lines = writer.header(target);
        lines.push(String::new());
        lines.push("% Styles and notations".into());
        writer.definitions(&mut lines);
        lines.push(String::new());
        lines.push(HEADINGS.into());
        lines.push(String::new());
        match target {
            LatexTarget::NomenclAcro => {
                nomencl::nomenclature(&writer, &mut lines)?;
                nomencl::acronyms(&writer, &mut lines);
            }
            LatexTarget::Glossaries => glossaries::glossaries(&writer, &mut lines),
        }
        Ok(lines.join("\n") + "\n")
    }
}

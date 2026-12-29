//! The lists for the package `glossaries-extra`: notations and acronyms together, one
//! glossary per group.
//!
//! The package is told to keep the order the entries are written in, which is decker's own: the
//! lists of the LaTeX file are in the order of those of the pages, and no outside program
//! (`makeglossaries`) has to be run.

use super::super::lists::Listed;
use super::super::model::{Acronym, Notation};
use super::super::names::flat_name;
use super::{call, group_tag, leaves, Writer};

/// The settings of the package: the lists are sorted by LaTeX itself, without an outside
/// program, in the order the entries are defined in (which is that of the set, see
/// [`glossaries`]); an acronym prints "long (short)" at its first use, an abbreviation
/// never its long form.
const SETTINGS: [&str; 5] = [
    "% Glossaries (glossaries-extra), one per group, sorted in their order of definition",
    r"\makenoidxglossaries",
    r"\setabbreviationstyle[acronym]{long-short}",
    r"\setabbreviationstyle[abbreviation]{short-nolong}",
    r"\glssetcategoryattribute{abbreviation}{discardperiod}{true}",
];

/// Writes the glossaries: one per section, their entries, then `\notationglossaries`,
/// which prints them all.
pub(super) fn glossaries(writer: &Writer<'_>, lines: &mut Vec<String>) {
    let sections = writer.set.sections(true, true);
    let all = leaves(&sections);
    lines.extend(SETTINGS.map(String::from));
    for leaf in &all {
        lines.push(format!("\\newglossary*{{{}}}{{{}}}", group_tag(leaf.section), writer.title(leaf.section)));
    }
    for leaf in &all {
        let glossary = group_tag(leaf.section);
        for (rank, listed) in leaf.section.entries.iter().enumerate() {
            let sort = super::sort_text(rank);
            lines.push(match listed {
                Listed::Notation(notation) => notation_entry(writer, &glossary, &sort, notation),
                Listed::Acronym(acronym) => acronym_entry(writer, &glossary, &sort, acronym),
            });
        }
    }
    lines.push(r"\newcommand{\notationglossaries}{%".into());
    // Entries the document never uses are listed too.
    lines.push(r"  \glsaddallunused".into());
    for leaf in &all {
        writer.headings(&sections, leaf, lines);
        // Notations have a column more than acronyms, for their units.
        let has_notations = leaf.section.entries.iter().any(|listed| matches!(listed, Listed::Notation(_)));
        let style = if has_notations { "long4col" } else { "long" };
        lines.push(format!(
            "  {{\\renewcommand*{{\\glossarysection}}[2][]{{}}\\printnoidxglossary[type={}, sort=def, style={style}, nonumberlist]}}%",
            group_tag(leaf.section)
        ));
    }
    lines.push("}".into());
}

/// The entry of a notation in the glossary `glossary`.
fn notation_entry(writer: &Writer<'_>, glossary: &str, sort: &str, notation: &Notation) -> String {
    let mut fields = vec![
        format!("type={glossary}"),
        format!("name={{${}$}}", call(notation)),
        format!("description={{{}}}", writer.text(&notation.description)),
        format!("sort={{{sort}}}"),
    ];
    let units = writer.text(&notation.units);
    if !units.is_empty() {
        fields.push(format!("symbol={{{units}}}"));
    }
    format!("\\newglossaryentry{{{}}}{{{}}}", flat_name(&notation.name), fields.join(", "))
}

/// The entry of an acronym or of an abbreviation in the glossary `glossary`.
fn acronym_entry(writer: &Writer<'_>, glossary: &str, sort: &str, acronym: &Acronym) -> String {
    let command = if acronym.abbreviation { "newabbreviation" } else { "newacronym" };
    let mut options = vec![format!("type={glossary}"), format!("sort={{{sort}}}")];
    if acronym.abbreviation {
        options.push("category=abbreviation".into());
    }
    let description = writer.text(&acronym.description);
    if !description.is_empty() {
        options.push(format!("description={{{description}}}"));
    }
    format!(
        "\\{command}[{}]{{{}}}{{{}}}{{{}}}",
        options.join(", "),
        flat_name(&acronym.name),
        writer.used_text(&acronym.short),
        writer.used_text(&acronym.long)
    )
}

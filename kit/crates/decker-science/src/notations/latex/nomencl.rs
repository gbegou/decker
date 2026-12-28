//! The lists for the packages `nomencl` (the nomenclature) and `acro` (the acronyms).
//!
//! They are for the journals that take these two. `nomencl` sorts by itself, by a text given with each
//! entry: decker writes texts that give its own order.

use std::fmt::Write as _;

use super::super::lists::{Listed, Section};
use super::super::model::{Acronym, Notation};
use super::super::names::flat_name;
use super::super::NotationError;
use super::{call, group_tag, leaves, Leaf, Writer};

/// How many groups nomencl can tell apart: the letters B to Z (A is for the notations
/// without a group).
const MOST_GROUPS: usize = 25;

/// Writes the nomenclature: the titles of the groups, then `\notationnomenclature`, which
/// declares every entry.
///
/// nomencl sorts its entries by a text given with each (`[B001]`) and starts a new
/// group when the first letter of that text changes. So each section gets a letter, and a
/// command named after the letter prints its title.
pub(super) fn nomenclature(writer: &Writer<'_>, lines: &mut Vec<String>) -> Result<(), NotationError> {
    let sections = writer.set.sections(true, false);
    let all = leaves(&sections);
    let grouped = all.iter().filter(|leaf| leaf.section.group.is_some()).count();
    if grouped > MOST_GROUPS {
        return Err(NotationError::TooManyGroups(grouped));
    }
    lines.push("% Nomenclature (nomencl)".into());
    lines.push(r"\providecommand{\nomunit}[1]{\renewcommand{\nomentryend}{\hspace*{\fill}#1}}".into());
    // A range of characters is an iterator: `next()` hands out B, then C…
    let mut letters = 'B'..='Z';
    let (mut entries, mut headings) = (vec![], vec![]);
    for leaf in &all {
        // No letter at all when no notation is in a group: there is one list.
        let letter = match (grouped > 0, leaf.section.group) {
            (false, _) => String::new(),
            (true, None) => "A".to_string(),
            (true, Some(_)) => letters.next().map(String::from).unwrap_or_default(),
        };
        if leaf.section.group.is_some() {
            headings.push(heading(writer, &sections, leaf, &letter));
        }
        for (rank, listed) in leaf.section.entries.iter().enumerate() {
            if let Listed::Notation(notation) = listed {
                entries.push(entry(writer, &letter, &super::sort_text(rank), notation));
            }
        }
    }
    if !headings.is_empty() {
        // `\makeatletter` lets the commands below have an `@` in their names.
        lines.push(r"\makeatletter".into());
        lines.extend(headings);
        lines.push(r"\renewcommand{\nomgroup}[1]{\@ifundefined{notation@group@#1}{}{%".into());
        lines.push(r"  \@nameuse{notation@group@#1}}}".into());
        lines.push(r"\makeatother".into());
    }
    lines.push(r"\newcommand{\notationnomenclature}{%".into());
    lines.extend(entries);
    lines.push("}".into());
    lines.push(String::new());
    Ok(())
}

/// The command that prints the title of the group of letter `letter`: larger for a
/// top-level group, and after its parent's title for a first subgroup.
fn heading(writer: &Writer<'_>, sections: &[Section<'_>], leaf: &Leaf<'_>, letter: &str) -> String {
    let mut items = String::new();
    if leaf.depth == 2 && leaf.first {
        let _ = write!(items, "\\item[\\large\\bfseries {}]", writer.parent_title(sections, leaf.section));
    }
    let weight = if leaf.depth == 1 { r"\large\bfseries" } else { r"\bfseries" };
    let _ = write!(items, "\\item[{weight} {}]", writer.title(leaf.section));
    format!("\\@namedef{{notation@group@{letter}}}{{{items}}}")
}

/// The declaration of one entry of the nomenclature: where it sorts, its symbol, its
/// description, and its units pushed to the right.
fn entry(writer: &Writer<'_>, letter: &str, sort: &str, notation: &Notation) -> String {
    let mut description = writer.text(&notation.description);
    let units = writer.text(&notation.units);
    if !units.is_empty() {
        let _ = write!(description, "\\nomunit{{{units}}}");
    }
    let symbol = format!("${}$", call(notation));
    // What the symbols of the text lead to: the symbol of the list is not a link itself.
    let symbol =
        if writer.links { format!("\\notationline{{decker-symbol-{}}}{{{symbol}}}", notation.name) } else { symbol };
    format!("  \\nomenclature[{letter}{sort}]{{{symbol}}}{{{description}}}%")
}

/// Writes the acronyms for acro: a declaration each, then `\notationacronyms`, which
/// prints one list per group.
pub(super) fn acronyms(writer: &Writer<'_>, lines: &mut Vec<String>) {
    lines.push("% Acronyms and abbreviations (acro)".into());
    for (rank, acronym) in writer.set.acronyms.iter().enumerate() {
        lines.push(declaration(writer, rank, acronym));
    }
    lines.push(r"\newcommand{\notationacronyms}{%".into());
    let sections = writer.set.sections(false, true);
    for leaf in leaves(&sections) {
        writer.headings(&sections, &leaf, lines);
        lines.push(format!("  \\printacronyms[include={}, heading=none, display=all]%", group_tag(leaf.section)));
    }
    lines.push("}".into());
}

/// The declaration of one acronym for acro, which sorts them too. `rank` is its place in the set.
fn declaration(writer: &Writer<'_>, rank: usize, acronym: &Acronym) -> String {
    let short = writer.used_text(&acronym.short);
    // acro adds the period at the end of a sentence itself.
    let short = match short.strip_suffix('.') {
        Some(without) => format!("{without}\\acdot"),
        None => short,
    };
    let mut properties = vec![
        format!("short = {{{short}}}"),
        format!("long = {{{}}}", writer.used_text(&acronym.long)),
        format!("tag = {{notation-{}}}", if acronym.group.is_empty() { "none" } else { &acronym.group }),
    ];
    properties.push(format!("sort = {{{}}}", super::sort_text(rank)));
    if acronym.abbreviation {
        properties.push("first-style = short".into());
    }
    let description = writer.text(&acronym.description);
    if !description.is_empty() {
        properties.push(format!("extra = {{{description}}}"));
    }
    format!("\\DeclareAcronym{{{}}}{{{}}}", flat_name(&acronym.name), properties.join(", "))
}

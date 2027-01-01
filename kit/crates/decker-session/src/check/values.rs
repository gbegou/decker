//! The checks of the named values: a name the file does not have, a value nothing uses.

use std::collections::BTreeSet;

use decker_doc::{exercise_points, points_among, Diagnostic, Place};
use decker_science::values::{uses, EXERCISE_POINTS, POINTS, VALUES_FILE};
use decker_text::InlineKind;

use super::Checked;
use crate::open::VARIANT;

/// A formula that uses a value the file does not have.
pub(super) fn missing(checked: &Checked<'_>, found: &mut Vec<Diagnostic>) {
    let values = &checked.companions.values;
    let notations = checked.companions.notations.as_ref();
    // A notation may have the prefix `val` or `num`: it is one then.
    let is_notation = |name: &str| {
        let is_it = |one: &str| ["val.", "num."].iter().any(|prefix| one.strip_prefix(prefix) == Some(name));
        notations.is_some_and(|set| set.notations.iter().any(|one| is_it(&one.name)))
    };
    let has_points = points_among(checked.others.with(checked.document), checked.document.shown_tags()).is_some();
    let by_exercise = exercise_points(checked.others.with(checked.document), checked.document.shown_tags());
    for (name, at) in checked.document.value_uses() {
        let is_total = name == POINTS && has_points || name == EXERCISE_POINTS && by_exercise.contains_key(&at.block);
        if is_total || values.get(&name).is_some() || is_notation(&name) {
            continue;
        }
        let place = Place::Text { block: at.block, part: at.part, start: at.offset, end: at.offset + 1 };
        if name == POINTS {
            let message = "There are no points to add up.";
            let hint = "Give your questions points, in the panels of their answer spaces.";
            found.push(Diagnostic::error("values.missing", place, message).with_hint(hint));
            continue;
        }
        if name == EXERCISE_POINTS {
            let message = "This isn't in an exercise with points.";
            let hint =
                "Write it in the exercise, or in its heading, and give points in the panels of the answer spaces.";
            found.push(Diagnostic::error("values.missing", place, message).with_hint(hint));
            continue;
        }
        let hint = match values.list.as_slice() {
            // The file is not named: a document in one file shows no folder.
            [] => String::from("To add it, choose View, Notations, then New value."),
            list => {
                let names: Vec<&str> = list.iter().map(|value| value.name.as_str()).take(MOST).collect();
                let more = if list.len() > MOST { "…" } else { "" };
                format!(
                    "Check the name: there are {}{more}. To add it, choose View, Notations, then New value.",
                    names.join(", ")
                )
            }
        };
        let message = format!("No value is named {name}.");
        found.push(Diagnostic::error("values.missing", place, message).with_hint(hint));
    }
}

/// How many names are said, at most.
const MOST: usize = 12;

/// `val.D1` typed in a line of text, where it is only letters.
pub(super) fn typed_as_words(checked: &Checked<'_>, found: &mut Vec<Diagnostic>) {
    let values = &checked.companions.values;
    if values.list.is_empty() {
        return;
    }
    for block in checked.document.blocks() {
        for part in block.kind.parts() {
            let Some(text) = block.kind.text(&part) else { continue };
            let mut offset = 0;
            for inline in text.inlines() {
                if let InlineKind::Run(run) = &inline.kind {
                    // Code shows what is typed.
                    let typed =
                        uses(&run.text).into_iter().filter(|one| !run.style.code && values.get(&one.name).is_some());
                    for one in typed {
                        let letters = |end: usize| offset + run.text[..end].chars().count();
                        let (start, end) = (letters(one.start), letters(one.end));
                        let place = Place::Text { block: block.id, part: part.clone(), start, end };
                        let typed = &run.text[one.start..one.end];
                        let message = format!("“{typed}” is printed as it is typed.");
                        let hint = format!("To print the value, write it as a formula: ${typed}$.");
                        found.push(Diagnostic::warning("values.typed", place, message).with_hint(hint));
                    }
                }
                offset += inline.len();
            }
        }
    }
}

/// A value of the file that takes the place of the total of the points.
pub(super) fn total_replaced(checked: &Checked<'_>, found: &mut Vec<Diagnostic>) {
    let has_points = points_among(checked.others.with(checked.document), checked.document.shown_tags()).is_some();
    let is_used = checked.document.value_uses().iter().any(|(name, _)| name == POINTS)
        || checked.document.values_in_title().iter().any(|name| name == POINTS);
    if !has_points || !is_used || checked.companions.values.get(POINTS).is_none() {
        return;
    }
    let message = format!("{POINTS} in {VALUES_FILE} is printed in place of the total of your points.");
    let hint = "Give that value another name to print the total.";
    let place = Place::File { name: VALUES_FILE.to_string(), line: None };
    found.push(Diagnostic::note("values.total", place, message).with_hint(hint));
}

/// The values that no formula uses, in one line.
pub(super) fn unused(checked: &Checked<'_>, found: &mut Vec<Diagnostic>) {
    // A chapter open alone does not use those of the others.
    if !(checked.others.before.is_empty() && checked.others.after.is_empty()) {
        return;
    }
    let mut used: BTreeSet<String> = checked.document.value_uses().into_iter().map(|(name, _)| name).collect();
    used.extend(checked.document.values_in_title());
    // The letter of the variant is there to be printed or not.
    used.insert(VARIANT.to_string());
    let words = |compute: &str| compute.split(|sign: char| !sign.is_ascii_alphanumeric()).map(String::from).collect();
    used.extend(checked.companions.values.list.iter().flat_map(|value| -> Vec<String> { words(&value.compute) }));
    let values = checked.companions.values.list.iter().map(|value| value.name.as_str());
    let unused: Vec<&str> = values.filter(|name| !used.contains(*name)).collect();
    let message = match unused.as_slice() {
        [] => return,
        [one] => format!("{one} is in {VALUES_FILE}, and nothing uses it."),
        many => {
            let names = many.join(", ");
            format!("{names} are in {VALUES_FILE}, and nothing uses them.")
        }
    };
    let place = Place::File { name: VALUES_FILE.to_string(), line: None };
    found.push(Diagnostic::note("values.unused", place, message));
}

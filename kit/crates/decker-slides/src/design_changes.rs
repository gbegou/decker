//! A change of a layout or a theme as the fields that differ, for a proposal that waits.
//!
//! A theme is one object with many independent parts: the person may change its font while a proposal
//! about its accent waits, and neither may be lost. So a proposal keeps, for each field that would
//! change, its value then and the one proposed ([`DesignChange`]), by the names the file has
//! ([`crate::format::design_fields`]). An assistant gives those names, and the window shows them.
//!
//! See `docs/dev/architecture/design-proposals.md`.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::format::{design_fields, design_of, Design};
use crate::presentation::Presentation;
use crate::review::Stale;

/// The fields of a layout or a theme that are not proposed: what it draws, and its name.
const NOT_PROPOSED: [&str; 2] = ["elements", "name"];

/// The list whose things are found by their name.
const NAMED: &str = "placeholders";

/// A field of a layout or a theme that would change.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct DesignChange {
    /// The names that lead to it: `["style", "accent"]`, or `["placeholders", "title", "size"]`.
    pub path: Vec<String>,
    /// Its value when this was proposed; `None` for a field that was not there.
    #[ts(type = "unknown")]
    pub before: Option<Value>,
    /// The value proposed; `None` to take the field out.
    #[ts(type = "unknown")]
    pub to: Option<Value>,
}

/// The name of a placeholder, from its fields.
fn name_of(one: &Value) -> Option<&str> {
    one.get("name").and_then(Value::as_str)
}

/// The names of the things of a list.
fn names(list: &Value) -> Option<Vec<&str>> {
    list.as_array()?.iter().map(name_of).collect()
}

/// Adds the fields that differ between two values at a place.
fn compare(before: Option<&Value>, to: Option<&Value>, path: &[String], found: &mut Vec<DesignChange>) {
    if before == to {
        return;
    }
    let deeper = |name: &str| [path, &[name.to_string()]].concat();
    // An object that is not there is one with no field: `style` is written only when it says something.
    let empty = Value::Object(Map::new());
    if let (Value::Object(old), Value::Object(new)) = (before.unwrap_or(&empty), to.unwrap_or(&empty)) {
        let all: BTreeSet<&String> = old.keys().chain(new.keys()).collect();
        for name in all.into_iter().filter(|name| !path.is_empty() || !NOT_PROPOSED.contains(&name.as_str())) {
            compare(old.get(name), new.get(name), &deeper(name), found);
        }
        return;
    }
    if path.last().is_some_and(|name| name == NAMED) {
        if let (Some(Value::Array(old)), Some(Value::Array(new))) = (before, to) {
            // The same placeholders in the same order: each is compared with itself.
            if names(&Value::Array(old.clone())) == names(&Value::Array(new.clone())) {
                for (old, new) in old.iter().zip(new) {
                    compare(Some(old), Some(new), &deeper(name_of(old).unwrap_or_default()), found);
                }
                return;
            }
        }
    }
    found.push(DesignChange { path: path.to_vec(), before: before.cloned(), to: to.cloned() });
}

/// What differs in the layout or the theme of a name between two presentations.
pub(crate) fn changes_of(name: &str, before: &Presentation, after: &Presentation) -> Vec<DesignChange> {
    let mut found = Vec::new();
    compare(design_fields(before, name).as_ref(), design_fields(after, name).as_ref(), &[], &mut found);
    found
}

/// Makes one change to the fields of a layout or a theme.
fn lay(fields: &mut Map<String, Value>, change: &DesignChange) -> Result<(), Stale> {
    let (last, way) = change.path.split_last().ok_or(Stale::Changed)?;
    let mut inside = fields;
    let mut steps = way.iter();
    while let Some(step) = steps.next() {
        let next = inside.entry(step.clone()).or_insert_with(|| Value::Object(Map::new()));
        let next = match next {
            Value::Array(list) => {
                let name = steps.next().ok_or(Stale::Changed)?;
                list.iter_mut().find(|one| name_of(one) == Some(name)).ok_or(Stale::Changed)?
            }
            other => other,
        };
        inside = next.as_object_mut().ok_or(Stale::Changed)?;
    }
    if inside.get(last) == change.to.as_ref() {
        return Ok(());
    }
    if inside.get(last) != change.before.as_ref() {
        return Err(Stale::Changed);
    }
    match &change.to {
        Some(value) => drop(inside.insert(last.clone(), value.clone())),
        None => drop(inside.remove(last)),
    }
    Ok(())
}

/// The layout or the theme of a name with the changes proposed made to it.
///
/// # Errors
///
/// [`Stale`] when it is gone, or one of the fields was changed since.
pub(crate) fn with_changes(presentation: &Presentation, name: &str, changes: &[DesignChange]) -> Result<Design, Stale> {
    let Some(Value::Object(mut fields)) = design_fields(presentation, name) else { return Err(Stale::Gone) };
    changes.iter().try_for_each(|change| lay(&mut fields, change))?;
    // The reader takes ids for the elements, which are then not used: from a copy.
    let read = design_of(&mut presentation.clone(), name, fields, true, &BTreeSet::new());
    read.map_err(|_| Stale::Changed)?.ok_or(Stale::Gone)
}

#[cfg(test)]
mod tests {
    use decker_text::Color;
    use serde_json::json;

    use super::*;
    use crate::{Size, Theme};

    /// A presentation of one theme, changed by a function.
    fn themed(change: impl FnOnce(&mut Theme)) -> Presentation {
        let mut theme = Theme::standard("Ocean", Size::default());
        change(&mut theme);
        let mut presentation = Presentation::new();
        presentation.push_theme(theme);
        presentation
    }

    /// The theme with changes made.
    fn made(presentation: &Presentation, changes: &[DesignChange]) -> Result<Theme, Stale> {
        match with_changes(presentation, "Ocean", changes)? {
            Design::Theme(theme) => Ok(theme),
            Design::Layout(_) => Err(Stale::Gone),
        }
    }

    #[test]
    fn a_change_is_the_fields_that_differ_and_goes_with_those_changed_since() {
        let (red, green) = (Color { red: 200, green: 0, blue: 0 }, Color { red: 0, green: 200, blue: 0 });
        let before = themed(|_| {});
        let wanted = themed(|theme| {
            theme.style.accent = Some(red);
            theme.placeholders[0].style.size = Some(50.0);
            theme.placeholders[1].style.bold = None;
        });
        let changes = changes_of("Ocean", &before, &wanted);
        let title = before.themes()[0].placeholders[0].name.clone();
        assert!(changes.iter().any(|one| one.path == ["style", "accent"] && one.to == Some(json!("#c80000"))));
        assert!(changes.iter().any(|one| one.path == ["placeholders", title.as_str(), "size"]));
        assert_eq!(made(&before, &changes).as_ref(), Ok(&wanted.themes()[0]));
        // Another field changed since is kept; the same one makes the proposal stale; the same value does not.
        let font = themed(|theme| theme.style.font = Some("Lato".into()));
        let both = made(&font, &changes).unwrap();
        assert_eq!((both.style.font.as_deref(), both.style.accent), (Some("Lato"), Some(red)));
        assert_eq!(made(&themed(|theme| theme.style.accent = Some(green)), &changes), Err(Stale::Changed));
        assert_eq!(made(&wanted, &changes).as_ref(), Ok(&wanted.themes()[0]));
        assert_eq!(made(&Presentation::new(), &changes), Err(Stale::Gone));
    }

    #[test]
    fn the_list_of_placeholders_is_one_field_when_they_are_not_the_same() {
        let before = themed(|_| {});
        let wanted = themed(|theme| drop(theme.placeholders.pop()));
        let changes = changes_of("Ocean", &before, &wanted);
        assert_eq!(changes.iter().map(|one| one.path.clone()).collect::<Vec<_>>(), [["placeholders"]]);
        assert_eq!(made(&before, &changes).as_ref(), Ok(&wanted.themes()[0]));
    }
}

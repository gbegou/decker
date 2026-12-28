//! A change as the fields that differ, for a proposal that waits.
//!
//! The formatting of a document, a theme, the title block of a talk are each one thing with many independent
//! parts. The person may change one while a proposal about another waits, and neither may be lost. So a
//! proposal keeps, for each field that would change, its value then and the one proposed ([`ProposedField`]), by
//! the names the file has. An assistant gives those names, and the window shows them.
//!
//! See `docs/dev/architecture/design-proposals.md`.

use std::collections::BTreeSet;

use decker_layout::unread::Unread;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

/// A field that would change.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(default)]
pub struct ProposedField {
    /// The names that lead to it: `["style", "accent"]`, or `["placeholders", "title", "size"]`.
    pub path: Vec<String>,
    /// Its value when this was proposed; `None` for a field that was not there.
    #[ts(type = "unknown")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<Value>,
    /// The value proposed; `None` to take the field out.
    #[ts(type = "unknown")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<Value>,
    /// The fields decker does not know, to be written again.
    #[serde(flatten, with = "decker_layout::unread::among")]
    #[ts(skip)]
    #[schemars(skip)]
    pub unread: Unread,
}

/// A field that would change was changed since.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChangedSince;

impl ProposedField {
    /// The fields that differ between two states of a thing, given as its fields in the file.
    ///
    /// ```
    /// use decker_doc::ProposedField;
    /// use serde_json::json;
    ///
    /// let (before, to) = (json!({"text": {"size": "11pt"}}), json!({"text": {"size": "12pt", "indent": "1em"}}));
    /// let changes = ProposedField::between(&before, &to);
    /// assert_eq!(changes.iter().map(|one| one.path.join(".")).collect::<Vec<_>>(), ["text.indent", "text.size"]);
    ///
    /// // Another field changed meanwhile stays; the same one makes them no longer apply.
    /// let mut now = json!({"text": {"size": "11pt"}, "page": {"columns": 2}});
    /// ProposedField::lay_all(&changes, &mut now).unwrap();
    /// assert_eq!(now, json!({"text": {"size": "12pt", "indent": "1em"}, "page": {"columns": 2}}));
    /// assert!(ProposedField::lay_all(&changes, &mut json!({"text": {"size": "9pt"}})).is_err());
    /// ```
    pub fn between(before: &Value, to: &Value) -> Vec<ProposedField> {
        let mut found = Vec::new();
        compare(Some(before), Some(to), &[], &mut found);
        found
    }

    /// Makes changes to the fields of a thing. When it fails, some may be made: give a copy.
    ///
    /// # Errors
    ///
    /// [`ChangedSince`] when a field has neither the value it had nor the one proposed.
    pub fn lay_all(changes: &[ProposedField], fields: &mut Value) -> Result<(), ChangedSince> {
        changes.iter().try_for_each(|change| change.lay(fields))
    }

    /// Makes one change to the fields.
    fn lay(&self, fields: &mut Value) -> Result<(), ChangedSince> {
        let (last, way) = self.path.split_last().ok_or(ChangedSince)?;
        let mut inside = fields;
        for step in way {
            inside = match inside {
                Value::Array(list) => list.iter_mut().find(|one| name_of(one) == Some(step)).ok_or(ChangedSince)?,
                Value::Object(own) => own.entry(step.clone()).or_insert_with(|| Value::Object(Map::new())),
                _ => return Err(ChangedSince),
            };
        }
        let inside = inside.as_object_mut().ok_or(ChangedSince)?;
        if inside.get(last) == self.to.as_ref() {
            return Ok(());
        }
        if inside.get(last) != self.before.as_ref() {
            return Err(ChangedSince);
        }
        match &self.to {
            Some(value) => drop(inside.insert(last.clone(), value.clone())),
            None => drop(inside.remove(last)),
        }
        Ok(())
    }
}

/// The name of a thing of a list, from its fields.
fn name_of(one: &Value) -> Option<&str> {
    one.get("name").and_then(Value::as_str)
}

/// The names of the things of a list; `None` when one has none, or the name of another.
fn names(list: &[Value]) -> Option<Vec<&str>> {
    let names: Option<Vec<&str>> = list.iter().map(name_of).collect();
    names.filter(|names| names.iter().collect::<BTreeSet<_>>().len() == names.len())
}

/// Adds the fields that differ between two values at a place.
fn compare(before: Option<&Value>, to: Option<&Value>, path: &[String], found: &mut Vec<ProposedField>) {
    if before == to {
        return;
    }
    let deeper = |name: &str| [path, &[name.to_string()]].concat();
    // An object that is not there is one with no field: `style` is written only when it says something.
    let empty = Value::Object(Map::new());
    match (before.unwrap_or(&empty), to.unwrap_or(&empty)) {
        (Value::Object(old), Value::Object(new)) => {
            let all: BTreeSet<&String> = old.keys().chain(new.keys()).collect();
            all.into_iter().for_each(|name| compare(old.get(name), new.get(name), &deeper(name), found));
        }
        // The same named things in the same order: each is compared with itself.
        (Value::Array(old), Value::Array(new)) if names(old).is_some_and(|own| names(new) == Some(own)) => {
            for (old, new) in old.iter().zip(new) {
                compare(Some(old), Some(new), &deeper(name_of(old).unwrap_or_default()), found);
            }
        }
        _ => found.push(ProposedField {
            path: path.to_vec(),
            before: before.cloned(),
            to: to.cloned(),
            unread: Unread::new(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_list_of_named_things_is_compared_name_by_name_unless_they_are_others() {
        let before = json!({"authors": [{"name": "Ana", "email": "a@b.c"}, {"name": "Ben"}]});
        let wanted = json!({"authors": [{"name": "Ana", "email": "d@e.f"}, {"name": "Ben"}]});
        let changes = ProposedField::between(&before, &wanted);
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].path, ["authors", "Ana", "email"]);
        let mut now = before.clone();
        assert_eq!((ProposedField::lay_all(&changes, &mut now), &now), (Ok(()), &wanted));

        let fewer = json!({"authors": [{"name": "Ben"}]});
        let changes = ProposedField::between(&before, &fewer);
        assert_eq!(changes[0].path, ["authors"]);
        let mut now = before.clone();
        assert_eq!((ProposedField::lay_all(&changes, &mut now), &now), (Ok(()), &fewer));
        // Two of one name cannot be told apart.
        let twice = |email: &str| json!({"authors": [{"name": ""}, {"name": "", "email": email}]});
        assert_eq!(ProposedField::between(&twice("a"), &twice("b"))[0].path, ["authors"]);
    }

    #[test]
    fn a_field_is_added_and_taken_out() {
        let changes = ProposedField::between(&json!({"date": "May"}), &json!({"style": {"font": "Lato"}}));
        let mut now = json!({"date": "May"});
        ProposedField::lay_all(&changes, &mut now).expect("it applies");
        assert_eq!(now, json!({"style": {"font": "Lato"}}));
    }
}

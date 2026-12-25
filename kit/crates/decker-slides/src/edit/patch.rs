//! Changing some fields of a layout, a theme or an element, the others staying as they are.
//!
//! A panel of the window shows an object whole, and the person changes one field of it. Were the
//! object sent back whole, two changes made before the first is answered would undo each other: the
//! second holds the old value of the first. So the window sends the fields that differ
//! ([`FieldChange`]), and they are laid here over the object as it is by then.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::selection::Selection;
use super::{Change, EditError, Editor};

/// What fields are changed of.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum Fielded {
    /// The layout of this name.
    Layout(String),
    /// The theme of this name.
    Theme(String),
    /// The content of the element selected ([`crate::ElementKind`]).
    Content,
    /// The attributes of the element selected ([`crate::ElementAttrs`]).
    Attributes,
}

/// A field with another value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct FieldChange {
    /// The names to follow from the object to the field: `["style", "accent"]`. In a list of things
    /// that have a name, the name: `["placeholders", "title", "style", "size"]`.
    pub path: Vec<String>,
    /// The value it takes, as it is in the messages. `null` for a thing of a list takes it out.
    #[ts(type = "unknown")]
    pub value: Value,
}

/// The place of the thing of a list that has a name.
fn named(list: &[Value], name: &str) -> Option<usize> {
    list.iter().position(|one| one.get("name").and_then(Value::as_str) == Some(name))
}

/// Lays one change over an object; `None` when there is no such place any more.
fn lay(object: &mut Value, change: &FieldChange) -> Option<()> {
    let (last, way) = change.path.split_last()?;
    let mut inside = object;
    for name in way {
        inside = match inside {
            Value::Array(list) => {
                let at = named(list, name)?;
                list.get_mut(at)?
            }
            other => other.get_mut(name)?,
        };
    }
    match inside {
        Value::Array(list) => match (named(list, last), &change.value) {
            (Some(at), Value::Null) => drop(list.remove(at)),
            (Some(at), value) => *list.get_mut(at)? = value.clone(),
            (None, Value::Null) => {}
            (None, value) => list.push(value.clone()),
        },
        Value::Object(fields) => drop(fields.insert(last.clone(), change.value.clone())),
        _ => return None,
    }
    Some(())
}

/// An object with changes laid over it.
///
/// # Errors
///
/// [`EditError::Unfit`] when a field is not there any more, or cannot take the value.
fn changed<T: Serialize + DeserializeOwned>(object: &T, changes: &[FieldChange]) -> Result<T, EditError> {
    const GONE: EditError = EditError::Unfit("What this changes is not there any more.");
    let mut fields = serde_json::to_value(object).map_err(|_| GONE)?;
    for change in changes {
        lay(&mut fields, change).ok_or(GONE)?;
    }
    serde_json::from_value(fields).map_err(|_| EditError::Unfit("This field cannot take this value."))
}

impl Editor<'_> {
    /// Changes some fields of a layout, a theme, or the element selected, as
    /// [`Editor::change_layout`], [`Editor::change_theme`], [`Editor::change_element`] and
    /// [`Editor::change_attrs`] change the whole.
    ///
    /// # Errors
    ///
    /// Those of these four, and [`EditError::Unfit`] when a field is not there any more or cannot
    /// take the value.
    pub fn change_fields(
        &mut self,
        selection: &Selection,
        of: &Fielded,
        changes: &[FieldChange],
    ) -> Result<Change, EditError> {
        let selected = || {
            let id = super::elements::only(selection)?;
            self.presentation.element(id).ok_or(EditError::NoElement(id))
        };
        match of {
            Fielded::Layout(name) => {
                let layout = self.presentation.layout(name).ok_or_else(|| EditError::NoLayout(name.clone()))?;
                let layout = changed(layout, changes)?;
                self.change_layout(selection, name, layout)
            }
            Fielded::Theme(name) => {
                let theme = self.presentation.theme(name).ok_or_else(|| EditError::NoTheme(name.clone()))?;
                let theme = changed(theme, changes)?;
                self.change_theme(selection, name, theme)
            }
            Fielded::Content => {
                let kind = changed(&selected()?.kind, changes)?;
                self.change_element(selection, kind)
            }
            Fielded::Attributes => {
                let attrs = changed(&selected()?.attrs, changes)?;
                self.change_attrs(selection, attrs)
            }
        }
    }
}

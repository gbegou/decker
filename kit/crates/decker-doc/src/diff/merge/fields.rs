//! What has fields and no words, merged field by field: the level of a heading, the width of a figure.

use serde::{de::DeserializeOwned, Serialize};
use serde_json::{Map, Value};

/// One value out of three: theirs when only they changed it, else ours. `clash` becomes true when both changed it,
/// each in their own way.
pub(super) fn one<T: PartialEq + Clone>(base: &T, ours: &T, theirs: &T, clash: &mut bool) -> T {
    if theirs == base || theirs == ours {
        return ours.clone();
    }
    if ours == base {
        return theirs.clone();
    }
    *clash = true;
    ours.clone()
}

/// A structure merged field by field, and the structures inside it as well.
///
/// `K: Serialize + DeserializeOwned` asks for a type that can be written and read back: its fields are then a table
/// of names and values, and one function does for all types.
pub(super) fn all<K: Serialize + DeserializeOwned + Clone>(base: &K, ours: &K, theirs: &K, clash: &mut bool) -> K {
    let fields = |one: &K| serde_json::to_value(one).unwrap_or_default();
    let merged = value(&fields(base), &fields(ours), &fields(theirs), clash);
    // What was written from the type reads back as it.
    serde_json::from_value(merged).unwrap_or_else(|_| ours.clone())
}

/// A value merged: field by field for a table, element by element for lists of one length.
fn value(base: &Value, ours: &Value, theirs: &Value, clash: &mut bool) -> Value {
    match (base, ours, theirs) {
        _ if theirs == base || theirs == ours => ours.clone(),
        _ if ours == base => theirs.clone(),
        (Value::Object(b), Value::Object(o), Value::Object(t)) => {
            let of = |fields: &Map<String, Value>, name: &str| fields.get(name).cloned().unwrap_or_default();
            let names = o.keys().chain(t.keys().filter(|name| !o.contains_key(*name)));
            let merged = names.map(|name| (name.clone(), value(&of(b, name), &of(o, name), &of(t, name), clash)));
            Value::Object(merged.collect())
        }
        (Value::Array(b), Value::Array(o), Value::Array(t)) if b.len() == o.len() && o.len() == t.len() => {
            b.iter().zip(o).zip(t).map(|((b, o), t)| value(b, o, t, clash)).collect()
        }
        _ => {
            *clash = true;
            ours.clone()
        }
    }
}

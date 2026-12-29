//! The named values of an open document: listed, changed, and taken from another file for one export.
//!
//! A change is one step of undo, as a change of the notations is (`notations.rs`): the file is written at once, and
//! the formulas follow a new name.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use decker_doc::edit::Command;
use decker_doc::{Document, Transaction};
use decker_science::values::{valid_name, with_value, For, Value, Values, VALUES_FILE};
use decker_text::language::has_decimal_comma;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Done, OpenDocument, Selection};
use crate::history::FileEdit;

/// A value as a window lists it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct ValueRow {
    /// The value.
    pub value: Value,
    /// The formula that prints it, to draw it in the list.
    pub formula: String,
    /// How many times the document uses it.
    pub uses: usize,
}

/// A change of the values.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum ValueChange {
    /// Adds a value, or changes the one named `old`: the formulas take its new name.
    Put {
        /// The name it has in the file; `None` for a new one.
        old: Option<String>,
        /// What it is from now on.
        value: Value,
    },
    /// Takes a value out of the file. The formulas that use it stay, and Problems lists them.
    Remove {
        /// Its name.
        name: String,
    },
}

impl OpenDocument {
    /// The values, in the order of the file, with how many times each is used.
    pub fn values(&self) -> Vec<ValueRow> {
        let mut uses: BTreeMap<String, usize> = BTreeMap::new();
        for (name, _) in self.document.value_uses() {
            *uses.entry(name).or_default() += 1;
        }
        let form = For::Files { comma: has_decimal_comma(&self.document.meta.language) };
        let row = |value: &Value| ValueRow {
            value: value.clone(),
            formula: value.formula(form, true),
            uses: uses.get(&value.name).copied().unwrap_or_default(),
        };
        self.companions.values.list.iter().map(row).collect()
    }

    /// Changes the values: the file is written, and the formulas follow a new name. One step of undo.
    ///
    /// # Errors
    ///
    /// A sentence: the change is not acceptable, or the file cannot be read or written. The file and the document
    /// are then unchanged.
    pub fn change_values(&mut self, change: ValueChange) -> Result<Done, String> {
        let before = self.folder.read_beside(VALUES_FILE).map_err(|error| error.to_string())?;
        let text = before.as_deref().unwrap_or("");
        let (values, _) = Values::parse(text).map_err(|why| format!("Could not read {VALUES_FILE}: {why}."))?;
        let (step, after, renamed) = changed(text, &values, change)?;
        if after == text && renamed.is_none() {
            return Ok(Done { revision: self.revision, caret: None });
        }
        self.folder.write_beside(VALUES_FILE, Some(&after)).map_err(|error| error.to_string())?;
        self.typing = None;
        let depth = self.history.depth();
        if let Some((from, to)) = renamed {
            if let Err(error) = self.run(Command::RenameValue { from, to }, None) {
                self.folder.write_beside(VALUES_FILE, before.as_deref()).map_err(|error| error.to_string())?;
                self.history.join_since(depth, step);
                return Err(error.to_string());
            }
        }
        let edit = FileEdit::of_text(VALUES_FILE, before, after);
        let nothing = Transaction { name: step.to_string(), operations: vec![] };
        self.history.did_file(nothing, Selection::Nothing, edit);
        self.history.join_since(depth, step);
        self.companions.read_notations(&self.folder);
        self.seen = self.stamps();
        Ok(self.changed(None))
    }

    /// The files of values in the folder, `values.toml` first when it is there: those a file can be exported with.
    pub fn value_files(&self) -> Vec<String> {
        let entries = std::fs::read_dir(self.folder.path()).into_iter().flatten().flatten();
        let names = entries.filter_map(|entry| entry.file_name().into_string().ok());
        let mut found: Vec<String> =
            names.filter(|name| name.starts_with("values") && name.ends_with(".toml")).collect();
        found.sort_by_key(|name| (name != VALUES_FILE, name.clone()));
        found
    }

    /// The values a file is written with: those of the document, or those of another file of its folder.
    ///
    /// # Errors
    ///
    /// A sentence, when the other file is not there or cannot be read, when something in it is wrong, or when it
    /// lacks a value that `document` uses: a paper is not to be printed with a hole in it.
    pub fn values_from(&self, file: Option<&str>, document: &Document) -> Result<Arc<Values>, String> {
        let Some(file) = file.filter(|file| *file != VALUES_FILE) else { return Ok(self.companions.values.clone()) };
        let text = self.folder.read_beside(file).map_err(|error| error.to_string())?;
        let text = text.ok_or_else(|| format!("{file} is not in the document folder."))?;
        let (values, wrong) = Values::parse(&text).map_err(|why| format!("Could not read {file}: {why}."))?;
        if let Some(one) = wrong.iter().find(|one| !one.is_unknown_field) {
            return Err(format!("{file}: could not read the value {:?}: {}.", one.name, one.message));
        }
        let uses = document.as_printed().value_uses();
        let known = |name: &String| self.companions.values.get(name).is_some();
        let missing: BTreeSet<&str> = uses
            .iter()
            .filter(|(name, _)| known(name) && values.get(name).is_none())
            .map(|(name, _)| name.as_str())
            .collect();
        if missing.is_empty() {
            Ok(Arc::new(values))
        } else {
            let missing: Vec<&str> = missing.into_iter().collect();
            Err(format!("{file} has no value for {}, which the document uses.", missing.join(", ")))
        }
    }

    /// The document as one file is written: its edition may be chosen for that file only, and the file of its values,
    /// which is that of the edition when it is not given.
    ///
    /// # Errors
    ///
    /// A sentence, when there is no such edition, and as [`OpenDocument::values_from`].
    pub fn for_file(&self, edition: Option<&str>, values: Option<&str>) -> Result<ForFile<'_>, String> {
        let document = self.document.in_edition(edition, self.others().with(&self.document))?;
        let own = document.meta.editions.first().map(|edition| edition.values.clone());
        let file = values.map(String::from).or(own).filter(|file| !file.is_empty());
        let values = self.values_from(file.as_deref(), &document)?;
        Ok(ForFile { document, values })
    }
}

/// A document as one file is written: see [`OpenDocument::for_file`].
#[derive(Debug)]
pub struct ForFile<'a> {
    /// The document; its formulas have the names of the values.
    pub document: Cow<'a, Document>,
    /// The values.
    pub values: Arc<Values>,
}

impl ForFile<'_> {
    /// The document with the numbers in its formulas, for a file that decker does not typeset.
    pub fn with_numbers(&self) -> Cow<'_, Document> {
        self.document.with_values(&self.values)
    }
}

/// A change worked out: the name of its step, the text of the file, and the name a value had and has.
type Changed = (&'static str, String, Option<(String, String)>);

/// What a change makes of the text of the file.
fn changed(text: &str, values: &Values, change: ValueChange) -> Result<Changed, String> {
    match change {
        ValueChange::Remove { name } => Ok(("Delete value", with_value(text, &name, None), None)),
        ValueChange::Put { old, value } => {
            if !valid_name(&value.name) {
                return Err("A name has only letters and digits, and starts with a letter.".into());
            }
            if old.as_deref() != Some(&value.name) && values.get(&value.name).is_some() {
                return Err(format!("Another value is named {}.", value.name));
            }
            if value.digits.is_some_and(|digits| !(1..=15).contains(&digits)) {
                return Err("The number of significant figures goes from 1 to 15.".into());
            }
            let Some(old) = old else { return Ok(("Add value", with_value(text, &value.name, Some(&value)), None)) };
            let after = with_value(text, &old, Some(&value));
            let renamed = (old != value.name).then(|| (old, value.name.clone()));
            Ok(("Change value", after, renamed))
        }
    }
}

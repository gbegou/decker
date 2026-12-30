//! The named values of an open document: listed, changed, and taken from another file for one export.
//!
//! A change is one step of undo, as a change of the notations is (`notations.rs`): the file is written at once, and
//! the formulas follow a new name.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

use decker_doc::edit::Command;
use decker_doc::{points_among, Document, Edition, Transaction};
use decker_science::values::{renamed, valid_name, with_value, For, Value, Values, POINTS, VALUES_FILE};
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
    /// In the values of a variant, whether it is printed as `values.toml` has it.
    pub as_usual: bool,
}

/// The values of a file, as a window lists them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct ValuesView {
    /// The files of values in the folder of the document, `values.toml` first.
    pub files: Vec<String>,
    /// The one these are of.
    pub file: String,
    /// The values.
    pub rows: Vec<ValueRow>,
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
    /// Takes a value out of the files. The formulas that use it stay, and Problems lists them. In a variant, the
    /// value is again the one of `values.toml`.
    Remove {
        /// Its name.
        name: String,
    },
    /// Makes a file for another variant, `values-B.toml`, and gives each edition of the document one that prints it.
    NewVariant,
}

/// A file as a change writes it.
pub(super) struct Written {
    /// Its name in the folder.
    pub name: String,
    /// What it holds; `None` when it is not there.
    pub before: Option<String>,
    /// What it will hold.
    pub after: String,
}

/// A change worked out, before anything is written.
pub(super) struct Changed {
    /// The name of its step.
    pub step: &'static str,
    /// The files.
    pub files: Vec<Written>,
    /// What changes in the document.
    pub command: Option<Command>,
}

impl OpenDocument {
    /// The values a file of the folder prints, `values.toml` when none is asked, in the order of `values.toml`, with
    /// how many times each is used.
    ///
    /// # Errors
    ///
    /// A sentence, when that file is not there or cannot be read.
    pub fn values(&self, file: Option<&str>) -> Result<ValuesView, String> {
        let own = &self.companions.values;
        let file = file.filter(|file| *file != VALUES_FILE);
        let read = file.map(|file| self.variant(file)).transpose()?;
        let mut uses: BTreeMap<String, usize> = BTreeMap::new();
        let in_text = self.document.value_uses().into_iter().map(|(name, _)| name);
        for name in in_text.chain(self.document.values_in_title()) {
            *uses.entry(name).or_default() += 1;
        }
        let form = For::Files { comma: has_decimal_comma(&self.document.meta.language) };
        let row = |value: &Value| ValueRow {
            value: value.clone(),
            formula: value.formula(form, true),
            uses: uses.get(&value.name).copied().unwrap_or_default(),
            as_usual: file.is_some() && own.get(&value.name) == Some(value),
        };
        let values = read.as_ref().map_or(own.as_ref(), |(values, _)| values);
        let rows = values.list.iter().map(row).collect();
        Ok(ValuesView { files: self.value_files(), file: file.unwrap_or(VALUES_FILE).to_string(), rows })
    }

    /// Changes the values of a file of the folder, `values.toml` when none is asked: the file is written, and the
    /// formulas and the other files follow a new name. One step of undo.
    ///
    /// # Errors
    ///
    /// A sentence: the change is not acceptable, or a file cannot be read or written. The files and the document are
    /// then unchanged.
    pub fn change_values(&mut self, file: Option<&str>, change: ValueChange) -> Result<Done, String> {
        let done = match file.filter(|file| *file != VALUES_FILE) {
            Some(file) => self.changed_variant(file, change)?,
            None => self.changed_values(change)?,
        };
        self.apply_values(done)
    }

    /// Makes a change of the values that was worked out.
    pub(super) fn apply_values(&mut self, done: Changed) -> Result<Done, String> {
        let edits: Vec<Written> =
            done.files.into_iter().filter(|one| one.before.as_ref() != Some(&one.after)).collect();
        if edits.is_empty() && done.command.is_none() {
            return Ok(Done { revision: self.revision, caret: None });
        }
        self.write_values(&edits)?;
        self.typing = None;
        let depth = self.history.depth();
        if let Some(command) = done.command {
            if let Err(error) = self.run(command, None) {
                self.unwrite_values(&edits);
                self.history.join_since(depth, done.step);
                return Err(error.to_string());
            }
        }
        for Written { name, before, after } in edits {
            let nothing = Transaction { name: done.step.to_string(), operations: vec![] };
            self.history.did_file(nothing, Selection::Nothing, FileEdit::of_text(&name, before, after));
        }
        self.history.join_since(depth, done.step);
        self.companions.read_notations(&self.folder);
        self.seen = self.stamps();
        Ok(self.changed(None))
    }

    /// Writes files of values: all of them, or none.
    fn write_values(&self, edits: &[Written]) -> Result<(), String> {
        for (rank, edit) in edits.iter().enumerate() {
            if let Err(error) = self.folder.write_beside(&edit.name, Some(&edit.after)) {
                self.unwrite_values(&edits[..rank]);
                return Err(error.to_string());
            }
        }
        Ok(())
    }

    /// Puts files of values back as they were.
    fn unwrite_values(&self, edits: &[Written]) {
        for edit in edits {
            // The folder that just refused a file may refuse this one too: the first failure is the one said.
            let _ = self.folder.write_beside(&edit.name, edit.before.as_deref());
        }
    }

    /// The text of a file of values.
    fn values_text(&self, file: &str) -> Result<Option<String>, String> {
        self.folder.read_beside(file).map_err(|error| error.to_string())
    }

    /// The files of values other than `values.toml`, each with a change of its text.
    fn others_with(&self, change: impl Fn(&str) -> String) -> Result<Vec<Written>, String> {
        let others = self.value_files().into_iter().filter(|name| name != VALUES_FILE);
        let written = others.map(|name| {
            let before = self.values_text(&name)?;
            let after = change(before.as_deref().unwrap_or(""));
            Ok(Written { name, before, after })
        });
        written.collect()
    }

    /// Works out a change of `values.toml`.
    fn changed_values(&self, change: ValueChange) -> Result<Changed, String> {
        let before = self.values_text(VALUES_FILE)?;
        let text = before.clone().unwrap_or_default();
        let (values, wrong) = Values::parse(&text).map_err(|why| format!("Could not read {VALUES_FILE}: {why}."))?;
        let (step, after, mut files, command) = match change {
            ValueChange::NewVariant => return self.new_variant(before),
            ValueChange::Remove { name } => {
                let others = self.others_with(|text| with_value(text, &name, None))?;
                ("Delete value", with_value(&text, &name, None), others, None)
            }
            ValueChange::Put { old, value } => {
                acceptable(&value, old.as_deref(), &values)?;
                match old {
                    None => ("Add value", with_value(&text, &value.name, Some(&value)), vec![], None),
                    Some(from) if from != value.name => {
                        let to = value.name.clone();
                        let after = with_value(&renamed(&text, &from, &to), &to, Some(&value));
                        let others = self.others_with(|text| renamed(text, &from, &to))?;
                        ("Change value", after, others, Some(Command::RenameValue { from, to }))
                    }
                    Some(_) => ("Change value", with_value(&text, &value.name, Some(&value)), vec![], None),
                }
            }
        };
        let (_, now) = Values::parse(&after).map_err(|why| format!("Could not read {VALUES_FILE}: {why}."))?;
        // What was wrong before is in Problems already, and does not stop another change.
        if let Some(new) = now.iter().find(|one| !one.is_unknown_field && !wrong.contains(one)) {
            return Err(format!("Could not compute {}: {}.", new.name, new.message));
        }
        files.push(Written { name: VALUES_FILE.to_string(), before, after });
        Ok(Changed { step, files, command })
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
    /// A sentence, when the other file is not there or cannot be read, or when something in it is wrong: a paper is
    /// not to be printed with a hole in it.
    fn values_from(&self, file: Option<&str>) -> Result<Arc<Values>, String> {
        let Some(file) = file.filter(|file| *file != VALUES_FILE) else { return Ok(self.companions.values.clone()) };
        let (values, wrong) = self.variant(file)?;
        match wrong.iter().find(|one| !one.is_unknown_field) {
            Some(one) => Err(format!("{file}: could not read the value {:?}: {}.", one.name, one.message)),
            None => Ok(Arc::new(values)),
        }
    }

    /// These values and the points that the first edition of `document` prints, added up, when it has some.
    fn with_points(&self, document: &Document, values: Arc<Values>) -> Arc<Values> {
        match points_among(self.others().with(document), document.shown_tags()) {
            Some(points) => Arc::new(values.with_number(POINTS, points)),
            None => values,
        }
    }

    /// What the typesetter is told of the companions for the pages of the window, which have the numbers of the edition
    /// used by itself. `document` is what is typeset: this one, or a part of it.
    pub(crate) fn options_on_pages(&self, document: &Document) -> decker_typeset::Options {
        let mut options = self.companions.options_for(document);
        options.values = self.with_points(&self.document, options.values);
        options
    }

    /// The points that each edition prints, added up, by its name in the file; nothing for one without points.
    pub fn points(&self) -> BTreeMap<String, f64> {
        let of =
            |edition: Edition| Some((edition.id, points_among(self.others().with(&self.document), &edition.shows)?));
        self.editions().into_iter().filter_map(of).collect()
    }

    /// The document as one file is written: its edition may be chosen for that file only, and the file of its values,
    /// which is that of the edition when it is not given.
    ///
    /// # Errors
    ///
    /// A sentence, when there is no such edition, and as `values_from`.
    pub fn for_file(&self, edition: Option<&str>, values: Option<&str>) -> Result<ForFile<'_>, String> {
        let document = self.document.in_edition(edition, self.others().with(&self.document))?;
        let own = document.meta.editions.first().map(|edition| edition.values.clone());
        let file = values.map(String::from).or(own).filter(|file| !file.is_empty());
        let values = self.with_points(&document, self.values_from(file.as_deref())?);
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

/// Says what keeps a value from being put in the file, in the place of `old`.
pub(super) fn acceptable(value: &Value, old: Option<&str>, values: &Values) -> Result<(), String> {
    if !valid_name(&value.name) {
        return Err("A name has only letters and digits, and starts with a letter.".into());
    }
    if old != Some(&value.name) && values.get(&value.name).is_some() {
        return Err(format!("Another value is named {}.", value.name));
    }
    if value.digits.is_some_and(|digits| !(1..=15).contains(&digits)) {
        return Err("The number of significant figures goes from 1 to 15.".into());
    }
    Ok(())
}

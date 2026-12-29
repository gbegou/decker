//! The variants of a document: files of values that say only what is not as in `values.toml`, and the editions that
//! print them.

use decker_doc::edit::Command;
use decker_doc::Edition;
use decker_science::values::{with_value, Amount, Value, Values, Wrong, VALUES_FILE};

use super::values::{acceptable, Changed, ValueChange, Written};
use super::OpenDocument;

/// The value that has the letter of the variant: `$val.variant$` prints it.
pub(crate) const VARIANT: &str = "variant";

impl OpenDocument {
    /// The values a variant prints, from its file, with what is wrong there.
    ///
    /// # Errors
    ///
    /// A sentence, when the file is not there or is not TOML.
    pub(super) fn variant(&self, file: &str) -> Result<(Values, Vec<Wrong>), String> {
        let text = self.folder.read_beside(file).map_err(|error| error.to_string())?;
        let text = text.ok_or_else(|| format!("{file} is not in the document folder."))?;
        self.companions.values.variant(&text).map_err(|why| format!("Could not read {file}: {why}."))
    }

    /// Works out a change of the file of a variant: the number of a value, or that it is as in `values.toml` again.
    pub(super) fn changed_variant(&self, file: &str, change: ValueChange) -> Result<Changed, String> {
        let before = self.folder.read_beside(file).map_err(|error| error.to_string())?;
        let text = before.clone().ok_or_else(|| format!("{file} is not in the document folder."))?;
        let (step, after) = match change {
            ValueChange::NewVariant => return self.changed_variant(VALUES_FILE, change),
            ValueChange::Remove { name } => ("Change value", with_value(&text, &name, None)),
            ValueChange::Put { old, mut value } => {
                let values = &self.companions.values;
                let Some(own) = values.get(&value.name).filter(|_| old.as_ref() == Some(&value.name)) else {
                    return Err(format!("Add and rename values in {VALUES_FILE}: {file} only has other numbers."));
                };
                acceptable(&value, old.as_deref(), values)?;
                // Only what is its own is written: the rest goes on following `values.toml`.
                for (word, usual) in [(&mut value.unit, &own.unit), (&mut value.description, &own.description)] {
                    if word == usual {
                        word.clear();
                    }
                }
                value.digits = value.digits.filter(|_| value.digits != own.digits);
                ("Change value", with_value(&text, &value.name, Some(&value)))
            }
        };
        let read = |text: &str| self.companions.values.variant(text).map(|(_, wrong)| wrong);
        let (was, now) = (read(&text).unwrap_or_default(), read(&after)?);
        if let Some(new) = now.iter().find(|one| !one.is_unknown_field && !was.contains(one)) {
            return Err(format!("Could not compute {}: {}.", new.name, new.message));
        }
        Ok(Changed { step, files: vec![Written { name: file.to_string(), before, after }], command: None })
    }

    /// Works out a new variant: its file, which has its letter, the letter A in `values.toml` (`main` is its text)
    /// when that has none, and an edition for each that prints `values.toml`.
    pub(super) fn new_variant(&self, main: Option<String>) -> Result<Changed, String> {
        let files = self.value_files();
        let letter = ('B'..='Z').find(|letter| !files.contains(&file_of(*letter)));
        let letter = letter.ok_or("There are variants up to Z already.")?;
        let named = |letter: char| Value {
            name: VARIANT.to_string(),
            value: Amount::Word(letter.to_string()),
            unit: String::new(),
            digits: None,
            description: String::new(),
            compute: String::new(),
        };
        let after = format!("[values]\n{VARIANT} = \"{letter}\"\n");
        let mut written = vec![Written { name: file_of(letter), before: None, after }];
        if self.companions.values.get(VARIANT).is_none() {
            let after = with_value(main.as_deref().unwrap_or(""), VARIANT, Some(&named('A')));
            written.push(Written { name: VALUES_FILE.to_string(), before: main, after });
        }
        let mut meta = self.document.meta.clone();
        let taken: Vec<String> = meta.editions.iter().map(|edition| edition.id.clone()).collect();
        let is_usual = |edition: &&Edition| edition.values.is_empty() || edition.values == VALUES_FILE;
        let more: Vec<Edition> = (self.document.meta.editions.iter().filter(is_usual))
            .map(|edition| Edition {
                id: format!("{}-{}", edition.id, letter.to_lowercase()),
                name: format!("{} {letter}", edition.title()),
                values: file_of(letter),
                ..edition.clone()
            })
            .filter(|edition| !taken.contains(&edition.id))
            .collect();
        let command = (!more.is_empty()).then(|| {
            meta.editions.extend(more);
            Command::SetMetadata(Box::new(meta))
        });
        Ok(Changed { step: "New variant", files: written, command })
    }
}

/// The file of the variant with a letter.
fn file_of(letter: char) -> String {
    format!("values-{letter}.toml")
}

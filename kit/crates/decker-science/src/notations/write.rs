//! Writing a notation file (the format is described in the [module](super)).
//!
//! The file is written line by line, not through the `toml` crate, to get the layout such
//! files have when written by hand: a section per entry, and the values per format or per
//! language inline on one line.

// `fmt::Write` is the trait that lets `writeln!` add to a `String`. It is imported as `_`
// because only its methods are needed, not its name.
use std::fmt::Write as _;
use std::path::Path;

use super::model::{Acronym, Notation, NotationSet, Rendered, Translated, Unread};
use super::{NotationError, FILE_VERSION, NOTATIONS_FILE};

/// A string as TOML writes it. TOML has two kinds: "basic" strings between double quotes,
/// where a backslash must be doubled, and 'literal' strings between single quotes, where
/// nothing is special. LaTeX is full of backslashes, so the literal kind is used when it
/// avoids escaping them, and can be: a literal string holds no single quote and no line
/// break.
fn string(text: &str) -> String {
    if (text.contains('\\') || text.contains('"')) && !text.contains('\'') && !text.contains('\n') {
        format!("'{text}'")
    } else {
        // The `toml` crate knows every rule of escaping: let it write the others.
        toml::Value::String(text.to_string()).to_string()
    }
}

/// A list of strings: `["en", "fr"]`.
fn list(items: &[String]) -> String {
    format!("[{}]", items.iter().map(|item| string(item)).collect::<Vec<_>>().join(", "))
}

/// A text per format: one string when both formats are the same, else an inline table.
fn rendered(text: &Rendered) -> String {
    if text.latex == text.typst {
        string(&text.typst)
    } else {
        format!("{{ latex = {}, typst = {} }}", string(&text.latex), string(&text.typst))
    }
}

/// A text per language; `None` when there is nothing to write. A text in the default
/// language alone is written directly, without naming the language.
fn translated(text: &Translated, default: &str) -> Option<String> {
    let filled: Vec<&(String, Rendered)> = text.0.iter().filter(|(_, t)| !t.is_empty()).collect();
    // Matching on a slice: `[]` is the empty one, `[one]` a slice of exactly one element.
    match filled.as_slice() {
        [] => None,
        [(language, only)] if language == default => Some(rendered(only)),
        _ => {
            let parts: Vec<String> =
                filled.iter().map(|(language, t)| format!("{language} = {}", rendered(t))).collect();
            Some(format!("{{ {} }}", parts.join(", ")))
        }
    }
}

/// A string, or nothing for an empty one: fields left empty are not written.
fn text(value: &str) -> Option<String> {
    // `then` gives `Some(…)` when the condition holds and `None` otherwise.
    (!value.is_empty()).then(|| string(value))
}

/// Adds the line `key = value` when there is a value.
fn line(out: &mut String, key: &str, value: Option<String>) {
    if let Some(value) = value {
        // Writing to a `String` cannot fail: the result is dropped on purpose.
        let _ = writeln!(out, "{key} = {value}");
    }
}

/// Adds the fields decker does not know.
fn others(out: &mut String, unread: &Unread) {
    for (key, value) in unread {
        line(out, &toml_key(key), Some(value.clone()));
    }
}

/// The name of a field as TOML writes it: between quotes when it has more than letters, digits, `-` and `_`.
pub(super) fn toml_key(key: &str) -> String {
    let is_bare = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    if !key.is_empty() && key.chars().all(is_bare) {
        key.to_string()
    } else {
        toml::Value::String(key.to_string()).to_string()
    }
}

/// The section of a notation.
fn notation_text(notation: &Notation, default: &str) -> String {
    let mut out = format!("[notations.{}]\n", notation.name);
    line(&mut out, "group", text(&notation.group));
    line(&mut out, "style", text(&notation.style));
    // Written when there are some. Zero is written too when the symbol names a `#n`
    // all the same: a reader would otherwise count the arguments itself.
    let counted =
        notation.symbol.0.iter().map(|(_, text)| super::read::highest_argument(&text.typst)).max().unwrap_or(0);
    let told = notation.arguments > 0 || counted > 0;
    line(&mut out, "arguments", told.then(|| notation.arguments.to_string()));
    line(&mut out, "sort", text(&notation.sort));
    line(&mut out, "keywords", (!notation.keywords.is_empty()).then(|| list(&notation.keywords)));
    line(&mut out, "symbol", translated(&notation.symbol, default));
    line(&mut out, "description", translated(&notation.description, default));
    line(&mut out, "units", translated(&notation.units, default));
    others(&mut out, &notation.unread);
    out
}

/// The section of an acronym or an abbreviation, in `table`.
fn acronym_text(acronym: &Acronym, table: &str, default: &str) -> String {
    let mut out = format!("[{table}.{}]\n", acronym.name);
    line(&mut out, "group", text(&acronym.group));
    line(&mut out, "sort", text(&acronym.sort));
    line(&mut out, "keywords", (!acronym.keywords.is_empty()).then(|| list(&acronym.keywords)));
    line(&mut out, "short", translated(&acronym.short, default));
    line(&mut out, "long", translated(&acronym.long, default));
    line(&mut out, "description", translated(&acronym.description, default));
    others(&mut out, &acronym.unread);
    out
}

/// One section of the file: a `[table.key]` header and its lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct FileSection {
    /// The table: `styles`, `groups`, `notations`, `acronyms` or `abbreviations`.
    pub table: &'static str,
    /// The name of the entry, or the key of the group.
    pub key: String,
    /// The text of the section, header included, each line ended by a line break.
    pub text: String,
}

impl NotationSet {
    /// The notation file's text, in the layout such files are written by hand: a section
    /// per entry, values per format or language inline.
    ///
    /// ```
    /// use decker_science::NotationSet;
    ///
    /// let text = "version = 1\nlanguages = [\"en\"]\n\n[notations.velocity]\nsymbol = \"u\"\n";
    /// assert_eq!(NotationSet::from_toml(text)?.to_toml(), text);
    /// # Ok::<(), decker_science::NotationError>(())
    /// ```
    pub fn to_toml(&self) -> String {
        let mut out = self.head();
        others(&mut out, &self.unread);
        for section in self.file_sections() {
            out.push('\n');
            out.push_str(&section.text);
        }
        out
    }

    /// The first lines of the file: the version and the languages.
    pub(super) fn head(&self) -> String {
        format!("version = {FILE_VERSION}\nlanguages = {}\n", list(&self.languages))
    }

    /// Every section of the file in the order it is written: styles, groups, notations,
    /// acronyms, then abbreviations.
    pub(super) fn file_sections(&self) -> Vec<FileSection> {
        let default = self.default_language();
        let mut sections = Vec::new();
        for style in &self.styles {
            let mut text = format!("[styles.{}]\n", style.name);
            line(&mut text, "template", Some(rendered(&style.template)));
            line(&mut text, "description", translated(&style.description, default));
            others(&mut text, &style.unread);
            sections.push(FileSection { table: "styles", key: style.name.clone(), text });
        }
        for group in &self.groups {
            let mut text = format!("[groups.{}]\n", group.key);
            line(&mut text, "title", translated(&group.title, default));
            others(&mut text, &group.unread);
            sections.push(FileSection { table: "groups", key: group.key.clone(), text });
        }
        for notation in &self.notations {
            sections.push(FileSection {
                table: "notations",
                key: notation.name.clone(),
                text: notation_text(notation, default),
            });
        }
        for abbreviation in [false, true] {
            for acronym in self.acronyms.iter().filter(|a| a.abbreviation == abbreviation) {
                let table = if abbreviation { "abbreviations" } else { "acronyms" };
                sections.push(FileSection {
                    table,
                    key: acronym.name.clone(),
                    text: acronym_text(acronym, table, default),
                });
            }
        }
        sections
    }

    /// Writes the notation file of a folder ([`NOTATIONS_FILE`]).
    ///
    /// # Errors
    ///
    /// [`NotationError::Io`] when the file cannot be written.
    pub fn save(&self, folder: &Path) -> Result<(), NotationError> {
        let path = folder.join(NOTATIONS_FILE);
        std::fs::write(&path, self.to_toml()).map_err(|error| NotationError::Io(path.display().to_string(), error))
    }
}

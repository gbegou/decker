//! Writing a notation file (the format is described in the [module](super)).
//!
//! The file is written line by line, not through the `toml` crate, to get the layout such
//! files have when written by hand: a section per entry, and the values per format or per
//! language inline on one line.

// `fmt::Write` is the trait that lets `writeln!` add to a `String`. It is imported as `_`
// because only its methods are needed, not its name.
use std::fmt::Write as _;
use std::path::Path;

use super::model::{NotationSet, Rendered, Translated};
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
        let default = self.default_language();
        let mut out = format!("version = {FILE_VERSION}\nlanguages = {}\n", list(&self.languages));
        for style in &self.styles {
            let _ = writeln!(out, "\n[styles.{}]", style.name);
            line(&mut out, "template", Some(rendered(&style.template)));
            line(&mut out, "description", translated(&style.description, default));
        }
        for group in &self.groups {
            let _ = writeln!(out, "\n[groups.{}]", group.key);
            line(&mut out, "title", translated(&group.title, default));
        }
        self.write_notations(&mut out);
        self.write_acronyms(&mut out);
        out
    }

    /// Adds a section per notation.
    fn write_notations(&self, out: &mut String) {
        let default = self.default_language();
        for notation in &self.notations {
            let _ = writeln!(out, "\n[notations.{}]", notation.name);
            line(out, "group", text(&notation.group));
            line(out, "style", text(&notation.style));
            // Written when there are some. Zero is written too when the symbol names a
            // `#n` all the same: a reader would otherwise count the arguments itself.
            let counted = super::read::highest_argument(&notation.symbol.typst);
            let told = notation.arguments > 0 || counted > 0;
            line(out, "arguments", told.then(|| notation.arguments.to_string()));
            line(out, "sort", text(&notation.sort));
            line(out, "tags", (!notation.tags.is_empty()).then(|| list(&notation.tags)));
            line(out, "symbol", Some(rendered(&notation.symbol)));
            line(out, "description", translated(&notation.description, default));
            line(out, "units", (!notation.units.is_empty()).then(|| rendered(&notation.units)));
        }
    }

    /// Adds a section per acronym, then per abbreviation: each kind has its table.
    fn write_acronyms(&self, out: &mut String) {
        let default = self.default_language();
        for abbreviation in [false, true] {
            let table = if abbreviation { "abbreviations" } else { "acronyms" };
            for acronym in self.acronyms.iter().filter(|a| a.abbreviation == abbreviation) {
                let _ = writeln!(out, "\n[{table}.{}]", acronym.name);
                line(out, "group", text(&acronym.group));
                line(out, "sort", text(&acronym.sort));
                line(out, "tags", (!acronym.tags.is_empty()).then(|| list(&acronym.tags)));
                line(out, "short", translated(&acronym.short, default));
                line(out, "long", translated(&acronym.long, default));
                line(out, "description", translated(&acronym.description, default));
            }
        }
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

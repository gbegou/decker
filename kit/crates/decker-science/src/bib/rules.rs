//! What a key and a value may hold, and which fields an entry lacks.
//!
//! A key or a value that breaks these rules would break the file, or the citations that name it:
//! [`super::BibSource`] refuses it before anything is written. A field that is missing breaks
//! nothing: it is only told.

use super::{required, BibEntry};

/// The characters a key cannot hold: they end a key or mean something else in BibTeX, in
/// LaTeX or in a citation.
const NOT_IN_A_KEY: &str = ",{}()\"#%'=~\\";

/// Whether `key` can be a key: not empty, no space and none of [`NOT_IN_A_KEY`].
pub(super) fn is_usable_key(key: &str) -> bool {
    !key.is_empty() && !key.chars().any(|c| c.is_whitespace() || NOT_IN_A_KEY.contains(c))
}

/// Whether the braces of a value pair up: a value whose braces do not would swallow the rest of
/// the file, whatever is written around it.
pub(super) fn is_balanced(value: &str) -> bool {
    let mut depth = 0i32;
    value.chars().all(|c| {
        depth += i32::from(c == '{') - i32::from(c == '}');
        depth >= 0
    }) && depth == 0
}

/// A text from elsewhere (an abstract, a title) without the braces that do not pair up.
pub(super) fn balanced(text: &str) -> String {
    if is_balanced(text) {
        return text.to_string();
    }
    text.chars().filter(|c| !"{}".contains(*c)).collect::<String>().trim().to_string()
}

impl BibEntry {
    /// The fields the entry type requires that the entry lacks or leaves empty. A book
    /// may have an editor instead of an author, a date instead of a year; biblatex calls
    /// the journal `journaltitle`.
    ///
    /// ```
    /// use decker_science::BibFile;
    ///
    /// let bib = BibFile::parse("@book{b, editor = {E}, title = {T}, year = 2001}");
    /// assert_eq!(bib.entry("b").map(|entry| entry.missing()), Some(vec!["publisher".to_string()]));
    /// ```
    pub fn missing(&self) -> Vec<String> {
        let has = |name: &str| self.get(name).is_some_and(|value| !value.trim().is_empty());
        let mut out = vec![];
        for name in required(&self.kind) {
            let alternative = match *name {
                "author" => has("editor"),
                "year" => has("date"),
                "journal" => has("journaltitle"),
                _ => false,
            };
            if !has(name) && !alternative {
                out.push((*name).to_string());
            }
        }
        out
    }
}

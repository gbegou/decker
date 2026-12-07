//! One case: its file format, read into a [`Case`].

use std::path::Path;

/// The start of a line that opens a part: `=== name`.
const PART_MARK: &str = "=== ";

/// The name of the part that marks a case as not passing yet.
const PENDING: &str = "pending";

/// What can be wrong with a case file.
///
/// `thiserror` writes the code that turns each variant into the message given in its
/// `#[error("…")]` line; `{name}` in a message is replaced by the field of that name.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum CaseError {
    /// The file or the folder could not be read.
    #[error("{path}: {reason}")]
    Unreadable {
        /// The file or folder.
        path: String,
        /// What the system said.
        reason: String,
    },
    /// The case does not start with a description.
    #[error("case `{case}` has no description: its first lines must say what it shows")]
    NoDescription {
        /// The name of the case.
        case: String,
    },
    /// Two parts of the case have the same name.
    #[error("case `{case}` has two parts named `{part}`")]
    PartTwice {
        /// The name of the case.
        case: String,
        /// The name of the part.
        part: String,
    },
    /// A part the test needs is not in the case.
    #[error("case `{case}` has no part `{part}` (a line `=== {part}` followed by its text)")]
    NoPart {
        /// The name of the case.
        case: String,
        /// The name of the part.
        part: String,
    },
}

/// A named part of a case: an input or an expected result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// The name after `===`, such as `latex` or `typst`.
    pub name: String,
    /// The text of the part, without its final line break.
    pub text: String,
}

/// A test case read from a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Case {
    /// The name of the case: its file name without `.case`.
    pub name: String,
    /// What the case shows: the lines before the first part.
    pub description: String,
    /// The parts, in the order of the file.
    pub parts: Vec<Part>,
}

impl Case {
    /// Reads a case from the text of its file.
    ///
    /// `name` is the name the case is reported under.
    ///
    /// # Errors
    ///
    /// [`CaseError::NoDescription`] when the text starts with a part, and
    /// [`CaseError::PartTwice`] when a part name is used twice.
    pub fn parse(name: &str, text: &str) -> Result<Case, CaseError> {
        let mut description = Vec::new();
        // The parts met so far, each as its name and its lines.
        let mut parts: Vec<(String, Vec<&str>)> = Vec::new();
        for line in text.lines() {
            if let Some(part) = line.strip_prefix(PART_MARK) {
                parts.push((part.trim().to_string(), Vec::new()));
            } else if let Some((_, lines)) = parts.last_mut() {
                lines.push(line);
            } else {
                description.push(line);
            }
        }
        let description = description.join("\n").trim().to_string();
        if description.is_empty() {
            return Err(CaseError::NoDescription { case: name.to_string() });
        }
        let mut case = Case { name: name.to_string(), description, parts: Vec::new() };
        for (part, lines) in parts {
            if case.has(&part) {
                return Err(CaseError::PartTwice { case: name.to_string(), part });
            }
            case.parts.push(Part { name: part, text: lines.join("\n") });
        }
        Ok(case)
    }

    /// Reads a case from its file. The name of the case is the file's name without its
    /// extension.
    ///
    /// # Errors
    ///
    /// [`CaseError::Unreadable`] when the file cannot be read, and the errors of
    /// [`Case::parse`].
    pub fn read(path: &Path) -> Result<Case, CaseError> {
        let text = std::fs::read_to_string(path)
            .map_err(|error| CaseError::Unreadable { path: path.display().to_string(), reason: error.to_string() })?;
        // `file_stem` is the file name without its extension; a path always has one here,
        // so the empty name is only a fallback.
        let name = path.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
        Case::parse(&name, &text)
    }

    /// The text of a part.
    ///
    /// # Errors
    ///
    /// [`CaseError::NoPart`] when the case has no part of that name. A test passes the
    /// error on with `?`, and the case is reported as failing with that message.
    pub fn part(&self, name: &str) -> Result<&str, CaseError> {
        self.parts
            .iter()
            .find(|part| part.name == name)
            .map(|part| part.text.as_str())
            .ok_or_else(|| CaseError::NoPart { case: self.name.clone(), part: name.to_string() })
    }

    /// Whether the case has a part of that name.
    pub fn has(&self, name: &str) -> bool {
        self.parts.iter().any(|part| part.name == name)
    }

    /// Why the case is known not to pass yet, when it is marked so by a `pending` part.
    pub fn pending(&self) -> Option<&str> {
        self.part(PENDING).ok()
    }

    /// The case as the text of its file: the reverse of [`Case::parse`].
    ///
    /// Used by the tools that write cases, so that every case file has the same shape.
    pub fn to_text(&self) -> String {
        let mut text = format!("{}\n\n", self.description);
        for part in &self.parts {
            text.push_str(&format!("{PART_MARK}{}\n{}\n", part.name, part.text));
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_case_is_a_description_and_parts() {
        let case = Case::parse("c", "Two lines\nof description.\n\n=== in\na\n\nb\n=== out\n\n").unwrap();
        assert_eq!(case.description, "Two lines\nof description.");
        // An empty line inside a part belongs to it; the last line break does not.
        assert_eq!(case.part("in").unwrap(), "a\n\nb");
        assert_eq!(case.part("out").unwrap(), "");
        assert!(case.pending().is_none());
    }

    #[test]
    fn a_case_without_description_is_refused() {
        assert_eq!(Case::parse("c", "\n=== in\na\n"), Err(CaseError::NoDescription { case: "c".into() }));
    }

    #[test]
    fn a_part_cannot_come_twice() {
        let error = Case::parse("c", "D.\n=== in\na\n=== in\nb\n").unwrap_err();
        assert_eq!(error.to_string(), "case `c` has two parts named `in`");
    }

    #[test]
    fn a_missing_part_says_how_to_add_it() {
        let case = Case::parse("c", "D.\n=== in\na\n").unwrap();
        let error = case.part("out").unwrap_err();
        assert_eq!(error.to_string(), "case `c` has no part `out` (a line `=== out` followed by its text)");
    }

    #[test]
    fn a_case_is_written_as_it_is_read() {
        let text = "What it shows.\n\n=== in\na\n\nb\n=== pending\nnot yet\n";
        let case = Case::parse("c", text).unwrap();
        assert_eq!(case.to_text(), text);
        assert_eq!(case.pending(), Some("not yet"));
    }
}

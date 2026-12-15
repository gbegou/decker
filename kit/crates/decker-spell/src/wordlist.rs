//! The word lists: `spelling.txt` beside a document and `words.txt` of the person.
//!
//! Both are plain text, one word per line, sorted, so that two people adding words to the
//! same file under git rarely conflict. Empty lines and lines starting with `#` are
//! ignored when reading and dropped when a word is added.

use std::path::Path;

use crate::error::SpellError;

/// The words of a list file. A file that does not exist is an empty list.
///
/// # Errors
///
/// [`SpellError::Read`] when the file exists and cannot be read.
pub fn read_words(path: &Path) -> Result<Vec<String>, SpellError> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = std::fs::read_to_string(path)
        .map_err(|error| SpellError::Read { path: path.to_path_buf(), reason: error.to_string() })?;
    Ok(text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(String::from)
        .collect())
}

/// Adds a word to a list file: creates the file and its folder if needed, keeps the lines
/// sorted and without repeats. Adding a word the list has changes nothing.
///
/// # Errors
///
/// [`SpellError::Read`] or [`SpellError::Write`] when the file cannot be read or written.
pub fn append_word(path: &Path, word: &str) -> Result<(), SpellError> {
    let word = word.trim();
    if word.is_empty() {
        return Ok(());
    }
    let mut words = read_words(path)?;
    if words.iter().any(|known| known == word) {
        return Ok(());
    }
    words.push(word.to_string());
    words.sort();
    let write_error = |error: std::io::Error| SpellError::Write { path: path.to_path_buf(), reason: error.to_string() };
    if let Some(folder) = path.parent().filter(|folder| !folder.as_os_str().is_empty()) {
        std::fs::create_dir_all(folder).map_err(write_error)?;
    }
    // Written beside, then renamed over the list: a program that reads the file at that
    // moment (a git command, another decker) never sees half of it.
    let mut beside = path.as_os_str().to_os_string();
    beside.push(".decker-new");
    let beside = std::path::PathBuf::from(beside);
    std::fs::write(&beside, words.join("\n") + "\n").map_err(write_error)?;
    std::fs::rename(&beside, path).map_err(write_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of its own for a test, empty.
    fn folder(name: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("decker-spell-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn a_missing_list_is_empty() {
        assert_eq!(read_words(&folder("missing").join("spelling.txt")).unwrap(), Vec::<String>::new());
    }

    #[test]
    fn words_are_added_sorted_and_once() {
        let folder = folder("append");
        let path = folder.join("deep").join("words.txt");
        for word in ["tnak", " Ana ", "tnak", "", "Zeta"] {
            append_word(&path, word).unwrap();
        }
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "Ana\nZeta\ntnak\n");
        assert_eq!(read_words(&path).unwrap(), ["Ana", "Zeta", "tnak"]);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn comments_and_empty_lines_are_not_words() {
        let folder = folder("comments");
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("spelling.txt");
        std::fs::write(&path, "# names\n\nAna\n  Bo  \n").unwrap();
        assert_eq!(read_words(&path).unwrap(), ["Ana", "Bo"]);
        std::fs::remove_dir_all(folder).unwrap();
    }
}

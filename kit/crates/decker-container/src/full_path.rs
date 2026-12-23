//! The full path of a file, the way a person writes it.

use std::path::{Path, PathBuf};

/// The full path of a file, the same however it is named; the path as it is for a file that is
/// not there.
///
/// Windows gives full paths in a form of its own, `\\?\C:\papers\a.pdf`, that other programs do
/// not all understand: it must not be written in a `.bib` nor shown, so the usual form is given.
#[must_use]
pub fn full_path(path: &Path) -> PathBuf {
    existing_path(path).unwrap_or_else(|_| path.to_path_buf())
}

/// As [`full_path`], for a file that must be there.
///
/// # Errors
///
/// What the system says when there is no such file, or it may not be looked at.
pub fn existing_path(path: &Path) -> std::io::Result<PathBuf> {
    let full = path.canonicalize()?;
    Ok(full.to_str().and_then(usual).map_or_else(|| full.clone(), PathBuf::from))
}

/// The usual form of a path in Windows' own form; `None` for any other path.
fn usual(full: &str) -> Option<String> {
    let rest = full.strip_prefix(r"\\?\")?;
    if let Some(shared) = rest.strip_prefix(r"UNC\") {
        return Some(format!(r"\\{shared}"));
    }
    (rest.as_bytes().get(1) == Some(&b':')).then(|| rest.to_string())
}

#[cfg(test)]
mod tests {
    use super::{existing_path, full_path, usual};
    use std::path::Path;

    #[test]
    fn a_path_is_given_as_people_write_it() {
        assert_eq!(usual(r"\\?\C:\papers\a.pdf").as_deref(), Some(r"C:\papers\a.pdf"));
        assert_eq!(usual(r"\\?\UNC\server\share\a.pdf").as_deref(), Some(r"\\server\share\a.pdf"));
        assert_eq!(usual("/home/me/a.pdf"), None);
        assert_eq!(usual(r"\\?\Volume{1}\a"), None);
        assert_eq!(full_path(Path::new("no/such/file")), Path::new("no/such/file"));
        assert!(existing_path(Path::new("no/such/file")).is_err());
        assert!(full_path(Path::new(".")).is_absolute());
        assert!(!full_path(Path::new(".")).to_string_lossy().starts_with(r"\\?\"));
    }
}

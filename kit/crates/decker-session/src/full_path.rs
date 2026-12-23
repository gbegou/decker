//! The full path of a file, the way a person writes it.

use std::path::{Path, PathBuf};

/// The full path of a file, the same however it is named; the path as it is for a file that is
/// not there.
///
/// Windows gives full paths in a form of its own, `\\?\C:\papers\a.pdf`, that other programs do
/// not all understand: it must not be written in a `.bib` nor shown, so the usual form is given.
#[must_use]
pub fn full_path(path: &Path) -> PathBuf {
    let Ok(full) = path.canonicalize() else { return path.to_path_buf() };
    full.to_str().and_then(usual).map_or_else(|| full.clone(), PathBuf::from)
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
    use super::{full_path, usual};
    use std::path::Path;

    #[test]
    fn a_path_is_given_as_people_write_it() {
        assert_eq!(usual(r"\\?\C:\papers\a.pdf").as_deref(), Some(r"C:\papers\a.pdf"));
        assert_eq!(usual(r"\\?\UNC\server\share\a.pdf").as_deref(), Some(r"\\server\share\a.pdf"));
        assert_eq!(usual("/home/me/a.pdf"), None);
        assert_eq!(usual(r"\\?\Volume{1}\a"), None);
        assert_eq!(full_path(Path::new("no/such/file")), Path::new("no/such/file"));
        assert!(full_path(Path::new(".")).is_absolute());
    }
}

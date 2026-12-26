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

/// As [`full_path`], for a file or a folder that may not be there yet: the part that exists is followed, the
/// rest is added as written. `None` when the rest climbs out (`..`; Windows itself takes it
/// away, and the place it leads to is given), when it is a link that leads to nothing,
/// which would be written through to wherever it points, or when no part exists.
///
/// Two paths are compared in this form. The same folder has several names (a link, or the short names of
/// Windows, `RUNNER~1`), and [`full_path`] leaves the one written for a file that is still to come.
#[must_use]
pub fn future_path(path: &Path) -> Option<PathBuf> {
    if let Ok(full) = existing_path(path) {
        return Some(full);
    }
    if path.is_symlink() {
        return None;
    }
    // `file_name` is `None` for a path that ends in `..`, so what is added is a plain name.
    let name = path.file_name()?;
    let parent = path.parent().filter(|parent| !parent.as_os_str().is_empty()).unwrap_or(Path::new("."));
    Some(future_path(parent)?.join(name))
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
    use super::{existing_path, full_path, future_path, usual};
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

    #[test]
    fn a_file_to_come_is_known_by_the_folders_that_are_there() {
        let place = tempfile::tempdir().expect("a folder");
        let full = existing_path(place.path()).expect("there");
        assert_eq!(future_path(&place.path().join("new/paper.dkw")), Some(full.join("new/paper.dkw")));
        // Windows takes the `..` away before it looks, whether `new` is there or not; the others look for `new`.
        let climbs = cfg!(windows).then(|| full.clone());
        assert_eq!(future_path(&place.path().join("new/..")), climbs);
        assert_eq!(
            future_path(Path::new("paper.dkw")),
            existing_path(Path::new(".")).ok().map(|at| at.join("paper.dkw"))
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_link_to_a_folder_is_followed_for_a_file_to_come() {
        let place = tempfile::tempdir().expect("a folder");
        let folder = existing_path(place.path()).expect("there").join("paper");
        std::fs::create_dir(&folder).expect("made");
        let link = place.path().join("link");
        std::os::unix::fs::symlink(&folder, &link).expect("linked");
        assert_eq!(future_path(&link.join("a.dkw")), Some(folder.join("a.dkw")));
        let lost = place.path().join("lost");
        std::os::unix::fs::symlink(place.path().join("nowhere"), &lost).expect("linked");
        assert_eq!(future_path(&lost), None);
    }
}

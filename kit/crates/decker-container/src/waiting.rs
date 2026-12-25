//! Which documents have work kept on this computer that was never saved, for a person who asks.
//!
//! Such work is offered when its document is opened, and only then: somebody who forgot which one it
//! was, or whose document is on a disk that is not there, has no other way to know. `decker doctor`
//! says it.

use std::path::{Path, PathBuf};

use crate::area::{is_view_or_scratch, Area};
use crate::kept::KeptWork;
use crate::working::{lock, read_note, unsaved};

/// Work kept for one document.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Waiting {
    /// The document: a `.dkw` or `.dks` file, or the file of the text in a folder. `None` when the
    /// note beside the work cannot be read.
    pub document: Option<PathBuf>,
    /// The folder the work is in.
    pub place: PathBuf,
}

impl Waiting {
    /// All there is beside the area, by document. What is open now is left out where that can be told:
    /// for the files, whose working folder is locked.
    ///
    /// ```
    /// use decker_container::{Area, KeptWork, Waiting};
    ///
    /// let place = tempfile::tempdir()?;
    /// let (area, text) = (Area::at(&place.path().join("data/open")), place.path().join("document.md"));
    /// std::fs::write(&text, "Saved.")?;
    /// let mut kept = KeptWork::beside(&area).place_of(&text).ok_or("no place")?;
    /// kept.prepare()?;
    /// assert_eq!(Waiting::all(&area).len(), 0);
    /// std::fs::write(kept.path().join("document.md.recovery"), "More.")?;
    /// assert_eq!(Waiting::all(&area).len(), 1);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn all(area: &Area) -> Vec<Waiting> {
        let files = std::fs::read_dir(area.root()).into_iter().flatten().flatten();
        let mut found: Vec<Waiting> = files.filter_map(|entry| of_a_file(&entry.path())).collect();
        found.extend(KeptWork::beside(area).waiting());
        found.sort();
        found
    }
}

/// The work in a folder of the area, when there is some and no decker has the file open.
fn of_a_file(place: &Path) -> Option<Waiting> {
    if is_view_or_scratch(place) {
        return None;
    }
    let note = read_note(place)?;
    let document = PathBuf::from(&note.source);
    let _held = lock(place, &document).ok()?;
    let tree = place.join(&note.tree);
    (tree.is_dir() && unsaved(&tree, &note).unwrap_or(true))
        .then(|| Waiting { document: Some(document), place: place.to_path_buf() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{pack, Kind, Working};

    #[test]
    fn a_file_waits_when_its_work_was_left_and_not_while_it_is_open() {
        let home = tempfile::tempdir().unwrap();
        let (folder, file) = (home.path().join("paper"), home.path().join("paper.dkw"));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("document.md"), "Saved.").unwrap();
        pack(&folder, &file, Kind::Document).unwrap();
        let area = Area::at(&home.path().join("data/open"));
        let working = Working::open(&area, &file).unwrap();
        std::fs::write(working.folder().join("document.md"), "More.").unwrap();
        assert_eq!(Waiting::all(&area), [], "it is open");
        drop(working);
        let found = Waiting::all(&area);
        let names: Vec<_> = found.iter().filter_map(|one| one.document.as_ref()?.file_name()).collect();
        assert_eq!(names, ["paper.dkw"]);
        assert!(found[0].place.starts_with(area.root()));
    }
}

//! Which files of the folder go in a version.
//!
//! All of them, in a folder whose versions decker started: it is the folder of the document. A folder that is a git
//! repository of somebody's has other things too, such as private notes or a program being written. There a version
//! has the files of the document only: what the person has not committed stays so, and going back to a version leaves
//! it alone. That is what `git commit -- document.md figures/…` does.

use std::collections::BTreeSet;
use std::path::Path;

use git2::{Index, StatusOptions, Tree};

use crate::versions::IGNORED;
use crate::{HistoryError, Versions};

/// The files with a set name, and the folders, that a document or a presentation keeps its things in.
const KNOWN: [&str; 11] = [
    ".gitignore",
    "definitions.typ",
    "notations.toml",
    "references.bib",
    "values.toml",
    "chapters/",
    "extensions/",
    "figures/",
    "fonts/",
    "macros/",
    "media/",
];

/// The endings of the files that can name others: a picture in the text, a table read by the definitions.
const TEXTS: [&str; 4] = [".md", ".typ", ".toml", ".py"];

/// Tells the files of the document from the others.
struct Own {
    /// The name of the file of the text.
    main: String,
    /// All that is written in the texts of the document, now and in the last version.
    written: String,
}

impl Own {
    /// Whether a file has a place that is the document's.
    fn is_known(&self, name: &str) -> bool {
        name == self.main
            || KNOWN.iter().any(|known| name == *known || (known.ends_with('/') && name.starts_with(known)))
    }

    /// Whether a file is the document's: by its place, or because a text of the document names it, or the folder of
    /// the drawing it is in.
    fn has(&self, name: &str) -> bool {
        let drawing = name.split_inclusive('/').scan(0, |end, part| {
            *end += part.len();
            Some(&name[..*end - 1])
        });
        let is_named = |name: &str| self.written.contains(name) || self.written.contains(&name.replace(' ', "%20"));
        self.is_known(name)
            || is_named(name)
            || drawing
                .take_while(|folder| folder.len() < name.len())
                .any(|folder| folder.ends_with(".drawing") && is_named(folder))
    }
}

/// The names of the files of a tree, with `/` between the names of folders.
fn names_in(tree: &Tree) -> Result<Vec<String>, HistoryError> {
    let mut names = Vec::new();
    tree.walk(git2::TreeWalkMode::PreOrder, |folder, entry| {
        if entry.kind() == Some(git2::ObjectType::Blob) {
            names.push(format!("{folder}{}", entry.name().unwrap_or_default()));
        }
        git2::TreeWalkResult::Ok
    })?;
    Ok(names)
}

impl Versions {
    /// Says how the file of the text is called, when it is not `document.md`.
    #[must_use]
    pub fn with_text(mut self, name: &str) -> Versions {
        self.main = name.to_string();
        self
    }

    /// Whether every file of the folder is the document's: decker started the versions, here or at a co-author's.
    fn has_all(&self) -> bool {
        let mark = IGNORED.lines().next().unwrap_or_default();
        std::fs::read_to_string(self.folder.join(".gitignore")).is_ok_and(|text| text.contains(mark))
    }

    /// The files of the folder that differ from the last version and would go in the next.
    pub(crate) fn changed_files(&self) -> Result<BTreeSet<String>, HistoryError> {
        let mut options = StatusOptions::new();
        // Files that were never part of a version count: a new picture is a change.
        options.include_untracked(true).recurse_untracked_dirs(true);
        let statuses = self.repository.statuses(Some(&mut options))?;
        let mut names: BTreeSet<String> =
            statuses.iter().filter_map(|status| status.path().map(str::to_string)).collect();
        // A folder that has versions of its own is one name, with `/` at its end.
        names.retain(|name| !name.ends_with('/'));
        if !self.has_all() {
            let own = self.own(None)?;
            names.retain(|name| own.has(name));
        }
        Ok(names)
    }

    /// What tells the files of the document from the others, by its texts in the folder, in the last version and in
    /// `also`.
    fn own(&self, also: Option<&Tree>) -> Result<Own, HistoryError> {
        let mut own = Own { main: self.main.clone(), written: String::new() };
        let is_text = |name: &String| own.is_known(name) && TEXTS.iter().any(|end| name.ends_with(end));
        let last = self.repository.head().ok().and_then(|head| head.peel_to_tree().ok());
        let mut names: BTreeSet<String> = BTreeSet::from([own.main.clone()]);
        let mut written = String::new();
        for tree in last.iter().chain(also) {
            for name in names_in(tree)?.into_iter().filter(is_text) {
                let blob =
                    tree.get_path(Path::new(&name)).ok().and_then(|entry| self.repository.find_blob(entry.id()).ok());
                written.extend(blob.iter().map(|blob| String::from_utf8_lossy(blob.content()).into_owned() + "\n"));
                names.insert(name);
            }
        }
        let mut options = StatusOptions::new();
        options.include_untracked(true).recurse_untracked_dirs(true);
        let statuses = self.repository.statuses(Some(&mut options))?;
        names.extend(statuses.iter().filter_map(|status| status.path().map(str::to_string)).filter(is_text));
        for name in names {
            // One that is gone, or is no text, names nothing.
            written.extend(std::fs::read_to_string(self.folder.join(name)).map(|text| text + "\n"));
        }
        own.written = written;
        Ok(own)
    }

    /// The tree of the next version: the last one with these files as they are in the folder. The list of files that
    /// git keeps for the next commit follows for them; what the person put in it themselves stays.
    pub(crate) fn tree_with(&self, files: &BTreeSet<String>) -> Result<Tree<'_>, HistoryError> {
        let put = |index: &mut Index| -> Result<(), HistoryError> {
            for name in files {
                // A link that leads nowhere is there too.
                if self.folder.join(name).symlink_metadata().is_ok() {
                    index.add_path(Path::new(name))?;
                } else {
                    index.remove_all([name], None)?;
                }
            }
            Ok(())
        };
        let mut index = self.repository.index()?;
        match self.repository.head().and_then(|head| head.peel_to_tree()) {
            Ok(last) => index.read_tree(&last)?,
            Err(_) => index.clear()?,
        }
        put(&mut index)?;
        let tree = index.write_tree()?;
        index.read(true)?;
        put(&mut index)?;
        index.write()?;
        Ok(self.repository.find_tree(tree)?)
    }

    /// The files that going back to a version touches; `None` for all.
    pub(crate) fn files_to_restore(&self, version: &Tree) -> Result<Option<Vec<String>>, HistoryError> {
        if self.has_all() {
            return Ok(None);
        }
        let own = self.own(Some(version))?;
        let mut names: BTreeSet<String> = names_in(version)?.into_iter().collect();
        if let Ok(last) = self.repository.head().and_then(|head| head.peel_to_tree()) {
            names.extend(names_in(&last)?);
        }
        Ok(Some(names.into_iter().filter(|name| own.has(name)).collect()))
    }
}

#[cfg(test)]
mod tests {
    use git2::Repository;

    use super::*;
    use crate::Signer;

    /// Ana, who saves the versions of these tests.
    fn ana() -> Signer {
        Signer { name: "Ana".into(), email: String::new() }
    }

    #[test]
    fn a_version_in_somebody_s_repository_has_the_files_of_the_document_only() {
        let folder = tempfile::tempdir().expect("a folder");
        let write = |name: &str, text: &str| {
            let path = folder.path().join(name);
            std::fs::create_dir_all(path.parent().expect("a folder")).expect("made");
            std::fs::write(path, text).expect("written");
        };
        let read = |name: &str| std::fs::read_to_string(folder.path().join(name)).unwrap_or_default();
        Repository::init(folder.path()).expect("a repository");
        write("document.md", "+++\n[editions.b]\nvalues = \"values-B.toml\"\n+++\n\nOne.\n\n![Tank.](<pictures/the tank.svg>)\n\n![Pump.](pump.drawing)\n");
        write("pictures/the tank.svg", "<svg/>");
        write("pump.drawing/presentation.toml", "");
        write("values-B.toml", "");
        write("values-old.toml", "");
        write("notes.md", "Ben is slow.\n");
        write("code/run.py", "print(1)\n");
        let versions = Versions::start(folder.path()).expect("opened");
        let first = versions.save("First", &ana()).expect("saved").expect("a version");
        let tree = versions.commit(&first.id).expect("there").tree().expect("a tree");
        assert_eq!(
            names_in(&tree).expect("read"),
            ["document.md", "pictures/the tank.svg", "pump.drawing/presentation.toml", "values-B.toml"]
        );
        assert!(!versions.changed().expect("compared"), "the notes are no change of the document");

        // What the person put in git themselves is theirs to commit, and to change.
        let mut index = versions.repository.index().expect("the list");
        index.add_path(Path::new("code/run.py")).expect("added");
        index.write().expect("written");
        write("document.md", "Two.\n");
        std::fs::remove_file(folder.path().join("pictures/the tank.svg")).expect("deleted");
        let second = versions.save("Second", &ana()).expect("saved").expect("a version");
        let tree = versions.commit(&second.id).expect("there").tree().expect("a tree");
        assert_eq!(names_in(&tree).expect("read"), ["document.md", "pump.drawing/presentation.toml", "values-B.toml"]);
        let staged = Repository::open(folder.path()).expect("opened").index().expect("the list");
        assert!(staged.get_path(Path::new("code/run.py"), 0).is_some());

        write("code/run.py", "print(2)\n");
        versions.restore(&first.id).expect("restored");
        assert!(read("document.md").contains("One."));
        assert_eq!((read("pictures/the tank.svg"), read("code/run.py")), ("<svg/>".into(), "print(2)\n".into()));
        let staged = Repository::open(folder.path()).expect("opened").index().expect("the list");
        assert!(staged.get_path(Path::new("code/run.py"), 0).is_some());
    }
}

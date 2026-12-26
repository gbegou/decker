//! Writing a document in its files: which are written, and in what order.

use std::collections::BTreeSet;
use std::path::Path;

use decker_doc::format::{ChapterFault, Texts};
use decker_doc::{same_file_key, Document};

use super::{chapter_path, Kept, OnDisk};
use crate::folder::{Folder, FolderError};
use crate::put_whole::put_whole;
use crate::recovery::Copies;

/// What a save has to do.
struct Plan {
    /// The chapters to write, each with its file.
    write: Vec<(String, String)>,
    /// The text of the document, when it is to be written.
    main: Option<String>,
    /// The files that no chapter has any more.
    remove: Vec<String>,
}

impl Plan {
    /// How many files it touches.
    fn steps(&self) -> usize {
        self.write.len() + usize::from(self.main.is_some()) + self.remove.len()
    }
}

impl OnDisk {
    /// Writes the document in its files. Only those that differ from what was read or written
    /// last are touched, in this order, so that a stop between two of them loses nothing:
    ///
    /// 1. when there are several, the whole document in the recovery copy: were the save to stop
    ///    half way, the next opening offers it;
    /// 2. the chapters, then the text of the document, which names them: it never names a file
    ///    that is not there yet;
    /// 3. the files no chapter has any more go, if they hold what was read or written here.
    ///
    /// Gives the files that stay in the folder though no chapter has them: someone else changed
    /// them, or the system refused.
    ///
    /// # Errors
    ///
    /// Before anything is written: [`FolderError::Changed`] when someone else wrote one of the
    /// files to write (not with `over`, when the person was asked), [`FolderError::NotOurs`] and
    /// [`FolderError::NotRead`] for a file that is not to be written at all. Then
    /// [`FolderError::Io`] when a file cannot be written: those before it are, and the recovery
    /// copy has the whole.
    pub fn save(
        &mut self,
        folder: &Folder,
        document: &Document,
        over: bool,
        copies: &mut Copies,
    ) -> Result<Vec<String>, FolderError> {
        let texts = self.texts(folder, document)?;
        let plan = self.plan(folder, document, texts, over);
        self.refuse(folder, &plan, over)?;
        // The folder may have been renamed or moved while the document is open.
        let made = |path: &Path| std::fs::create_dir_all(path).map_err(|source| folder.io(path, source));
        made(folder.path())?;
        if plan.steps() > 1 {
            let whole = decker_doc::format::write(document).map_err(|source| super::not_written(folder, source))?;
            copies.keep_surely(&whole)?;
        }
        for (name, text) in plan.write {
            let path = folder.path().join(&name);
            path.parent().map_or(Ok(()), made)?;
            put_whole(&path, text.as_bytes(), true).map_err(|source| folder.io(&path, source))?;
            // What someone else wrote just after is not ours.
            let stamp = folder.written(&name).filter(|version| version.is_of(text.as_bytes()));
            let kept = Kept { raw: text.clone(), written: Some(text), stamp };
            if self.unread.remove(&name).is_some() {
                self.faults.retain(|(file, _)| *file != name);
            }
            self.chapters.insert(name, kept);
        }
        if let Some(text) = plan.main {
            put_whole(folder.file(), text.as_bytes(), true).map_err(|source| folder.io(folder.file(), source))?;
            let stamp = folder.changed().filter(|version| version.is_of(text.as_bytes()));
            self.main = Kept { raw: String::new(), written: Some(text), stamp };
            // The chapters that were in two places are in one now.
            self.faults.retain(|(_, fault)| *fault != ChapterFault::InPlace);
        }
        let mut left = plan.remove;
        left.retain(|name| !self.remove(folder, name));
        Ok(left)
    }

    /// The files of the document that a save would write or remove, or that hold it up: someone
    /// else wrote them. Nothing when a save would go through.
    pub fn held_up(&self, folder: &Folder, document: &Document) -> Vec<String> {
        let Ok(texts) = self.texts(folder, document) else { return Vec::new() };
        let plan = self.plan(folder, document, texts, false);
        self.of_others(folder, &plan).map(ToString::to_string).collect()
    }

    /// The files that were read or written here and that no chapter of the document has any more.
    pub fn gone(&self, document: &Document) -> Vec<String> {
        // Of a chapter open alone, the others are only not here.
        if self.only.is_some() {
            return Vec::new();
        }
        // Also the files of chapters that were not read, and of a second chapter with the same.
        let named: BTreeSet<&str> = document.chapter_files().iter().map(|chapter| chapter.file).collect();
        self.chapters.keys().filter(|name| !named.contains(name.as_str())).cloned().collect()
    }

    /// What is to be done to have these texts on the disk; `over`, in the place of whatever someone
    /// else wrote.
    fn plan(&self, folder: &Folder, document: &Document, texts: Texts, over: bool) -> Plan {
        let there = |name: &str| std::fs::symlink_metadata(folder.path().join(name)).is_ok();
        let is_saved = |name: &str, text: &str| {
            self.chapters.get(name).is_some_and(|kept| kept.written.as_deref() == Some(text)) && there(name)
        };
        let one_file = texts.chapters.is_empty() && self.chapters.is_empty();
        let main_is_saved = self.main.written.as_ref() == Some(&texts.main) && folder.file().exists();
        Plan {
            remove: self.gone(document),
            write: texts.chapters.into_iter().filter(|(name, text)| !is_saved(name, text)).collect(),
            // A document in one file is written each time it is asked: the person may want its
            // date to change, or their hand-written text put in order.
            main: (self.only.is_none() && (one_file || !main_is_saved || over && self.changed(folder).main))
                .then_some(texts.main),
        }
    }

    /// The files of a plan that someone else wrote since they were read or written here. The text
    /// of the document holds up everything: theirs may not name the chapters of this one any more.
    fn of_others<'a>(&'a self, folder: &'a Folder, plan: &'a Plan) -> impl Iterator<Item = &'a str> {
        let changed = self.changed(folder);
        let main = (plan.steps() > 0 && changed.main).then(|| folder.file().file_name()?.to_str()).flatten();
        let chapters = plan.write.iter().map(|(name, _)| name).chain(&plan.remove);
        let theirs = chapters.filter(move |name| self.chapters.contains_key(*name) && changed.chapters.contains(*name));
        main.into_iter().chain(theirs.map(String::as_str))
    }

    /// Refuses a plan that would lose what somebody wrote.
    fn refuse(&self, folder: &Folder, plan: &Plan, over: bool) -> Result<(), FolderError> {
        for (name, _) in &plan.write {
            let path = chapter_path(folder, name);
            let fault = self.faults.iter().find(|(file, _)| self.unread.contains_key(name) && file == name);
            // Of a file that was not there and still is not, there is nothing to write over. The chapter has
            // its text again, from a recovery copy: one that has none is not in the plan.
            let nothing_there = || std::fs::symlink_metadata(folder.path().join(name)).is_err();
            if let Some((_, fault)) = fault.filter(|(_, fault)| *fault != ChapterFault::NotFound || !nothing_there()) {
                return Err(FolderError::NotRead { path: name.clone(), fault: fault.clone() });
            }
            match path {
                Err(ChapterFault::NotFound) => {}
                Err(fault) => return Err(FolderError::NotRead { path: name.clone(), fault }),
                Ok(path) if !self.is_ours(folder, name) && std::fs::symlink_metadata(&path).is_ok() => {
                    return Err(FolderError::NotOurs { path: name.clone() });
                }
                Ok(_) => {}
            }
        }
        let theirs = if over { None } else { self.of_others(folder, plan).next() };
        theirs.map_or(Ok(()), |name| Err(FolderError::Changed { path: folder.path().join(name).display().to_string() }))
    }

    /// Whether a file was read or written here. On a disk that does not tell capitals apart, it
    /// may be under another name: `Tank.md` for `tank.md`.
    fn is_ours(&self, folder: &Folder, name: &str) -> bool {
        self.chapters.contains_key(name) || self.chapters.keys().any(|known| is_same_file(folder, known, name))
    }

    /// Removes a file that no chapter has any more, and says whether nothing of it is left. It
    /// stays when it does not hold what was read or written here: what someone else wrote in it
    /// is nowhere else.
    fn remove(&mut self, folder: &Folder, name: &str) -> bool {
        let Some(kept) = self.chapters.remove(name) else { return true };
        // Its name was only written otherwise.
        if self.chapters.keys().any(|other| is_same_file(folder, name, other)) {
            return true;
        }
        let path = folder.path().join(name);
        match std::fs::read_to_string(&path) {
            Ok(text) if text == kept.raw => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return true,
            _ => return false,
        }
        if let Err(error) = std::fs::remove_file(&path) {
            log::warn!("the file of a chapter that is no more stays: {} ({error})", path.display());
            return false;
        }
        // The system refuses for a folder that holds something else.
        if let Some(parent) = path.parent().filter(|parent| *parent != folder.path()) {
            let _ = std::fs::remove_dir(parent);
        }
        true
    }
}

/// Whether two names that differ by capitals at most lead to one file.
fn is_same_file(folder: &Folder, one: &str, other: &str) -> bool {
    if same_file_key(one) != same_file_key(other) {
        return false;
    }
    let full = |name: &str| folder.path().join(name).canonicalize().ok();
    one == other || full(one).is_some() && full(one) == full(other)
}

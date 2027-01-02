//! The files a document reads while it is typeset: its pictures, its bibliography.
//!
//! The caller makes the [`Files`] of a folder and keeps them from one run to the next: a file is read
//! when Typst first asks for it, and again only when it changed.

use std::collections::{BTreeSet, HashMap};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use typst::foundations::Bytes;
use typst::text::Font;

use crate::files_read::{date_of, FilesRead};
use crate::rehearsal::Patience;

/// The folder of the document in which font files are put.
pub const FONTS_FOLDER: &str = "fonts";

/// The font files read, with the dates they were changed, and the fonts in them.
type ReadFonts = (Vec<(PathBuf, SystemTime)>, Vec<Font>);

/// Where the files a document names are found.
///
/// A document names its files by their path from its own folder (`figures/tank.png`);
/// nothing outside that folder can be read.
#[derive(Debug, Default)]
pub struct Files {
    /// Files given with their content, by path.
    given: HashMap<String, Bytes>,
    /// Files made while the document is typeset, by path: the pictures of its drawings
    /// (see `drawing.rs`).
    made: Mutex<HashMap<String, Bytes>>,
    /// The folder the other files are read from, if any.
    folder: Option<PathBuf>,
    /// The files already read from the folder, with when they were last changed: a
    /// picture is read once, not at every keystroke.
    ///
    /// A `Mutex` lets this be filled through a shared `&Files`: it lends its content to
    /// one user at a time.
    read: Mutex<HashMap<PathBuf, (SystemTime, Bytes)>>,
    /// The paths of the files that were asked for and found, since these `Files` were
    /// made: what a document needs beside its text (see [`Files::used`]).
    used: Mutex<BTreeSet<String>>,
    /// The fonts of the `fonts/` folder, with the files and dates they were read from: they
    /// are read again only when that list changes.
    fonts: Mutex<ReadFonts>,
    /// Whether the code of the document is waited for (`rehearsal.rs`).
    waiting: Waiting,
    /// Where the files read from the folder are noted, if anywhere.
    noted: Option<Arc<FilesRead>>,
}

/// How the code of a document is waited for while it is tried elsewhere.
#[derive(Debug, Clone, Default)]
struct Waiting {
    /// How long; `None` when nobody can be asked.
    patience: Option<Arc<Patience>>,
    /// Whether the caller cannot wait at all.
    hurried: bool,
    /// Whether something was left undone because of that.
    had_to: Arc<AtomicBool>,
    /// Whether something stands in the place of code that is still tried.
    stands_in: Arc<AtomicBool>,
}

impl Files {
    /// No file at all.
    pub fn none() -> Files {
        Files::default()
    }

    /// The files of a folder: that of the document.
    pub fn folder(folder: &Path) -> Files {
        Files { folder: Some(folder.to_path_buf()), ..Files::default() }
    }

    /// Adds a file with its content. It is found before the files of the folder.
    #[must_use]
    pub fn with(mut self, path: &str, content: Vec<u8>) -> Files {
        self.given.insert(path.to_string(), Bytes::new(content));
        self
    }

    /// Has each file read from the folder noted there, with its date.
    #[must_use]
    pub fn noted_in(mut self, noted: Arc<FilesRead>) -> Files {
        self.noted = Some(noted);
        self
    }

    /// Says who is asked when the document's own code takes long.
    #[must_use]
    pub fn waited_for_by(mut self, patience: Arc<Patience>) -> Files {
        self.waiting.patience = Some(patience);
        self
    }

    /// Says that the document is typeset where nothing can be waited for: when its own code must first be tried
    /// elsewhere, it is refused with an error that has nothing in it ([`CompileError::is_to_wait`]). Code that is
    /// being tried for long ([`Patience::meanwhile`]) is left out instead, and what is typeset is not to be kept
    /// ([`Files::has_stand_ins`]).
    ///
    /// [`CompileError::is_to_wait`]: crate::CompileError::is_to_wait
    #[must_use]
    pub fn in_a_hurry(mut self) -> Files {
        self.waiting = Waiting { patience: self.waiting.patience, hurried: true, ..Waiting::default() };
        self
    }

    /// The same files, for a run that cannot wait beside one that does ([`Files::in_a_hurry`]).
    #[must_use]
    pub fn again_in_a_hurry(&self) -> Files {
        let (given, folder) = (self.given.clone(), self.folder.clone());
        let made = Mutex::new(self.made.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone());
        let (waiting, noted) = (self.waiting.clone(), self.noted.clone());
        Files { given, made, folder, waiting, noted, ..Files::default() }.in_a_hurry()
    }

    /// The same files, for something of the document that is typeset by itself: a drawing. What is said of one
    /// is said of the other.
    pub(crate) fn waiting_as(mut self, other: &Files) -> Files {
        self.waiting = other.waiting.clone();
        self
    }

    /// Whether a run with these files could not do all, as it could not wait ([`Files::in_a_hurry`]).
    pub fn had_to_wait(&self) -> bool {
        self.waiting.had_to.load(Ordering::Relaxed)
    }

    /// Whether something stands in the place of code that is still tried elsewhere ([`Files::in_a_hurry`]).
    pub fn has_stand_ins(&self) -> bool {
        self.waiting.stands_in.load(Ordering::Relaxed)
    }

    /// See [`Files::had_to_wait`].
    pub(crate) fn has_to_wait(&self) {
        self.waiting.had_to.store(true, Ordering::Relaxed);
    }

    /// See [`Files::has_stand_ins`].
    pub(crate) fn puts_stand_ins(&self) {
        self.waiting.stands_in.store(true, Ordering::Relaxed);
    }

    /// See [`Files::in_a_hurry`].
    pub(crate) fn is_hurried(&self) -> bool {
        self.waiting.hurried
    }

    /// Who is asked ([`Files::waited_for_by`]).
    pub fn patience(&self) -> Option<Arc<Patience>> {
        self.waiting.patience.clone()
    }

    /// The files that are not in the folder: those given, those made.
    pub(crate) fn beside(&self) -> Vec<(String, Vec<u8>)> {
        let made = self.made.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        self.given.iter().chain(made.iter()).map(|(path, bytes)| (path.clone(), bytes.to_vec())).collect()
    }

    /// The folder the files are read from, if any.
    pub(crate) fn folder_path(&self) -> Option<&Path> {
        self.folder.as_deref()
    }

    /// Adds a file made while the document is typeset (the picture of a drawing), found
    /// before the files of the folder. Through a shared `&Files`, as the files read are.
    pub(crate) fn put(&self, path: &str, content: Bytes) {
        let mut made = self.made.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        made.insert(path.to_string(), content);
    }

    /// Notes files read for something of the document that is typeset by itself: a drawing.
    pub(crate) fn note_read(&self, files: &[(PathBuf, Option<SystemTime>)]) {
        let Some(noted) = &self.noted else { return };
        files.iter().for_each(|(file, date)| noted.note(file.clone(), *date));
    }

    /// The content of a file, or `None` when there is no such file.
    pub(crate) fn read(&self, path: &Path) -> Option<Bytes> {
        // Paths are compared with `/` whatever the system.
        let name = path.to_string_lossy().replace('\\', "/");
        let name = name.trim_start_matches('/');
        let found = self.find(name, path)?;
        let mut used = self.used.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if !used.contains(name) {
            used.insert(name.to_string());
        }
        Some(found)
    }

    /// The files that were read so far, each with its path and its content, in the
    /// order of their paths: the pictures, bibliographies and data a document needed
    /// when it was typeset. An export that must stand on its own copies these. An SVG picture names decker's fonts
    /// too, as on the pages: Typst alone would print its letters in another one.
    pub fn used(&self) -> Vec<(String, Vec<u8>)> {
        let names: Vec<String> = {
            let used = self.used.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            used.iter().cloned().collect()
        };
        let content = |name: String| {
            let bytes = self.find(&name, Path::new(&name))?;
            let printed = crate::svg_letters::as_printed(Path::new(&name), bytes).to_vec();
            Some((name, printed))
        };
        names.into_iter().filter_map(content).collect()
    }

    /// The fonts of the `fonts/` folder of the document: its `.ttf`, `.otf` and collection
    /// files. Empty when there is no folder.
    pub(crate) fn fonts(&self) -> Vec<Font> {
        let Some(folder) = &self.folder else { return Vec::new() };
        let listed = font_files(&folder.join(FONTS_FOLDER));
        let mut kept = self.fonts.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if kept.0 != listed {
            let mut fonts = Vec::new();
            for (file, _) in &listed {
                if let Ok(content) = std::fs::read(file) {
                    fonts.extend(Font::iter(Bytes::new(content)));
                }
            }
            *kept = (listed, fonts);
        }
        kept.1.clone()
    }

    /// The content of a file by its name with `/`, which is `path`.
    fn find(&self, name: &str, path: &Path) -> Option<Bytes> {
        if let Some(bytes) = self.given.get(name) {
            return Some(bytes.clone());
        }
        {
            // In a block of its own, so that the lock is let go before the folder is read.
            let made = self.made.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(bytes) = made.get(name) {
                return Some(bytes.clone());
            }
        }
        let folder = self.folder.as_ref()?;
        // Only plain names go down from the folder: `..` or a root would leave it.
        if !path.components().all(|part| matches!(part, Component::Normal(_))) {
            return None;
        }
        let file = folder.join(path);
        let changed = date_of(&file);
        if let Some(noted) = &self.noted {
            noted.note(file.clone(), changed);
        }
        let changed = changed?;
        // A poisoned lock (another thread panicked while holding it) still holds a usable
        // table.
        let mut read = self.read.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((when, bytes)) = read.get(&file) {
            if *when == changed {
                return Some(bytes.clone());
            }
        }
        let bytes = Bytes::new(std::fs::read(&file).ok()?);
        read.insert(file, (changed, bytes.clone()));
        Some(bytes)
    }
}

/// Whether a file is a font or a collection of fonts, by its ending.
pub(crate) fn is_font(path: &Path) -> bool {
    let extension = path.extension().map(|text| text.to_string_lossy().to_ascii_lowercase());
    matches!(extension.as_deref(), Some("ttf" | "otf" | "ttc" | "otc"))
}

/// The font files of a folder with the dates they were changed, in alphabetical order.
fn font_files(folder: &Path) -> Vec<(PathBuf, SystemTime)> {
    let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
    let mut found: Vec<(PathBuf, SystemTime)> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| is_font(path))
        .filter_map(|path| {
            let changed = std::fs::metadata(&path).and_then(|metadata| metadata.modified()).ok()?;
            Some((path, changed))
        })
        .collect();
    found.sort();
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_files_are_found_by_their_path() {
        let files = Files::none().with("figures/tank.png", vec![1, 2, 3]);
        assert_eq!(files.read(Path::new("figures/tank.png")).map(|bytes| bytes.len()), Some(3));
        assert!(files.read(Path::new("figures/other.png")).is_none());
    }

    #[test]
    fn a_folder_is_read_and_never_left() {
        let folder = std::env::temp_dir().join(format!("decker-typeset-files-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("inside")).unwrap();
        std::fs::write(folder.join("inside/data.csv"), "1,2").unwrap();
        let files = Files::folder(&folder.join("inside"));
        assert_eq!(files.read(Path::new("data.csv")).map(|bytes| bytes.len()), Some(3));
        // Read again, from what was kept.
        assert_eq!(files.read(Path::new("data.csv")).map(|bytes| bytes.len()), Some(3));
        assert!(files.read(Path::new("../inside/data.csv")).is_none());
        assert!(files.read(&folder.join("inside/data.csv")).is_none());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}

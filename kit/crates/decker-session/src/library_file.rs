//! A person's library file: the one file, named by a setting, that documents take what they
//! need from. The library `.bib` and the library `notations.toml` are two of them and work
//! the same way, so what they share is here once.
//!
//! * the path is a per-person setting ([`Settings`]), chosen and cleared by a window;
//! * the file is read when a panel opens, when asked and when it changed, and kept parsed
//!   ([`LibraryFile::load`]) so that a window gets summaries of thousands of entries at once;
//! * a change to the file reads it again first, changes only what it is about (so an edit
//!   made by another program meanwhile is not lost) and writes it whole or not at all
//!   ([`LibraryFile::rewrite`]); it is outside the undo history of any document;
//! * a document's entry and its twin in the library file are compared the same way
//!   ([`Presence`]).

use std::path::{Path, PathBuf};

use decker_science::bib::{BibSource, KeyRule};
use decker_science::notations::{NotationSet, NotationSource};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::kept_text;
use crate::settings::{LibraryKind, Settings, PICTURES_FILE};
use crate::written::Written;

/// What a library file holds once read: made from its text, and able to give it back.
pub trait LibraryText: Sized {
    /// Reads the text. Reading never fails: what is wrong with the text is kept to be
    /// told, not thrown.
    fn parse(text: &str) -> Self;
    /// The text, as it stands after changes.
    fn kept(&self) -> String;
}

impl LibraryText for BibSource {
    fn parse(text: &str) -> Self {
        BibSource::parse(text)
    }

    fn kept(&self) -> String {
        self.text()
    }
}

/// A notation library read: its text, and the set that text means (or why it does not
/// mean one).
#[derive(Debug, Clone)]
pub struct LibraryNotations {
    /// The text, which changes are made on.
    pub source: NotationSource,
    /// What the text means; the reason it cannot be read otherwise.
    pub set: Result<NotationSet, String>,
}

impl LibraryText for LibraryNotations {
    fn parse(text: &str) -> Self {
        let source = NotationSource::parse(text);
        let set = source.set().map_err(|error| error.to_string());
        LibraryNotations { source, set }
    }

    fn kept(&self) -> String {
        self.source.text().to_string()
    }
}

/// Why a file someone chose cannot be a library of this kind: it is a document, a picture, or notations
/// asked of a text that holds none. `None` for one that can, or that is not there: reading it says why.
pub(crate) fn not_a_library(path: &Path, kind: LibraryKind) -> Option<String> {
    /// How much of the file is looked at: a text has no zero byte, and nearly every other file soon has one.
    const LOOKED_AT: usize = 1024;
    let bytes = std::fs::read(path).ok()?;
    let ending = |wanted: &str| path.extension().is_some_and(|ending| ending.eq_ignore_ascii_case(wanted));
    let named = path.file_name().unwrap_or(path.as_os_str());
    let is_other = match kind {
        LibraryKind::Bibliography => false,
        LibraryKind::Notations => {
            !ending("toml") && kept_text::Encoding::read(&bytes).0.parse::<toml::Table>().is_err()
        }
        LibraryKind::Pictures => !named.eq_ignore_ascii_case(PICTURES_FILE),
    };
    if !is_other && !bytes.iter().take(LOOKED_AT).any(|byte| *byte == 0) {
        return None;
    }
    let name = named.to_string_lossy();
    Some(match kind {
        LibraryKind::Bibliography => format!("{name} is not a bibliography. Choose a file that ends in .bib."),
        LibraryKind::Notations => format!("{name} is not a notation file. Choose a file that ends in .toml."),
        LibraryKind::Pictures => format!("{name} is not a picture library. Choose a file named {PICTURES_FILE}."),
    })
}

/// Whether the document has an entry, and whether it differs from its twin in the library
/// file. A window marks both on a row of the library file's list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Presence {
    /// Whether the document has an entry of this name.
    pub in_document: bool,
    /// Whether the document's entry is not the same as the library file's.
    pub differs: bool,
}

impl Presence {
    /// Compares the document's entry (`mine`, if it has one) with the library file's
    /// (`theirs`), `same` saying when two are the same.
    pub fn of<T>(mine: Option<&T>, theirs: &T, same: impl Fn(&T, &T) -> bool) -> Presence {
        Presence { in_document: mine.is_some(), differs: mine.is_some_and(|mine| !same(mine, theirs)) }
    }
}

/// A file that was read, parsed once.
#[derive(Debug, Clone)]
struct Loaded<T> {
    /// Where it is.
    path: PathBuf,
    /// What it holds.
    parsed: T,
    /// Its version, to notice that it changed.
    stamp: Option<Written>,
}

/// A library file of one kind: its setting, and what was last read from it.
#[derive(Debug, Clone)]
pub struct LibraryFile<T> {
    /// Where the person's settings are.
    settings: Settings,
    /// Which file this is.
    kind: LibraryKind,
    /// The file as last read.
    loaded: Option<Loaded<T>>,
    /// Why the last reading failed.
    error: Option<String>,
}

impl<T: LibraryText> LibraryFile<T> {
    /// The library file of a kind, named in `settings`; nothing is read yet.
    pub fn new(settings: Settings, kind: LibraryKind) -> LibraryFile<T> {
        LibraryFile { settings, kind, loaded: None, error: None }
    }

    /// The path the setting names, if it names one.
    pub fn path(&self) -> Option<PathBuf> {
        self.settings.library(self.kind)
    }

    /// How this person's citation keys are made.
    pub fn key_rule(&self) -> KeyRule {
        self.settings.key_rule()
    }

    /// The path as text, for a window.
    pub fn path_text(&self) -> Option<String> {
        self.path().map(|path| path.to_string_lossy().into_owned())
    }

    /// What was last read; `None` before the first reading, without a setting, and when
    /// the file could not be read.
    pub fn parsed(&self) -> Option<&T> {
        self.loaded.as_ref().map(|loaded| &loaded.parsed)
    }

    /// Why the last reading failed, if it did.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Reads the file again when `reload` is asked, the setting changed or the file did, else
    /// keeps what was read. A file that cannot be read leaves nothing read and says why.
    pub fn load(&mut self, reload: bool) {
        let path = self.path();
        let now = path.as_deref().and_then(Written::of);
        let same = |loaded: &Loaded<T>| Some(&loaded.path) == path.as_ref() && loaded.stamp == now;
        if !reload && self.loaded.as_ref().is_some_and(same) {
            return;
        }
        self.loaded = None;
        self.error = None;
        let Some(path) = path else { return };
        match kept_text::read(&path) {
            Ok((text, _)) => {
                self.loaded = Some(Loaded { path, parsed: T::parse(&text), stamp: now });
            }
            Err(error) => self.error = Some(error),
        }
    }

    /// Sets the file (`None` or an empty path clears the setting) and reads it.
    ///
    /// # Errors
    ///
    /// A sentence saying why: the file is no library, or the setting could not be saved. The one chosen before stays.
    pub fn choose(&mut self, path: Option<&str>) -> Result<(), String> {
        let path = path.map(str::trim).filter(|path| !path.is_empty()).map(PathBuf::from);
        if let Some(why) = path.as_deref().and_then(|path| not_a_library(path, self.kind)) {
            return Err(why);
        }
        self.settings.set_library(self.kind, path.as_deref()).map_err(|error| error.to_string())?;
        self.load(true);
        Ok(())
    }

    /// Changes the file: reads it again, lets `edit` change what it is about (it answers
    /// how many entries it touched) and writes the file, whole or not at all, only when
    /// the text changed.
    ///
    /// # Errors
    ///
    /// A sentence saying why: no file is set, it cannot be read or written, or `edit` said
    /// no. The file is then as it was.
    pub fn rewrite(&mut self, edit: impl FnOnce(&mut T) -> Result<usize, String>) -> Result<usize, String> {
        let path = self.path().ok_or("no library file is chosen")?;
        let (before, encoding) = kept_text::read(&path)?;
        let mut parsed = T::parse(&before);
        let count = edit(&mut parsed)?;
        let after = parsed.kept();
        if after != before {
            kept_text::write(&path, &after, encoding)?;
        }
        let stamp = Written::of(&path);
        self.loaded = Some(Loaded { path, parsed, stamp });
        self.error = None;
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    //! The shared behavior of the library files, tried on the notations one.

    use super::*;

    /// A library file in a folder, with settings in another.
    fn library(text: &str) -> (LibraryFile<LibraryNotations>, tempfile::TempDir, PathBuf) {
        let place = tempfile::tempdir().expect("a folder");
        let file = place.path().join("notations.toml");
        std::fs::write(&file, text).expect("written");
        let mut library = LibraryFile::new(Settings::at(Some(place.path().join("settings"))), LibraryKind::Notations);
        library.choose(Some(&file.to_string_lossy())).expect("chosen");
        (library, place, file)
    }

    #[test]
    fn a_file_is_read_again_when_it_changed_and_when_asked() {
        let (mut library, _place, file) = library("[notations.aa]\nsymbol = 'a'\n");
        assert_eq!(library.parsed().expect("read").set.as_ref().expect("a set").notations.len(), 1);
        std::fs::write(&file, "[notations.aa]\nsymbol = 'a'\n[notations.bb]\nsymbol = 'b'\n").expect("written");
        library.load(false);
        assert_eq!(library.parsed().expect("read").set.as_ref().expect("a set").notations.len(), 2);
    }

    #[test]
    fn a_change_keeps_what_another_program_wrote_meanwhile_and_skips_a_no_op_write() {
        let (mut library, _place, file) = library("[notations.aa]\nsymbol = 'a'\n");
        std::fs::write(&file, "[notations.aa]\nsymbol = 'a'\n# added elsewhere\n").expect("written");
        let before = std::fs::metadata(&file).expect("exists").modified().expect("a time");
        assert_eq!(library.rewrite(|_| Ok(0)).expect("nothing to do"), 0);
        assert_eq!(std::fs::metadata(&file).expect("exists").modified().expect("a time"), before);
        library
            .rewrite(|parsed| {
                parsed
                    .source
                    .put(None, decker_science::notations::Entry::Notation(Default::default()))
                    .map(|()| 1)
                    .or(Ok(0))
            })
            .ok();
        assert!(std::fs::read_to_string(&file).expect("read").contains("# added elsewhere"));
    }

    #[test]
    fn a_missing_file_says_why_and_a_cleared_setting_reads_nothing() {
        let (mut library, place, _file) = library("");
        library.choose(Some(&place.path().join("nothing.toml").to_string_lossy())).expect("chosen");
        assert!(library.parsed().is_none() && library.error().is_some());
        library.choose(None).expect("cleared");
        assert!(library.parsed().is_none() && library.error().is_none() && library.path().is_none());
    }

    #[test]
    fn a_document_chosen_as_a_library_is_refused_by_name_and_the_library_stays() {
        let (mut library, place, file) = library("[notations.aa]\nsymbol = 'a'\n");
        for (name, bytes) in
            [("paper.dkw", &b"PK\x03\x04\x14\0"[..]), ("notes.md", b"Words of a note.\n"), ("a.toml", b"\0")]
        {
            std::fs::write(place.path().join(name), bytes).expect("written");
            let why = library.choose(Some(&place.path().join(name).to_string_lossy())).expect_err(name);
            assert_eq!(why, format!("{name} is not a notation file. Choose a file that ends in .toml."));
        }
        assert_eq!(library.path(), Some(file));
        assert!(library.parsed().is_some());
    }

    #[test]
    fn presence_tells_a_missing_twin_from_a_different_one() {
        let same = |a: &i32, b: &i32| a == b;
        assert_eq!(Presence::of(None, &1, same), Presence { in_document: false, differs: false });
        assert_eq!(Presence::of(Some(&1), &1, same), Presence { in_document: true, differs: false });
        assert_eq!(Presence::of(Some(&2), &1, same), Presence { in_document: true, differs: true });
    }
}

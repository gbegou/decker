//! Reading the companions of a document from its folder, and saying what is wrong in them.
//!
//! The other half of [`Companions`] (`companions.rs`) gives the typesetter what is read here. Nothing in this file
//! stops a document from opening: each `read_…` function keeps what it can, and adds a [`Diagnostic`] for the rest.

use std::collections::BTreeSet;
use std::sync::Arc;

use decker_doc::{Diagnostic, Place};
use decker_science::bib::{bib_keys, BibSource};
use decker_science::notations::{flat_name, Problem, NOTATIONS_FILE};
use decker_science::values::VALUES_FILE;
use decker_science::{BibFile, NotationSet, Values};
use decker_typeset::{readable_bib, Mended, DEFINITIONS_FILE};

use super::{is_hayagriva, Bibliography, Companions};
use crate::folder::{Folder, FolderError};

/// Says that git left two versions of some lines in a file, if it did.
fn two_versions(name: &str, text: &str) -> Option<Diagnostic> {
    let lines = decker_doc::format::two_versions(text);
    let first = *lines.first()?;
    let place = Place::File { name: name.to_string(), line: Some(first) };
    let places = lines.len();
    let message = format!(
        "{name}: git left two versions of the same lines in {places} place{}.",
        if places == 1 { "" } else { "s" }
    );
    let hint = "Open the file in a text editor. In each place keep one version, and delete the lines with \
                <<<<<<<, ======= and >>>>>>>.";
    Some(Diagnostic::error("git.two_versions", place, message).with_hint(hint))
}

impl Companions {
    /// Reads the notations of a folder. This comes first when a document is opened: the
    /// names of the acronyms are needed to read the text.
    pub fn of(folder: &Folder) -> Companions {
        let mut companions = Companions::default();
        companions.read_notations(folder);
        companions
    }

    /// Reads the files of the folder that formulas use again: the notations, the named values
    /// (`values.toml`), and the Typst definitions (`definitions.typ`).
    pub fn read_notations(&mut self, folder: &Folder) {
        self.reads += 1;
        self.notations_said.clear();
        self.read_values(folder);
        self.definitions = None;
        match std::fs::read_to_string(folder.path().join(DEFINITIONS_FILE)) {
            Ok(text) => {
                self.notations_said.extend(two_versions(DEFINITIONS_FILE, &text));
                self.definitions = Some(text);
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                let place = Place::File { name: DEFINITIONS_FILE.to_string(), line: None };
                let said =
                    Diagnostic::error("definitions.unreadable", place, decker_disk::refused(DEFINITIONS_FILE, &error));
                self.notations_said.push(said.with_hint("The document is shown without its definitions."));
            }
        }
        self.mended = None;
        let notations = folder.read_beside(NOTATIONS_FILE).ok().flatten().unwrap_or_default();
        self.notations_said.extend(two_versions(NOTATIONS_FILE, &notations));
        self.notations = match NotationSet::load_sound(folder.path()) {
            Ok(found) => found.map(|(set, wrong)| {
                self.say_broken(folder, &set, wrong);
                set
            }),
            Err(error) => {
                let place = Place::File { name: NOTATIONS_FILE.to_string(), line: None };
                self.notations_said.push(
                    Diagnostic::error("notations.unreadable", place, error.to_string())
                        .with_hint("The document is shown without its notations."),
                );
                None
            }
        };
        let unread = self.notations.iter().flat_map(NotationSet::unread);
        self.notations_said.extend(unread.map(|(field, of)| {
            let place = Place::File { name: NOTATIONS_FILE.to_string(), line: None };
            let whose = match of.as_slice() {
                [] => String::new(),
                [one] => format!(" of {one}"),
                [one, others @ ..] => format!(" of {one} and {} more", others.len()),
            };
            Diagnostic::warning(
                "notations.unknown_field",
                place,
                format!("{NOTATIONS_FILE}: decker doesn't know the field `{field}`{whose}."),
            )
            .with_hint(UNREAD_HINT)
        }));
    }

    /// Reads the named values, and says what is wrong in their file.
    fn read_values(&mut self, folder: &Folder) {
        self.values = Arc::default();
        let place = |line| Place::File { name: VALUES_FILE.to_string(), line };
        let unreadable = |why: String| {
            Diagnostic::error("values.unreadable", place(None), format!("Could not read {VALUES_FILE}: {why}."))
                .with_hint("The formulas are shown without their values.")
        };
        let text = match folder.read_beside(VALUES_FILE) {
            Ok(None) => return,
            Ok(Some(text)) => text,
            Err(error) => return self.notations_said.push(unreadable(error.to_string())),
        };
        self.notations_said.extend(two_versions(VALUES_FILE, &text));
        let (values, wrong) = match Values::parse(&text) {
            Ok(read) => read,
            Err(why) => return self.notations_said.push(unreadable(why)),
        };
        self.values = Arc::new(values);
        for one in wrong {
            let whose = if one.name.is_empty() { String::new() } else { format!(" of {}", one.name) };
            self.notations_said.push(if one.is_unknown_field {
                let message = format!("{VALUES_FILE}: decker doesn't know the field `{}`{whose}.", one.message);
                Diagnostic::warning("values.unknown_field", place(line_of(&text, &one.name)), message)
                    .with_hint(UNREAD_HINT)
            } else {
                let value = if one.name.is_empty() { "the values".into() } else { format!("the value {:?}", one.name) };
                let message = format!("Could not read {value}: {}.", one.message);
                Diagnostic::error("values.entry", place(line_of(&text, &one.name)), message)
                    .with_hint("The document is shown without it. The other values stay.")
            });
        }
    }

    /// Says which entries of the notations are left out, being `wrong` in the file, and which are shown as
    /// plain words because Typst cannot read them.
    fn say_broken(&mut self, folder: &Folder, set: &NotationSet, wrong: Vec<Problem>) {
        let text = folder.read_beside(NOTATIONS_FILE).ok().flatten().unwrap_or_default();
        let mut say = |name: &str, message: String, hint: &str| {
            let place = Place::File { name: NOTATIONS_FILE.to_string(), line: line_of(&text, name) };
            self.notations_said.push(Diagnostic::error("notations.entry", place, message).with_hint(hint));
        };
        for problem in wrong {
            let message = format!("Could not read {}: {}.", problem.place, problem.message);
            say(problem.place.name(), message, "The document is shown without it. The other notations stay.");
        }
        let Some((mended, broken)) = decker_typeset::readable_notations(set) else { return };
        for one in broken {
            let hint = if one.is_definition {
                "Its name is printed instead. The other notations stay."
            } else {
                "Its text is printed as it is typed."
            };
            say(&one.name, format!("Could not typeset the notation {:?}: {}.", one.name, one.message), hint);
        }
        self.mended = Some(mended);
    }

    /// Reads the bibliography files a document names (`names` is
    /// [`decker_doc::Metadata::bibliography`]). Called when a document is opened, and
    /// again when the list or a file changes.
    pub fn read_bibliography(&mut self, folder: &Folder, names: &[String]) {
        self.reads += 1;
        self.bibliography.clear();
        self.bibliography_said.clear();
        // The keys met so far, in all the files.
        let mut keys = BTreeSet::new();
        for name in names {
            let read = self.read_bibliography_file(folder, name, &mut keys);
            self.bibliography.extend(read);
        }
    }

    /// Reads one bibliography file, and says what is wrong in it; `None` when it cannot be read. Its keys are added to
    /// `keys`, those of the files before it.
    fn read_bibliography_file(
        &mut self,
        folder: &Folder,
        name: &str,
        keys: &mut BTreeSet<String>,
    ) -> Option<Bibliography> {
        let place = || Place::File { name: name.to_string(), line: None };
        // `read_beside` refuses a name that leads out of the folder: a document that
        // came from someone else cannot make decker read other files of the person's.
        let read = match folder.read_beside(name) {
            Ok(Some(text)) => Ok(text),
            Ok(None) => Err("it is not in the document folder".to_string()),
            Err(FolderError::Io { source, .. }) => Err(decker_disk::why(name, &source)),
            Err(error) => Err(error.to_string()),
        };
        let text = match read {
            Ok(text) => text,
            Err(why) => {
                let message = format!("Could not read the bibliography file {name}: {why}.");
                self.bibliography_said.push(Diagnostic::error("bibliography.unreadable", place(), message));
                return None;
            }
        };
        self.bibliography_said.extend(two_versions(name, &text));
        let mended = match is_hayagriva(name) {
            true => Mended { text: text.clone(), changes: vec![] },
            false => readable_bib(&self.for_typst(name, &text, keys)),
        };
        for change in &mended.changes {
            self.bibliography_said.push(
                Diagnostic::note("bibliography.mended", place(), format!("{name}: {change}."))
                    .with_hint("The file is not changed."),
            );
        }
        let in_words = if is_hayagriva(name) { None } else { BibSource::parse(&mended.text).in_words() };
        Some(Bibliography {
            name: name.to_string(),
            file: BibFile::parse(&text),
            keys: bib_keys(&text).into_iter().collect(),
            in_words: in_words.map(|source| source.text()),
            mended: mended.text != text,
            text: mended.text,
        })
    }

    /// The text of a BibTeX file as Typst is to read it. Typst refuses a key given twice, in one file or in two, and
    /// prints the commands of titles. What the pages then do not show is said.
    fn for_typst(&mut self, name: &str, text: &str, keys: &mut BTreeSet<String>) -> String {
        let place = || Place::File { name: name.to_string(), line: None };
        let mut source = BibSource::parse(text);
        for key in source.for_typst(keys) {
            let message = format!("{name}: the key {key} is given twice. Citations use its first entry.");
            self.bibliography_said.push(
                Diagnostic::warning("bibliography.twice", place(), message)
                    .with_hint("Give the other entry a key of its own."),
            );
        }
        let volumes = source.volumes_not_printed();
        if !volumes.is_empty() {
            let named: Vec<String> = volumes.iter().map(|(key, volume)| format!("{key} ({volume})")).collect();
            let message =
                format!("{name}: the PDF does not print a volume that is not a number: {}.", named.join(", "));
            self.bibliography_said.push(Diagnostic::warning("bibliography.volume", place(), message));
        }
        source.text()
    }
}

/// What to do about something decker does not know in a file.
pub(crate) const UNREAD_HINT: &str = "It's kept in the file and changes nothing on the pages. Check how it is spelled.";

/// The line where an entry of the notation file starts, by its name: that of `[notations.speed]`.
fn line_of(text: &str, name: &str) -> Option<usize> {
    let starts = |line: &str| {
        // The name of a mistake is in one word: `blqspeed` for `[notations.blq.speed]`.
        let key = line.trim().strip_prefix('[')?.split(']').next()?.split_once('.')?.1;
        Some(flat_name(key.trim()) == flat_name(name))
    };
    text.lines().position(|line| starts(line) == Some(true)).map(|at| at + 1)
}

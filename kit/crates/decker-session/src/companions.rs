//! What a document uses from its folder besides its text: the notations and the
//! bibliography files.
//!
//! They are read once when the document is opened and again when they change, and kept
//! here in the forms their users need: the typesetter wants the entries that can be cited
//! and the notations as a Typst module ([`Companions::options`]), completion wants the
//! entries ([`Bibliography::file`]).
//!
//! A companion that cannot be read never stops the document from opening: the trouble is
//! a [`Diagnostic`], and the document is shown without it.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, PoisonError};

use decker_doc::{Diagnostic, Document, Place, Printed, Prints, ValuesOf};
use decker_layout::ListOrder;
use decker_science::bib::{bib_keys, style_needs_words, BibSource};
use decker_science::notations::{flat_name, Problem, NOTATIONS_FILE};
use decker_science::values::{Wrong, VALUES_FILE};
use decker_science::{BibFile, NotationSet, Values};
use decker_slides::Presentation;
use decker_typeset::{
    readable_bib, Earlier, Engine, Files, FilesRead, Mended, Options, UserTemplate, DEFINITIONS_FILE,
};

use crate::copied::CopyOf;
use crate::folder::Folder;

/// One bibliography file of a document.
#[derive(Debug, Clone)]
pub struct Bibliography {
    /// Its name in the folder: `references.bib`.
    pub name: String,
    /// Its entries, as they are in the file.
    pub file: BibFile,
    /// The keys that can be cited, whatever the kind of file: a Hayagriva file has no `file` to edit.
    pub keys: BTreeSet<String>,
    /// The text Typst is given. It is the text of the file, unless Typst would refuse
    /// it: then a mended copy (see [`decker_typeset::readable_bib`]).
    text: String,
    /// The text for the citation styles that leave out the school of a thesis and the edition of a book (see
    /// [`BibSource::in_words`]), when it is another one.
    in_words: Option<String>,
    /// Whether `text` is a mended copy.
    mended: bool,
}

impl Bibliography {
    /// Whether the file is BibTeX, the kind the manager edits: not a Hayagriva file.
    pub fn is_bibtex(&self) -> bool {
        !is_hayagriva(&self.name)
    }
}

/// Whether a file is Typst's own kind of bibliography, by its name.
fn is_hayagriva(name: &str) -> bool {
    name.ends_with(".yml") || name.ends_with(".yaml")
}

/// What the options were worked out for: the reads of the files, the language, and the names of the notations as the
/// lists print them (empty when it is as the file has them).
type For = (u64, String, Vec<String>);

/// The notations and the bibliography of an open document.
#[derive(Debug, Default)]
pub struct Companions {
    /// The notations and acronyms; `None` when the folder has none, or none that can be
    /// read.
    pub notations: Option<NotationSet>,
    /// The named values of the folder (`values.toml`); none when there is no such file, or it cannot be read.
    pub values: Arc<Values>,
    /// The bibliography files the document names, in its order.
    pub bibliography: Vec<Bibliography>,
    /// The Typst definitions of the folder (`definitions.typ`); `None` when there is no
    /// such file, or it cannot be read.
    pub definitions: Option<String>,
    /// The notations with plain words for what Typst cannot read, when there is some: what is typeset.
    /// The window of the notations shows the file as it is, to be put right.
    mended: Option<NotationSet>,
    /// What went wrong reading the notations and the definitions.
    notations_said: Vec<Diagnostic>,
    /// What went wrong reading the bibliography, and what was mended.
    bibliography_said: Vec<Diagnostic>,
    /// For a comparison, the title block and the layout of the version compared with.
    earlier: Option<Arc<Earlier>>,
    /// How many times files were read: see [`Companions::reads`].
    reads: u64,
    /// What [`Companions::options_for`] gave last, with what it is for.
    options: Mutex<Option<(For, Options)>>,
    /// The files of the folder that typesetting read: the pictures, and what the document's own code opens.
    read: Arc<FilesRead>,
}

/// What to do about something decker does not know in a file.
pub(crate) const UNREAD_HINT: &str = "It's kept in the file and changes nothing on the pages. Check how it is spelled.";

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

    /// The values another file of the folder prints, with what is wrong there. It says only what is not as in
    /// `values.toml`.
    ///
    /// # Errors
    ///
    /// A sentence, when the file is not there or is not TOML.
    pub(crate) fn variant(&self, folder: &Folder, file: &str) -> Result<(Values, Vec<Wrong>), String> {
        let text = folder.read_beside(file).map_err(|error| error.to_string())?;
        let text = text.ok_or_else(|| format!("{file} is not in the document folder."))?;
        self.values.variant(&text).map_err(|why| format!("Could not read {file}: {why}."))
    }

    /// What finds the values a file is written with: those of `values.toml`, or those of another file of the folder,
    /// which the edition names or a person asks for.
    pub(crate) fn values_for<'a>(&'a self, folder: &'a Folder, copied: CopyOf<'a>) -> ValuesOf<'a> {
        // `move` gives the function the loans it needs: it is called after this one has ended.
        Box::new(move |edition| {
            let own = Some(edition.values.as_str());
            self.values_from(folder, copied.values.or(own).filter(|file| !file.is_empty()))
        })
    }

    /// The values of a file of the folder; those of `values.toml` for `None`.
    ///
    /// # Errors
    ///
    /// A sentence, when the other file is not there or cannot be read, or when something in it is wrong: a paper is
    /// not to be printed with a hole in it.
    fn values_from(&self, folder: &Folder, file: Option<&str>) -> Result<Arc<Values>, String> {
        let Some(file) = file.filter(|file| *file != VALUES_FILE) else { return Ok(self.values.clone()) };
        let (values, wrong) = self.variant(folder, file)?;
        match wrong.iter().find(|one| !one.is_unknown_field) {
            Some(one) => Err(format!("{file}: could not read the value {:?}: {}.", one.name, one.message)),
            None => Ok(Arc::new(values)),
        }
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
        let mut keys = BTreeSet::new();
        for name in names {
            let place = || Place::File { name: name.clone(), line: None };
            // `read_beside` refuses a name that leads out of the folder: a document that
            // came from someone else cannot make decker read other files of the person's.
            let read = match folder.read_beside(name) {
                Ok(Some(text)) => Ok(text),
                Ok(None) => Err("it is not in the document folder".to_string()),
                Err(crate::folder::FolderError::Io { source, .. }) => Err(decker_disk::why(name, &source)),
                Err(error) => Err(error.to_string()),
            };
            let text = match read {
                Ok(text) => text,
                Err(why) => {
                    let message = format!("Could not read the bibliography file {name}: {why}.");
                    self.bibliography_said.push(Diagnostic::error("bibliography.unreadable", place(), message));
                    continue;
                }
            };
            self.bibliography_said.extend(two_versions(name, &text));
            // Typst refuses a key given twice, in one file or in two, and prints the commands of titles.
            let mut given = text.clone();
            if !is_hayagriva(name) {
                let mut source = BibSource::parse(&text);
                for key in source.for_typst(&mut keys) {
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
                given = source.text();
            }
            let mended =
                if is_hayagriva(name) { Mended { text: given, changes: vec![] } } else { readable_bib(&given) };
            for change in &mended.changes {
                self.bibliography_said.push(
                    Diagnostic::note("bibliography.mended", place(), format!("{name}: {change}."))
                        .with_hint("The file is not changed."),
                );
            }
            let in_words = if is_hayagriva(name) { None } else { BibSource::parse(&mended.text).in_words() };
            self.bibliography.push(Bibliography {
                name: name.clone(),
                file: BibFile::parse(&text),
                keys: bib_keys(&text).into_iter().collect(),
                in_words: in_words.map(|source| source.text()),
                mended: mended.text != text,
                text: mended.text,
            });
        }
    }

    /// How many times files were read: when it has not moved, the companions are the same.
    pub(crate) fn reads(&self) -> u64 {
        self.reads
    }

    /// The names of the acronyms: what [`Folder::read`] needs to tell an acronym from a
    /// citation.
    pub fn acronyms(&self) -> BTreeSet<String> {
        self.notations.iter().flat_map(NotationSet::acronym_names).collect()
    }

    /// What the typesetter needs to know of the companions, for a document in a
    /// language. Worked out once and kept until a file is read again: it is asked for at every
    /// key, and a long bibliography takes a while to read.
    pub fn options(&self, language: &str) -> Options {
        self.kept((self.reads, language.to_string(), Vec::new()))
    }

    /// The same for a document, whose layout may ask for another order in the list of symbols.
    pub fn options_for(&self, document: &Document) -> Options {
        let names = match (&self.notations, document.layout.symbols.order) {
            (None, _) | (_, ListOrder::Listed) => Vec::new(),
            (Some(set), _) => {
                let set = document.in_list_order(set);
                let notations = set.notations.iter().map(|one| one.name.clone());
                notations.chain(set.acronyms.iter().map(|one| one.name.clone())).collect()
            }
        };
        self.kept((self.reads, document.meta.language.clone(), names))
    }

    /// The same for a file made of a document, with its values, and without the notations that only what it leaves out
    /// uses.
    pub fn options_in_file(&self, printed: &Printed<'_, Document>) -> Options {
        let document = printed.with_names();
        let options = match self.set_in_file(printed) {
            None => self.options_for(document),
            Some(set) => self.with(&document.meta.language, Some(&document.in_list_order(&set))),
        };
        Options { values: Arc::clone(printed.values()), by_exercise: Arc::clone(printed.by_exercise()), ..options }
    }

    /// The same for a file made of slides.
    pub(crate) fn options_of_slides(&self, printed: &Printed<'_, Presentation>) -> Options {
        let language = &printed.with_names().meta.language;
        let options = match self.set_in_file(printed) {
            None => self.options(language),
            Some(set) => self.with(language, Some(&set)),
        };
        Options { values: Arc::clone(printed.values()), ..options }
    }

    /// The notations of a file, for Typst; `None` when they are all those of the folder.
    fn set_in_file<T: Prints>(&self, printed: &Printed<'_, T>) -> Option<NotationSet> {
        let set = self.mended.as_ref().or(self.notations.as_ref()).filter(|_| printed.has_less())?;
        Some(printed.still_named(set).into_owned())
    }

    /// The options kept, when they are for the same thing; else new ones.
    fn kept(&self, wanted: For) -> Options {
        let mut kept = self.options.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, options)) = kept.as_ref().filter(|(of, _)| *of == wanted) {
            return options.clone();
        }
        let options = self.worked_out(&wanted.1, &wanted.2);
        *kept = Some((wanted, options.clone()));
        options
    }

    /// Has the pages mark what changed outside the text since an earlier version.
    pub(crate) fn compares_with(&mut self, earlier: Arc<Earlier>) {
        self.earlier = Some(earlier);
        self.reads += 1;
    }

    /// See [`Companions::options`].
    fn worked_out(&self, language: &str, names: &[String]) -> Options {
        let set = self.mended.as_ref().or(self.notations.as_ref()).map(|set| set.ordered_as(names));
        self.with(language, set.as_ref())
    }

    /// The options with these notations.
    fn with(&self, language: &str, notations: Option<&NotationSet>) -> Options {
        let mut options = Options {
            values: self.values.clone(),
            definitions: self.definitions.clone(),
            earlier: self.earlier.clone(),
            ..Options::default()
        };
        if let Some(notations) = notations {
            options = options.with_notations(notations, language);
        }
        for bibliography in &self.bibliography {
            options = options.with_bibliography(&bibliography.text);
        }
        options
    }

    /// The template of the folder a layout names (`typst_template`), read from its file.
    /// `None` when the layout names none, or the file is not there: the layout's own settings
    /// then typeset the document, and the diagnostic says so.
    pub fn template(&mut self, folder: &Folder, name: &str) -> Option<UserTemplate> {
        self.notations_said.retain(|one| one.code != "template.missing");
        if name.is_empty() {
            return None;
        }
        let template = read_template(folder, name);
        if template.is_none() {
            let place = Place::File { name: name.to_string(), line: None };
            let said =
                Diagnostic::error("template.missing", place, format!("Could not read the Typst template {name}."));
            self.notations_said.push(said.with_hint("The document is typeset with the layout settings instead."));
        }
        template
    }

    /// The files Typst may read: those of the folder, with the mended copies in the
    /// place of the bibliography files it would refuse.
    pub fn files(&self, folder: &Folder) -> Files {
        let mut files = Files::folder(folder.path()).noted_in(Arc::clone(&self.read));
        for bibliography in self.bibliography.iter().filter(|bibliography| bibliography.mended) {
            files = files.with(&bibliography.name, bibliography.text.clone().into_bytes());
        }
        files
    }

    /// Whether a picture of the pages, or another file they were made with, is not the one that was read any
    /// more: someone replaced it outside decker. Said once for each change.
    pub fn pictures_changed(&self) -> bool {
        self.read.changed()
    }

    /// The same for a document in a citation style, which may need more of its entries in words.
    pub fn files_for(&self, folder: &Folder, style: &str) -> Files {
        let mut files = self.files(folder);
        if style_needs_words(style) {
            for bibliography in &self.bibliography {
                if let Some(text) = &bibliography.in_words {
                    files = files.with(&bibliography.name, text.clone().into_bytes());
                }
            }
        }
        files
    }

    /// The words a PDF would give to a displayed formula of a document of this folder; `None`
    /// for one that Typst refuses.
    pub fn say_formula(&self, engine: &Engine, folder: &Folder, language: &str, source: &str) -> Option<String> {
        decker_typeset::say_formula(engine, source, language, &self.files(folder), &self.options(language))
    }

    /// What there is to say about the companions: the files that could not be read, the
    /// entries that were mended.
    pub fn diagnostics(&self) -> impl Iterator<Item = &Diagnostic> {
        self.notations_said.iter().chain(&self.bibliography_said)
    }
}

/// The template of this name in a folder; `None` when there is none.
pub(crate) fn read_template(folder: &Folder, name: &str) -> Option<UserTemplate> {
    // Only a plain name of the folder: nothing outside it can be applied.
    let plain = std::path::Path::new(name).components().count() == 1 && !name.contains("..");
    let text = plain.then(|| std::fs::read_to_string(folder.path().join(name)).ok()).flatten()?;
    Some(UserTemplate { file: name.to_string(), text })
}

/// The line where an entry of the notation file starts, by its name: that of `[notations.speed]`.
fn line_of(text: &str, name: &str) -> Option<usize> {
    let starts = |line: &str| {
        // The name of a mistake is in one word: `blqspeed` for `[notations.blq.speed]`.
        let key = line.trim().strip_prefix('[')?.split(']').next()?.split_once('.')?.1;
        Some(flat_name(key.trim()) == flat_name(name))
    };
    text.lines().position(|line| starts(line) == Some(true)).map(|at| at + 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use decker_doc::Severity;

    /// A folder with files in it, removed when the value is dropped.
    fn folder(files: &[(&str, &str)]) -> (tempfile::TempDir, Folder) {
        let place = tempfile::tempdir().expect("a folder to write in");
        for (name, text) in files {
            std::fs::write(place.path().join(name), text).expect("the file is written");
        }
        let folder = Folder::at(place.path());
        (place, folder)
    }

    #[test]
    fn a_folder_without_companions_has_nothing_to_say() {
        let (_place, folder) = folder(&[]);
        let companions = Companions::of(&folder);
        assert!(companions.notations.is_none() && companions.acronyms().is_empty());
        assert_eq!(companions.diagnostics().count(), 0);
    }

    #[test]
    fn notations_that_cannot_be_read_are_a_diagnostic_and_not_an_error() {
        let (_place, folder) = folder(&[(NOTATIONS_FILE, "this is not = [ toml")]);
        let companions = Companions::of(&folder);
        assert!(companions.notations.is_none());
        let said: Vec<&Diagnostic> = companions.diagnostics().collect();
        assert_eq!((said.len(), said[0].code, said[0].severity), (1, "notations.unreadable", Severity::Error));
    }

    #[test]
    fn a_file_in_which_git_left_two_versions_is_named_with_the_line() {
        let two =
            "@book{a, title = {A}}\n<<<<<<< HEAD\n@book{b, title = {B}}\n=======\n@book{b, title = {C}}\n>>>>>>> ben\n";
        let (_place, folder) = folder(&[("refs.bib", two)]);
        let mut companions = Companions::of(&folder);
        companions.read_bibliography(&folder, &["refs.bib".to_string()]);
        let said = companions.diagnostics().find(|one| one.code == "git.two_versions").expect("said");
        assert_eq!(
            (said.severity, &said.place),
            (Severity::Error, &Place::File { name: "refs.bib".into(), line: Some(2) })
        );
    }

    #[test]
    fn a_notation_that_is_wrong_is_named_with_its_line_and_the_others_stay() {
        let file =
            "[notations.speed]\nsymbol = 'u'\n[notations.u2]\nsymbol = 'v'\n[notations.odd]\nsymbol = 'nosuch'\n";
        let (_place, folder) = folder(&[(NOTATIONS_FILE, file)]);
        let companions = Companions::of(&folder);
        let names = |set: &NotationSet| set.notations.iter().map(|one| one.name.clone()).collect::<Vec<_>>();
        assert_eq!(companions.notations.as_ref().map(names), Some(vec!["speed".into(), "odd".into()]));
        let line = |one: &Diagnostic| match &one.place {
            Place::File { line, .. } => *line,
            _ => None,
        };
        let said: Vec<_> = companions.diagnostics().map(|one| (one.code, line(one))).collect();
        assert_eq!(said, [("notations.entry", Some(3)), ("notations.entry", Some(5))]);
        // The window shows the file's own text; the pages, the name.
        assert_eq!(companions.notations.as_ref().expect("read").notations[1].symbol.0[0].1.typst, "nosuch");
        assert!(companions.options("en").notations.is_some_and(|module| module.contains("$\"odd\"$")));
    }

    #[test]
    fn a_key_given_twice_names_the_first_entry_and_is_said_with_the_file() {
        let first = "@book{a, title = {The $\\alpha$ tides}}\n@book{a, title = {Other}}\n";
        let (_place, folder) = folder(&[("one.bib", first), ("two.bib", "@book{a, title = {Third}}\n")]);
        let mut companions = Companions::of(&folder);
        companions.read_bibliography(&folder, &["one.bib".into(), "two.bib".into()]);
        let said: Vec<&Diagnostic> = companions.diagnostics().collect();
        assert_eq!(said.iter().map(|one| one.code).collect::<Vec<_>>(), ["bibliography.twice"; 2]);
        assert!(said[1].message.starts_with("two.bib: the key a is given twice"), "{}", said[1].message);
        assert!(companions.bibliography[0].text.contains("$α$"), "{}", companions.bibliography[0].text);
        assert!(!companions.bibliography[0].text.contains("Other"));
        assert!(!companions.bibliography[1].text.contains("Third"));
    }

    #[test]
    fn the_entries_of_a_bibliography_can_be_cited_and_a_missing_file_is_said() {
        let (_place, folder) = folder(&[("references.bib", "@book{knuth1984, title = {The TeXbook}, year = 1984}")]);
        let mut companions = Companions::of(&folder);
        companions.read_bibliography(&folder, &["references.bib".into(), "lost.bib".into()]);
        assert!(companions.options("en").entries.contains("knuth1984"));
        assert_eq!(companions.bibliography[0].file.entries().count(), 1);
        let codes: Vec<&str> = companions.diagnostics().map(|one| one.code).collect();
        assert_eq!(codes, ["bibliography.unreadable"]);
    }

    #[test]
    fn a_bibliography_typst_refuses_is_mended_for_it_and_the_change_is_noted() {
        let (_place, folder) = folder(&[("r.bib", "@article{a, title = {T}, year = {March 2020}}")]);
        let mut companions = Companions::of(&folder);
        companions.read_bibliography(&folder, &["r.bib".into()]);
        let said: Vec<&Diagnostic> = companions.diagnostics().collect();
        assert_eq!((said.len(), said[0].code, said[0].severity), (1, "bibliography.mended", Severity::Note));
        assert!(companions.bibliography[0].mended);
        // The entries are those of the file: the mended copy is for Typst alone.
        assert_eq!(companions.bibliography[0].file.entry("a").and_then(|entry| entry.get("year")), Some("March 2020"));
    }
}

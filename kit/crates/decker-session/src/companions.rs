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
//!
//! This file says what is kept and what the typesetter is given of it; `companions/reading.rs` reads the files and
//! says what is wrong in them.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, PoisonError};

use decker_doc::{Diagnostic, Document, Place, Printed, Prints, ValuesOf};
use decker_layout::ListOrder;
use decker_science::bib::style_needs_words;
use decker_science::values::{Wrong, VALUES_FILE};
use decker_science::{BibFile, NotationSet, Values};
use decker_slides::Presentation;
use decker_typeset::{Earlier, Engine, Files, FilesRead, Options, UserTemplate};

use crate::copied::CopyOf;
use crate::folder::Folder;

mod reading;
#[cfg(test)]
mod tests;

pub(crate) use reading::UNREAD_HINT;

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
    /// [`decker_science::bib::BibSource::in_words`]), when it is another one.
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

impl Companions {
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

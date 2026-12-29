//! What a co-author sent, and what of it goes into the files beside the document.
//!
//! The text of the document is merged by [`decker_doc::merge`]. This is about the files the document uses: each
//! kind is merged by what it is made of, and nothing either of us wrote is dropped. The table is in
//! `docs/dev/architecture/sharing.md`:
//!
//! - a bibliography, entry by entry; the notations, name by name ([`Files::entries`], [`Files::notations`]);
//! - code, data and a presentation, line by line as git does, as long as the result can be read;
//! - a picture and any other file, whole.
//!
//! What both changed in ways that cannot be joined is a [`Difference`]: ours stays in use, and theirs is kept.
//!
//! Nothing is written here: [`Files`] is the plan, and `open/receive.rs` carries it out as one step to undo.

mod names;
pub(crate) mod readable;

use std::collections::BTreeSet;

use decker_doc::edit::Stamp;
use decker_doc::{Difference, DifferenceOf, Document, SignedWords};
use decker_science::bib::{BibSource, Followed, KeyRule};
use decker_science::notations::{NotationSource, NOTATIONS_FILE};
use decker_science::values::VALUES_FILE;
use decker_science::NotationSet;

use crate::folder::{Folder, FolderError, PRESENTATION_FILE};
use crate::history::FileEdit;
use names::{beside, unit};

/// A file a co-author added, changed or deleted since the version both have.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TheirFile {
    /// Its name in the folder of the document.
    pub name: String,
    /// What it held in the version both have; `None` when it was not there.
    pub base: Option<Vec<u8>>,
    /// What it holds in theirs; `None` when they deleted it.
    pub theirs: Option<Vec<u8>>,
    /// The lines of both copies joined, when both changed the file and git can join them.
    pub joined: Option<Vec<u8>>,
}

/// The copy of a co-author.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TheirCopy {
    /// The text both started from.
    pub base: String,
    /// The text they have now.
    pub theirs: String,
    /// Who they are.
    pub author: String,
    /// The files they changed beside the text.
    pub files: Vec<TheirFile>,
    /// The notations both started from, which they may not have changed; `None` when it is not known.
    pub notations: Option<Vec<u8>>,
    /// Words of theirs whose change somebody else tracked, for a Word file that several people revised.
    pub signed: Vec<SignedWords>,
}

/// What receiving a copy did, for the person who received it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Told {
    /// How many tracked changes and proposals for the layout the document has now from others. None when
    /// all that came is in the text already: they had been accepted before.
    pub to_review: usize,
    /// How many places of the text both changed in ways that cannot be joined.
    pub conflicts: usize,
    /// The files of the chapters those places are in.
    pub conflict_files: Vec<String>,
    /// How many sentences both changed in other words.
    pub same_sentence: usize,
    /// What they moved, a sentence each.
    pub moved: Vec<String>,
    /// How many things outside the text both changed differently, which wait for a choice.
    pub differences: usize,
    /// What they added under a name we gave to something else, and the name it has here: entries, pictures.
    pub told_apart: Vec<(String, String)>,
}

/// The endings of the files whose lines are joined: code and data a person writes line by line. The lines of another
/// text (an SVG picture, a file in JSON) may be joined into something no program can read.
const BY_LINES: [&str; 9] = ["typ", "py", "csv", "tsv", "txt", "md", "tex", "yml", "yaml"];

/// What becomes of the files beside the document.
#[derive(Debug, Default)]
pub(crate) struct Files {
    /// The files to write, with what they hold now.
    pub edits: Vec<FileEdit>,
    /// What waits for a choice.
    pub differences: Vec<Difference>,
    /// What is under another name here than in their copy.
    pub told_apart: Vec<(String, String)>,
    /// The keys to change in the citations of the texts.
    pub followed: Followed,
    /// The notations to rename in the texts.
    pub renamed: Followed,
    /// The pictures to rename in their text.
    pub pictures: Vec<(String, String)>,
    /// Who sent them, and when they were received.
    stamp: Stamp,
}

/// A file as text; empty when it is not there. `None` when it is no text.
fn text(content: Option<&[u8]>) -> Option<String> {
    content.map_or(Some(String::new()), |content| String::from_utf8(content.to_vec()).ok())
}

/// The notations either of us gave another name: the texts written with the old one follow. One we both renamed is under
/// two names now, and each text keeps its own.
fn notations_renamed(folder: &Folder, files: &[TheirFile], base: &[u8]) -> Result<Followed, FolderError> {
    let own = folder.bytes_beside(NOTATIONS_FILE)?;
    let their = files.iter().find(|file| file.name == NOTATIONS_FILE);
    let their = their.map_or(Some(base), |file| file.theirs.as_deref());
    let of = |content: Option<&[u8]>| NotationSource::parse(&text(content).unwrap_or_default());
    let (base, own, their) = (of(Some(base)), of(own.as_deref()), of(their));
    let (ours, theirs) = (base.renamings(&own), base.renamings(&their));
    let only = |some: &[(String, String)], others: &[(String, String)]| -> Vec<(String, String)> {
        some.iter().filter(|(old, _)| others.iter().all(|(other, _)| other != old)).cloned().collect()
    };
    let (by_us, by_them) = (only(&ours, &theirs), only(&theirs, &ours));
    let both = ours.iter().filter(|one| theirs.contains(one)).cloned();
    Ok(Followed { base: by_us.iter().chain(&by_them).cloned().chain(both).collect(), ours: by_them, theirs: by_us })
}

impl Files {
    /// Works out what becomes of each file of theirs. `their` is their document, whose pictures are renamed when we
    /// have others of the same name; `rule` makes the keys of entries.
    ///
    /// # Errors
    ///
    /// [`FolderError`] when one of our files cannot be read.
    pub fn plan(
        folder: &Folder,
        copy: &TheirCopy,
        (their, rule): (&Document, &KeyRule),
        stamp: Stamp,
    ) -> Result<Files, FolderError> {
        let files = &copy.files;
        let mut plan = Files { stamp, ..Files::default() };
        if let Some(base) = &copy.notations {
            plan.renamed = notations_renamed(folder, files, base)?;
        }
        let mut ours = Vec::new();
        for file in files {
            ours.push(folder.bytes_beside(&file.name)?);
        }
        let renamed = plan.pictures_apart(folder, files, &ours, their);
        for (file, own) in files.iter().zip(ours) {
            if renamed.contains(unit(&file.name)) {
                let to = plan.new_name(&file.name);
                plan.write(&to, None, file.theirs.clone());
            } else if own == file.base {
                plan.write(&file.name, own, file.theirs.clone());
            } else if own != file.theirs {
                plan.of_both(folder, file, own, rule);
            }
        }
        Ok(plan)
    }

    /// The names of the acronyms of our notations once they are merged.
    pub fn acronyms(&self) -> BTreeSet<String> {
        let edit = self.edits.iter().find(|edit| edit.name == NOTATIONS_FILE);
        let text = edit.and_then(|edit| text(edit.after.as_deref())).unwrap_or_default();
        NotationSet::from_toml(&text).map(|set| set.acronym_names().into_iter().collect()).unwrap_or_default()
    }

    /// Has a file written, unless it is so already.
    fn write(&mut self, name: &str, before: Option<Vec<u8>>, after: Option<Vec<u8>>) {
        if before != after {
            self.edits.push(FileEdit { name: name.to_string(), before, after });
        }
    }

    /// Merges a file both changed.
    fn of_both(&mut self, folder: &Folder, file: &TheirFile, own: Option<Vec<u8>>, rule: &KeyRule) {
        let ending = file.name.rsplit_once('.').map(|(_, ending)| ending.to_lowercase()).unwrap_or_default();
        let is_merged = match ending.as_str() {
            "bib" => self.entries(file, own.as_deref(), rule),
            _ if file.name == NOTATIONS_FILE => self.notations(file, own.as_deref()),
            _ if file.name == VALUES_FILE => self.values(file, own.as_deref()),
            _ => false,
        };
        if is_merged {
            return;
        }
        let is_talk = file.name.ends_with(PRESENTATION_FILE);
        let is_read = |joined: &Vec<u8>| {
            let read = || decker_slides::format::read(std::str::from_utf8(joined).ok()?, &BTreeSet::new()).ok();
            BY_LINES.contains(&ending.as_str()) || (is_talk && read().is_some())
        };
        match file.joined.clone().filter(is_read) {
            Some(joined) => self.write(&file.name, own, Some(joined)),
            None => self.whole(folder, file),
        }
    }

    /// Notes something that waits for a choice.
    fn waits(&mut self, of: DifferenceOf, file: &str, name: String, theirs: Option<String>) {
        let Stamp { author, date } = self.stamp.clone();
        self.differences.push(Difference {
            id: 0,
            of,
            file: file.to_string(),
            name,
            author,
            date,
            theirs,
            ..Difference::default()
        });
    }

    /// Merges a bibliography entry by entry. Says whether it could.
    fn entries(&mut self, file: &TheirFile, own: Option<&[u8]>, rule: &KeyRule) -> bool {
        let (Some(base), Some(ours), Some(theirs)) =
            (text(file.base.as_deref()), text(own), text(file.theirs.as_deref()))
        else {
            return false;
        };
        let mut source = BibSource::parse(&ours);
        let merged = source.merge(&BibSource::parse(&base), &BibSource::parse(&theirs), rule);
        let after = source.text();
        if after != ours {
            self.write(&file.name, own.map(<[u8]>::to_vec), Some(after.into_bytes()));
        }
        for (key, theirs) in merged.differences {
            self.waits(DifferenceOf::Entry, &file.name, key, theirs);
        }
        self.told_apart.extend(merged.told_apart);
        self.followed.base.extend(merged.followed.base);
        self.followed.ours.extend(merged.followed.ours);
        self.followed.theirs.extend(merged.followed.theirs);
        true
    }

    /// Merges the notations name by name. Says whether it could: a file with a mistake in it is not one to change.
    fn notations(&mut self, file: &TheirFile, own: Option<&[u8]>) -> bool {
        let of = |content: Option<&[u8]>| text(content).map(|text| NotationSource::parse(&text));
        let (Some(mut base), Some(mut ours), Some(mut theirs)) =
            (of(file.base.as_deref()), of(own), of(file.theirs.as_deref()))
        else {
            return false;
        };
        let before = ours.text().to_string();
        base.follow(&self.renamed.base);
        ours.follow(&self.renamed.ours);
        theirs.follow(&self.renamed.theirs);
        let Ok(left) = ours.merge(&base, &theirs) else { return false };
        if ours.text() != before {
            self.write(&file.name, own.map(<[u8]>::to_vec), Some(ours.text().as_bytes().to_vec()));
        }
        for (name, theirs) in left {
            self.waits(DifferenceOf::Notation, "", name, theirs);
        }
        true
    }

    /// Merges the named values name by name. Says whether it could: when both changed the same one, the two files are
    /// for a person to look at.
    fn values(&mut self, file: &TheirFile, own: Option<&[u8]>) -> bool {
        let (Some(base), Some(ours), Some(theirs)) =
            (text(file.base.as_deref()), text(own), text(file.theirs.as_deref()))
        else {
            return false;
        };
        let Some(merged) = decker_science::values::merge(&base, &ours, &theirs) else { return false };
        self.write(&file.name, own.map(<[u8]>::to_vec), Some(merged.into_bytes()));
        true
    }

    /// Keeps a file both changed as ours, with theirs beside it under another name.
    fn whole(&mut self, folder: &Folder, file: &TheirFile) {
        let copy = file.theirs.clone().map(|content| {
            let name = beside(&file.name, &self.stamp.author, |name| folder.path().join(name).exists());
            self.write(&name, None, Some(content));
            name
        });
        self.waits(DifferenceOf::File, "", file.name.clone(), copy);
    }

    /// Finds the pictures they added under a name we gave to another one, gives them a name of their own and notes
    /// it. Gives the names they had: of files, or of the folders of drawings.
    fn pictures_apart<'a>(
        &mut self,
        folder: &Folder,
        files: &'a [TheirFile],
        ours: &[Option<Vec<u8>>],
        their: &Document,
    ) -> BTreeSet<&'a str> {
        let shown = their.picture_names();
        let clashes = |(file, own): &(&TheirFile, &Option<Vec<u8>>)| {
            file.base.is_none() && own.is_some() && file.theirs.is_some() && **own != file.theirs
        };
        let found = files.iter().zip(ours).filter(clashes).map(|(file, _)| unit(&file.name));
        let found: BTreeSet<&str> = found.filter(|name| shown.contains(name)).collect();
        for name in &found {
            let new = beside(name, &self.stamp.author, |name| folder.path().join(name).exists());
            self.pictures.push(((*name).to_string(), new));
        }
        self.told_apart.extend(self.pictures.iter().cloned());
        found
    }

    /// The name of a file of a picture that was given another name.
    fn new_name(&self, file: &str) -> String {
        let renamed = self.pictures.iter().find(|(from, _)| from == unit(file));
        renamed.map_or_else(|| file.to_string(), |(from, to)| format!("{to}{}", &file[from.len()..]))
    }
}

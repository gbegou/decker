//! Carrying what slides and layouts need from the folder of one presentation to the folder
//! of another: the pictures and videos they name, the notations and entries they use, the
//! Typst definitions they call.
//!
//! Nothing there already is replaced. A file whose name is taken by another gets a number,
//! and the slides brought name the copy; an entry whose key is taken by another entry gets a
//! new key, and the citations brought follow. A notation, though, is one name for one
//! meaning in a whole talk: when both have one, the talk's own stays, and the person is
//! told ([`Carried::notations`]).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use decker_science::bib::{BibEntry, BibSource};
use decker_science::notations::{formula_words, Clash, NotationSource, NOTATIONS_FILE};
use decker_slides::{Brought, Needs, Presentation};
use decker_typeset::DEFINITIONS_FILE;
use serde::Serialize;
use ts_rs::TS;

use super::reuse::ReuseError;
use super::OpenPresentation;
use crate::folder::{Folder, FolderError, PICTURES_FOLDER};

/// The file of entries made in a presentation that has none.
const NEW_BIBLIOGRAPHY: &str = "references.bib";

/// What a person should know once slides or layouts were brought. All empty when
/// everything came along.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, TS, schemars::JsonSchema)]
pub struct Carried {
    /// The files that are named and were not found in the other presentation's folder.
    pub missing: Vec<String>,
    /// The notations both presentations have, differently: this presentation's are used.
    pub notations: Vec<String>,
    /// The Typst definitions that are used and could not be brought, since this presentation
    /// has definitions of its own.
    pub definitions: Vec<String>,
    /// The layouts this presentation has none of, when the slides were to take its own: the slides
    /// that use them kept their formatting.
    pub layouts: Vec<String>,
    /// How many slides kept their formatting for that reason.
    pub kept: usize,
}

/// Carries `needs`, those of `brought`, from the folder of `from` to the folder `to` of the
/// presentation `target`, and adapts `brought` to the names things have there.
///
/// # Errors
///
/// [`ReuseError`] when a file cannot be copied or written; what was copied before stays.
pub(super) fn carry(
    from: &OpenPresentation,
    to: &Folder,
    target: &Presentation,
    needs: &Needs,
    brought: &mut Brought,
) -> Result<Carried, ReuseError> {
    let mut carried = Carried::default();
    let renamed = carry_files(from.folder(), to, needs, &mut carried.missing)?;
    carried.notations = carry_notations(from, to, needs)?;
    let (file, keys) = carry_entries(from, to, target, needs)?;
    carried.definitions = carry_definitions(from, to, target, needs)?;
    brought.rename_files(&renamed);
    brought.rename_entries(&keys);
    brought.bibliography = file;
    Ok(carried)
}

/// Copies the files, and gives the new names of those that have one.
fn carry_files(
    from: &Folder,
    to: &Folder,
    needs: &Needs,
    missing: &mut Vec<String>,
) -> Result<BTreeMap<String, String>, ReuseError> {
    let mut renamed = BTreeMap::new();
    for name in needs.files.union(&needs.quoted) {
        let Some(found) = inside(from.path(), name) else {
            // Words between quotes in Typst markup are mostly not files.
            if needs.files.contains(name) && !name.is_empty() {
                missing.push(name.clone());
            }
            continue;
        };
        let new = take_in(to, &found)?;
        if new != *name {
            renamed.insert(name.clone(), new);
        }
    }
    Ok(renamed)
}

/// The file or the drawing a name means in a folder. `None` when there is none, and when the
/// name leads out of the folder: a presentation received from someone could name any file of
/// this computer, which would then travel with the talk.
pub(crate) fn inside(folder: &Path, name: &str) -> Option<PathBuf> {
    let folder = folder.canonicalize().ok()?;
    let found = folder.join(name).canonicalize().ok()?;
    let drawing = found.is_dir() && decker_doc::is_drawing(name);
    (found.starts_with(&folder) && (found.is_file() || drawing)).then_some(found)
}

/// Copies a picture or a drawing into a folder, and gives its name there.
pub(crate) fn take_in(to: &Folder, found: &Path) -> Result<String, FolderError> {
    if found.is_dir() {
        take_in_folder(to, found)
    } else {
        to.take_in(found)
    }
}

/// Copies a drawing, which is a folder, under the first name that is free. Gives its path as
/// a slide names it.
fn take_in_folder(to: &Folder, drawing: &Path) -> Result<String, FolderError> {
    let name = drawing.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let (stem, ending) = name.rsplit_once('.').unwrap_or((&name, ""));
    let mut number = 1;
    let free = loop {
        let free = if number == 1 { name.clone() } else { format!("{stem}-{number}.{ending}") };
        if !to.path().join(PICTURES_FOLDER).join(&free).exists() {
            break free;
        }
        number += 1;
    };
    copy_tree(drawing, &to.path().join(PICTURES_FOLDER).join(&free))
        .map_err(|source| FolderError::Io { path: drawing.display().to_string(), source })?;
    Ok(format!("{PICTURES_FOLDER}/{free}"))
}

/// Copies a folder and what is in it; links are left out, as they may lead anywhere.
fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_tree(&entry.path(), &to.join(entry.file_name()))?;
        } else if kind.is_file() {
            std::fs::copy(entry.path(), to.join(entry.file_name()))?;
        }
    }
    Ok(())
}

/// Adds the notations and acronyms that are used and that the folder lacks. Gives the names
/// it has with another meaning.
fn carry_notations(from: &OpenPresentation, to: &Folder, needs: &Needs) -> Result<Vec<String>, ReuseError> {
    let Some(theirs) = &from.companions().notations else { return Ok(Vec::new()) };
    let words = needs.sources.iter().flat_map(|source| formula_words(source)).map(|word| word.text);
    let used: BTreeSet<String> = words.chain(needs.acronyms.iter().cloned()).filter(|name| theirs.has(name)).collect();
    if used.is_empty() {
        return Ok(Vec::new());
    }
    let names: Vec<String> = used.into_iter().collect();
    let theirs = NotationSource::parse(&from.folder().read_beside(NOTATIONS_FILE)?.unwrap_or_default());
    let before = to.read_beside(NOTATIONS_FILE)?.unwrap_or_default();
    let mut source = NotationSource::parse(&before);
    let adopted = source.adopt(&theirs, &names, Clash::Keep, Clash::Keep)?;
    if source.text() != before {
        to.write_beside(NOTATIONS_FILE, Some(source.text()))?;
    }
    Ok(adopted.clashes)
}

/// Whether two entries are the same work: the same DOI, or the same title.
fn same_bib_entry(one: &BibEntry, other: &BibEntry) -> bool {
    let plain = |entry: &BibEntry, field: &str| {
        let value = entry.get(field).unwrap_or_default().to_lowercase();
        value.chars().filter(|letter| letter.is_alphanumeric()).collect::<String>()
    };
    let same = |field: &str| !plain(one, field).is_empty() && plain(one, field) == plain(other, field);
    same("doi") || same("title") || one == other
}

/// Adds the entries that are cited and that the folder lacks to the first file of entries of
/// `target`, or to a new one, whose name is given. Also gives the new keys of the entries whose
/// key is another work's there.
fn carry_entries(
    from: &OpenPresentation,
    to: &Folder,
    target: &Presentation,
    needs: &Needs,
) -> Result<(Option<String>, BTreeMap<String, String>), ReuseError> {
    let mut keys = BTreeMap::new();
    let entry_of = |key: &str| from.companions().bibliography.iter().find_map(|file| file.file.entry(key));
    let mut own = Vec::new();
    for name in &target.meta.bibliography {
        own.push(BibSource::parse(&to.read_beside(name)?.unwrap_or_default()));
    }
    // A CSL or YAML file of entries cannot take a BibTeX entry.
    let place = target.meta.bibliography.iter().position(|name| name.to_lowercase().ends_with(".bib"));
    let file = place.map_or(NEW_BIBLIOGRAPHY.to_string(), |place| target.meta.bibliography[place].clone());
    let mut source = BibSource::parse(&to.read_beside(&file)?.unwrap_or_default());
    let mut wanted: Vec<&BibEntry> = needs.entries.iter().filter_map(|key| entry_of(key)).collect();
    // An entry may take fields from another (`crossref`), which then comes too.
    let parents: Vec<&BibEntry> = wanted.iter().filter_map(|entry| entry_of(entry.get("crossref")?)).collect();
    wanted.extend(parents.into_iter().filter(|parent| !needs.entries.contains(&parent.key)));
    let mut added = false;
    for entry in wanted {
        let there = own.iter().chain([&source]).find_map(|file| file.entry(&entry.key));
        if there.is_some_and(|there| same_bib_entry(there, entry)) {
            continue;
        }
        let mut entry = entry.clone();
        if there.is_some() {
            // The key must be free in every file, not only in the one written.
            let taken = |key: &str| own.iter().chain([&source]).any(|file| file.entry(key).is_some());
            let free = from.library.key_rule().free_key(&entry.key, &entry, taken);
            keys.insert(std::mem::replace(&mut entry.key, free.clone()), free);
        }
        added |= source.put(None, entry).is_ok();
    }
    if added {
        to.write_beside(&file, Some(&source.text()))?;
    }
    Ok(((added && place.is_none()).then_some(file), keys))
}

/// The names a Typst source defines at the start of a line: `#let speed(x) = …`.
pub(crate) fn defined(source: &str) -> BTreeSet<String> {
    let names = source.lines().filter_map(|line| line.trim_start().trim_start_matches('#').strip_prefix("let "));
    names.map(|rest| rest.trim_start().chars().take_while(|letter| is_name(*letter)).collect()).collect()
}

/// Whether a letter can be in a Typst name.
pub(crate) fn is_name(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '-' || letter == '_'
}

/// Copies the Typst definitions when some are used and the folder has none. Gives the names
/// that are used and stay undefined.
fn carry_definitions(
    from: &OpenPresentation,
    to: &Folder,
    target: &Presentation,
    needs: &Needs,
) -> Result<Vec<String>, ReuseError> {
    let words: BTreeSet<&str> =
        needs.sources.iter().flat_map(|source| source.split(|letter| !is_name(letter))).collect();
    let file = from.companions().definitions.as_deref().unwrap_or_default();
    let mut theirs = defined(file);
    let mut own = to.read_beside(DEFINITIONS_FILE)?;
    if own.is_none() && theirs.iter().any(|name| words.contains(name.as_str())) {
        to.write_beside(DEFINITIONS_FILE, Some(file))?;
        own = Some(file.to_string());
    }
    theirs.extend(defined(&from.presentation().settings.preamble));
    let mut ours = defined(&own.unwrap_or_default());
    ours.extend(defined(&target.settings.preamble));
    Ok(theirs.difference(&ours).filter(|name| words.contains(name.as_str())).cloned().collect())
}

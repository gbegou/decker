//! Making a change of the entries in the text of a `.bib` file.
//!
//! [`apply`] takes the file as a [`BibSource`] and a [`BibChange`], changes the source, and
//! says in [`Applied`] what else the session must do for the same step of undo: rename
//! citations, put a citation of copied entries at the caret. Nothing here touches the disk or
//! the document; that is `bibliography.rs`.

use std::collections::BTreeSet;

use decker_science::bib::{
    fold, keywords_of, same_content, same_entry, AttachedFile, BibEntry, BibSource, ImportReport, KeyClash, KeyRule,
};
use decker_science::BibError;

use super::bibliography::{BibChange, OnClash};

/// The undo menu's name for keys that change together.
pub(super) const RENAME_KEYS: &str = "Rename citation keys";

/// What changing a file's text left to do besides writing it.
pub(crate) struct Applied {
    /// The undo menu's name for the step.
    pub name: &'static str,
    /// The key of the entry concerned.
    pub key: Option<String>,
    /// The keys that were renamed, and what each became: the citations follow.
    pub renamed: Vec<(String, String)>,
    /// The report of an import.
    pub import: Option<ImportReport>,
    /// The keys copied from the library.
    pub copied: Vec<String>,
    /// The keys the library has differently, left as they were.
    pub clashes: Vec<String>,
    /// How many entries a keyword change or a removal concerned.
    pub count: usize,
    /// The entries that are here under another key than theirs, since it was taken: theirs, and the
    /// one they have.
    pub told_apart: Vec<(String, String)>,
    /// The keys to put a citation of at the caret.
    pub cite: Vec<String>,
}

/// What a change may need to know besides the file it changes.
pub(crate) struct Context<'a> {
    /// The person's library, as last read.
    pub library: Option<&'a BibSource>,
    /// The keys the document cites.
    pub cited: BTreeSet<String>,
    /// How this person's keys are made.
    pub keys: KeyRule,
}

/// Makes `change` in the text of a file.
pub(crate) fn apply(source: &mut BibSource, change: BibChange, context: &Context) -> Result<Applied, BibError> {
    let mut applied = Applied {
        name: "Change entry",
        key: None,
        renamed: Vec::new(),
        import: None,
        copied: Vec::new(),
        clashes: Vec::new(),
        count: 0,
        told_apart: Vec::new(),
        cite: Vec::new(),
    };
    match change {
        BibChange::Put { old, entry } => {
            let mut entry = entry.entry();
            if old.is_none() && entry.key.trim().is_empty() {
                entry.key = source.key_for(&context.keys, &entry, None);
                note_apart(context.keys.key_of(&entry), &entry.key, &mut applied);
            }
            applied.key = Some(entry.key.trim().to_string());
            applied.name = if old.is_some() { "Change entry" } else { "Add entry" };
            let mut old = old;
            // A new key is a rename: citations and crossrefs follow.
            if let Some(from) = old.as_deref().filter(|from| *from != entry.key.trim()) {
                source.rename(from, entry.key.trim())?;
                applied.renamed.push((from.to_string(), entry.key.trim().to_string()));
                old = Some(entry.key.trim().to_string());
            }
            source.put(old.as_deref(), entry)?;
        }
        BibChange::Remove { key } => {
            applied.name = "Delete entry";
            if !source.remove(&key) {
                return Err(BibError::NoSuchKey(key));
            }
        }
        BibChange::Duplicate { key } => {
            applied.name = "Duplicate entry";
            applied.key = Some(source.duplicate(&key, &context.keys)?);
        }
        BibChange::Rename { key, new_key } => {
            applied.name = "Rename citation key";
            if key != new_key {
                source.rename(&key, &new_key)?;
                applied.renamed.push((key, new_key.clone()));
            }
            applied.key = Some(new_key);
        }
        BibChange::Import { text } => {
            applied.name = "Import entries";
            let report = source.import(&text, &context.keys)?;
            applied.key = report.added.first().cloned();
            applied.told_apart.clone_from(&report.renamed);
            applied.import = Some(report);
        }
        other => apply_bulk(source, other, context, &mut applied)?,
    }
    Ok(applied)
}

/// The changes that concern many entries at once: keywords, copies from the library, the
/// removal of what is not cited.
fn apply_bulk(
    source: &mut BibSource,
    change: BibChange,
    context: &Context,
    applied: &mut Applied,
) -> Result<(), BibError> {
    match change {
        BibChange::RenameKeyword { from, to } => {
            applied.name = "Rename keyword";
            applied.count = source.change_keyword(&from, Some(&to));
        }
        BibChange::DeleteKeyword { keyword } => {
            applied.name = "Delete keyword";
            applied.count = source.change_keyword(&keyword, None);
        }
        BibChange::FromLibrary { keys, clash, cite } => {
            applied.name = match (cite, clash) {
                (true, _) => "Cite from library",
                (false, OnClash::Replace) => "Update from library",
                (false, _) => "Add from library",
            };
            copy_from_library(source, &keys, clash, context, applied)?;
            cite_taken(source, cite, keys, applied);
        }
        BibChange::RemoveUncited => {
            applied.name = "Remove uncited entries";
            let uncited: Vec<String> =
                source.entries().map(|entry| entry.key.clone()).filter(|key| !context.cited.contains(key)).collect();
            applied.count = uncited.iter().filter(|key| source.remove(key)).count();
        }
        BibChange::Take { text, clash, cite } => {
            applied.name = if cite { "Cite from library" } else { "Add from library" };
            take(source, &text, clash, context, applied)?;
            let keys = BibSource::parse(&text).entries().map(|entry| entry.key.clone()).collect();
            cite_taken(source, cite, keys, applied);
        }
        BibChange::MakeKeys { .. } | BibChange::TellApart { .. } | BibChange::RenameMany { .. } => {
            apply_keys(source, change, context, applied)?;
        }
        other => apply_care(source, other, applied)?,
    }
    Ok(())
}

/// Remembers that an entry has the key `given` because `wanted` was taken, when it was.
fn note_apart(wanted: String, given: &str, applied: &mut Applied) {
    if wanted != given {
        applied.told_apart.push((wanted, given.to_string()));
    }
}

/// Has entries that were taken cited, each under the key it has here. A clash waits for the person's
/// choice: nothing is cited before it.
fn cite_taken(source: &BibSource, cite: bool, keys: Vec<String>, applied: &mut Applied) {
    if !cite || !applied.clashes.is_empty() {
        return;
    }
    let now = |key: String| {
        let other = applied.told_apart.iter().find(|(had, _)| *had == key);
        other.map_or(key, |(_, has)| has.clone())
    };
    applied.cite = keys.into_iter().map(now).filter(|key| source.entry(key).is_some()).collect();
}

/// The changes of the keys of several entries at once.
fn apply_keys(
    source: &mut BibSource,
    change: BibChange,
    context: &Context,
    applied: &mut Applied,
) -> Result<(), BibError> {
    applied.name = RENAME_KEYS;
    match change {
        BibChange::MakeKeys { keys } => {
            applied.name = "Regenerate citation keys";
            for key in keys {
                let entry = source.entry(&key).cloned().ok_or_else(|| BibError::NoSuchKey(key.clone()))?;
                let made = source.key_for(&context.keys, &entry, Some(&key));
                if made != key {
                    note_apart(context.keys.key_of(&entry), &made, applied);
                    source.rename(&key, &made)?;
                    applied.renamed.push((key, made));
                }
            }
        }
        BibChange::TellApart { keys } => {
            // By a word, whatever the option says: that is what the command is for.
            let by_word = KeyRule { clash: KeyClash::TitleWord, ..context.keys.clone() };
            for key in keys {
                let entry = source.entry(&key).cloned().ok_or_else(|| BibError::NoSuchKey(key.clone()))?;
                let made = source.free_key(&by_word, &key, &entry);
                source.rename(&key, &made)?;
                applied.renamed.push((key, made));
            }
        }
        BibChange::RenameMany { keys } => {
            for (from, to) in keys {
                if source.entry(&to).is_some() {
                    applied.clashes.push(from);
                } else {
                    source.rename(&from, &to)?;
                    applied.renamed.push((from, to));
                }
            }
        }
        _ => {}
    }
    applied.count = applied.renamed.len();
    applied.key = applied.renamed.first().map(|(_, made)| made.clone());
    Ok(())
}

/// The changes by which a person keeps a library in order: merging records of one work, deleting
/// several entries, giving them a keyword.
fn apply_care(source: &mut BibSource, change: BibChange, applied: &mut Applied) -> Result<(), BibError> {
    match change {
        BibChange::Merge { into, from, entry } => {
            applied.name = "Merge entries";
            for key in from.iter().filter(|key| **key != into) {
                if !source.remove(key) {
                    return Err(BibError::NoSuchKey(key.clone()));
                }
                applied.renamed.push((key.clone(), into.clone()));
                applied.count += 1;
            }
            let mut entry = entry.entry();
            entry.key.clone_from(&into);
            source.put(Some(&into), entry)?;
            applied.key = Some(into);
        }
        BibChange::RemoveMany { keys } => {
            applied.name = "Delete entries";
            applied.count = keys.len();
            for key in keys {
                if !source.remove(&key) {
                    return Err(BibError::NoSuchKey(key));
                }
            }
        }
        BibChange::AddKeyword { keys, keyword } => {
            applied.name = "Add keyword";
            for key in keys {
                let entry = source.entry(&key).ok_or_else(|| BibError::NoSuchKey(key.clone()))?;
                let mut items = keywords_of(entry).items;
                if !items.iter().any(|one| fold(one) == fold(&keyword)) {
                    items.push(keyword.trim().to_string());
                    source.set_keywords(&key, &items)?;
                    applied.count += 1;
                }
            }
        }
        other => apply_note(source, other, applied)?,
    }
    Ok(())
}

/// What a person adds to one entry for themselves: a summary, the file of the paper.
fn apply_note(source: &mut BibSource, change: BibChange, applied: &mut Applied) -> Result<(), BibError> {
    match change {
        BibChange::SetSummary { key, text } => {
            applied.name = "Change summary";
            let mut entry = source.entry(&key).cloned().ok_or_else(|| BibError::NoSuchKey(key.clone()))?;
            let field = entry.summary_field();
            entry.set(field, text.trim());
            source.put(Some(&key), entry)?;
            applied.key = Some(key);
        }
        BibChange::Attach { key, file } => {
            applied.name = "Attach file";
            change_files(source, &key, |entry| entry.attach(&file))?;
            applied.key = Some(key);
        }
        BibChange::Detach { key, path } => {
            applied.name = "Remove file";
            change_files(source, &key, |entry| entry.detach(&path))?;
            applied.key = Some(key);
        }
        BibChange::ChangeFile { key, path, file } => {
            applied.name = "Change file";
            change_files(source, &key, |entry| entry.change_file(&path, &file))?;
            applied.key = Some(key);
        }
        BibChange::MoveFiles { files, stored } => {
            applied.name = if stored { "Store files" } else { "Rename files" };
            applied.count = files.len();
            for (key, from, to) in files {
                change_files(source, &key, |entry| {
                    let old = entry.files().into_iter().find(|file| file.path == from);
                    if let Some(old) = old {
                        entry.change_file(&from, &AttachedFile { path: to, ..old });
                    }
                })?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Changes the files of an entry, which is written again only when something changed.
fn change_files<T>(source: &mut BibSource, key: &str, change: impl FnOnce(&mut BibEntry) -> T) -> Result<(), BibError> {
    let before = source.entry(key).ok_or_else(|| BibError::NoSuchKey(key.to_string()))?;
    let mut entry = before.clone();
    change(&mut entry);
    if entry != *before {
        source.put(Some(key), entry)?;
    }
    Ok(())
}

/// What becomes of an entry that comes from a library.
enum Fate {
    /// The file has it, under this key.
    There(String),
    /// It is written, in the place of the one of its key if there is one.
    Written,
    /// It is written under another key: the file has its key with another content.
    KeptToo,
    /// The person must say.
    Asked,
}

/// What becomes of `theirs`, an entry that comes with a key.
fn fate(source: &BibSource, theirs: &BibEntry, clash: OnClash, context: &Context) -> Fate {
    let mine = source.entry(&theirs.key);
    if mine.is_some_and(|mine| same_entry(mine, theirs)) {
        return Fate::There(theirs.key.clone());
    }
    // Cited already and in no file: the citation waits for this key.
    if mine.is_none() && context.cited.contains(&theirs.key) {
        return Fate::Written;
    }
    // It may be there under another key: it was kept beside the one of its key, or the library
    // changed its key since. A second copy would print twice.
    let twin = source.entries().find(|one| theirs.get("title").is_some() && same_content(one, theirs));
    match (mine, twin, clash) {
        (Some(_), _, OnClash::Replace) => Fate::Written,
        (_, Some(twin), _) => Fate::There(twin.key.clone()),
        (None, None, _) => Fate::Written,
        (Some(_), None, OnClash::KeepBoth) => Fate::KeptToo,
        (Some(_), None, OnClash::Ask) => Fate::Asked,
    }
}

/// Puts an entry, whose text is given, in the file under a key that tells it apart from the one that
/// has its key there.
fn keep_both(
    source: &mut BibSource,
    text: &str,
    theirs: &BibEntry,
    context: &Context,
    applied: &mut Applied,
) -> Result<(), BibError> {
    let free = source.free_key(&context.keys, &theirs.key, theirs);
    let mut given = BibSource::parse(text);
    given.rename(&theirs.key, &free)?;
    source.take_text(given.entry_text(&free).unwrap_or_default())?;
    applied.copied.push(free.clone());
    applied.told_apart.push((theirs.key.clone(), free));
    Ok(())
}

/// Puts the entries of a text in the file, under the keys they have. One the file has the same
/// is left; `clash` says what becomes of one that differs.
fn take(
    source: &mut BibSource,
    text: &str,
    clash: OnClash,
    context: &Context,
    applied: &mut Applied,
) -> Result<(), BibError> {
    let given = BibSource::parse(text);
    for entry in given.entries() {
        let written = given.entry_text(&entry.key).unwrap_or_default();
        match fate(source, entry, clash, context) {
            Fate::There(key) => note_apart(entry.key.clone(), &key, applied),
            Fate::Asked => applied.clashes.push(entry.key.clone()),
            Fate::KeptToo => keep_both(source, written, entry, context, applied)?,
            Fate::Written => {
                source.take_text(written)?;
                applied.copied.push(entry.key.clone());
            }
        }
        applied.key.get_or_insert_with(|| entry.key.clone());
    }
    match applied.key {
        Some(_) => Ok(()),
        None => Err(BibError::NoSuchKey(String::new())),
    }
}

/// Copies the entries of `keys` from the library into the file, as the text they were written
/// in. An entry the file has the same is left; `clash` says what becomes of one that differs.
fn copy_from_library(
    source: &mut BibSource,
    keys: &[String],
    clash: OnClash,
    context: &Context,
    applied: &mut Applied,
) -> Result<(), BibError> {
    let library = context.library.ok_or_else(|| BibError::NoSuchKey("the library".to_string()))?;
    for key in keys {
        let (Some(theirs), Some(text)) = (library.entry(key), library.public_text(key)) else {
            return Err(BibError::NoSuchKey(key.clone()));
        };
        let theirs = library.written_out(theirs);
        match fate(source, &theirs, clash, context) {
            Fate::There(there) => note_apart(key.clone(), &there, applied),
            Fate::Asked => applied.clashes.push(key.clone()),
            Fate::KeptToo => keep_both(source, &text, &theirs, context, applied)?,
            Fate::Written => {
                source.put_text(&text)?;
                applied.copied.push(key.clone());
            }
        }
    }
    applied.key = keys.first().cloned();
    Ok(())
}

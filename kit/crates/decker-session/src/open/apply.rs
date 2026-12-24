//! Making a change of the entries in the text of a `.bib` file.
//!
//! [`apply`] takes the file as a [`BibSource`] and a [`BibChange`], changes the source, and
//! says in [`Applied`] what else the session must do for the same step of undo: rename
//! citations, put a citation of copied entries at the caret. Nothing here touches the disk or
//! the document; that is `bibliography.rs`.

use std::collections::BTreeSet;

use decker_science::bib::{fold, keywords_of, same_entry, BibSource, ImportReport};
use decker_science::BibError;

use super::bibliography::BibChange;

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
    /// The keys to put a citation of at the caret.
    pub cite: Vec<String>,
}

/// What a change may need to know besides the file it changes.
pub(crate) struct Context<'a> {
    /// The person's library, as last read.
    pub library: Option<&'a BibSource>,
    /// The keys the document cites.
    pub cited: BTreeSet<String>,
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
        cite: Vec::new(),
    };
    match change {
        BibChange::Put { old, entry } => {
            let entry = entry.entry();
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
            applied.key = Some(source.duplicate(&key)?);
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
            let report = source.import(&text)?;
            applied.key = report.added.first().cloned();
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
        BibChange::FromLibrary { keys, replace, cite } => {
            applied.name = match (cite, replace) {
                (true, _) => "Cite from library",
                (false, true) => "Update from library",
                (false, false) => "Add from library",
            };
            copy_from_library(source, &keys, replace, context, applied)?;
            // A clash waits for the person's choice: nothing is cited before it.
            if cite && applied.clashes.is_empty() {
                applied.cite = keys.into_iter().filter(|key| source.entry(key).is_some()).collect();
            }
        }
        BibChange::RemoveUncited => {
            applied.name = "Remove uncited entries";
            let uncited: Vec<String> =
                source.entries().map(|entry| entry.key.clone()).filter(|key| !context.cited.contains(key)).collect();
            applied.count = uncited.iter().filter(|key| source.remove(key)).count();
        }
        BibChange::Take { text, replace, cite } => {
            applied.name = if cite { "Cite from library" } else { "Add from library" };
            take(source, &text, replace, applied)?;
            if cite && applied.clashes.is_empty() {
                applied.cite = BibSource::parse(&text).entries().map(|entry| entry.key.clone()).collect();
            }
        }
        other => apply_care(source, other, applied)?,
    }
    Ok(())
}

/// The changes by which a person keeps a library in order: merging records of one work,
/// making the keys alike, giving a keyword to several.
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
        BibChange::MakeKeys { keys, pattern } => {
            applied.name = "Regenerate keys";
            for key in keys {
                let entry = source.entry(&key).cloned().ok_or_else(|| BibError::NoSuchKey(key.clone()))?;
                let made = source.key_for(&pattern, &entry, Some(&key));
                if made != key {
                    source.rename(&key, &made)?;
                    applied.renamed.push((key, made));
                }
            }
            applied.count = applied.renamed.len();
            applied.key = applied.renamed.first().map(|(_, made)| made.clone());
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
        BibChange::Attach { key, path } => {
            applied.name = "Attach file";
            let mut entry = source.entry(&key).cloned().ok_or_else(|| BibError::NoSuchKey(key.clone()))?;
            if !entry.files().contains(&path) {
                entry.attach(&path);
                source.put(Some(&key), entry)?;
            }
            applied.key = Some(key);
        }
        _ => {}
    }
    Ok(())
}

/// Puts the entries of a text in the file, under the keys they have. One the file has the same
/// is left; one that differs is replaced when `replace`, else left and reported.
fn take(source: &mut BibSource, text: &str, replace: bool, applied: &mut Applied) -> Result<(), BibError> {
    let given = BibSource::parse(text);
    for entry in given.entries() {
        match source.entry(&entry.key) {
            Some(mine) if same_entry(mine, entry) => {}
            Some(_) if !replace => applied.clashes.push(entry.key.clone()),
            _ => {
                source.take_text(given.entry_text(&entry.key).unwrap_or_default())?;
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
/// in. An entry the file has the same is left; one that differs is replaced when `replace`,
/// else left and reported.
fn copy_from_library(
    source: &mut BibSource,
    keys: &[String],
    replace: bool,
    context: &Context,
    applied: &mut Applied,
) -> Result<(), BibError> {
    let library = context.library.ok_or_else(|| BibError::NoSuchKey("the library".to_string()))?;
    for key in keys {
        let (Some(theirs), Some(text)) = (library.entry(key), library.public_text(key)) else {
            return Err(BibError::NoSuchKey(key.clone()));
        };
        match source.entry(key) {
            Some(mine) if same_entry(mine, &library.written_out(theirs)) => {}
            Some(_) if !replace => applied.clashes.push(key.clone()),
            _ => {
                source.put_text(&text)?;
                applied.copied.push(key.clone());
            }
        }
    }
    applied.key = keys.first().cloned();
    Ok(())
}

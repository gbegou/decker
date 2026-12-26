//! What of a folder goes in the archive: its files and folders, sorted, less what is only the
//! working folder's own business (see `zipped.rs`).

use crate::error::ContainerError;
use crate::kind::HEADER_ENTRY;
use std::path::{Path, PathBuf};

/// A file or a folder of the working folder, as the archive names it.
pub(crate) struct Entry {
    /// The name in the archive: the path from the folder, with `/` on every system.
    pub name: String,
    /// Where it is on the disk.
    pub path: PathBuf,
    /// Whether it is a folder.
    pub is_dir: bool,
    /// What it holds, when that is not what is on the disk: see [`CopiedText`].
    pub text: Option<String>,
}

/// A text of a document or a presentation as the person sees it, to put in a copy in the place of
/// the one on the disk: the main one, or that of a chapter kept in a file of its own. "Save as"
/// copies work that was never saved this way, and writes nothing where the document came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopiedText {
    /// The file of the text in the folder that is copied (`document.md`; a folder may name it
    /// otherwise, `chapter.md`), from that folder. It stays out of the copy.
    pub read_from: String,
    /// The file of the text in the copy: for the main one, the one an opening looks for.
    pub name: String,
    /// The text; `None` for a chapter that is in no file any more, which the copy is not to have.
    pub text: Option<String>,
}

impl Entry {
    /// How many bytes it unpacks into.
    pub(crate) fn size(&self) -> u64 {
        if self.is_dir {
            return 0;
        }
        if let Some(text) = &self.text {
            return text.len() as u64;
        }
        std::fs::metadata(&self.path).map(|found| found.len()).unwrap_or(0)
    }
}

/// Whether a name (a path from the folder, with `/`) stays out of the archive.
fn left_out(name: &str) -> bool {
    let last = name.rsplit('/').next().unwrap_or(name);
    // With a copy goes what the files held when its work started, `.document.md.recovery.held`.
    let copy = last.strip_suffix(".held").unwrap_or(last);
    let recovery = copy.starts_with('.') && copy.ends_with(".recovery");
    // `.document.md.saving` is the text on its way to `document.md`: one stays when the
    // program was stopped between the two (see `put_whole.rs` of decker-session).
    let saving = last.starts_with('.') && last.ends_with(".saving");
    let beside = saving || last.ends_with(".decker-new") || last.ends_with(".decker-tmp");
    let litter = matches!(last, ".DS_Store" | "Thumbs.db" | "desktop.ini");
    let git_lock = name.starts_with(".git/") && last.ends_with(".lock");
    // The name of the first entry belongs to the archive itself.
    recovery || beside || litter || git_lock || name == HEADER_ENTRY
}

/// Every file and folder of a folder that goes in the archive, in sorted order, folders
/// before what they hold. Links are not followed and not kept.
pub(crate) fn listing(folder: &Path) -> Result<Vec<Entry>, ContainerError> {
    let mut found = Vec::new();
    walk(folder, "", &mut found)?;
    Ok(found)
}

/// The [`listing`] of a folder to copy, with the texts of the person in the place of those on
/// the disk.
pub(crate) fn listing_with(folder: &Path, texts: &[CopiedText]) -> Result<Vec<Entry>, ContainerError> {
    // The folder may have been moved away under the program: the text is still worth a copy.
    let mut entries = if !texts.is_empty() && !folder.exists() { Vec::new() } else { listing(folder)? };
    if texts.is_empty() {
        return Ok(entries);
    }
    entries.retain(|entry| texts.iter().all(|text| entry.name != text.read_from && entry.name != text.name));
    for CopiedText { read_from, name, text } in texts {
        let Some(text) = text else {
            // The folder of the last chapter that left it goes too, as it does when saving.
            let above = read_from.rsplit_once('/').map(|(above, _)| above);
            let holds = |above: &str| entries.iter().any(|entry| entry.name.starts_with(&format!("{above}/")));
            if let Some(above) = above.filter(|above| !holds(above)) {
                entries.retain(|entry| entry.name != above);
            }
            continue;
        };
        // The folders on the way to it: `chapters` may not be there yet.
        for (end, _) in name.match_indices('/') {
            let above = &name[..end];
            if !entries.iter().any(|entry| entry.name == above) {
                entries.push(Entry { name: above.to_string(), path: folder.join(above), is_dir: true, text: None });
            }
        }
        entries.push(Entry { name: name.clone(), path: folder.join(name), is_dir: false, text: Some(text.clone()) });
    }
    // In the order of `walk`, so that saving the copy later gives the same bytes.
    entries.sort_by(|a, b| a.name.split('/').cmp(b.name.split('/')));
    Ok(entries)
}

/// Adds what is in `folder` (named `prefix` in the archive) to `found`.
fn walk(folder: &Path, prefix: &str, found: &mut Vec<Entry>) -> Result<(), ContainerError> {
    let read = std::fs::read_dir(folder).map_err(|source| ContainerError::io(folder, source))?;
    let mut entries: Vec<_> = read.flatten().collect();
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        let Ok(kind) = entry.file_type() else { continue };
        if left_out(&name) || kind.is_symlink() {
            continue;
        }
        if kind.is_dir() {
            found.push(Entry { name: name.clone(), path: entry.path(), is_dir: true, text: None });
            walk(&entry.path(), &format!("{name}/"), found)?;
        } else if kind.is_file() {
            found.push(Entry { name, path: entry.path(), is_dir: false, text: None });
        }
    }
    Ok(())
}

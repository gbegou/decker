//! PDF files and the entries they belong to.
//!
//! A file dropped on the library becomes an entry "to complete": what the file says of itself
//! (its title, its authors) and the DOI or arXiv id printed on its first pages, no more. A
//! title guessed from the largest letters of a page would be wrong one time in five, and wrong
//! entries are worse than incomplete ones.
//!
//! A person drops one PDF or two hundred. Each is taken by itself (the window shows how far it is, and
//! can stop), and [`OpenLibrary::together`] makes one step of undo of them.

use std::path::{Path, PathBuf};

use decker_papers::identifier::{self, Identifier};
use decker_papers::pdf::Paper;
use decker_science::bib::{plain, BibEntry, KeyRule, Known};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::files::same_bytes;
use super::{Added, OpenLibrary, Taking};
use crate::bib_entries::BibEntryEdit;
use crate::{BibChange, BibEntryField};

/// The pages an identifier is looked for in: the first, and a cover page before it.
const FIRST_PAGES: usize = 2;

/// The largest file read, in bytes: a scanned book is larger, and has no text.
const LARGEST: u64 = 200 * 1024 * 1024;

/// The text of some pages of a paper.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct PaperText {
    /// How many pages the file has.
    pub pages: usize,
    /// The number of the first page given, from 1.
    pub first: usize,
    /// The text of the pages, one by one. A page without any is a picture (a scan).
    pub text: Vec<String>,
}

/// Opens a PDF file.
fn open(path: &Path) -> Result<Paper, String> {
    let said = |error: &dyn std::fmt::Display| format!("{}: {error}", path.display());
    let size = std::fs::metadata(path).map_err(|error| decker_disk::refused(path, &error))?.len();
    if size > LARGEST {
        return Err(said(&"the file is too large"));
    }
    Paper::read(std::fs::read(path).map_err(|error| decker_disk::refused(path, &error))?).map_err(|error| said(&error))
}

/// The text of some pages of a PDF file, `first` from 1.
///
/// # Errors
///
/// A sentence when the file cannot be read, or has no such page.
pub fn read_paper(path: &Path, first: usize, count: usize) -> Result<PaperText, String> {
    let paper = open(path)?;
    let pages = paper.pages();
    if first == 0 || first > pages {
        return Err(format!("{} has no page {first}: it has {pages} pages.", path.display()));
    }
    Ok(PaperText { pages, first, text: paper.text(first - 1..(first - 1 + count).min(pages)) })
}

/// A field of a new entry.
fn field(name: &str, value: String) -> BibEntryField {
    BibEntryField { name: name.to_string(), value, raw: false }
}

/// The authors a PDF says it has, as BibTeX wants them. Programs write them with commas,
/// semicolons or "and"; with commas alone "Roe, Anna" and "Anna Roe, Bo Poe" look alike, so a
/// comma parts them only when each part has a given and a family name.
fn authors(said: &str) -> String {
    let said = said.trim();
    let parts: Vec<&str> = if said.contains(';') {
        said.split(';').collect()
    } else if said.contains(',') && !said.contains(" and ") && said.split(',').all(|one| one.trim().contains(' ')) {
        said.split(',').collect()
    } else {
        return said.replace('&', "and");
    };
    parts.iter().map(|one| one.trim()).filter(|one| !one.is_empty()).collect::<Vec<_>>().join(" and ")
}

/// The title a PDF says it has, unless it is what a program puts there by itself.
fn title(said: &str) -> String {
    let said = said.trim();
    let lower = said.to_lowercase();
    let machine = lower.starts_with("microsoft word")
        || lower.starts_with("untitled")
        || [".doc", ".docx", ".tex", ".dvi", ".pdf", ".indd"].iter().any(|end| lower.ends_with(end))
        || !said.contains(' ');
    if machine {
        String::new()
    } else {
        said.to_string()
    }
}

/// The fields for an identifier.
fn identified(paper: &Identifier) -> Vec<BibEntryField> {
    match paper {
        Identifier::Doi(doi) => vec![field("doi", doi.clone())],
        Identifier::Arxiv(id) => vec![field("eprint", id.clone()), field("archiveprefix", "arXiv".to_string())],
    }
}

impl OpenLibrary {
    /// Makes an entry from a PDF file, or attaches the file to the entry the library has of the
    /// same work.
    ///
    /// # Errors
    ///
    /// A sentence when the file is no PDF, or cannot be stored, or the library cannot be written.
    pub fn take_pdf(&mut self, file: &Path) -> Result<Added, String> {
        self.look();
        if let Some(key) = self.entry_with(file) {
            return Ok(Added { key, how: Taking::Same, taken: None, identified: true });
        }
        let paper = open(file)?;
        let about = paper.about();
        let first = paper.text(0..FIRST_PAGES.min(paper.pages())).join("\n");
        let mut fields = vec![field("title", title(&about.title)), field("author", authors(&about.author))];
        let known = identifier::find(&first);
        fields.extend(known.iter().flat_map(identified));
        fields.retain(|field| !field.value.is_empty());
        let mut entry = BibEntryEdit { kind: "article".to_string(), key: String::new(), fields };
        let source = self.bibliography().ok_or("This library holds notations. Drop the PDF on a bibliography.")?;
        if let Some((key, _)) = Known::of(source).same_as(&entry.entry(), None) {
            let how = self.attach(&key, file)?;
            return Ok(Added { key, how, taken: None, identified: true });
        }
        let work = entry.entry();
        let base = draft_key(&self.keys(), &work, file);
        entry.key = source.free_key(&self.keys(), &base, &work);
        let taken = (entry.key != base).then_some(base);
        // Named once the key is known: the pattern may use it.
        let (place, moved) = self.stored(&entry.entry(), file)?;
        entry.fields.push(field("file", self.with_file(None, &place)));
        let key = entry.key.clone();
        self.change_with(BibChange::Put { old: None, entry }, moved.into_iter().collect())?;
        Ok(Added { key, how: Taking::New, taken, identified: known.is_some() })
    }

    /// The entry that has a file with these bytes. A PDF without a DOI is known by nothing else.
    fn entry_with(&mut self, file: &Path) -> Option<String> {
        let size = std::fs::metadata(file).ok()?.len();
        let source = self.bibliography()?;
        let files: Vec<(String, String)> = source
            .entries()
            .flat_map(|entry| entry.files().into_iter().map(|file| (entry.key.clone(), file.path)))
            .collect();
        for (key, written) in files {
            // A shared folder far away is not asked for two hundred papers: it answers slowly, or not.
            if written.contains("://") || written.starts_with("\\\\") {
                continue;
            }
            if !self.sizes.contains_key(&written) {
                let place = self.place_of(&written);
                let known = std::fs::metadata(&place).ok().map(|about| about.len());
                self.sizes.insert(written.clone(), (place, known));
            }
            let (place, known) = &self.sizes[&written];
            if *known == Some(size) && same_bytes(place, file) {
                return Some(key);
            }
        }
        None
    }

    /// The PDF files of a folder, in the order of their names: those in it, not those of the folders in it.
    ///
    /// # Errors
    ///
    /// A sentence when the folder cannot be read.
    pub fn pdfs_in(folder: &Path) -> Result<Vec<PathBuf>, String> {
        let read = std::fs::read_dir(folder).map_err(|error| decker_disk::refused(folder, &error))?;
        let is_pdf = |path: &PathBuf| path.extension().is_some_and(|end| end.eq_ignore_ascii_case("pdf"));
        let mut found: Vec<PathBuf> =
            read.filter_map(|one| Some(one.ok()?.path())).filter(|path| is_pdf(path) && path.is_file()).collect();
        found.sort();
        Ok(found)
    }
}

/// The key of a draft: from its author when it has one, else from the name of the file.
fn draft_key(rule: &KeyRule, entry: &BibEntry, file: &Path) -> String {
    if !entry.first_author().is_empty() {
        return rule.key_of(entry);
    }
    let stem = file.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
    let key: String = plain(&stem).chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let key = key.split('-').filter(|part| !part.is_empty()).collect::<Vec<_>>().join("-").to_lowercase();
    if key.is_empty() {
        "entry".to_string()
    } else {
        key.chars().take(40).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_program_writes_as_a_title_is_not_one() {
        for bad in ["Microsoft Word - final.doc", "untitled", "paper_v3.tex", "main", ""] {
            assert_eq!(title(bad), "", "{bad}");
        }
        assert_eq!(title(" Tides over a ridge "), "Tides over a ridge");
    }

    #[test]
    fn authors_are_parted_only_where_it_is_sure() {
        assert_eq!(authors("Anna Roe; Bo Poe"), "Anna Roe and Bo Poe");
        assert_eq!(authors("Anna Roe, Bo Poe"), "Anna Roe and Bo Poe");
        assert_eq!(authors("Roe, Anna"), "Roe, Anna");
        assert_eq!(authors("Anna Roe and Bo Poe"), "Anna Roe and Bo Poe");
    }
}

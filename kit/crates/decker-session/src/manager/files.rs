//! The files attached to the entries of a library, and the pages of an entry on the web: what a
//! window shows of them, where each is, what may be opened.
//!
//! A library can come from anyone, and the paths in it too. So a file is opened only when it is a
//! document ([`OPENED`]); anything else is shown in its folder, where the system asks its own questions
//! before it runs a program. A shared folder of the network (`\\server\papers`) is not asked whether
//! it has the file: asking would send the name of the person to a server somebody else chose. It is
//! looked at when the person opens the file.

use std::path::{Component, Path, PathBuf};

use decker_papers::identifier::{self, Identifier};
use decker_science::bib::{plain, AttachedFile, BibEntry};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::OpenLibrary;
use crate::BibChange;

/// The endings of the files that are opened with the person's program for them: documents, data,
/// pictures and films. Not here: programs and scripts, archives, and the forms of Office files that
/// carry macros. A list of what is refused would never be complete.
const OPENED: [&str; 47] = [
    "pdf", "ps", "eps", "djvu", "epub", "doc", "docx", "odt", "rtf", "txt", "md", "tex", "typ", "bib", "ris", "htm",
    "html", "csv", "tsv", "xls", "xlsx", "ods", "ppt", "pptx", "odp", "pages", "numbers", "dkw", "dks", "json", "xml",
    "toml", "png", "jpg", "jpeg", "gif", "tif", "tiff", "webp", "svg", "bmp", "mp4", "mov", "avi", "mkv", "mp3", "wav",
];

/// Whether a file is a document, which decker opens with the program the person has for it.
///
/// ```
/// use decker_session::is_opened;
/// use std::path::Path;
///
/// assert!(is_opened(Path::new("papers/Tide.PDF")));
/// assert!(!is_opened(Path::new("tide.pdf.exe")) && !is_opened(Path::new("run.sh")) && !is_opened(Path::new("tide")));
/// ```
#[must_use]
pub fn is_opened(file: &Path) -> bool {
    file.extension().is_some_and(|end| OPENED.contains(&end.to_string_lossy().to_lowercase().as_str()))
}

/// What can be done with an attached file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum FileState {
    /// It can be opened.
    Opens,
    /// It is there, and is no document: it can be shown in its folder.
    Shown,
    /// It is not where the entry says.
    Missing,
    /// It is an address on the web.
    Web,
}

/// A file attached to an entry, as a window shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct FileRow {
    /// What the entry says of it.
    pub file: AttachedFile,
    /// Its full path on this computer.
    pub place: String,
    /// What can be done with it.
    pub state: FileState,
}

/// A page of an entry on the web.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct EntryLink {
    /// The field it comes from: `url`, `doi`, `eprint`.
    pub field: String,
    /// Its address.
    pub address: String,
}

/// What an entry leads to: files on the disk, pages on the web.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct EntryFiles {
    /// The attached files, in the order of the entry.
    pub files: Vec<FileRow>,
    /// The pages on the web, that of the entry itself first.
    pub links: Vec<EntryLink>,
}

/// The pages of an entry on the web: its `url`, its DOI, its number on arXiv or HAL.
pub(super) fn links(entry: &BibEntry) -> Vec<EntryLink> {
    let field = |name: &str| entry.get(name).map(str::trim).filter(|value| !value.is_empty());
    let mut links: Vec<EntryLink> = Vec::new();
    let mut add = |name: &str, address: String| {
        // The address of a DOI is often in `url` as well.
        if !links.iter().any(|one| one.address.eq_ignore_ascii_case(&address)) {
            links.push(EntryLink { field: name.to_string(), address });
        }
    };
    if let Some(url) = field("url") {
        // `\url{…}`, and the signs LaTeX wants with a backslash.
        let url = url.strip_prefix("\\url{").and_then(|rest| rest.strip_suffix('}')).unwrap_or(url);
        let bare =
            url.replace("\\_", "_").replace("\\%", "%").replace("\\&", "&").replace("\\#", "#").replace("\\~", "~");
        add("url", bare);
    }
    if let Some(Identifier::Doi(doi)) = field("doi").and_then(identifier::find) {
        add("doi", format!("https://doi.org/{doi}"));
    }
    if let Some(number) = field("eprint") {
        let archive = field("archiveprefix").or_else(|| field("eprinttype")).unwrap_or("arxiv").to_lowercase();
        // `identifier::find` wants the name of the archive before a bare number.
        let arxiv = || identifier::find(&format!("arXiv:{}", number.trim_start_matches("arXiv:")));
        match archive.as_str() {
            "arxiv" => {
                if let Some(Identifier::Arxiv(number)) = arxiv() {
                    add("eprint", format!("https://arxiv.org/abs/{number}"));
                }
            }
            "hal" => add("eprint", format!("https://hal.science/{}", plain(number))),
            _ => {}
        }
    }
    links
}

/// Whether what an entry has as a file is an address: JabRef keeps some there.
fn is_address(written: &str) -> bool {
    let lower = written.to_ascii_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://")
}

/// Whether a path is in a shared folder of the network, `\\server\papers`.
fn is_shared(place: &Path) -> bool {
    let text = place.to_string_lossy();
    text.starts_with("\\\\") || text.starts_with("//")
}

/// A path without its `.` and `..`, as far as the text of it tells.
fn tidy(path: &Path) -> PathBuf {
    let mut tidy = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir if tidy.file_name().is_some() => {
                tidy.pop();
            }
            other => tidy.push(other),
        }
    }
    tidy
}

/// Whether two files hold the same bytes. One that cannot be read is like no other.
pub(super) fn same_bytes(one: &Path, other: &Path) -> bool {
    use std::io::Read as _;
    let size = |path: &Path| std::fs::metadata(path).ok().filter(std::fs::Metadata::is_file).map(|about| about.len());
    let (Some(first), Some(second)) = (size(one), size(other)) else { return false };
    if first != second {
        return false;
    }
    let (Ok(mut one), Ok(mut other)) = (std::fs::File::open(one), std::fs::File::open(other)) else { return false };
    // By parts: a scanned book does not go whole into memory twice.
    let (mut here, mut there) = (vec![0; 64 * 1024], vec![0; 64 * 1024]);
    let mut left = first;
    while left > 0 {
        let part = usize::try_from(left).unwrap_or(usize::MAX).min(here.len());
        if one.read_exact(&mut here[..part]).is_err() || other.read_exact(&mut there[..part]).is_err() {
            return false;
        }
        if here[..part] != there[..part] {
            return false;
        }
        left -= part as u64;
    }
    true
}

impl OpenLibrary {
    /// The folder the library is in.
    pub(super) fn folder(&self) -> &Path {
        self.path.parent().unwrap_or(Path::new("."))
    }

    /// How the library writes the path of a file: from its own folder when it is in it, so that the
    /// folder can be moved or shared, and whole otherwise.
    pub(super) fn written(&self, file: &Path) -> String {
        let full = crate::full_path(file);
        match full.strip_prefix(self.folder()) {
            // Slashes, so that the library reads the same on every system.
            Ok(inside) => inside.iter().map(|part| part.to_string_lossy()).collect::<Vec<_>>().join("/"),
            Err(_) => file.display().to_string(),
        }
    }

    /// Where a file named in an entry is.
    #[must_use]
    pub fn place_of(&self, written: &str) -> PathBuf {
        if Path::new(written).is_absolute() {
            return PathBuf::from(written);
        }
        // Written on Windows, read elsewhere: `papers\tide.pdf`. A drive has no meaning here.
        let written =
            if cfg!(windows) || written.contains(':') { written.to_string() } else { written.replace('\\', "/") };
        let beside = tidy(&self.folder().join(&written));
        if beside.is_file() {
            return beside;
        }
        // JabRef may write the paths from the folder it keeps the files in.
        let kept = tidy(&self.kept_in().join(&written));
        if kept.is_file() {
            kept
        } else {
            beside
        }
    }

    /// An entry of the library.
    pub(super) fn entry_of(&self, key: &str) -> Result<&BibEntry, String> {
        let source = self.bibliography().ok_or("This library holds notations, not entries.")?;
        source.entry(key).ok_or_else(|| format!("There is no entry with the key {key}."))
    }

    /// The files of an entry, and its pages on the web.
    ///
    /// # Errors
    ///
    /// A sentence when there is no such entry.
    pub fn files_of(&self, key: &str) -> Result<EntryFiles, String> {
        let entry = self.entry_of(key)?;
        let row = |file: AttachedFile| {
            if is_address(&file.path) {
                return FileRow { place: file.path.clone(), file, state: FileState::Web };
            }
            let place = self.place_of(&file.path);
            let state = if !is_shared(&place) && !place.is_file() {
                FileState::Missing
            } else if is_opened(&place) {
                FileState::Opens
            } else {
                FileState::Shown
            };
            FileRow { file, place: place.display().to_string(), state }
        };
        Ok(EntryFiles { files: entry.files().into_iter().map(row).collect(), links: links(entry) })
    }

    /// Where a file attached to an entry is, for one that is there.
    ///
    /// # Errors
    ///
    /// A sentence: no such entry, no such file attached to it, or the file is gone.
    pub fn attached_at(&self, key: &str, written: &str) -> Result<PathBuf, String> {
        if !self.entry_of(key)?.has_file(written) {
            return Err(format!("{key} has no file {written}."));
        }
        let place = self.place_of(written);
        if place.is_file() {
            Ok(place)
        } else {
            Err(format!(
                "Could not find {}. It was moved or deleted. Choose Locate… to say where it is.",
                place.display()
            ))
        }
    }

    /// The first attached PDF of an entry that is there.
    ///
    /// # Errors
    ///
    /// A sentence: no such entry, no PDF attached, or the file is gone.
    pub fn pdf_of(&self, key: &str) -> Result<PathBuf, String> {
        let files = self.entry_of(key)?.files();
        let is_pdf = |place: &PathBuf| place.extension().is_some_and(|end| end.eq_ignore_ascii_case("pdf"));
        let places: Vec<PathBuf> = files.iter().map(|file| self.place_of(&file.path)).filter(is_pdf).collect();
        match (places.iter().find(|place| place.is_file()), places.first()) {
            (Some(found), _) => Ok(found.clone()),
            (None, Some(gone)) => Err(format!("Could not find {}. It was moved or deleted.", gone.display())),
            (None, None) => Err(format!("{key} has no PDF.")),
        }
    }

    /// What the field `file` of an entry would be with one more file; of a new entry for `None`.
    #[must_use]
    pub fn with_file(&self, key: Option<&str>, file: &Path) -> String {
        let there = key.and_then(|key| self.bibliography()?.entry(key).cloned());
        let mut entry = there.unwrap_or_default();
        entry.attach(&AttachedFile::at(&self.written(file)));
        entry.get("file").unwrap_or_default().to_string()
    }

    /// Says where a file that is missing is now. What the entry says of it stays.
    ///
    /// # Errors
    ///
    /// A sentence when the file is not there, or the library cannot be written.
    pub fn locate(&mut self, key: &str, written: &str, found: &Path) -> Result<(), String> {
        if !found.is_file() {
            return Err(format!("There is no file {}.", found.display()));
        }
        let old = self.entry_of(key)?.files().into_iter().find(|file| file.path == written);
        let old = old.ok_or_else(|| format!("{key} has no file {written}."))?;
        let mut file = AttachedFile { name: old.name, ..AttachedFile::at(&self.written(found)) };
        if found.extension() == Path::new(written).extension() && !old.kind.is_empty() {
            file.kind = old.kind;
        }
        let change = BibChange::ChangeFile { key: key.to_string(), path: written.to_string(), file };
        self.change_bib_entries(change).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The fields and the addresses of the pages of an entry.
    fn pages(fields: &[(&str, &str)]) -> Vec<(String, String)> {
        let mut entry = BibEntry::default();
        fields.iter().for_each(|(name, value)| entry.set(name, value));
        links(&entry).into_iter().map(|link| (link.field, link.address)).collect()
    }

    #[test]
    fn an_entry_leads_to_its_page_its_doi_and_its_preprint_once_each() {
        let page = |field: &str, address: &str| (field.to_string(), address.to_string());
        assert_eq!(
            pages(&[("url", "\\url{https://a.org/x\\_y}"), ("doi", "10.5555/x"), ("eprint", "2101.01234v2")]),
            [
                page("url", "https://a.org/x_y"),
                page("doi", "https://doi.org/10.5555/x"),
                page("eprint", "https://arxiv.org/abs/2101.01234"),
            ]
        );
        assert_eq!(pages(&[("url", "https://doi.org/10.5555/X"), ("doi", "https://doi.org/10.5555/x")]).len(), 1);
        assert_eq!(
            pages(&[("eprint", "hal-01234567"), ("eprinttype", "HAL")]),
            [page("eprint", "https://hal.science/hal-01234567")]
        );
        assert_eq!(pages(&[("eprint", "12345"), ("eprinttype", "jstor")]), []);
    }
}

//! Writing the files of an export in the folder the person chose, and knowing which
//! files of the document's folder go with it.

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

use decker_doc::{BlockKind, Diagnostic, Document, Operation, Place};

use crate::{ConvertError, Imported};

/// The largest file an import reads, in bytes.
const LARGEST: u64 = 512 * 1024 * 1024;

/// The kinds of files a paper is made of. A source may name files beside its own folder
/// (`../figures/tank.pdf`), but only of these kinds: one that comes from somebody else must
/// not bring a key or a password of the person's computer into the document.
const KINDS_OF_PAPERS: &[&str] = &[
    "tex", "ltx", "tikz", "pgf", "sty", "cls", "def", "bib", "bst", "bbl", "typ", "csl", "md", "pdf", "png", "jpg",
    "jpeg", "gif", "webp", "svg", "eps", "ps", "tif", "tiff", "bmp",
];

/// Whether a name stays in the folder it is taken from: neither `..` nor a whole path.
fn is_inside(name: &str) -> bool {
    Path::new(name).components().all(|part| matches!(part, Component::Normal(_)))
}

/// The file a source in `folder` names, when an import may read it: an ordinary file, of a
/// size one can read, and of a kind papers are made of when it is outside the folder.
pub(crate) fn readable(folder: &Path, name: &str) -> Option<PathBuf> {
    let path = folder.join(name);
    let kind = path.extension().map(|kind| kind.to_string_lossy().to_lowercase()).unwrap_or_default();
    let outside = !is_inside(name.trim_start_matches("./"));
    if outside && !KINDS_OF_PAPERS.contains(&kind.as_str()) {
        return None;
    }
    let facts = std::fs::metadata(&path).ok()?;
    (facts.is_file() && facts.len() <= LARGEST).then_some(path)
}

/// Copies the files an imported document names (its pictures, its bibliographies) from the
/// folder of its source to its own, and writes the document last: an import that fails
/// before leaves no half document behind. A file named by a path that leads out of the folder
/// is brought in, under a name in the folder `pictures`, and the document names it so. One
/// that is not there is reported under the code `code`; `what` names the source for it.
pub(crate) fn bring(
    folder: &Path,
    to: &Path,
    imported: &mut Imported,
    code: &'static str,
    what: &str,
) -> Result<(), ConvertError> {
    let mut taken: BTreeSet<String> = imported.files.iter().filter(|name| is_inside(name)).cloned().collect();
    for name in std::mem::take(&mut imported.files) {
        let Some(content) = readable(folder, &name).and_then(|path| std::fs::read(path).ok()) else {
            let message = format!("Could not find the file {name} beside the {what}: it was not copied.");
            imported.diagnostics.push(Diagnostic::warning(
                code,
                Place::File { name: name.clone(), line: None },
                message,
            ));
            imported.files.push(name);
            continue;
        };
        let tidy = name.trim_start_matches("./");
        let own = if is_inside(tidy) { tidy.to_string() } else { free_name(&name, &mut taken) };
        write(to, &own, &content)?;
        if own != name {
            rename(&mut imported.document, &name, &own);
        }
        imported.files.push(own);
    }
    let texts = decker_doc::format::write_files(&imported.document).map_err(|error| ConvertError::Io {
        path: "document.md".to_string(),
        source: std::io::Error::other(error.to_string()),
    })?;
    for (name, text) in &texts.chapters {
        write(to, name, text.as_bytes())?;
    }
    write(to, "document.md", texts.main.as_bytes())
}

/// A name in the document's folder for a file that comes from elsewhere, which no other has.
fn free_name(name: &str, taken: &mut BTreeSet<String>) -> String {
    let path = Path::new(name);
    let stem = path.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
    let kind = path.extension().map(|kind| format!(".{}", kind.to_string_lossy())).unwrap_or_default();
    let whole = decker_disk::portable(&format!("{stem}{kind}"));
    let stem = whole.strip_suffix(&kind).unwrap_or(&whole);
    let mut own = format!("pictures/{stem}{kind}");
    let mut rank = 2;
    while !taken.insert(own.clone()) {
        own = format!("pictures/{stem}-{rank}{kind}");
        rank += 1;
    }
    own
}

/// Gives a file its new name everywhere the document names it.
fn rename(document: &mut Document, old: &str, new: &str) {
    for bibliography in document.meta.bibliography.iter_mut().filter(|name| *name == old) {
        *bibliography = new.to_string();
    }
    for info in document.meta.pictures.iter_mut().filter(|info| info.file == old) {
        info.file = new.to_string();
    }
    let mut changes = Vec::new();
    for block in document.blocks() {
        let BlockKind::Figure(figure) = &block.kind else { continue };
        if figure.pictures.iter().any(|picture| picture.source == old) {
            let mut figure = figure.clone();
            for picture in figure.pictures.iter_mut().filter(|picture| picture.source == old) {
                picture.source = new.to_string();
            }
            changes.push(Operation::SetKind { block: block.id, kind: BlockKind::Figure(figure) });
        }
    }
    for change in changes {
        // The block was just found: changing it cannot fail.
        let _ = document.apply(change);
    }
}

/// Writes one file of the export, making the folders it is in.
pub(crate) fn write(to: &Path, name: &str, content: &[u8]) -> Result<(), ConvertError> {
    // A name with `..` would write outside the folder the person chose.
    if !is_inside(name) {
        return Err(ConvertError::Outside(name.to_string()));
    }
    let path = to.join(name);
    let io = |source| ConvertError::Io { path: path.display().to_string(), source };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(io)?;
    }
    std::fs::write(&path, content).map_err(io)
}

/// The files a document names: its bibliographies and its pictures, each once. An export
/// copies them beside what it writes, at the same paths.
pub(crate) fn companions(document: &Document) -> Vec<String> {
    let mut names: Vec<String> = document.meta.bibliography.clone();
    for block in document.blocks() {
        if let BlockKind::Figure(figure) = &block.kind {
            names.extend(figure.pictures.iter().map(|picture| picture.source.clone()));
        }
    }
    let mut seen = BTreeSet::new();
    // `retain` keeps the elements the function says yes to; `insert` says whether the
    // name is new to the set.
    names.retain(|name| !name.is_empty() && seen.insert(name.clone()));
    names
}

/// The problem an export that cannot carry the Typst definitions of a document makes: they
/// are left out. `None` when the folder has none, or the file holds nothing.
pub(crate) fn definitions_problem(from: &Path, code: &'static str) -> Option<decker_doc::Diagnostic> {
    let text = std::fs::read_to_string(from.join(decker_typeset::DEFINITIONS_FILE)).ok()?;
    if text.trim().is_empty() {
        return None;
    }
    let place = decker_doc::Place::File { name: decker_typeset::DEFINITIONS_FILE.to_string(), line: None };
    let message = "The Typst definitions of the document were left out: this format does not support them.";
    Some(decker_doc::Diagnostic::warning(code, place, message))
}

/// The problem an export without comments and tracked changes makes of a document that has some: a file
/// for a co-author would hide what is still being discussed. `None` when there are none.
pub(crate) fn review_problem(document: &decker_doc::Document, code: &'static str) -> Option<decker_doc::Diagnostic> {
    let review = decker_doc::review(document);
    let message = match (review.changes.is_empty(), review.comments.is_empty()) {
        (true, true) => return None,
        (false, true) => "The tracked changes were written as if they were all accepted.",
        (true, false) => "The comments were left out.",
        (false, false) => "The tracked changes were written as if they were all accepted, and the comments left out.",
    };
    let hint = "A Word file keeps both.";
    Some(decker_doc::Diagnostic::warning(code, decker_doc::Place::Document, message).with_hint(hint))
}

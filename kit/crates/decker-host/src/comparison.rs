//! What changed in a document since a version, on pages of their own.
//!
//! The comparison is a session that no file stands behind (`OpenDocument::of_comparison`): a window follows it like
//! any other, a PDF is made of it like of any other, and the document itself stays as it is. Its folder is made for the
//! time it is open and has the files of both versions. (A presentation is compared slide by slide: `compare.rs`.)

use std::path::{Path, PathBuf};
use std::sync::Arc;

use decker_container::Scratch;
use decker_doc::edit::Stamp;
use decker_doc::{compare, Document, ProposedField, TitleChange, VersionState};
use decker_history::{Step, VersionId, Versions};
use decker_session::{with_both, OpenDocument, Session};
use serde::Serialize;
use ts_rs::TS;

use crate::files::locked;
use crate::host::Host;
use crate::messages::{Push, Reply, SessionId};
use crate::versions::{name_of, text_in};

/// What changed since a version.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct Compared {
    /// The session that shows it, to follow and to close like any other; `None` when nothing changed. Its pages have
    /// what changed marked, and its [`Call::Review`](crate::Call::Review) lists it.
    pub session: Option<SessionId>,
    /// The lines of the title block that changed.
    pub title: Vec<TitleChange>,
    /// The options of the layout that changed.
    pub layout: Vec<ProposedField>,
    /// What moved, each in a sentence without its full stop.
    pub moved: Vec<String>,
    /// The other files that are new, changed or gone: pictures, the bibliography, the notations.
    pub files: Vec<String>,
}

/// The open document, whole and with what is not saved.
struct Present {
    /// Its folder.
    folder: PathBuf,
    /// The name of its file.
    name: String,
    /// What it is.
    document: Document,
    /// The files of its chapters.
    chapters: Vec<String>,
    /// The person who has it open.
    author: String,
}

impl Host {
    /// Opens the comparison of a document with one of its versions.
    pub(crate) fn compare_version(&self, session: SessionId, version: &VersionId) -> Reply {
        let present = match self.ask_for(session, present) {
            Some(Ok(present)) => present,
            Some(Err(why)) => return Reply::Failed(why),
            None => return Reply::Failed("The document was closed.".to_string()),
        };
        self.compared(present, version).map_or_else(Reply::Failed, |compared| Reply::Compared(Box::new(compared)))
    }

    /// Does the work of [`Host::compare_version`]. The error is a sentence.
    fn compared(&self, present: Present, version: &VersionId) -> Result<Compared, String> {
        let said = |error: &dyn std::fmt::Display| error.to_string();
        let versions = Versions::start(&present.folder).map_err(|error| said(&error))?;
        let states = states(&versions, version, &present)?;
        let scratch = Scratch::new(&self.area).map_err(|error| said(&error))?;
        versions.write_to(version, scratch.folder()).map_err(|error| said(&error))?;
        let files = bring_files(&present, scratch.folder())
            .map_err(|error| format!("Could not compare the versions: {}.", decker_disk::why("a file", &error)))?;

        let found = compare(&states).ok_or("This version has no document.")?;
        let (title, layout, moved) = (found.title.clone(), found.layout.clone(), found.moved.clone());
        let mut compared = Compared { session: None, title, layout, moved, files };
        if compared.files.is_empty() && is_same(&states[0].document, &present.document) {
            return Ok(compared);
        }
        let open = OpenDocument::of_comparison(scratch.folder(), &present.name, found).map_err(|error| said(&error))?;
        compared.session = Some(self.show_comparison(open, scratch));
        Ok(compared)
    }

    /// Starts the session of a comparison. Its folder goes when it is closed.
    fn show_comparison(&self, open: OpenDocument, scratch: Scratch) -> SessionId {
        let id = self.next_id();
        let pusher = Arc::clone(&self.pusher);
        let listener = move |event| pusher(Push { session: id, event: crate::diagnosis::noted(id, event) });
        self.add(id, Session::on(open, Arc::clone(&self.engine), listener));
        locked(&self.comparisons).insert(id, scratch);
        id
    }
}

/// Whether two documents have the same text, whatever files their chapters are in.
fn is_same(one: &Document, other: &Document) -> bool {
    let text = |document: &Document| decker_doc::format::write(&document.in_one_file()).ok();
    text(one).is_some_and(|one| Some(one) == text(other))
}

/// The document of a session as it is now.
fn present(open: &OpenDocument) -> Result<Present, String> {
    let folder = open.folder();
    // From the window of a chapter too, all of the document is compared: its numbers are then right.
    let document = if open.chapter_alone().is_some() {
        open.whole().map_err(|error| error.to_string())?.document().clone()
    } else {
        open.document().clone()
    };
    Ok(Present {
        folder: folder.path().to_path_buf(),
        name: name_of(folder),
        chapters: document.chapter_files().iter().map(|chapter| chapter.file.to_string()).collect(),
        document,
        author: open.author().to_string(),
    })
}

/// The documents of the versions since `version`, then the present one.
fn states(versions: &Versions, version: &VersionId, present: &Present) -> Result<Vec<VersionState>, String> {
    let steps = versions.since(version).map_err(|error| error.to_string())?;
    let folder = decker_session::Folder::at(&present.folder.join(&present.name));
    let read = |step: &Step| -> Result<Document, String> {
        let found = text_in(versions, &step.version.id, &present.name).map_err(|error| error.to_string())?;
        let Some(found) = found else { return Ok(Document::new()) };
        folder.parse(&found.text, &acronyms(versions, &step.version.id)).map_err(|error| error.to_string())
    };
    let mut states = Vec::new();
    for (rank, step) in steps.iter().enumerate() {
        let document = match read(step) {
            Ok(document) => document,
            Err(why) if rank == 0 => return Err(why),
            // One that cannot be read says nothing about who changed what.
            Err(_) => Document::new(),
        };
        let stamp = Stamp { author: step.version.author.clone(), date: step.version.date.clone() };
        states.push(VersionState { document, stamp, parents: step.parents.clone() });
    }
    let last = states.len() - 1;
    let stamp = Stamp { author: present.author.clone(), date: decker_session::now() };
    states.push(VersionState { document: present.document.clone(), stamp, parents: vec![last] });
    Ok(states)
}

/// The names of the acronyms of a version, which tell an acronym from a citation in its text.
fn acronyms(versions: &Versions, version: &VersionId) -> std::collections::BTreeSet<String> {
    let bytes = versions.file_at(version, decker_science::notations::NOTATIONS_FILE).ok().flatten();
    let text = bytes.map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).unwrap_or_default();
    let set = decker_science::notations::NotationSource::parse(&text).set();
    set.map(|set| set.acronym_names().into_iter().collect()).unwrap_or_default()
}

/// Puts the files of the document over those of the earlier version, which are in `place`. Gives the names of those
/// that differ, but for the text itself.
fn bring_files(present: &Present, place: &Path) -> std::io::Result<Vec<String>> {
    let is_text = |name: &String| *name == present.name || present.chapters.contains(name);
    let (now, before) = (files_of(&present.folder)?, files_of(place)?);
    let mut differ = Vec::new();
    for name in &now {
        let (from, to) = (present.folder.join(name), place.join(name));
        if is_text(name) {
            continue;
        }
        let earlier = std::fs::read(&to).ok();
        if earlier.is_none() {
            if let Some(above) = to.parent() {
                std::fs::create_dir_all(above)?;
            }
        }
        if earlier.is_none() || earlier != std::fs::read(&from).ok() {
            std::fs::copy(&from, &to)?;
            differ.push(name.clone());
        }
        // What only the earlier one had is cited in the words that are struck.
        if let Some(earlier) = earlier.and_then(|bytes| String::from_utf8(bytes).ok()) {
            if let Some(both) = std::fs::read_to_string(&from).ok().and_then(|now| with_both(name, &earlier, &now)) {
                std::fs::write(&to, both)?;
            }
        }
    }
    let is_chapter = |name: &String| name.starts_with("chapters/");
    differ.extend(before.into_iter().filter(|name| !now.contains(name) && !is_text(name) && !is_chapter(name)));
    differ.sort();
    Ok(differ)
}

/// The files of a folder and of those in it, by their paths from it with `/`. Those whose name starts with a dot are of
/// programs: the versions, a recovery copy.
fn files_of(folder: &Path) -> std::io::Result<Vec<String>> {
    let (mut found, mut left) = (Vec::new(), vec![String::new()]);
    while let Some(inside) = left.pop() {
        for entry in std::fs::read_dir(folder.join(&inside))? {
            let entry = entry?;
            let last = entry.file_name().to_string_lossy().into_owned();
            let name = if inside.is_empty() { last.clone() } else { format!("{inside}/{last}") };
            let kind = entry.file_type()?;
            if last.starts_with('.') || kind.is_symlink() {
                continue;
            }
            if kind.is_dir() { &mut left } else { &mut found }.push(name);
        }
    }
    found.sort();
    Ok(found)
}

//! The answers to the calls about the files of a library: those a person drops, those entries have.
//!
//! What is done with a file is decided in `decker-session`. Here are the questions about paths and
//! the programs of the system that open a file, a folder or an address.

use std::path::{Path, PathBuf};

use base64::Engine as _;
use decker_session::{Added, OpenLibrary, Taking};

use super::answers::{done, said};
use super::messages::{ManagerCall, ManagerReply};
use super::{locked, Shared};
use crate::address;
use crate::host::{unknown, Host};
use crate::messages::{Reply, SessionId};

/// The folder beside a library for the files that come without a place of their own.
const PAPERS: &str = "papers";

/// What became of a file, for the window.
fn taken(result: Result<Added, String>) -> Reply {
    result.map_or_else(Reply::Failed, |Added { key, how, taken, identified }| {
        said(ManagerReply::PaperTaken { key, how, taken, identified })
    })
}

/// Attaches a file, and says it as [`taken`] does.
fn attached(open: &mut OpenLibrary, key: &str, file: &Path) -> Result<Added, String> {
    open.attach(key, file).map(|how| Added { key: key.to_string(), how, taken: None, identified: true })
}

impl Host {
    /// Asks an open library something it answers without a change.
    fn with_library(&self, session: SessionId, ask: impl FnOnce(&Shared) -> Reply) -> Reply {
        self.library_of(session).map_or_else(|| unknown(session), |library| ask(&library))
    }

    /// Answers a call about files.
    pub(super) fn files_answer(&self, call: ManagerCall) -> Reply {
        match call {
            ManagerCall::Dropped { paths } => dropped(&paths),
            ManagerCall::OpenPage { address } => done(address::open_page(&address)),
            ManagerCall::Files { session, key } => self.with_library(session, |library| {
                locked(library).files_of(&key).map_or_else(Reply::Failed, |files| said(ManagerReply::Files(files)))
            }),
            ManagerCall::OpenPaper { session, key } => self.with_library(session, |library| {
                let place = locked(library).pdf_of(&key);
                done(place.and_then(|place| address::open_file(&place)))
            }),
            ManagerCall::OpenAttached { session, key, path, folder } => self.with_library(session, |library| {
                let place = locked(library).attached_at(&key, &path);
                let open = if folder { address::show_file } else { address::open_file };
                done(place.and_then(|place| open(&place)))
            }),
            ManagerCall::FilePlan { session, keys, what } => self.with_library(session, |library| {
                let plan = locked(library).file_plan(&keys, what);
                plan.map_or_else(Reply::Failed, |plan| said(ManagerReply::FilePlan(plan)))
            }),
            other => self.files_change(other),
        }
    }

    /// Answers a call that gives a library a file, or a file another place.
    fn files_change(&self, call: ManagerCall) -> Reply {
        let in_folder = self.library_settings().file_rule().kept;
        match call {
            ManagerCall::TakePaper { session, path, group } => self
                .change_library_of(session, |open| taken(open.together(group, |open| open.take_pdf(Path::new(&path))))),
            ManagerCall::TakePaperData { session, name, data, group } => self.change_library_of(session, |open| {
                taken(
                    open.together(group, |open| given(open, &name, &data, in_folder, |open, file| open.take_pdf(file))),
                )
            }),
            ManagerCall::AttachFile { session, key, path, group } => self.change_library_of(session, |open| {
                taken(open.together(group, |open| attached(open, &key, Path::new(&path))))
            }),
            ManagerCall::AttachFileData { session, key, name, data, group } => {
                self.change_library_of(session, |open| {
                    let attach = |open: &mut OpenLibrary, file: &Path| attached(open, &key, file);
                    taken(open.together(group, |open| given(open, &name, &data, in_folder, attach)))
                })
            }
            ManagerCall::LocateFile { session, key, path, found } => {
                self.change_library_of(session, |open| done(open.locate(&key, &path, Path::new(&found))))
            }
            ManagerCall::FileAway { session, keys, what } => self.change_library_of(session, |open| {
                open.file_away(&keys, what).map_or_else(Reply::Failed, |filed| said(ManagerReply::Filed(filed)))
            }),
            _ => Reply::Failed("This call is not about a library.".to_string()),
        }
    }
}

/// What was dropped, with the PDF files of a folder in the place of the folder.
fn dropped(paths: &[String]) -> Reply {
    let (mut files, mut folders) = (Vec::new(), 0);
    for path in paths {
        let place = Path::new(path);
        if !place.is_dir() {
            files.push(path.clone());
            continue;
        }
        folders += 1;
        match OpenLibrary::pdfs_in(place) {
            Ok(found) => files.extend(found.iter().map(|file| file.display().to_string())),
            Err(why) => return Reply::Failed(why),
        }
    }
    said(ManagerReply::Dropped { files, folders })
}

/// Keeps a file that came as bytes beside the library, and does with it what `act` does with one of the
/// disk. It does not stay there when nothing came of it, or when the library has it elsewhere: `in_folder` says
/// that the person has a folder for their files.
fn given(
    open: &mut OpenLibrary,
    name: &str,
    data: &str,
    in_folder: bool,
    act: impl FnOnce(&mut OpenLibrary, &Path) -> Result<Added, String>,
) -> Result<Added, String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data)
        .map_err(|error| format!("Could not read the file: {error}"))?;
    // The last part of the name alone: a name cannot lead out of the folder.
    let name = Path::new(name).file_name().ok_or("The file has no name.")?;
    // With a folder of the person's for the files, `act` stores it there: until then it waits elsewhere.
    let folder = if in_folder {
        std::env::temp_dir().join(format!("decker-files-{}", std::process::id()))
    } else {
        open.path().parent().unwrap_or(Path::new(".")).join(PAPERS)
    };
    std::fs::create_dir_all(&folder).map_err(|error| decker_disk::not_saved(&folder, &error))?;
    let place = free_place(&folder, Path::new(name));
    std::fs::write(&place, &bytes).map_err(|error| decker_disk::not_saved(&place, &error))?;
    let made = act(open, &place);
    let stays = made.as_ref().is_ok_and(|added| {
        added.how != Taking::Same
            && open.files_of(&added.key).is_ok_and(|has| has.files.iter().any(|one| Path::new(&one.place) == place))
    });
    if !stays {
        let _ = std::fs::remove_file(&place);
        if in_folder {
            // Only when it is empty.
            let _ = std::fs::remove_dir(&folder);
        }
    }
    made
}

/// A place in a folder that no file has: the name itself, or with `-2`, `-3`.
fn free_place(folder: &Path, name: &Path) -> PathBuf {
    let stem = name.file_stem().unwrap_or_default().to_string_lossy();
    let ending = name.extension().map(|end| format!(".{}", end.to_string_lossy())).unwrap_or_default();
    let named = (2..).map(|rank| folder.join(format!("{stem}-{rank}{ending}")));
    let mut places = std::iter::once(folder.join(name)).chain(named);
    places.find(|place| !place.exists()).unwrap_or_else(|| folder.join(name))
}

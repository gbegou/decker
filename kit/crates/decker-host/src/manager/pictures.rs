//! The calls about a library of pictures: what its window shows and changes, a picture that a document sends to it,
//! pictures of it put in a document.
//!
//! What a library does with a picture is in `decker-session` (`picture_library.rs`, `manager/pictures.rs`). Here are the
//! small pictures of the list, and the way between the two programs: a document is open in decker Write or Stage, the
//! window of the library in decker Library. Pictures that go to a document are not sent as text, as entries are
//! (`Gift`): both programs are on this computer, so the one that has the document is given the path of the library
//! and reads the pictures itself.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use decker_doc::PictureInfo;
use decker_session::{
    Folder, FolderError, GivenPicture, KeptPicture, LibraryKind, LibraryPicture, OnClash, OpenLibrary,
};
use decker_text::Text;
use decker_typeset::{typeset_picture, Engine};

use super::answers::{done, said};
use super::errands::{Done, Errand};
use super::locked;
use super::messages::{ManagerCall, ManagerReply, TextsHere};
use crate::host::{unknown, Host};
use crate::messages::{OpenedKind, Reply, SessionId};

/// How many pixels the longer side of a small picture has: twice what the list shows, for a sharp screen.
const LONG_SIDE: f64 = 360.0;

/// How much a picture that is smaller than that is enlarged at most, in pixels for a point.
const MOST_PIXELS: f64 = 4.0;

/// How many small pictures are kept.
const KEPT: usize = 1000;

/// The small pictures already made, by the path of the file: when it was written, its length, and the PNG in base64
/// (`None` for a file that cannot be drawn).
#[derive(Default)]
pub(super) struct SmallPictures(HashMap<PathBuf, (Option<Stamp>, Option<String>)>);

/// When a file was written, and its length.
type Stamp = (SystemTime, u64);

/// The date and the length of a file; `None` when it is not there.
fn stamp(path: &Path) -> Option<Stamp> {
    let metadata = std::fs::metadata(path).ok()?;
    Some((metadata.modified().ok()?, metadata.len()))
}

/// Draws a picture file small, as a PNG in base64. Typst does it, which reads every kind a document can show, and runs
/// nothing an SVG may hold.
fn drawn_small(engine: &Engine, path: &Path) -> Option<String> {
    let ending = path.extension()?.to_string_lossy().into_owned();
    let page = typeset_picture(engine, &ending, std::fs::read(path).ok()?).ok()?;
    let (width, height) = page.page_size(0)?;
    let pixels = (LONG_SIDE / width.max(height).max(1.0)).min(MOST_PIXELS);
    // The number is small: no pixel is lost in the shorter type.
    #[allow(clippy::cast_possible_truncation)]
    page.png(0, pixels as f32).map(|png| STANDARD.encode(png))
}

/// What a document knows of one of its pictures, and the bytes of the file.
type Known = (PictureInfo, Result<Vec<u8>, FolderError>);

/// Reads that for a picture named `file`; `known` is what the title block says of it.
fn known(folder: &Folder, known: Option<&PictureInfo>, file: &str) -> Known {
    (known.cloned().unwrap_or_default(), folder.picture_bytes(file))
}

/// The answer once a picture was given to a library.
fn kept(done: Result<KeptPicture, String>) -> Reply {
    done.map_or_else(Reply::Failed, |kept| said(ManagerReply::PictureKept(kept)))
}

impl Host {
    /// Answers a call about a library of pictures.
    pub(super) fn pictures_answer(&self, call: ManagerCall) -> Reply {
        match call {
            ManagerCall::Pictures { session } => self.library_of(session).map_or_else(
                || unknown(session),
                |library| said(ManagerReply::Pictures(Box::new(locked(&library).pictures_view()))),
            ),
            ManagerCall::ChangePictures { session, change } => {
                self.change_library_of(session, |open| done(open.change_pictures(*change)))
            }
            ManagerCall::SmallPicture { session, file } => self.small_picture(session, &file),
            ManagerCall::KeepPicture { session, path, group } => {
                let path = PathBuf::from(path);
                match std::fs::read(&path) {
                    Ok(bytes) => {
                        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                        self.keep_picture(session, &name, &bytes, group)
                    }
                    Err(error) => Reply::Failed(decker_disk::not_opened(&path, &error)),
                }
            }
            ManagerCall::KeepPictureData { session, name, data, group } => match STANDARD.decode(data) {
                Ok(bytes) => self.keep_picture(session, &name, &bytes, group),
                Err(error) => Reply::Failed(format!("Could not read the picture: {error}")),
            },
            ManagerCall::SendPicture { session, file, texts, clash } => self.send_picture(session, file, &texts, clash),
            ManagerCall::PictureThere { session, file, caption } => self.picture_there(session, &file, &caption),
            ManagerCall::PicturesIn { session, place } => self.pictures_in(session, PathBuf::from(place)),
            _ => Reply::Failed("This call is not about a library.".to_string()),
        }
    }

    /// Puts a picture from elsewhere in an open library; those of one `group` are one step of undo.
    fn keep_picture(&self, session: SessionId, name: &str, bytes: &[u8], group: Option<u64>) -> Reply {
        self.change_library_of(session, |open| {
            let keep = |open: &mut OpenLibrary| open.keep_picture(name, bytes, LibraryPicture::default(), OnClash::Ask);
            kept(open.together(group, keep))
        })
    }

    /// A small picture for the list: made once for each version of the file.
    fn small_picture(&self, session: SessionId, file: &str) -> Reply {
        let Some(library) = self.library_of(session) else { return unknown(session) };
        let path = locked(&library).picture_path(file);
        let Some(path) = path else { return said(ManagerReply::SmallPicture(None)) };
        let now = stamp(&path);
        if let Some((then, small)) = locked(&self.libraries.small).0.get(&path) {
            if *then == now {
                return said(ManagerReply::SmallPicture(small.clone()));
            }
        }
        // Outside the locks: a photograph takes a moment.
        let small = drawn_small(&self.engine, &path);
        let mut made = locked(&self.libraries.small);
        if made.0.len() >= KEPT {
            made.0.clear();
        }
        made.0.insert(path, (now, small.clone()));
        said(ManagerReply::SmallPicture(small))
    }

    /// What an open document or presentation knows of one of its pictures, and the bytes of the file.
    fn known_picture(&self, session: SessionId, file: &str) -> Option<Known> {
        let (here, there) = (file.to_string(), file.to_string());
        self.on_document(session, move |open| (known(open.folder(), open.document().meta.picture(&here), &here), None))
            .or_else(|| {
                self.on_presentation(session, move |open| {
                    (known(open.folder(), open.presentation().meta.picture(&there), &there), false)
                })
            })
    }

    /// What the person's library says of a picture of an open document. A library that cannot be read says nothing:
    /// nobody asked for it here, and its own window tells why.
    fn picture_there(&self, session: SessionId, file: &str, caption: &Text) -> Reply {
        // The windows of the document are told when the library changes, and ask again.
        locked(&self.libraries.asked).insert(session);
        self.watch_libraries();
        let find = || {
            let library =
                OpenLibrary::open(&self.library_settings().library(LibraryKind::Pictures)?, LibraryKind::Pictures);
            let (info, bytes) = self.known_picture(session, file)?;
            // A picture of which nothing is known has no name in what is known of it either.
            let info = PictureInfo { file: file.to_string(), ..info }.captioned(caption);
            library.ok()?.picture_there(&info, &bytes.ok()?)
        };
        said(ManagerReply::PictureThere(find()))
    }

    /// The pictures of an open library that the document at a path has copies of.
    fn pictures_in(&self, session: SessionId, place: PathBuf) -> Reply {
        let Some(library) = self.library_of(session) else { return unknown(session) };
        let files = match self.send_out(Errand::Used(LibraryKind::Pictures, place)) {
            Done::Names(files) => files.into_iter().map(PathBuf::from).collect::<Vec<_>>(),
            Done::Failed(why) => return Reply::Failed(why),
            _ => Vec::new(),
        };
        said(ManagerReply::Names(locked(&library).pictures_among(&files)))
    }

    /// Copies a picture of an open document or presentation into the person's own library, with what is known of it.
    fn send_picture(&self, session: SessionId, file: String, texts: &TextsHere, clash: OnClash) -> Reply {
        let Some(path) = self.library_settings().library(LibraryKind::Pictures) else {
            return said(ManagerReply::NoLibrary);
        };
        let (info, bytes) = match self.known_picture(session, &file) {
            Some((info, Ok(bytes))) => (info, bytes),
            Some((_, Err(error))) => return Reply::Failed(error.to_string()),
            None => return unknown(session),
        };
        let known = LibraryPicture::of(&info.captioned(&texts.caption), &texts.alt);
        // Opened for this alone: the windows that show it, here or in decker Library, see that the file changed.
        let library = OpenLibrary::open(&path, LibraryKind::Pictures);
        kept(library.and_then(|mut open| open.keep_picture(&file, &bytes, known, clash)))
    }

    /// Puts pictures of the library at a path in an open document or presentation.
    pub(super) fn give_pictures(&self, session: SessionId, kind: OpenedKind, library: &str, files: &[String]) -> Done {
        let library = OpenLibrary::open(Path::new(library), LibraryKind::Pictures);
        let given: Vec<GivenPicture> = match library.and_then(|open| open.given_pictures(files)) {
            Ok(given) => given,
            Err(why) => return Done::Failed(why),
        };
        let done = if kind == OpenedKind::Presentation {
            let engine = std::sync::Arc::clone(&self.engine);
            self.on_presentation(session, move |open| {
                let done = open.insert_library_pictures(&engine, given);
                let changed = done.is_ok();
                (done, changed)
            })
        } else {
            self.on_document(session, move |open| match open.insert_library_pictures(given) {
                Ok((done, credited)) => (Ok(credited), Some(done)),
                Err(why) => (Err(why), None),
            })
        };
        match done {
            Some(Ok(credited)) => Done::Given { clashes: Vec::new(), renamed: Vec::new(), credited },
            Some(Err(why)) => Done::Failed(why),
            None => Done::NotHere,
        }
    }
}

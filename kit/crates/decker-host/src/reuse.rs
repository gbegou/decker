//! Slides and layouts taken from another presentation, and the files of layouts (`.dkl`).
//!
//! The other presentation is only read. It is opened here for the time of the call, from a
//! private copy when it is a file, so that a talk open in another window can be taken from;
//! a PowerPoint file is first read as a presentation. What is brought, and how, is in
//! `decker-session` (`slides/reuse.rs`).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use decker_container::{Area, Home, Kind, Working};
use decker_session::{create_with_layouts, Carried, OpenPresentation, ReuseError};

use crate::files::Failure;
use crate::host::Host;
use crate::messages::{Call, Reply, SessionId};

/// Another presentation, only read, for as long as this value: what slides and layouts are taken from.
pub struct OtherPresentation {
    /// What it holds.
    pub open: OpenPresentation,
    /// The private copy of its file, removed when this is dropped; `None` for a folder.
    _copy: Option<Working>,
}

impl OtherPresentation {
    /// Reads another presentation: a file, a folder, or a PowerPoint file. A file is read from a
    /// private copy in `area`.
    ///
    /// # Errors
    ///
    /// A sentence: it cannot be read, or is not a presentation.
    pub fn read(area: &Area, path: &Path) -> Result<OtherPresentation, String> {
        if decker_convert::SourceFormat::of(path).is_some_and(decker_convert::SourceFormat::is_presentation) {
            return OtherPresentation::powerpoint(area, path);
        }
        let copy = match Home::of(path) {
            Home::File { kind: Kind::Document, .. } => {
                return Err(format!("{} is a document, not a presentation.", path.display()));
            }
            Home::File { path, .. } => Some(Working::view(area, &path).map_err(|error| error.to_string())?),
            Home::Folder(_) => None,
        };
        let folder = copy.as_ref().map_or(path, Working::folder);
        let (open, _) = OpenPresentation::open(folder, "").map_err(|error| error.to_string())?;
        Ok(OtherPresentation { open, _copy: copy })
    }

    /// Reads a PowerPoint file through a presentation file made of it for the time of the
    /// reading.
    fn powerpoint(area: &Area, path: &Path) -> Result<OtherPresentation, String> {
        /// Tells the files made by one run apart.
        static MADE: AtomicU32 = AtomicU32::new(0);
        let number = MADE.fetch_add(1, Ordering::Relaxed);
        let name = format!("decker-{}-{number}.{}", std::process::id(), Kind::Presentation.extension());
        let made: PathBuf = std::env::temp_dir().join(name);
        let read = |folder: &Path| decker_convert::import_presentation(path, folder, false).map(|_| ()).map_err(said);
        let done = Working::create(area, &made, Kind::Presentation, read);
        let other = match done {
            Ok(()) => OtherPresentation::read(area, &made),
            Err(Failure::Said(why)) => Err(why),
            Err(Failure::NeedsKey) => Err(path.display().to_string()),
        };
        // Nothing to do about a failure: it is a file of the system's temporary folder.
        let _ = std::fs::remove_file(&made);
        other
    }
}

/// A failure as its sentence.
fn said(error: impl std::fmt::Display) -> Failure {
    Failure::Said(error.to_string())
}

/// The reply that says what was brought, and whether something was.
fn brought(done: Result<Carried, ReuseError>) -> (Reply, bool) {
    match done {
        Ok(carried) => (Reply::SlidesBrought(carried), true),
        Err(error) => (Reply::Failed(error.to_string()), false),
    }
}

impl Host {
    /// Answers the calls about slides and layouts of another presentation, a version of this
    /// one included. Any other call is
    /// given back (`Err`), for the rest of the host to answer.
    pub(crate) fn reuse_call(&self, call: Call) -> Result<Reply, Call> {
        let reply = match call {
            Call::SlidesOverview { path, width } => {
                let engine = Arc::clone(&self.engine);
                let overview =
                    |mut other: OtherPresentation| Reply::SlidesOverview(Box::new(other.open.overview(&engine)));
                self.for_width(self.with_other(&path, overview), width)
            }
            Call::SlidesBring { session, path, slides, formatting } => self.with_other(&path, |other| {
                self.change_slides(session, move |open| brought(open.bring_slides(&other.open, &slides, formatting)))
            }),
            Call::CompareSlides { session, version, later, width } => {
                self.for_width(self.compare_slides(session, &version, later.as_ref()), width)
            }
            Call::LayoutPictures { session, words, width } => {
                // Only the copy is made on the presentation's thread.
                let samples = self.ask_slides_later(session, move |open| open.layout_samples(&words));
                match samples.and_then(|answer| answer.recv().ok()) {
                    Some(samples) => self.for_width(Reply::LayoutPictures(samples.pictures(&self.engine)), width),
                    None => Reply::Failed("The presentation was closed.".to_string()),
                }
            }
            Call::SlidesPictureSize { session, source } => {
                let engine = Arc::clone(&self.engine);
                self.ask_slides(session, Box::new(move |open| Reply::PictureSize(open.picture_size(&engine, &source))))
            }
            Call::LayoutsApply { session, path } => self.with_other(&path, |other| {
                self.change_slides(session, move |open| brought(open.apply_layouts(&other.open)))
            }),
            Call::LayoutsSave { session, path } => self.save_layouts(session, Path::new(&path)),
            Call::CreateWithLayouts { path, title, layouts, locale } => {
                self.with_other(&layouts, |other| self.create_from(&path, &title, &locale, &other.open))
            }
            other => return Err(other),
        };
        Ok(reply)
    }

    /// Runs `work` on an open presentation and another, read for the time of it, in the
    /// presentation's own thread. `work` says whether it changed something.
    ///
    /// # Errors
    ///
    /// A sentence: the other cannot be read, or the presentation was closed.
    pub fn on_presentation_and<T: Send + 'static>(
        &self,
        session: SessionId,
        path: &Path,
        work: impl FnOnce(&mut OpenPresentation, &OpenPresentation) -> (T, bool) + Send + 'static,
    ) -> Result<T, String> {
        let other = self.other(path)?;
        self.on_presentation(session, move |open| work(open, &other.open))
            .ok_or_else(|| "The presentation was closed.".to_string())
    }

    /// Reads another presentation and answers with it, or says why it cannot be read.
    fn with_other(&self, path: &str, answer: impl FnOnce(OtherPresentation) -> Reply) -> Reply {
        match self.other(Path::new(path)) {
            Ok(other) => answer(other),
            Err(why) => Reply::Failed(why),
        }
    }

    /// Reads another presentation, in the area of this host.
    fn other(&self, path: &Path) -> Result<OtherPresentation, String> {
        OtherPresentation::read(&self.area, path)
    }

    /// Makes a new presentation, a file or a folder, with the layouts of another.
    fn create_from(&self, path: &str, title: &str, locale: &str, other: &OpenPresentation) -> Reply {
        if Home::of(Path::new(path)).is_file() {
            return self.make_file(path, Kind::Presentation, |folder| {
                create_with_layouts(folder, title, locale, other).map_err(said)
            });
        }
        match create_with_layouts(Path::new(path), title, locale, other) {
            Ok(()) => Reply::Done,
            Err(error) => Reply::Failed(error.to_string()),
        }
    }

    /// Writes the layouts of an open presentation as a file. One that is there is replaced
    /// when it is a file of layouts (the person confirmed it in the dialog), and only once the
    /// new one is whole; any other file is left.
    fn save_layouts(&self, session: SessionId, path: &Path) -> Reply {
        let replaces = match decker_container::peek(path) {
            Ok(kind) => kind == Kind::Layouts,
            Err(_) => false,
        };
        let target = if replaces {
            path.with_extension(format!("new.{}", Kind::Layouts.extension()))
        } else {
            path.to_path_buf()
        };
        let saved = self.make_file(&target.display().to_string(), Kind::Layouts, |folder| {
            let folder = folder.to_path_buf();
            let written = self.ask_slides(
                session,
                Box::new(move |open| match open.save_layouts(&folder) {
                    Ok(()) => Reply::Done,
                    Err(error) => Reply::Failed(error.to_string()),
                }),
            );
            match written {
                Reply::Failed(why) => Err(Failure::Said(why)),
                _ => Ok(()),
            }
        });
        if !replaces || !matches!(saved, Reply::Done) {
            return saved;
        }
        match std::fs::rename(&target, path) {
            Ok(()) => Reply::Done,
            Err(error) => Reply::Failed(decker_disk::not_saved(path, &error)),
        }
    }
}

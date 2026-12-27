//! What a person is told when the system refuses a file.
//!
//! The system says "No such file or directory (os error 2)". A person needs to know which file,
//! why in plain words, and what to do (rule 8 of `docs/dev/wording.md`). This crate is the only
//! place that turns one into the other; every error of decker that holds an
//! [`std::io::Error`] uses it for its message.
//!
//! - [`refused`] is a message that stands after "Could not open the document." or alone.
//! - [`not_saved`] and [`not_opened`] also say what could not be done.
//! - [`why`] is only the reason, for a sentence of the caller.
//!
//! [`portable`] keeps some refusals from happening: it gives a new file a name every system takes.
//!
//! [`gits`] says what of git's own files a document from anybody may bring.
//!
//! The words of the system are not lost: each of them writes them to the log, which
//! "Copy diagnostics" shows.

mod cause;
pub mod gits;
mod names;

pub use names::portable;

use std::io::Error;
use std::path::Path;

pub use cause::read_only;
use cause::Cause;

/// What is said when the system refused a file, whatever was being done with it.
///
/// ```
/// use std::io::{Error, ErrorKind};
///
/// let full = Error::from(ErrorKind::StorageFull);
/// assert_eq!(
///     decker_disk::refused("/home/ana/paper.dkw", &full),
///     "The disk has no room left for “paper.dkw”. Free some space, then try again."
/// );
/// ```
pub fn refused(path: impl AsRef<Path>, error: &Error) -> String {
    let path = path.as_ref();
    keep(path, error);
    let cause = Cause::of(error);
    format!("{} {}", cause.sentence(path), cause.advice())
}

/// What is said when a file could not be written.
///
/// ```
/// use std::io::{Error, ErrorKind};
///
/// let there = Error::from(ErrorKind::ReadOnlyFilesystem);
/// assert_eq!(
///     decker_disk::not_saved("/media/usb/paper.pdf", &there),
///     "Could not save “paper.pdf”: the disk is read-only. Choose another folder."
/// );
/// ```
pub fn not_saved(path: impl AsRef<Path>, error: &Error) -> String {
    let path = path.as_ref();
    keep(path, error);
    let cause = Cause::of(error);
    if matches!(cause, Cause::Missing) {
        // The file is being made: what is missing is where it goes.
        return format!("Could not save “{}”: its folder was not found. Choose another folder.", cause::name(path));
    }
    format!("Could not save “{}”: {}. {}", cause::name(path), cause.clause(), cause.advice())
}

/// What is said when a file could not be read.
///
/// ```
/// use std::io::{Error, ErrorKind};
///
/// let gone = Error::from(ErrorKind::NotFound);
/// assert_eq!(
///     decker_disk::not_opened("/home/ana/talk.pdf", &gone),
///     "Could not open “talk.pdf”: the file was not found. Check that it was not moved, renamed or deleted."
/// );
/// ```
pub fn not_opened(path: impl AsRef<Path>, error: &Error) -> String {
    let path = path.as_ref();
    keep(path, error);
    let cause = Cause::of(error);
    format!("Could not open “{}”: {}. {}", cause::name(path), cause.clause(), cause.advice())
}

/// Only the reason, to end a sentence that says the rest: "the disk is full".
///
/// ```
/// use std::io::{Error, ErrorKind};
///
/// let gone = Error::from(ErrorKind::NotFound);
/// assert_eq!(decker_disk::why("figures/tank.png", &gone), "the file was not found");
/// ```
pub fn why(path: impl AsRef<Path>, error: &Error) -> String {
    keep(path.as_ref(), error);
    Cause::of(error).clause().to_string()
}

/// Writes what the system said to the log, for the diagnostics.
fn keep(path: &Path, error: &Error) {
    log::warn!("the system refused {}: {error} ({:?})", path.display(), error.kind());
}

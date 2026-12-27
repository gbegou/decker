//! A document or a presentation as one file.
//!
//! A `.dkw` file (decker Write) or a `.dks` file (decker Stage) is a **zip archive of the
//! folder** a document is: `document.md` or `presentation.toml`, the pictures, the
//! bibliography, the notations, the fonts, the macros, the drawings, and the versions kept
//! with git. The first entry names the kind and the format, so a file is recognized
//! without unpacking it (`kind.rs`, `zipped.rs`).
//!
//! The session never knows. It works on a folder; this crate is the thin layer around it:
//!
//! | what | where |
//! |---|---|
//! | what a path names: a folder or a file | [`Home`] |
//! | a file that is open: unpacked in a working folder, locked, packed again on save | [`Working`] |
//! | where the working folders are, and their cleaning | [`Area`] |
//! | where the unsaved work of a document that is a folder is kept, away from the folder | [`KeptWork`] |
//! | that a document that is a folder has one window, like a file | [`OnlyWindow`] |
//! | where each document was left, on this computer | [`LeftPlaces`] |
//! | what is whole in a damaged file, as a new file | [`recover()`] |
//! | the zip itself | [`pack`], [`unpack`], [`peek`] |
//!
//! The host, the command line and the Python package use the same few calls, so a path that
//! names a file works everywhere a path that names a folder does.
//!
//! ```
//! use decker_container::{Area, Home, Kind, Working};
//!
//! let home = tempfile::tempdir()?;
//! let area = Area::at(&home.path().join("open"));
//! let file = home.path().join("Thèse.dkw");
//!
//! // A new file is made from a folder.
//! Working::create(&area, &file, Kind::Document, |folder| -> Result<(), decker_container::ContainerError> {
//!     std::fs::write(folder.join("document.md"), "Words.\n").map_err(|error| decker_container::ContainerError::Io {
//!         path: folder.display().to_string(),
//!         source: error,
//!     })
//! })?;
//! assert!(Home::of(&file).is_file());
//!
//! // Opening unpacks it; saving packs it again; finishing removes the working folder.
//! let mut open = Working::open(&area, &file)?;
//! std::fs::write(open.folder().join("document.md"), "Other words.\n")?;
//! open.save()?;
//! assert_eq!(open.finish(), decker_container::Finished::Removed);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod area;
mod copy;
mod earlier;
mod error;
mod full_path;
mod gits;
mod home;
mod kept;
mod kind;
mod left_at;
mod listing;
mod lock;
mod mark;
mod note;
mod one_window;
mod recover;
mod scratch;
mod settled;
mod stamp;
mod waiting;
mod working;
mod zipped;

#[cfg(test)]
mod tests_faults;

pub use area::Area;
pub use copy::{copy_folder, make_folder_of};
pub use error::ContainerError;
pub use full_path::{existing_path, full_path, future_path};
pub use home::Home;
pub use kept::{KeptPlace, KeptWork};
pub use kind::{Kind, DOCUMENT_EXTENSION, FORMAT, LAYOUTS_EXTENSION, PRESENTATION_EXTENSION};
pub use left_at::LeftPlaces;
pub use listing::CopiedText;
pub use one_window::OnlyWindow;
pub use recover::{recover, recovered_name, Recovered};
pub use scratch::Scratch;
pub use settled::SETTLED;
pub use stamp::bytes_stamp;
pub use waiting::Waiting;
pub use working::{Finished, Saved, Working};
pub use zipped::{pack, pack_with, peek, unpack};

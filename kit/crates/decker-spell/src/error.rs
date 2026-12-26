//! What can go wrong in this crate. Each message is shown to the person as it is: it says what
//! could not be done, and what to do about it when there is something to do.

use std::path::PathBuf;

/// A failure to load a dictionary or to keep a word list.
#[derive(Debug, thiserror::Error)]
pub enum SpellError {
    /// A file could not be read.
    #[error("{}", decker_disk::not_opened(.path, .source))]
    Read {
        /// The file.
        path: PathBuf,
        /// What the system said.
        source: std::io::Error,
    },
    /// A file could not be written.
    #[error("{}", decker_disk::not_saved(.path, .source))]
    Write {
        /// The file.
        path: PathBuf,
        /// What the system said.
        source: std::io::Error,
    },
    /// The words of the person cannot be kept: this computer has no settings folder.
    #[error("Could not save the word: decker has no settings folder on this computer.")]
    NoFolder,
    /// The files are not a Hunspell dictionary.
    #[error("{origin} is not a valid dictionary: {reason}")]
    Dictionary {
        /// Where the dictionary came from.
        origin: String,
        /// What the reader said.
        reason: String,
    },
}

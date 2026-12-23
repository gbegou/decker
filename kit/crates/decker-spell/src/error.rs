//! What can go wrong in this crate.

use std::path::PathBuf;

/// A failure to load a dictionary or to keep a word list.
#[derive(Debug, thiserror::Error)]
pub enum SpellError {
    /// A file could not be read.
    #[error("Could not read {}: {reason}", path.display())]
    Read {
        /// The file.
        path: PathBuf,
        /// What the system said.
        reason: String,
    },
    /// A file could not be written.
    #[error("Could not write {}: {reason}", path.display())]
    Write {
        /// The file.
        path: PathBuf,
        /// What the system said.
        reason: String,
    },
    /// The files are not a Hunspell dictionary.
    #[error("{origin} is not a valid dictionary: {reason}")]
    Dictionary {
        /// Where the dictionary came from.
        origin: String,
        /// What the reader said.
        reason: String,
    },
}

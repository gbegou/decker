//! Why a file could not be opened, saved or made.

/// What went wrong with a decker file. Each message names the file and says what to do.
#[derive(Debug, thiserror::Error)]
pub enum ContainerError {
    /// The system refused: the file or the folder is not there, the disk is full, the
    /// person has no right to it.
    #[error("{path}: {source}")]
    Io {
        /// The file or folder.
        path: String,
        /// What the system said.
        source: std::io::Error,
    },
    /// The file is not a decker file: it is not an archive, or its first entry does not
    /// say it is one.
    #[error("{path}: this is not a decker document or presentation")]
    NotDecker {
        /// The file.
        path: String,
    },
    /// The file was written by a newer decker than this one.
    #[error("{path}: this file was saved by a newer decker (format {found}); update decker to open it")]
    TooNew {
        /// The file.
        path: String,
        /// The format number it carries.
        found: u32,
    },
    /// The archive is damaged: an entry cannot be read, or has a name that leads out of the
    /// folder.
    #[error("{path}: the file is damaged ({why})")]
    Damaged {
        /// The file.
        path: String,
        /// What is wrong, in a few words.
        why: String,
    },
    /// The file is open in another window of decker already: opening it twice would lose
    /// the work of one of them.
    #[error("{path}: this file is already open in another window of decker")]
    Busy {
        /// The file.
        path: String,
    },
    /// Someone else changed the file since it was opened here (a synchronised folder
    /// brought a newer copy, a co-author saved over it): saving would erase their work.
    #[error("{path}: this file was changed by someone else since you opened it")]
    Changed {
        /// The file.
        path: String,
    },
    /// A new file was asked for where there is something already.
    #[error("{path}: there is already something here")]
    Taken {
        /// The file.
        path: String,
    },
    /// A document was to be saved inside itself.
    #[error("{path}: a document cannot be saved inside itself")]
    Inside {
        /// The place.
        path: String,
    },
    /// A file opened only to look at (to typeset it, to present it) cannot be saved.
    #[error("{path}: this file was opened to look at, not to change")]
    ReadOnly {
        /// The file.
        path: String,
    },
}

impl ContainerError {
    /// An error of the system about a path: what a caller that makes a file's content makes
    /// of its own failures.
    pub fn io(path: &std::path::Path, source: std::io::Error) -> ContainerError {
        ContainerError::Io { path: path.display().to_string(), source }
    }

    /// An error of the zip library about a file: a damaged archive.
    pub(crate) fn zip(path: &std::path::Path, source: &zip::result::ZipError) -> ContainerError {
        match source {
            zip::result::ZipError::Io(error) => ContainerError::Io {
                path: path.display().to_string(),
                source: std::io::Error::new(error.kind(), error.to_string()),
            },
            zip::result::ZipError::InvalidArchive(_) | zip::result::ZipError::UnsupportedArchive(_) => {
                ContainerError::NotDecker { path: path.display().to_string() }
            }
            other => ContainerError::Damaged { path: path.display().to_string(), why: other.to_string() },
        }
    }
}

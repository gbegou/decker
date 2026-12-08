//! Versions of a document, kept with git inside its folder.
//!
//! A person *saves a version* of their document, with a note saying what it is ("sent
//! to the co-authors"). Later they list the versions, look at one, compare it with the
//! document as it is now, or bring one back.
//!
//! Underneath, the folder of the document is an ordinary **git** repository, and a
//! version is a commit: git on the command line and any git host work on it too. git
//! is used as a library built into decker ([`git2`], which wraps libgit2); no git
//! program is needed on the machine. The words of git do not leave this crate: the
//! rest of decker speaks of *versions*.
//!
//! | here | in git |
//! |------|--------|
//! | [`Versions::start`] | `git init` |
//! | [`Versions::save`] | `git add -A` and `git commit` |
//! | [`Versions::list`] | `git log` |
//! | [`Versions::file_at`] | `git show <commit>:<file>` |
//! | [`Versions::restore`] | `git checkout <commit> -- .` |
//!
//! ```
//! use decker_history::{Signer, Versions};
//!
//! let folder = tempfile::tempdir()?;
//! std::fs::write(folder.path().join("document.md"), "First words.\n")?;
//!
//! let versions = Versions::start(folder.path())?;
//! let ana = Signer { name: "Ana".into(), email: String::new() };
//! let first = versions.save("First draft", &ana)?.expect("there was something to save");
//!
//! std::fs::write(folder.path().join("document.md"), "Other words.\n")?;
//! assert_eq!(versions.file_at(&first.id, "document.md")?.as_deref(), Some(&b"First words.\n"[..]));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! *Sharing with other people and receiving their changes are not built yet (stage 6
//! of the rebuild, see `docs/dev/progress.md`).*

mod versions;

pub use versions::{kept_elsewhere, HistoryError, Signer, Version, VersionId, Versions};

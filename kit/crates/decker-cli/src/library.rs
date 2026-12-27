//! `decker bibliography` and `decker notations`: a library in a window of decker Library.
//!
//! The command starts the app and ends. When decker Library runs already, it is asked to show the
//! file, and no second one starts.

use std::path::{Path, PathBuf};

use decker_host::Shown;
use decker_mcp::link::neighbors;
use decker_mode::App;
use decker_session::LibraryKind;

/// The arguments of `decker bibliography`; those of `decker notations`, which does more, are in
/// `notations.rs`.
#[derive(clap::Args)]
pub struct Arguments {
    /// File to open [default: your library]
    pub file: Option<PathBuf>,
}

/// Starts decker Library on a file. When it runs already, its window comes to the front.
///
/// # Errors
///
/// A sentence when there is no such file, when this program was built without its windows, or when
/// decker Library fails as it starts.
pub fn run(kind: LibraryKind, file: Option<&Path>, has_apps: bool) -> Result<(), String> {
    if !has_apps {
        return Err(App::Library.not_in_this_version());
    }
    let path = match file {
        Some(file) => Some(decker_session::existing_path(file).map_err(|error| decker_disk::not_opened(file, &error))?),
        None => None,
    };
    neighbors::start_from_terminal(&Shown { kind, path, from: None })
}

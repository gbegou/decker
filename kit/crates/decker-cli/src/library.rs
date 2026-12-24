//! `decker bibliography` and `decker notations`: a library in a window of decker Library.

use std::path::PathBuf;

use decker_host::Shown;
use decker_mcp::link::neighbors;
use decker_session::LibraryKind;

/// The arguments of both commands.
#[derive(clap::Args)]
pub struct Arguments {
    /// File to open [default: your library]
    file: Option<PathBuf>,
}

/// Starts decker Library on a file. When it runs already, its window comes to the front.
///
/// # Errors
///
/// A sentence when there is no such file or decker Library is not installed.
pub fn run(kind: LibraryKind, arguments: &Arguments) -> Result<(), String> {
    let path = match &arguments.file {
        Some(file) => Some(decker_session::existing_path(file).map_err(|error| decker_disk::not_opened(file, &error))?),
        None => None,
    };
    neighbors::start(&Shown { kind, path, from: None })
}

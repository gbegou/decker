//! `decker bibliography` and `decker notations`: a library in a window of decker Library.

use std::path::PathBuf;

use decker_host::Shown;
use decker_mcp::link::neighbors;
use decker_mode::App;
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
/// A sentence when there is no such file, or when this program was built without its windows. That
/// is said here: decker Library is left to itself once it is started, and what it would say is lost.
pub fn run(kind: LibraryKind, arguments: &Arguments, has_apps: bool) -> Result<(), String> {
    if !has_apps {
        return Err(App::Library.not_in_this_version());
    }
    let path = match &arguments.file {
        Some(file) => Some(decker_session::existing_path(file).map_err(|error| decker_disk::not_opened(file, &error))?),
        None => None,
    };
    neighbors::start(&Shown { kind, path, from: None })
}

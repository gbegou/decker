//! `decker bibliography` and `decker notations`: a library in a window of decker Library.

use std::path::PathBuf;

use decker_host::Shown;
use decker_mcp::link::neighbors;
use decker_session::MasterKind;

/// The arguments of both commands.
#[derive(clap::Args)]
pub struct Arguments {
    /// The file to open; your own library when left out.
    file: Option<PathBuf>,
}

/// Starts decker Library on a file. When it runs already, its window comes to the front.
///
/// # Errors
///
/// A sentence when there is no such file or decker Library is not installed.
pub fn run(kind: MasterKind, arguments: &Arguments) -> Result<(), String> {
    let path = match &arguments.file {
        Some(file) => Some(file.canonicalize().map_err(|error| format!("{}: {error}", file.display()))?),
        None => None,
    };
    neighbors::start(&Shown { kind, path, from: None })
}

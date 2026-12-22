//! `decker mcp`: the tools of decker for assistants, over the Model Context Protocol.
//!
//! The program that runs the assistant starts this command and talks to it on its standard
//! input and output (`docs/manual/src/assistant.md` says how to tell each program). Only messages of
//! the protocol go to standard output; what is meant for a person goes to standard error.
//! The work is in the crate `decker-mcp`.

use std::path::PathBuf;

use decker_host::Host;
use decker_mcp::consent::Permission;
use decker_mcp::{access, Setup};

/// The arguments of `decker mcp`.
#[derive(clap::Args)]
pub struct Arguments {
    /// A folder whose documents the assistant may work on without asking; may be given
    /// several times. Without it, the folder the command is started in.
    #[arg(long, value_name = "FOLDER")]
    root: Vec<PathBuf>,
    /// What the assistant may do without asking: `export` (write PDF, Word… files),
    /// `macros` (run your macros, which can do anything on this computer), `files` (touch
    /// files outside the folders); several are separated by commas.
    #[arg(long, value_name = "WHAT", value_delimiter = ',', value_parser = permission)]
    allow: Vec<Permission>,
    /// Shows every edit of a document as a change to accept or refuse, instead of making it.
    #[arg(long)]
    propose: bool,
}

/// Reads one word of `--allow`.
fn permission(word: &str) -> Result<Permission, String> {
    Permission::of(word).ok_or_else(|| "it is one of export, macros, files".to_string())
}

/// Runs the command: serves until standard input is closed.
pub fn run(arguments: &Arguments) -> Result<(), String> {
    let mut roots = Vec::new();
    for root in &arguments.root {
        let full = root.canonicalize().map_err(|error| format!("{}: {error}", root.display()))?;
        if !full.is_dir() {
            return Err(format!("{} is not a folder", root.display()));
        }
        roots.push(full);
    }
    if arguments.root.is_empty() {
        roots.extend(access::usual_root());
    }
    let setup = Setup { roots, allowed: arguments.allow.iter().copied().collect(), propose: arguments.propose };
    // No window listens: what the sessions push is dropped.
    let host = Host::new(|_| {});
    decker_mcp::serve(std::io::stdin().lock(), std::io::stdout(), host, setup).map_err(|error| error.to_string())
}

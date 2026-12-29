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
    /// Folder the assistant can work in without asking. Repeat it for several [default: the current folder]
    #[arg(long, value_name = "FOLDER")]
    root: Vec<PathBuf>,
    /// What the assistant can do without asking, separated by commas: `export` (write PDF, Word
    /// and other files), `macros` (run your macros, which can do anything on this computer),
    /// `files` (use files outside the folders), `share` (send documents to your co-authors)
    #[arg(long, value_name = "WHAT", value_delimiter = ',', value_parser = permission)]
    allow: Vec<Permission>,
    /// Show every edit as a proposal to accept or reject, instead of making it
    #[arg(long)]
    propose: bool,
}

/// Reads one word of `--allow`.
fn permission(word: &str) -> Result<Permission, String> {
    Permission::of(word).ok_or_else(|| "use export, macros, files or share".to_string())
}

/// Runs the command: serves until standard input is closed.
pub fn run(arguments: &Arguments) -> Result<(), String> {
    let mut roots = Vec::new();
    for root in &arguments.root {
        let full = decker_session::existing_path(root).map_err(|error| decker_disk::not_opened(root, &error))?;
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
    let host = Host::new(|_| {}).typesetting_first_elsewhere();
    decker_mcp::serve(std::io::stdin().lock(), std::io::stdout(), host, setup).map_err(|error| error.to_string())
}

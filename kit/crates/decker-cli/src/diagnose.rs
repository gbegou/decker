//! `decker diagnose`: what to send when something went wrong, without opening an app.
//!
//! The text is the one of "Copy diagnostics" in the apps (`decker_host::diagnosis`): it holds no
//! text of a document. A document given is opened as a private copy, typeset once, and
//! described by numbers.

use std::path::{Path, PathBuf};

use decker_host::diagnosis;

/// The arguments of `decker diagnose`.
#[derive(clap::Args)]
pub struct Arguments {
    /// Document or presentation with the problem, if any
    document: Option<PathBuf>,
    /// Write to a file instead of the screen: `.zip` to include the logs and crash reports, or `.txt` for the text only
    #[arg(short, long)]
    output: Option<PathBuf>,
}

/// Runs the command.
pub fn run(arguments: &Arguments) -> Result<(), String> {
    if let Some(document) = arguments.document.as_ref().filter(|document| !document.exists()) {
        return Err(format!("Could not find {}", document.display()));
    }
    let text = diagnosis::diagnose(arguments.document.as_deref())?;
    match &arguments.output {
        Some(file) => {
            let folder = file.parent().unwrap_or(Path::new(""));
            std::fs::create_dir_all(folder).map_err(|error| decker_disk::not_saved(file, &error))?;
            diagnosis::save_file(file, &text)?;
            println!("{}", file.display());
        }
        None => println!("{text}"),
    }
    Ok(())
}

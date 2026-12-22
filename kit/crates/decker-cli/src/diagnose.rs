//! `decker diagnose`: what to send when something went wrong, without opening an app.
//!
//! The text is the one of "Copy diagnostics" in the apps (`decker_host::diagnosis`): it holds no
//! text of a document. A document given is opened as a private copy, typeset once, and
//! described by numbers.

use std::path::PathBuf;

use decker_host::diagnosis;

/// The arguments of `decker diagnose`.
#[derive(clap::Args)]
pub struct Arguments {
    /// The document or the presentation the problem is with, if it is with one.
    document: Option<PathBuf>,
    /// Writes a file instead of printing: a `.zip` that holds the logs and the reports of
    /// failures too, or a `.txt` for the text alone.
    #[arg(short, long)]
    output: Option<PathBuf>,
}

/// Runs the command.
pub fn run(arguments: &Arguments) -> Result<(), String> {
    if let Some(document) = arguments.document.as_ref().filter(|document| !document.exists()) {
        return Err(format!("there is no file or folder {}", document.display()));
    }
    let text = diagnosis::diagnose(arguments.document.as_deref())?;
    match &arguments.output {
        Some(file) => {
            diagnosis::save_file(file, &text)?;
            println!("{}", file.display());
        }
        None => println!("{text}"),
    }
    Ok(())
}

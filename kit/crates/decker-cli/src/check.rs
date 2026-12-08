//! `decker check`: what is wrong with a document.

use std::path::PathBuf;

use decker_session::OpenDocument;
use decker_typeset::Engine;

use crate::report;

/// The arguments of `decker check`.
#[derive(clap::Args)]
pub struct Arguments {
    /// The document: a `document.md` file, or the folder that holds one.
    document: PathBuf,
}

/// Runs the command: typesets the document, runs the checks, prints what they find.
/// Fails when something found is an error, so that a script can stop on it.
pub fn run(arguments: &Arguments) -> Result<(), String> {
    let (mut open, _) = OpenDocument::open(&arguments.document, "").map_err(|error| error.to_string())?;
    let delta = open.refresh(&Engine::new());
    let errors = report::print(open.document(), &delta.diagnostics);
    let words = delta.counts.words;
    println!("{} page(s), {words} word(s), {} remark(s)", delta.page_count, delta.diagnostics.len());
    if errors {
        Err("the document has errors".to_string())
    } else {
        Ok(())
    }
}

//! `decker check`: what is wrong with a document or a presentation.

use std::path::{Path, PathBuf};

use decker_session::OpenDocument;
use decker_typeset::slides::Pages;
use decker_typeset::Engine;

use crate::{presentation, report};

/// The arguments of `decker check`.
#[derive(clap::Args)]
pub struct Arguments {
    /// The document or presentation: a `document.md` or `presentation.toml` file, or the
    /// folder that holds one.
    document: PathBuf,
}

/// Runs the command: typesets the document, runs the checks, prints what they find.
/// Fails when something found is an error, so that a script can stop on it.
pub fn run(arguments: &Arguments) -> Result<(), String> {
    if let Some(folder) = presentation::folder_of(&arguments.document) {
        return run_presentation(&folder);
    }
    let (mut open, _) = OpenDocument::open(&arguments.document, "").map_err(|error| error.to_string())?;
    let delta = open.refresh(&Engine::new());
    let errors = report::print(open.document(), &delta.diagnostics);
    let words = delta.counts.words;
    println!("{} page(s), {words} word(s), {} remark(s)", delta.page_count, delta.diagnostics.len());
    outcome(errors, "the document has errors")
}

/// Runs the command on the presentation of a folder: what its companions and the
/// typesetting have to say (the elements Typst refuses, named by slide).
fn run_presentation(folder: &Path) -> Result<(), String> {
    let opened = presentation::open(folder)?;
    let typeset = opened.typeset(Pages::Slides)?;
    let diagnostics = opened.diagnostics(&typeset);
    let errors = report::print_all(&diagnostics);
    println!("{} slide(s), {} remark(s)", opened.presentation.slides().len(), diagnostics.len());
    outcome(errors, "the presentation has errors")
}

/// The end of the command: a failure when an error was found.
fn outcome(errors: bool, message: &str) -> Result<(), String> {
    if errors {
        Err(message.to_string())
    } else {
        Ok(())
    }
}

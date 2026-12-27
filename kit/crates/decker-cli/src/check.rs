//! `decker check`: what is wrong with a document or a presentation.
//!
//! It is typeset first, since some mistakes are only found by Typst. The command fails when there is
//! an error, so that a script can stop on it; a warning is printed and does not make it fail.

use std::path::{Path, PathBuf};

use decker_session::is_presentation;
use decker_typeset::Engine;

use crate::place::Named;
use crate::report::counted;
use crate::{presentation, report};

/// The arguments of `decker check`.
#[derive(clap::Args)]
pub struct Arguments {
    /// Document or presentation: a `.dkw` or `.dks` file, or a folder
    document: PathBuf,
}

/// Runs the command: typesets the document, runs the checks, prints what they find.
/// Fails when something found is an error, so that a script can stop on it.
pub fn run(arguments: &Arguments) -> Result<(), String> {
    let named = Named::of(&arguments.document)?;
    if is_presentation(named.folder()) {
        return run_presentation(named.folder());
    }
    let (mut open, _) = named.open()?;
    let delta = open.refresh(&Engine::new());
    let errors = report::print(open.document(), &delta.diagnostics);
    let words = delta.counts.words;
    println!(
        "{}, {}, {}",
        counted(delta.page_count, "page"),
        counted(words, "word"),
        counted(delta.diagnostics.len(), "problem")
    );
    outcome(errors, "The document has errors.")
}

/// Runs the command on a presentation: what its companions and the typesetting have to
/// say (the elements Typst refuses, placed at their slide).
fn run_presentation(path: &Path) -> Result<(), String> {
    let mut open = presentation::open(path)?;
    let delta = open.refresh(&Engine::new());
    let errors = report::print_presentation(open.presentation(), &delta.diagnostics);
    println!("{}, {}", counted(delta.slides.len(), "slide"), counted(delta.diagnostics.len(), "problem"));
    outcome(errors, "The presentation has errors.")
}

/// The end of the command: a failure when an error was found.
fn outcome(errors: bool, message: &str) -> Result<(), String> {
    if errors {
        Err(message.to_string())
    } else {
        Ok(())
    }
}

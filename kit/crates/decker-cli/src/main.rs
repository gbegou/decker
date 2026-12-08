//! The `decker` command line: typesets, converts and checks documents and presentations
//! without opening an app.
//!
//! ```text
//! decker typeset report/document.md              writes report/document.pdf
//! decker typeset report/document.md -o out.pdf
//! decker typeset report/document.md --typst      prints the Typst source instead
//! decker check report                            lists what is wrong with the document
//! ```
//!
//! *Two commands so far; the others (convert, history) come with the stages of the
//! rebuild.*

mod check;
mod report;
mod typeset;

use std::process::ExitCode;

use clap::{Parser, Subcommand};

/// The arguments of the command line.
///
/// `clap` builds the reading of the arguments and the `--help` text from this
/// structure: the `///` comments on the fields are the help the user reads.
#[derive(Parser)]
#[command(name = "decker", version, about = "Typesets and converts decker documents", long_about = None)]
struct Arguments {
    /// What to do.
    #[command(subcommand)]
    command: Command,
}

/// The commands of `decker`.
#[derive(Subcommand)]
enum Command {
    /// Typesets a document to PDF.
    Typeset(typeset::Arguments),
    /// Lists what is wrong with a document: works and labels that are not found,
    /// missing pictures, what Typst refuses.
    Check(check::Arguments),
}

/// Where the program starts.
fn main() -> ExitCode {
    let arguments = Arguments::parse();
    let result = match arguments.command {
        Command::Typeset(arguments) => typeset::run(&arguments),
        Command::Check(arguments) => check::run(&arguments),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("decker: {message}");
            ExitCode::FAILURE
        }
    }
}

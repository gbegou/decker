//! The `decker` command line: typesets, converts and checks documents and presentations
//! without opening an app.
//!
//! ```text
//! decker typeset report/document.md              writes report/document.pdf
//! decker typeset report.dkw                      writes report.pdf beside the file
//! decker typeset report/document.md -o out.pdf
//! decker typeset report/document.md --typst      prints the Typst source instead
//! decker export report --to latex                writes the folder report-latex
//! decker export report.dkw --to word             writes report.docx
//! decker export talk --to powerpoint             writes talk.pptx
//! decker import paper/main.tex                   writes the document paper.dkw
//! decker import talk.pptx                        writes the presentation talk.dks
//! decker import talk.pptx -o talk                writes the presentation folder talk
//! decker check report                            lists what is wrong with the document
//! decker typeset talk                            writes talk/presentation.pdf: the handout, one page a slide
//! decker typeset talk --of talk                  the talk: one page a click, to present from
//! decker serve                                   lets a front end in a browser open documents
//! decker host                                    speaks the host protocol on standard input and output, for scripts
//! ```
//!
//! A document is named by its `.dkw` file or by its folder, a presentation by its `.dks`
//! file or by its folder: every command takes either (`place.rs`).

mod check;
mod export;
mod host;
mod import;
mod media;
mod place;
mod presentation;
mod report;
mod serve;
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
    /// Typesets a document or a presentation to PDF.
    Typeset(typeset::Arguments),
    /// Writes a document in another format: LaTeX, Word, pandoc Markdown, a Typst
    /// project; or a presentation as PowerPoint.
    Export(export::Arguments),
    /// Reads a LaTeX, Markdown, Typst or Word document as a decker document, or a
    /// PowerPoint file as a decker presentation, in a new folder.
    Import(import::Arguments),
    /// Lists what is wrong with a document or a presentation: works and labels that are not found,
    /// missing pictures, what Typst refuses.
    Check(check::Arguments),
    /// Serves documents to a front end that runs in a browser (for development).
    Serve(serve::Arguments),
    /// Speaks the host protocol on standard input and output, one JSON message a line: how
    /// the Python package (`decker-kit`) edits documents.
    Host(host::Arguments),
}

/// Where the program starts.
fn main() -> ExitCode {
    let arguments = Arguments::parse();
    let result = match arguments.command {
        Command::Typeset(arguments) => typeset::run(&arguments),
        Command::Export(arguments) => export::run(&arguments),
        Command::Import(arguments) => import::run(&arguments),
        Command::Check(arguments) => check::run(&arguments),
        Command::Serve(arguments) => serve::run(&arguments),
        Command::Host(arguments) => host::run(&arguments),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("decker: {message}");
            ExitCode::FAILURE
        }
    }
}

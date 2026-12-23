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
//! decker typeset talk --of notes                 the speaker's notes: each slide with its notes under it
//! decker export talk --to png                    writes talk-png: a picture of each slide
//! decker info talk                               lists its slides and its layouts
//! decker serve                                   lets a front end in a browser open documents
//! decker host                                    speaks the host protocol on standard input and output, for scripts
//! decker mcp                                     gives an assistant the tools to work on documents
//! decker bibliography                            opens your .bib library in decker Library
//! decker bibliography refs.bib                   opens another .bib file there
//! decker notations                               opens your notation library
//! decker diagnose                                prints what is needed to find the cause of a problem
//! decker diagnose report.dkw -o problem.zip      the same about a document, with the logs, in a file to send
//! decker doctor                                  checks the installation
//! ```
//!
//! `--debug` with any of them writes everything the program does to a log
//! (docs/dev/diagnosing.md).
//!
//! A document is named by its `.dkw` file or by its folder, a presentation by its `.dks`
//! file or by its folder: every command takes either (`place.rs`).

mod check;
mod diagnose;
mod doctor;
mod export;
mod export_slides;
mod host;
mod import;
mod info;
mod library;
mod mcp;
mod media;
mod place;
mod presentation;
mod report;
mod serve;
mod typeset;

use std::process::ExitCode;

use clap::{Parser, Subcommand};
use decker_host::diagnosis;
use decker_session::MasterKind;

/// The arguments of the command line.
///
/// `clap` builds the reading of the arguments and the `--help` text from this
/// structure: the `///` comments on the fields are the help the user reads.
#[derive(Parser)]
#[command(name = "decker", version, about = "Typesets and converts decker documents", long_about = None)]
struct Arguments {
    /// Writes everything the program does to `decker-debug.log`, in the folder `logs` of
    /// decker's config folder. No text of a document goes there.
    #[arg(long, global = true)]
    debug: bool,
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
    /// project; or a presentation as PowerPoint, pictures, a Typst project.
    Export(export::Arguments),
    /// Reads a LaTeX, Markdown, Typst or Word document as a decker document, or a
    /// PowerPoint file as a decker presentation, in a new folder.
    Import(import::Arguments),
    /// Lists what is wrong with a document or a presentation: works and labels that are not found,
    /// missing pictures, what Typst refuses.
    Check(check::Arguments),
    /// Says what a document or a presentation holds: its title, its outline or its slides.
    Info(info::Arguments),
    /// Serves documents to a front end that runs in a browser (for development).
    Serve(serve::Arguments),
    /// Speaks the host protocol on standard input and output, one JSON message a line: how
    /// the Python package (`decker-kit`) edits documents.
    Host(host::Arguments),
    /// Opens a bibliography in decker Library: a `.bib` file, or your own library.
    Bibliography(library::Arguments),
    /// Opens notations in decker Library: a notation file, or your own library.
    Notations(library::Arguments),
    /// Tells what is needed to find the cause of a problem: versions, the computer, the
    /// installation, a document by its shape, the last problems, the end of the log. No text of
    /// a document.
    Diagnose(diagnose::Arguments),
    /// Checks the installation: the programs, the web view, the fonts, the dictionaries, the
    /// file types, the config folder, Python for the macros.
    Doctor,
    /// Lets an assistant read, edit and look at documents, in any program that speaks the Model
    /// Context Protocol; that program starts this command.
    Mcp(mcp::Arguments),
}

impl Command {
    /// The name this program has in the log: the commands that stay are told apart.
    fn program(&self) -> &'static str {
        match self {
            Command::Serve(_) => "decker-serve",
            Command::Host(_) => "decker-host",
            Command::Mcp(_) => "decker-mcp",
            _ => "decker-cli",
        }
    }
}

/// Where the program starts.
fn main() -> ExitCode {
    let arguments = Arguments::parse();
    let how = diagnosis::Start { debug: arguments.debug, ..diagnosis::Start::default() };
    diagnosis::start(arguments.command.program(), how);
    let result = match arguments.command {
        Command::Typeset(arguments) => typeset::run(&arguments),
        Command::Export(arguments) => export::run(&arguments),
        Command::Import(arguments) => import::run(&arguments),
        Command::Check(arguments) => check::run(&arguments),
        Command::Info(arguments) => info::run(&arguments),
        Command::Serve(arguments) => serve::run(&arguments),
        Command::Host(arguments) => host::run(&arguments),
        Command::Mcp(arguments) => mcp::run(&arguments),
        Command::Bibliography(arguments) => library::run(MasterKind::Bibliography, &arguments),
        Command::Notations(arguments) => library::run(MasterKind::Notations, &arguments),
        Command::Diagnose(arguments) => diagnose::run(&arguments),
        Command::Doctor => doctor::run(),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            log::error!("{}", diagnosis::sentence(&message));
            eprintln!("decker: {message}");
            ExitCode::FAILURE
        }
    }
}

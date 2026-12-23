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
#[command(name = "decker", version, about = "Typeset, convert and check decker documents and presentations", long_about = None)]
struct Arguments {
    /// Write a detailed log to `logs/decker-debug.log` in the settings folder, without any document text
    #[arg(long, global = true)]
    debug: bool,
    /// What to do.
    #[command(subcommand)]
    command: Command,
}

/// The commands of `decker`.
#[derive(Subcommand)]
enum Command {
    /// Typeset a document or presentation to PDF
    Typeset(typeset::Arguments),
    /// Export a document to LaTeX, Word, Pandoc Markdown or Typst, or a presentation to PowerPoint, pictures or Typst
    Export(export::Arguments),
    /// Import a LaTeX, Markdown, Typst or Word file as a document, or a PowerPoint file as a presentation
    Import(import::Arguments),
    /// List the problems of a document or presentation: missing entries, labels and pictures, Typst errors
    Check(check::Arguments),
    /// Show the title, the authors and the outline of a document, or the slides of a presentation
    Info(info::Arguments),
    /// Serve documents to the interface in a browser (for development)
    Serve(serve::Arguments),
    /// Run the host protocol on standard input and output, one JSON message per line (for the
    /// Python package `decker-kit`)
    Host(host::Arguments),
    /// Open a bibliography in decker Library
    Bibliography(library::Arguments),
    /// Open notations in decker Library
    Notations(library::Arguments),
    /// Collect diagnostics for a problem report: versions, system, installation, recent problems
    /// and log, without any document text
    Diagnose(diagnose::Arguments),
    /// Check the installation: programs, web view, fonts, dictionaries, file types, settings folder, Python
    Doctor,
    /// Run a Model Context Protocol server, so that an assistant can read and edit documents
    /// (started by the assistant's program)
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

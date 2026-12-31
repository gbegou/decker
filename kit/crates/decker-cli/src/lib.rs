//! The command line of `decker`: typesets, converts and checks documents and presentations
//! without opening an app. The program itself is the crate `decker`, which calls [`run`] when it
//! is not asked for an app.
//!
//! ```text
//! decker typeset report/document.md              writes report/document.pdf
//! decker typeset report.dkw                      writes report.pdf beside the file
//! decker typeset report/document.md -o out.pdf
//! decker typeset thesis --chapter tank           writes the pages of a chapter only, thesis/chapters/tank.pdf
//! decker typeset report/document.md --typst      prints the Typst source instead
//! decker export report --to latex                writes the folder report-latex
//! decker export report.dkw --to word             writes report.docx
//! decker export talk --to powerpoint             writes talk.pptx
//! decker import paper/main.tex                   writes the document paper.dkw
//! decker import talk.pptx                        writes the presentation talk.dks
//! decker import talk.pptx -o talk                writes the presentation folder talk
//! decker check report                            lists what is wrong with the document
//! decker recover report.dkw                      writes what is whole in a damaged file as another file
//! decker typeset talk                            writes talk/presentation.pdf: the handout, one page a slide
//! decker typeset talk --per-click                the talk: one page a click, to present from
//! decker typeset talk --with-notes               the speaker's notes: each slide with its notes under it
//! decker export talk --to png                    writes talk-png: a picture of each slide
//! decker copy other.dks talk.dks --slides 2,5-7   adds slides of a presentation to another
//! decker pack report                             writes the folder report as report.dkw
//! decker unpack report.dkw                       writes the file as the folder report
//! decker info talk                               lists its slides and its layouts
//! decker serve                                   lets a front end in a browser open documents
//! decker host                                    speaks the host protocol on standard input and output, for scripts
//! decker mcp                                     gives an assistant the tools to work on documents
//! decker bibliography                            opens your .bib library in decker Library
//! decker bibliography refs.bib                   opens another .bib file there
//! decker notations                               opens your notation library
//! decker notations report.dkw --to latex         writes its notations as report-notations.tex
//! decker notations report.dkw --import macros.tex   adds the macros of a LaTeX preamble to them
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
mod copy;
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
mod notations;
mod pack;
mod pdf_options;
mod place;
mod presentation;
mod recover;
mod report;
mod serve;
mod together;
mod typeset;

use clap::{Parser, Subcommand};
use decker_host::diagnosis;
use decker_session::{LibraryKind, Settings};
use decker_words::told;

/// What the help says of the apps, which the program starts before it comes here.
const APPS: &str = "\
Apps (each in its own window):
  decker write [FILE]                              decker Write: documents (.dkw)
  decker stage [FILE]                              decker Stage: presentations (.dks)
  decker talk [FILE]                               decker Talk: presents a .dks or a PDF
  decker library [bibliography|notations|pictures] [FILE]   decker Library
  decker FILE                                      opens the file in its app";

/// The arguments of the command line.
///
/// `clap` builds the reading of the arguments and the `--help` text from this
/// structure: the `///` comments on the fields are the help the user reads.
#[derive(Parser)]
#[command(name = "decker", version, about = "Typeset, convert and check decker documents and presentations", long_about = None, after_help = APPS)]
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
    Typeset(Box<typeset::Arguments>),
    /// Export a document to LaTeX, Word, Pandoc Markdown or Typst, or a presentation to PowerPoint, pictures or Typst
    Export(export::Arguments),
    /// Import a LaTeX, Markdown, Typst or Word file as a document, or a PowerPoint file as a presentation
    Import(import::Arguments),
    /// List what's wrong in a document or presentation: missing entries, labels and pictures, Typst errors
    Check(check::Arguments),
    /// Copy slides, or only the layouts, from one presentation to another
    Copy(copy::Arguments),
    /// Turn a folder into one file, `.dkw` or `.dks`
    Pack(pack::PackArguments),
    /// Turn a `.dkw` or `.dks` file into a folder
    Unpack(pack::UnpackArguments),
    /// List a document's versions, save one or go back to one
    Versions(together::VersionsArguments),
    /// Show what changed in a document since a version
    Compare(together::CompareArguments),
    /// Choose the folder or repository through which you share a document
    Share(together::ShareArguments),
    /// Send your changes to the others
    Send(together::ExchangeArguments),
    /// Receive the others' changes, as tracked changes
    Receive(together::ExchangeArguments),
    /// Make your own copy of a shared document
    Join(together::JoinArguments),
    /// Merge a Word file a co-author sent back, as tracked changes
    Merge(together::MergeArguments),
    /// List the changes and comments that wait in a document, and accept or reject the changes
    Review(together::ReviewArguments),
    /// Save what can still be read from a damaged `.dkw` or `.dks` file in a new file
    Recover(recover::Arguments),
    /// Show a document's title, authors and outline, or a presentation's slides
    Info(info::Arguments),
    /// Serve the apps to a browser (for development)
    Serve(serve::Arguments),
    /// Run the host protocol on standard input and output, one JSON message per line (for the
    /// Python package `decker-kit`)
    Host(host::Arguments),
    /// Open a bibliography in decker Library
    Bibliography(library::Arguments),
    /// Open notations in decker Library, export them, or add the ones in a LaTeX preamble
    Notations(notations::Arguments),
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

/// Reads the command line of the program, does what it says, and says whether it went well.
///
/// `has_apps` is whether the program was built with its windows: `decker bibliography` opens one.
#[must_use]
pub fn run(has_apps: bool) -> bool {
    let arguments = Arguments::parse();
    let how = diagnosis::Start { debug: arguments.debug, ..diagnosis::Start::default() };
    diagnosis::start(arguments.command.program(), how);
    // What is written for another program, or for a developer, stays in English.
    if arguments.command.program() == "decker-cli" {
        decker_words::speak(Settings::standard().language().as_deref());
    }
    match done(arguments.command, has_apps) {
        Ok(()) => true,
        Err(message) => {
            log::error!("{}", diagnosis::sentence(&message));
            eprintln!("decker: {}", told(&message));
            false
        }
    }
}

/// Does what a command says. The error is a sentence for the terminal.
fn done(command: Command, has_apps: bool) -> Result<(), String> {
    match command {
        Command::Typeset(arguments) => typeset::run(&arguments),
        Command::Export(arguments) => export::run(&arguments),
        Command::Import(arguments) => import::run(&arguments),
        Command::Check(arguments) => check::run(&arguments),
        Command::Copy(arguments) => copy::run(&arguments),
        Command::Pack(arguments) => pack::pack(&arguments),
        Command::Unpack(arguments) => pack::unpack(&arguments),
        Command::Recover(arguments) => recover::run(&arguments),
        Command::Versions(arguments) => together::versions(&arguments),
        Command::Compare(arguments) => together::compare(&arguments),
        Command::Share(arguments) => together::share(&arguments),
        Command::Send(arguments) => together::send(&arguments),
        Command::Receive(arguments) => together::receive(&arguments),
        Command::Join(arguments) => together::join(&arguments),
        Command::Merge(arguments) => together::merge(&arguments),
        Command::Review(arguments) => together::review(&arguments),
        Command::Info(arguments) => info::run(&arguments),
        Command::Serve(arguments) => serve::run(&arguments),
        Command::Host(arguments) => host::run(&arguments),
        Command::Mcp(arguments) => mcp::run(&arguments),
        Command::Bibliography(arguments) => {
            library::run(LibraryKind::Bibliography, arguments.file.as_deref(), has_apps)
        }
        Command::Notations(arguments) => notations::run(&arguments, has_apps),
        Command::Diagnose(arguments) => diagnose::run(&arguments),
        Command::Doctor => doctor::run(),
    }
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    use super::*;

    #[test]
    fn a_word_is_known_as_a_command_before_the_command_line_is_read() {
        let command = Arguments::command();
        let mut own: Vec<&str> = command.get_subcommands().map(clap::Command::get_name).chain(["help"]).collect();
        let mut known = decker_mode::COMMANDS.to_vec();
        own.sort_unstable();
        known.sort_unstable();
        assert_eq!(own, known);
    }
}

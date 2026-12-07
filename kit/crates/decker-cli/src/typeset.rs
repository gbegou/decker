//! `decker typeset`: a document to PDF.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use decker_typeset::{typeset, write, Engine, Files, Moment, Options};

/// The arguments of `decker typeset`.
#[derive(clap::Args)]
pub struct Arguments {
    /// The document: a `document.md` file, or the folder that holds one.
    document: PathBuf,
    /// Where to write the PDF. Without it, next to the document, with `.pdf`.
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Prints the Typst source instead of writing a PDF.
    #[arg(long)]
    typst: bool,
}

/// The name of the file of a document in its folder.
const DOCUMENT_FILE: &str = "document.md";

/// Runs the command. An error is a message for the person at the terminal.
pub fn run(arguments: &Arguments) -> Result<(), String> {
    let file =
        if arguments.document.is_dir() { arguments.document.join(DOCUMENT_FILE) } else { arguments.document.clone() };
    let text = std::fs::read_to_string(&file).map_err(|error| format!("{}: {error}", file.display()))?;
    // The acronyms of a document are in its notation file, which this command does not
    // read yet: every `@name` that is not a label is taken as a work cited.
    let document =
        decker_doc::format::read(&text, &BTreeSet::new()).map_err(|error| format!("{}: {error}", file.display()))?;
    let options = Options::default();
    if arguments.typst {
        println!("{}", write(&document, &options).source);
        return Ok(());
    }
    // The pictures a document names are looked for from its folder.
    let folder = file.parent().filter(|folder| !folder.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let typeset = typeset(&Engine::new(), &document, &Files::folder(folder), &options).map_err(|error| {
        let said: Vec<&str> = error.0.iter().map(|one| one.message.as_str()).collect();
        format!("the document cannot be typeset: {}", said.join("; "))
    })?;
    for (block, message) in &typeset.failed {
        eprintln!("decker: block {} is not typeset: {message}", block.0);
    }
    let standard = &document.layout.output.pdf_standard;
    let pdf = typeset.compiled.pdf(standard, Moment::now()).map_err(|error| error.to_string())?;
    let output = arguments.output.clone().unwrap_or_else(|| file.with_extension("pdf"));
    std::fs::write(&output, pdf).map_err(|error| format!("{}: {error}", output.display()))?;
    let pages = typeset.compiled.page_count();
    println!("{} ({pages} page{})", output.display(), if pages == 1 { "" } else { "s" });
    Ok(())
}

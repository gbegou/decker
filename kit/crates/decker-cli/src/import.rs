//! `decker import`: a document of another format read as a decker document.
//!
//! ```text
//! decker import paper/main.tex              writes the folder paper-decker/
//! decker import paper/main.tex -o report    writes the folder report/
//! ```

use std::path::PathBuf;

use crate::report;

/// The arguments of `decker import`.
#[derive(clap::Args)]
pub struct Arguments {
    /// The file to read: the main `.tex` file of a LaTeX document.
    source: PathBuf,
    /// The folder to write the document in. Without it, next to the folder of the
    /// source, named after it (`paper-decker`).
    #[arg(short, long)]
    output: Option<PathBuf>,
}

/// Runs the command: reads the source, writes the folder of the document, and prints
/// what was not understood.
pub fn run(arguments: &Arguments) -> Result<(), String> {
    let source = &arguments.source;
    let output = match &arguments.output {
        Some(output) => output.clone(),
        None => {
            // `canonicalize` gives the full path, so that the folder of `main.tex`
            // has a name even when the command is run inside it.
            let full = source.canonicalize().map_err(|error| format!("{}: {error}", source.display()))?;
            let folder = full.parent().ok_or("the source has no folder")?;
            let name = folder.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            folder.with_file_name(format!("{name}-decker"))
        }
    };
    // A document that is there is not written over: an import is a new document.
    if output.join("document.md").exists() {
        return Err(format!("{} already holds a document", output.display()));
    }
    let imported = decker_convert::from_latex::import(source, &output).map_err(|error| error.to_string())?;
    report::print(&imported.document, &imported.diagnostics);
    let remarks = imported.diagnostics.len();
    println!("{} ({remarks} remark{})", output.display(), if remarks == 1 { "" } else { "s" });
    Ok(())
}

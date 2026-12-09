//! Diagnostics written for a person at a terminal.

use decker_doc::{Diagnostic, Document, Place, Severity};
use decker_session::describe_block;

/// One diagnostic as a line: what it says, then where.
///
/// ```text
/// error: The work "lost" is not in the bibliography. (Add it…) [block 3, Paragraph: See…]
/// ```
pub fn line(document: &Document, diagnostic: &Diagnostic) -> String {
    match place(document, &diagnostic.place) {
        Some(place) => format!("{diagnostic} [{place}]"),
        None => diagnostic.to_string(),
    }
}

/// A place in words; `None` for the document as a whole.
fn place(document: &Document, place: &Place) -> Option<String> {
    match place {
        Place::Document => None,
        Place::File { name, line: Some(line) } => Some(format!("{name}, line {line}")),
        Place::File { name, line: None } => Some(name.clone()),
        Place::Block(_) | Place::Text { .. } => {
            let id = place.block()?;
            let rank = document.index_of(id)?;
            let block = document.block(id)?;
            // People count from 1.
            Some(format!("block {}, {}", rank + 1, describe_block(block)))
        }
    }
}

/// Prints diagnostics that are about no block (those of a presentation: their places are
/// files, or the whole), and says whether one of them is an error.
pub fn print_all(diagnostics: &[Diagnostic]) -> bool {
    // A document with no blocks: a place in a block would not be found, but there are
    // none in these.
    print(&Document::new(), diagnostics)
}

/// Prints diagnostics on the error output, and says whether one of them is an error.
pub fn print(document: &Document, diagnostics: &[Diagnostic]) -> bool {
    for diagnostic in diagnostics {
        eprintln!("{}", line(document, diagnostic));
    }
    diagnostics.iter().any(|one| one.severity == Severity::Error)
}

/// Prints diagnostics that name no block of a document (those of a presentation, whose
/// messages name the slide), and says whether one of them is an error.
pub fn print_all(diagnostics: &[Diagnostic]) -> bool {
    for diagnostic in diagnostics {
        match &diagnostic.place {
            Place::File { name, line: Some(line) } => eprintln!("{diagnostic} [{name}, line {line}]"),
            Place::File { name, line: None } => eprintln!("{diagnostic} [{name}]"),
            _ => eprintln!("{diagnostic}"),
        }
    }
    diagnostics.iter().any(|one| one.severity == Severity::Error)
}

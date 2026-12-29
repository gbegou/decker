//! Diagnostics written for a person at a terminal: a line for each, with the place it is about in
//! words (the block and how it starts, the slide), since a terminal has no page to show it on.

use decker_doc::{Diagnostic, Document, Place, Severity};
use decker_session::describe_block;
use decker_slides::{ElementId, Presentation, SlideId};

/// One diagnostic as a line: what it says, then where.
///
/// ```text
/// error: The entry "lost" is not in the bibliography. (Add it…) [block 3, Paragraph: See…]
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
        // A slide is not a place of a document.
        Place::Document | Place::Slide { .. } | Place::Elements(_) => None,
        Place::File { .. } => place_of_files(place),
        Place::Block(_) | Place::Text { .. } => {
            let id = place.block()?;
            let rank = document.index_of(id)?;
            let block = document.block(id)?;
            // People count from 1.
            Some(format!("block {}, {}", rank + 1, describe_block(block)))
        }
    }
}

/// A place of a presentation in words: a file, a slide and an element on it; `None`
/// for the presentation as a whole.
///
/// ```text
/// error: Formula: unknown variable: speed. (It is shown as a box…) [slide 2, Formula]
/// ```
fn slide_place(presentation: &Presentation, place: &Place) -> Option<String> {
    match place {
        Place::Slide { slide, element } => {
            // People count from 1.
            let rank = presentation.slide_index(SlideId(*slide)).map(|rank| rank + 1);
            let slide = rank.map_or_else(|| String::from("a slide"), |rank| format!("slide {rank}"));
            let element = element.and_then(|id| presentation.element(ElementId(id)));
            Some(match element {
                Some(element) => format!("{slide}, {}", element.label()),
                None => slide,
            })
        }
        Place::Elements(on) => {
            let ranks = on.iter().filter_map(|one| presentation.slide_index(SlideId(one.slide)));
            let ranks: Vec<String> = ranks.map(|rank| (rank + 1).to_string()).collect();
            Some(format!("slide{} {}", if ranks.len() == 1 { "" } else { "s" }, ranks.join(", ")))
        }
        // A presentation has no blocks: what is left are its files, or the whole.
        _ => place_of_files(place),
    }
}

/// A place that is a file in words, for a document or a presentation; `None` for
/// any other.
fn place_of_files(place: &Place) -> Option<String> {
    match place {
        Place::File { name, line: Some(line) } => Some(format!("{name}, line {line}")),
        Place::File { name, line: None } => Some(name.clone()),
        _ => None,
    }
}

/// Prints the diagnostics of a presentation on the error output, each with its slide
/// and element, and says whether one of them is an error.
pub fn print_presentation(presentation: &Presentation, diagnostics: &[Diagnostic]) -> bool {
    for diagnostic in diagnostics {
        match slide_place(presentation, &diagnostic.place) {
            Some(place) => eprintln!("{diagnostic} [{place}]"),
            None => eprintln!("{diagnostic}"),
        }
    }
    diagnostics.iter().any(|one| one.severity == Severity::Error)
}

/// Prints diagnostics on the error output, and says whether one of them is an error.
pub fn print(document: &Document, diagnostics: &[Diagnostic]) -> bool {
    for diagnostic in diagnostics {
        eprintln!("{}", line(document, diagnostic));
    }
    diagnostics.iter().any(|one| one.severity == Severity::Error)
}

/// A number with its noun: "1 page", "3 pages".
pub fn counted(count: usize, noun: &str) -> String {
    format!("{count} {noun}{}", if count == 1 { "" } else { "s" })
}

/// The end of a command: a failure when an error was found.
pub fn outcome(errors: bool, message: &str) -> Result<(), String> {
    if errors {
        Err(message.to_string())
    } else {
        Ok(())
    }
}

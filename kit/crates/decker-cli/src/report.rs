//! Diagnostics written for a person at a terminal: a line for each, with the place it is about in
//! words (the block and how it starts, the slide), since a terminal has no page to show it on.

use std::collections::BTreeMap;

use decker_doc::{BlockId, Diagnostic, Document, Place, Severity};
use decker_session::{describe_block, OpenDocument};
use decker_slides::{ElementId, Presentation, SlideId};
use decker_words::told;

/// The most places written after a problem that several have.
const PLACES: usize = 5;

/// The file and the line of blocks, as [`OpenDocument::lines`] gives them.
type Lines = BTreeMap<BlockId, (String, usize)>;

/// A problem with the places that have it:
///
/// ```text
/// error: The entry "lost" is not in the bibliography. (Add it…) [document.md, line 12, Paragraph: See…]
/// ```
fn said(diagnostic: &Diagnostic, places: &[String]) -> String {
    if places.is_empty() {
        return in_words(diagnostic);
    }
    let more = places.len().saturating_sub(PLACES);
    let more = if more > 0 {
        format!("; {}", counted(more, "and {count} more place", "and {count} more places"))
    } else {
        String::new()
    };
    format!("{} [{}{more}]", in_words(diagnostic), places[..places.len().min(PLACES)].join("; "))
}

/// A place in words; `None` for the document as a whole.
fn place(document: &Document, place: &Place, lines: &Lines) -> Option<String> {
    match place {
        // A slide is not a place of a document.
        Place::Document | Place::Slide { .. } | Place::Elements(_) => None,
        Place::File { .. } => place_of_files(place),
        Place::Block(_) | Place::Text { .. } => {
            let id = place.block()?;
            let rank = document.index_of(id)?;
            let block = document.block(id)?;
            if let Some((file, line)) = lines.get(&id) {
                return Some(told(&format!("{file}, line {line}, {}", told(&describe_block(block)))));
            }
            // People count from 1.
            Some(told(&format!("block {}, {}", rank + 1, told(&describe_block(block)))))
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
            let slide = told(&rank.map_or_else(|| String::from("a slide"), |count| format!("slide {count}")));
            let element = element.and_then(|id| presentation.element(ElementId(id)));
            Some(match element {
                Some(element) => format!("{slide}, {}", told(&element.label())),
                None => slide,
            })
        }
        Place::Elements(on) => {
            let ranks = on.iter().filter_map(|one| presentation.slide_index(SlideId(one.slide)));
            let ranks: Vec<String> = ranks.map(|rank| (rank + 1).to_string()).collect();
            Some(match ranks.as_slice() {
                [count] => told(&format!("slide {count}")),
                _ => told(&format!("slides {ranks}", ranks = ranks.join(", "))),
            })
        }
        // A presentation has no blocks: what is left are its files, or the whole.
        _ => place_of_files(place),
    }
}

/// A place that is a file in words, for a document or a presentation; `None` for
/// any other.
fn place_of_files(place: &Place) -> Option<String> {
    match place {
        Place::File { name, line: Some(line) } => Some(told(&format!("{name}, line {line}"))),
        Place::File { name, line: None } => Some(name.clone()),
        _ => None,
    }
}

/// Prints the diagnostics of a presentation on the error output, each with its slide
/// and element, and says whether one of them is an error.
pub fn print_presentation(presentation: &Presentation, diagnostics: &[Diagnostic]) -> bool {
    for diagnostic in diagnostics {
        match slide_place(presentation, &diagnostic.place) {
            Some(place) => eprintln!("{} [{place}]", in_words(diagnostic)),
            None => eprintln!("{}", in_words(diagnostic)),
        }
    }
    diagnostics.iter().any(|one| one.severity == Severity::Error)
}

/// Prints diagnostics on the error output, and says whether one of them is an error.
pub fn print(document: &Document, diagnostics: &[Diagnostic]) -> bool {
    print_with(document, diagnostics, &Lines::new())
}

/// Prints the diagnostics of an open document, each with its file and its line.
pub fn print_open(open: &OpenDocument, diagnostics: &[Diagnostic]) -> bool {
    // Nobody waits for the files to be read when all is well.
    let lines = if diagnostics.is_empty() { Lines::new() } else { open.lines() };
    print_with(open.document(), diagnostics, &lines)
}

/// Prints diagnostics, and says whether one of them is an error.
fn print_with(document: &Document, diagnostics: &[Diagnostic], lines: &Lines) -> bool {
    for line in grouped(document, diagnostics, lines) {
        eprintln!("{line}");
    }
    diagnostics.iter().any(|one| one.severity == Severity::Error)
}

/// The lines that say diagnostics: the same problem in several places is one line, with all of them.
fn grouped(document: &Document, diagnostics: &[Diagnostic], lines: &Lines) -> Vec<String> {
    let mut printed: Vec<(&Diagnostic, Vec<String>)> = Vec::new();
    for diagnostic in diagnostics {
        let known = printed.iter_mut().find(|(one, _)| one.to_string() == diagnostic.to_string());
        let place = place(document, &diagnostic.place, lines);
        match known {
            Some((_, places)) => places.extend(place.filter(|place| !places.contains(place))),
            None => printed.push((diagnostic, Vec::from_iter(place))),
        }
    }
    printed.iter().map(|(diagnostic, places)| said(diagnostic, places)).collect()
}

/// A number with its words, for the person: "1 page", "3 pages". Both forms are given whole, with
/// `{count}` for the number, as a translator sees them.
pub fn counted(count: usize, one: &str, several: &str) -> String {
    told(&(if count == 1 { one } else { several }).replace("{count}", &count.to_string()))
}

/// A problem in the person's language, without its place: `error: The disk is full. (Free some space.)`.
pub fn in_words(diagnostic: &Diagnostic) -> String {
    // The message first: with the word before it, it could be taken for another sentence.
    let message = told(&diagnostic.message);
    let line = told(&match diagnostic.severity {
        Severity::Error => format!("error: {message}"),
        Severity::Warning => format!("warning: {message}"),
        Severity::Note => format!("note: {message}"),
    });
    match &diagnostic.hint {
        Some(hint) => format!("{line} ({})", told(hint)),
        None => line,
    }
}

/// The end of a command: a failure when an error was found.
pub fn outcome(errors: bool, message: &str) -> Result<(), String> {
    if errors {
        Err(message.to_string())
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn a_problem_in_several_places_is_said_once_with_each_line() {
        let document = decker_doc::format::read("One.\n\nTwo.\n", &BTreeSet::new()).expect("a document");
        let ids: Vec<BlockId> = document.blocks().iter().map(|block| block.id).collect();
        let lines = Lines::from([(ids[0], ("chapters/a.md".to_string(), 7))]);
        let at = |id: BlockId| Diagnostic::error("a.b", Place::Block(id), "Bad.");
        let said = grouped(&document, &[at(ids[0]), at(ids[1]), at(ids[1])], &lines);
        assert_eq!(said, ["error: Bad. [chapters/a.md, line 7, Paragraph: One.; block 2, Paragraph: Two.]"]);
    }
}

//! What a PDF standard demands that a document does not give, with the place of each.
//!
//! Typst checks the standard too, when it writes the file; but it says "missing alt text" as many
//! times as there are pictures, and not which. Here the document itself is read, at once and
//! without typesetting, so that a window can list what to do while the options are chosen. What
//! only the pages tell (a letter no font has) stays for Typst to say.

use decker_doc::{BlockId, BlockKind, Diagnostic, Document, FileDate, Picture, Place, WrittenMetadata};
use decker_slides::{Element, ElementKind, Presentation, SlideId};
use decker_text::InlineKind;

use crate::check::atoms;
use crate::pdf_choices::PdfChoices;

/// What a standard demands of a file.
#[derive(Clone, Copy)]
struct Demands {
    /// Its name, as people know it.
    name: &'static str,
    /// A description of every picture and formula, and the tags that carry it.
    descriptions: bool,
    /// A title.
    title: bool,
    /// A date.
    date: bool,
}

impl Demands {
    /// Those of a standard named as in the layout (`a-2b`); `None` for a plain PDF.
    fn of(standard: &str) -> Option<Demands> {
        let standard = standard.trim().to_ascii_lowercase();
        if standard.starts_with("ua") {
            return Some(Demands { name: "PDF/UA", descriptions: true, title: true, date: false });
        }
        let archive = standard.starts_with("a-");
        // The levels whose name ends with an a are for accessible archives.
        let descriptions = standard.ends_with('a');
        archive.then_some(Demands { name: "PDF/A", descriptions, title: false, date: true })
    }

    /// What is wrong with the file as a whole.
    fn of_file(self, metadata: &WrittenMetadata, choices: &PdfChoices) -> Vec<Diagnostic> {
        let name = self.name;
        let mut found = Vec::new();
        let mut say = |code, message: String| found.push(Diagnostic::error(code, Place::Document, message));
        if self.title && metadata.anonymous {
            say("pdf.anonymous", format!("{name} needs a title in the metadata, and an anonymous file has none."));
        } else if self.title && metadata.title.is_empty() {
            say("pdf.title", format!("{name} needs a title."));
        }
        // An anonymous file has a date that is the same for everybody.
        if self.date && metadata.date == FileDate::None && !metadata.anonymous {
            say("pdf.date", format!("{name} needs a date."));
        }
        if self.descriptions && !choices.pages.trim().is_empty() {
            let message = format!("{name} needs accessibility tags, which only a PDF of all the pages can have.");
            say("pdf.pages", message);
        } else if self.descriptions && !choices.tagged {
            say("pdf.tags", format!("{name} needs accessibility tags."));
        }
        found
    }

    /// What is wrong with a picture.
    fn of_picture(self, picture: &Picture, place: Place, found: &mut Vec<Diagnostic>) {
        let source = &picture.source;
        // Typst cannot promise that a PDF made elsewhere meets the standard.
        if source.to_ascii_lowercase().ends_with(".pdf") {
            let message = format!("{} takes no PDF as a picture: convert {source} to SVG or PNG.", self.name);
            found.push(Diagnostic::error("pdf.picture", place, message));
        } else if self.descriptions && picture.alt.trim().is_empty() {
            let message = format!("{} needs a description of the picture {source}.", self.name);
            found.push(Diagnostic::error("pdf.description", place, message));
        }
    }

    /// Says that a formula has no description.
    fn of_formula(self, place: Place, found: &mut Vec<Diagnostic>) {
        if self.descriptions {
            let message = format!("{} needs a description of every formula, which decker cannot write yet.", self.name);
            found.push(Diagnostic::error("pdf.formula", place, message));
        }
    }
}

/// What keeps a document from being the PDF chosen; nothing for a plain PDF.
///
/// ```
/// use std::collections::BTreeSet;
/// use decker_session::{check_pdf, PdfChoices};
///
/// let document = decker_doc::format::read("![A wave](wave.png)\n", &BTreeSet::new())?;
/// let choices = |standard: &str| PdfChoices { standard: Some(standard.into()), ..PdfChoices::default() };
/// assert!(check_pdf(&document, &choices("")).is_empty());
/// assert!(check_pdf(&document, &choices("a-2b")).is_empty());
/// // No title, and a picture nobody described.
/// assert_eq!(check_pdf(&document, &choices("ua-1")).len(), 2);
/// # Ok::<(), decker_doc::format::FormatError>(())
/// ```
pub fn check_pdf(document: &Document, choices: &PdfChoices) -> Vec<Diagnostic> {
    let standard = choices.standard.as_deref().unwrap_or(&document.layout.output.pdf_standard);
    let Some(demands) = Demands::of(standard) else { return Vec::new() };
    let mut found = demands.of_file(&choices.written(&document.meta), choices);
    let formulas: Vec<(BlockId, Place)> = atoms(document)
        .iter()
        .filter(|atom| matches!(atom.kind, InlineKind::Math(_)))
        .filter_map(|atom| Some((atom.place().block()?, atom.place())))
        .collect();
    // One line a block is enough: a page of mathematics would fill the list with the same words.
    for block in document.blocks() {
        match &block.kind {
            BlockKind::Figure(figure) => {
                for picture in &figure.pictures {
                    demands.of_picture(picture, Place::Block(block.id), &mut found);
                }
            }
            BlockKind::Equation(_) => demands.of_formula(Place::Block(block.id), &mut found),
            _ => {}
        }
        if let Some((_, place)) = formulas.iter().find(|(inside, _)| *inside == block.id) {
            demands.of_formula(place.clone(), &mut found);
        }
    }
    found
}

/// What keeps a presentation from being the PDF chosen; nothing for a plain PDF.
pub fn check_slides_pdf(presentation: &Presentation, choices: &PdfChoices) -> Vec<Diagnostic> {
    let standard = choices.standard.as_deref().unwrap_or(&presentation.settings.pdf_standard);
    let Some(demands) = Demands::of(standard) else { return Vec::new() };
    let mut found = demands.of_file(&choices.written(&presentation.meta), choices);
    for slide in presentation.slides() {
        in_elements(demands, slide.id, &slide.elements, &mut found);
    }
    found
}

/// What is wrong with the elements of a slide, those inside groups too.
fn in_elements(demands: Demands, slide: SlideId, elements: &[Element], found: &mut Vec<Diagnostic>) {
    for element in elements {
        let place = || Place::Slide { slide: slide.0, element: Some(element.id.0) };
        match &element.kind {
            ElementKind::Picture(picture) => demands.of_picture(&picture.picture, place(), found),
            ElementKind::Formula(_) => demands.of_formula(place(), found),
            ElementKind::Group(group) => in_elements(demands, slide, &group.elements, found),
            _ => {}
        }
    }
}

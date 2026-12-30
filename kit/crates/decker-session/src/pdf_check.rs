//! What a PDF standard demands that a document does not give, with the place of each.
//!
//! Typst checks the standard too, when it writes the file; but it says "missing alt text" as many
//! times as there are pictures, and not which. Here the document itself is read, at once and
//! without typesetting, so that a window can list what to do while the options are chosen. What
//! only the pages tell (a letter no font has, a picture inside Typst code) stays for Typst to say.

use decker_doc::{BlockKind, Diagnostic, Document, Edition, FileDate, Picture, Place, WrittenMetadata};
use decker_slides::{Element, ElementKind, Presentation, SlideId};

use crate::pdf_choices::PdfChoices;

/// What a standard demands of a file.
#[derive(Clone, Copy)]
struct Demands {
    /// Its name, as people know it.
    name: &'static str,
    /// A description of every picture, and the tags that carry it. Formulas need one too, and always
    /// have it: decker makes the words of those nobody described.
    descriptions: bool,
    /// A title.
    title: bool,
    /// Headings that go down one level at a time.
    levels: bool,
    /// A date.
    date: bool,
}

impl Demands {
    /// Those of a standard named as in the layout (`a-2b`); `None` for a plain PDF.
    fn of(standard: &str) -> Option<Demands> {
        let standard = standard.trim().to_ascii_lowercase();
        if standard.starts_with("ua") {
            return Some(Demands { name: "PDF/UA", descriptions: true, title: true, levels: true, date: false });
        }
        let archive = standard.starts_with("a-");
        // The levels whose name ends with an a are for accessible archives.
        let descriptions = standard.ends_with('a');
        archive.then_some(Demands { name: "PDF/A", descriptions, title: false, levels: false, date: true })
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
        if self.descriptions && (choices.chapter.is_some() || !choices.pages.trim().is_empty()) {
            let message = format!("{name} needs accessibility tags, which only a PDF of all the pages can have.");
            say("pdf.pages", message);
        } else if self.descriptions && !choices.tagged {
            say("pdf.tags", format!("{name} needs accessibility tags."));
        }
        found
    }

    /// What is wrong with a heading, after one of the level `above` (0 for the first).
    fn of_heading(self, above: u8, level: u8, place: Place, found: &mut Vec<Diagnostic>) {
        if self.levels && level > above + 1 {
            let message = format!(
                "{} needs headings without a missing level: this one can be of level {} at most.",
                self.name,
                above + 1
            );
            found.push(Diagnostic::error("pdf.heading", place, message));
        }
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
/// // No title, and a section missing above the subsection.
/// let document = decker_doc::format::read("## Tides\n\n### Spring\n\n# Waves\n", &BTreeSet::new())?;
/// assert_eq!(check_pdf(&document, &choices("ua-1")).len(), 2);
/// # Ok::<(), decker_doc::format::FormatError>(())
/// ```
pub fn check_pdf(document: &Document, choices: &PdfChoices) -> Vec<Diagnostic> {
    let standard = choices.standard.as_deref().unwrap_or(&document.layout.output.pdf_standard);
    let Some(demands) = Demands::of(standard) else { return Vec::new() };
    let mut found = demands.of_file(&choices.written(&document.meta), choices);
    // The level of the heading before.
    let mut above = 0;
    // What the file leaves out needs nothing.
    let edition = document.in_edition(choices.edition.as_deref(), document.blocks());
    let hidden = edition.map(|one| one.not_printed(one.meta.editions.first().unwrap_or(&Edition::default())));
    let hidden = hidden.unwrap_or_default();
    for block in document.blocks().iter().filter(|block| !hidden.contains(&block.id)) {
        match &block.kind {
            BlockKind::Figure(figure) => {
                for picture in &figure.pictures {
                    demands.of_picture(picture, Place::Block(block.id), &mut found);
                }
            }
            BlockKind::Heading(heading) => {
                demands.of_heading(above, heading.level, Place::Block(block.id), &mut found);
                above = heading.level;
            }
            _ => {}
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
            ElementKind::Group(group) => in_elements(demands, slide, &group.elements, found),
            _ => {}
        }
    }
}

//! Citations on slides and the list of the entries cited, as text: PowerPoint has neither.

use decker_doc::{citations, Diagnostic};
use decker_slides::{Element, Paragraph, Presentation, References, TextBody};
use decker_text::{CharStyle, Citation, Text};

use super::elements::Placed;
use super::markup::{geometry, Orientation};
use super::text::RunDefaults;
use super::{Part, Writer};
use crate::cited::{Bibliography, Cited, Sources};

/// The size of the list, in points, when it says none: as in the PDF.
const LIST_SIZE: f64 = 18.0;

/// The bibliography of a presentation, and what could not be read of it.
pub(super) fn bibliography(presentation: &Presentation, folder: &std::path::Path) -> (Bibliography, Vec<Diagnostic>) {
    let mut cited = Vec::new();
    for slide in presentation.slides() {
        slide.elements.iter().for_each(|element| cite_all(element, &mut cited));
    }
    let mut layout = decker_doc::Document::new().layout;
    layout.citations.style.clone_from(&presentation.settings.citation_style);
    let style = decker_layout::resolve(&layout, &presentation.meta.language).citation_style;
    let and = &decker_layout::words(&presentation.meta.language).and;
    let sources = Sources {
        files: &presentation.meta.bibliography,
        folder,
        style: &style,
        and,
        language: &presentation.meta.language,
        code: "pptx.bibliography",
    };
    Bibliography::read(&sources, &cited)
}

/// Adds the citations of an element, and of those inside it, in the order they are read.
fn cite_all<'a>(element: &'a Element, cited: &mut Vec<&'a Citation>) {
    for part in element.kind.parts() {
        if let Some(text) = element.kind.text(&part) {
            cited.extend(citations(text));
        }
    }
    element.kind.children().iter().for_each(|child| cite_all(child, cited));
}

impl Writer<'_> {
    /// A citation, as its style prints it.
    pub(super) fn citation(&mut self, part: &mut Part, citation: &Citation, defaults: &RunDefaults) -> String {
        for key in self.bibliography.unknown(citation) {
            let message = format!("The entry {key} is not in the bibliography: the citation key is written instead.");
            self.warn(&part.place.clone(), "pptx.citation", &message);
        }
        // The words in one look are one run.
        let mut pieces: Vec<Cited> = Vec::new();
        for piece in self.bibliography.citation(citation) {
            match pieces.last_mut() {
                Some(last) if last.style == piece.style => last.text.push_str(&piece.text),
                _ => pieces.push(piece),
            }
        }
        pieces.iter().map(|piece| self.styled(part, &piece.text, &piece.style, defaults)).collect()
    }

    /// The list of the entries cited, at the first element that asks for it, as in the PDF.
    pub(super) fn references(&mut self, part: &mut Part, placed: &Placed<'_>, references: &References) -> String {
        let list = self.bibliography.list();
        if list.is_empty() || self.listed {
            let message = if list.is_empty() {
                "The list of references is empty: no entry of a bibliography is cited."
            } else {
                "The list of references is written once, on the first slide that has it."
            };
            self.warn(&part.place.clone(), "pptx.references", message);
            return self.framed_stand_in(part, placed, "References", "References");
        }
        self.listed = true;
        let mut paragraphs = Vec::new();
        for entry in list {
            let mut text = Text::default();
            let space = (!entry.mark.is_empty()).then(|| (String::from(" "), CharStyle::default()));
            for (words, look) in entry.mark.into_iter().chain(space).chain(entry.pieces) {
                text.append(Text::styled(&words, look));
            }
            let size = Some(references.size.unwrap_or(LIST_SIZE));
            paragraphs.push(Paragraph { text, size, ..Paragraph::default() });
        }
        let text = self.body(part, "p:txBody", &TextBody { paragraphs, shrink: true, ..TextBody::default() });
        format!(
            "<p:sp><p:nvSpPr>{}<p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr><p:spPr>{}{}<a:noFill/></p:spPr>{text}</p:sp>",
            placed.identity(""),
            placed.frame("a:xfrm", Orientation::default()),
            geometry("rect")
        )
    }
}

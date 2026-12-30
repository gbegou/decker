//! What the file of a presentation says that decker does not know.
//!
//! It is kept and written again, and changes nothing on the slides: most of the time it is a slip, so each name is said
//! once, where it is first used. Documents have the same check (`check/unread.rs`).

use decker_doc::{Diagnostic, Place};
use decker_layout::unread::Unread;
use decker_slides::{Element, ElementKind, Paragraph, Placeholder, Presentation, Slide};

use crate::companions::UNREAD_HINT;

/// The parts whose fields their owner keeps, as the file names them (`decker_slides::format`).
const PARTS: [&str; 7] = ["style", "levels", "stroke", "reveal", "path", "columns", "fills"];

/// The names of the fields of a table, each with what it is in: `elements.columns.unit`.
fn ways(fields: &toml::Table, inside: &str, found: &mut Vec<String>) {
    for (name, value) in fields {
        // A rank in the way to a field (`columns.1.unit`) says nothing to a person.
        let is_rank = name.parse::<usize>().is_ok();
        let way = match inside {
            _ if is_rank => inside.to_string(),
            "" => name.clone(),
            _ => format!("{inside}.{name}"),
        };
        match value {
            toml::Value::Table(part) if is_rank || PARTS.contains(&name.as_str()) => ways(part, &way, found),
            _ => found.push(way),
        }
    }
}

/// The names found so far: each with the place it is first used at, and how many there are.
#[derive(Default)]
struct Names(Vec<(String, Place, usize)>);

impl Names {
    /// Notes the fields of one table of the file.
    fn note(&mut self, table: &str, unread: &Unread, place: &Place) {
        let mut names = Vec::new();
        ways(&decker_layout::unread::table(unread), table, &mut names);
        for name in names {
            match self.0.iter_mut().find(|(own, ..)| *own == name) {
                Some((_, _, count)) => *count += 1,
                None => self.0.push((name, place.clone(), 1)),
            }
        }
    }

    /// Notes the fields of the placeholders of a theme or a layout.
    fn placeholders(&mut self, placeholders: &[Placeholder]) {
        placeholders.iter().for_each(|one| self.note("placeholders", &one.unread, &Place::Document));
    }

    /// Notes the fields of elements, with those in groups; `place` gives the place of each.
    fn elements(&mut self, elements: &[Element], place: &dyn Fn(&Element) -> Place) {
        for element in elements {
            let at = place(element);
            self.note("elements", &element.attrs.unread, &at);
            element.attrs.steps.iter().for_each(|step| self.note("steps", &step.unread, &at));
            paragraphs(element).iter().for_each(|one| self.note("paragraphs", &one.unread, &at));
            self.elements(element.kind.children(), place);
        }
    }

    /// Notes the fields of a slide and of all it has.
    fn slide(&mut self, slide: &Slide) {
        let at = |element| Place::Slide { slide: slide.id.0, element };
        self.note("slides", &slide.attrs.unread, &at(None));
        self.elements(&slide.elements, &|element| at(Some(element.id.0)));
    }
}

/// The paragraphs of an element.
fn paragraphs(element: &Element) -> &[Paragraph] {
    match &element.kind {
        ElementKind::Text(text_box) => &text_box.body.paragraphs,
        ElementKind::Shape(shape) => &shape.body.paragraphs,
        _ => &[],
    }
}

/// Warnings about the fields decker does not know, one for each name.
pub(super) fn unread(presentation: &Presentation) -> Vec<Diagnostic> {
    let mut names = Names::default();
    let meta = &presentation.meta;
    names.note("", &meta.unread, &Place::Document);
    meta.editions.iter().for_each(|one| names.note("editions", &one.unread, &Place::Document));
    names.note("file", &meta.file.unread, &Place::Document);
    meta.authors.iter().for_each(|one| names.note("authors", &one.unread, &Place::Document));
    meta.pictures.iter().for_each(|one| names.note("pictures", &one.unread, &Place::Document));
    for theme in presentation.themes() {
        names.note("themes", &theme.unread, &Place::Document);
        names.placeholders(&theme.placeholders);
        names.elements(&theme.elements, &|_| Place::Document);
    }
    for layout in presentation.layouts() {
        names.note("layouts", &layout.unread, &Place::Document);
        names.placeholders(&layout.placeholders);
        names.elements(&layout.elements, &|_| Place::Document);
    }
    presentation.slides().iter().for_each(|slide| names.slide(slide));
    for note in
        presentation.review.comments.iter().flat_map(|one| one.comment.replies.iter().chain([&one.comment.note]))
    {
        names.note("comments", &note.unread, &Place::Document);
    }
    presentation.review.proposals.iter().for_each(|one| names.note("proposals", &one.unread, &Place::Document));
    let said = |(name, place, count): (String, Place, usize)| {
        let times = if count > 1 { format!(", used {count} times") } else { String::new() };
        let message = format!("decker doesn't know the field `{name}`{times}.");
        Diagnostic::warning("field.unknown", place, message).with_hint(UNREAD_HINT)
    };
    names.0.into_iter().map(said).collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn each_name_decker_does_not_know_is_said_once_where_it_is() {
        let text = "room = 3\n[[layouts]]\nname = \"Two\"\ngrid = 2\n[[slides]]\nmood = \"calm\"\n\
                    [[slides.elements]]\ntype = \"table\"\nrect = [0, 0, 9, 9]\nrows = [[\"a\"]]\n\
                    columns = [{ unit = \"m\" }]\n[[slides.elements]]\ntype = \"text\"\nglow = 1\n\
                    [[slides.elements.paragraphs]]\ntext = \"One\"\ndrop = 1\n\
                    [[slides.elements.paragraphs]]\ntext = \"Two\"\ndrop = 1\n";
        let presentation = decker_slides::format::read(text, &BTreeSet::new()).expect("a presentation");
        let found = unread(&presentation);
        let said: Vec<String> = found.iter().map(|one| one.message.replace("decker doesn't know the ", "")).collect();
        assert_eq!(
            said,
            [
                "field `room`.",
                "field `layouts.grid`.",
                "field `slides.mood`.",
                "field `elements.columns.unit`.",
                "field `elements.glow`.",
                "field `paragraphs.drop`, used 2 times."
            ]
        );
        let slide = &presentation.slides()[0];
        let at = |element| Place::Slide { slide: slide.id.0, element };
        assert_eq!(found[2].place, at(None));
        assert_eq!(found[5].place, at(Some(slide.elements[1].id.0)));
    }
}

//! A slide or an element as the fields `presentation.toml` would hold, read and changed for a script
//! (`kit/python`). The names are those of the file, so that a script learns nothing else; see
//! [`decker_slides::format::element_fields`].

use decker_slides::edit::Draft;
use decker_slides::format::{self, FormatError};
use decker_slides::{Element, ElementId, ElementKind, Operation, Rect, Size, SlideId};
use decker_typeset::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use super::OpenPresentation;

/// What the undo menu calls the step.
const STEP: &str = "Change";

/// Two shapes of a picture are the same when they differ by less than this part.
const SAME_SHAPE: f64 = 0.01;

/// What fields are read or changed of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum FieldsOf {
    /// A slide, without its elements.
    Slide(SlideId),
    /// An element, on a slide or in a group.
    Element(ElementId),
}

/// The words of an error for a script.
fn said(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// What is said of a slide or an element that is not there.
fn gone(of: FieldsOf) -> String {
    match of {
        FieldsOf::Slide(id) => format!("There is no slide {}.", id.0),
        FieldsOf::Element(id) => format!("There is no element {}.", id.0),
    }
}

/// The largest box of the shape of a picture inside another, in the middle of it.
fn fitted(rect: Rect, picture: Size) -> Rect {
    let (shape, now) = (picture.width / picture.height, rect.width / rect.height);
    if !shape.is_finite() || !now.is_finite() || shape <= 0.0 || (shape / now - 1.0).abs() < SAME_SHAPE {
        return rect;
    }
    let (width, height) =
        if shape > now { (rect.width, rect.width / shape) } else { (rect.height * shape, rect.height) };
    Rect { x: rect.x + (rect.width - width) / 2.0, y: rect.y + (rect.height - height) / 2.0, width, height }
}

/// Gives an element that shows another picture boxes of the shape of that one, where it stands and
/// wherever its builds take it.
fn fit(element: &mut Element, picture: Size) {
    element.attrs.rect = fitted(element.attrs.rect, picture);
    for step in &mut element.attrs.steps {
        step.changes.rect = step.changes.rect.map(|rect| fitted(rect, picture));
    }
}

impl OpenPresentation {
    /// The fields of a slide or an element, with its `id`; `None` when it is not there.
    pub fn fields(&self, of: FieldsOf) -> Option<Value> {
        match of {
            FieldsOf::Slide(id) => self.presentation.slide(id).map(format::slide_fields),
            FieldsOf::Element(id) => self.presentation.element(id).map(format::element_fields),
        }
    }

    /// Changes some fields of a slide or an element, as one step of undo; `null` gives a field its usual
    /// value again. A picture that takes another file keeps its builds, and its box takes the shape of
    /// the new picture unless the box is among the changes.
    ///
    /// # Errors
    ///
    /// A sentence: it is not there, or a field is not known or cannot be read.
    pub fn change_fields(&mut self, engine: &Engine, of: FieldsOf, set: Map<String, Value>) -> Result<bool, String> {
        let mut draft = Draft::of(&self.presentation);
        match of {
            FieldsOf::Slide(id) => self.slide_changed(&mut draft, id, set)?,
            FieldsOf::Element(id) => self.element_changed(engine, &mut draft, id, set)?,
        }
        let author = self.author.clone();
        self.take_draft(STEP, draft, &author, false).map_err(said)
    }

    /// Changes the fields of a slide in a draft. Its layout goes the way it does in the window, so that
    /// the boxes follow.
    fn slide_changed(&self, draft: &mut Draft, id: SlideId, mut set: Map<String, Value>) -> Result<(), String> {
        let missing = || gone(FieldsOf::Slide(id));
        self.presentation.slide(id).ok_or_else(missing)?;
        if let Some(layout) = set.remove("layout") {
            let layout = layout.as_str();
            let used = draft.run(|copy| Ok((decker_slides::edit::use_layout(copy, &[id], layout)?, ())));
            used.map_err(said)?;
        }
        let old = draft.presentation().slide(id).cloned().ok_or_else(missing)?;
        let acronyms = self.companions.acronyms();
        let new = draft.with_ids(|copy| format::changed_slide(copy, &old, Value::Object(set), &acronyms));
        let new = new.map_err(said)?;
        if new.attrs != old.attrs {
            draft.apply(Operation::SetSlideAttrs { slide: id, attrs: new.attrs }).map_err(said)?;
        }
        if new.notes != old.notes {
            let end = old.notes.len();
            draft.apply(Operation::ReplaceNotes { slide: id, start: 0, end, with: new.notes }).map_err(said)?;
        }
        Ok(())
    }

    /// Changes the fields of an element in a draft.
    fn element_changed(
        &mut self,
        engine: &Engine,
        draft: &mut Draft,
        id: ElementId,
        set: Map<String, Value>,
    ) -> Result<(), String> {
        let old = self.presentation.element(id).cloned().ok_or_else(|| gone(FieldsOf::Element(id)))?;
        let takes_file = set.contains_key("source") && !set.contains_key("rect");
        let acronyms = self.companions.acronyms();
        let new = draft.with_ids(|copy| format::changed_element(copy, &old, Value::Object(set), &acronyms));
        let mut new = new.map_err(|error: FormatError| error.to_string())?;
        let file = match &new.kind {
            ElementKind::Picture(frame) if takes_file => Some(frame.picture.source.clone()),
            _ => None,
        };
        if let Some(size) = file.and_then(|file| self.picture_size(engine, &file)) {
            fit(&mut new, size);
        }
        if new.attrs != old.attrs {
            draft.apply(Operation::SetElementAttrs { element: id, attrs: new.attrs }).map_err(said)?;
        }
        if new.kind != old.kind {
            draft.apply(Operation::SetKind { element: id, kind: new.kind }).map_err(said)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_takes_the_shape_of_a_picture_in_its_middle() {
        let rect = Rect::new(10.0, 10.0, 200.0, 100.0);
        assert_eq!(fitted(rect, Size { width: 50.0, height: 50.0 }), Rect::new(60.0, 10.0, 100.0, 100.0));
        assert_eq!(fitted(rect, Size { width: 400.0, height: 100.0 }), Rect::new(10.0, 35.0, 200.0, 50.0));
        assert_eq!(fitted(rect, Size { width: 800.0, height: 400.0 }), rect);
        assert_eq!(fitted(rect, Size { width: 0.0, height: 0.0 }), rect, "a picture without a size changes nothing");
    }
}

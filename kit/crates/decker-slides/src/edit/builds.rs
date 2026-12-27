//! Commands on builds: the steps by which an element changes as the presenter clicks.
//!
//! The steps of an element are kept in the order of their clicks, so that they read in
//! the order they play. Each command gives the element its new attributes with one
//! [`Operation::SetElementAttrs`].

use super::{transaction, Change, EditError, Editor, Selection};
use crate::animation::{Changes, Step};
use crate::element::{Element, ElementAttrs, ElementId, ElementKind};
use crate::geometry::Rect;
use crate::kinds::TextBox;
use crate::operation::Operation;
use crate::reveal::{Reveal, RevealBy};
use crate::shape::Shape;
use crate::slide::Slide;

/// How long a move made by dragging at a click takes, in seconds.
const DRAGGED_SECONDS: f64 = 0.6;

/// Gives an element a new place or rotation as of a click: in its build at that click, in a
/// new one, or in its own attributes at click 0 when nothing says otherwise.
fn change_at(attrs: &mut ElementAttrs, click: u32, changes: Changes) {
    // The last build of the click that changes the same thing, else the last of the
    // click: "appears" and "goes there" are then one build.
    let same = |step: &Step| {
        (changes.rect.is_some() && step.changes.rect.is_some())
            || (changes.rotation.is_some() && step.changes.rotation.is_some())
    };
    let here = |step: &&mut Step| step.at == click;
    let known = attrs.steps.iter().rposition(|step| step.at == click && same(step));
    if click == 0 && known.is_none() {
        attrs.rect = changes.rect.unwrap_or(attrs.rect);
        attrs.rotation = changes.rotation.unwrap_or(attrs.rotation);
        return;
    }
    let found = match known {
        Some(index) => attrs.steps.get_mut(index),
        None => attrs.steps.iter_mut().filter(here).last(),
    };
    if let Some(step) = found {
        step.changes.rect = changes.rect.or(step.changes.rect);
        step.changes.rotation = changes.rotation.or(step.changes.rotation);
        return;
    }
    let at = attrs.steps.iter().position(|own| own.at > click).unwrap_or(attrs.steps.len());
    attrs.steps.insert(at, Step { at: click, changes, duration: DRAGGED_SECONDS, ..Step::default() });
}

impl Editor<'_> {
    /// The one element a build command acts on, with its attributes to change.
    fn steps_of(&self, selection: &Selection) -> Result<(ElementId, ElementAttrs), EditError> {
        let [id] = selection.element_ids()[..] else {
            return Err(EditError::Unfit(
                "Select a single element \
         first.",
            ));
        };
        Ok((id, self.element(id)?.attrs.clone()))
    }

    /// Gives an element new attributes, as a command of a name; the selection stays.
    fn set_steps(
        &mut self,
        selection: &Selection,
        name: &str,
        element: ElementId,
        attrs: ElementAttrs,
    ) -> Result<Change, EditError> {
        let operations = vec![Operation::SetElementAttrs { element, attrs }];
        self.commit(transaction(name, operations), selection.clone())
    }

    /// Adds a step to each element selected, after the steps of the same click: an
    /// element that appears at the second click is given `Step::appear(2)` (and a step
    /// at 0 that hides it, sent as another command).
    ///
    /// # Errors
    ///
    /// [`EditError::Unfit`] when no element is selected.
    pub fn add_step(&mut self, selection: &Selection, step: &Step) -> Result<Change, EditError> {
        let ids = selection.element_ids();
        if ids.is_empty() {
            return Err(EditError::Unfit("Select an element first."));
        }
        let mut operations = Vec::new();
        for id in ids {
            let mut attrs = self.element(id)?.attrs.clone();
            let at = attrs.steps.iter().position(|own| own.at > step.at).unwrap_or(attrs.steps.len());
            attrs.steps.insert(at, step.clone());
            operations.push(Operation::SetElementAttrs { element: id, attrs });
        }
        self.commit(transaction("Add build", operations), selection.clone())
    }

    /// Makes the elements selected appear together, at the click after the last of their
    /// slide: each is hidden when the slide comes in, and fades in at that click.
    ///
    /// # Errors
    ///
    /// [`EditError::Unfit`] when no element is selected.
    pub fn appear_next(&mut self, selection: &Selection) -> Result<Change, EditError> {
        let ids = selection.element_ids();
        if ids.is_empty() {
            return Err(EditError::Unfit("Select an element first."));
        }
        let holds = |slide: &&Slide| slide.elements.iter().any(|element| ids.contains(&element.id));
        let click = self.presentation.slides().iter().find(holds).map_or(0, Slide::last_step) + 1;
        let mut operations = Vec::new();
        for id in ids {
            let mut attrs = self.element(id)?.attrs.clone();
            let hides = |step: &Step| step.at == 0 && step.changes.opacity == Some(0.0);
            if !attrs.steps.iter().any(hides) {
                let changes = Changes { opacity: Some(0.0), ..Changes::default() };
                attrs.steps.insert(0, Step { changes, ..Step::default() });
            }
            attrs.steps.push(Step::appear(click));
            operations.push(Operation::SetElementAttrs { element: id, attrs });
        }
        self.commit(transaction("Appear on next click", operations), selection.clone())
    }

    /// Removes a step of the element selected, by its rank in the element's steps.
    ///
    /// # Errors
    ///
    /// [`EditError::Unfit`] unless one element is selected, [`EditError::NoStep`] when
    /// it has no step of that rank.
    pub fn remove_step(&mut self, selection: &Selection, index: usize) -> Result<Change, EditError> {
        let (element, mut attrs) = self.steps_of(selection)?;
        if index >= attrs.steps.len() {
            return Err(EditError::NoStep { element, index });
        }
        attrs.steps.remove(index);
        self.set_steps(selection, "Remove build", element, attrs)
    }

    /// Moves a step of the element selected to another rank among its steps: a step
    /// dragged in the list of builds. Its click does not change (see
    /// [`Editor::change_step`]).
    ///
    /// # Errors
    ///
    /// As [`Editor::remove_step`], for either rank.
    pub fn move_step(&mut self, selection: &Selection, from: usize, to: usize) -> Result<Change, EditError> {
        let (element, mut attrs) = self.steps_of(selection)?;
        for index in [from, to] {
            if index >= attrs.steps.len() {
                return Err(EditError::NoStep { element, index });
            }
        }
        let step = attrs.steps.remove(from);
        attrs.steps.insert(to, step);
        self.set_steps(selection, "Move build", element, attrs)
    }

    /// Moves or resizes elements **as of a click**: what dragging on the canvas does while
    /// it shows the slide at a click. The build of the element at that click takes the
    /// rectangle as where it goes; an element with no build at that click is given one
    /// that goes there. At click 0 (the slide as it comes in) an element with no build
    /// is simply placed: nothing has played yet.
    ///
    /// # Errors
    ///
    /// [`EditError::NoElement`] when an element does not exist.
    pub fn place_at(
        &mut self,
        selection: &Selection,
        click: u32,
        rects: &[(ElementId, Rect)],
    ) -> Result<Change, EditError> {
        let mut operations = Vec::new();
        for (element, rect) in rects {
            let mut attrs = self.element(*element)?.attrs.clone();
            change_at(&mut attrs, click, Changes { rect: Some(*rect), ..Changes::default() });
            operations.push(Operation::SetElementAttrs { element: *element, attrs });
        }
        self.commit(transaction(if click == 0 { "Move" } else { "Move on click" }, operations), selection.clone())
    }

    /// Rotates the elements selected to an angle as of a click, as [`Editor::place_at`]
    /// moves them.
    ///
    /// # Errors
    ///
    /// [`EditError::Unfit`] when no element is selected.
    pub fn rotate_at(&mut self, selection: &Selection, click: u32, degrees: f64) -> Result<Change, EditError> {
        let ids = selection.element_ids();
        if ids.is_empty() {
            return Err(EditError::Unfit("Select an element first."));
        }
        let mut operations = Vec::new();
        for element in ids {
            let mut attrs = self.element(element)?.attrs.clone();
            change_at(&mut attrs, click, Changes { rotation: Some(degrees), ..Changes::default() });
            operations.push(Operation::SetElementAttrs { element, attrs });
        }
        self.commit(transaction("Rotate on click", operations), selection.clone())
    }

    /// Makes the element selected come part by part, or all at once again (`None`).
    ///
    /// # Errors
    ///
    /// As [`Editor::remove_step`]; [`EditError::Unfit`] when what the element is has no
    /// such parts (the rows of a text box).
    pub fn set_reveal(&mut self, selection: &Selection, reveal: Option<Reveal>) -> Result<Change, EditError> {
        let (element, mut attrs) = self.steps_of(selection)?;
        attrs.reveal = reveal;
        let tried = Element { id: element, attrs: attrs.clone(), kind: self.element(element)?.kind.clone() };
        if reveal.is_some() && tried.reveal_parts() == 0 {
            return Err(EditError::Unfit("This element has no such parts to reveal."));
        }
        self.set_steps(selection, "Reveal by part", element, attrs)
    }

    /// Makes the paragraphs of the element selected come at these clicks, the first paragraph at the first of them.
    /// Those left over each come a click later, as they do with no clicks at all (`[]`).
    ///
    /// # Errors
    ///
    /// As [`Editor::remove_step`]; [`EditError::Unfit`] when the element does not come paragraph by paragraph.
    pub fn set_reveal_clicks(&mut self, selection: &Selection, clicks: &[u32]) -> Result<Change, EditError> {
        let (element, mut attrs) = self.steps_of(selection)?;
        let mut tried = self.element(element)?.clone();
        let by_paragraph = attrs.reveal.as_mut().filter(|reveal| reveal.by == RevealBy::Paragraphs);
        let (Some(reveal), ElementKind::Text(TextBox { body, .. }) | ElementKind::Shape(Shape { body, .. })) =
            (by_paragraph, &mut tried.kind)
        else {
            return Err(EditError::Unfit("This element does not come paragraph by paragraph."));
        };
        reveal.from = clicks.first().copied().unwrap_or(1);
        // Only what is not as it would be by itself is said, so that a paragraph added takes its turn.
        let mut before = None;
        for (rank, paragraph) in body.paragraphs.iter_mut().enumerate() {
            let usual = before.map_or(reveal.from, |before: u32| before.saturating_add(1));
            let at = clicks.get(rank).copied().unwrap_or(usual).max(before.unwrap_or(0));
            paragraph.click = (at != usual).then_some(at);
            before = Some(at);
        }
        let body = self.set_body(element, body.clone())?;
        let attrs = Operation::SetElementAttrs { element, attrs };
        self.commit(transaction("Clicks of paragraphs", vec![attrs, body]), selection.clone())
    }

    /// Puts a step of the element selected in place of the one of that rank: its click,
    /// what it changes, its timing, as the inspector of builds changes them.
    ///
    /// # Errors
    ///
    /// As [`Editor::remove_step`].
    pub fn change_step(&mut self, selection: &Selection, index: usize, step: Step) -> Result<Change, EditError> {
        let (element, mut attrs) = self.steps_of(selection)?;
        let Some(own) = attrs.steps.get_mut(index) else { return Err(EditError::NoStep { element, index }) };
        *own = step;
        self.set_steps(selection, "Change build", element, attrs)
    }
}

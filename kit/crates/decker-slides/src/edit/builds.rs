//! Commands on builds: the steps by which an element changes as the presenter clicks.
//!
//! The steps of an element are kept in the order of their clicks, so that they read in
//! the order they play. Each command gives the element its new attributes with one
//! [`Operation::SetElementAttrs`].

use super::{transaction, Change, EditError, Editor, Selection};
use crate::animation::Step;
use crate::element::{ElementAttrs, ElementId};
use crate::operation::Operation;

impl Editor<'_> {
    /// The one element a build command acts on, with its attributes to change.
    fn steps_of(&self, selection: &Selection) -> Result<(ElementId, ElementAttrs), EditError> {
        let [id] = selection.element_ids()[..] else { return Err(EditError::Unfit("one element to be selected")) };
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
            return Err(EditError::Unfit("elements to be selected"));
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

//! How each operation is applied, and what it gives back to undo it.
//!
//! Each function checks first and changes after, so that an operation refused leaves the
//! presentation as it was.

use std::collections::BTreeSet;

use decker_text::Text;

use crate::element::{Element, ElementAttrs, ElementId, ElementKind, Part};
use crate::operation::{ids_of, Operation, OperationError};
use crate::presentation::{Container, Presentation};
use crate::slide::{Slide, SlideAttrs, SlideId};
use crate::theme::{Layout, Theme};

/// Checks shared by several operations.
impl Presentation {
    /// The ids of every element of the presentation: on slides, layouts and themes, and
    /// inside groups.
    fn all_element_ids(&self) -> BTreeSet<ElementId> {
        let slides = self.slides().iter().map(|slide| &slide.elements);
        let layouts = self.layouts().iter().map(|layout| &layout.elements);
        let themes = self.themes().iter().map(|theme| &theme.elements);
        slides.chain(layouts).chain(themes).flat_map(|elements| ids_of(elements)).collect()
    }

    /// Checks that elements about to come in have ids nothing has, each once; then notes
    /// those ids as used.
    fn take_new_ids(&mut self, elements: &[Element]) -> Result<(), OperationError> {
        let mut known = self.all_element_ids();
        let new: Vec<ElementId> = elements.iter().flat_map(Element::ids).collect();
        for id in &new {
            // `insert` gives `false` when the id was in the set already.
            if !known.insert(*id) {
                return Err(OperationError::ElementExists(*id));
            }
        }
        for id in new {
            self.keep_above(id.0);
        }
        Ok(())
    }

    /// Whether a layout or a theme has this name: a slide names either, so they share
    /// their names.
    fn name_taken(&self, name: &str) -> bool {
        self.layout(name).is_some() || self.theme(name).is_some()
    }
}

/// The operations on slides.
impl Presentation {
    /// Adds a slide that comes with its id and those of its elements.
    pub(crate) fn insert_slide(&mut self, index: usize, slide: Slide) -> Result<Operation, OperationError> {
        if self.slide(slide.id).is_some() {
            return Err(OperationError::SlideExists(slide.id));
        }
        let length = self.slides().len();
        if index > length {
            return Err(OperationError::NoRank { index, length });
        }
        self.take_new_ids(&slide.elements)?;
        self.keep_above(slide.id.0);
        let id = slide.id;
        self.slides_mut().insert(index, slide);
        Ok(Operation::RemoveSlide { slide: id })
    }

    /// Takes a slide out.
    pub(crate) fn remove_slide(&mut self, id: SlideId) -> Result<Operation, OperationError> {
        let index = self.slide_index(id).ok_or(OperationError::NoSlide(id))?;
        let slide = self.slides_mut().remove(index);
        Ok(Operation::InsertSlide { index, slide })
    }

    /// Moves a slide to a rank.
    pub(crate) fn move_slide(&mut self, id: SlideId, to: usize) -> Result<Operation, OperationError> {
        let from = self.slide_index(id).ok_or(OperationError::NoSlide(id))?;
        let length = self.slides().len();
        if to >= length {
            return Err(OperationError::NoRank { index: to, length });
        }
        let slide = self.slides_mut().remove(from);
        self.slides_mut().insert(to, slide);
        Ok(Operation::MoveSlide { slide: id, to: from })
    }

    /// Gives a slide new attributes.
    pub(crate) fn set_slide_attrs(&mut self, id: SlideId, attrs: SlideAttrs) -> Result<Operation, OperationError> {
        let slide = self.slide_mut(id).ok_or(OperationError::NoSlide(id))?;
        let old = std::mem::replace(&mut slide.attrs, attrs);
        Ok(Operation::SetSlideAttrs { slide: id, attrs: old })
    }

    /// Replaces a range of the notes of a slide.
    pub(crate) fn replace_notes(
        &mut self,
        id: SlideId,
        start: usize,
        end: usize,
        with: Text,
    ) -> Result<Operation, OperationError> {
        let length = with.len();
        let slide = self.slide_mut(id).ok_or(OperationError::NoSlide(id))?;
        let removed = slide.notes.replace(start..end, with)?;
        Ok(Operation::ReplaceNotes { slide: id, start, end: start + length, with: removed })
    }
}

/// The operations on elements.
impl Presentation {
    /// Adds an element that comes with its id.
    pub(crate) fn insert_element(
        &mut self,
        container: Container,
        index: usize,
        element: Element,
    ) -> Result<Operation, OperationError> {
        let length = self.elements(&container).ok_or_else(|| OperationError::NoContainer(container.clone()))?.len();
        if index > length {
            return Err(OperationError::NoRank { index, length });
        }
        // `std::slice::from_ref` makes a list of one out of a single value, without a copy.
        self.take_new_ids(std::slice::from_ref(&element))?;
        let id = element.id;
        let elements = self.elements_mut(&container).ok_or(OperationError::NoContainer(container))?;
        elements.insert(index, element);
        Ok(Operation::RemoveElement { element: id })
    }

    /// Takes an element out.
    pub(crate) fn remove_element(&mut self, id: ElementId) -> Result<Operation, OperationError> {
        let (container, index) = self.locate(id).ok_or(OperationError::NoElement(id))?;
        let elements = self.elements_mut(&container).ok_or(OperationError::NoElement(id))?;
        let element = elements.remove(index);
        Ok(Operation::InsertElement { container, index, element })
    }

    /// Moves an element to a rank of a container.
    pub(crate) fn move_element(
        &mut self,
        id: ElementId,
        to: Container,
        index: usize,
    ) -> Result<Operation, OperationError> {
        let (from, from_index) = self.locate(id).ok_or(OperationError::NoElement(id))?;
        // A group cannot go into itself or into a group it holds: it would be lost.
        if let Container::Group(group) = &to {
            let moved = self.element(id).ok_or(OperationError::NoElement(id))?;
            if moved.ids().contains(group) {
                return Err(OperationError::IntoItself(id));
            }
        }
        let mut length = self.elements(&to).ok_or_else(|| OperationError::NoContainer(to.clone()))?.len();
        if from == to {
            // The element is taken out before it is put back.
            length -= 1;
        }
        if index > length {
            return Err(OperationError::NoRank { index, length });
        }
        let element = self.elements_mut(&from).ok_or(OperationError::NoElement(id))?.remove(from_index);
        let elements = self.elements_mut(&to).ok_or(OperationError::NoContainer(to))?;
        elements.insert(index, element);
        Ok(Operation::MoveElement { element: id, container: from, index: from_index })
    }

    /// Gives an element new attributes.
    pub(crate) fn set_element_attrs(
        &mut self,
        id: ElementId,
        attrs: ElementAttrs,
    ) -> Result<Operation, OperationError> {
        let element = self.element_mut(id).ok_or(OperationError::NoElement(id))?;
        let old = std::mem::replace(&mut element.attrs, attrs);
        Ok(Operation::SetElementAttrs { element: id, attrs: old })
    }

    /// Gives an element a new content, holding the same elements.
    pub(crate) fn set_kind(&mut self, id: ElementId, kind: ElementKind) -> Result<Operation, OperationError> {
        let element = self.element_mut(id).ok_or(OperationError::NoElement(id))?;
        if ids_of(element.kind.children()) != ids_of(kind.children()) {
            return Err(OperationError::ElementsChanged(format!("element {id:?}")));
        }
        let old = std::mem::replace(&mut element.kind, kind);
        Ok(Operation::SetKind { element: id, kind: old })
    }

    /// Replaces a range of a text of an element.
    pub(crate) fn replace_text(
        &mut self,
        id: ElementId,
        part: Part,
        start: usize,
        end: usize,
        with: Text,
    ) -> Result<Operation, OperationError> {
        let length = with.len();
        let element = self.element_mut(id).ok_or(OperationError::NoElement(id))?;
        let text = element.kind.text_mut(&part).ok_or(OperationError::NoPart { element: id, part: part.clone() })?;
        let removed = text.replace(start..end, with)?;
        Ok(Operation::ReplaceText { element: id, part, start, end: start + length, with: removed })
    }
}

/// The operations on layouts and themes. Layouts and themes are handled alike, each in
/// its own few lines: sharing the code would need a trait, more to read than it saves.
impl Presentation {
    /// Adds a layout.
    pub(crate) fn insert_layout(&mut self, index: usize, layout: Layout) -> Result<Operation, OperationError> {
        if self.name_taken(&layout.name) {
            return Err(OperationError::NameTaken(layout.name));
        }
        let length = self.layouts().len();
        if index > length {
            return Err(OperationError::NoRank { index, length });
        }
        self.take_new_ids(&layout.elements)?;
        let name = layout.name.clone();
        self.layouts_mut().insert(index, layout);
        Ok(Operation::RemoveLayout { name })
    }

    /// Takes a layout out.
    pub(crate) fn remove_layout(&mut self, name: &str) -> Result<Operation, OperationError> {
        let index = self.layouts().iter().position(|own| own.name == name);
        let index = index.ok_or_else(|| OperationError::NoLayout(name.to_string()))?;
        let layout = self.layouts_mut().remove(index);
        Ok(Operation::InsertLayout { index, layout })
    }

    /// Replaces a layout.
    pub(crate) fn set_layout(&mut self, name: &str, layout: Layout) -> Result<Operation, OperationError> {
        let index = self.layouts().iter().position(|own| own.name == name);
        let index = index.ok_or_else(|| OperationError::NoLayout(name.to_string()))?;
        if layout.name != name && self.name_taken(&layout.name) {
            return Err(OperationError::NameTaken(layout.name));
        }
        if ids_of(&self.layouts()[index].elements) != ids_of(&layout.elements) {
            return Err(OperationError::ElementsChanged(format!("layout {name:?}")));
        }
        let new_name = layout.name.clone();
        let old = std::mem::replace(&mut self.layouts_mut()[index], layout);
        Ok(Operation::SetLayout { name: new_name, layout: old })
    }

    /// Adds a theme.
    pub(crate) fn insert_theme(&mut self, index: usize, theme: Theme) -> Result<Operation, OperationError> {
        if self.name_taken(&theme.name) {
            return Err(OperationError::NameTaken(theme.name));
        }
        let length = self.themes().len();
        if index > length {
            return Err(OperationError::NoRank { index, length });
        }
        self.take_new_ids(&theme.elements)?;
        let name = theme.name.clone();
        self.themes_mut().insert(index, theme);
        Ok(Operation::RemoveTheme { name })
    }

    /// Takes a theme out.
    pub(crate) fn remove_theme(&mut self, name: &str) -> Result<Operation, OperationError> {
        let index = self.themes().iter().position(|own| own.name == name);
        let index = index.ok_or_else(|| OperationError::NoTheme(name.to_string()))?;
        let theme = self.themes_mut().remove(index);
        Ok(Operation::InsertTheme { index, theme })
    }

    /// Replaces a theme.
    pub(crate) fn set_theme(&mut self, name: &str, theme: Theme) -> Result<Operation, OperationError> {
        let index = self.themes().iter().position(|own| own.name == name);
        let index = index.ok_or_else(|| OperationError::NoTheme(name.to_string()))?;
        if theme.name != name && self.name_taken(&theme.name) {
            return Err(OperationError::NameTaken(theme.name));
        }
        if ids_of(&self.themes()[index].elements) != ids_of(&theme.elements) {
            return Err(OperationError::ElementsChanged(format!("theme {name:?}")));
        }
        let new_name = theme.name.clone();
        let old = std::mem::replace(&mut self.themes_mut()[index], theme);
        Ok(Operation::SetTheme { name: new_name, theme: old })
    }
}

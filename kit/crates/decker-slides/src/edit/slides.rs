//! Commands on whole slides: a new slide from a layout, a copy of a slide, the layout
//! slides use.

use super::{transaction, EditError};
use crate::element::{Element, ElementAttrs, ElementId, ElementKind};
use crate::kinds::TextBox;
use crate::operation::{Operation, Transaction};
use crate::presentation::Presentation;
use crate::slide::{SlideAttrs, SlideId};
use crate::text::{Paragraph, TextBody};
use crate::theme::{Layout, Placeholder};

/// Checks that a slide may name this layout: a layout or a theme has the name.
fn check_layout(presentation: &Presentation, name: Option<&str>) -> Result<(), EditError> {
    match name {
        Some(name) if presentation.layout(name).is_none() && presentation.theme(name).is_none() => {
            Err(EditError::NoLayout(name.to_string()))
        }
        _ => Ok(()),
    }
}

/// The empty text box that fills a placeholder on a new slide. Its style comes from the
/// placeholder; it gets one empty paragraph, bulleted for a body, for the caret to stand
/// in.
pub(crate) fn placeholder_box(placeholder: &Placeholder) -> (ElementAttrs, ElementKind) {
    let style = &placeholder.style;
    let bulleted = style.bullets == Some(true);
    let paragraph = Paragraph { bullet: bulleted.then_some(0), ..Paragraph::default() };
    let body = TextBody {
        paragraphs: vec![paragraph],
        align: style.vertical.unwrap_or_default(),
        // A body shrinks its text when it overflows, as PowerPoint's bodies do.
        shrink: bulleted || placeholder.kind() == "body",
    };
    let text_box = TextBox { placeholder: Some(placeholder.name.clone()), body, ..TextBox::default() };
    let attrs = ElementAttrs { rect: placeholder.rect.unwrap_or_default(), ..ElementAttrs::default() };
    (attrs, ElementKind::Text(text_box))
}

/// A new slide at a rank, using a layout (or a theme): one empty text box for each of its
/// placeholders. Gives the transaction and the id of the slide.
///
/// # Errors
///
/// [`EditError::NoLayout`] when no layout nor theme has the name.
pub fn add_slide(
    presentation: &mut Presentation,
    index: usize,
    layout: Option<&str>,
) -> Result<(Transaction, SlideId), EditError> {
    check_layout(presentation, layout)?;
    let mut slide = presentation.new_slide(SlideAttrs { layout: layout.map(String::from), ..SlideAttrs::default() });
    let resolved = presentation.layout_of(&slide).unwrap_or_default();
    for placeholder in resolved.placeholders.iter().filter(|placeholder| placeholder.rect.is_some()) {
        let (attrs, kind) = placeholder_box(placeholder);
        slide.elements.push(presentation.new_element(attrs, kind));
    }
    let id = slide.id;
    let index = index.min(presentation.slides().len());
    Ok((transaction("New slide", vec![Operation::InsertSlide { index, slide }]), id))
}

/// Gives new ids to elements and to those inside them.
pub(crate) fn refresh(presentation: &mut Presentation, elements: &mut [Element]) {
    for element in elements {
        element.id = ElementId(presentation.fresh_id());
        if let ElementKind::Group(group) = &mut element.kind {
            refresh(presentation, &mut group.elements);
        }
    }
}

/// A copy of a slide, put after it. The copy starts no section: it continues the one of
/// the slide it copies. Gives the transaction and the id of the copy.
///
/// # Errors
///
/// [`EditError::NoSlide`] for an unknown slide.
pub fn duplicate_slide(presentation: &mut Presentation, id: SlideId) -> Result<(Transaction, SlideId), EditError> {
    let index = presentation.slide_index(id).ok_or(EditError::NoSlide(id))?;
    let mut copy = presentation.slides()[index].clone();
    copy.id = SlideId(presentation.fresh_id());
    copy.attrs.section = None;
    copy.attrs.subsection = None;
    refresh(presentation, &mut copy.elements);
    let new = copy.id;
    let operations = vec![Operation::InsertSlide { index: index + 1, slide: copy }];
    Ok((transaction("Duplicate slide", operations), new))
}

/// Makes slides use a layout (or a theme, or none). The text boxes that fill a
/// placeholder the new layout has move to where it puts that placeholder; the others stay.
///
/// # Errors
///
/// [`EditError::NoSlide`] for an unknown slide, [`EditError::NoLayout`] when no layout nor
/// theme has the name.
pub fn use_layout(
    presentation: &Presentation,
    slides: &[SlideId],
    name: Option<&str>,
) -> Result<Transaction, EditError> {
    check_layout(presentation, name)?;
    let mut operations = Vec::new();
    for id in slides {
        let slide = presentation.slide(*id).ok_or(EditError::NoSlide(*id))?;
        let attrs = SlideAttrs { layout: name.map(String::from), ..slide.attrs.clone() };
        let mut changed = slide.clone();
        changed.attrs = attrs.clone();
        let layout = presentation.layout_of(&changed).unwrap_or_default();
        operations.push(Operation::SetSlideAttrs { slide: *id, attrs });
        for element in &slide.elements {
            operations.extend(fit_to(element, &layout));
        }
    }
    Ok(transaction("Change layout", operations))
}

/// The operation that puts a text box where the layout puts its placeholder, if it fills
/// one the layout places.
fn fit_to(element: &Element, layout: &Layout) -> Option<Operation> {
    let ElementKind::Text(text_box) = &element.kind else { return None };
    let placeholder = layout.placeholder(text_box.placeholder.as_deref()?)?;
    let rect = placeholder.rect?;
    if rect == element.attrs.rect {
        return None;
    }
    let attrs = ElementAttrs { rect, ..element.attrs.clone() };
    Some(Operation::SetElementAttrs { element: element.id, attrs })
}

/// Renames a layout, and the slides that use it follow.
///
/// # Errors
///
/// [`EditError::NoLayout`] when no layout has the name. A name already taken is refused
/// when the transaction is applied.
pub fn rename_layout(presentation: &Presentation, old: &str, new: &str) -> Result<Transaction, EditError> {
    let layout = presentation.layout(old).ok_or_else(|| EditError::NoLayout(old.to_string()))?;
    let renamed = Layout { name: new.to_string(), ..layout.clone() };
    let mut operations = vec![Operation::SetLayout { name: old.to_string(), layout: renamed }];
    for slide in presentation.slides().iter().filter(|slide| slide.attrs.layout.as_deref() == Some(old)) {
        let attrs = SlideAttrs { layout: Some(new.to_string()), ..slide.attrs.clone() };
        operations.push(Operation::SetSlideAttrs { slide: slide.id, attrs });
    }
    Ok(transaction("Rename layout", operations))
}

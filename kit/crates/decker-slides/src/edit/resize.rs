//! Giving the slides another size: 16:9, 4:3, a poster.
//!
//! Everything goes along, as when slides of another size are brought in: made larger or smaller as
//! one, its proportions kept, and put in the middle.

use super::{transaction, Change, EditError, Editor, Selection};
use crate::element::Element;
use crate::format::SIDE;
use crate::geometry::Size;
use crate::operation::Operation;
use crate::presentation::Settings;
use crate::reuse::Fit;

/// The operations that put elements where they go on slides of another size.
fn fitted(elements: &[Element], fit: &Fit) -> Vec<Operation> {
    let mut operations = Vec::new();
    for element in elements {
        let mut fitted = element.clone();
        fit.element(&mut fitted);
        if fitted.attrs != element.attrs {
            operations.push(Operation::SetElementAttrs { element: element.id, attrs: fitted.attrs });
        }
        if fitted.kind != element.kind {
            operations.push(Operation::SetKind { element: element.id, kind: fitted.kind });
        }
    }
    operations
}

impl Editor<'_> {
    /// Gives every slide another size, in points. What is on the slides, the layouts and the themes is
    /// made larger or smaller as one, and put in the middle.
    ///
    /// ```
    /// use decker_slides::edit::{Editor, Selection, Stamp};
    /// use decker_slides::{Presentation, Size};
    ///
    /// let mut presentation = Presentation::new();
    /// let size = Size { width: 720.0, height: 540.0 };
    /// Editor::new(&mut presentation, Stamp::default()).resize_slides(&Selection::Nothing, size)?;
    /// assert_eq!(presentation.settings.size, size);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`EditError::Unfit`] when a side is less than 24 points, or more than 14 400.
    pub fn resize_slides(&mut self, selection: &Selection, size: Size) -> Result<Change, EditError> {
        let allowed = SIDE.0..=SIDE.1;
        if !allowed.contains(&size.width) || !allowed.contains(&size.height) {
            return Err(EditError::Unfit("A slide is 24 to 14,400 points wide, and as high."));
        }
        let fit = Fit::between(self.presentation.settings.size, size);
        let settings = Settings { size, ..self.presentation.settings.clone() };
        let mut operations = vec![Operation::SetSettings { settings }];
        // The layouts and the themes first, with the elements they have, which are changed after.
        for theme in self.presentation.themes() {
            let mut changed = theme.clone();
            fit.design(&mut changed.style, &mut changed.placeholders);
            operations.push(Operation::SetTheme { name: theme.name.clone(), theme: changed });
            operations.extend(fitted(&theme.elements, &fit));
        }
        for layout in self.presentation.layouts() {
            let mut changed = layout.clone();
            fit.design(&mut changed.style, &mut changed.placeholders);
            operations.push(Operation::SetLayout { name: layout.name.clone(), layout: changed });
            operations.extend(fitted(&layout.elements, &fit));
        }
        for slide in self.presentation.slides() {
            operations.extend(fitted(&slide.elements, &fit));
        }
        self.commit(transaction("Change slide size", operations), selection.clone())
    }
}

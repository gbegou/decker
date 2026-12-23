//! Making the presentation another one: what a source view does when the person edits
//! the text of `presentation.toml`.
//!
//! The text is read as a presentation ([`crate::format::read`]), and the open one is
//! changed into it by one command, so that one undo takes the edit back. Ids are not in
//! the file, so the presentation read has ids of its own: slides, themes and layouts are
//! compared without their ids. A slide that says the same before and after is left as it
//! is, with its ids: what is selected on it stays selected, and a window need not draw
//! it again. The others are taken out and put in, with new ids.
//!
//! Slides are lined up as two lists of lines are by a program that compares texts: the
//! longest run of equal slides, in order, is kept (a "longest common subsequence").
//! Adding a slide in the middle of a hundred thus changes one slide, not fifty.

use super::slides::refresh;
use super::{transaction, Change, EditError, Editor, Selection};
use crate::element::{Element, ElementId, ElementKind};
use crate::operation::Operation;
use crate::presentation::Presentation;
use crate::slide::{Slide, SlideId};
use crate::theme::{Layout, Theme};

impl Editor<'_> {
    /// Changes the presentation into `wanted`, as one command named "Edit source". The
    /// selection after is `selection`, less what is gone.
    ///
    /// ```
    /// use decker_slides::edit::{Editor, Selection, Stamp};
    /// use decker_slides::{format, Presentation, SlideAttrs};
    /// use std::collections::BTreeSet;
    ///
    /// let mut presentation = Presentation::new();
    /// presentation.push_slide(SlideAttrs { section: Some("Tides".into()), ..SlideAttrs::default() });
    /// let first = presentation.slides()[0].id;
    /// let text = format::write(&presentation)? + "\n[[slides]]\nsection = \"Waves\"\n";
    /// let wanted = format::read(&text, &BTreeSet::new())?;
    ///
    /// let change = Editor::new(&mut presentation, Stamp::default()).rewrite(&Selection::Nothing, &wanted)?;
    /// assert_eq!(presentation.slides().len(), 2);
    /// // The first slide did not change: it keeps its id.
    /// assert_eq!(presentation.slides()[0].id, first);
    /// assert_eq!(change.undo.name, "Edit source");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`EditError::Operation`] if an operation does not apply, which would be a bug: the
    /// presentation is then unchanged.
    pub fn rewrite(&mut self, selection: &Selection, wanted: &Presentation) -> Result<Change, EditError> {
        let mut operations = Vec::new();
        if self.presentation.meta != wanted.meta {
            operations.push(Operation::SetMetadata { meta: Box::new(wanted.meta.clone()) });
        }
        if self.presentation.settings != wanted.settings {
            operations.push(Operation::SetSettings { settings: wanted.settings.clone() });
        }
        operations.extend(self.rewrite_themes(wanted.themes()));
        operations.extend(self.rewrite_layouts(wanted.layouts()));
        operations.extend(self.rewrite_slides(wanted.slides()));
        // What is said of the slides is said of those at the same places, once they are there.
        let mut rewritten = self.presentation.clone();
        rewritten.apply_all(transaction("", operations.clone()))?;
        // Slides that were changed have new ids by now, so it is said again with them.
        let nothing_new = operations.is_empty() && crate::format::same_review(self.presentation, wanted);
        if !nothing_new {
            rewritten.review_as_in(&wanted.review, wanted);
            operations.push(Operation::SetReview { review: Box::new(rewritten.review) });
        }
        self.commit(transaction("Edit source", operations), selection.clone())
    }

    /// The operations that make the themes those wanted: when they differ, all are taken
    /// out and the wanted ones put in. Themes are few; nothing finer is worth it.
    fn rewrite_themes(&mut self, wanted: &[Theme]) -> Vec<Operation> {
        let blank = |themes: &[Theme]| -> Vec<Theme> {
            themes.iter().map(|theme| Theme { elements: blanked(&theme.elements), ..theme.clone() }).collect()
        };
        if blank(self.presentation.themes()) == blank(wanted) {
            return Vec::new();
        }
        let mut operations: Vec<Operation> = self
            .presentation
            .themes()
            .iter()
            .map(|theme| Operation::RemoveTheme { name: theme.name.clone() })
            .collect();
        for (index, theme) in wanted.iter().enumerate() {
            let mut theme = theme.clone();
            refresh(self.presentation, &mut theme.elements);
            operations.push(Operation::InsertTheme { index, theme });
        }
        operations
    }

    /// The operations that make the layouts those wanted, as for the themes.
    fn rewrite_layouts(&mut self, wanted: &[Layout]) -> Vec<Operation> {
        let blank = |layouts: &[Layout]| -> Vec<Layout> {
            layouts.iter().map(|layout| Layout { elements: blanked(&layout.elements), ..layout.clone() }).collect()
        };
        if blank(self.presentation.layouts()) == blank(wanted) {
            return Vec::new();
        }
        let mut operations: Vec<Operation> = self
            .presentation
            .layouts()
            .iter()
            .map(|layout| Operation::RemoveLayout { name: layout.name.clone() })
            .collect();
        for (index, layout) in wanted.iter().enumerate() {
            let mut layout = layout.clone();
            refresh(self.presentation, &mut layout.elements);
            operations.push(Operation::InsertLayout { index, layout });
        }
        operations
    }

    /// The operations that make the slides those wanted: the slides kept are those of
    /// the longest run of equal slides; the others are taken out, then the new ones put
    /// in at their ranks, the first first (each then lands where it belongs, since all
    /// before it are in place).
    fn rewrite_slides(&mut self, wanted: &[Slide]) -> Vec<Operation> {
        let have: Vec<Slide> = self.presentation.slides().iter().map(blank_slide).collect();
        let want: Vec<Slide> = wanted.iter().map(blank_slide).collect();
        let (kept_have, kept_want) = common(&have, &want);
        let mut operations = Vec::new();
        for (index, slide) in self.presentation.slides().iter().enumerate() {
            if !kept_have[index] {
                operations.push(Operation::RemoveSlide { slide: slide.id });
            }
        }
        let replaced = replaced_by(&kept_have, &kept_want);
        for (index, slide) in wanted.iter().enumerate() {
            if kept_want[index] {
                continue;
            }
            let mut slide = slide.clone();
            slide.id = SlideId(self.presentation.fresh_id());
            refresh(self.presentation, &mut slide.elements);
            if let Some(old) = replaced[index].and_then(|rank| self.presentation.slides().get(rank)) {
                take_ids(old, &mut slide);
            }
            operations.push(Operation::InsertSlide { index, slide });
        }
        operations
    }
}

/// For each wanted slide that is new, the rank of the slide it is an edited copy of: in a
/// stretch between two slides that were kept, the first taken out goes with the first put
/// in, and so on. Someone who edits the source of a slide is still at that slide.
fn replaced_by(kept_have: &[bool], kept_want: &[bool]) -> Vec<Option<usize>> {
    let mut found = vec![None; kept_want.len()];
    let mut have = 0;
    for (want, kept) in kept_want.iter().enumerate() {
        if *kept {
            // On to the slide this one is, past those taken out before it.
            while kept_have.get(have) == Some(&false) {
                have += 1;
            }
            have += 1;
        } else if kept_have.get(have) == Some(&false) {
            found[want] = Some(have);
            have += 1;
        }
    }
    found
}

/// Gives an edited slide the id of the slide it replaces, and to its elements those of the
/// elements of the same kind at the same ranks: the slide stays shown, and what was
/// selected on it stays selected.
fn take_ids(old: &Slide, slide: &mut Slide) {
    slide.id = old.id;
    for (element, before) in slide.elements.iter_mut().zip(&old.elements) {
        // `discriminant` is which variant an enum is, without what it holds.
        if std::mem::discriminant(&element.kind) == std::mem::discriminant(&before.kind) {
            element.id = before.id;
        }
    }
}

/// A copy of a slide with every id 0: to compare what two slides say.
fn blank_slide(slide: &Slide) -> Slide {
    Slide { id: SlideId(0), elements: blanked(&slide.elements), ..slide.clone() }
}

/// Copies of elements, and of those inside them, with every id 0.
fn blanked(elements: &[Element]) -> Vec<Element> {
    elements
        .iter()
        .map(|element| {
            let mut copy = element.clone();
            copy.id = ElementId(0);
            if let ElementKind::Group(group) = &mut copy.kind {
                group.elements = blanked(&group.elements);
            }
            copy
        })
        .collect()
}

/// Which items of two lists are in their longest common run, in order: for each list, a
/// list of yes and no, one for each item.
///
/// The usual table: `longest[i][j]` is the length of the longest common run of the
/// items from `i` on in the first list and from `j` on in the second. It is filled from
/// the ends, then walked from the start.
fn common<T: PartialEq>(first: &[T], second: &[T]) -> (Vec<bool>, Vec<bool>) {
    let (n, m) = (first.len(), second.len());
    let mut longest = vec![vec![0usize; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            longest[i][j] = if first[i] == second[j] {
                longest[i + 1][j + 1] + 1
            } else {
                longest[i + 1][j].max(longest[i][j + 1])
            };
        }
    }
    let (mut in_first, mut in_second) = (vec![false; n], vec![false; m]);
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if first[i] == second[j] {
            in_first[i] = true;
            in_second[j] = true;
            i += 1;
            j += 1;
        } else if longest[i + 1][j] >= longest[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    (in_first, in_second)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edited_slide_is_the_one_it_replaces() {
        // The second of three was edited; the last was edited and one was added after it.
        assert_eq!(replaced_by(&[true, false, true], &[true, false, true]), [None, Some(1), None]);
        assert_eq!(replaced_by(&[true, false], &[true, false, false]), [None, Some(1), None]);
        // One was taken out: nothing took its place.
        assert_eq!(replaced_by(&[true, false, true], &[true, true]), [None, None]);
    }

    #[test]
    fn the_longest_common_run_is_kept() {
        let (first, second) = common(&[1, 2, 3, 4], &[1, 3, 5, 4]);
        assert_eq!(first, [true, false, true, true]);
        assert_eq!(second, [true, true, false, true]);
        assert_eq!(common::<u8>(&[], &[7]), (vec![], vec![false]));
    }
}

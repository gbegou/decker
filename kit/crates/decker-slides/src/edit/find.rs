//! Finding words in a presentation, and replacing them; the twin of a document's
//! (`decker_doc::edit::Query`, whose rules say what is a find).
//!
//! The words are looked for in every text of the slides and in the speaker notes (see
//! [`Presentation::texts`]). A formula, a citation, a listing or a figure drawn by code is not
//! text.

use decker_doc::edit::{in_place_of, Query};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{transaction, Change, EditError, Editor, Position, Selection};
use crate::operation::Operation;
use crate::presentation::{Container, Presentation};
use crate::site::SlideSite;
use crate::slide::SlideId;

/// A stretch of a text of a slide: where some words were found.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct SlideSpan {
    /// The slide.
    pub slide: SlideId,
    /// Which of its texts.
    pub site: SlideSite,
    /// The place it starts at.
    pub start: usize,
    /// The place after its last character.
    pub end: usize,
}

impl Presentation {
    /// Every place where the words of a query are, in reading order.
    ///
    /// ```
    /// use decker_doc::edit::Query;
    /// use decker_slides::edit::{Command, Editor, Selection, Stamp};
    /// use decker_slides::{Container, Presentation, SlideAttrs, SlideSite};
    /// use decker_text::Text;
    ///
    /// let mut presentation = Presentation::new();
    /// let slide = presentation.push_slide(SlideAttrs::default());
    /// let notes = Command::SetNotes(Text::plain("Show the tank."));
    /// Editor::new(&mut presentation, Stamp::default()).run(notes, &Selection::on(Container::Slide(slide)))?;
    ///
    /// let found = presentation.find(&Query { words: "Tank".into(), ..Query::default() });
    /// assert_eq!(found[0].site, SlideSite::Notes { slide });
    /// assert_eq!((found[0].start, found[0].end), (9, 13));
    /// # Ok::<(), decker_slides::edit::EditError>(())
    /// ```
    pub fn find(&self, query: &Query) -> Vec<SlideSpan> {
        let mut found = Vec::new();
        for text in self.texts() {
            for place in query.places_in(text.text) {
                found.push(SlideSpan {
                    slide: text.slide,
                    site: text.site.clone(),
                    start: place.start,
                    end: place.end,
                });
            }
        }
        found
    }
}

/// Where the selection is after finds were replaced, one after the other. A find that was selected
/// is not any more: the caret is behind the new words, so that typing takes nothing away.
fn followed(selection: &Selection, operations: &[Operation]) -> Selection {
    let Selection::Text { to: place, .. } = selection else { return selection.clone() };
    let mut place = place.clone();
    for operation in operations {
        let Operation::ReplaceText { element, part, start, end, with } = operation else { continue };
        if place.element != *element || place.part != *part || place.offset <= *start {
            continue;
        }
        // Inside what was replaced: where it was, or at the end of what is there now.
        place.offset = if place.offset >= *end {
            place.offset - (end - start) + with.len()
        } else {
            place.offset.min(start + with.len())
        };
    }
    Selection::caret(place)
}

impl Editor<'_> {
    /// Puts words in the place of a stretch that was found, with the style of the first character
    /// they replace. The caret goes after them; for the notes, their slide is shown.
    ///
    /// # Errors
    ///
    /// [`EditError`] if the stretch is not in the presentation.
    pub fn replace_found(&mut self, span: &SlideSpan, with: &str) -> Result<Change, EditError> {
        let operation = self.replacing(span, with)?;
        let selection = match &span.site {
            SlideSite::Element { element, part } => {
                let offset = span.start + with.chars().count();
                Selection::caret(Position { element: *element, part: part.clone(), offset })
            }
            SlideSite::Notes { slide } => Selection::on(Container::Slide(*slide)),
        };
        self.commit(transaction("Replace", vec![operation]), selection)
    }

    /// Puts words in the place of every find of a query, as one step to undo.
    ///
    /// # Errors
    ///
    /// None is expected: the stretches are found in the presentation itself.
    pub fn replace_all(&mut self, selection: &Selection, query: &Query, with: &str) -> Result<Change, EditError> {
        let mut operations = Vec::new();
        // From the last find to the first: replacing one moves what follows it in the same
        // text, never what comes before.
        for span in self.presentation.find(query).iter().rev() {
            operations.push(self.replacing(span, with)?);
        }
        let selection = followed(selection, &operations);
        self.commit(transaction("Replace all", operations), selection)
    }

    /// The operation that puts words in the place of a stretch.
    fn replacing(&self, span: &SlideSpan, with: &str) -> Result<Operation, EditError> {
        let gone = EditError::Unfit("This text is no longer in the presentation.");
        let (text, _) = self.presentation.text_at(&span.site).ok_or(gone.clone())?;
        let (start, end) = (span.start, span.end);
        let with = in_place_of(&text.slice(start..end).map_err(|_| gone)?, with);
        Ok(match &span.site {
            SlideSite::Element { element, part } => {
                Operation::ReplaceText { element: *element, part: part.clone(), start, end, with }
            }
            SlideSite::Notes { slide } => Operation::ReplaceNotes { slide: *slide, start, end, with },
        })
    }
}

#[cfg(test)]
mod tests {
    use decker_text::Text;

    use super::*;
    use crate::edit::{Command, NewElement, Stamp};
    use crate::element::Part;
    use crate::slide::SlideAttrs;

    /// A slide with a text box, "A tank, two tanks.", and notes, "Show the tank."
    fn presentation() -> (Presentation, SlideId, Selection) {
        let mut presentation = Presentation::new();
        let slide = presentation.push_slide(SlideAttrs::default());
        let on = Selection::on(Container::Slide(slide));
        let mut editor = Editor::new(&mut presentation, Stamp::default());
        let new = Command::InsertElement { what: NewElement::Text, rect: None };
        let caret = editor.run(new, &on).expect("a text box").selection;
        editor.run(Command::Insert(Text::plain("A tank, two tanks.")), &caret).expect("typed");
        editor.run(Command::SetNotes(Text::plain("Show the tank.")), &on).expect("notes");
        (presentation, slide, caret)
    }

    /// A query for these words, capitals not counting.
    fn query(words: &str) -> Query {
        Query { words: words.into(), ..Query::default() }
    }

    #[test]
    fn words_are_found_in_the_boxes_then_in_the_notes() {
        let (presentation, slide, caret) = presentation();
        let element = caret.element_ids()[0];
        let site = SlideSite::Element { element, part: Part::Paragraph(0) };
        let found = presentation.find(&query("Tank"));
        assert_eq!(
            found,
            [
                SlideSpan { slide, site: site.clone(), start: 2, end: 6 },
                SlideSpan { slide, site, start: 12, end: 16 },
                SlideSpan { slide, site: SlideSite::Notes { slide }, start: 9, end: 13 },
            ]
        );
        assert_eq!(presentation.find(&Query { whole_words: true, ..query("tank") }).len(), 2);
        assert!(presentation.find(&query("")).is_empty());
    }

    #[test]
    fn all_finds_are_replaced_in_one_step_and_undone_in_one() {
        let (mut presentation, slide, caret) = presentation();
        let before = presentation.clone();
        let all = Command::ReplaceAll { query: query("tank"), with: "basin".into() };
        let Selection::Text { to, .. } = caret else { panic!("a caret") };
        let end = Selection::caret(Position { offset: "A tank, two tanks.".len(), ..to });
        let change = Editor::new(&mut presentation, Stamp::default()).run(all, &end).expect("replaced");
        assert_eq!(presentation.slides()[0].title(), "A basin, two basins.");
        assert_eq!(presentation.slide(slide).expect("the slide").notes.to_plain(), "Show the basin.");
        // It still is at the end.
        let Selection::Text { to, .. } = change.selection.clone() else { panic!("a caret") };
        assert_eq!(to.offset, "A basin, two basins.".len());
        presentation.apply_all(change.undo).expect("undone");
        assert_eq!(presentation, before);
    }

    #[test]
    fn one_find_is_replaced_with_the_caret_after_it_and_one_that_is_gone_is_refused() {
        let (mut presentation, _, _) = presentation();
        let found = presentation.find(&query("tank"));
        let mut editor = Editor::new(&mut presentation, Stamp::default());
        let change = editor.replace_found(&found[0], "basin").expect("replaced");
        let Selection::Text { to, .. } = change.selection else { panic!("a caret") };
        assert_eq!(to.offset, 7);
        let gone = SlideSpan { end: 90, ..found[1].clone() };
        assert!(editor.replace_found(&gone, "basin").is_err());
        assert_eq!(presentation.slides()[0].title(), "A basin, two tanks.");
    }
}

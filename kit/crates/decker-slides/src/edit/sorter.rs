//! Commands on whole slides, as the sorter and the slide's inspector give them: adding,
//! copying, removing and moving slides, their layout, their attributes, their notes.
//!
//! The slides are those chosen in the sorter, or the slide shown (see
//! [`Selection::slides`]).

use decker_doc::{HANDOUT, TALK};
use decker_text::{Paint, Text};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    add_preset_slide, add_slide, duplicate_slide, transaction, use_layout, Change, EditError, Editor, NewSlide,
    Position, Selection,
};
use crate::editions::DRAFT;
use crate::element::ElementKind;
use crate::operation::{Operation, Transaction};
use crate::slide::{SlideAttrs, SlideId, Transition};

/// One change to the attributes of slides: what the slide's inspector sets.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum SlideChange {
    /// The name of the slide; empty for none.
    Name(String),
    /// The section it starts, or none.
    Section(Option<String>),
    /// The subsection it starts, or none.
    Subsection(Option<String>),
    /// Its background color; `None` for its layout's.
    Background(Option<Paint>),
    /// How it comes in.
    Transition(Transition),
    /// The tags of the editions it is in; none for all of them.
    Only(Vec<String>),
}

impl SlideChange {
    /// Makes the change to the attributes of a slide.
    fn make(&self, attrs: &mut SlideAttrs) {
        match self {
            SlideChange::Name(name) => attrs.name.clone_from(name),
            SlideChange::Section(section) => attrs.section.clone_from(section),
            SlideChange::Subsection(subsection) => attrs.subsection.clone_from(subsection),
            SlideChange::Background(color) => attrs.background = *color,
            SlideChange::Transition(transition) => attrs.transition = *transition,
            SlideChange::Only(tags) => attrs.only = decker_doc::tags_in(tags),
        }
    }
}

impl Editor<'_> {
    /// The slides a command acts on, with their ranks, in the order of the presentation.
    fn chosen_slides(&self, selection: &Selection) -> Result<Vec<(usize, SlideId)>, EditError> {
        let mut chosen = Vec::new();
        for id in selection.slides(self.presentation) {
            let rank = self.presentation.slide_index(id).ok_or(EditError::NoSlide(id))?;
            if !chosen.contains(&(rank, id)) {
                chosen.push((rank, id));
            }
        }
        if chosen.is_empty() {
            return Err(EditError::Unfit("Select a slide first."));
        }
        chosen.sort_unstable();
        Ok(chosen)
    }

    /// Adds a slide after those selected (at the end when none is), using a layout or a
    /// theme by name: one empty text box for each of its placeholders. The caret is
    /// then in the first of them (the title); a slide without any is selected.
    ///
    /// # Errors
    ///
    /// [`EditError::NoLayout`] when no layout nor theme has the name.
    pub fn add_slide(&mut self, selection: &Selection, layout: Option<&str>) -> Result<Change, EditError> {
        let index = match self.chosen_slides(selection) {
            Ok(chosen) => chosen.last().map_or(0, |(rank, _)| rank + 1),
            Err(_) => self.presentation.slides().len(),
        };
        let (adding, slide) = add_slide(self.presentation, index, layout)?;
        let selection = first_text(&adding).unwrap_or(Selection::Slides(vec![slide]));
        self.commit(adding, selection)
    }

    /// Adds a slide made for a purpose (an outline, the start of a section, the references)
    /// after those selected, as [`Editor::add_slide`] adds a plain one.
    ///
    /// # Errors
    ///
    /// As [`Editor::add_slide`].
    pub fn add_preset_slide(
        &mut self,
        selection: &Selection,
        layout: Option<&str>,
        what: &NewSlide,
    ) -> Result<Change, EditError> {
        let index = match self.chosen_slides(selection) {
            Ok(chosen) => chosen.last().map_or(0, |(rank, _)| rank + 1),
            Err(_) => self.presentation.slides().len(),
        };
        let (adding, slide) = add_preset_slide(self.presentation, index, layout, what)?;
        // The title of a section is there to be typed over; those of the others are right.
        let title = first_text(&adding).filter(|_| matches!(what, NewSlide::Section(_)));
        let selection = title.unwrap_or(Selection::Slides(vec![slide]));
        let change = self.commit(adding, selection)?;
        Ok(Change { selection: self.whole_paragraph(change.selection), ..change })
    }

    /// The selection stretched over the paragraph its caret is in; any other as it is.
    fn whole_paragraph(&self, selection: Selection) -> Selection {
        let Selection::Text { from, to } = selection else { return selection };
        let text = self.presentation.element(to.element).and_then(|element| element.kind.text(&to.part));
        let end = text.map_or(to.offset, |text| text.len());
        Selection::Text { from: Position { offset: 0, ..from }, to: Position { offset: end, ..to } }
    }

    /// Copies the slides selected, each copy after its slide; the copies are selected
    /// after.
    ///
    /// # Errors
    ///
    /// [`EditError::Unfit`] when no slide is selected.
    pub fn duplicate_slides(&mut self, selection: &Selection) -> Result<Change, EditError> {
        let mut operations = Vec::new();
        let mut copies = Vec::new();
        // From the last: a copy put after a slide does not move those before it, whose
        // ranks are worked out now.
        for (_, id) in self.chosen_slides(selection)?.into_iter().rev() {
            let (copying, copy) = duplicate_slide(self.presentation, id)?;
            operations.extend(copying.operations);
            copies.insert(0, copy);
        }
        self.commit(transaction("Duplicate slide", operations), Selection::Slides(copies))
    }

    /// Removes the slides selected. The slide that takes the place of the first is
    /// selected after. A presentation keeps one slide at least.
    ///
    /// # Errors
    ///
    /// [`EditError::LastSlide`] when every slide is selected.
    pub fn delete_slides(&mut self, selection: &Selection) -> Result<Change, EditError> {
        self.remove_slides(selection, "Delete")
    }

    /// Removes the slides selected, under a name: "Delete", or "Cut".
    pub(super) fn remove_slides(&mut self, selection: &Selection, name: &str) -> Result<Change, EditError> {
        let chosen = self.chosen_slides(selection)?;
        let is_chosen = |id: &SlideId| chosen.iter().any(|(_, own)| own == id);
        let left: Vec<SlideId> =
            self.presentation.slides().iter().map(|slide| slide.id).filter(|id| !is_chosen(id)).collect();
        if left.is_empty() {
            return Err(EditError::LastSlide);
        }
        let first = chosen.first().map_or(0, |(rank, _)| *rank);
        let next = left[first.min(left.len() - 1)];
        let operations = chosen.iter().map(|(_, id)| Operation::RemoveSlide { slide: *id }).collect();
        self.commit(transaction(name, operations), Selection::Slides(vec![next]))
    }

    /// Moves the slides selected together to a rank: they keep their order and the first
    /// of them is at `to` after the move (at the end when `to` is past it). A drag in the
    /// sorter. The selection stays.
    ///
    /// # Errors
    ///
    /// [`EditError::Unfit`] when no slide is selected.
    pub fn move_slides(&mut self, selection: &Selection, to: usize) -> Result<Change, EditError> {
        let chosen: Vec<SlideId> = self.chosen_slides(selection)?.into_iter().map(|(_, id)| id).collect();
        let all: Vec<SlideId> = self.presentation.slides().iter().map(|slide| slide.id).collect();
        let mut wanted: Vec<SlideId> = all.iter().copied().filter(|id| !chosen.contains(id)).collect();
        let to = to.min(wanted.len());
        // `splice` puts a list in place of a range of another: here, of the empty range
        // at `to`.
        wanted.splice(to..to, chosen);
        // The moves are worked out on a copy of the order, rank by rank from the first.
        let mut current = all;
        let mut operations = Vec::new();
        for (index, id) in wanted.iter().enumerate() {
            if current[index] != *id {
                current.retain(|own| own != id);
                current.insert(index, *id);
                operations.push(Operation::MoveSlide { slide: *id, to: index });
            }
        }
        self.commit(transaction("Move slides", operations), selection.clone())
    }

    /// Makes the slides selected use a layout, a theme, or none (see [`use_layout`]).
    ///
    /// # Errors
    ///
    /// As [`use_layout`], and [`EditError::Unfit`] when no slide is selected.
    pub fn use_layout(&mut self, selection: &Selection, name: Option<&str>) -> Result<Change, EditError> {
        let slides: Vec<SlideId> = self.chosen_slides(selection)?.into_iter().map(|(_, id)| id).collect();
        let changing = use_layout(self.presentation, &slides, name)?;
        self.commit(changing, selection.clone())
    }

    /// Changes an attribute of the slides selected: name, section, background,
    /// transition, editions.
    ///
    /// # Errors
    ///
    /// [`EditError::Unfit`] when no slide is selected.
    pub fn change_slides(&mut self, selection: &Selection, change: &SlideChange) -> Result<Change, EditError> {
        let mut operations = Vec::new();
        for (_, id) in self.chosen_slides(selection)? {
            let old = &self.presentation.slide(id).ok_or(EditError::NoSlide(id))?.attrs;
            let mut attrs = old.clone();
            change.make(&mut attrs);
            if &attrs != old {
                operations.push(Operation::SetSlideAttrs { slide: id, attrs });
            }
        }
        self.commit(transaction("Change slide", operations), selection.clone())
    }

    /// Gives a tag another name on every slide and in the editions.
    ///
    /// # Errors
    ///
    /// [`EditError::Unfit`] when the new name is empty, or one of the two is a tag that decker gives a meaning to.
    pub fn rename_tag(&mut self, selection: &Selection, from: &str, to: &str) -> Result<Change, EditError> {
        let to = decker_doc::tags_in([to]).into_iter().next().ok_or(EditError::Unfit("A tag needs a name."))?;
        let is_own = |tag: &str| ![TALK, HANDOUT, DRAFT].contains(&tag);
        if !is_own(from) || !is_own(&to) {
            return Err(EditError::Unfit("The tags talk, handout and draft keep their names."));
        }
        let mut meta = self.presentation.meta.clone();
        meta.rename_tag(from, &to);
        let mut operations = vec![Operation::SetMetadata { meta: Box::new(meta) }];
        for slide in self.presentation.slides().iter().filter(|slide| slide.attrs.only.iter().any(|tag| tag == from)) {
            let only = decker_doc::renamed_tag(&slide.attrs.only, from, &to);
            operations
                .push(Operation::SetSlideAttrs { slide: slide.id, attrs: SlideAttrs { only, ..slide.attrs.clone() } });
        }
        self.commit(transaction("Rename tag", operations), selection.clone())
    }

    /// Gives the slide selected (the first, when several are) new speaker notes.
    ///
    /// # Errors
    ///
    /// [`EditError::Unfit`] when no slide is selected.
    pub fn set_notes(&mut self, selection: &Selection, notes: Text) -> Result<Change, EditError> {
        let chosen = self.chosen_slides(selection)?;
        let Some(&(_, slide)) = chosen.first() else { return Err(EditError::Unfit("Select a slide first.")) };
        let end = self.presentation.slide(slide).map_or(0, |found| found.notes.len());
        let operations = vec![Operation::ReplaceNotes { slide, start: 0, end, with: notes }];
        self.commit(transaction("Edit speaker notes", operations), selection.clone())
    }
}
/// The caret in the first text box of the slide a transaction adds, which is its title on
/// most layouts: what one does with a new slide is type.
fn first_text(adding: &Transaction) -> Option<Selection> {
    let Some(Operation::InsertSlide { slide, .. }) = adding.operations.first() else { return None };
    let text = slide.elements.iter().find(|element| matches!(element.kind, ElementKind::Text(_)))?;
    Some(Selection::caret(Position::paragraph(text.id, 0, 0)))
}

//! What an assistant needs of an open presentation: a whole request made as one step of
//! undo. The same as a document's (`open/assistant.rs`).

use decker_slides::edit::{Command, Draft, EditError, Editor, ReviewCommand, Selection, Stamp};
use decker_slides::{BroughtFormatting, SlideId};
use decker_typeset::slides::{typeset, Options, Pages, Typeset};
use decker_typeset::Engine;

use super::carry::Carried;
use super::reuse::ReuseError;
use super::shown::SlidePage;
use super::OpenPresentation;

/// What is said of a slide the proposals leave out.
const NO_PAGE: &str = "The proposed changes delete this slide.";

impl OpenPresentation {
    /// Makes the changes of a draft of this presentation, as one step of undo called `name`, or
    /// `propose`s them: they then wait for the person's decision (the draft must be one of the
    /// presentation as proposed). Says whether anything changed. What is selected stays
    /// selected, less what is gone.
    ///
    /// # Errors
    ///
    /// [`EditError`] when the draft is not one of this presentation.
    pub fn take_draft(&mut self, name: &str, draft: Draft, author: &str, propose: bool) -> Result<bool, EditError> {
        if draft.is_empty() {
            return Ok(false);
        }
        let before = self.selection.clone();
        let stamp = Stamp { author: author.to_string(), date: crate::clock::now() };
        let mut editor = Editor::new(&mut self.presentation, stamp);
        let mut change = if propose {
            // A proposal says who made it beside what it does.
            let label = name.strip_prefix(author).and_then(|rest| rest.strip_prefix(": ")).unwrap_or(name);
            editor.propose(label, &draft, &before)?
        } else {
            editor.make(name, draft, &before)?
        };
        change.undo.name = name.to_string();
        self.history.did(change.undo, before, false);
        self.selection = change.selection;
        self.changed();
        Ok(true)
    }

    /// Runs commands of review signed by someone else than the person whose presentation it is,
    /// as one step of undo called `name`.
    ///
    /// # Errors
    ///
    /// As [`OpenPresentation::run`]: the commands before the one refused stay made, and can be
    /// undone.
    pub fn review_signed(&mut self, name: &str, commands: Vec<ReviewCommand>, author: &str) -> Result<(), EditError> {
        let (depth, person) = (self.history.depth(), std::mem::replace(&mut self.author, author.to_string()));
        let done = commands.into_iter().try_for_each(|command| self.run(Command::Review(command)));
        self.author = person;
        self.history.join_since(depth, name);
        done
    }

    /// Gives the last step of undo another name, as [`crate::OpenDocument::name_last_step`] does.
    pub fn name_last_step(&mut self, name: &str) {
        let depth = self.history.depth();
        if depth > 0 {
            self.history.join_since(depth - 1, name);
        }
    }

    /// Brings slides of another presentation, by rank from 0, after the slide `after` or at the
    /// end, as one step of undo called `name`. What the person selected stays so.
    ///
    /// # Errors
    ///
    /// As [`OpenPresentation::bring_slides`].
    pub fn bring_named(
        &mut self,
        name: &str,
        from: &OpenPresentation,
        ranks: &[usize],
        formatting: BroughtFormatting,
        after: Option<SlideId>,
    ) -> Result<Carried, ReuseError> {
        let (depth, selected) = (self.history.depth(), self.selection.clone());
        let place = after.map_or(Selection::Nothing, |slide| Selection::Slides(vec![slide]));
        let carried = self.bring_slides_to(Some(place), from, ranks, formatting)?;
        self.history.join_since(depth, name);
        self.selection = selected;
        Ok(carried)
    }

    /// Takes the layouts and themes of another presentation, as one step of undo called `name`.
    ///
    /// # Errors
    ///
    /// As [`OpenPresentation::apply_layouts`].
    pub fn apply_layouts_named(&mut self, name: &str, from: &OpenPresentation) -> Result<Carried, ReuseError> {
        let depth = self.history.depth();
        let carried = self.apply_layouts(from)?;
        self.history.join_since(depth, name);
        Ok(carried)
    }

    /// A slide as it would be with every change proposed, as a page to draw. The whole is typeset, so that its number and what refers to other
    /// slides are right.
    ///
    /// # Errors
    ///
    /// A sentence, when there is no such slide then, or Typst refuses the presentation.
    pub fn proposed_page(&self, engine: &Engine, slide: SlideId) -> Result<SlidePage, String> {
        let (done, index) = self.typeset_proposed(engine, slide)?;
        let page = crate::view::page(&done.compiled, index).ok_or_else(|| NO_PAGE.to_string())?;
        Ok(SlidePage { slide, page })
    }

    /// The same as a PNG picture, of `pixels` to the point.
    ///
    /// # Errors
    ///
    /// As [`OpenPresentation::proposed_page`].
    pub fn proposed_png(&self, engine: &Engine, slide: SlideId, pixels: f32) -> Result<Vec<u8>, String> {
        let (done, index) = self.typeset_proposed(engine, slide)?;
        done.compiled.png(index, pixels).ok_or_else(|| NO_PAGE.to_string())
    }

    /// Typesets the presentation as proposed, and finds the page of a slide.
    fn typeset_proposed(&self, engine: &Engine, slide: SlideId) -> Result<(Typeset, usize), String> {
        let (proposed, _) = self.presentation.as_proposed();
        let index = proposed.slide_index(slide).ok_or(NO_PAGE)?;
        let (files, options) = self.typesetting();
        let options = Options { pages: Pages::Slides, ..options };
        let done = typeset(engine, &proposed, &files, &options).map_err(|error| error.to_string())?;
        Ok((done, index))
    }

    /// The name of the step that undo would take back; `None` when there is none.
    pub fn undo_name(&self) -> Option<&str> {
        self.history.undo_name()
    }

    /// The name of the step that redo would do again; `None` when there is none.
    pub fn redo_name(&self) -> Option<&str> {
        self.history.redo_name()
    }
}

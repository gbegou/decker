//! What can be done to an open presentation, and what a window is told of it: commands,
//! the selection, undo, its source, copying, its pages.
//!
//! [`OpenPresentation`] is one type, whose methods are in several files: these are the ones every
//! window uses. A change goes one way: [`OpenPresentation::run`] has the command made by the
//! crate `decker-slides`, keeps what undoes it, takes the new selection, and notes that the
//! pages are out of date. Nothing is typeset yet: the thread (`worker.rs`) does it when it has read
//! all that waits, so that ten quick commands cost one typesetting.
//!
//! What a window is then told is in two sizes: a [`SlideShown`] for what a mere selection changes (the
//! frames, the caret), at once; a [`SlideDelta`] with the pages that differ, after typesetting.

use std::sync::Arc;
use std::time::Instant;

use decker_doc::{Audience, Diagnostic, EVERYTHING};
use decker_slides::edit::{Clipboard, Command, EditError, Editor, NewElement, Selection, Stamp};
use decker_slides::{format, Container, Slide, SlideId};
use decker_typeset::slides::{design_frames, frames};
use decker_typeset::Engine;

use super::called::{as_first_slide, follow_first_slide};
use super::editions::editions;
use super::outputs::asked;
use super::shown::{ElementFrame, SlideDelta, SlideLayers, SlidePage, SlideShown};
use super::typing::follows;
use super::unread::unread;
use super::unseen::unseen;
use super::view::{Asked, PresentedEdition, SlideView};
use super::whole::{SlideJob, SlideWhole};
use super::{parse, OpenPresentation, SlideStepped, Typing};
use crate::copied::CopyOf;
use crate::folder::FolderError;
use crate::history::may_step;
use crate::open::{NotCopied, TYPING_PAUSE};
use crate::view::PageView;
use crate::whole::State;

/// The most slides a presentation has to be typeset whole at every change: that takes no longer
/// than one slide alone, or hardly.
const SHORT: usize = 10;

/// Why a source was not taken as the presentation.
#[derive(Debug, thiserror::Error)]
pub enum SlideSourceError {
    /// The text cannot be read as a presentation.
    #[error(transparent)]
    Read(#[from] FolderError),
    /// The presentation cannot be written as text.
    #[error(transparent)]
    Write(#[from] format::FormatError),
    /// The presentation could not be changed into the one that was read.
    #[error(transparent)]
    Edit(#[from] EditError),
}

impl OpenPresentation {
    /// A command as it was asked, a new picture with the size it has in its file, so that its
    /// box has its proportions. A file that cannot be read is left without: the page says so.
    #[must_use]
    pub fn measured(&mut self, engine: &Engine, mut command: Command) -> Command {
        if let Command::InsertElement { what: NewElement::Picture { source, size: size @ None }, rect: None } =
            &mut command
        {
            *size = self.picture_size(engine, source);
        }
        command
    }

    /// Runs an editing command on what is selected. The selection is then what the
    /// command left selected.
    ///
    /// Typing and deleting in a text ([`Command::is_typing`]) right after typing, where
    /// it left the caret and without a pause, is one step of undo with it.
    ///
    /// # Errors
    ///
    /// [`EditError`] when the command does not apply; nothing changes then.
    pub fn run(&mut self, command: Command) -> Result<(), EditError> {
        // A change of style at a bare caret changes no text: it is kept for the letters
        // typed next at that caret.
        if let Command::Restyle(change) = &command {
            if self.restyle_caret(change) {
                return Ok(());
            }
        }
        let before = self.selection.clone();
        let typing = command.is_typing(&before);
        let continues = typing
            && self
                .typing
                .as_ref()
                .is_some_and(|last| follows(&last.selection, &before) && last.at.elapsed() < TYPING_PAUSE);
        let stamp = Stamp { author: self.author.clone(), date: crate::clock::now() };
        let called = typing && as_first_slide(&self.presentation);
        let mut change = Editor::new(&mut self.presentation, stamp).run(command, &before)?;
        if let Some(back) = called.then(|| follow_first_slide(&mut self.presentation)).flatten() {
            // Undone with the letters, and before them: the last done first.
            change.undo.operations.splice(..0, back.operations);
        }
        self.history.did(change.undo, before, continues);
        self.selection = change.selection;
        self.forget_caret_style();
        self.changed();
        // After `changed`, which ends a run of typing: this command starts or continues
        // one.
        self.typing = typing.then(|| Typing { selection: self.selection.clone(), at: Instant::now() });
        Ok(())
    }

    /// Selects something else: what the canvas, the sorter or a panel chose. What is
    /// no longer in the presentation is left out. Gives what to draw of it.
    pub fn select(&mut self, selection: &Selection) -> SlideShown {
        self.selection = selection.kept(&self.presentation);
        self.forget_caret_style();
        // Typing somewhere else starts another step of undo.
        self.typing = None;
        self.shown()
    }

    /// Undoes the last command, and selects again what was selected before it. Says
    /// whether there was something to undo.
    ///
    /// # Errors
    ///
    /// See [`super::SlideHistory::undo`]; [`EditError::File`] when the step is about a file that another
    /// program wrote since, or that cannot be written.
    pub fn undo(&mut self) -> Result<bool, EditError> {
        may_step(&self.folder, self.history.files_to_step(true), true).map_err(EditError::File)?;
        let stepped = self.history.undo(&mut self.presentation, self.selection.clone())?;
        self.stepped(stepped)
    }

    /// Does again the last command undone.
    ///
    /// # Errors
    ///
    /// As [`OpenPresentation::undo`].
    pub fn redo(&mut self) -> Result<bool, EditError> {
        may_step(&self.folder, self.history.files_to_step(false), false).map_err(EditError::File)?;
        let stepped = self.history.redo(&mut self.presentation, self.selection.clone())?;
        self.stepped(stepped)
    }

    /// Notes an undo or a redo that was done, and writes the files of the step. Says whether there
    /// was one.
    fn stepped(&mut self, stepped: Option<SlideStepped>) -> Result<bool, EditError> {
        let Some(stepped) = stepped else { return Ok(false) };
        for (name, content) in &stepped.files {
            self.folder.put_beside(name, content.as_deref()).map_err(|error| EditError::File(error.to_string()))?;
        }
        if !stepped.files.is_empty() {
            self.read_notations_again();
        }
        self.selection = stepped.selection;
        self.changed();
        Ok(true)
    }

    /// Notes that the presentation changed.
    pub(super) fn changed(&mut self) {
        self.revision += 1;
        self.typing = None;
        // The list of bibliography files is part of the title block: a command may
        // have changed it.
        let named = self.companions.bibliography.iter().map(|bibliography| &bibliography.name);
        if !named.eq(&self.presentation.meta.bibliography) {
            self.companions.read_bibliography(&self.folder, &self.presentation.meta.bibliography);
            self.seen = self.stamps();
        }
    }

    /// The presentation as source: the text of `presentation.toml` that saving would
    /// write now.
    ///
    /// # Errors
    ///
    /// [`format::FormatError`] when a value cannot be written (a number that is not
    /// one).
    pub fn source(&self) -> Result<String, format::FormatError> {
        format::write(&self.presentation)
    }

    /// Makes the presentation the one `text` describes, as one command that undo takes
    /// back (see [`Editor::rewrite`]). Says whether anything changed.
    ///
    /// # Errors
    ///
    /// [`SlideSourceError::Read`] when the text is not a presentation; nothing changes
    /// then.
    pub fn set_source(&mut self, text: &str) -> Result<bool, SlideSourceError> {
        let wanted = parse(&self.folder, text, &self.companions)?;
        let before = self.selection.clone();
        let stamp = Stamp { author: self.author.clone(), date: crate::clock::now() };
        let change = Editor::new(&mut self.presentation, stamp).rewrite(&before, &wanted)?;
        self.presentation.put_right.clone_from(&wanted.put_right);
        if change.undo.operations.is_empty() {
            return Ok(false);
        }
        self.history.did(change.undo, before, false);
        self.selection = change.selection;
        self.changed();
        Ok(true)
    }

    /// A copy of what is selected, for the clipboard: the slides, the elements or the
    /// text. Its plain text, for other programs, is [`Clipboard::to_plain`].
    ///
    /// `viewed` is the edition the window shows: of several slides, those it has not are not copied, except when it has
    /// none of them.
    ///
    /// # Errors
    ///
    /// [`EditError::Unfit`] when nothing, or a caret only, is selected.
    pub fn copy(&self, viewed: Option<&str>) -> Result<(Clipboard, NotCopied), EditError> {
        let all = Clipboard::copy(&self.presentation, &self.selection)?;
        let editions = self.presentation.editions();
        let viewed = editions.iter().find(|one| Some(one.id.as_str()) == viewed && one.id != EVERYTHING);
        let (Clipboard::Slides(slides), Some(viewed)) = (&all, viewed) else {
            return Ok((all, NotCopied::default()));
        };
        let shown: Vec<Slide> =
            slides.iter().filter(|slide| slide.attrs.readers().are_of(&viewed.shows)).cloned().collect();
        let (parts, is_dimmed) = (slides.len() - shown.len(), shown.is_empty());
        if is_dimmed {
            return Ok((all, NotCopied { parts: 0, is_dimmed }));
        }
        Ok((Clipboard::Slides(shown), NotCopied { parts, is_dimmed }))
    }

    /// What to draw of the selection: the slide it is on, the frames of that slide's
    /// elements, and the caret and selected letters of a text (on the pages as last
    /// typeset).
    pub fn shown(&mut self) -> SlideShown {
        let container = self.selection.container(&self.presentation);
        let slide = match container {
            Some(Container::Slide(slide)) => Some(slide),
            _ => None,
        };
        let found = match (slide, &container) {
            (Some(slide), _) => frames(&self.presentation, slide, None),
            (None, Some(design)) => design_frames(&self.presentation, design),
            (None, None) => Vec::new(),
        };
        let frames = found.into_iter().map(ElementFrame::from).collect();
        let text = slide.and_then(|slide| self.text_shown(slide));
        SlideShown { revision: self.revision, selection: self.selection.clone(), slide, frames, text }
    }

    /// Typesets the presentation as it is now and gives what a window needs to show
    /// it: the pages of the slides that changed, the selection, the diagnostics.
    pub fn refresh(&mut self, engine: &Engine) -> SlideDelta {
        if !self.is_settled() {
            let whole = self.job().run(engine);
            self.take(whole);
        }
        self.delta(engine)
    }

    /// Whether the pages show the presentation as it is now, typeset whole.
    pub(crate) fn is_settled(&self) -> bool {
        self.view.shows(self.state())
    }

    /// Whether the presentation is so short that it is typeset whole at every change.
    pub(crate) fn is_short(&self) -> bool {
        self.presentation.slides().len() <= SHORT
    }

    /// Notes that something may have changed the pages without changing the presentation (a
    /// picture of its folder): they are typeset again.
    pub(crate) fn files_changed(&mut self) {
        self.refreshed += 1;
    }

    /// The state of the presentation and of its files.
    pub(crate) fn state(&self) -> State {
        State { revision: self.revision, files: (self.refreshed, self.companions.reads()), numbers: 0 }
    }

    /// What is needed to typeset the presentation whole, on this thread or on another.
    pub(crate) fn job(&mut self) -> SlideJob {
        let (files, options) = self.typesetting();
        self.view.job(self.state(), &self.presentation, files, &options)
    }

    /// Takes the pages that came out of a job; says no when those here are newer.
    pub(crate) fn take(&mut self, whole: SlideWhole) -> bool {
        self.view.take(whole)
    }

    /// Shows what changed on the slide that is shown, typeset alone; `None` when only the
    /// whole presentation can show it. The other slides, their numbers and the diagnostics are
    /// those of before.
    pub(crate) fn first(&mut self, engine: &Engine) -> Option<SlideDelta> {
        let Some(Container::Slide(slide)) = self.selection.container(&self.presentation) else { return None };
        let (files, options) = self.typesetting();
        let files = files.in_a_hurry();
        let state = self.state();
        let asked = Asked {
            engine,
            presentation: &self.presentation,
            files: &files,
            options: &options,
            state,
            edition: &PresentedEdition::default(),
        };
        self.view.show_alone(asked, slide).then(|| self.delta(engine))
    }

    /// What a window needs to show the presentation, from the pages as last typeset.
    pub(crate) fn delta(&mut self, engine: &Engine) -> SlideDelta {
        let mut diagnostics: Vec<Diagnostic> = self.companions.diagnostics().cloned().collect();
        diagnostics.extend_from_slice(&self.presentation.put_right);
        diagnostics.extend_from_slice(self.view.said());
        diagnostics.extend(unseen(&self.presentation));
        diagnostics.extend(unread(&self.presentation));
        diagnostics.extend(editions(&self.presentation, Some(&self.folder)));
        // A stable sort keeps the order of the slides among equals.
        diagnostics.sort_by_key(|one| one.severity);
        let slides: Vec<SlideId> = self.presentation.slides().iter().map(|slide| slide.id).collect();
        SlideDelta {
            revision: self.revision,
            pages: self.view.fresh(&slides),
            slides,
            shown: self.shown(),
            design: self.design_page(engine),
            misspelt: self.spelling.report_slides(&self.presentation, &self.companions),
            diagnostics,
            modified: self.is_modified(),
            undo: self.history.undo_name().map(str::to_string),
            redo: self.history.redo_name().map(str::to_string),
        }
    }

    /// The layout or the theme being edited: the one the selection is in. `None` while
    /// the selection is on a slide, or on nothing.
    pub fn shown_design(&self) -> Option<Container> {
        self.selection
            .container(&self.presentation)
            .filter(|container| matches!(container, Container::Layout(_) | Container::Theme(_)))
    }

    /// The page of the layout or the theme being edited, typeset now; `None` when none is.
    pub fn design_page(&self, engine: &Engine) -> Option<PageView> {
        let design = self.shown_design()?;
        let (files, options) = self.typesetting();
        let files = files.in_a_hurry();
        let asked = Asked {
            engine,
            presentation: &self.presentation,
            files: &files,
            options: &options,
            state: self.state(),
            edition: &PresentedEdition::default(),
        };
        SlideView::design_page(&asked, &design)
    }

    /// The elements Typst refused at the last refresh, with what it said.
    pub fn failed(&self) -> Vec<(decker_slides::ElementId, String)> {
        self.view.failed().map(|(id, said)| (id, said.to_string())).collect()
    }

    /// How many pages the canvas has: one a slide, as last typeset.
    pub fn page_count(&self) -> usize {
        self.view.page_count()
    }

    /// The page that shows a slide at a click, to present it: click 0 is the slide as
    /// it first appears, each click after plays its builds. A click past the slide's
    /// last gives its last page. `Ok(None)` when the presentation has no such slide.
    ///
    /// # Errors
    ///
    /// A sentence, when Typst refused the presentation.
    pub fn presented(&mut self, engine: &Engine, slide: SlideId, click: u32) -> Result<Option<SlidePage>, String> {
        let id = self.presented.clone();
        self.played(engine, (id.as_deref(), slide), |view, asked| view.presented(asked, slide, click))
            .unwrap_or(Ok(None))
    }

    /// Does something with the slides of an edition, by its id, the talk for `None`; `None` when the slide is not among
    /// them.
    fn played<T>(
        &mut self,
        engine: &Engine,
        (id, slide): (Option<&str>, SlideId),
        play: impl FnOnce(&mut SlideView, Asked<'_>) -> Result<T, String>,
    ) -> Option<Result<T, String>> {
        let (state, (files, mut options)) = (self.state(), self.typesetting());
        let editions = self.presentation.editions();
        // One that was taken out since is the talk again, which is the first.
        let edition = editions.iter().find(|edition| Some(edition.id.as_str()) == id).or(editions.first())?;
        let is_in = edition.id == EVERYTHING;
        self.presentation.slide(slide).filter(|slide| is_in || slide.attrs.readers().are_of(&edition.shows))?;
        let asked = asked(&self.companions, &self.folder, CopyOf::from(Some(edition.id.as_str())));
        let printed = match self.presentation.printed(Audience::Watches, asked) {
            Ok(printed) => printed,
            Err(why) => return Some(Err(why)),
        };
        options.in_editor = is_in;
        options.texts.values = Arc::clone(printed.values());
        let own = Some(printed.values()).filter(|values| **values != self.companions.values).cloned();
        let edition = PresentedEdition { id: edition.id.clone(), values: own };
        let presentation = printed.with_names();
        let asked = Asked { engine, presentation, files: &files, options: &options, state, edition: &edition };
        Some(play(&mut self.view, asked))
    }

    /// The page of a slide as the canvas shows it, as last typeset; `None` before it was.
    pub fn page_shown(&self, slide: SlideId) -> Option<SlidePage> {
        // `mut`: a slide typeset alone is the first page of its own; its rank is among them all.
        let mut shown = self.view.page_shown(slide)?;
        shown.page.index = self.presentation.slides().iter().position(|one| one.id == slide)?;
        Some(shown)
    }

    /// The layers of a slide, to play its builds; `Ok(None)` when it has none, or when
    /// the presentation has no such slide.
    ///
    /// # Errors
    ///
    /// A sentence, when Typst refused the presentation.
    pub fn layers(&mut self, engine: &Engine, slide: SlideId) -> Result<Option<SlideLayers>, String> {
        // A slide that is not in the edition presented can still be played in the editor.
        let id = self.presented.clone();
        let own = self.played(engine, (id.as_deref(), slide), |view, asked| view.layers(asked, slide));
        let all = || self.played(engine, (Some(EVERYTHING), slide), |view, asked| view.layers(asked, slide));
        own.or_else(all).unwrap_or(Ok(None))
    }

    /// The page that shows a slide at a click (see [`OpenPresentation::presented`]), as a
    /// PNG picture `pixels` pixels to the point. It is that of the talk, whatever is presented.
    ///
    /// # Errors
    ///
    /// A sentence, when Typst refused the presentation.
    pub fn presented_png(
        &mut self,
        engine: &Engine,
        slide: SlideId,
        click: u32,
        pixels: f32,
    ) -> Result<Option<Vec<u8>>, String> {
        self.played(engine, (None, slide), |view, asked| view.presented_png(asked, slide, click, pixels))
            .unwrap_or(Ok(None))
    }

    /// Presents an edition from now on, in every window; `None` for the talk.
    ///
    /// # Errors
    ///
    /// A sentence, when the presentation has no such edition, or the values of the edition cannot be read.
    pub fn present_edition(&mut self, id: Option<String>) -> Result<(), String> {
        if let Some(id) = &id {
            self.for_file(Audience::Watches, Some(id.as_str()).into())?;
        }
        self.presented = id;
        Ok(())
    }

    /// The id of the edition presented; `None` for the talk.
    pub fn edition_presented(&self) -> Option<&str> {
        self.presented.as_deref()
    }
}

//! What can be done to an open presentation, and what a window is told of it: commands,
//! the selection, undo, its source, copying, its pages.

use std::time::Instant;

use decker_doc::Diagnostic;
use decker_slides::edit::{Clipboard, Command, EditError, Editor, Selection, Stamp};
use decker_slides::{format, Container, OperationError, SlideId};
use decker_typeset::slides::{design_frames, frames};
use decker_typeset::Engine;

use super::shown::{ElementFrame, SlideDelta, SlideLayers, SlidePage, SlideShown, SlidesPdf};
use super::typing::follows;
use super::view::{Asked, SlideView};
use super::{parse, OpenPresentation, Typing};
use crate::folder::FolderError;
use crate::open::TYPING_PAUSE;
use crate::view::PageView;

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
        let change = Editor::new(&mut self.presentation, stamp).run(command, &before)?;
        self.history.did(change.undo, before, continues);
        self.selection = change.selection;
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
        // Typing somewhere else starts another step of undo.
        self.typing = None;
        self.shown()
    }

    /// Undoes the last command, and selects again what was selected before it. Says
    /// whether there was something to undo.
    ///
    /// # Errors
    ///
    /// See [`super::SlideHistory::undo`].
    pub fn undo(&mut self) -> Result<bool, OperationError> {
        let stepped = self.history.undo(&mut self.presentation, self.selection.clone())?;
        Ok(stepped.map(|stepped| self.stepped(stepped.selection)).is_some())
    }

    /// Does again the last command undone.
    ///
    /// # Errors
    ///
    /// See [`super::SlideHistory::redo`].
    pub fn redo(&mut self) -> Result<bool, OperationError> {
        let stepped = self.history.redo(&mut self.presentation, self.selection.clone())?;
        Ok(stepped.map(|stepped| self.stepped(stepped.selection)).is_some())
    }

    /// Notes an undo or a redo that was done.
    fn stepped(&mut self, selection: Selection) {
        self.selection = selection;
        self.changed();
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
    /// # Errors
    ///
    /// [`EditError::Unfit`] when nothing, or a caret only, is selected.
    pub fn copy(&self) -> Result<Clipboard, EditError> {
        Clipboard::copy(&self.presentation, &self.selection)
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
        let (files, options) = self.typesetting();
        let (pages, typeset_said) = self.view.refresh(engine, &self.presentation, &files, &options);
        let mut diagnostics: Vec<Diagnostic> = self.companions.diagnostics().cloned().collect();
        diagnostics.extend(typeset_said);
        // A stable sort keeps the order of the slides among equals.
        diagnostics.sort_by_key(|one| one.severity);
        let design = self.design_page(engine);
        SlideDelta {
            revision: self.revision,
            slides: self.presentation.slides().iter().map(|slide| slide.id).collect(),
            pages,
            shown: self.shown(),
            design,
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
    fn design_page(&self, engine: &Engine) -> Option<PageView> {
        let design = self.shown_design()?;
        let (files, options) = self.typesetting();
        let asked = Asked {
            engine,
            presentation: &self.presentation,
            files: &files,
            options: &options,
            revision: self.revision,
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

    /// A PDF of the presentation: the talk (one page a click, typeset then if the
    /// presentation changed since that was last done), the handout (typeset then), or
    /// every slide as the editor has them (as last typeset, so call
    /// [`OpenPresentation::refresh`] first).
    ///
    /// # Errors
    ///
    /// A sentence for the person: no pages yet, Typst refused the presentation, the
    /// PDF could not be made.
    pub fn pdf(&mut self, engine: &Engine, of: SlidesPdf) -> Result<Vec<u8>, String> {
        let (files, options) = self.typesetting();
        let asked = Asked {
            engine,
            presentation: &self.presentation,
            files: &files,
            options: &options,
            revision: self.revision,
        };
        self.view.pdf(asked, of)
    }

    /// The page that shows a slide at a click, to present it: click 0 is the slide as
    /// it first appears, each click after plays its builds. A click past the slide's
    /// last gives its last page. `Ok(None)` when the presentation has no such slide.
    ///
    /// # Errors
    ///
    /// A sentence, when Typst refused the presentation.
    pub fn presented(&mut self, engine: &Engine, slide: SlideId, click: u32) -> Result<Option<SlidePage>, String> {
        let (files, options) = self.typesetting();
        let asked = Asked {
            engine,
            presentation: &self.presentation,
            files: &files,
            options: &options,
            revision: self.revision,
        };
        self.view.presented(asked, slide, click)
    }

    /// The layers of a slide, to play its builds; `Ok(None)` when it has none, or when
    /// the presentation has no such slide.
    ///
    /// # Errors
    ///
    /// A sentence, when Typst refused the presentation.
    pub fn layers(&mut self, engine: &Engine, slide: SlideId) -> Result<Option<SlideLayers>, String> {
        let (files, options) = self.typesetting();
        let asked = Asked {
            engine,
            presentation: &self.presentation,
            files: &files,
            options: &options,
            revision: self.revision,
        };
        self.view.layers(asked, slide)
    }

    /// The page that shows a slide at a click (see [`OpenPresentation::presented`]), as a
    /// PNG picture `pixels` pixels to the point.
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
        let (files, options) = self.typesetting();
        let asked = Asked {
            engine,
            presentation: &self.presentation,
            files: &files,
            options: &options,
            revision: self.revision,
        };
        self.view.presented_png(asked, slide, click, pixels)
    }
}

//! Slides and layouts that go from one presentation to another, with all they need.
//!
//! Four things a person does: look at the slides of another presentation
//! ([`OpenPresentation::overview`]), bring some of them in ([`OpenPresentation::bring_slides`]),
//! give this presentation the layouts of another ([`OpenPresentation::apply_layouts`]), keep
//! its own as a file for others ([`OpenPresentation::save_layouts`], from which
//! [`create_with_layouts`] starts a new presentation). A file of layouts is a presentation
//! without slides, so everything here goes from one folder to another in the same way
//! ([`carry`], in `carry.rs`): the pictures, the notations, the entries, the definitions.
//!
//! The commands themselves are in `decker_slides::edit` and are undone as any other. The
//! files copied and the entries added stay after an undo, as a picture taken into the
//! folder does: they take nothing away from the presentation.

use std::path::Path;

use decker_slides::edit::{Editor, Selection, Stamp};
use decker_slides::{format, Brought, BroughtFormatting, Needs, Presentation, Size};
use decker_typeset::Engine;
use serde::Serialize;
use ts_rs::TS;

use super::carry::{carry, Carried};
use super::create::{add_title_slide, new_folder};
use super::OpenPresentation;
use crate::folder::FolderError;
use crate::view::PageView;

/// The slides of a presentation, to choose from.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct SlidesOverview {
    /// The title of the presentation; empty when it has none.
    pub title: String,
    /// Its slides, in order.
    pub slides: Vec<OverviewSlide>,
    /// The names of its layouts.
    pub layouts: Vec<String>,
}

/// One slide of an overview.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct OverviewSlide {
    /// Its title, or its first words.
    pub title: String,
    /// The section it starts, when it starts one.
    pub section: Option<String>,
    /// Its page; `None` when it could not be typeset.
    pub page: Option<PageView>,
}

/// Why slides or layouts could not be brought. Nothing is changed then.
#[derive(Debug, thiserror::Error)]
pub enum ReuseError {
    /// A file cannot be read or written.
    #[error(transparent)]
    File(#[from] FolderError),
    /// The notations of the two presentations do not go together.
    #[error(transparent)]
    Notations(#[from] decker_science::notations::NotationError),
    /// There was nothing to bring.
    #[error("This presentation has no slides or layouts to insert.")]
    Nothing,
    /// The presentation could not take it.
    #[error(transparent)]
    Edit(#[from] decker_slides::edit::EditError),
}

impl OpenPresentation {
    /// The natural size of a picture of the folder, in points. Typst measures it, as it does
    /// when it cuts the picture: any other reading of the file could disagree about a PDF, an
    /// SVG or a resolution. `None` when there is no such picture.
    pub fn picture_size(&mut self, engine: &Engine, source: &str) -> Option<Size> {
        let (files, _) = self.typesetting();
        // `{:?}` writes the path as a text of Typst, its quotes and backslashes escaped.
        let page = format!("#set page(width: auto, height: auto, margin: 0pt)\n#image({source:?})");
        let (width, height) = engine.compile(&page, &files).ok()?.page_size(0)?;
        Some(Size { width, height })
    }

    /// The slides of the presentation with their pages, to choose from.
    pub fn overview(&mut self, engine: &Engine) -> SlidesOverview {
        self.view.forget_reported();
        let pages = self.refresh(engine).pages;
        let mut pages: std::collections::HashMap<_, _> =
            pages.into_iter().map(|page| (page.slide, page.page)).collect();
        let slides = self.presentation.slides().iter().map(|slide| OverviewSlide {
            title: slide.title(),
            section: slide.attrs.section.clone(),
            page: pages.remove(&slide.id),
        });
        SlidesOverview {
            title: self.presentation.meta.title.to_plain(),
            slides: slides.collect(),
            layouts: self.presentation.layouts().iter().map(|layout| layout.name.clone()).collect(),
        }
    }

    /// Brings slides of another presentation, by rank from 0, after those selected, with
    /// what they need; `formatting` says whether they keep theirs. They are selected after.
    ///
    /// # Errors
    ///
    /// [`ReuseError`]: nothing was brought.
    pub fn bring_slides(
        &mut self,
        from: &OpenPresentation,
        ranks: &[usize],
        formatting: BroughtFormatting,
    ) -> Result<Carried, ReuseError> {
        self.bring_slides_to(None, from, ranks, formatting)
    }

    /// The same, after the slides `place` selects (at the end when it selects none), or, for
    /// `None`, after those the person selected.
    pub(super) fn bring_slides_to(
        &mut self,
        place: Option<Selection>,
        from: &OpenPresentation,
        ranks: &[usize],
        formatting: BroughtFormatting,
    ) -> Result<Carried, ReuseError> {
        let brought = Brought::slides(&from.presentation, ranks);
        if brought.slides.is_empty() {
            return Err(ReuseError::Nothing);
        }
        let (mut needed, mut count, mut names) = (brought.clone(), 0, Vec::new());
        if formatting == BroughtFormatting::Ours {
            // Only what comes needs its files: a layout there is one of already stays there.
            let Brought { layouts, themes, .. } = brought.unmatched(&self.presentation);
            needed = Brought { layouts, themes, ..needed };
            (count, names) = (brought.count_unmatched(&self.presentation), used_names(&needed));
        }
        let needs = needed.needs();
        let carried = self.bring(from, brought, &needs, |editor, selected, brought| {
            editor.bring_slides(place.as_ref().unwrap_or(selected), brought, formatting)
        })?;
        Ok(Carried { layouts: names, kept: count, ..carried })
    }

    /// Gives this presentation the layouts and themes of another, or of a file of layouts.
    ///
    /// # Errors
    ///
    /// [`ReuseError`]: nothing was changed.
    pub fn apply_layouts(&mut self, from: &OpenPresentation) -> Result<Carried, ReuseError> {
        let brought = Brought::design(&from.presentation);
        if brought.layouts.is_empty() && brought.themes.is_empty() {
            return Err(ReuseError::Nothing);
        }
        let needs = brought.needs();
        self.bring(from, brought, &needs, |editor, selection, brought| editor.apply_design(selection, brought))
    }

    /// Carries what is brought into this folder with what it needs, then runs the command that puts it in the
    /// presentation.
    fn bring(
        &mut self,
        from: &OpenPresentation,
        mut brought: Brought,
        needs: &Needs,
        command: impl FnOnce(
            &mut Editor<'_>,
            &Selection,
            Brought,
        ) -> Result<decker_slides::edit::Change, decker_slides::edit::EditError>,
    ) -> Result<Carried, ReuseError> {
        let carried = carry(from, &self.folder, &self.presentation, needs, &mut brought)?;
        let before = self.selection.clone();
        let stamp = Stamp { author: self.author.clone(), date: crate::clock::now() };
        let change = command(&mut Editor::new(&mut self.presentation, stamp), &before, brought)?;
        self.history.did(change.undo, before, false);
        self.selection = change.selection;
        self.changed();
        self.companions.read_notations(&self.folder);
        self.companions.read_bibliography(&self.folder, &self.presentation.meta.bibliography);
        self.seen = self.stamps();
        Ok(carried)
    }

    /// Writes the layouts and themes of the presentation, with the pictures they show, in an
    /// empty folder: what a file of layouts holds. The language goes with them, for the
    /// presentations started from it.
    ///
    /// # Errors
    ///
    /// [`ReuseError::Nothing`] when it has no layout and no theme, or the error of a file.
    pub fn save_layouts(&self, folder: &Path) -> Result<(), ReuseError> {
        let brought = Brought::design(&self.presentation);
        if brought.layouts.is_empty() && brought.themes.is_empty() {
            return Err(ReuseError::Nothing);
        }
        write_with(self, folder, brought, |design| design.meta.language.clone_from(&self.presentation.meta.language))
    }
}

/// The names of the layouts brought that the slides use, and of the themes they are drawn with directly.
fn used_names(brought: &Brought) -> Vec<String> {
    let used = |name: &&String| brought.slides.iter().any(|slide| slide.attrs.layout.as_ref() == Some(*name));
    let layouts = brought.layouts.iter().map(|layout| &layout.name);
    layouts.chain(brought.themes.iter().map(|theme| &theme.name)).filter(used).cloned().collect()
}

/// Makes a new presentation in a folder, with the layouts and themes of another (or of a
/// file of layouts), their pictures, and a first slide with the title typed in it.
///
/// # Errors
///
/// [`FolderError::Taken`] when the folder already holds a presentation or a document;
/// [`ReuseError::Nothing`] when `from` has no layout.
pub fn create_with_layouts(
    path: &Path,
    title: &str,
    language: &str,
    from: &OpenPresentation,
) -> Result<(), ReuseError> {
    let brought = Brought::design(&from.presentation);
    if brought.layouts.is_empty() {
        return Err(ReuseError::Nothing);
    }
    write_with(from, path, brought, |presentation| {
        presentation.meta.title = decker_text::Text::plain(title);
        presentation.meta.language = match language {
            "" => from.presentation.meta.language.clone(),
            asked => decker_layout::starting_for(asked).language,
        };
        add_title_slide(presentation, title);
    })
}

/// Writes a design as a presentation in a new folder, with what it needs, after `finish`
/// has added to it.
fn write_with(
    from: &OpenPresentation,
    path: &Path,
    mut brought: Brought,
    finish: impl FnOnce(&mut Presentation),
) -> Result<(), ReuseError> {
    let folder = new_folder(path)?;
    let needs = brought.needs();
    carry(from, &folder, &Presentation::new(), &needs, &mut brought)?;
    let mut presentation = brought.into_presentation();
    finish(&mut presentation);
    let text = format::write(&presentation)
        .map_err(|source| FolderError::Slides { path: folder.file().display().to_string(), source })?;
    folder.save_text(&text)?;
    Ok(())
}

//! A picture of the person's library, put on a slide: as `open/library_pictures.rs` does for a document.

use decker_doc::PictureChange;
use decker_slides::edit::{Command, EditError, NewElement};
use decker_slides::ElementKind;
use decker_typeset::Engine;

use super::OpenPresentation;
use crate::manager::GivenPicture;

/// The name of the step in the undo menu.
const STEP: &str = "Insert from library";

impl OpenPresentation {
    /// Puts pictures of a library on the slide shown. A picture that the presentation has already keeps what is said of
    /// it here. No caption is printed, as for every picture added to a slide.
    ///
    /// # Errors
    ///
    /// A sentence when a file cannot be written, or no slide is shown. The presentation is then as it was.
    pub fn insert_library_pictures(&mut self, engine: &Engine, given: Vec<GivenPicture>) -> Result<(), String> {
        self.typing = None;
        let depth = self.history.depth();
        let done = given.into_iter().try_for_each(|picture| self.insert_library_picture(engine, picture));
        self.history.join_since(depth, STEP);
        if done.is_err() && self.history.depth() > depth {
            self.undo().map_err(|error| error.to_string())?;
            self.history.forget_redo();
        }
        done
    }

    /// Puts one picture on the slide shown.
    fn insert_library_picture(&mut self, engine: &Engine, given: GivenPicture) -> Result<(), String> {
        let GivenPicture { name, bytes, known } = given;
        let source = self.folder.take_in_bytes(&name, &bytes).map_err(|error| error.to_string())?;
        let info = known.info(&source);
        let said = |error: EditError| error.to_string();
        if self.presentation.meta.picture(&source).is_none() && !info.is_empty() {
            self.run(Command::SetPictureInfo(Box::new(PictureChange::from(info)))).map_err(said)?;
        }
        let what = NewElement::Picture { source, size: None };
        let insert = self.measured(engine, Command::InsertElement { what, rect: None });
        self.run(insert).map_err(said)?;
        if known.alt.is_empty() {
            return Ok(());
        }
        // The new picture is what is selected now.
        let [id] = self.selection.element_ids()[..] else { return Ok(()) };
        let Some(ElementKind::Picture(mut picture)) = self.presentation.element(id).map(|one| one.kind.clone()) else {
            return Ok(());
        };
        picture.picture.alt = known.alt;
        self.run(Command::ChangeElement(Box::new(ElementKind::Picture(picture)))).map_err(said)
    }
}

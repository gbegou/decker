//! A picture of the person's library, put in a document: a copy of the file, what is known of it, and a figure at the
//! caret, in one step of undo. The document does not know where it came from, and does not need the library after.

use decker_doc::edit::{Command, EditError};
use decker_doc::{BlockKind, CreditPlace, Figure, Picture, PictureChange};
use decker_text::Text;

use super::{Done, Input, OpenDocument};
use crate::manager::GivenPicture;

/// The name of the step in the undo menu.
pub(crate) const STEP: &str = "Insert from library";

impl OpenDocument {
    /// Puts pictures of a library at the caret, a figure for each. A picture that the document has already keeps what the
    /// document says of it.
    ///
    /// # Errors
    ///
    /// A sentence when a file cannot be written or a figure cannot go there. The document is then as it was.
    pub fn insert_library_pictures(&mut self, given: Vec<GivenPicture>) -> Result<Done, String> {
        // A step of its own, never joined to the typing before it.
        self.typing = None;
        let depth = self.history.depth();
        let done = given.into_iter().try_for_each(|picture| self.insert_library_picture(picture));
        self.history.join_since(depth, STEP);
        if let Err(why) = done {
            if self.history.depth() > depth {
                self.undo(None).map_err(|error| error.to_string())?;
                self.history.forget_redo();
            }
            return Err(why);
        }
        Ok(Done { revision: self.revision, caret: None })
    }

    /// Puts one picture at the caret.
    fn insert_library_picture(&mut self, given: GivenPicture) -> Result<(), String> {
        let GivenPicture { name, bytes, known } = given;
        let source = self.folder.take_in_bytes(&name, &bytes).map_err(|error| error.to_string())?;
        let info = known.info(&source);
        let said = |error: EditError| error.to_string();
        if self.document.meta.picture(&source).is_none() && !info.is_empty() {
            self.run(Command::SetPictureInfo(Box::new(PictureChange::from(info))), None).map_err(said)?;
        }
        let picture = Picture {
            source,
            caption: Text::default(),
            label: None,
            alt: known.alt,
            width: None,
            crop: None,
            credit: CreditPlace::Hidden,
            unread: None,
        };
        // Its caption is that of the picture: `put_block` fills it in.
        let figure = Figure { pictures: vec![picture], ..Figure::default() };
        self.input(Input::PutBlock(Box::new(BlockKind::Figure(figure)))).map_err(said)?;
        Ok(())
    }
}

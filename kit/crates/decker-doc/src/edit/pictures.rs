//! Commands on what is known of a picture, wherever it is used: its caption and its credit
//! ([`crate::PictureInfo`]).
//!
//! The words under a figure are the figure's. They *start* as the caption of the picture, and while they
//! are the same they follow it: changing the caption of the picture changes them in the same step of
//! undo. Once somebody writes others under a figure, those stay, unless the change
//! names them as the ones to replace ([`crate::PictureChange::printed`]).

use decker_text::Text;

use super::{Change, EditError, Editor};
use crate::block::{BlockId, BlockKind, Part};
use crate::figure::Figure;
use crate::operation::Operation;
use crate::picture_info::PictureChange;

/// Where the words under a picture are: the caption of the figure when it is alone in it, else
/// that of its panel.
fn caption_part(figure: &Figure, rank: usize) -> Part {
    if figure.pictures.len() == 1 {
        Part::Caption
    } else {
        Part::Picture(rank)
    }
}

/// The words of a caption alone, to keep elsewhere: the tracked changes taken as made, and the comments left
/// where they were written.
pub fn plain_caption(text: &Text) -> Text {
    let mut inlines = text.clone().accepted().into_inlines();
    inlines.iter_mut().for_each(|inline| inline.comments.clear());
    Text::from_inlines(inlines)
}

impl Editor<'_> {
    /// Changes the caption and the credit of a picture: all of them, or the fields a [`PictureChange`] names. The figures
    /// whose caption was that of the picture follow. An entry that says nothing is taken out.
    ///
    /// ```
    /// use decker_doc::edit::{Editor, Stamp};
    /// use decker_doc::{Credit, Document, PictureInfo};
    ///
    /// let mut document = Document::new();
    /// let credit = Credit { author: "Ana Le Gall".into(), ..Credit::default() };
    /// let info = PictureInfo { file: "tank.png".into(), credit, ..PictureInfo::default() };
    /// Editor::new(&mut document, Stamp::default()).set_picture_info(info)?;
    /// assert_eq!(document.meta.credit("tank.png").unwrap().line(), "Ana Le Gall");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// None today; the `Result` is that of every command.
    pub fn set_picture_info(&mut self, change: impl Into<PictureChange>) -> Result<Change, EditError> {
        let change = change.into();
        let old = change.replaced(&self.document.meta);
        let info = change.of(&self.document.meta);
        let mut meta = self.document.meta.clone();
        meta.set_picture(info.clone());
        let mut operations = vec![Operation::SetMetadata { meta: Box::new(meta) }];
        if !old.is_empty() && old != info.caption {
            for block in self.document.blocks() {
                let BlockKind::Figure(figure) = &block.kind else { continue };
                let shown = figure.pictures.iter().enumerate().filter(|(_, picture)| picture.source == info.file);
                for (rank, _) in shown {
                    let part = caption_part(figure, rank);
                    if block.kind.text(&part) == Some(&old) {
                        let with = info.caption.clone();
                        operations.push(Operation::ReplaceText {
                            block: block.id,
                            part,
                            start: 0,
                            end: old.len(),
                            with,
                        });
                    }
                }
            }
        }
        self.commit("Change picture credit", operations, None)
    }

    /// Prints the caption of a picture of a figure, or no caption. Printed, it is the caption
    /// known of the picture, unless the figure has words of its own already. Taken away, the
    /// words go to the picture when it had none, so that they are not lost.
    ///
    /// # Errors
    ///
    /// [`EditError::NoBlock`] when there is no such figure, or it has no such picture.
    pub fn show_picture_caption(&mut self, block: BlockId, rank: usize, shown: bool) -> Result<Change, EditError> {
        let found = self.find(block)?.1;
        let BlockKind::Figure(figure) = &found.kind else { return Err(EditError::NoBlock(block)) };
        let picture = figure.pictures.get(rank).ok_or(EditError::NoBlock(block))?;
        let part = caption_part(figure, rank);
        let own = found.kind.text(&part).cloned().unwrap_or_default();
        let mut info = self.document.meta.picture(&picture.source).cloned().unwrap_or_default();
        let name = if shown { "Show caption" } else { "Hide caption" };
        if shown != own.is_empty() {
            return self.commit(name, Vec::new(), None);
        }
        let with = if shown { info.caption.clone() } else { Text::new() };
        let mut operations = vec![Operation::ReplaceText { block, part, start: 0, end: own.len(), with }];
        if !shown && info.caption.is_empty() {
            info.file.clone_from(&picture.source);
            info.caption = plain_caption(&own);
            let mut meta = self.document.meta.clone();
            meta.set_picture(info);
            operations.push(Operation::SetMetadata { meta: Box::new(meta) });
        }
        self.commit(name, operations, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::Stamp;
    use crate::figure::Picture;
    use crate::picture_info::{Credit, PictureInfo};
    use crate::Document;

    /// A figure of these files, with a caption.
    fn figure(files: &[&str], caption: &str) -> BlockKind {
        let picture = |file: &&str| Picture { source: file.to_string(), ..Picture::default() };
        let pictures = files.iter().map(picture).collect();
        BlockKind::Figure(Figure { pictures, caption: Text::plain(caption), width: None })
    }

    /// What is known of the tank.
    fn tank(caption: &str) -> PictureInfo {
        let credit = Credit { author: "Ana".into(), ..Credit::default() };
        PictureInfo { file: "tank.png".into(), caption: Text::plain(caption), credit, ..PictureInfo::default() }
    }

    /// The caption of a figure, in plain words.
    fn words(document: &Document, block: BlockId, part: &Part) -> String {
        document.text(block, part).map(Text::to_plain).unwrap_or_default()
    }

    #[test]
    fn figures_follow_the_caption_of_their_picture_until_they_have_their_own() {
        let mut document = Document::new();
        document.meta.set_picture(tank("A tank."));
        let same = document.push(figure(&["tank.png"], "A tank."));
        let own = document.push(figure(&["tank.png"], "The tank of 1932."));
        let panels = document.push(figure(&["wave.png", "tank.png"], "Both."));
        let without = document.push(figure(&["tank.png"], ""));
        let mut editor = Editor::new(&mut document, Stamp::default());
        editor.show_picture_caption(panels, 1, true).unwrap();
        let before = document.clone();
        let change = Editor::new(&mut document, Stamp::default()).set_picture_info(tank("The big tank.")).unwrap();
        assert_eq!(words(&document, same, &Part::Caption), "The big tank.");
        assert_eq!(words(&document, own, &Part::Caption), "The tank of 1932.");
        assert_eq!(words(&document, panels, &Part::Picture(1)), "The big tank.");
        assert_eq!(words(&document, without, &Part::Caption), "");
        document.apply_all(change.undo).unwrap();
        assert_eq!(document, before, "one step of undo");
    }

    #[test]
    fn a_caption_that_takes_the_place_of_the_printed_one_is_printed() {
        // Typed under its picture, which has none of its own.
        let mut document = Document::new();
        let here = document.push(figure(&["tank.png"], "The wave tank."));
        let other = document.push(figure(&["tank.png"], "Empty."));
        let mut change = PictureChange::from(tank("The long tank."));
        change.printed = Some(Text::plain("The wave tank."));
        Editor::new(&mut document, Stamp::default()).set_picture_info(change).unwrap();
        assert_eq!(words(&document, here, &Part::Caption), "The long tank.");
        assert_eq!(words(&document, other, &Part::Caption), "Empty.");
    }

    #[test]
    fn a_caption_taken_away_is_kept_with_its_picture() {
        let mut document = Document::new();
        let block = document.push(figure(&["tank.png"], "The tank."));
        let mut editor = Editor::new(&mut document, Stamp::default());
        editor.show_picture_caption(block, 0, false).unwrap();
        assert_eq!(words(&document, block, &Part::Caption), "");
        assert_eq!(document.meta.picture("tank.png").unwrap().caption.to_plain(), "The tank.");
        Editor::new(&mut document, Stamp::default()).show_picture_caption(block, 0, true).unwrap();
        assert_eq!(words(&document, block, &Part::Caption), "The tank.");
        // One the picture has already is not written over.
        document.meta.set_picture(tank("Another."));
        Editor::new(&mut document, Stamp::default()).show_picture_caption(block, 0, false).unwrap();
        assert_eq!(document.meta.picture("tank.png").unwrap(), &tank("Another."));
        assert!(Editor::new(&mut document, Stamp::default()).show_picture_caption(block, 3, true).is_err());
    }
}

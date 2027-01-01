//! Commands on what is known of a picture, wherever it is used: its caption and its credit
//! ([`decker_doc::PictureInfo`]).
//!
//! As in a document, the words under a picture on a slide are the slide's. They start as the
//! caption of the picture and follow it while they are the same; once somebody writes others there,
//! those stay, unless the change names them ([`decker_doc::PictureChange::printed`]).

use decker_doc::edit::plain_caption;
use decker_doc::PictureChange;
use decker_text::Text;

use super::{transaction, Change, EditError, Editor, Selection};
use crate::element::{Element, ElementId, ElementKind};
use crate::operation::Operation;

/// The pictures of a file among some elements, those in groups too, that a test keeps.
fn pictures_of<'e>(elements: &'e [Element], file: &str, found: &mut Vec<&'e Element>) {
    for element in elements {
        match &element.kind {
            ElementKind::Picture(picture) if picture.picture.source == file => found.push(element),
            kind => pictures_of(kind.children(), file, found),
        }
    }
}

/// The operation that writes a caption under a picture; `None` for an element that is not one.
fn captioned(element: &Element, caption: Text) -> Option<Operation> {
    let ElementKind::Picture(picture) = &element.kind else { return None };
    let mut picture = picture.clone();
    picture.picture.caption = caption;
    Some(Operation::SetKind { element: element.id, kind: ElementKind::Picture(picture) })
}

impl Editor<'_> {
    /// Changes the caption and the credit of a picture: all of them, or the fields a [`PictureChange`] names. The slides
    /// that print the caption of the picture follow. An entry that says nothing is taken out.
    ///
    /// # Errors
    ///
    /// None in practice: it always applies.
    pub fn set_picture_info(
        &mut self,
        selection: &Selection,
        change: impl Into<PictureChange>,
    ) -> Result<Change, EditError> {
        let change = change.into();
        let old = change.replaced(&self.presentation.meta);
        let info = change.of(&self.presentation.meta);
        let mut meta = self.presentation.meta.clone();
        meta.set_picture(info.clone());
        let mut operations = vec![Operation::SetMetadata { meta: Box::new(meta) }];
        if !old.is_empty() && old != info.caption {
            let mut found = Vec::new();
            for slide in self.presentation.slides() {
                pictures_of(&slide.elements, &info.file, &mut found);
            }
            let same = found.into_iter().filter(
                |element| matches!(&element.kind, ElementKind::Picture(picture) if picture.picture.caption == old),
            );
            operations.extend(same.filter_map(|element| captioned(element, info.caption.clone())));
        }
        self.commit(transaction("Change picture credit", operations), selection.clone())
    }

    /// Prints the captions of the pictures selected under them, or no caption. Printed, it is the
    /// caption known of the picture, unless the slide has words of its own already. Taken away,
    /// the words go to the picture when it had none, so that they are not lost.
    ///
    /// # Errors
    ///
    /// [`EditError::Unfit`] when no picture is selected.
    pub fn show_picture_caption(&mut self, selection: &Selection, shown: bool) -> Result<Change, EditError> {
        let mut meta = self.presentation.meta.clone();
        let mut operations = Vec::new();
        let ids: Vec<ElementId> = selection.element_ids().to_vec();
        let mut pictures = 0;
        for id in ids {
            let element = self.element(id)?;
            let ElementKind::Picture(picture) = &element.kind else { continue };
            pictures += 1;
            let picture = &picture.picture;
            if shown != picture.caption.is_empty() {
                continue;
            }
            let mut info = meta.picture(&picture.source).cloned().unwrap_or_default();
            operations.extend(captioned(element, if shown { info.caption.clone() } else { Text::new() }));
            if !shown && info.caption.is_empty() {
                info.file.clone_from(&picture.source);
                info.caption = plain_caption(&picture.caption);
                meta.set_picture(info);
            }
        }
        if pictures == 0 {
            return Err(EditError::Unfit("Select a picture first."));
        }
        if meta != self.presentation.meta {
            operations.push(Operation::SetMetadata { meta: Box::new(meta) });
        }
        let name = if shown { "Show caption" } else { "Hide caption" };
        self.commit(transaction(name, operations), selection.clone())
    }
}

#[cfg(test)]
mod tests {
    use decker_doc::{Credit, Picture, PictureInfo};

    use super::*;
    use crate::edit::Stamp;
    use crate::element::ElementAttrs;
    use crate::kinds::{Group, PictureBox};
    use crate::presentation::{Container, Presentation};
    use crate::reuse::{Brought, BroughtFormatting};
    use crate::slide::SlideAttrs;

    /// The tank, with a caption under it.
    fn tank(caption: &str) -> ElementKind {
        let picture = Picture { source: "tank.png".into(), caption: Text::plain(caption), ..Picture::default() };
        ElementKind::Picture(PictureBox { picture, ..PictureBox::default() })
    }

    /// What is known of the tank.
    fn known(caption: &str) -> PictureInfo {
        let credit = Credit { author: "Ana".into(), ..Credit::default() };
        PictureInfo { file: "tank.png".into(), caption: Text::plain(caption), credit, ..PictureInfo::default() }
    }

    /// The captions of the pictures of a slide, those in groups too.
    fn captions(elements: &[Element]) -> Vec<String> {
        let mut found = Vec::new();
        pictures_of(elements, "tank.png", &mut found);
        let caption = |element: &Element| match &element.kind {
            ElementKind::Picture(picture) => picture.picture.caption.to_plain(),
            _ => String::new(),
        };
        found.into_iter().map(caption).collect()
    }

    #[test]
    fn slides_follow_the_caption_of_their_picture_in_groups_too() {
        let mut presentation = Presentation::new();
        presentation.meta.set_picture(known("A tank."));
        let slide = Container::Slide(presentation.push_slide(SlideAttrs::default()));
        let inside = presentation.new_element(ElementAttrs::default(), tank("A tank."));
        let group = ElementKind::Group(Group { elements: vec![inside] });
        presentation.push_element(&slide, ElementAttrs::default(), group);
        presentation.push_element(&slide, ElementAttrs::default(), tank("Mine."));
        let mut editor = Editor::new(&mut presentation, Stamp::default());
        let change = editor.set_picture_info(&Selection::Nothing, known("The tank.")).unwrap();
        assert_eq!(captions(&presentation.slides()[0].elements), ["The tank.", "Mine."]);
        presentation.apply_all(change.undo).unwrap();
        assert_eq!(captions(&presentation.slides()[0].elements), ["A tank.", "Mine."]);
    }

    #[test]
    fn a_caption_is_shown_and_hidden_and_never_lost() {
        let mut presentation = Presentation::new();
        let slide = Container::Slide(presentation.push_slide(SlideAttrs::default()));
        let id = presentation.push_element(&slide, ElementAttrs::default(), tank("Mine.")).unwrap();
        let selection = Selection::elements(slide, vec![id]);
        for (shown, caption) in [(false, ""), (true, "Mine.")] {
            Editor::new(&mut presentation, Stamp::default()).show_picture_caption(&selection, shown).unwrap();
            assert_eq!(captions(&presentation.slides()[0].elements), [caption]);
            assert_eq!(presentation.meta.picture("tank.png").unwrap().caption.to_plain(), "Mine.");
        }
        let nothing = Editor::new(&mut presentation, Stamp::default()).show_picture_caption(&Selection::Nothing, true);
        assert!(nothing.is_err());
    }

    #[test]
    fn slides_brought_come_with_the_credits_of_their_pictures_under_the_new_names() {
        let mut from = Presentation::new();
        from.meta.set_picture(known("A tank."));
        from.meta.set_picture(PictureInfo { file: "unused.png".into(), ..known("Unused.") });
        let slide = Container::Slide(from.push_slide(SlideAttrs::default()));
        from.push_element(&slide, ElementAttrs::default(), tank(""));
        let mut brought = Brought::slides(&from, &[0]);
        brought.rename_files(&[("tank.png".to_string(), "tank-2.png".to_string())].into());
        let mut to = Presentation::new();
        to.meta.set_picture(known("Ours."));
        Editor::new(&mut to, Stamp::default())
            .bring_slides(&Selection::Nothing, brought, BroughtFormatting::Ours)
            .unwrap();
        assert_eq!(to.meta.pictures, [known("Ours."), PictureInfo { file: "tank-2.png".into(), ..known("A tank.") }]);
    }
}

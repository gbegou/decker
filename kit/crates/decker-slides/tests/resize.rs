//! Another size for the slides: what is on them, their layouts and their themes go along, and one
//! undo takes it all back.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use decker_slides::edit::{Command, EditError, Editor, Selection, Stamp};
use decker_slides::{
    Container, ElementAttrs, ElementId, ElementKind, Group, Layout, LevelStyle, Presentation, Preset, Rect, Size,
    SlideAttrs, TextBody, TextBox, Theme,
};

/// Slides of 4:3, as high as the usual ones.
const NARROW: Size = Size { width: 720.0, height: 540.0 };

/// A slide with a text of 20 points, and a group with one in it.
fn talk() -> (Presentation, [ElementId; 2]) {
    let mut presentation = Presentation::new();
    let mut theme = Theme::standard("Ocean", Size::default());
    let body = theme.placeholders.iter_mut().find(|one| one.name == "body").expect("a body");
    body.style.levels = vec![LevelStyle { size: Some(16.0), ..LevelStyle::default() }];
    body.style.space_before = Some(8.0);
    presentation.push_layout(Layout::preset_of("Content", Preset::Content, &theme, Size::default()));
    presentation.push_theme(theme);
    let slide = presentation.push_slide(SlideAttrs { layout: Some("Content".into()), ..SlideAttrs::default() });
    let mut body = TextBody::plain(&["Tide"]);
    body.paragraphs[0].size = Some(20.0);
    let text = ElementKind::Text(TextBox { body, ..TextBox::default() });
    let on = Container::Slide(slide);
    let at = |rect| ElementAttrs { rect, ..ElementAttrs::default() };
    let own = presentation.push_element(&on, at(Rect::new(480.0, 0.0, 480.0, 540.0)), text.clone()).expect("added");
    let group = ElementKind::Group(Group::default());
    let group = presentation.push_element(&on, at(Rect::new(0.0, 100.0, 960.0, 40.0)), group).expect("added");
    presentation.push_element(&Container::Group(group), at(Rect::new(0.5, 0.0, 0.5, 1.0)), text).expect("added");
    (presentation, [own, group])
}

#[test]
fn everything_goes_along_with_the_size_of_the_slides() {
    let (mut talk, [text, group]) = talk();
    let before = talk.clone();
    let change = Editor::new(&mut talk, Stamp::default()).run(Command::ResizeSlides(NARROW), &Selection::Nothing);
    let change = change.expect("a size that fits");
    assert_eq!(talk.settings.size, NARROW);
    let element = |id| talk.element(id).expect("it is still there");
    // Three quarters as large, in the middle of the height.
    assert_eq!(element(text).attrs.rect, Rect::new(360.0, 67.5, 360.0, 405.0));
    let ElementKind::Text(box_) = &element(text).kind else { panic!("a text") };
    assert_eq!(box_.body.paragraphs[0].size, Some(15.0));
    assert_eq!(element(group).attrs.rect, Rect::new(0.0, 142.5, 720.0, 30.0));
    let inside = &element(group).kind.children()[0];
    assert_eq!(inside.attrs.rect, Rect::new(0.5, 0.0, 0.5, 1.0), "in fractions of the group, it follows");
    let theme = talk.theme("Ocean").expect("the theme");
    let body = theme.placeholders.iter().find(|one| one.name == "body").expect("a body");
    assert_eq!((theme.style.size, body.style.space_before), (Some(18.0), Some(6.0)));
    assert_eq!(body.style.levels[0].size, Some(12.0));
    talk.apply_all(change.undo).expect("one undo");
    assert_eq!(talk, before);
}

#[test]
fn a_size_no_slide_can_have_is_refused() {
    let (mut talk, _) = talk();
    for (width, height) in [(0.0, 540.0), (960.0, 20_000.0), (f64::NAN, 540.0)] {
        let size = Size { width, height };
        let done = Editor::new(&mut talk, Stamp::default()).resize_slides(&Selection::Nothing, size);
        assert!(matches!(done, Err(EditError::Unfit(_))), "{size:?}");
    }
    assert_eq!(talk.settings.size, Size::default());
}

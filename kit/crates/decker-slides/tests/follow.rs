//! Boxes that follow their layout: those still at their place go along with a change of the
//! layout, of the theme, or of the design; those the person moved stay; one undo takes it all back.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use decker_doc::Table;
use decker_slides::edit::{self, Change, Command, EditError, Editor, FieldChange, Fielded, Selection, Stamp};
use decker_slides::{
    Brought, BroughtFormatting, Container, ElementAttrs, ElementId, ElementKind, Layout, Presentation, Preset, Rect,
    Size, SlideId, TableBox, Theme, VerticalAlign,
};

/// Where the person put the title of the second slide.
const MOVED: Rect = Rect::new(5.0, 6.0, 300.0, 40.0);

/// The command that gives a field another value.
fn with(of: Fielded, path: &[&str], value: &impl serde::Serialize) -> Command {
    let path = path.iter().map(ToString::to_string).collect();
    Command::ChangeFields { of, changes: vec![FieldChange { path, value: serde_json::to_value(value).expect("JSON") }] }
}

/// A talk of a theme with two slides of the same layout: the title of the second was moved.
fn talk() -> (Presentation, [SlideId; 2]) {
    let mut presentation = Presentation::new();
    let theme = Theme::standard("Ocean", Size::default());
    presentation.push_layout(Layout::preset_of("Content", Preset::Content, &theme, Size::default()));
    presentation.push_layout(Layout::preset_of("Two", Preset::TwoContents, &theme, Size::default()));
    presentation.push_theme(theme);
    let slides = [0, 1].map(|index| {
        let (adding, id) = edit::add_slide(&mut presentation, index, Some("Content")).expect("it is there and applies");
        presentation.apply_all(adding).expect("it is there and applies");
        id
    });
    let title = title(&presentation, slides[1]).0;
    let moving = edit::place(&presentation, &[(title, MOVED)]).expect("it is there and applies");
    presentation.apply_all(moving).expect("it is there and applies");
    (presentation, slides)
}

/// The title of a slide, and where it is.
fn title(presentation: &Presentation, slide: SlideId) -> (ElementId, Rect) {
    let element = &presentation.slide(slide).expect("it is there and applies").elements[0];
    (element.id, element.attrs.rect)
}

/// Runs a command (see [`edited`]).
fn run(presentation: &Presentation, command: Command) -> Presentation {
    edited(presentation, |editor| editor.run(command, &Selection::Nothing))
}

/// The presentation edited; checks that one undo gives it back.
fn edited(
    presentation: &Presentation,
    edit: impl FnOnce(&mut Editor<'_>) -> Result<Change, EditError>,
) -> Presentation {
    let mut changed = presentation.clone();
    let change = edit(&mut Editor::new(&mut changed, Stamp::default())).expect("it is there and applies");
    let after = changed.clone();
    changed.apply_all(change.undo).expect("it is there and applies");
    assert_eq!(&changed, presentation, "one undo takes it all back");
    after
}

/// The theme of the talk with its title at the foot of the slide, its text at the top of its box.
fn at_the_foot(theme: &Theme) -> (Theme, Rect) {
    let mut theme = theme.clone();
    let place = Rect::new(50.0, 440.0, 860.0, 80.0);
    theme.placeholders[0].rect = Some(place);
    theme.placeholders[0].style.vertical = Some(VerticalAlign::Middle);
    (theme, place)
}

#[test]
fn a_box_follows_the_theme_unless_it_was_moved() {
    let (presentation, slides) = talk();
    let (theme, place) = at_the_foot(presentation.theme("Ocean").unwrap());
    let after = run(&presentation, with(Fielded::Theme("Ocean".into()), &["placeholders"], &theme.placeholders));
    assert_eq!(title(&after, slides[0]).1, place);
    assert_eq!(title(&after, slides[1]).1, MOVED);
    let ElementKind::Text(text) = &after.slide(slides[0]).unwrap().elements[0].kind else { panic!("a text box") };
    assert_eq!(text.body.align, VerticalAlign::Middle, "its text stands in the box as the theme says");
}

#[test]
fn a_box_follows_its_layout_and_the_layout_it_is_given() {
    let (presentation, slides) = talk();
    let mut layout = presentation.layout("Content").unwrap().clone();
    let place = Rect::new(100.0, 100.0, 400.0, 60.0);
    layout.placeholders[0].rect = Some(place);
    let after = run(&presentation, with(Fielded::Layout("Content".into()), &["placeholders"], &layout.placeholders));
    assert_eq!([0, 1].map(|rank| title(&after, slides[rank]).1), [place, MOVED]);
    // Its slides then take the layout of the theme: the same rule.
    let gone = run(&after, Command::RemoveLayout("Content".into()));
    let theme_title = gone.theme("Ocean").unwrap().placeholders[0].rect.unwrap();
    assert_eq!([0, 1].map(|rank| title(&gone, slides[rank]).1), [theme_title, MOVED]);
}

#[test]
fn a_table_in_place_of_the_text_follows_too() {
    let (mut presentation, slides) = talk();
    let body = presentation.slide(slides[0]).unwrap().elements[1].attrs.rect;
    let kind = ElementKind::Table(TableBox { table: Table::new(2, 2), ..TableBox::default() });
    let attrs = ElementAttrs { rect: body, ..ElementAttrs::default() };
    let table = presentation.push_element(&Container::Slide(slides[0]), attrs, kind).unwrap();
    presentation.apply_all(edit::use_layout(&presentation, &slides, Some("Two")).unwrap()).unwrap();
    let two = presentation.layout_of(presentation.slide(slides[0]).unwrap()).unwrap();
    assert_eq!(presentation.element(table).unwrap().attrs.rect, two.placeholder("body1").unwrap().rect.unwrap());
}

#[test]
fn a_box_follows_the_design_of_another_presentation_and_ours() {
    let (presentation, slides) = talk();
    let mut other = Presentation::new();
    let (theme, place) = at_the_foot(presentation.theme("Ocean").unwrap());
    other.push_layout(Layout::preset_of("Content", Preset::Content, &theme, Size::default()));
    other.push_theme(theme);
    let after = edited(&presentation, |editor| editor.apply_design(&Selection::Nothing, Brought::design(&other)));
    assert_eq!([0, 1].map(|rank| title(&after, slides[rank]).1), [place, MOVED]);
    // The slides brought into the other presentation take its layouts, and their places.
    let brought = Brought::slides(&presentation, &[0, 1]);
    let after = edited(&other, |editor| editor.bring_slides(&Selection::Nothing, brought, BroughtFormatting::Ours));
    let titles: Vec<Rect> = after.slides().iter().map(|slide| slide.elements[0].attrs.rect).collect();
    assert_eq!(titles, [place, MOVED]);
}

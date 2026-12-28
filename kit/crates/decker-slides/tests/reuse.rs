//! Tests of what goes from one presentation to another: slides with their layouts, themes,
//! files and entries, and a whole design. Each is one step that undo takes back exactly.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use std::collections::BTreeMap;

use decker_slides::edit::{Change, EditError, Editor, Selection, Stamp};
use decker_slides::{
    Brought, BroughtFormatting, Container, ElementAttrs, ElementKind, Formula, Layout, PictureBox, Presentation,
    Preset, Rect, Size, SlideAttrs, TextBody, TextBox, Theme, TypstBox,
};
use decker_text::{Citation, CitationItem, Inline, InlineKind, Text};

/// A presentation of one theme, two layouts and two slides, in one accent.
fn talk(theme: &str, font: &str) -> Presentation {
    let mut presentation = Presentation::new();
    let mut own = Theme::standard(theme, Size::default());
    own.style.font = Some(font.into());
    presentation.push_theme(own);
    for (name, preset) in [("Title", Preset::Title), ("Content", Preset::Content)] {
        let layout = Layout::preset(name, preset, Size::default());
        presentation.push_layout(Layout { theme: Some(theme.into()), ..layout });
        presentation.push_slide(SlideAttrs { layout: Some(name.into()), ..SlideAttrs::default() });
    }
    presentation
}

/// Runs an edit, checks that undoing it gives the presentation back, and does it again.
fn edit(
    presentation: &mut Presentation,
    run: impl Fn(&mut Editor<'_>) -> Result<Change, EditError>,
) -> Result<Change, EditError> {
    let before = presentation.clone();
    let stamp = || Stamp { author: "Ada".into(), date: "2026-01-01".into() };
    let change = run(&mut Editor::new(presentation, stamp()))?;
    presentation.apply_all(change.undo).expect("undo applies");
    assert_eq!(presentation.slides(), before.slides());
    assert_eq!(presentation.layouts(), before.layouts());
    assert_eq!(presentation.themes(), before.themes());
    run(&mut Editor::new(presentation, stamp()))
}

/// The names of the layouts, then those of the themes.
fn names(presentation: &Presentation) -> (Vec<&str>, Vec<&str>) {
    (
        presentation.layouts().iter().map(|layout| layout.name.as_str()).collect(),
        presentation.themes().iter().map(|theme| theme.name.as_str()).collect(),
    )
}

/// The layout each slide names.
fn layouts_used(presentation: &Presentation) -> Vec<&str> {
    presentation.slides().iter().map(|slide| slide.attrs.layout.as_deref().unwrap_or("")).collect()
}

#[test]
fn slides_take_our_layouts_of_the_same_names() {
    let mut ours = talk("Ocean", "Fira Sans");
    let brought = Brought::slides(&talk("Desert", "Libertinus Serif"), &[1]);
    let after = Selection::Slides(vec![ours.slides()[0].id]);
    let change = edit(&mut ours, |editor| editor.bring_slides(&after, brought.clone(), BroughtFormatting::Ours));
    let change = change.expect("the slide is brought");
    assert_eq!(layouts_used(&ours), ["Title", "Content", "Content"]);
    assert_eq!(names(&ours), (vec!["Title", "Content"], vec!["Ocean"]));
    assert_eq!(change.selection, Selection::Slides(vec![ours.slides()[1].id]));
}

#[test]
fn a_slide_whose_layout_we_lack_keeps_its_formatting() {
    let mut ours = talk("Ocean", "Fira Sans");
    let mut theirs = talk("Desert", "Libertinus Serif");
    let columns = Layout::preset("Results", Preset::Section, Size::default());
    theirs.push_layout(Layout { theme: Some("Desert".into()), ..columns });
    theirs.push_slide(SlideAttrs { layout: Some("Results".into()), ..SlideAttrs::default() });
    let brought = Brought::slides(&theirs, &[1, 2]);
    assert_eq!(brought.count_unmatched(&ours), 1);
    edit(&mut ours, |editor| editor.bring_slides(&Selection::default(), brought.clone(), BroughtFormatting::Ours))
        .expect("the slide is brought");
    assert_eq!(names(&ours), (vec!["Title", "Content", "Results"], vec!["Ocean", "Desert"]));
    assert_eq!(ours.layout("Results").and_then(|layout| layout.theme.as_deref()), Some("Desert"));
    // The slide beside it, whose layout we have, takes ours, in our theme.
    assert_eq!(layouts_used(&ours), ["Title", "Content", "Content", "Results"]);
    assert_eq!(ours.layout("Content").and_then(|layout| layout.theme.as_deref()), Some("Ocean"));
}

#[test]
fn a_slide_drawn_with_a_theme_takes_ours_of_that_name_even_when_theirs_comes_for_a_layout() {
    let mut ours = talk("Ocean", "Fira Sans");
    let mut theirs = Presentation::new();
    theirs.push_theme(Theme::standard("Ocean", Size::default()));
    let layout = Layout::preset("Results", Preset::Section, Size::default());
    theirs.push_layout(Layout { theme: Some("Ocean".into()), ..layout });
    for name in ["Ocean", "Results"] {
        theirs.push_slide(SlideAttrs { layout: Some(name.into()), ..SlideAttrs::default() });
    }
    let brought = Brought::slides(&theirs, &[0, 1]);
    edit(&mut ours, |editor| editor.bring_slides(&Selection::default(), brought.clone(), BroughtFormatting::Ours))
        .expect("the slides are brought");
    assert_eq!(layouts_used(&ours), ["Title", "Content", "Ocean", "Results"]);
    assert_eq!(ours.layout("Results").and_then(|layout| layout.theme.as_deref()), Some("Ocean 2"));
}

#[test]
fn slides_that_keep_their_formatting_bring_layouts_and_themes_once() {
    let mut ours = talk("Ocean", "Fira Sans");
    let brought = Brought::slides(&talk("Ocean", "Libertinus Serif"), &[1]);
    let bring = |editor: &mut Editor<'_>| {
        editor.bring_slides(&Selection::default(), brought.clone(), BroughtFormatting::Theirs)
    };
    edit(&mut ours, bring).expect("the slide is brought");
    // Another theme has the name: theirs is renamed, and so is the layout, which is in it.
    assert_eq!(names(&ours), (vec!["Title", "Content", "Content 2"], vec!["Ocean", "Ocean 2"]));
    assert_eq!(ours.layout("Content 2").and_then(|layout| layout.theme.as_deref()), Some("Ocean 2"));
    assert_eq!(layouts_used(&ours), ["Title", "Content", "Content 2"]);
    // A second time, the ones brought are found again: "Ocean 2" is what they are.
    edit(&mut ours, bring).expect("the slide is brought again");
    assert_eq!(names(&ours).1, ["Ocean", "Ocean 2"]);
    assert_eq!(layouts_used(&ours), ["Title", "Content", "Content 2", "Content 2"]);
}

#[test]
fn nothing_brought_changes_nothing() {
    let mut ours = talk("Ocean", "Fira Sans");
    let nothing = Brought::slides(&ours, &[9]);
    let done =
        edit(&mut ours, |editor| editor.bring_slides(&Selection::default(), nothing.clone(), BroughtFormatting::Ours));
    assert!(matches!(done, Err(EditError::EmptyClipboard)));
}

#[test]
fn slides_of_another_size_are_fitted() {
    let mut theirs = Presentation::new();
    theirs.settings.size = Size { width: 400.0, height: 300.0 };
    let slide = theirs.push_slide(SlideAttrs::default());
    let mut body = TextBody::plain(&["Deep"]);
    body.paragraphs[0].size = Some(10.0);
    let attrs = ElementAttrs { rect: Rect::new(0.0, 0.0, 400.0, 300.0), ..ElementAttrs::default() };
    theirs.push_element(&Container::Slide(slide), attrs, ElementKind::Text(TextBox { body, ..TextBox::default() }));
    let mut brought = Brought::slides(&theirs, &[0]);
    brought.fit(Size { width: 1600.0, height: 600.0 });
    let element = &brought.slides[0].elements[0];
    assert_eq!(element.attrs.rect, Rect::new(400.0, 0.0, 800.0, 600.0));
    let ElementKind::Text(text) = &element.kind else { panic!("a text") };
    assert_eq!(text.body.paragraphs[0].size, Some(20.0));
}

#[test]
fn a_design_replaces_the_one_there_is() {
    let mut ours = talk("Ocean", "Fira Sans");
    let own = Layout::preset("Mine", Preset::Content, Size::default());
    ours.push_layout(Layout { theme: Some("Ocean".into()), ..own });
    ours.push_slide(SlideAttrs { layout: Some("Ocean".into()), ..SlideAttrs::default() });
    let design = Brought::design(&talk("Desert", "Libertinus Serif"));
    edit(&mut ours, |editor| editor.apply_design(&Selection::default(), design.clone())).expect("applied");
    assert_eq!(names(&ours), (vec!["Title", "Content", "Mine"], vec!["Desert"]));
    assert_eq!(ours.layout("Mine").and_then(|layout| layout.theme.as_deref()), Some("Desert"));
    assert_eq!(layouts_used(&ours), ["Title", "Content", "Desert"]);
    // Applied again, it changes no name.
    edit(&mut ours, |editor| editor.apply_design(&Selection::default(), design.clone())).expect("applied again");
    assert_eq!(names(&ours), (vec!["Title", "Content", "Mine"], vec!["Desert"]));
}

#[test]
fn what_slides_need_is_found_and_files_are_renamed() {
    let mut theirs = Presentation::new();
    let slide = theirs.push_slide(SlideAttrs::default());
    let on = Container::Slide(slide);
    let mut picture = PictureBox::default();
    picture.picture.source = "figures/tank.png".into();
    let item = CitationItem { key: "gill1982".into(), ..CitationItem::default() };
    let citation = Citation { items: vec![item], form: decker_text::CitationForm::default() };
    picture.picture.caption = Text::from_inlines(vec![Inline::new(InlineKind::Citation(citation))]);
    theirs.push_element(&on, ElementAttrs::default(), ElementKind::Picture(picture));
    let typst = TypstBox { source: "#image(\"figures/tank.png\") #text(\"Tank\")".into() };
    theirs.push_element(&on, ElementAttrs::default(), ElementKind::Typst(typst));
    let formula = Formula { source: "speed^2".into(), ..Formula::default() };
    theirs.push_element(&on, ElementAttrs::default(), ElementKind::Formula(formula));

    let mut brought = Brought::slides(&theirs, &[0]);
    let needs = brought.needs();
    assert_eq!(needs.files.iter().collect::<Vec<_>>(), ["figures/tank.png"]);
    assert_eq!(needs.quoted.iter().collect::<Vec<_>>(), ["Tank", "figures/tank.png"]);
    assert_eq!(needs.entries.iter().collect::<Vec<_>>(), ["gill1982"]);
    assert!(needs.sources.contains(&"speed^2".to_string()));

    brought.rename_entries(&BTreeMap::from([("gill1982".into(), "gill1982a".into())]));
    assert_eq!(brought.needs().entries.iter().collect::<Vec<_>>(), ["gill1982a"]);

    brought.rename_files(&BTreeMap::from([("figures/tank.png".into(), "figures/tank-2.png".into())]));
    assert_eq!(brought.needs().files.iter().collect::<Vec<_>>(), ["figures/tank-2.png"]);
    let ElementKind::Typst(typst) = &brought.slides[0].elements[1].kind else { panic!("Typst") };
    assert_eq!(typst.source, "#image(\"figures/tank-2.png\") #text(\"Tank\")");
}

#[test]
fn a_presentation_made_of_a_design_can_be_added_to() {
    let mut theirs = talk("Ocean", "Fira Sans");
    let logo = ElementKind::Formula(Formula { source: "pi".into(), ..Formula::default() });
    theirs.push_element(&Container::Theme("Ocean".into()), ElementAttrs::default(), logo);
    let mut started = Brought::design(&theirs).into_presentation();
    let add = decker_slides::edit::Command::AddSlide { layout: Some("Title".into()) };
    edit(&mut started, |editor| editor.run(add.clone(), &Selection::default())).expect("a slide is added");
    assert_eq!((started.slides().len(), started.themes()[0].elements.len()), (1, 1));
}

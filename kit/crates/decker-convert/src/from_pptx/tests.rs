//! Round trips: presentations written by decker's export and read back, equal to what
//! was written wherever the format carries it.

use decker_doc::{Asked, Picture, Printed};
use decker_slides::{
    Changes, Container, Effect, ElementAttrs, ElementKind, Formula, Presentation, Rect, Shape, SlideAttrs, SlidesPdf,
    Step, Transition, TypstBox,
};
use decker_text::{Inline, InlineKind, Text};

use super::read;
use crate::pptx::tests::{color, sample};
use crate::pptx::write;

/// A presentation written and read back.
fn round_trip(presentation: &Presentation, folder: &std::path::Path) -> super::Imported {
    let written = write(&presentation.printed(SlidesPdf::Everything, Asked::default()).expect("slides"), folder)
        .expect("written");
    read(&written.bytes).expect("read")
}

/// The source of a formula as it comes back from Office math: Typst written anew.
fn as_read_back(source: &str) -> String {
    let definitions = crate::docx::formula::Symbols::new(None, "en").at(None);
    let omml = crate::docx::formula::omml(&definitions, source).expect("Office math");
    let text =
        format!("<m:oMath xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\">{omml}</m:oMath>");
    let tree = roxmltree::Document::parse(&text).expect("well formed");
    crate::math::from_omml::formula(tree.root_element())
}

/// The sample as the file carries it: its picture under the file's name, its formulas
/// in Typst written anew.
fn as_carried(mut presentation: Presentation) -> Presentation {
    let slide = presentation.slides()[1].id;
    let mut operations = Vec::new();
    for element in &presentation.slide(slide).expect("the slide").elements {
        let mut kind = element.kind.clone();
        match &mut kind {
            ElementKind::Picture(picture) => picture.picture.source = String::from("media/image1.png"),
            ElementKind::Formula(formula) => formula.source = as_read_back(&formula.source),
            ElementKind::Text(text_box) => {
                for paragraph in &mut text_box.body.paragraphs {
                    let inlines: Vec<Inline> = paragraph
                        .text
                        .inlines()
                        .iter()
                        .map(|inline| match &inline.kind {
                            InlineKind::Math(math) => Inline::math(&as_read_back(&math.source)),
                            _ => inline.clone(),
                        })
                        .collect();
                    paragraph.text = Text::from_inlines(inlines);
                }
            }
            _ => continue,
        }
        operations.push(decker_slides::Operation::SetKind { element: element.id, kind });
    }
    for operation in operations {
        presentation.apply(operation).expect("changed");
    }
    // Placeholders placed in fractions of the slide land on PowerPoint's grid.
    let snap = |placeholders: &mut Vec<decker_slides::Placeholder>| {
        for placeholder in placeholders {
            placeholder.rect = placeholder.rect.map(|rect| {
                let on_grid = super::xml::on_grid;
                Rect::new(on_grid(rect.x), on_grid(rect.y), on_grid(rect.width), on_grid(rect.height))
            });
        }
    };
    for mut theme in presentation.themes().to_vec() {
        snap(&mut theme.placeholders);
        presentation.push_theme(theme);
    }
    for mut layout in presentation.layouts().to_vec() {
        snap(&mut layout.placeholders);
        presentation.push_layout(layout);
    }
    presentation
}

#[test]
fn the_sample_comes_back_as_it_was_written() {
    let (presentation, place) = sample();
    let imported = round_trip(&presentation, place.path());
    let expected = as_carried(presentation).renumbered();
    let found = imported.presentation.renumbered();
    assert_eq!(found.meta, expected.meta);
    assert_eq!(found.settings, expected.settings);
    assert_eq!(found.themes(), expected.themes());
    assert_eq!(found.layouts(), expected.layouts());
    for (rank, (found, expected)) in found.slides().iter().zip(expected.slides()).enumerate() {
        assert_eq!(found.attrs, expected.attrs, "slide {}", rank + 1);
        assert_eq!(found.notes, expected.notes, "slide {}", rank + 1);
        for (found, expected) in found.elements.iter().zip(&expected.elements) {
            assert_eq!(found, expected, "slide {}", rank + 1);
        }
        assert_eq!(found.elements.len(), expected.elements.len(), "slide {}", rank + 1);
    }
    assert_eq!(found, expected);
    assert!(imported.diagnostics.is_empty(), "{:?}", imported.diagnostics);
    let names: Vec<&str> = imported.files.iter().map(|file| file.name.as_str()).collect();
    assert_eq!(names, ["media/image1.png"]);
}

#[test]
fn a_presentation_without_themes_comes_back_without_them() {
    let mut presentation = Presentation::new();
    let slide = presentation.push_slide(SlideAttrs { name: "Only".into(), ..SlideAttrs::default() });
    let attrs = ElementAttrs { rect: Rect::new(10.0, 20.0, 30.0, 40.0), ..ElementAttrs::default() };
    presentation.push_element(&Container::Slide(slide), attrs, ElementKind::Shape(Shape::default()));
    let imported = round_trip(&presentation, std::path::Path::new("."));
    // The file's master is Office's theme: it comes back as a theme.
    assert_eq!(imported.presentation.themes().len(), 1);
    assert_eq!(imported.presentation.themes()[0].style, decker_slides::Style::default());
    assert!(imported.presentation.layouts().is_empty());
    assert_eq!(imported.presentation.renumbered().slides(), presentation.renumbered().slides());
}

#[test]
fn builds_and_transitions_come_back() {
    let mut presentation = Presentation::new();
    let transition = Transition { effect: Effect::Push, duration: 1.25 };
    let slide = presentation.push_slide(SlideAttrs { transition, ..SlideAttrs::default() });
    let steps = vec![
        Step { at: 1, changes: Changes { opacity: Some(0.5), ..Changes::default() }, duration: 0.4, ..Step::default() },
        Step {
            at: 2,
            changes: Changes { rotation: Some(30.0), fill: Some(color(0, 0x80, 0).into()), ..Changes::default() },
            duration: 1.0,
            easing: decker_slides::Easing::EaseOut,
            ..Step::default()
        },
        Step {
            at: 2,
            changes: Changes { rect: Some(Rect::new(200.0, 100.0, 50.0, 25.0)), ..Changes::default() },
            trigger: decker_slides::Trigger::After,
            order: 1,
            duration: 0.5,
            delay: 0.25,
            ..Step::default()
        },
        Step::disappear(3),
    ];
    let attrs = ElementAttrs { rect: Rect::new(100.0, 100.0, 100.0, 50.0), steps, ..ElementAttrs::default() };
    presentation.push_element(&Container::Slide(slide), attrs, ElementKind::Shape(Shape::default()));
    let hidden = Step { changes: Changes { opacity: Some(0.0), ..Changes::default() }, ..Step::default() };
    let attrs = ElementAttrs {
        rect: Rect::new(0.0, 0.0, 10.0, 10.0),
        steps: vec![hidden, Step::appear(1)],
        ..ElementAttrs::default()
    };
    presentation.push_element(&Container::Slide(slide), attrs, ElementKind::Shape(Shape::default()));
    let imported = round_trip(&presentation, std::path::Path::new("."));
    assert!(imported.diagnostics.is_empty(), "{:?}", imported.diagnostics);
    let found = imported.presentation.renumbered();
    let expected = presentation.renumbered();
    assert_eq!(found.slides()[0].attrs, expected.slides()[0].attrs);
    for (found, expected) in found.slides()[0].elements.iter().zip(&expected.slides()[0].elements) {
        assert_eq!(found.attrs.steps, expected.attrs.steps);
    }
}

#[test]
fn a_list_that_comes_paragraph_by_paragraph_comes_back_so() {
    let mut presentation = Presentation::new();
    let slide = Container::Slide(presentation.push_slide(SlideAttrs::default()));
    let reveal = |by, from| ElementAttrs {
        rect: Rect::new(10.0, 10.0, 400.0, 200.0),
        reveal: Some(decker_slides::Reveal { by, from }),
        ..ElementAttrs::default()
    };
    let list = decker_slides::TextBox {
        body: decker_slides::TextBody::plain(&["One", "Two", "Three"]),
        ..decker_slides::TextBox::default()
    };
    let by_paragraph = reveal(decker_slides::RevealBy::Paragraphs, 2);
    presentation.push_element(&slide, by_paragraph.clone(), ElementKind::Text(list));
    let imported = round_trip(&presentation, std::path::Path::new("."));
    assert!(imported.diagnostics.is_empty(), "{:?}", imported.diagnostics);
    let found = &imported.presentation.slides()[0].elements[0];
    // PowerPoint keeps no empty click: the first one comes at the first click there.
    assert_eq!(found.attrs.reveal.map(|reveal| reveal.from), Some(1));
    assert_eq!((found.last_step(), found.attrs.steps.len()), (3, 0));
}

#[test]
fn paragraphs_that_come_together_or_with_the_slide_come_back_so() {
    let mut presentation = Presentation::new();
    let slide = Container::Slide(presentation.push_slide(SlideAttrs::default()));
    let mut body = decker_slides::TextBody::plain(&["Title", "Two", "Three", "", "Five"]);
    for (paragraph, click) in body.paragraphs.iter_mut().zip([None, None, Some(1), Some(1), None]) {
        paragraph.click = click;
    }
    let attrs = ElementAttrs {
        rect: Rect::new(10.0, 10.0, 400.0, 200.0),
        reveal: Some(decker_slides::Reveal { by: decker_slides::RevealBy::Paragraphs, from: 0 }),
        ..ElementAttrs::default()
    };
    let list = decker_slides::TextBox { body, ..decker_slides::TextBox::default() };
    presentation.push_element(&slide, attrs, ElementKind::Text(list));
    let imported = round_trip(&presentation, std::path::Path::new("."));
    assert!(imported.diagnostics.is_empty(), "{:?}", imported.diagnostics);
    let found = &imported.presentation.slides()[0].elements[0];
    assert_eq!(found.reveal_clicks(), [0, 1, 1, 1, 2]);
}

#[test]
fn typst_elements_and_formulas_come_back() {
    let mut presentation = Presentation::new();
    let slide = Container::Slide(presentation.push_slide(SlideAttrs::default()));
    let attrs = ElementAttrs { rect: Rect::new(10.0, 10.0, 200.0, 100.0), ..ElementAttrs::default() };
    let typst = TypstBox { source: "#circle(radius: 1cm)".into() };
    presentation.push_element(&slide, attrs.clone(), ElementKind::Typst(typst.clone()));
    let formula =
        Formula { source: "x^2".into(), size: Some(30.0), color: Some(color(0x80, 0, 0).into()), ..Formula::default() };
    presentation.push_element(&slide, attrs.clone(), ElementKind::Formula(formula.clone()));
    let inside = ElementAttrs { rect: Rect::new(0.25, 0.5, 0.5, 0.25), rotation: 20.0, ..ElementAttrs::default() };
    let inside = presentation.new_element(inside, ElementKind::Typst(typst.clone()));
    presentation.push_element(
        &slide,
        attrs.clone(),
        ElementKind::Group(decker_slides::Group { elements: vec![inside.clone()] }),
    );
    let imported = round_trip(&presentation, std::path::Path::new("."));
    let elements = &imported.presentation.slides()[0].elements;
    assert_eq!(elements[0].kind, ElementKind::Typst(typst));
    // The picture is larger than the element, which has its own size again.
    let near = |one: Rect, other: Rect| {
        let sides = |rect: Rect| [rect.x, rect.y, rect.width, rect.height];
        sides(one).into_iter().zip(sides(other)).all(|(one, other)| (one - other).abs() < 0.001)
    };
    assert!(near(elements[0].attrs.rect, attrs.rect), "{:?}", elements[0].attrs.rect);
    let ElementKind::Group(group) = &elements[2].kind else { panic!("{:?}", elements[2]) };
    assert!(near(group.elements[0].attrs.rect, inside.attrs.rect), "{:?}", group.elements[0]);
    assert_eq!((&group.elements[0].kind, group.elements[0].attrs.rotation), (&inside.kind, 20.0));
    assert_eq!(elements[1].kind, ElementKind::Formula(formula));
}

#[test]
fn a_picture_that_is_not_there_comes_back_as_its_stand_in() {
    let mut presentation = Presentation::new();
    let slide = Container::Slide(presentation.push_slide(SlideAttrs::default()));
    let picture = decker_slides::PictureBox {
        picture: Picture { source: "gone.png".into(), ..Picture::default() },
        ..Default::default()
    };
    presentation.push_element(&slide, ElementAttrs::default(), ElementKind::Picture(picture));
    let imported = round_trip(&presentation, std::path::Path::new("."));
    let ElementKind::Shape(shape) = &imported.presentation.slides()[0].elements[0].kind else { panic!("a shape") };
    assert_eq!(shape.body.to_plain(), "[gone.png]");
}

#[test]
fn a_file_that_is_not_a_presentation_is_refused() {
    let word =
        crate::docx::write(&Printed::of(&decker_doc::Document::new()), std::path::Path::new(".")).expect("written");
    assert!(matches!(read(&word.bytes), Err(crate::ConvertError::NotPowerPoint(_))));
    assert!(matches!(read(b"not a zip"), Err(crate::ConvertError::Zip(_))));
}

#[test]
fn import_writes_the_presentation_and_its_pictures() {
    let (presentation, place) = sample();
    let file = place.path().join("talk.pptx");
    crate::pptx::export(
        &presentation.printed(SlidesPdf::Everything, Asked::default()).expect("slides"),
        place.path(),
        &file,
    )
    .expect("exported");
    let to = place.path().join("imported");
    let imported = super::import(&file, &to, false).expect("imported");
    let text = std::fs::read_to_string(to.join("presentation.toml")).expect("written");
    let again = decker_slides::format::read(&text, &std::collections::BTreeSet::new()).expect("read");
    assert_eq!(again.renumbered(), imported.presentation.renumbered());
    assert!(std::fs::read_dir(to.join("media")).expect("a folder").count() > 0);
}

#[test]
fn a_slide_not_in_the_talk_is_hidden_and_comes_back_in_the_handout_only() {
    let mut presentation = Presentation::new();
    for tags in ["", "talk", "handout", "draft"] {
        presentation.push_slide(SlideAttrs { only: decker_doc::tags_in([tags]), ..SlideAttrs::default() });
    }
    let written = write(
        &presentation.printed(SlidesPdf::Everything, Asked::default()).expect("slides"),
        std::path::Path::new("."),
    )
    .expect("written");
    let parts = crate::pptx::tests::parts(&written.bytes);
    let hidden: Vec<bool> = (1..=4)
        .map(|rank| crate::pptx::tests::part(&parts, &format!("ppt/slides/slide{rank}.xml")).contains(" show=\"0\""))
        .collect();
    assert_eq!(hidden, [false, false, true, true]);
    let back = read(&written.bytes).expect("read");
    let read: Vec<String> = back.presentation.slides().iter().map(|slide| slide.attrs.only.join(" ")).collect();
    assert_eq!(read, ["", "", "handout", "handout"]);
}

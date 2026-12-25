//! The colors of the theme in a PowerPoint file: what is painted with a role follows the theme
//! there too, and comes back as the role.

use decker_doc::Table;
use decker_slides::{
    Changes, Container, ElementAttrs, ElementKind, Formula, Layout, Paragraph, Presentation, Preset, Shape, Size,
    SlideAttrs, Step, Stroke, TableBox, TextBody, TextBox, Theme,
};
use decker_text::{CharStyle, Color, Paint, Role, Text};

use super::read;
use crate::pptx::markup::slot;
use crate::pptx::tests::{color, part, parts};
use crate::pptx::write;

/// A dark theme with every color its own.
fn night() -> Theme {
    let mut theme = Theme::standard("Night", Size::default());
    theme.background = Some(color(0x11, 0x1c, 0x2e));
    theme.style.color = Some(color(0xf2, 0xf4, 0xf8));
    theme.style.accent = Some(color(0x6d, 0xb3, 0xf2));
    theme.style.quiet = Some(color(0x9a, 0xa7, 0xb8));
    theme.style.palette = vec![color(1, 2, 3), color(4, 5, 6), color(7, 8, 9), color(10, 11, 12), color(13, 14, 15)];
    theme
}

/// A word painted with a role.
fn word(role: Role) -> TextBody {
    let style = CharStyle { color: Some(Paint::Theme(role)), ..CharStyle::default() };
    let text = Text::styled(role.name(), style);
    TextBody { paragraphs: vec![Paragraph { text, ..Paragraph::default() }], ..TextBody::default() }
}

/// A talk whose slides, one for each layout of `layouts`, paint with every role.
fn talk(theme: Theme, layouts: &[Option<&str>]) -> Presentation {
    let mut presentation = Presentation::new();
    let mut layout = Layout::preset_of("Content", Preset::Content, &theme, Size::default());
    layout.background = Some(Paint::Theme(Role::Color2));
    presentation.push_theme(theme);
    presentation.push_layout(layout);
    for name in layouts {
        let attrs = SlideAttrs {
            layout: name.map(String::from),
            background: Some(Paint::Theme(Role::Quiet)),
            ..SlideAttrs::default()
        };
        let slide = Container::Slide(presentation.push_slide(attrs));
        for role in Role::ALL {
            let paint = Paint::Theme(role);
            let stroke = Some(Stroke { color: paint, width: 1.0 });
            let changes = Changes { fill: Some(paint), ..Changes::default() };
            let steps = vec![Step { at: 1, changes, ..Step::default() }];
            let shape = Shape { fill: Some(paint), stroke, ..Shape::default() };
            presentation.push_element(
                &slide,
                ElementAttrs { steps, ..ElementAttrs::default() },
                ElementKind::Shape(shape),
            );
            let text = TextBox { body: word(role), ..TextBox::default() };
            presentation.push_element(&slide, ElementAttrs::default(), ElementKind::Text(text));
        }
        let formula = Formula { source: "x".into(), color: Some(Paint::Theme(Role::Color3)), ..Formula::default() };
        presentation.push_element(&slide, ElementAttrs::default(), ElementKind::Formula(formula));
        let mut table = Table::new(2, 1);
        table.rows = vec![vec![Text::plain("Depth")], vec![Text::plain("1 m")]];
        table.header_rows = 1;
        presentation.push_element(
            &slide,
            ElementAttrs::default(),
            ElementKind::Table(TableBox { table, ..TableBox::default() }),
        );
    }
    presentation
}

/// Written, then read back, with the parts of the file.
fn round_trip(presentation: &Presentation) -> (Presentation, std::collections::HashMap<String, Vec<u8>>) {
    let written = write(presentation, None, std::path::Path::new(".")).expect("written");
    (read(&written.bytes).expect("read").presentation, parts(&written.bytes))
}

/// Every paint of a slide, its background first.
fn paints(presentation: &Presentation, rank: usize) -> Vec<Paint> {
    let slide = &presentation.slides()[rank];
    let mut found: Vec<Paint> = slide.attrs.background.into_iter().collect();
    for element in &slide.elements {
        element.clone().each_paint(&mut |paint| found.push(*paint));
    }
    found
}

#[test]
fn what_is_painted_with_the_theme_is_so_in_powerpoint_and_comes_back() {
    let presentation = talk(night(), &[Some("Content")]);
    let (back, parts) = round_trip(&presentation);
    let slide = part(&parts, "ppt/slides/slide1.xml");
    for role in Role::ALL {
        assert!(slide.contains(&format!("<a:schemeClr val=\"{}\"/>", slot(role))), "{role:?}: {slide}");
    }
    let theme = &back.themes()[0];
    assert_eq!((&theme.style, theme.background), (&night().style, night().background));
    assert_eq!(back.layouts()[0].background, Some(Paint::Theme(Role::Color2)));
    assert_eq!(paints(&back, 0), paints(&presentation, 0), "the header of the table included: it has no color");
}

#[test]
fn a_theme_that_chose_nothing_still_has_its_roles() {
    let presentation = talk(Theme::standard("Plain", Size::default()), &[Some("Content"), None]);
    let (back, _) = round_trip(&presentation);
    let theme = &back.themes()[0];
    assert_eq!((theme.style.accent, theme.style.quiet, theme.background), (None, None, None));
    assert!(theme.style.palette.is_empty());
    // The five of the palette are the accent there: which of the names comes back does not matter.
    let colors = back.colors_of(&back.layouts()[0]);
    for rank in 0..2 {
        let seen = |of: &Presentation| paints(of, rank).into_iter().map(|one| colors.color(one)).collect::<Vec<_>>();
        assert_eq!(seen(&back), seen(&presentation));
        assert!(paints(&back, rank).contains(&Paint::Theme(Role::Accent)));
    }
}

#[test]
fn a_slide_whose_theme_is_not_the_master_keeps_its_colors() {
    let mut presentation = talk(Theme::standard("Plain", Size::default()), &[Some("Dark"), None]);
    let mut dark = Layout::preset_of("Dark", Preset::Content, &night(), Size::default());
    dark.background = Some(Paint::Theme(Role::Accent));
    presentation.push_theme(night());
    presentation.push_layout(dark);
    let (back, parts) = round_trip(&presentation);
    let slide = part(&parts, "ppt/slides/slide1.xml");
    assert!(!slide.contains("schemeClr"), "{slide}");
    let colors = presentation.colors_of(&presentation.layout_of(&presentation.slides()[0]).expect("a layout"));
    let fixed: Vec<Paint> = paints(&presentation, 0).into_iter().map(|one| Paint::Fixed(colors.color(one))).collect();
    let mut found = paints(&back, 0);
    // Under the other master the header of the table has its color written: the accent of its own theme.
    let sky: Color = color(0x6d, 0xb3, 0xf2);
    assert!(found.contains(&Paint::Fixed(sky)));
    found.truncate(fixed.len());
    assert_eq!(found, fixed);
    let dark = back.layouts().iter().find(|layout| layout.name == "Dark").expect("the layout");
    assert_eq!(dark.background, Some(Paint::Fixed(sky)));
}

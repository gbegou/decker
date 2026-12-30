//! The colors of the theme in a PowerPoint file: what is painted with a role follows the theme
//! there too, and comes back as the role.

use decker_doc::{Asked, Table};
use decker_slides::{
    Changes, Container, ElementAttrs, ElementKind, Formula, Layout, Paragraph, PictureBox, Presentation, Preset, Shape,
    Size, SlideAttrs, SlidesPdf, Step, Stroke, TableBox, TextBody, TextBox, Theme,
};
use decker_text::{CharStyle, Color, Paint, Role, Text};

use super::read;
use crate::pptx::markup::slot;
use crate::pptx::tests::{color, part, parts};
use crate::pptx::write;

/// A dark theme with every color its own.
fn night() -> Theme {
    let mut theme = Theme::standard("Night", Size::default());
    theme.background = Some(color(0x11, 0x1c, 0x2e).into());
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
            let stroke = Some(Stroke::new(paint, 1.0));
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
    let written = write(
        &presentation.printed(SlidesPdf::Everything, Asked::default()).expect("slides"),
        std::path::Path::new("."),
    )
    .expect("written");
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

#[test]
fn a_lighter_or_darker_color_of_the_theme_stays_one() {
    let mut presentation = talk(night(), &[Some("Content")]);
    let slide = Container::Slide(presentation.slides()[0].id);
    let tones = ["accent+40", "accent-25", "color1+80", "text-50", "background+10"];
    for tone in tones {
        let shape = Shape { fill: Paint::parse(tone), ..Shape::default() };
        presentation.push_element(&slide, ElementAttrs::default(), ElementKind::Shape(shape));
    }
    let (back, parts) = round_trip(&presentation);
    let written = part(&parts, "ppt/slides/slide1.xml");
    let lighter = "<a:schemeClr val=\"accent1\"><a:lumMod val=\"60000\"/><a:lumOff val=\"40000\"/></a:schemeClr>";
    assert!(written.contains(lighter), "{written}");
    assert!(written.contains("<a:schemeClr val=\"accent1\"><a:lumMod val=\"75000\"/></a:schemeClr>"), "{written}");
    let found: Vec<String> = paints(&back, 0).iter().map(Paint::to_string).collect();
    assert_eq!(found[found.len() - tones.len()..], tones);
}

/// A slide of a light theme on a dark layout, or with a dark background of its own: a title, a free text
/// and a figure.
fn dark_slide(of_layout: bool) -> Presentation {
    let mut theme = Theme::standard("Sea", Size::default());
    theme.style.color = Some(color(0x1b, 0x2a, 0x3a));
    let mut layout = Layout::preset_of("Content", Preset::Content, &theme, Size::default());
    let navy = Some(Paint::Fixed(color(0x0b, 0x3d, 0x5c)));
    layout.background = navy.filter(|_| of_layout);
    let mut presentation = Presentation::new();
    presentation.push_theme(theme);
    presentation.push_layout(layout);
    let background = navy.filter(|_| !of_layout);
    let attrs = SlideAttrs { layout: Some("Content".into()), background, ..SlideAttrs::default() };
    let slide = Container::Slide(presentation.push_slide(attrs));
    for (placeholder, words) in [(Some("title".to_string()), "Tides"), (None, "Free")] {
        let text = TextBox { placeholder, body: TextBody::plain(&[words]), ..TextBox::default() };
        presentation.push_element(&slide, ElementAttrs::default(), ElementKind::Text(text));
    }
    presentation
}

#[test]
fn a_text_not_read_on_a_dark_slide_is_white_in_powerpoint_too() {
    let white = "<a:solidFill><a:srgbClr val=\"FFFFFF\"/></a:solidFill>";
    for of_layout in [true, false] {
        let (_, parts) = round_trip(&dark_slide(of_layout));
        let slide = part(&parts, "ppt/slides/slide1.xml");
        let (title, free) = slide.split_once("Tides").expect("the title");
        assert!(free.contains(white), "{free}");
        // The title has its color from the layout when the layout is dark, so that a new slide has it too.
        assert_eq!(title.contains(white), !of_layout, "{title}");
        let layout = part(&parts, "ppt/slideLayouts/slideLayout1.xml");
        assert_eq!(layout.contains(white), of_layout, "{layout}");
        assert_eq!(layout.contains("showMasterSp=\"0\""), of_layout, "the foot of the master would not be read");
    }
}

#[test]
fn a_blue_title_lost_on_a_dark_slide_or_layout_is_white_in_powerpoint_too() {
    let white = "<a:solidFill><a:srgbClr val=\"FFFFFF\"/></a:solidFill>";
    for of_layout in [true, false] {
        let mut presentation = dark_slide(of_layout);
        let mut theme = presentation.themes()[0].clone();
        theme.placeholders[0].style.color = Some(Paint::Fixed(color(0x0b, 0x5c, 0x8a)));
        presentation.apply(decker_slides::Operation::SetTheme { name: "Sea".into(), theme }).expect("the theme");
        let (back, parts) = round_trip(&presentation);
        let slide = part(&parts, "ppt/slides/slide1.xml");
        let (title, _) = slide.split_once("Tides").expect("the title");
        assert_eq!(title.contains(white), !of_layout, "{title}");
        let layout = part(&parts, "ppt/slideLayouts/slideLayout1.xml");
        assert_eq!(layout.contains(white), of_layout, "{layout}");
        let ElementKind::Text(title) = &back.slides()[0].elements[0].kind else { panic!("the title") };
        assert_eq!(title.body.paragraphs[0].text.style_at(1).color, None, "white by itself, not by choice");
        assert_eq!(back.look_of(&back.slides()[0]).text_in("title"), decker_slides::WHITE);
    }
}

#[test]
fn the_foot_of_the_theme_is_read_on_a_slide_with_its_own_dark_background() {
    let mut presentation = dark_slide(false);
    let foot = |words: &str, x: f64| {
        let text = TextBox { body: TextBody::plain(&[words]), ..TextBox::default() };
        let attrs = ElementAttrs { rect: decker_slides::Rect::new(x, 500.0, 200.0, 25.0), ..ElementAttrs::default() };
        (attrs, ElementKind::Text(text))
    };
    let plain = SlideAttrs { layout: Some("Content".into()), ..SlideAttrs::default() };
    presentation.push_slide(plain);
    let theme = Container::Theme("Sea".into());
    for (attrs, kind) in [foot("Harbor days", 40.0), foot("{{slide}}", 700.0)] {
        presentation.push_element(&theme, attrs, kind);
    }
    let (back, parts) = round_trip(&presentation);
    let dark = part(&parts, "ppt/slides/slide1.xml");
    assert!(dark.contains("showMasterSp=\"0\"") && dark.contains("type=\"slidenum\""), "{dark}");
    let (_, after) = dark.split_once("Harbor days").expect("the foot is on the slide");
    let (before, _) = dark.split_once("Harbor days").expect("the foot is on the slide");
    assert!(before.contains("FFFFFF"), "{before}{after}");
    let light = part(&parts, "ppt/slides/slide2.xml");
    assert!(!light.contains("showMasterSp") && !light.contains("Harbor days"), "{light}");
    assert_eq!(back.slides()[0].elements.len(), 2, "the foot is the theme's, not the slide's, when it comes back");
    assert_eq!(back.themes()[0].elements.len(), 2);
}

#[test]
fn a_figure_on_a_dark_slide_has_its_white_plate_in_powerpoint() {
    let folder = tempfile::tempdir().expect("a folder");
    std::fs::write(folder.path().join("a.png"), crate::docx::tests::PICTURE).expect("written");
    for plate in [None, Some(false)] {
        let mut presentation = dark_slide(true);
        let slide = Container::Slide(presentation.slides()[0].id);
        let picture = decker_doc::Picture { source: "a.png".into(), ..Default::default() };
        let boxed = PictureBox { picture, plate, ..PictureBox::default() };
        presentation.push_element(&slide, ElementAttrs::default(), ElementKind::Picture(boxed));
        let written =
            write(&presentation.printed(SlidesPdf::Everything, Asked::default()).expect("slides"), folder.path())
                .expect("written");
        let shown = part(&parts(&written.bytes), "ppt/slides/slide1.xml");
        assert_eq!(shown.contains("</a:prstGeom><a:solidFill><a:srgbClr val=\"FFFFFF\"/>"), plate.is_none(), "{shown}");
        let back = read(&written.bytes).expect("read").presentation;
        let ElementKind::Picture(found) = &back.slides()[0].elements[2].kind else { panic!("a picture") };
        assert_eq!(found.plate, plate);
    }
}

#[test]
fn a_drawing_on_a_plate_goes_in_as_its_png_alone() {
    let folder = tempfile::tempdir().expect("a folder");
    let drawing =
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="4" height="2"/></svg>"#;
    std::fs::write(folder.path().join("a.svg"), drawing).expect("written");
    for plate in [None, Some(false)] {
        let mut presentation = dark_slide(true);
        let slide = Container::Slide(presentation.slides()[0].id);
        let picture = decker_doc::Picture { source: "a.svg".into(), ..Default::default() };
        let boxed = PictureBox { picture, plate, ..PictureBox::default() };
        presentation.push_element(&slide, ElementAttrs::default(), ElementKind::Picture(boxed));
        let parts = parts(
            &write(&presentation.printed(SlidesPdf::Everything, Asked::default()).expect("slides"), folder.path())
                .expect("written")
                .bytes,
        );
        let vector = plate.is_some();
        assert_eq!(part(&parts, "ppt/slides/slide1.xml").contains("svgBlip"), vector);
        assert_eq!(parts.contains_key("ppt/media/image1.svg"), vector, "no file that nothing names");
        assert_eq!(part(&parts, "[Content_Types].xml").contains("image/svg+xml"), vector);
    }
}

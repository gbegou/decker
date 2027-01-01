//! What a new presentation starts with: a theme and the seven usual layouts.
//!
//! The arrangement follows what good slide classes agree on: titles at the left, one
//! accent color, a short rule under the title, a quiet foot with the name of the
//! presentation, its section and the number of the slide; a title slide and section slides
//! that are seen to be something else. Everything is an ordinary theme, which the person
//! changes in the view "Layouts and themes".
//!
//! The font is Fira Sans, drawn to be read on a screen from afar; it comes with decker, with
//! a font of formulas that goes with it (`decker_typeset::SLIDE_FONT`).

use decker_doc::Align;
use decker_slides::{
    Container, ElementAttrs, ElementKind, Layout, Paragraph, Placeholder, PlaceholderStyle, Presentation, Preset, Rect,
    Shape, ShapeKind, Size, Style, TextBody, TextBox, Theme, VerticalAlign,
};
use decker_text::{CharStyle, Color, Paint, Role, Text};

/// The layout of the first slide of a new presentation.
pub(super) const TITLE_LAYOUT: &str = "Title slide";

/// The layout that opens a section.
const SECTION_LAYOUT: &str = "Section";

/// The color of the text.
const INK: Color = Color { red: 28, green: 33, blue: 48 };
/// The accent, a deep blue: headers of tables, rules, the slides that open a section.
const ACCENT: Color = Color { red: 31, green: 78, blue: 140 };
/// What is said quietly: the foot, a subtitle.
const QUIET: Color = Color { red: 86, green: 94, blue: 112 };
/// The size of the text, in points: of a body, a text box, a table, a formula.
const TEXT_SIZE: f64 = 24.0;

/// The layouts a new presentation has, in the order of the menus.
const LAYOUTS: [(&str, Preset); 7] = [
    (TITLE_LAYOUT, Preset::Title),
    ("Title and content", Preset::Content),
    (SECTION_LAYOUT, Preset::Section),
    ("Two content", Preset::TwoContents),
    ("Comparison", Preset::Comparison),
    ("Title only", Preset::TitleOnly),
    ("Blank", Preset::Blank),
];

/// Gives a presentation the starting theme, under a name, and its layouts.
pub(super) fn dress(presentation: &mut Presentation, name: &str) {
    let size = presentation.settings.size;
    presentation.push_theme(theme(name, size));
    furnish(presentation, name, size);
    for (layout, preset) in LAYOUTS {
        let layout = layout_of(layout, preset, name, size);
        // A layout says only what differs from the theme, so that a change of the theme reaches it.
        let layout = presentation.theme(name).map_or_else(|| layout.clone(), |theme| layout.clone().concise(theme));
        presentation.push_layout(layout);
    }
    let bar = rect(size, [0.0, 0.0, 0.02, 1.0]);
    let on = Container::Layout(TITLE_LAYOUT.to_string());
    presentation.push_element(&on, at(bar), filled());
    let rule = rect(size, [0.0875, 0.545, 0.06, 0.007]);
    presentation.push_element(&on, at(rule), filled());
}

/// The theme: its colors and the style of each kind of placeholder.
fn theme(name: &str, size: Size) -> Theme {
    let palette = vec![
        Color { red: 27, green: 122, blue: 116 },
        Color { red: 191, green: 115, blue: 12 },
        Color { red: 179, green: 50, blue: 44 },
        Color { red: 105, green: 78, blue: 158 },
    ];
    let mut theme = Theme::standard(name, size);
    let font = Some(decker_typeset::SLIDE_FONT.to_string());
    theme.style =
        Style { font, color: Some(INK), accent: Some(ACCENT), quiet: Some(QUIET), palette, size: Some(TEXT_SIZE) };
    for placeholder in &mut theme.placeholders {
        place(placeholder, Preset::Content, size);
        if placeholder.name == "subtitle" {
            placeholder.rect = None;
        }
    }
    theme.concise()
}

/// What the theme draws on every slide: the rule under the title, the foot.
fn furnish(presentation: &mut Presentation, name: &str, size: Size) {
    let on = Container::Theme(name.to_string());
    // Clear of the tail of a g over it.
    let rule = rect(size, [0.0575, 0.178, 0.045, 0.006]);
    presentation.push_element(&on, at(rule), filled());
    let feet = [
        ("{{presentation, \"  ·  \", section}}", [0.05, 0.935, 0.7, 0.045], Align::Left),
        ("{{slide}}", [0.8, 0.935, 0.15, 0.045], Align::Right),
    ];
    for (words, place, align) in feet {
        presentation.push_element(&on, at(rect(size, place)), foot(words, align));
    }
}

/// A layout of the theme: the places of a preset, moved to the grid of the theme.
fn layout_of(name: &str, preset: Preset, theme: &str, size: Size) -> Layout {
    let mut layout = Layout { theme: Some(theme.to_string()), ..Layout::preset(name, preset, size) };
    for placeholder in &mut layout.placeholders {
        place(placeholder, preset, size);
    }
    // The slides that open something have no foot, and an empty slide has nothing.
    layout.hide_theme_elements = matches!(preset, Preset::Title | Preset::Section | Preset::Blank);
    if preset == Preset::Section {
        layout.background = Some(Paint::Theme(Role::Accent));
    }
    layout
}

/// Where a placeholder stands in this theme, and its style, whole.
fn place(placeholder: &mut Placeholder, preset: Preset, size: Size) {
    let style = |size: f64, bold: bool, color: Role, vertical: VerticalAlign| PlaceholderStyle {
        size: Some(size),
        bold: Some(bold),
        color: Some(Paint::Theme(color)),
        vertical: Some(vertical),
        align: Some(Align::Left),
        ..PlaceholderStyle::default()
    };
    let (fractions, style) = match (preset, placeholder.name.as_str()) {
        (Preset::Title, "title") => ([0.08, 0.22, 0.82, 0.3], style(46.0, true, Role::Text, VerticalAlign::Bottom)),
        (Preset::Title, _) => ([0.08, 0.58, 0.82, 0.2], style(TEXT_SIZE, false, Role::Quiet, VerticalAlign::Top)),
        (Preset::Section, "title") => {
            ([0.08, 0.3, 0.84, 0.24], style(42.0, true, Role::Background, VerticalAlign::Bottom))
        }
        (Preset::Section, _) => ([0.08, 0.56, 0.84, 0.2], style(22.0, false, Role::Background, VerticalAlign::Top)),
        // Room for two lines.
        (_, "title") => ([0.05, 0.025, 0.9, 0.135], style(34.0, true, Role::Text, VerticalAlign::Bottom)),
        (_, "subtitle") => ([0.05, 0.22, 0.9, 0.1], style(TEXT_SIZE, false, Role::Quiet, VerticalAlign::Top)),
        (_, "heading1") => ([0.05, 0.21, 0.435, 0.08], style(TEXT_SIZE, true, Role::Accent, VerticalAlign::Bottom)),
        (_, "heading2") => ([0.515, 0.21, 0.435, 0.08], style(TEXT_SIZE, true, Role::Accent, VerticalAlign::Bottom)),
        (Preset::TwoContents, name) => (column(name, 0.22), body()),
        (Preset::Comparison, name) => (column(name, 0.3), body()),
        _ => ([0.05, 0.22, 0.9, 0.68], body()),
    };
    placeholder.rect = Some(rect(size, fractions));
    placeholder.style = style;
}

/// The style of a body: what the text of most slides has.
fn body() -> PlaceholderStyle {
    PlaceholderStyle {
        size: Some(TEXT_SIZE),
        bullets: Some(true),
        space_before: Some(decker_slides::BETWEEN_POINTS),
        ..PlaceholderStyle::default()
    }
}

/// One of two bodies side by side, from a height down to the foot.
fn column(name: &str, top: f64) -> [f64; 4] {
    [if name == "body2" { 0.515 } else { 0.05 }, top, 0.435, 0.9 - top]
}

/// A rectangle given by fractions of the slide (left, top, width, height).
fn rect(size: Size, [x, y, width, height]: [f64; 4]) -> Rect {
    Rect::new(x * size.width, y * size.height, width * size.width, height * size.height)
}

/// What an element has that only stands at its place.
fn at(rect: Rect) -> ElementAttrs {
    ElementAttrs { rect, ..ElementAttrs::default() }
}

/// A rectangle of the accent color, without a line.
fn filled() -> ElementKind {
    ElementKind::Shape(Shape {
        kind: ShapeKind::Rectangle,
        fill: Some(Paint::Theme(Role::Accent)),
        stroke: None,
        ..Shape::default()
    })
}

/// A small text of the foot, with its variables.
fn foot(words: &str, align: Align) -> ElementKind {
    let text = Text::styled(words, CharStyle { color: Some(Paint::Theme(Role::Quiet)), ..CharStyle::default() });
    let paragraph = Paragraph { text, align: Some(align), size: Some(13.0), ..Paragraph::default() };
    let body = TextBody { paragraphs: vec![paragraph], align: Some(VerticalAlign::Middle), ..TextBody::default() };
    ElementKind::Text(TextBox { body, ..TextBox::default() })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A presentation with the starting theme.
    fn dressed() -> Presentation {
        let mut presentation = Presentation::new();
        dress(&mut presentation, "Ocean");
        presentation
    }

    #[test]
    fn every_layout_belongs_to_the_theme() {
        let presentation = dressed();
        let names: Vec<&str> = presentation.layouts().iter().map(|layout| layout.name.as_str()).collect();
        assert_eq!(names, LAYOUTS.map(|(name, _)| name));
        assert!(presentation.layouts().iter().all(|layout| layout.theme.as_deref() == Some("Ocean")));
    }

    #[test]
    fn every_place_is_on_the_slide_and_above_the_foot() {
        let presentation = dressed();
        let size = presentation.settings.size;
        for layout in presentation.layouts() {
            let theme = layout.theme.as_deref().and_then(|name| presentation.theme(name));
            for placeholder in &layout.resolved(theme).placeholders {
                let rect = placeholder.rect.expect("a placeholder of a layout has a place");
                assert!(rect.x >= 0.0 && rect.x + rect.width <= size.width, "{} of {}", placeholder.name, layout.name);
                assert!(rect.y + rect.height <= 0.93 * size.height, "{} of {}", placeholder.name, layout.name);
            }
        }
    }

    #[test]
    fn a_layout_repeats_nothing_of_its_theme() {
        let presentation = dressed();
        let theme = presentation.theme("Ocean").expect("the theme");
        for layout in presentation.layouts() {
            assert_eq!(layout.clone().concise(theme), *layout);
        }
        let content = presentation.layout("Title and content").expect("a starting layout");
        for placeholder in &content.placeholders {
            assert_eq!((placeholder.rect, &placeholder.style), (None, &PlaceholderStyle::default()));
        }
    }

    #[test]
    fn the_text_of_the_theme_reaches_every_slide_of_text() {
        let presentation = dressed();
        let mut theme = presentation.theme("Ocean").expect("the theme").clone();
        (theme.style.size, theme.style.color) = (Some(18.0), Some(ACCENT));
        for (name, _) in LAYOUTS.iter().filter(|(_, preset)| !matches!(preset, Preset::Title | Preset::Section)) {
            let layout = presentation.layout(name).expect("a starting layout").resolved(Some(&theme));
            assert_eq!(layout.style.size, Some(18.0));
            for placeholder in layout.placeholders.iter().filter(|one| one.kind() == "body") {
                assert_eq!((placeholder.style.size, placeholder.style.color), (None, None), "{name}");
            }
        }
    }

    #[test]
    fn every_color_of_the_layouts_is_one_of_the_theme() {
        let mut presentation = dressed();
        let mut elements: Vec<_> = presentation.layouts().iter().flat_map(|layout| layout.elements.clone()).collect();
        elements.extend(presentation.theme("Ocean").expect("the theme").elements.clone());
        for element in &mut elements {
            element.each_paint(&mut |paint| assert_eq!(paint.fixed(), None));
        }
        for layout in presentation.layouts() {
            let own = layout.placeholders.iter().filter_map(|placeholder| placeholder.style.color);
            assert!(own.chain(layout.background).all(|paint| paint.fixed().is_none()), "{}", layout.name);
        }
        // So another accent changes the slides that start a section.
        let mut theme = presentation.theme("Ocean").expect("the theme").clone();
        let red = Color { red: 160, green: 20, blue: 20 };
        theme.style.accent = Some(red);
        presentation.push_theme(theme.clone());
        let section = presentation.layout(SECTION_LAYOUT).expect("the section").resolved(Some(&theme));
        let colors = presentation.colors_of(&section);
        assert_eq!(section.painted(&colors).background, Some(Paint::Fixed(red)));
    }

    #[test]
    fn the_slides_that_open_something_have_no_foot() {
        let presentation = dressed();
        let bare: Vec<&str> = presentation
            .layouts()
            .iter()
            .filter(|layout| layout.hide_theme_elements)
            .map(|layout| layout.name.as_str())
            .collect();
        assert_eq!(bare, [TITLE_LAYOUT, SECTION_LAYOUT, "Blank"]);
    }
}

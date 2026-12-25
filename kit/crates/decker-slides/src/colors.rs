//! The colors a theme gives its roles, and what is painted with them.
//!
//! In the model a thing is painted with a color of its own or with a role of the theme
//! ([`Paint`]). Whoever draws asks for the [`Colors`] of a slide and puts them in the place
//! of the roles ([`Slide::painted`], [`Layout::painted`]).

use decker_text::{Color, Inline, InlineKind, Paint, Role, Text};
use serde::{Deserialize, Serialize};

use crate::element::{Element, ElementKind};
use crate::presentation::Presentation;
use crate::slide::Slide;
use crate::style::{Stroke, Style};
use crate::text::TextBody;
use crate::theme::{Layout, Theme};
use crate::tone::toned;

/// White, the background of a theme that says none.
pub const WHITE: Color = Color { red: 255, green: 255, blue: 255 };
/// Black, the text of a theme that says none.
pub const BLACK: Color = Color { red: 0, green: 0, blue: 0 };
/// The accent of a theme that says none, a deep blue.
pub const DEFAULT_ACCENT: Color = Color { red: 0x1f, green: 0x4e, blue: 0x8c };
/// What is said quietly in a theme that does not say, a gray read on white and on black.
pub const DEFAULT_QUIET: Color = Color { red: 0x76, green: 0x76, blue: 0x76 };

/// The luminance of a color, from 0 to 1, as the accessibility guidelines (WCAG 2) have it.
fn luminance(color: Color) -> f64 {
    let light = |channel: u8| (f64::from(channel) / 255.0).powf(2.2);
    0.2126 * light(color.red) + 0.7152 * light(color.green) + 0.0722 * light(color.blue)
}

/// How well a color is told from another: from 1 (not at all) to 21 (black on white).
pub fn contrast(one: Color, other: Color) -> f64 {
    let (one, other) = (luminance(one) + 0.05, luminance(other) + 0.05);
    one.max(other) / one.min(other)
}

/// The color of a text on a background: the one chosen, unless it cannot be told from the
/// background; then white or black. `None` stays `None` (black) where black is read.
fn readable(chosen: Option<Color>, behind: Color) -> Option<Color> {
    // Below 2 to 1 even large letters are lost; between 2 and 4.5 the choice of the person stands.
    if contrast(chosen.unwrap_or(BLACK), behind) >= 2.0 {
        return chosen;
    }
    Some(if is_dark(behind) { WHITE } else { BLACK })
}

/// Whether white is read better than black on a color.
fn is_dark(color: Color) -> bool {
    contrast(WHITE, color) > contrast(BLACK, color)
}

/// The color of each role, for the slides of a layout.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Colors {
    /// The text.
    pub text: Color,
    /// The background of the theme.
    pub background: Color,
    /// What stands out.
    pub accent: Color,
    /// What is said quietly.
    pub quiet: Color,
    /// The palette; a role it is too short for is the accent.
    pub palette: Vec<Color>,
}

impl Colors {
    /// The colors of a style (a layout's, put together with its theme's) and of the theme.
    pub fn of(style: &Style, theme: Option<&Theme>) -> Colors {
        Colors {
            text: style.color.unwrap_or(BLACK),
            background: theme.and_then(|theme| theme.background).unwrap_or(WHITE),
            accent: style.accent.unwrap_or(DEFAULT_ACCENT),
            quiet: style.quiet.unwrap_or(DEFAULT_QUIET),
            palette: style.palette.clone(),
        }
    }

    /// The color of a role.
    pub fn role(&self, role: Role) -> Color {
        match role {
            Role::Text => self.text,
            Role::Background => self.background,
            Role::Accent => self.accent,
            Role::Quiet => self.quiet,
            _ => role.in_palette().and_then(|rank| self.palette.get(rank).copied()).unwrap_or(self.accent),
        }
    }

    /// The color a paint is here.
    ///
    /// ```
    /// use decker_slides::{Colors, Style};
    /// use decker_text::{Color, Paint, Role};
    ///
    /// let red = Color { red: 200, green: 0, blue: 0 };
    /// let colors = Colors::of(&Style { accent: Some(red), ..Style::default() }, None);
    /// assert_eq!(colors.color(Paint::Theme(Role::Accent)), red);
    /// ```
    pub fn color(&self, paint: Paint) -> Color {
        match paint {
            Paint::Fixed(color) => color,
            Paint::Theme(role) => self.role(role),
            Paint::Toned(tone) => toned(self.role(tone.role), tone.light),
        }
    }

    /// The color of a text on the accent (the header of a table): white, else the background or
    /// the text of the theme when it is read much better, as on a light accent.
    pub fn on_accent(&self) -> Color {
        if contrast(WHITE, self.accent) >= 3.0 {
            return WHITE;
        }
        let read = |color: &Color| contrast(*color, self.accent);
        [WHITE, self.background, self.text].into_iter().max_by(|a, b| read(a).total_cmp(&read(b))).unwrap_or(WHITE)
    }
}

/// What a slide takes from its layout and its theme, put together.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    /// The layout, put together with its theme. The color of its text is one that is read on the
    /// background.
    pub layout: Layout,
    /// The colors of the roles.
    pub colors: Colors,
    /// What is behind everything: the background of the slide, else of the layout or the theme.
    pub behind: Color,
}

impl Look {
    /// Whether the slide is dark: a figure made for a white page is not seen on it.
    pub fn is_dark(&self) -> bool {
        is_dark(self.behind)
    }
}

impl Presentation {
    /// How a slide looks, by its layout and its background.
    pub fn look_of(&self, slide: &Slide) -> Look {
        // An empty layout for a slide that names none.
        self.look_on(self.layout_of(slide).unwrap_or_default(), slide.attrs.background)
    }

    /// How the slides of a layout already put together with its theme look, on a background of their own
    /// or on the layout's. The text of a theme made for light slides is not seen on a dark layout, and
    /// black is not either: a text without a color of its own takes one that is read there.
    pub fn look_on(&self, mut layout: Layout, background: Option<Paint>) -> Look {
        let mut colors = self.colors_of(&layout);
        let behind = background.or(layout.background).map_or(WHITE, |paint| colors.color(paint));
        layout.style.color = readable(layout.style.color, behind);
        colors.text = layout.style.color.unwrap_or(BLACK);
        Look { layout, colors, behind }
    }

    /// The colors of the roles on the slides of a layout already put together with its theme
    /// ([`Presentation::layout_of`]).
    pub fn colors_of(&self, resolved: &Layout) -> Colors {
        Colors::of(&resolved.style, resolved.theme.as_deref().and_then(|name| self.theme(name)))
    }
}

/// Calls `see` for a paint that is there.
fn maybe(paint: &mut Option<Paint>, see: &mut dyn FnMut(&mut Paint)) {
    paint.iter_mut().for_each(see);
}

/// Calls `see` for the paint of a line that is there.
fn line(stroke: &mut Option<Stroke>, see: &mut dyn FnMut(&mut Paint)) {
    stroke.iter_mut().for_each(|stroke| see(&mut stroke.color));
}

/// Calls `see` for every paint of a text, its notes included.
fn of_text(text: &mut Text, see: &mut dyn FnMut(&mut Paint)) {
    let painted = |inline: &Inline| match &inline.kind {
        InlineKind::Run(run) => run.style.color.is_some() || run.style.highlight.is_some(),
        kind => matches!(kind, InlineKind::Note(_)),
    };
    if !text.inlines().iter().any(painted) {
        return;
    }
    let mut inlines = text.inlines().to_vec();
    for inline in &mut inlines {
        match &mut inline.kind {
            InlineKind::Run(run) => {
                maybe(&mut run.style.color, see);
                maybe(&mut run.style.highlight, see);
            }
            InlineKind::Note(note) => of_text(&mut note.content, see),
            _ => {}
        }
    }
    *text = Text::from_inlines(inlines);
}

/// Calls `see` for every paint of the text of a box.
fn of_body(body: &mut TextBody, see: &mut dyn FnMut(&mut Paint)) {
    body.paragraphs.iter_mut().for_each(|paragraph| of_text(&mut paragraph.text, see));
}

impl Element {
    /// Calls `see` for every paint of the element: its own, those of its text, of its builds,
    /// of what it holds.
    pub fn each_paint(&mut self, see: &mut dyn FnMut(&mut Paint)) {
        for step in &mut self.attrs.steps {
            maybe(&mut step.changes.fill, see);
            maybe(&mut step.changes.color, see);
        }
        match &mut self.kind {
            ElementKind::Text(text_box) => {
                maybe(&mut text_box.fill, see);
                line(&mut text_box.stroke, see);
                of_body(&mut text_box.body, see);
            }
            ElementKind::Shape(shape) => {
                maybe(&mut shape.fill, see);
                line(&mut shape.stroke, see);
                of_body(&mut shape.body, see);
            }
            ElementKind::Table(table) => {
                table.fills.iter_mut().for_each(|fill| see(&mut fill.color));
                line(&mut table.stroke, see);
                table.table.rows.iter_mut().flatten().for_each(|cell| of_text(cell, see));
                of_text(&mut table.table.caption, see);
            }
            ElementKind::Picture(picture) => of_text(&mut picture.picture.caption, see),
            ElementKind::Formula(formula) => maybe(&mut formula.color, see),
            ElementKind::Outline(outline) => {
                maybe(&mut outline.color, see);
                maybe(&mut outline.highlight, see);
            }
            ElementKind::Group(group) => group.elements.iter_mut().for_each(|element| element.each_paint(see)),
            ElementKind::Video(_) | ElementKind::Typst(_) | ElementKind::References(_) => {}
        }
    }
}

impl Slide {
    /// Calls `see` for every paint of the slide: its background, those of its elements and of its notes.
    pub fn each_paint(&mut self, see: &mut dyn FnMut(&mut Paint)) {
        self.elements.iter_mut().for_each(|element| element.each_paint(see));
        maybe(&mut self.attrs.background, see);
        of_text(&mut self.notes, see);
    }

    /// The slide with the colors in the place of the roles.
    #[must_use]
    pub fn painted(&self, colors: &Colors) -> Slide {
        let mut slide = self.clone();
        slide.each_paint(&mut |paint| *paint = Paint::Fixed(colors.color(*paint)));
        slide
    }
}

impl Layout {
    /// Calls `see` for every paint of the layout: its background, those of its placeholders and of
    /// its elements.
    pub fn each_paint(&mut self, see: &mut dyn FnMut(&mut Paint)) {
        maybe(&mut self.background, see);
        self.placeholders.iter_mut().for_each(|placeholder| maybe(&mut placeholder.style.color, see));
        self.elements.iter_mut().for_each(|element| element.each_paint(see));
    }

    /// The layout with the colors in the place of the roles.
    #[must_use]
    pub fn painted(mut self, colors: &Colors) -> Layout {
        self.each_paint(&mut |paint| *paint = Paint::Fixed(colors.color(*paint)));
        self
    }
}

#[cfg(test)]
mod tests {
    use decker_text::CharStyle;

    use super::*;
    use crate::theme::Preset;
    use crate::{Paragraph, Size, TextBox};

    /// A dark blue.
    const NAVY: Color = Color { red: 0x11, green: 0x1c, blue: 0x2e };
    /// A light blue.
    const SKY: Color = Color { red: 0x6d, green: 0xb3, blue: 0xf2 };

    #[test]
    fn a_text_on_a_light_accent_is_not_white() {
        let mut theme = Theme { background: Some(NAVY), ..Theme::default() };
        (theme.style.accent, theme.style.color) = (Some(SKY), Some(WHITE));
        assert_eq!(Colors::of(&theme.style, Some(&theme)).on_accent(), NAVY);
        assert_eq!(Colors::of(&Style::default(), None).on_accent(), WHITE);
    }

    #[test]
    fn a_layout_whose_theme_goes_keeps_its_colors() {
        let mut theme = Theme { background: Some(NAVY), ..Theme::standard("Ocean", Size::default()) };
        (theme.style.accent, theme.style.palette) = (Some(SKY), vec![NAVY]);
        let mut layout = Layout::preset_of("Section", Preset::Section, &theme, Size::default());
        layout.background = Some(Paint::Theme(Role::Accent));
        layout.placeholders[0].style.color = Some(Paint::Theme(Role::Background));
        let alone = layout.leaving(&theme, None);
        let resolved = alone.resolved(None);
        let shown = resolved.clone().painted(&Colors::of(&resolved.style, None));
        assert_eq!((shown.background, shown.placeholders[0].style.color), (Some(SKY.into()), Some(NAVY.into())));
    }

    #[test]
    fn a_role_has_one_name_in_the_file_and_in_json() {
        for role in Role::ALL {
            let written = serde_json::to_string(&Paint::Theme(role)).expect("JSON");
            assert_eq!(written, format!("\"{}\"", role.name()));
            assert_eq!(serde_json::from_str::<Paint>(&written).expect("a paint"), Paint::Theme(role));
        }
        let tone = Paint::parse("color2-50").expect("a tone");
        assert_eq!(serde_json::to_string(&tone).expect("JSON"), "\"color2-50\"");
        assert_eq!(serde_json::from_str::<Paint>("\"color2-50\"").expect("a paint"), tone);
        let navy = serde_json::to_string(&Paint::Fixed(NAVY)).expect("JSON");
        assert_eq!(navy, r#"{"red":17,"green":28,"blue":46}"#);
    }

    #[test]
    fn roles_become_the_colors_of_the_layout() {
        let mut presentation = Presentation::new();
        let mut theme = Theme::standard("Ocean", Size::default());
        (theme.style.accent, theme.style.palette) = (Some(SKY), vec![NAVY]);
        let mut layout = Layout::preset_of("Content", Preset::Content, &theme, Size::default());
        layout.background = Some(Paint::Theme(Role::Color1));
        presentation.push_theme(theme);
        presentation.push_layout(layout);
        let style = CharStyle { color: Some(Paint::Theme(Role::Accent)), ..CharStyle::default() };
        let body = TextBody {
            paragraphs: vec![Paragraph { text: Text::styled("Tide", style), ..Paragraph::default() }],
            ..TextBody::default()
        };
        let text = ElementKind::Text(TextBox { body, fill: Some(Paint::Theme(Role::Color5)), ..TextBox::default() });
        let element = presentation.new_element(crate::ElementAttrs::default(), text);
        let slide = presentation.new_slide(crate::SlideAttrs { layout: Some("Content".into()), ..Default::default() });
        let slide = Slide { elements: vec![element], ..slide };
        let layout = presentation.layout_of(&slide).expect("the layout");
        let colors = presentation.colors_of(&layout);
        assert_eq!(layout.painted(&colors).background, Some(Paint::Fixed(NAVY)));
        let slide = slide.painted(&colors);
        let ElementKind::Text(text) = &slide.elements[0].kind else { panic!("a text") };
        assert_eq!(text.fill, Some(Paint::Fixed(SKY)), "the palette has one color: the accent stands for the others");
        assert_eq!(text.body.paragraphs[0].text.style_at(1).color, Some(Paint::Fixed(SKY)));
    }

    #[test]
    fn a_dark_slide_has_a_text_that_is_read() {
        let mut presentation = Presentation::new();
        let mut theme = Theme::standard("Sea", Size::default());
        theme.style.color = Some(NAVY);
        presentation.push_theme(theme);
        let on = |background| crate::SlideAttrs { layout: Some("Sea".into()), background, ..Default::default() };
        let light = presentation.new_slide(on(None));
        let dark = presentation.new_slide(on(Some(Paint::Theme(Role::Text))));
        assert_eq!((presentation.look_of(&light).colors.text, presentation.look_of(&light).is_dark()), (NAVY, false));
        assert_eq!((presentation.look_of(&dark).colors.text, presentation.look_of(&dark).is_dark()), (WHITE, true));
    }
}

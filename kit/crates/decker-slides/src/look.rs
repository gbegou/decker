//! How a slide looks once its layout, its theme and its background are put together, with texts that are read.
//!
//! A theme is made for one background, and a slide or a layout may have another. A text whose color is lost there
//! is white or black instead: the text that has no color of its own, and the texts the theme colors.

use decker_text::{Color, Paint, Role, Tone};

use crate::colors::{contrast, of_body, Colors, BLACK, WHITE};
use crate::element::{Element, ElementKind};
use crate::geometry::{Rect, Size};
use crate::presentation::{Container, Presentation};
use crate::slide::Slide;
use crate::theme::{Layout, Theme};

/// The contrast under which a text is lost: below 2 to 1 even large letters are; between 2 and 4.5 the choice of
/// the person stands.
const LOST: f64 = 2.0;

/// The contrast from which a line is well seen, as the accessibility guidelines ask of a drawing.
const SEEN: f64 = 3.0;

/// The color of a text on a background: the one chosen, unless it cannot be told from the
/// background; then white or black. `None` stays `None` (black) where black is read.
fn readable(chosen: Option<Color>, behind: Color) -> Option<Color> {
    if contrast(chosen.unwrap_or(BLACK), behind) >= LOST {
        return chosen;
    }
    Some(read_on(behind))
}

/// White or black, whichever is read better on a color.
fn read_on(behind: Color) -> Color {
    if is_dark(behind) {
        WHITE
    } else {
        BLACK
    }
}

/// Whether white is read better than black on a color.
fn is_dark(color: Color) -> bool {
    contrast(WHITE, color) > contrast(BLACK, color)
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
    /// The color of the text of a box that fills a placeholder: its own, else that of the texts.
    pub fn text_in(&self, placeholder: &str) -> Color {
        let own = self.layout.placeholder(placeholder).and_then(|own| own.style.color);
        own.map_or(self.colors.text, |paint| self.colors.color(paint))
    }

    /// What a new shape or line is painted with: the accent of the theme, when it is told from the background.
    /// Else the accent made lighter on a dark background, or darker on a light one, as the "Lighter 40%" of the
    /// list of colors; and the color of the text when no such tone is seen either.
    pub fn accent_shown(&self) -> Paint {
        let accent = Paint::Theme(Role::Accent);
        if contrast(self.colors.accent, self.behind) >= LOST {
            return accent;
        }
        let lights: &[i8] = if self.is_dark() { &[40, 60, 80] } else { &[-25, -50] };
        let mut tones = lights.iter().map(|light| Paint::Toned(Tone { role: Role::Accent, light: *light }));
        let is_seen = |paint: &Paint| contrast(self.colors.color(*paint), self.behind) >= SEEN;
        tones.find(is_seen).unwrap_or(Paint::Theme(Role::Text))
    }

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

    /// What a new shape or line is painted with where it is put ([`Look::accent_shown`]): on a slide, a layout or
    /// a theme, or in a group of one.
    pub fn accent_on(&self, container: &Container) -> Paint {
        self.look_in(container).map_or(Paint::Theme(Role::Accent), |look| look.accent_shown())
    }

    /// How what an element is put in looks; `None` when it is not there.
    fn look_in(&self, container: &Container) -> Option<Look> {
        match container {
            Container::Slide(id) => Some(self.look_of(self.slide(*id)?)),
            Container::Layout(name) => Some(self.look_on(self.layout_named(name)?, None)),
            Container::Theme(name) => {
                let theme = self.theme(name)?;
                Some(self.look_on(theme.as_layout().resolved(Some(theme)), None))
            }
            Container::Group(id) => self.look_in(&self.locate(*id)?.0),
        }
    }

    /// How the slides of a layout already put together with its theme look, on a background of their own
    /// or on the layout's. The text of a theme made for light slides is not seen on a dark layout, and
    /// black is not either: a text without a color of its own takes one that is read there.
    ///
    /// So does a text the theme gives a color, as a blue title, when that color is read on the background of the
    /// theme and not on this one.
    pub fn look_on(&self, mut layout: Layout, background: Option<Paint>) -> Look {
        let mut colors = self.colors_of(&layout);
        let own = layout.background.map_or(WHITE, |paint| colors.color(paint));
        let behind = match backdrop(&layout, self.settings.size) {
            // Nothing says the colors of a picture: the theme was made with it, and its texts are read there.
            Some(None) => {
                colors.text = layout.style.color.unwrap_or(BLACK);
                let behind = if is_dark(colors.text) { WHITE } else { BLACK };
                return Look { layout, colors, behind };
            }
            Some(Some(fill)) => colors.color(fill),
            None => background.map_or(own, |paint| colors.color(paint)),
        };
        let theme = layout.theme.as_deref().and_then(|name| self.theme(name));
        Reading { usual: [own, colors.background], behind, colors: &colors }.read(&mut layout, theme);
        layout.style.color = readable(layout.style.color, behind);
        colors.text = layout.style.color.unwrap_or(BLACK);
        Look { layout, colors, behind }
    }
}

/// The texts a theme colors, on another background than the one it was made for.
struct Reading<'a> {
    /// The backgrounds the colors were chosen for: the layout's and the theme's.
    usual: [Color; 2],
    /// What is behind the texts.
    behind: Color,
    /// The colors of the roles.
    colors: &'a Colors,
}

impl Reading<'_> {
    /// The color a text takes here; `None` when its own is kept. One that would not be read on the usual
    /// background either is meant for something else, as the white title of a theme with a band.
    fn other(&self, paint: Paint) -> Option<Color> {
        let color = self.colors.color(paint);
        let meant = self.usual.iter().any(|usual| contrast(color, *usual) >= LOST);
        (meant && contrast(color, self.behind) < LOST).then(|| read_on(self.behind))
    }

    /// Gives a color that is read to the placeholders and the elements of a layout put together with its theme.
    /// A text that stands on something the layout draws keeps its own.
    fn read(&self, layout: &mut Layout, theme: Option<&Theme>) {
        if self.usual.iter().all(|usual| *usual == self.behind) {
            return;
        }
        // A box may fill a placeholder that only the theme has: it is found here first.
        let missing = theme.into_iter().flat_map(|theme| &theme.placeholders);
        let missing: Vec<_> = missing.filter(|own| layout.placeholder(&own.name).is_none()).cloned().collect();
        let lost = |own: &crate::theme::Placeholder| own.style.color.is_some_and(|color| self.other(color).is_some());
        layout.placeholders.extend(missing.into_iter().filter(lost));
        for own in &mut layout.placeholders {
            let covered = own.rect.is_some_and(|rect| layout.elements.iter().any(|element| covers(element, rect)));
            if let Some(other) = own.style.color.filter(|_| !covered).and_then(|color| self.other(color)) {
                own.style.color = Some(other.into());
            }
            for level in own.style.levels.iter_mut().filter(|_| !covered) {
                level.color = level.color.map(|color| self.other(color).map_or(color, Paint::from));
            }
        }
        for rank in 0..layout.elements.len() {
            let (under, rest) = layout.elements.split_at_mut(rank);
            let Some(element) = rest.first_mut() else { continue };
            if !under.iter().any(|one| covers(one, element.attrs.rect)) {
                self.read_text(element);
            }
        }
    }

    /// Gives a color that is read to the text of an element with nothing behind it.
    fn read_text(&self, element: &mut Element) {
        let see = &mut |paint: &mut Paint| {
            if let Some(other) = self.other(*paint) {
                *paint = other.into();
            }
        };
        match &mut element.kind {
            ElementKind::Text(text_box) if !hides(text_box.fill) => of_body(&mut text_box.body, see),
            ElementKind::Shape(shape) if !hides(shape.fill) => of_body(&mut shape.body, see),
            _ => {}
        }
    }
}

/// What a layout draws over the whole slide, and so over its background: the inside of a shape, or `Some(None)` for
/// a picture. `None` when the background is seen.
fn backdrop(layout: &Layout, size: Size) -> Option<Option<Paint>> {
    let whole = |element: &&Element| {
        let Rect { x, y, width, height } = element.attrs.rect;
        // A hundredth of the slide may be left on each side.
        let (across, down) = (size.width / 100.0, size.height / 100.0);
        element.attrs.rotation == 0.0
            && x <= across
            && y <= down
            && x + width >= size.width - across
            && y + height >= size.height - down
    };
    layout.elements.iter().rev().filter(whole).find_map(|element| match &element.kind {
        ElementKind::Picture(_) => Some(None),
        ElementKind::Shape(shape) if hides(shape.fill) => Some(shape.fill),
        ElementKind::Text(text_box) if hides(text_box.fill) => Some(text_box.fill),
        _ => None,
    })
}

/// Whether what is inside a shape hides what is under it: there is something, and it is not seen through.
fn hides(fill: Option<Paint>) -> bool {
    fill.is_some_and(Paint::hides)
}

/// Whether an element of a layout is behind most of a place: something filled, or a picture.
fn covers(element: &Element, place: Rect) -> bool {
    let filled = match &element.kind {
        ElementKind::Text(text_box) => hides(text_box.fill),
        ElementKind::Shape(shape) => hides(shape.fill),
        ElementKind::Picture(_) | ElementKind::Video(_) | ElementKind::Group(_) => true,
        _ => false,
    };
    let own = element.attrs.rect;
    let (x, y) = (place.x + place.width / 2.0, place.y + place.height / 2.0);
    filled && own.x <= x && x <= own.x + own.width && own.y <= y && y <= own.y + own.height
}

#[cfg(test)]
mod tests {
    use decker_text::Role;

    use super::*;
    use crate::{ElementAttrs, PictureBox, Shape, SlideAttrs, TextBody, TextBox};

    /// A dark blue.
    const NAVY: Color = Color { red: 0x0b, green: 0x3d, blue: 0x5c };
    /// The blue of a title, read on white and not on the dark one.
    const BLUE: Color = Color { red: 0x0b, green: 0x4f, blue: 0x7c };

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

    #[test]
    fn a_text_on_a_picture_over_the_whole_slide_keeps_its_color() {
        let mut presentation = Presentation::new();
        let mut theme = Theme::standard("Sea", Size::default());
        // White words on a light background, which a picture hides.
        theme.style.color = Some(WHITE);
        theme.background = Some(Color { red: 0xc4, green: 0xd6, blue: 0xeb }.into());
        let Size { width, height } = Size::default();
        let attrs = ElementAttrs { rect: Rect::new(0.0, 0.0, width, height), ..ElementAttrs::default() };
        let look = |presentation: &Presentation| presentation.look_on(presentation.layout_named("Sea").unwrap(), None);
        presentation.push_theme(theme.clone());
        assert_eq!(look(&presentation).colors.text, BLACK);
        for kind in [
            ElementKind::Picture(PictureBox::default()),
            ElementKind::Shape(Shape { fill: Some(NAVY.into()), ..Shape::default() }),
        ] {
            let mut presentation = Presentation::new();
            let mut theme = theme.clone();
            theme.elements.push(presentation.new_element(attrs.clone(), kind));
            presentation.push_theme(theme);
            assert_eq!((look(&presentation).colors.text, look(&presentation).is_dark()), (WHITE, true));
        }
    }

    /// A theme with a blue title and a blue foot, over a band if there is one; and its look on a dark blue.
    fn on_navy(band: bool, title: Color) -> Look {
        let mut presentation = Presentation::new();
        let mut theme = Theme::standard("Sea", Size::default());
        theme.placeholders[0].style.color = Some(title.into());
        let place = theme.placeholders[0].rect.expect("the place of the title");
        let body = TextBody::plain(&["Harbor days"]);
        let mut foot = TextBox { body, ..TextBox::default() };
        let style = decker_text::CharStyle { color: Some(BLUE.into()), ..Default::default() };
        foot.body.paragraphs[0].text = decker_text::Text::styled("Harbor days", style);
        let below = ElementAttrs { rect: Rect::new(40.0, 500.0, 200.0, 25.0), ..ElementAttrs::default() };
        let sky = Shape { fill: Some(WHITE.into()), ..Shape::default() };
        let behind = ElementAttrs { rect: place, ..ElementAttrs::default() };
        theme.elements = vec![presentation.new_element(below, ElementKind::Text(foot))];
        if band {
            theme.elements.insert(0, presentation.new_element(behind, ElementKind::Shape(sky)));
        }
        presentation.push_theme(theme);
        let attrs = SlideAttrs { layout: Some("Sea".into()), background: Some(NAVY.into()), ..SlideAttrs::default() };
        let slide = presentation.new_slide(attrs);
        presentation.look_of(&slide)
    }

    /// The color of the title of a look, and that of its foot.
    fn title_and_foot(look: &Look) -> (Option<Paint>, Option<Paint>) {
        let title = look.layout.placeholder("title").expect("a title").style.color;
        let Some(ElementKind::Text(foot)) = look.layout.elements.last().map(|own| &own.kind) else { panic!("a foot") };
        (title, foot.body.paragraphs[0].text.style_at(1).color)
    }

    #[test]
    fn a_color_of_the_theme_that_is_lost_on_the_background_of_the_slide_is_white() {
        assert!(contrast(BLUE, NAVY) < LOST && contrast(BLUE, WHITE) >= LOST);
        let white = Some(Paint::from(WHITE));
        assert_eq!(title_and_foot(&on_navy(false, BLUE)), (white, white));
        // Read there: the choice of the theme stands.
        let sand = Color { red: 0xe0, green: 0xb0, blue: 0x60 };
        assert_eq!(title_and_foot(&on_navy(false, sand)).0, Some(sand.into()));
    }

    #[test]
    fn a_text_that_stands_on_a_band_of_the_theme_keeps_its_color() {
        assert_eq!(title_and_foot(&on_navy(true, BLUE)), (Some(BLUE.into()), Some(WHITE.into())));
    }
}

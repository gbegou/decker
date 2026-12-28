//! Themes and layouts: the style slides share.
//!
//! A [`Layout`] is what slides of one kind share (PowerPoint's slide layouts): a
//! background, elements drawn under the slide's own (a logo, a footer), and the
//! [`Placeholder`]s a new slide starts from (a title, a body). A [`Theme`] is what a family
//! of layouts shares (PowerPoint's slide master): the fonts and colors, a background,
//! elements, and the style of each kind of placeholder.
//!
//! A layout that belongs to a theme says only what it changes: what it leaves unset comes
//! from the theme, so that a change to the theme reaches every layout that did not change
//! that thing itself. [`Layout::resolved`] puts the two together for whoever draws.
//!
//! A slide names its layout; it may also name a theme, which is then used as a layout
//! ([`Theme::as_layout`]).

use decker_doc::Align;
use decker_layout::unread::Unread;
use decker_text::{Paint, Role};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::colors::Colors;
use crate::element::Element;
use crate::geometry::{Rect, Size};
use crate::style::Style;
use crate::text::VerticalAlign;
use crate::tone::toned;

/// The style of the text of a placeholder. What is `None` comes from the theme's
/// placeholder of the same kind (see [`PlaceholderStyle::over`]).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct PlaceholderStyle {
    /// The size of the text, in points.
    pub size: Option<f64>,
    /// Whether the text is bold.
    pub bold: Option<bool>,
    /// The color of the text.
    pub color: Option<Paint>,
    /// The font of the text.
    pub font: Option<String>,
    /// How the lines are aligned.
    pub align: Option<Align>,
    /// Whether paragraphs start with a bullet (a body).
    pub bullets: Option<bool>,
    /// Where the text sits in the box.
    pub vertical: Option<VerticalAlign>,
    /// The space above each paragraph, in points (see [`crate::Paragraph::space_before`]).
    #[serde(default)]
    pub space_before: Option<f64>,
    /// The space under each paragraph, in points.
    #[serde(default)]
    pub space_after: Option<f64>,
    /// How far the lines are from one another, 1 for the usual distance.
    #[serde(default)]
    pub line_spacing: Option<f64>,
    /// The sign before a point of the first level, `None` for the usual one (`•`).
    #[serde(default)]
    pub mark: Option<String>,
    /// How the deeper points of a list look, from the second level; a level not in it looks as the first.
    #[serde(default)]
    pub levels: Vec<LevelStyle>,
}

/// How the points of one level of a list look, where they do not look as those of the first.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct LevelStyle {
    /// The size of the text, in points.
    pub size: Option<f64>,
    /// The color of the text.
    pub color: Option<Paint>,
    /// The sign before each point, `None` for the usual one of the level.
    pub mark: Option<String>,
}

impl LevelStyle {
    /// This look, with what it leaves unset taken from `fallback`.
    fn over(&self, fallback: &LevelStyle) -> LevelStyle {
        LevelStyle {
            size: self.size.or(fallback.size),
            color: self.color.or(fallback.color),
            mark: self.mark.clone().or_else(|| fallback.mark.clone()),
        }
    }
}

/// The looks of the levels, each with what it leaves unset taken from the same level of `fallback`.
fn levels_over(own: &[LevelStyle], fallback: &[LevelStyle]) -> Vec<LevelStyle> {
    let nothing = LevelStyle::default();
    let at = |levels: &[LevelStyle], rank: usize| levels.get(rank).unwrap_or(&nothing).clone();
    (0..own.len().max(fallback.len())).map(|rank| at(own, rank).over(&at(fallback, rank))).collect()
}

/// The looks of the levels without what `fallback` says already, and without the last ones that then say nothing.
fn levels_without(own: &[LevelStyle], fallback: &[LevelStyle]) -> Vec<LevelStyle> {
    let own_part = |(rank, own): (usize, &LevelStyle)| {
        let nothing = LevelStyle::default();
        let base = fallback.get(rank).unwrap_or(&nothing);
        LevelStyle {
            size: own.size.filter(|size| Some(*size) != base.size),
            color: own.color.filter(|color| Some(*color) != base.color),
            mark: own.mark.clone().filter(|mark| Some(mark) != base.mark.as_ref()),
        }
    };
    let mut left: Vec<LevelStyle> = own.iter().enumerate().map(own_part).collect();
    while left.last().is_some_and(|last| *last == LevelStyle::default()) {
        left.pop();
    }
    left
}

impl PlaceholderStyle {
    /// This style, with what it leaves unset taken from `fallback`.
    pub fn over(&self, fallback: &PlaceholderStyle) -> PlaceholderStyle {
        PlaceholderStyle {
            size: self.size.or(fallback.size),
            bold: self.bold.or(fallback.bold),
            color: self.color.or(fallback.color),
            font: self.font.clone().or_else(|| fallback.font.clone()),
            align: self.align.or(fallback.align),
            bullets: self.bullets.or(fallback.bullets),
            vertical: self.vertical.or(fallback.vertical),
            space_before: self.space_before.or(fallback.space_before),
            space_after: self.space_after.or(fallback.space_after),
            line_spacing: self.line_spacing.or(fallback.line_spacing),
            mark: self.mark.clone().or_else(|| fallback.mark.clone()),
            levels: levels_over(&self.levels, &fallback.levels),
        }
    }

    /// This style without what `fallback` says already: what is left is its own. Where the
    /// fallback says nothing, a text is plain, at the left and at the top.
    fn without(&self, fallback: &PlaceholderStyle) -> PlaceholderStyle {
        PlaceholderStyle {
            size: self.size.filter(|size| Some(*size) != fallback.size),
            bold: self.bold.filter(|bold| *bold != fallback.bold.unwrap_or_default()),
            color: self.color.filter(|color| Some(*color) != fallback.color),
            font: self.font.clone().filter(|font| Some(font) != fallback.font.as_ref()),
            align: self.align.filter(|align| *align != fallback.align.unwrap_or_default()),
            bullets: self.bullets.filter(|bullets| *bullets != fallback.bullets.unwrap_or_default()),
            vertical: self.vertical.filter(|vertical| *vertical != fallback.vertical.unwrap_or_default()),
            space_before: self.space_before.filter(|space| Some(*space) != fallback.space_before),
            space_after: self.space_after.filter(|space| Some(*space) != fallback.space_after),
            line_spacing: self.line_spacing.filter(|spacing| Some(*spacing) != fallback.line_spacing),
            mark: self.mark.clone().filter(|mark| Some(mark) != fallback.mark.as_ref()),
            levels: levels_without(&self.levels, &fallback.levels),
        }
    }

    /// The look of the points of a level of a list, from 0, where it is not that of the text: for the first, its sign.
    pub fn level(&self, level: u8) -> LevelStyle {
        match usize::from(level).checked_sub(1) {
            None => LevelStyle { mark: self.mark.clone(), ..LevelStyle::default() },
            Some(rank) => self.levels.get(rank).cloned().unwrap_or_default(),
        }
    }
}

/// A named placeholder of a layout, `title` or `body2`, with the style its text starts with.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Placeholder {
    /// Its name. Its kind is the name without the digits at its end: `body2` is a `body`.
    pub name: String,
    /// Where it stands on the slide. `None` in a theme: the placeholder only gives the style
    /// of its kind. `None` in a layout: it stands where the theme's of its kind does.
    pub rect: Option<Rect>,
    /// The style of its text.
    pub style: PlaceholderStyle,
    /// Text shown before the slide's own text in it, on every slide, with variables such
    /// as `{{section}}` filled in by whoever draws; empty for none.
    pub prefix: String,
    /// The fields decker does not know, those of its parts by their way: see [`decker_layout::unread`].
    #[serde(default, skip_serializing_if = "Unread::is_empty")]
    #[ts(as = "Option<Unread>", optional)]
    pub unread: Unread,
}

impl Placeholder {
    /// The kind of the placeholder: its name without the digits at its end.
    ///
    /// ```
    /// use decker_slides::Placeholder;
    ///
    /// let placeholder = Placeholder { name: "body2".into(), ..Placeholder::default() };
    /// assert_eq!(placeholder.kind(), "body");
    /// ```
    pub fn kind(&self) -> &str {
        self.name.trim_end_matches(|c: char| c.is_ascii_digit())
    }

    /// This placeholder with what it leaves unset taken from the theme's placeholder of its
    /// name, else of its kind.
    fn over(&self, theme: &Theme) -> Placeholder {
        let Some(base) = theme.placeholder_for(&self.name) else { return self.clone() };
        Placeholder {
            name: self.name.clone(),
            rect: self.rect.or(base.rect),
            style: self.style.over(&base.style),
            prefix: if self.prefix.is_empty() { base.prefix.clone() } else { self.prefix.clone() },
            unread: self.unread.clone(),
        }
    }
}

/// A theme: what a family of layouts shares.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Theme {
    /// Its name, which layouts and slides refer to it by.
    pub name: String,
    /// The fonts and colors.
    pub style: Style,
    /// The background; `None` for white. Its colors are its own: it is what gives the theme's background.
    pub background: Option<Paint>,
    /// Elements drawn on every slide of its layouts (unless a layout hides them), under
    /// the layout's own.
    pub elements: Vec<Element>,
    /// The style of each kind of placeholder (`title`, `subtitle`, `body`). Those with a
    /// rectangle are also the placeholders of the theme used as a layout.
    pub placeholders: Vec<Placeholder>,
    /// The fields decker does not know, those of its parts by their way: see [`decker_layout::unread`].
    #[serde(default, skip_serializing_if = "Unread::is_empty")]
    #[ts(as = "Option<Unread>", optional)]
    pub unread: Unread,
}

/// The size of the text of a new theme, in points: that of a body.
const TEXT_SIZE: f64 = 24.0;

impl Theme {
    /// The theme's placeholder for a placeholder of a layout: of the same name, else of
    /// the same kind.
    pub fn placeholder_for(&self, name: &str) -> Option<&Placeholder> {
        let kind = Placeholder { name: name.to_string(), ..Placeholder::default() };
        let same_name = self.placeholders.iter().find(|own| own.name == name);
        same_name.or_else(|| self.placeholders.iter().find(|own| own.kind() == kind.kind()))
    }

    /// The theme's own fonts and colors, as the style of a text.
    fn plain_text(&self) -> PlaceholderStyle {
        let Style { font, size, color, .. } = self.style.clone();
        PlaceholderStyle { font, size, color: color.map(|_| Paint::Theme(Role::Text)), ..PlaceholderStyle::default() }
    }

    /// The style the text of a placeholder has when its layout says nothing of it: the
    /// theme's for its name or kind, over the theme's own fonts and colors.
    fn text_of(&self, name: &str) -> PlaceholderStyle {
        let text = self.plain_text();
        self.placeholder_for(name).map_or_else(|| text.clone(), |own| own.style.over(&text))
    }

    /// The theme with placeholders that say only what differs from its fonts and colors, so
    /// that a change of its text size or color reaches them.
    pub fn concise(mut self) -> Theme {
        let text = self.plain_text();
        for placeholder in &mut self.placeholders {
            placeholder.style = placeholder.style.without(&text);
        }
        self
    }

    /// The theme used as a layout, as PowerPoint uses a slide master: its placeholders that
    /// have a rectangle, and the rest from the theme itself.
    pub fn as_layout(&self) -> Layout {
        let placeholders = self.placeholders.iter().filter(|placeholder| placeholder.rect.is_some());
        Layout {
            name: self.name.clone(),
            theme: Some(self.name.clone()),
            placeholders: placeholders.cloned().collect(),
            ..Layout::default()
        }
    }

    /// A new theme for slides of a size: the usual placeholders (title, subtitle, body),
    /// the title and the body placed as in "Title and content".
    pub fn standard(name: &str, size: Size) -> Theme {
        let content = Layout::preset("", Preset::Content, size);
        let title = Layout::preset("", Preset::Title, size);
        let mut placeholders: Vec<Placeholder> = Vec::new();
        // The title and the body of "Title and content" keep their place; the subtitle of
        // "Title slide" only gives its style.
        for placeholder in content.placeholders.iter().chain(&title.placeholders) {
            if placeholders.iter().any(|own| own.name == placeholder.kind()) {
                continue;
            }
            let placed = placeholder.name != "subtitle";
            let rect = if placed { placeholder.rect } else { None };
            placeholders.push(Placeholder { name: placeholder.kind().to_string(), rect, ..placeholder.clone() });
        }
        let style = Style { size: Some(TEXT_SIZE), ..Style::default() };
        Theme { name: name.to_string(), style, placeholders, ..Theme::default() }.concise()
    }
}

/// A layout: what slides of one kind share.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
// In TypeScript it is `SlideLayout`: a window also knows the document's `Layout` (of `decker-layout`), and the two
// would be written to one file.
#[ts(rename = "SlideLayout")]
#[schemars(rename = "SlideLayout")]
pub struct Layout {
    /// Its name, which slides refer to it by.
    pub name: String,
    /// The theme it belongs to, by name; `None` for a layout of its own.
    pub theme: Option<String>,
    /// The fonts and colors it changes in its theme.
    pub style: Style,
    /// Its background color; `None` for the theme's.
    pub background: Option<Paint>,
    /// Its elements, drawn under the slide's own and over the theme's.
    pub elements: Vec<Element>,
    /// Its placeholders.
    pub placeholders: Vec<Placeholder>,
    /// The theme's elements (a logo, a footer) are not drawn on its slides.
    pub hide_theme_elements: bool,
    /// The fields decker does not know, those of its parts by their way: see [`decker_layout::unread`].
    #[serde(default, skip_serializing_if = "Unread::is_empty")]
    #[ts(as = "Option<Unread>", optional)]
    pub unread: Unread,
}

/// The usual layouts, as PowerPoint offers them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum Preset {
    /// A title and a subtitle, centered.
    Title,
    /// A title and a body.
    Content,
    /// The title of a section and a line under it.
    Section,
    /// A title and two bodies side by side.
    TwoContents,
    /// A title and two bodies side by side, each with a heading.
    Comparison,
    /// A title only.
    TitleOnly,
    /// Nothing.
    Blank,
}

/// The space above each point of a list in the usual layouts, in points: a third of the size of its letters.
pub const BETWEEN_POINTS: f64 = 8.0;

/// A placeholder placed by fractions of the slide, with a style.
fn placed(name: &str, size: Size, fractions: [f64; 4], style: PlaceholderStyle) -> Placeholder {
    let [x, y, width, height] = fractions;
    let rect = Rect::new(x * size.width, y * size.height, width * size.width, height * size.height);
    Placeholder { name: name.to_string(), rect: Some(rect), style, ..Placeholder::default() }
}

/// The style of a placeholder: a size, and whether it is bold, centered, bulleted.
fn style(size: f64, bold: bool, centred: bool, bullets: bool) -> PlaceholderStyle {
    PlaceholderStyle {
        size: Some(size),
        bold: Some(bold),
        align: centred.then_some(Align::Center),
        bullets: bullets.then_some(true),
        space_before: bullets.then_some(BETWEEN_POINTS),
        ..PlaceholderStyle::default()
    }
}

impl Layout {
    /// A layout with the placeholders of a preset, for slides of a size.
    ///
    /// ```
    /// use decker_slides::{Layout, Preset, Size};
    ///
    /// let layout = Layout::preset("Two", Preset::TwoContents, Size::default());
    /// let names: Vec<&str> = layout.placeholders.iter().map(|placeholder| placeholder.name.as_str()).collect();
    /// assert_eq!(names, ["title", "body1", "body2"]);
    /// ```
    pub fn preset(name: &str, preset: Preset, size: Size) -> Layout {
        let title = placed("title", size, [0.06, 0.05, 0.88, 0.15], style(40.0, true, false, false));
        let body = |name: &str, x: f64, y: f64, width: f64, height: f64| {
            placed(name, size, [x, y, width, height], style(24.0, false, false, true))
        };
        let heading = |name: &str, x: f64| placed(name, size, [x, 0.24, 0.42, 0.09], style(26.0, true, false, false));
        let placeholders = match preset {
            Preset::Title => vec![
                placed("title", size, [0.1, 0.28, 0.8, 0.2], style(48.0, true, true, false)),
                placed("subtitle", size, [0.15, 0.52, 0.7, 0.14], style(26.0, false, true, false)),
            ],
            Preset::Content => vec![title, body("body1", 0.06, 0.24, 0.88, 0.68)],
            Preset::Section => vec![
                placed("title", size, [0.08, 0.38, 0.84, 0.18], style(44.0, true, false, false)),
                placed("subtitle", size, [0.08, 0.58, 0.84, 0.12], style(22.0, false, false, false)),
            ],
            Preset::TwoContents => {
                vec![title, body("body1", 0.06, 0.24, 0.42, 0.68), body("body2", 0.52, 0.24, 0.42, 0.68)]
            }
            Preset::Comparison => vec![
                title,
                heading("heading1", 0.06),
                body("body1", 0.06, 0.34, 0.42, 0.58),
                heading("heading2", 0.52),
                body("body2", 0.52, 0.34, 0.42, 0.58),
            ],
            Preset::TitleOnly => vec![title],
            Preset::Blank => Vec::new(),
        };
        Layout { name: name.to_string(), placeholders, ..Layout::default() }
    }

    /// A layout of a preset that belongs to a theme: its title and its texts have the look
    /// and the place the theme gives them, and columns share the place of the theme's text.
    ///
    /// ```
    /// use decker_slides::{Layout, Preset, Size, Theme};
    ///
    /// let theme = Theme::standard("Ocean", Size::default());
    /// let layout = Layout::preset_of("Two", Preset::TwoContents, &theme, Size::default());
    /// // Nothing of its own: the title follows the theme's wherever that one is moved.
    /// assert_eq!(layout.placeholders[0].rect, None);
    /// ```
    pub fn preset_of(name: &str, preset: Preset, theme: &Theme, size: Size) -> Layout {
        let mut layout = Layout { theme: Some(theme.name.clone()), ..Layout::preset(name, preset, size) };
        // The slides that open something have a title and a text apart.
        if !matches!(preset, Preset::Title | Preset::Section) {
            let usual = Layout::preset("", Preset::Content, size).placeholders.pop().and_then(|body| body.rect);
            let text = theme.placeholder_for("body").and_then(|body| body.rect);
            for placeholder in &mut layout.placeholders {
                if matches!(placeholder.kind(), "title" | "body") && theme.placeholder_for(&placeholder.name).is_some()
                {
                    placeholder.style = PlaceholderStyle::default();
                }
                if placeholder.name == "title" {
                    let placed = theme.placeholder_for("title").and_then(|title| title.rect);
                    placeholder.rect = placed.or(placeholder.rect);
                } else if let (Some(rect), Some(usual), Some(text)) = (placeholder.rect, usual, text) {
                    // The whole place exactly, not as computed, so that it is seen to be the theme's.
                    placeholder.rect = Some(if rect == usual { text } else { rect.inside(&usual).outside(&text) });
                }
            }
        }
        layout.concise(theme)
    }

    /// The layout without what its theme says already: the places and the styles of its
    /// placeholders that are the theme's own, so that a change of the theme reaches them.
    pub fn concise(mut self, theme: &Theme) -> Layout {
        for placeholder in &mut self.placeholders {
            let base = theme.placeholder_for(&placeholder.name).and_then(|base| base.rect);
            placeholder.rect = placeholder.rect.filter(|rect| Some(*rect) != base);
            placeholder.style = placeholder.style.without(&theme.text_of(&placeholder.name));
        }
        self
    }

    /// The layout when its theme `old` changes to `new`: a placeholder that would have no
    /// place any more keeps the place and the style `old` gave it. Without a new theme the
    /// layout stands alone, and takes with it all it had from the old one but the elements.
    pub(crate) fn leaving(&self, old: &Theme, new: Option<&Theme>) -> Layout {
        let Some(new) = new else {
            let alone = self.resolved(Some(old));
            let mut alone = Layout { theme: None, elements: self.elements.clone(), ..alone };
            // Its style has the colors of the theme now, but for the background, which a style has not.
            if old.background.is_some() {
                let background = Colors::of(&old.style, Some(old)).background;
                alone.each_paint(&mut |paint| {
                    *paint = paint.map(|one| match one {
                        Paint::Theme(Role::Background) => Paint::Fixed(background),
                        Paint::Toned(tone) if tone.role == Role::Background => {
                            Paint::Fixed(toned(background, tone.light))
                        }
                        other => other,
                    });
                });
            }
            return alone;
        };
        let keep = |own: &Placeholder| {
            let before = own.over(old);
            if own.over(new).rect.is_none() && before.rect.is_some() {
                before
            } else {
                own.clone()
            }
        };
        Layout { placeholders: self.placeholders.iter().map(keep).collect(), ..self.clone() }
    }

    /// A placeholder by its name.
    pub fn placeholder(&self, name: &str) -> Option<&Placeholder> {
        self.placeholders.iter().find(|placeholder| placeholder.name == name)
    }

    /// The layout put together with its theme, for whoever draws a slide: the theme's
    /// background, fonts, colors, elements and placeholder looks wherever the layout sets
    /// none. `theme` is the layout's theme, when it has one that exists.
    ///
    /// The result names its theme still, and keeps nothing to hide: the theme's elements
    /// are in its own list, or left out.
    pub fn resolved(&self, theme: Option<&Theme>) -> Layout {
        let Some(theme) = theme else { return self.clone() };
        let mut elements = if self.hide_theme_elements { Vec::new() } else { theme.elements.clone() };
        elements.extend(self.elements.iter().cloned());
        Layout {
            name: self.name.clone(),
            theme: self.theme.clone(),
            style: self.style.over(&theme.style),
            background: self.background.or(theme.background),
            elements,
            placeholders: self.placeholders.iter().map(|placeholder| placeholder.over(theme)).collect(),
            hide_theme_elements: false,
            unread: self.unread.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_layout_takes_from_its_theme_what_it_does_not_set() {
        let mut theme = Theme::standard("Ocean", Size::default());
        theme.background = Some(decker_text::Color { red: 0, green: 0, blue: 64 }.into());
        theme.style.font = Some("Fira Sans".into());
        let mut layout = Layout::preset("Content", Preset::Content, Size::default());
        layout.theme = Some("Ocean".into());
        layout.style.size = Some(20.0);
        // The layout's body says nothing of its own: it is the theme's body.
        layout.placeholders[1].style = PlaceholderStyle { size: Some(30.0), ..PlaceholderStyle::default() };
        let resolved = layout.resolved(Some(&theme));
        assert_eq!(resolved.background, theme.background);
        assert_eq!((resolved.style.font.as_deref(), resolved.style.size), (Some("Fira Sans"), Some(20.0)));
        let body = &resolved.placeholders[1].style;
        assert_eq!((body.size, body.bullets), (Some(30.0), Some(true)));
    }

    #[test]
    fn a_theme_used_as_a_layout_has_its_placed_placeholders() {
        let theme = Theme::standard("Ocean", Size::default());
        let kinds: Vec<&str> = theme.placeholders.iter().map(|placeholder| placeholder.name.as_str()).collect();
        assert_eq!(kinds, ["title", "body", "subtitle"]);
        let layout = theme.as_layout();
        let placed: Vec<&str> = layout.placeholders.iter().map(|placeholder| placeholder.name.as_str()).collect();
        assert_eq!(placed, ["title", "body"]);
        assert_eq!(theme.placeholder_for("body2").map(|placeholder| placeholder.name.as_str()), Some("body"));
    }
}

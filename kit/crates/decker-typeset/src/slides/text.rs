//! Text boxes, and the text of shapes: paragraphs with the style of their placeholder.
//!
//! The style of a text comes from four places, the first that says something winning:
//!
//! 1. the paragraph itself (its size, its font, an alignment other than the usual left);
//! 2. the placeholder the box fills, by name, in the slide's layout (else the theme's
//!    placeholder of that name or kind, see [`decker_slides::Theme::placeholder_for`]):
//!    its size, font, color, boldness, alignment and where the text sits;
//! 3. the fonts and colors of the layout, put together with its theme
//!    ([`decker_slides::Presentation::layout_of`]);
//! 4. the template (`slides.typ`): 20 points, black.
//!
//! A paragraph's alignment and a box's vertical alignment are not optional in the model:
//! the usual value (left, top) is taken to mean "unset", and yields to the placeholder's.

use decker_doc::Align;
use decker_layout::Pattern;
use decker_slides::{ElementId, Paragraph, Part, PlaceholderStyle, TextBody, TextBox, VerticalAlign};
use decker_text::{InlineKind, Paint};

use super::elements::Shown;
use super::page::{font_value, Scene};
use super::{maybe_color, stroke, Writer};
use crate::source::{Call, Content, Value};

/// The style of the text of a box, from its placeholder and its layout.
#[derive(Debug, Clone, Default)]
pub(super) struct TextStyle {
    /// The size, in points; `None` for the template's.
    pub(super) size: Option<f64>,
    /// The font; `None` for the template's.
    pub(super) font: Option<String>,
    /// The color; `None` for black.
    pub(super) color: Option<Paint>,
    /// Whether the text is bold.
    pub(super) bold: bool,
    /// How paragraphs that keep the usual alignment are aligned.
    pub(super) align: Option<Align>,
    /// Where the text sits in a box that keeps the usual top.
    pub(super) vertical: Option<VerticalAlign>,
    /// The style of its placeholder, for the looks of the levels of a list.
    pub(super) placeholder: PlaceholderStyle,
    /// Text shown before the box's own, with its variables (the placeholder's prefix).
    pub(super) prefix: String,
}

/// The style of the text of a box that fills a placeholder (by name), or of a box of its
/// own (`None`).
pub(super) fn text_style(scene: &Scene, placeholder: Option<&str>) -> TextStyle {
    let style = &scene.layout.style;
    // The layout's placeholder, else the theme's for its name or kind.
    let found = placeholder.and_then(|name| {
        let of_theme = || scene.theme.and_then(|theme| theme.placeholder_for(name));
        scene.layout.placeholder(name).or_else(of_theme)
    });
    let (own, prefix) = found.map(|found| (found.style.clone(), found.prefix.clone())).unwrap_or_default();
    TextStyle {
        placeholder: own.clone(),
        size: own.size.or(style.size),
        font: own.font.or_else(|| style.font.clone()),
        // The style of the theme itself may name a role still.
        color: own.color.map(|paint| scene.colors.settled(paint)).or(style.color.map(Paint::Fixed)),
        bold: own.bold.unwrap_or(false),
        align: own.align,
        vertical: own.vertical,
        prefix,
    }
}

/// An alignment across, as a Typst value.
pub(super) fn align_value(align: Align) -> Value {
    Value::name(match align {
        Align::Left => "left",
        Align::Center => "center",
        Align::Right => "right",
    })
}

/// A vertical alignment, as a Typst value.
fn vertical_value(vertical: VerticalAlign) -> Value {
    Value::name(match vertical {
        VerticalAlign::Top => "top",
        VerticalAlign::Middle => "horizon",
        VerticalAlign::Bottom => "bottom",
    })
}

/// Whether a text fills the place of the number of the slide.
fn is_number(text_box: &TextBox) -> bool {
    text_box.placeholder.as_deref().is_some_and(|name| name.trim_end_matches(|c: char| c.is_ascii_digit()) == "number")
}

impl Writer<'_> {
    /// Writes a text box.
    pub(super) fn text_box(&mut self, scene: &Scene, id: ElementId, text_box: &TextBox, shown: &Shown) -> Content {
        let text_style = text_style(scene, text_box.placeholder.as_deref());
        // A slide may write its number itself, in the place its layout has for it (those of PowerPoint do).
        let variables = scene.variables.or_else(|| is_number(text_box).then_some(scene.values));
        let scene = &Scene { variables, ..*scene };
        let call = self
            .text_call(scene, id, &text_box.body, &text_style, shown)
            .named("fill", maybe_color(shown.appearance.fill.or(text_box.fill)))
            .named("stroke", stroke(text_box.stroke));
        let mut out = Content::new();
        out.value(call);
        out
    }

    /// The call that prints the text of a box, without its fill and line. A build that
    /// sets a color of text (`shown.appearance.color`) wins over every other.
    pub(super) fn text_call(
        &mut self,
        scene: &Scene,
        id: ElementId,
        body: &TextBody,
        text_style: &TextStyle,
        shown: &Shown,
    ) -> Call {
        let mut paragraphs = Vec::new();
        // The bullet of a placeholder nobody has written in yet is not printed: it keeps its room only.
        let blank = body.paragraphs.iter().all(|paragraph| paragraph.text.is_empty());
        let counts = body.counts();
        let gaps = gaps(&body.paragraphs, &text_style.placeholder);
        for (index, paragraph) in body.paragraphs.iter().enumerate() {
            // A paragraph not reached yet keeps its room, unseen; its notes are not printed.
            let there = shown.has(index);
            let printing = self.texts.print_notes(there && scene.prints_notes);
            let mut content = Content::new();
            if index == 0 && !text_style.prefix.is_empty() {
                content.text(&scene.values.fill(&text_style.prefix));
            }
            // The texts of a layout's elements have their variables filled in.
            let text = match scene.variables {
                Some(variables) => self.text(&variables.text(&paragraph.text), id, Part::Paragraph(index)),
                None => self.text(&paragraph.text, id, Part::Paragraph(index)),
            };
            content.append(text);
            let call = paragraph_call(scene, paragraph, counts.get(index).copied().flatten(), text_style, shown);
            self.texts.print_notes(printing);
            let gap = |call: Call, name, rank: Option<usize>| match rank.and_then(|rank| gaps.get(rank).copied()?) {
                Some(gap) => call.named(name, Value::Pt(gap)),
                None => call,
            };
            let call = gap(gap(call, "above", index.checked_sub(1)), "below", Some(index)).arg(content);
            paragraphs.push(Value::Call(if there && !(blank && paragraph.bullet.is_some()) {
                call
            } else {
                Call::new("hide").arg(call)
            }));
        }
        let vertical = body.align.or(text_style.vertical).unwrap_or_default();
        let mut call = Call::new("slides.text-box")
            .arg(paragraphs)
            .named("vertical", vertical_value(vertical))
            .named("shrink", body.shrink)
            .named("bold", text_style.bold && !body.not_bold);
        if body.no_wrap {
            // Which way the lines go past the box: where the first of them stands.
            let first = body.paragraphs.first();
            let place = first.and_then(|first| first.align).or(text_style.align).unwrap_or_default();
            let place = if place == Align::Left && first.is_some_and(decker_slides::Paragraph::is_rtl) {
                Align::Right
            } else {
                place
            };
            call = call.named("past", align_value(place));
        }
        if let Some(size) = text_style.size {
            call = call.named("size", Value::Pt(size));
        }
        if let Some(font) = &text_style.font {
            call = call.named("font", font_value(font));
        }
        if let Some(color) = shown.appearance.color.or(text_style.color) {
            call = call.named("color", super::color(color));
        }
        call
    }
}

/// The space between each paragraph of a box and the next, in points, besides that between two lines: `None` for the
/// usual one, where neither says any.
fn gaps(paragraphs: &[Paragraph], placeholder: &PlaceholderStyle) -> Vec<Option<f64>> {
    let between = |pair: &[Paragraph]| {
        let after = pair[0].space_after.or(placeholder.space_after);
        let before = pair[1].space_before.or(placeholder.space_before);
        after.or(before).map(|_| after.unwrap_or(0.0) + before.unwrap_or(0.0))
    };
    paragraphs.windows(2).map(between).collect()
}

/// Whether a paragraph is one formula set as a displayed one (`display(sum_i x_i)`, in a color or not).
fn is_displayed(paragraph: &decker_slides::Paragraph) -> bool {
    let [only] = paragraph.text.inlines() else { return false };
    let InlineKind::Math(math) = &only.kind else { return false };
    let source = math.source.trim_start();
    source.starts_with("display(") || source.starts_with("text(") && source.contains("display(")
}

/// The call that prints a paragraph of a box, without its text: how it is aligned, its sign, its look. `count`
/// is its number in its list.
fn paragraph_call(
    scene: &Scene,
    paragraph: &Paragraph,
    count: Option<u32>,
    text_style: &TextStyle,
    shown: &Shown,
) -> Call {
    // Arabic and Hebrew are written from the right, and stand there unless something says otherwise.
    let rtl = paragraph.is_rtl();
    let start = if rtl { Align::Right } else { Align::Left };
    let align = paragraph.align.or(text_style.align).unwrap_or(start);
    let mut call = Call::new("slides.paragraph").named("align", align_value(align));
    call = call.named("bullet", paragraph.bullet.map_or(Value::None, Value::from));
    // A level of a list may have its own look in the placeholder; what the paragraph chose wins.
    let level = paragraph.bullet.map(|level| text_style.placeholder.level(level)).unwrap_or_default();
    let number = count.zip(paragraph.numbers.as_deref());
    let number = number.map(|(count, numbers)| Pattern::parse(numbers).label(0, count as usize));
    if let Some(mark) = number.as_ref().or(paragraph.mark.as_ref()).or(level.mark.as_ref()) {
        call = call.named("mark", mark.as_str()).named("numbered", number.is_some());
    }
    if let Some(color) = level.color.filter(|_| shown.appearance.color.is_none()) {
        call = call.named("color", super::color(scene.colors.settled(color)));
    }
    if let Some(size) = paragraph.size.or(level.size) {
        call = call.named("size", Value::Pt(size));
    }
    if is_displayed(paragraph) {
        call = call.named("displayed", true);
    }
    if rtl {
        call = call.named("rtl", true);
    }
    if let Some(spacing) = paragraph.line_spacing.or(text_style.placeholder.line_spacing) {
        call = call.named("lines", spacing);
    }
    if let Some(font) = &paragraph.font {
        call = call.named("font", font_value(font));
    }
    call
}

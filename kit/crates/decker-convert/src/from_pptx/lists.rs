//! The points of a list: the sign or the number before each.

use decker_slides::{Paragraph, PlaceholderStyle, TextBody};
use roxmltree::Node;

use super::xml::{child, number, A};
use crate::pptx::lists::{numbering_named, usual_mark};
use crate::symbol_fonts;

/// The sign a level or a paragraph has before it (`a:buChar`), as it is seen: in Wingdings a letter shows a square.
/// A picture is the usual sign; `None` without a sign, and for a number.
pub(super) fn mark(properties: Node<'_, '_>) -> Option<String> {
    if child(properties, A, "buBlip").is_some() {
        return Some(usual_mark(0).to_string());
    }
    let sign = child(properties, A, "buChar")?.attribute("char")?;
    // PowerPoint shows one character, whatever the file says.
    let sign = sign.char_indices().nth(1).map_or(sign, |(end, _)| &sign[..end]);
    let font = child(properties, A, "buFont").and_then(|font| font.attribute("typeface")).unwrap_or_default();
    Some(if symbol_fonts::is_of_signs(font) { symbol_fonts::shown(font, sign) } else { sign.to_string() })
}

/// How a paragraph is numbered (`a:buAutoNum`): as decker writes it, and the first number of its list.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Numbered {
    /// The way of numbering: `1.`, `a)`.
    pub numbers: String,
    /// The number its list starts at.
    pub first: u32,
}

/// How the properties of a paragraph number it.
pub(super) fn numbered(properties: Option<Node<'_, '_>>) -> Option<Numbered> {
    let own = child(properties?, A, "buAutoNum")?;
    let first = own.attribute("startAt").and_then(|first| first.parse().ok()).unwrap_or(1);
    Some(Numbered { numbers: numbering_named(own.attribute("type").unwrap_or_default()).to_string(), first })
}

/// The level of a paragraph, from 0.
pub(super) fn level(properties: Option<Node<'_, '_>>) -> u8 {
    properties.and_then(|properties| number(properties, "lvl")).unwrap_or(0.0).clamp(0.0, 8.0) as u8
}

/// Gives a paragraph the sign that the list style of its box (`own`) has at its level, or takes the one of its
/// placeholder (`inherit`) away, when the paragraph says neither.
pub(super) fn listed(
    paragraph: &mut Paragraph,
    properties: Option<Node<'_, '_>>,
    own: &PlaceholderStyle,
    inherit: &PlaceholderStyle,
) {
    const SAID: [&str; 4] = ["buNone", "buChar", "buAutoNum", "buBlip"];
    let says = properties.is_some_and(|properties| SAID.iter().any(|tag| child(properties, A, tag).is_some()));
    if says || paragraph.text.is_empty() || paragraph.mark.as_deref() == Some("") {
        return;
    }
    let level = level(properties);
    let mark = own.level(level).mark;
    if level == 0 && own.bullets == Some(false) {
        (paragraph.bullet, paragraph.mark) = (None, None);
    } else if let Some(mark) = mark {
        paragraph.bullet = Some(level);
        let usual = inherit.level(level).mark.unwrap_or_else(|| usual_mark(level).to_string());
        paragraph.mark = (mark != usual).then_some(mark);
    }
}

/// The numbers PowerPoint gives the paragraphs of a text, each with its level: points of one level count on while they
/// are numbered in the same way from the same first number, whatever is under them. An empty paragraph is passed over.
fn counts(points: &[(u8, Option<Numbered>)], paragraphs: &[Paragraph]) -> Vec<Option<u32>> {
    let mut lists: Vec<Option<(&Numbered, u32)>> = Vec::new();
    let mut numbers = Vec::new();
    for ((level, numbered), paragraph) in points.iter().zip(paragraphs) {
        if paragraph.text.is_empty() {
            numbers.push(None);
            continue;
        }
        lists.resize(usize::from(*level) + 1, None);
        let before = lists[usize::from(*level)];
        let now = numbered.as_ref().map(|numbered| {
            let next = before.filter(|(same, _)| *same == numbered).map(|(_, last)| last.saturating_add(1));
            (numbered, next.unwrap_or(numbered.first))
        });
        lists[usize::from(*level)] = now;
        numbers.push(now.map(|(_, number)| number));
    }
    numbers
}

/// Numbers the paragraphs of a text as PowerPoint does, saying a number only where decker would count another.
pub(super) fn number_points(body: &mut TextBody, points: &[(u8, Option<Numbered>)]) {
    if points.iter().all(|(_, numbered)| numbered.is_none()) {
        return;
    }
    let wanted = counts(points, &body.paragraphs);
    for (paragraph, (_, numbered)) in body.paragraphs.iter_mut().zip(points) {
        let numbered = numbered.as_ref().filter(|_| paragraph.bullet.is_some());
        paragraph.numbers = numbered.map(|numbered| numbered.numbers.clone());
    }
    for rank in 0..body.paragraphs.len() {
        // Counted again each time: a number said changes those after it.
        if body.counts()[rank] != wanted[rank] {
            body.paragraphs[rank].start = wanted[rank];
        }
    }
}

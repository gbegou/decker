//! Lists in the cells of a table.
//!
//! A cell holds one text, whose lines are cut by line breaks. A line that starts with a sign or a number is a
//! point of a list: its other lines go under its words, and PowerPoint gets it as a point. The sign is in the text,
//! as it is typed, so a cell with a list is a text like any other, in the file and under the caret:
//!
//! ```text
//! • Deep water
//! 1. Measure
//! ```
//!
//! A wide space (an em space) before it is a level.

use std::ops::Range;

use decker_layout::Pattern;
use decker_text::{Inline, InlineKind, Text};

use crate::text::{Paragraph, TextBody};

/// The space a level takes before the sign of a point: an em space, as Tab types.
pub const LEVEL: char = '\u{2003}';

/// The signs that make a line a point.
const SIGNS: &str = "•‣◦●○▪▫■□◆◇►▸➢➤➔→⇒✓✔✗✘★☆–—-*»§";

/// The signs of the first three levels, as in a text box.
const USUAL: [char; 3] = ['•', '–', '◦'];

/// The ways of numbering that are told in a cell.
const NUMBERINGS: [&str; 15] =
    ["1.", "1)", "(1)", "i.", "i)", "(i)", "I.", "I)", "(I)", "a.", "a)", "(a)", "A.", "A)", "(A)"];

/// The highest number looked for in letters or in Roman numerals.
const HIGHEST: u32 = 26;

/// What is before a point.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sign {
    /// A sign.
    Mark(char),
    /// A number: how it is written (`1.`, `a)`), and which it is.
    Number(String, u32),
}

impl Sign {
    /// The sign as it is in the text.
    fn written(&self) -> String {
        match self {
            Sign::Mark(mark) => mark.to_string(),
            Sign::Number(numbers, count) => Pattern::parse(numbers).label(0, *count as usize),
        }
    }
}

/// A point of a list in a cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Point {
    /// Its level, from 0.
    pub level: u8,
    /// Its sign or its number.
    pub sign: Sign,
    /// How many characters are before its words: the spaces of its level, the sign and a space.
    pub before: usize,
}

impl Point {
    /// A point of a level.
    pub fn new(level: u8, sign: Sign) -> Point {
        let before = usize::from(level) + sign.written().chars().count() + 1;
        Point { level, sign, before }
    }

    /// The usual point of a level, with a sign.
    pub fn usual(level: u8) -> Point {
        Point::new(level, Sign::Mark(USUAL[usize::from(level) % USUAL.len()]))
    }

    /// The point after this one.
    pub fn following(&self) -> Point {
        match &self.sign {
            Sign::Mark(_) => self.clone(),
            Sign::Number(numbers, count) => Point::new(self.level, Sign::Number(numbers.clone(), count + 1)),
        }
    }

    /// What is before its words.
    pub fn written(&self) -> String {
        let level: String = std::iter::repeat_n(LEVEL, usize::from(self.level)).collect();
        format!("{level}{} ", self.sign.written())
    }
}

/// A line of a cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// Its places in the text of the cell, without the line break after it.
    pub range: Range<usize>,
    /// The point it is; `None` for a line outside a list.
    pub point: Option<Point>,
}

/// The lines of the text of a cell.
///
/// ```
/// use decker_slides::cell::{lines, Sign};
/// use decker_text::{Inline, InlineKind, Text};
///
/// let break_line = || Inline::new(InlineKind::LineBreak);
/// let line = |words: &str| Inline::run(words, Default::default());
/// let text = Text::from_inlines(vec![line("Waves"), break_line(), line("• deep"), break_line(), line("1. J. Smith")]);
/// let found = lines(&text);
/// assert_eq!(found[0].point, None);
/// assert_eq!(found[1].point.as_ref().map(|point| point.sign.clone()), Some(Sign::Mark('•')));
/// assert_eq!(found[2].point.as_ref().map(|point| point.before), Some(3));
/// ```
pub fn lines(text: &Text) -> Vec<Line> {
    let plain = text.to_plain();
    let mut found: Vec<Line> = Vec::new();
    // The last point of each level of the list so far.
    let mut lists: Vec<Option<Point>> = Vec::new();
    let mut start = 0;
    let all: Vec<&str> = plain.split('\n').collect();
    for (rank, line) in all.iter().enumerate() {
        let length = line.chars().count();
        let level = start_of(line).map(|(level, _)| level);
        let before = level.and_then(|level| lists.get(usize::from(level))?.as_ref());
        // What is under a point is not after it.
        let mut others = all.iter().skip(rank + 1).filter_map(|other| start_of(other));
        let after = others.find(|(other, _)| level.is_some_and(|level| *other <= level));
        let point = point_of(line, before, after);
        match &point {
            Some(point) => {
                lists.resize(usize::from(point.level), None);
                lists.push(Some(point.clone()));
            }
            None => lists.clear(),
        }
        found.push(Line { range: start..start + length, point });
        start += length + 1;
    }
    found
}

/// The point a line is, between those of its level: the point before it, and the level and the sign after it.
fn point_of(line: &str, before: Option<&Point>, after: Option<(u8, &str)>) -> Option<Point> {
    let (level, sign) = start_of(line)?;
    if let [mark] = sign.chars().collect::<Vec<char>>()[..] {
        if SIGNS.contains(mark) {
            return Some(Point::new(level, Sign::Mark(mark)));
        }
    }
    let made = |sign: Sign| Point::new(level, sign);
    let ways: Vec<Sign> = readings(sign);
    if let Some(next) = ways.iter().find(|way| before.is_some_and(|before| before.following() == made((*way).clone())))
    {
        return Some(made(next.clone()));
    }
    // Figures are a number wherever they are. A letter is one when the count starts there and goes on, since
    // "A. Smith" is a name.
    let goes_on = |way: &&Sign| {
        let next = made((*way).clone()).following().sign.written();
        after == Some((level, next.as_str()))
    };
    let in_figures = |way: &&Sign| matches!(way, Sign::Number(numbers, _) if numbers.contains('1'));
    let first = |way: &&Sign| matches!(way, Sign::Number(_, 1));
    let found = ways.iter().find(in_figures).or_else(|| ways.iter().find(|way| first(way) && goes_on(way)));
    found.map(|sign| made(sign.clone()))
}

/// The level of a line that may be a point, and what it has before its first space.
fn start_of(line: &str) -> Option<(u8, &str)> {
    let words = line.trim_start_matches(LEVEL);
    let level = u8::try_from(line.chars().count() - words.chars().count()).ok()?;
    let (sign, _) = words.split_once(' ')?;
    Some((level, sign))
}

/// The numbers a sign can be: `i.` is a one, and the ninth letter.
fn readings(sign: &str) -> Vec<Sign> {
    let figures: String = sign.chars().filter(char::is_ascii_digit).collect();
    let number = |way: &&str| {
        let counts = match figures.parse::<u32>() {
            Ok(count) if count < 1000 => count..count + 1,
            Ok(_) => 0..0,
            Err(_) => 1..HIGHEST + 1,
        };
        let pattern = Pattern::parse(way);
        let count = counts.into_iter().find(|count| *count > 0 && pattern.label(0, *count as usize) == sign)?;
        Some(Sign::Number((*way).to_string(), count))
    };
    if sign.chars().count() > 8 || !sign.ends_with(['.', ')']) {
        return Vec::new();
    }
    NUMBERINGS.iter().filter_map(number).collect()
}

/// The text of a cell as the paragraphs of a text box: how other programs have it.
pub fn paragraphs(text: &Text) -> Vec<Paragraph> {
    let mut found: Vec<Paragraph> = Vec::new();
    for line in lines(text) {
        let mut paragraph = Paragraph::default();
        let start = line.range.start + line.point.as_ref().map_or(0, |point| point.before);
        // The range is one of the text: it cannot be outside it.
        paragraph.text = text.slice(start..line.range.end).unwrap_or_default();
        if let Some(point) = line.point {
            paragraph.bullet = Some(point.level);
            match point.sign {
                Sign::Mark(mark) => paragraph.mark = Some(mark.to_string()),
                Sign::Number(numbers, count) => (paragraph.numbers, paragraph.start) = (Some(numbers), Some(count)),
            }
        }
        found.push(paragraph);
    }
    found
}

/// Paragraphs as the text of a cell. A sign that no cell has is the usual one.
pub fn joined(paragraphs: Vec<Paragraph>) -> Text {
    let body = TextBody { paragraphs, ..TextBody::default() };
    let counts = body.counts();
    let mut text = Text::new();
    for (rank, (paragraph, count)) in body.paragraphs.into_iter().zip(counts).enumerate() {
        let rtl = paragraph.is_rtl();
        if rank > 0 {
            text.append(Text::from_inlines(vec![Inline::new(InlineKind::LineBreak)]));
        }
        if let Some(level) = paragraph.bullet {
            let known = |mark: &String| mark.chars().next().filter(|mark| SIGNS.contains(*mark));
            let number = paragraph.numbers.zip(count).map(|(numbers, count)| Sign::Number(numbers, count));
            let sign = number.or_else(|| paragraph.mark.as_ref().and_then(known).map(Sign::Mark));
            let point = sign.map_or_else(|| Point::usual(level), |sign| Point::new(level, sign));
            text.append(Text::plain(&point.written()));
        }
        // A cell has no direction but that of its first letter: a mark that is not seen gives another.
        if rtl != paragraph.text.is_rtl() {
            text.append(Text::plain(if rtl { "\u{200F}" } else { "\u{200E}" }));
        }
        text.append(paragraph.text);
    }
    text
}

/// A change of the text of a cell: what goes in the place of a range.
pub(crate) type Edit = (Range<usize>, String);

/// The edits, from the last to the first, that go on counting after the line of rank `rank`, whose point is
/// `point` now.
pub(crate) fn recount(lines: &[Line], rank: usize, point: &Point) -> Vec<Edit> {
    let mut edits = Vec::new();
    let mut last = point.clone();
    for line in lines.iter().skip(rank + 1) {
        let Some(own) = &line.point else { break };
        if own.level > last.level {
            continue;
        }
        let same = matches!((&own.sign, &last.sign), (Sign::Number(a, _), Sign::Number(b, _)) if a == b);
        if own.level < last.level || !same {
            break;
        }
        last = last.following();
        edits.push((line.range.start..line.range.start + own.before, last.written()));
    }
    edits.reverse();
    edits
}

/// The edits, from the last to the first, that make some lines points of a list, or no points.
///
/// `make` gives the point of a line from the one it is, and its rank among the lines changed.
pub(crate) fn listed(
    lines: &[Line],
    ranks: Range<usize>,
    make: impl Fn(Option<&Point>, u32) -> Option<Point>,
) -> Vec<Edit> {
    let mut edits = Vec::new();
    for (rank, line) in lines.iter().take(ranks.end).skip(ranks.start).enumerate() {
        let own = line.point.as_ref();
        let written = make(own, rank as u32).map(|point| point.written()).unwrap_or_default();
        let start = line.range.start;
        edits.push((start..start + own.map_or(0, |point| point.before), written));
    }
    edits.reverse();
    edits
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A text of these lines.
    fn text(lines: &[&str]) -> Text {
        let mut inlines = Vec::new();
        for (rank, line) in lines.iter().enumerate() {
            if rank > 0 {
                inlines.push(Inline::new(InlineKind::LineBreak));
            }
            inlines.push(Inline::run(line, decker_text::CharStyle::default()));
        }
        Text::from_inlines(inlines)
    }

    /// What is before each line.
    fn signs(all: &[&str]) -> Vec<Option<Sign>> {
        lines(&text(all)).into_iter().map(|line| line.point.map(|point| point.sign)).collect()
    }

    #[test]
    fn a_letter_is_a_number_only_in_a_count() {
        let number = |way: &str, count| Some(Sign::Number(way.into(), count));
        assert_eq!(signs(&["A. Smith", "B. Jones"]), [number("A.", 1), number("A.", 2)], "nobody can tell");
        assert_eq!(signs(&["J. Smith", "K. Jones"]), [None, None]);
        assert_eq!(signs(&["A. Smith"]), [None]);
        assert_eq!(signs(&["i. x", "ii. y", "iii. z"]), [number("i.", 1), number("i.", 2), number("i.", 3)]);
        assert_eq!(signs(&["7) x", "8) y", "2026 z"]), [number("1)", 7), number("1)", 8), None]);
        assert_eq!(signs(&["-5 x", "- 5", "•", ""]), [None, Some(Sign::Mark('-')), None, None]);
    }

    #[test]
    fn a_wide_space_is_a_level_and_the_places_are_those_of_the_text() {
        let found = lines(&text(&["é", "\u{2003}– deep"]));
        assert_eq!(found[1].range, 2..9);
        assert_eq!(found[1].point, Some(Point { level: 1, sign: Sign::Mark('–'), before: 3 }));
        assert_eq!(found[1].point.as_ref().map(Point::written).as_deref(), Some("\u{2003}– "));
    }

    #[test]
    fn paragraphs_become_a_cell_and_come_back() {
        let point = |level, numbers: Option<&str>, mark: Option<&str>, words: &str| Paragraph {
            bullet: Some(level),
            numbers: numbers.map(String::from),
            mark: mark.map(String::from),
            ..Paragraph::plain(words)
        };
        let all = vec![
            Paragraph::plain("Waves"),
            point(0, Some("a)"), None, "deep"),
            point(1, None, Some("→"), "wide"),
            point(0, Some("a)"), None, "calm"),
            point(0, None, Some("☺"), "clear"),
        ];
        let text = joined(all);
        assert_eq!(text.to_plain(), "Waves\na) deep\n\u{2003}→ wide\nb) calm\n• clear");
        assert_eq!(joined(paragraphs(&text)), text);
        assert_eq!(paragraphs(&text)[2].mark.as_deref(), Some("→"));
    }

    #[test]
    fn the_count_goes_on_after_a_point_put_in_the_middle() {
        let found = lines(&text(&["1. a", "2. b", "\u{2003}• c", "3. d", "x", "4. e"]));
        let first = found[0].point.clone().expect("a point");
        // As if a second point was just typed after the first.
        let edits = recount(&found, 0, &first.following());
        assert_eq!(edits, [(15..18, "4. ".to_string()), (5..8, "3. ".to_string())]);
    }
}

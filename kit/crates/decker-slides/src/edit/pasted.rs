//! Text that comes from another program, pasted on a slide: a web page, a Word document, a message.
//!
//! It comes as blocks (what `decker-convert` reads in HTML) or as plain lines. Either way each paragraph, each point
//! of a list, becomes a paragraph of the text it is pasted in, and looks as the ones around it: the lines pasted in a
//! point are points of the same level, as if each had been typed and Enter pressed. A list keeps its levels, which count
//! from the level of that point. What decker copied itself is another matter: it comes back as it was
//! ([`super::Clipboard`]).

use decker_doc::BlockKind;
use decker_text::{Inline, Text};

use super::typing::{delete_across, paragraph_of};
use super::{transaction, Change, EditError, Editor, NewElement, Position, Selection};
use crate::element::{ElementKind, Part};
use crate::kinds::{TableBox, TextBox};
use crate::operation::OperationError;
use crate::text::{Paragraph, TextBody};

/// The signs that programs write before the points of a list, in plain text, by level: what Word, PowerPoint and the
/// browsers put there. "o" is Word's round sign for the second level.
const SIGNS: [&[char]; 3] = [&['•', '●', '-', '–', '*', '‣', '·'], &['◦', '○', 'o'], &['▪', '■', '§']];

/// What a line pasted says of itself, besides its words.
#[derive(Debug, Clone, PartialEq, Default)]
struct Line {
    /// Its words.
    text: Text,
    /// Its level in a list, from 0; `None` outside a list.
    level: Option<u8>,
    /// How its list is numbered (`1.`); `None` for a bullet.
    numbers: Option<String>,
    /// The number it has, where the count does not go on.
    start: Option<u32>,
}

/// The lines of plain text. The signs and numbers that stand for a list become one, and blank lines go: they
/// separate paragraphs, which stand apart by themselves.
fn lines_of(plain: &str) -> Vec<Line> {
    let written: Vec<&str> = plain.lines().filter(|line| !line.trim().is_empty()).collect();
    // One line alone is a piece of text, whatever it starts with: "- 3 °C".
    if let [only] = written[..] {
        return vec![Line { text: Text::plain(only.trim_end()), ..Line::default() }];
    }
    let mut lines = Vec::new();
    let mut reached: Vec<Reached> = Vec::new();
    for line in written {
        let words = line.trim();
        let Some((sign, number, rest)) = sign_of(words) else {
            reached.clear();
            lines.push(Line { text: Text::plain(words), ..Line::default() });
            continue;
        };
        let level = level_of(margin_of(line), sign, &mut reached);
        let expected = reached[level].last + 1;
        reached[level].last = number.as_ref().map_or(0, |(_, number)| *number);
        lines.push(Line {
            text: Text::plain(rest),
            level: u8::try_from(level).ok(),
            start: number.as_ref().map(|(_, number)| *number).filter(|number| *number != expected),
            numbers: number.map(|(numbers, _)| numbers),
        });
    }
    lines
}

/// A level of the list being read.
struct Reached {
    /// How far its lines are set in.
    margin: usize,
    /// The level its sign usually has.
    sign: usize,
    /// The number of its last point; 0 for a bullet.
    last: u32,
}

/// The level of a point by how far it is set in, and by its sign where the margins are lost. `reached` are the levels
/// open before it; it is left with those open now, its own the last.
fn level_of(margin: usize, sign: usize, reached: &mut Vec<Reached>) -> usize {
    let known = reached.iter().rposition(|one| (one.margin, one.sign) == (margin, sign));
    let is_under =
        reached.last().is_none_or(|last| margin > last.margin || (margin == last.margin && sign > last.sign));
    let level = match known {
        Some(level) => level,
        None if is_under => reached.len(),
        // Less far than the one before: the first level set in at least as much.
        None => reached.iter().position(|one| one.margin >= margin).unwrap_or(0),
    };
    reached.truncate(level + 1);
    if reached.len() <= level {
        reached.push(Reached { margin, sign, last: 0 });
    }
    level
}

/// How far a line is set in: a tab counts as four spaces.
fn margin_of(line: &str) -> usize {
    line.chars().take_while(|letter| letter.is_whitespace()).map(|letter| if letter == '\t' { 4 } else { 1 }).sum()
}

/// The number of a point: how its list is numbered (`1.`), and the number.
type Number = (String, u32);

/// What a line of a list starts with: the level its sign has (0 for a number), its number with the way it is written,
/// and its words. `None` for a line outside a list.
fn sign_of(line: &str) -> Option<(usize, Option<Number>, &str)> {
    let (sign, rest) = line.split_once([' ', '\t', '\u{a0}'])?;
    let rest = rest.trim_start();
    if rest.is_empty() {
        return None;
    }
    let mut letters = sign.chars();
    if let (Some(one), None) = (letters.next(), letters.next()) {
        let level = SIGNS.iter().position(|signs| signs.contains(&one))?;
        // "o" is a word of some languages: a sign has a tab after it.
        return (one != 'o' || line.starts_with("o\t")).then_some((level, None, rest));
    }
    // Three digits at most: "2026. " is the end of a sentence.
    let digits = sign.strip_suffix(['.', ')'])?;
    let number = (digits.len() <= 3).then(|| digits.parse::<u32>().ok())??;
    let after = &sign[digits.len()..];
    Some((0, Some((format!("1{after}"), number)), rest))
}

/// The lines of blocks: those with no words (a page break, a picture) have none.
fn lines_in(blocks: Vec<BlockKind>) -> Vec<Line> {
    let mut lines = Vec::new();
    for block in blocks {
        let text = match block {
            BlockKind::ListItem(item) => {
                let numbers = item.ordered.then(|| "1.".to_string());
                lines.push(Line { text: item.text, level: Some(item.level), numbers, start: item.start });
                continue;
            }
            BlockKind::Table(table) => {
                lines.extend(table.rows.into_iter().map(|row| Line { text: in_a_line(row), ..Line::default() }));
                continue;
            }
            BlockKind::Code(code) => {
                lines.extend(code.source.lines().map(|line| Line { text: Text::plain(line), ..Line::default() }));
                continue;
            }
            BlockKind::Equation(equation) => Text::from_inlines(vec![Inline::math(&equation.source)]),
            BlockKind::Paragraph(paragraph) => paragraph.text,
            BlockKind::Heading(heading) => heading.text,
            BlockKind::Quote(quote) => quote.text,
            _ => continue,
        };
        lines.push(Line { text, ..Line::default() });
    }
    lines.retain(|line| !line.text.is_empty());
    lines
}

/// The cells of a row of a table, one after the other, where no table can go.
fn in_a_line(row: Vec<Text>) -> Text {
    let mut line = Text::new();
    for cell in row.into_iter().filter(|cell| !cell.is_empty()) {
        if !line.is_empty() {
            line.append(Text::plain(" | "));
        }
        line.append(cell);
    }
    line
}

/// The paragraph a line becomes, where it is pasted after `like`: what the Enter key would start there, with the
/// line's words and its own place in its list.
fn after(like: &Paragraph, line: Line) -> Paragraph {
    let mut paragraph = Paragraph { text: line.text, start: None, click: None, ..like.clone() };
    if let Some(level) = line.level {
        let from = like.bullet.unwrap_or(0);
        paragraph.set_bullet(Some(from.saturating_add(level)));
        // On the level of the point it is pasted in, the list is that one's.
        if level > 0 || like.bullet.is_none() {
            (paragraph.numbers, paragraph.start) = (line.numbers, line.start);
            paragraph.mark = None;
        }
    }
    paragraph
}

impl Editor<'_> {
    /// Pastes plain text of another program in the place of the selection, a paragraph for each line, or in a new text
    /// box when no text is selected.
    ///
    /// # Errors
    ///
    /// As [`Editor::paste`].
    pub fn paste_plain(&mut self, selection: &Selection, plain: &str) -> Result<Change, EditError> {
        self.paste_lines(selection, lines_of(plain))
    }

    /// Pastes blocks of another program (what its HTML says) likewise. A table alone becomes a table, where no text is
    /// selected.
    ///
    /// # Errors
    ///
    /// As [`Editor::paste`].
    pub fn paste_blocks(&mut self, selection: &Selection, mut blocks: Vec<BlockKind>) -> Result<Change, EditError> {
        let is_one_table =
            matches!(&blocks[..], [BlockKind::Table(table)] if table.rows.len() * table.columns.len() > 1);
        if is_one_table && !matches!(selection, Selection::Text { .. }) {
            if let Some(BlockKind::Table(table)) = blocks.pop() {
                let kind = ElementKind::Table(TableBox { table, ..TableBox::default() });
                return Ok(named(self.insert_element(selection, NewElement::Kind(Box::new(kind)), None)?));
            }
        }
        self.paste_lines(selection, lines_in(blocks))
    }

    /// Puts lines where the selection is, as paragraphs.
    fn paste_lines(&mut self, selection: &Selection, mut lines: Vec<Line>) -> Result<Change, EditError> {
        if lines.is_empty() {
            return Err(EditError::EmptyClipboard);
        }
        if !matches!(selection, Selection::Text { .. }) {
            let none = Paragraph::default();
            let paragraphs = lines.into_iter().map(|line| after(&none, line)).collect();
            let body = TextBody { paragraphs, ..TextBody::default() };
            let kind = ElementKind::Text(TextBox { body, ..TextBox::default() });
            return Ok(named(self.insert_element(selection, NewElement::Kind(Box::new(kind)), None)?));
        }
        let (from, to) = selection.text_range()?;
        let in_paragraphs = matches!(from.part, Part::Paragraph(_)) && self.body_of(from.element).is_ok();
        // A cell or a caption is one text, whose lines are broken; so is a line alone.
        if !in_paragraphs || lines.len() == 1 {
            let mut text = lines.remove(0).text;
            for line in lines {
                text.append(Text::plain("\n"));
                text.append(line.text);
            }
            return Ok(named(self.insert(selection, text)?));
        }
        let (first, last) = (paragraph_of(&from)?, paragraph_of(&to)?);
        let mut body = self.body_with_text(from.element)?;
        delete_across(&mut body, (first, from.offset), (last, to.offset))?;
        // The paragraph is cut at the selection, and the lines go between its halves.
        let current = &mut body.paragraphs[first];
        let length = current.text.len();
        let tail = current.text.replace(from.offset..length, Text::new()).map_err(OperationError::from)?;
        let like = Paragraph { text: Text::new(), ..current.clone() };
        let head = lines.remove(0);
        if current.text.is_empty() {
            // Nothing is there yet: it becomes the first line, with its place in its list.
            *current = Paragraph { click: like.click, ..after(&like, head) };
        } else {
            current.text.append(head.text);
        }
        let mut rest: Vec<Paragraph> = lines.into_iter().map(|line| after(&like, line)).collect();
        let mut caret = Position::paragraph(from.element, first + rest.len(), 0);
        if let Some(end) = rest.last_mut() {
            caret.offset = end.text.len();
            end.text.append(tail);
        }
        // `splice` puts them in the empty range after the first.
        body.paragraphs.splice(first + 1..first + 1, rest);
        let operation = self.set_body(from.element, body)?;
        self.commit(transaction("Paste", vec![operation]), Selection::caret(caret))
    }
}

/// A change that the Undo menu calls "Paste".
fn named(mut change: Change) -> Change {
    change.done.name = "Paste".to_string();
    change.undo.name = "Paste".to_string();
    change
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line as a test reads it: its level, its number, its words.
    fn read(plain: &str) -> Vec<(Option<u8>, Option<u32>, bool, String)> {
        let line = |line: Line| (line.level, line.start, line.numbers.is_some(), line.text.to_plain());
        lines_of(plain).into_iter().map(line).collect()
    }

    #[test]
    fn the_signs_of_a_list_give_its_levels() {
        let plain = "Two sites\r\n\r\n• Site A: clear\r\n• Site B\r\n◦ river mouth\r\n1. Collect\r\n2. Dry\r\n";
        let line = |level, numbered, text: &str| (level, None, numbered, text.to_string());
        let expected = [
            line(None, false, "Two sites"),
            line(Some(0), false, "Site A: clear"),
            line(Some(0), false, "Site B"),
            line(Some(1), false, "river mouth"),
            line(Some(0), true, "Collect"),
            line(Some(0), true, "Dry"),
        ];
        assert_eq!(read(plain), expected);
    }

    #[test]
    fn the_margins_of_a_list_give_its_levels_too() {
        let levels = |plain: &str| read(plain).into_iter().map(|line| line.0).collect::<Vec<_>>();
        assert_eq!(levels("- one\n  - under\n    - deeper\n  - under\n- two"), [0, 1, 2, 1, 0].map(Some));
        assert_eq!(levels("\t•\tone\n\t\t•\tunder\n\t•\ttwo"), [0, 1, 0].map(Some));
        assert_eq!(levels("o\tfirst\no\tsecond"), [Some(0), Some(0)]);
    }

    #[test]
    fn what_only_looks_like_a_list_stays_text() {
        assert_eq!(read("- 3 °C"), [(None, None, false, "- 3 °C".to_string())]);
        let plain = read("o homem\n2026. A year\nA-B");
        assert!(plain.iter().all(|line| line.0.is_none()), "{plain:?}");
        // A list that starts at 4 says so, once.
        assert_eq!(read("4) four\n5) five").iter().map(|line| line.1).collect::<Vec<_>>(), [Some(4), None]);
    }
}

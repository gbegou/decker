//! The points of a list: how PowerPoint indents them, and the sign or the number before each.
//!
//! A paragraph of a list has a level (`lvl`) and a sign (`a:buChar`), or is numbered (`a:buAutoNum`): PowerPoint
//! counts by itself, as decker does. Both are written on each paragraph, for the boxes that fill no placeholder.

use decker_doc::Align;
use decker_slides::{Paragraph, TextBody};

use super::markup::{emu, xml};

/// The signs of the first three levels, as the PDF has them; the deeper levels start again.
const MARKS: [&str; 3] = ["•", "–", "◦"];

/// The sign before the points of a level, from 0, where the placeholder says none.
pub(crate) fn usual_mark(level: u8) -> &'static str {
    MARKS[usize::from(level) % MARKS.len()]
}

/// A sign before a point; none for an empty one.
pub(super) fn bullet(mark: &str) -> String {
    if mark.is_empty() {
        return String::from("<a:buNone/>");
    }
    format!("<a:buFont typeface=\"Arial\"/><a:buChar char=\"{}\"/>", xml(mark))
}

/// How PowerPoint numbers each paragraph of a text (`a:buAutoNum`); `None` for one without a number. PowerPoint
/// counts by itself, from a first number that all the points of the list repeat.
pub(super) fn automatic_numbers(body: &TextBody) -> Vec<Option<String>> {
    // The last point of each level and the first number of its list.
    let mut lists: Vec<Option<(u32, u32)>> = Vec::new();
    let counted = body.paragraphs.iter().zip(body.counts());
    let write = |(paragraph, count): (&Paragraph, Option<u32>)| {
        let level = usize::from(paragraph.bullet?);
        // PowerPoint shows no number before nothing, and does not count it.
        if paragraph.text.is_empty() {
            return None;
        }
        lists.resize(level + 1, None);
        let Some((count, numbers)) = count.zip(paragraph.numbers.as_deref()) else {
            lists[level] = None;
            return None;
        };
        let first = match lists[level] {
            Some((last, first)) if last.checked_add(1) == Some(count) => first,
            _ => count,
        };
        lists[level] = Some((count, first));
        let start = if first == 1 { String::new() } else { format!(" startAt=\"{first}\"") };
        Some(format!("<a:buFont typeface=\"+mj-lt\"/><a:buAutoNum type=\"{}\"{start}/>", numbering_type(numbers)))
    };
    counted.map(write).collect()
}

/// The ways of numbering PowerPoint and decker have in common, with PowerPoint's names.
const NUMBERINGS: [(&str, &str); 16] = [
    ("1.", "arabicPeriod"),
    ("1)", "arabicParenR"),
    ("(1)", "arabicParenBoth"),
    ("1", "arabicPlain"),
    ("a.", "alphaLcPeriod"),
    ("a)", "alphaLcParenR"),
    ("(a)", "alphaLcParenBoth"),
    ("A.", "alphaUcPeriod"),
    ("A)", "alphaUcParenR"),
    ("(A)", "alphaUcParenBoth"),
    ("i.", "romanLcPeriod"),
    ("i)", "romanLcParenR"),
    ("(i)", "romanLcParenBoth"),
    ("I.", "romanUcPeriod"),
    ("I)", "romanUcParenR"),
    ("(I)", "romanUcParenBoth"),
];

/// PowerPoint's name for a way of numbering; one it does not have is the nearest with the same numerals.
fn numbering_type(numbers: &str) -> &'static str {
    let named = |wanted: &str| NUMBERINGS.iter().find(|(own, _)| *own == wanted).map(|(_, name)| *name);
    let numeral = numbers.chars().find(|c| "1aAiI".contains(*c)).unwrap_or('1');
    named(numbers).or_else(|| named(&format!("{numeral}."))).unwrap_or("arabicPeriod")
}

/// How decker writes a way of numbering of PowerPoint's; one decker does not have (circles, Chinese numerals) is
/// `1.`.
pub(crate) fn numbering_named(name: &str) -> &'static str {
    NUMBERINGS.iter().find(|(_, own)| *own == name).map_or("1.", |(numbers, _)| *numbers)
}

/// The room of the sign of a point of a text box, and that of a level: half an inch, as in PowerPoint's bodies.
pub(super) const BOX_INDENTS: (f64, f64) = (27.0, 36.0);

/// The properties of a paragraph (`a:pPr`): its alignment, always written so that the
/// placeholder's does not take over, and for a point of a list its level and what is before it.
/// `indents` are the room of the sign and that of a level, in points; `spaces` is what [`super::markup::spacing`] says.
pub(super) fn paragraph_properties(
    align: Option<Align>,
    rtl: Option<bool>,
    point: Option<(u8, String)>,
    indents: (f64, f64),
    spaces: &str,
) -> String {
    let align = match align.unwrap_or(if rtl == Some(true) { Align::Right } else { Align::Left }) {
        Align::Left => "l",
        Align::Center => "ctr",
        Align::Right => "r",
    };
    // A paragraph written from the right has its sign and its indents there.
    let align = match rtl {
        Some(rtl) => format!("{align}\" rtl=\"{}", u8::from(rtl)),
        None => align.to_string(),
    };
    match point {
        Some((level, sign)) => {
            let margin = emu(indents.0 + indents.1 * f64::from(level));
            format!(
                "<a:pPr lvl=\"{level}\" marL=\"{margin}\" indent=\"{}\" algn=\"{align}\">{spaces}{sign}</a:pPr>",
                -emu(indents.0)
            )
        }
        None => format!("<a:pPr marL=\"0\" indent=\"0\" algn=\"{align}\">{spaces}<a:buNone/></a:pPr>"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_that_does_not_start_at_one_says_its_first_number_on_each_point() {
        let point = |numbers: &str, start| Paragraph {
            bullet: Some(0),
            numbers: Some(numbers.into()),
            start,
            ..Paragraph::plain("x")
        };
        let paragraphs = vec![point("a)", Some(3)), point("a)", None), point("[1]", None), Paragraph::plain("x")];
        let written = automatic_numbers(&TextBody { paragraphs, ..TextBody::default() });
        let named =
            |rank: usize| written[rank].as_deref().and_then(|own| own.split_once("AutoNum")).map(|(_, own)| own);
        assert_eq!(named(0), Some(" type=\"alphaLcParenR\" startAt=\"3\"/>"));
        assert_eq!(named(1), named(0));
        assert_eq!(named(2), Some(" type=\"arabicPeriod\"/>"), "the nearest PowerPoint has");
        assert_eq!(written[3], None);
        assert_eq!((numbering_named("romanUcPeriod"), numbering_named("circleNumDbPlain")), ("I.", "1."));
    }
}

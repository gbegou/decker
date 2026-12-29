//! The space for an answer in Word: ruled lines as empty paragraphs with a line under each, a frame as a paragraph with
//! borders, squared paper as a table. All of it stays on the page of the question.

use decker_doc::{AnswerForm, AnswerSpace, Block};

use super::markup::{paragraph, plain_run, twips};
use super::Writer;

/// The line of a space: a gray one, half a point thick.
const LINE: &str = "w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"969696\"";
/// The points in a centimeter.
const CENTIMETER: f64 = 72.0 / 2.54;

/// These properties of a paragraph with the one that keeps it on the page of the next, which comes after the style.
pub(super) fn with_next(properties: &str) -> String {
    let style = if properties.starts_with("<w:pStyle") { properties.find("/>").map_or(0, |at| at + 2) } else { 0 };
    format!("{}<w:keepNext/>{}", &properties[..style], &properties[style..])
}

/// An empty paragraph of a height in twips. `place` are its style and its indent, which its borders and its height go
/// between, in the order Word reads them.
fn empty(place: &str, borders: &str, height: i64, is_kept: bool) -> String {
    let (style, indent) = place.split_at(place.find("<w:ind").unwrap_or(place.len()));
    let borders = if borders.is_empty() { String::new() } else { format!("<w:pBdr>{borders}</w:pBdr>") };
    let height = format!("<w:spacing w:before=\"0\" w:after=\"0\" w:line=\"{height}\" w:lineRule=\"exact\"/>");
    let properties = format!("{style}{borders}{height}{indent}");
    paragraph(&if is_kept { with_next(&properties) } else { properties }, "")
}

impl Writer<'_> {
    /// The space for an answer, after the points of its question at the right. `place` are the properties of the
    /// paragraphs there.
    pub(super) fn answer(&mut self, block: &Block, answer: &AnswerSpace, place: &str) -> String {
        let mut out = String::new();
        let is_drawn = answer.height() > 0.0;
        let language = self.block_language.clone().unwrap_or_else(|| self.document.meta.language.clone());
        if let Some(points) = answer.points_said(&language) {
            let place = format!("{place}<w:jc w:val=\"right\"/>");
            let place = if is_drawn { with_next(&place) } else { place };
            out.push_str(&paragraph(&place, &plain_run("", &points)));
        }
        if !is_drawn {
            return out;
        }
        let height = twips(answer.height() * CENTIMETER);
        match answer.form {
            AnswerForm::Lines => {
                // Paragraphs with the same borders are one frame to Word, with a line between them.
                let borders = format!("<w:bottom {LINE}/><w:between {LINE}/>");
                let pitch = twips(AnswerSpace::LINE * CENTIMETER);
                let rows = answer.rows();
                (1..=rows).for_each(|row| out.push_str(&empty(place, &borders, pitch, row < rows)));
            }
            AnswerForm::Box => {
                let borders = ["top", "left", "bottom", "right"].map(|side| format!("<w:{side} {LINE}/>")).concat();
                out.push_str(&empty(place, &borders, height, false));
            }
            AnswerForm::Squares => out.push_str(&Self::squares(answer.rows(), self.width_of(block), place)),
            AnswerForm::Blank | AnswerForm::None => out.push_str(&empty(place, "", height, false)),
        }
        out
    }

    /// Squared paper: a table of empty cells, in a room of this many points.
    fn squares(rows: usize, room: f64, place: &str) -> String {
        let side = twips(AnswerSpace::SQUARE * CENTIMETER);
        let indent = place.split_once("w:left=\"").and_then(|(_, after)| after.split('"').next()?.parse().ok());
        let indent: i64 = indent.unwrap_or(0);
        let room = twips(room) - indent;
        let across = usize::try_from(room / side).unwrap_or(1).max(1);
        let borders = ["top", "left", "bottom", "right", "insideH", "insideV"];
        let borders = borders.map(|side| format!("<w:{side} {LINE}/>")).concat();
        let grid = format!("<w:gridCol w:w=\"{side}\"/>").repeat(across);
        let row = |is_kept| {
            let cell = format!("<w:tc><w:tcPr><w:tcW w:w=\"{side}\" w:type=\"dxa\"/></w:tcPr>{}</w:tc>", {
                empty("", "", side / 2, is_kept)
            });
            let height = format!("<w:cantSplit/><w:trHeight w:val=\"{side}\" w:hRule=\"exact\"/>");
            format!("<w:tr><w:trPr>{height}</w:trPr>{}</w:tr>", cell.repeat(across))
        };
        let drawn: String = (1..=rows).map(|at| row(at < rows)).collect();
        format!(
            "<w:tbl><w:tblPr><w:tblW w:w=\"0\" w:type=\"auto\"/><w:tblInd w:w=\"{indent}\" w:type=\"dxa\"/>\
             <w:tblBorders>{borders}</w:tblBorders><w:tblLayout w:type=\"fixed\"/>\
             <w:tblCellMar><w:left w:w=\"0\" w:type=\"dxa\"/><w:right w:w=\"0\" w:type=\"dxa\"/></w:tblCellMar>\
             </w:tblPr><w:tblGrid>{grid}</w:tblGrid>{drawn}</w:tbl>"
        )
    }
}

//! A picture repeated to fill a shape (`a:tile`), as one picture.
//!
//! A picture of decker fills its frame once. One that is repeated becomes an SVG of the size of its shape, which holds
//! the file and says where its copies go: it shows as in PowerPoint, and stretches with the shape after.

use roxmltree::Node;

use super::xml::{child, number, A};
use crate::docx::pictures::size;
use crate::metafile::encoded;

/// Points in an English Metric Unit.
const POINTS_PER_EMU: f64 = 1.0 / 12_700.0;

/// How a fill repeats its picture; `None` for one that stretches it.
pub(super) fn tile<'a, 'input>(fill: Node<'a, 'input>) -> Option<Node<'a, 'input>> {
    child(fill, A, "tile")
}

/// The picture of a shape of a size, in points, filled with copies of a file as a `tile` says. `None` for a file that is
/// neither PNG, JPEG nor GIF, or a tile of no size.
pub(super) fn svg(tile: Node<'_, '_>, bytes: &[u8], (across, down): (f64, f64)) -> Option<String> {
    let (width, height) = size(bytes)?.points();
    let scale = |name: &str| number(tile, name).unwrap_or(100_000.0) / 100_000.0;
    let (width, height) = (width * scale("sx"), height * scale("sy"));
    if !(width > 0.0 && height > 0.0 && across > 0.0 && down > 0.0) {
        return None;
    }
    // The first copy is at a corner, an edge or the middle of the shape, moved.
    let align = tile.attribute("algn").unwrap_or("tl");
    let share = |start: char, end: char| {
        // "ctr" names the middle, and has the letter of two edges.
        let edge = if align == "ctr" { "" } else { align };
        if edge.contains(start) {
            0.0
        } else if edge.contains(end) {
            1.0
        } else {
            0.5
        }
    };
    let moved = |name: &str| number(tile, name).unwrap_or(0.0) * POINTS_PER_EMU;
    let x = moved("tx") + share('l', 'r') * (across - width);
    let y = moved("ty") + share('t', 'b') * (down - height);
    let flip = tile.attribute("flip").unwrap_or("none");
    let kind = match bytes {
        [0x89, ..] => "png",
        [0xff, ..] => "jpeg",
        _ => "gif",
    };
    let picture = |matrix: &str| {
        format!(
            "<use href=\"#one\"{}/>",
            if matrix.is_empty() { String::new() } else { format!(" transform=\"{matrix}\"") }
        )
    };
    // Copies that are mirrored one in two are repeated by two, or by four.
    let (right, foot) = (width * 2.0, height * 2.0);
    let (mut cell, mut copies) = ((width, height), picture(""));
    if flip.contains('x') {
        cell.0 = right;
        copies.push_str(&picture(&format!("matrix(-1 0 0 1 {right} 0)")));
    }
    if flip.contains('y') {
        cell.1 = foot;
        copies.push_str(&picture(&format!("matrix(1 0 0 -1 0 {foot})")));
    }
    if flip == "xy" {
        copies.push_str(&picture(&format!("matrix(-1 0 0 -1 {right} {foot})")));
    }
    Some(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{across}pt\" height=\"{down}pt\" viewBox=\"0 0 {across} {down}\">\
         <defs><image id=\"one\" width=\"{width}\" height=\"{height}\" preserveAspectRatio=\"none\" \
         href=\"data:image/{kind};base64,{}\"/><pattern id=\"all\" patternUnits=\"userSpaceOnUse\" x=\"{x}\" y=\"{y}\" \
         width=\"{}\" height=\"{}\">{copies}</pattern></defs><rect width=\"{across}\" height=\"{down}\" \
         fill=\"url(#all)\"/></svg>",
        encoded(bytes),
        cell.0,
        cell.1
    ))
}

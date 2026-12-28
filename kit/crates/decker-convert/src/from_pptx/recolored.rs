//! Pictures whose colors PowerPoint changes as it shows them (`a:duotone`, `a:grayscl` in `a:blip`).
//!
//! The file keeps the first colors. decker has no such change: the picture becomes an SVG that holds the file and a
//! filter, which shows it as PowerPoint does.

use decker_text::Color;
use roxmltree::Node;

use super::xml::{child, Scheme, A};
use crate::docx::pictures::size;
use crate::metafile::encoded;

/// The changes of color that decker does not follow, by the names of their elements.
const OTHERS: [&str; 5] = ["biLevel", "clrChange", "clrRepl", "lum", "tint"];

/// What the dark and the light of a picture become; `None` when its colors stay.
pub(super) fn ends(blip: Node<'_, '_>, scheme: &Scheme) -> Option<[Color; 2]> {
    if child(blip, A, "grayscl").is_some() {
        return Some([decker_slides::BLACK, decker_slides::WHITE]);
    }
    let duotone = child(blip, A, "duotone")?;
    let mut colors = duotone.children().filter_map(|node| scheme.color(node));
    Some([colors.next()?, colors.next()?])
}

/// Whether the colors of a picture are changed in a way that is not followed.
pub(super) fn is_changed_otherwise(blip: Node<'_, '_>) -> bool {
    OTHERS.iter().any(|name| child(blip, A, name).is_some())
}

/// A picture whose grays go from one color to the other. `None` for a file that is neither PNG, JPEG nor GIF.
pub(super) fn svg(bytes: &[u8], [dark, light]: [Color; 2]) -> Option<String> {
    let (width, height) = size(bytes)?.points();
    let kind = match bytes {
        [0x89, ..] => "png",
        [0xff, ..] => "jpeg",
        [b'G', ..] => "gif",
        _ => return None,
    };
    let channel = |name: &str, from: u8, to: u8| {
        let share = |value: u8| f64::from(value) / 255.0;
        format!("<feFunc{name} type=\"table\" tableValues=\"{:.4} {:.4}\"/>", share(from), share(to))
    };
    // How much of the light of a color is in its red, its green and its blue.
    let gray = "0.2126 0.7152 0.0722 0 0";
    Some(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}pt\" height=\"{height}pt\" \
         viewBox=\"0 0 {width} {height}\"><defs><filter id=\"two\" x=\"0\" y=\"0\" width=\"1\" height=\"1\" \
         color-interpolation-filters=\"sRGB\"><feColorMatrix type=\"matrix\" \
         values=\"{gray} {gray} {gray} 0 0 0 1 0\"/><feComponentTransfer>{}{}{}</feComponentTransfer></filter></defs>\
         <image width=\"{width}\" height=\"{height}\" preserveAspectRatio=\"none\" filter=\"url(#two)\" \
         href=\"data:image/{kind};base64,{}\"/></svg>",
        channel("R", dark.red, light.red),
        channel("G", dark.green, light.green),
        channel("B", dark.blue, light.blue),
        encoded(bytes),
    ))
}

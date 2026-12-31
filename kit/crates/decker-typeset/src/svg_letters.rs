//! The letters of SVG pictures: the same font on the screen and in the PDF.
//!
//! An SVG names its fonts and leaves it to each program to find them. Typst, which makes the PDF, has decker's fonts
//! and those of the document; the window has those of the computer. A picture that asks for Arial would then have two
//! faces. So:
//!
//! - what Typst reads names decker's nearest font after those the picture asks for ([`with_stand_ins`]);
//! - what the window shows has shapes in the place of letters, drawn as in the PDF ([`page_with_shapes`]).
//!
//! The file of the person is not touched. A picture that names no font has the font of the document's text.
//!
//! *Written for Typst 0.14. What to check at an upgrade: `SvgImage::tree` still gives the tree of `usvg`.*

use std::borrow::Cow;

use typst::foundations::Bytes;
use typst::layout::{Frame, FrameItem, Page};
use typst::visualize::{Image, ImageKind, SvgImage};

use crate::fonts::stand_in;

/// A file as Typst is given it: an SVG with its stand-ins (see [`with_stand_ins`]), any other as it is.
pub(crate) fn as_printed(path: &std::path::Path, file: Bytes) -> Bytes {
    let is_svg = path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("svg"));
    if is_svg {
        with_stand_ins(file)
    } else {
        file
    }
}

/// An SVG file with decker's nearest font at the end of each list of fonts: `font-family="Arial"` is
/// `font-family="Arial, Liberation Sans"`.
// The answer is kept from one run to the next.
#[comemo::memoize]
pub(crate) fn with_stand_ins(file: Bytes) -> Bytes {
    match std::str::from_utf8(&file).ok().and_then(completed) {
        Some(text) => Bytes::from_string(text),
        None => file,
    }
}

/// See [`with_stand_ins`]; `None` when nothing changes.
fn completed(svg: &str) -> Option<String> {
    let mut out = String::new();
    let mut done = 0;
    for (at, _) in svg.match_indices("font") {
        // The word starts here: not `-font`, nor `@font-face`.
        let starts = !svg[..at].ends_with(|c: char| c.is_alphanumeric() || "-@_".contains(c));
        let rest = &svg[at + 4..];
        let (is_family, after) = match rest.strip_prefix("-family") {
            Some(after) => (true, after),
            None => (false, rest),
        };
        let after = after.trim_start();
        let Some(sign) = after.chars().next().filter(|sign| *sign == ':' || (*sign == '=' && is_family)) else {
            continue;
        };
        if !starts || at < done || is_text(&svg[..at]) {
            continue;
        }
        let from = svg.len() - after.len() + sign.len_utf8();
        let value = if sign == '=' { attribute(svg, from) } else { declaration(svg, from) };
        let Some(value) = value else { continue };
        let written = svg[value.clone()].trim_end();
        // The first font is the one the picture wants. The short form `font: 12px Arial` starts with a size.
        let first = if is_family { written.split(',').next().unwrap_or("") } else { written };
        let first = first.replace("&quot;", "").replace(['"', '\''], "");
        let is_a_name = first.chars().any(char::is_alphabetic) && !["inherit", "initial"].contains(&first.trim());
        if let Some(own) = stand_in(first.trim()).filter(|_| is_a_name) {
            let end = value.start + written.len();
            out.push_str(&svg[done..end]);
            out.push_str(", ");
            out.push_str(own);
            done = end;
        }
    }
    (done > 0).then(|| out + &svg[done..])
}

/// The value of an attribute, from after its equals sign: what is between its quotes.
fn attribute(svg: &str, from: usize) -> Option<std::ops::Range<usize>> {
    let start = from + svg[from..].find(['"', '\''])? + 1;
    let quote = svg[..start].chars().next_back()?;
    Some(start..start + svg[start..].find(quote)?)
}

/// The value of a declaration of a style, from after its colon: up to a semicolon, a brace or the end of the attribute
/// it is in. A name may be between quotes of its own.
fn declaration(svg: &str, from: usize) -> Option<std::ops::Range<usize>> {
    let mut signs = svg[from..].char_indices();
    // Whether a name may start here.
    let mut before_a_name = true;
    while let Some((at, sign)) = signs.next() {
        match sign {
            ';' | '}' | '<' => return Some(from..from + at),
            // `&quot;`: its semicolon ends nothing.
            '&' => signs.by_ref().find(|(_, sign)| *sign == ';').map(|_| ())?,
            '"' | '\'' if before_a_name => signs.by_ref().find(|(_, end)| *end == sign).map(|_| ())?,
            '"' | '\'' => return Some(from..from + at),
            _ => {}
        }
        // In `font: 12px 'My Font'` the quote comes after a space.
        before_a_name = sign == ',' || sign.is_whitespace();
    }
    None
}

/// A page for the window: the letters of its SVG pictures are shapes, which every program draws the same.
pub(crate) fn page_with_shapes(page: &Page) -> Cow<'_, Page> {
    match frame_with_shapes(&page.frame) {
        Some(frame) => Cow::Owned(Page { frame, ..page.clone() }),
        None => Cow::Borrowed(page),
    }
}

/// The same for a frame; `None` when it has no such picture.
pub(crate) fn frame_with_shapes(frame: &Frame) -> Option<Frame> {
    let changed = |item: &FrameItem| match item {
        FrameItem::Group(group) => {
            let mut group = group.clone();
            group.frame = frame_with_shapes(&group.frame)?;
            Some(FrameItem::Group(group))
        }
        FrameItem::Image(image, size, span) => match image.kind() {
            ImageKind::Svg(svg) if svg.tree().has_text_nodes() => {
                Some(FrameItem::Image(with_shapes(image.clone()), *size, *span))
            }
            _ => None,
        },
        _ => None,
    };
    // Most frames have none: nothing is copied then.
    let items: Vec<Option<FrameItem>> = frame.items().map(|(_, item)| changed(item)).collect();
    if items.iter().all(Option::is_none) {
        return None;
    }
    let mut out = Frame::new(frame.size(), frame.kind());
    if frame.has_baseline() {
        out.set_baseline(frame.baseline());
    }
    out.push_multiple(
        frame.items().zip(items).map(|((at, item), changed)| (*at, changed.unwrap_or_else(|| item.clone()))),
    );
    Some(out)
}

/// An SVG picture with shapes in the place of its letters.
#[comemo::memoize]
fn with_shapes(image: Image) -> Image {
    let ImageKind::Svg(svg) = image.kind() else { return image };
    // Written without `preserve_text`, which is the default, the tree has shapes for letters.
    let text = svg.tree().to_string(&Default::default());
    match SvgImage::new(Bytes::from_string(text)) {
        Ok(shapes) => Image::new(ImageKind::Svg(shapes), image.alt().map(Into::into), image.scaling()),
        Err(_) => image,
    }
}

/// Whether what comes after this start of a file is text to print: outside a tag, and not in a `<style>`.
fn is_text(before: &str) -> bool {
    let is_in_tag = before.rfind(['<', '>']).is_some_and(|at| before[at..].starts_with('<'));
    let is_in_style = before.rfind("<style").is_some_and(|at| !before[at..].contains("</style"));
    // A piece of a style, without any tag, as the tests give.
    !is_in_tag && !is_in_style && before.contains('<')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Engine, Files};

    #[test]
    fn a_list_of_fonts_ends_with_one_decker_has() {
        let read = |svg: &str| completed(svg);
        let said = |svg: &str| read(svg).unwrap_or_default();
        assert_eq!(said(r#"<text font-family="Arial">"#), r#"<text font-family="Arial, Liberation Sans">"#);
        assert_eq!(
            said(r#"<g style="font-family:'Times New Roman', serif;x:1"/>"#),
            r#"<g style="font-family:'Times New Roman', serif, Libertinus Serif;x:1"/>"#
        );
        assert_eq!(
            said(r#"<g style="font: 12px 'Courier New'"/>"#),
            r#"<g style="font: 12px 'Courier New', DejaVu Sans Mono"/>"#
        );
        assert_eq!(said("<style>a{font-family:Arial}</style>"), "<style>a{font-family:Arial, Liberation Sans}</style>");
        assert_eq!(
            said(r#"<g style="font-family:&quot;Arial&quot;;x:1"/>"#),
            r#"<g style="font-family:&quot;Arial&quot;, Liberation Sans;x:1"/>"#
        );
        assert_eq!(said(r#"<g font-family="monospace"/>"#), r#"<g font-family="monospace, DejaVu Sans Mono"/>"#);
        for same in
            [r#"<g font-family="Fira Sans"/>"#, r#"<g font-size="3"/>"#, "<text>font: a word</text", "@font-face{a:b}"]
        {
            assert_eq!(read(same), None, "{same}");
        }
    }

    #[test]
    fn the_window_shows_the_letters_of_the_pdf_as_shapes() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="90" height="40"><text x="5" y="30" font-family="Arial">lil</text></svg>"##;
        // The SVG that the window is given for the picture of a page.
        fn picture(frame: &Frame) -> Option<String> {
            frame.items().find_map(|(_, item)| match item {
                FrameItem::Group(group) => picture(&group.frame),
                FrameItem::Image(image, ..) => match image.kind() {
                    ImageKind::Svg(svg) => String::from_utf8(svg.data().to_vec()).ok(),
                    _ => None,
                },
                _ => None,
            })
        }
        let page = |family: &str| {
            let files = Files::none().with("a.svg", svg.replace("Arial", family).into_bytes());
            let compiled = Engine::new().compile("#image(\"a.svg\")", &files).expect("typeset");
            picture(&page_with_shapes(&compiled.document.pages[0]).frame).expect("a picture")
        };
        let arial = page("Arial");
        assert!(!arial.contains("<text") && arial.contains("<path"), "{arial}");
        assert_eq!(arial, page("Liberation Sans"), "as wide");
        assert_eq!(page("Verdana"), page("Fira Sans"), "decker's font without serifs");
        assert_ne!(arial, page("Times"));
    }
}

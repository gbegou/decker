//! Figures, written and read.
//!
//! A figure of one picture is one line, `![Caption](file.png){#fig:name width=60%}`.
//! Several pictures (or one with a caption of its own) are in a `:::` block, one line
//! each, followed by the caption of the whole:
//!
//! ```text
//! ::: {#fig:tank .subfigures}
//! ![From the side](side.png){#fig:tank-side}
//! ![From above](above.png)
//!
//! The tank.
//! :::
//! ```
//!
//! `width` on the line of a panel is its share of the figure's width: `![From the side](side.png){width=40%}`.

use decker_text::markdown::{self, Attrs};
use decker_text::Text;

use crate::block::{BlockAttrs, BlockKind};
use crate::figure::{Crop, Figure, Picture};
use crate::picture_info::CreditPlace;

use super::blocks::{Draft, Reader};
use super::containers::fenced;
use super::syntax::{read_common, read_percent, write_common, write_percent};

/// The class of the block that holds a figure of several pictures.
pub(super) const PANELS: &str = "subfigures";

/// Writes a figure.
pub(super) fn write(figure: &Figure, block: &BlockAttrs) -> Vec<String> {
    let mut attrs = Attrs::default();
    write_common(block, &mut attrs);
    let width = figure.width.map(write_percent);
    // One picture with nothing of its own: the short form, where the caption and the
    // label written are those of the figure.
    if let [picture] = figure.pictures.as_slice() {
        if picture.caption.is_empty() && picture.label.is_none() {
            if let Some(width) = &width {
                attrs.pair("width", width);
            }
            picture_attrs(picture, &mut attrs);
            return vec![picture_line(&figure.caption, &picture.source, &attrs)];
        }
    }
    attrs.classes.insert(0, PANELS.to_string());
    if let Some(width) = &width {
        attrs.pair("width", width);
    }
    let mut lines = Vec::new();
    for picture in &figure.pictures {
        let mut own = Attrs { id: picture.label.clone(), ..Attrs::default() };
        if let Some(width) = picture.width {
            own.pair("width", &write_percent(width));
        }
        picture_attrs(picture, &mut own);
        lines.push(picture_line(&picture.caption, &picture.source, &own));
    }
    if !figure.caption.is_empty() {
        if !lines.is_empty() {
            lines.push(String::new());
        }
        lines.push(markdown::write_on_one_line(&figure.caption));
    }
    fenced(&attrs, lines)
}

/// Adds what a picture has of its own: its description, where its credit is printed, what is cut off it.
fn picture_attrs(picture: &Picture, attrs: &mut Attrs) {
    if !picture.alt.is_empty() {
        attrs.pair("alt", &picture.alt);
    }
    if picture.credit != CreditPlace::Hidden {
        attrs.pair("credit", picture.credit.word());
    }
    if let Some(unread) = &picture.unread {
        attrs.add(unread);
    }
    if let Some(crop) = &picture.crop {
        attrs.pair("trim", &format!("{} {} {} {}", crop.left, crop.bottom, crop.right, crop.top));
    }
}

/// One picture as a line: `![caption](file){attributes}`.
fn picture_line(caption: &Text, source: &str, attrs: &Attrs) -> String {
    // A file name with anything but the usual characters goes between `<` and `>`.
    let usual = |c: char| c.is_alphanumeric() || "._-/~".contains(c);
    let file = if source.chars().all(usual) {
        source.to_string()
    } else {
        format!("<{}>", source.replace('\\', "\\\\").replace('>', "\\>"))
    };
    let attrs = if attrs.is_empty() { String::new() } else { attrs.write() };
    format!("![{}]({file}){attrs}", markdown::write_on_one_line(caption))
}

/// A picture line taken apart.
struct PictureLine<'a> {
    /// The caption, as Markdown.
    caption: &'a str,
    /// The file.
    source: String,
    /// The attributes.
    attrs: Attrs,
}

/// Takes a picture line apart; `None` when the line is something else.
fn parse_line(line: &str) -> Option<PictureLine<'_>> {
    let line = line.trim();
    let bracketed = line.strip_prefix('!')?;
    // The caption is inline Markdown: its closing bracket is found as texts are read.
    let close = markdown::closing_bracket(bracketed).filter(|_| bracketed.starts_with('['))?;
    let caption = &bracketed[1..close];
    let after = bracketed[close + 1..].strip_prefix('(')?;
    let (source, rest) = match after.strip_prefix('<') {
        Some(angled) => {
            let end = unescaped(angled, '>')?;
            let source = angled[..end].replace("\\>", ">").replace("\\\\", "\\");
            (source, angled[end + 1..].strip_prefix(')')?)
        }
        None => {
            let end = after.find(')')?;
            (after[..end].to_string(), &after[end + 1..])
        }
    };
    let attrs = match rest.trim() {
        "" => Attrs::default(),
        braces => Attrs::parse(braces.strip_prefix('{')?.strip_suffix('}')?),
    };
    Some(PictureLine { caption, source, attrs })
}

/// Where the first `wanted` not behind a backslash is.
fn unescaped(text: &str, wanted: char) -> Option<usize> {
    let mut escaped = false;
    for (at, c) in text.char_indices() {
        if c == wanted && !escaped {
            return Some(at);
        }
        escaped = c == '\\' && !escaped;
    }
    None
}

/// The picture a line describes, without its caption. A panel keeps the label written on
/// its line; for a figure of one picture the label is the figure's.
fn picture_of(parsed: &PictureLine, panel: bool) -> Picture {
    let attrs = &parsed.attrs;
    Picture {
        source: parsed.source.clone(),
        caption: Text::new(),
        label: if panel { attrs.id.clone() } else { None },
        // `fig-alt` is the name some other tools give it.
        alt: attrs.get("alt").or(attrs.get("fig-alt")).unwrap_or_default().to_string(),
        width: if panel { attrs.get("width").and_then(read_percent) } else { None },
        crop: attrs.get("trim").and_then(read_crop),
        credit: CreditPlace::of_word(attrs.get("credit").unwrap_or_default()),
        unread: if panel { attrs.others(&names(attrs)) } else { None },
    }
}

/// The names decker knows among the attributes of a picture. One whose value cannot be read, such as a width in
/// centimeters, is not among them: it is kept as it is written.
fn names(attrs: &Attrs) -> Vec<&'static str> {
    let is_read = |name: &str| match name {
        "width" => attrs.get(name).is_none_or(|value| read_percent(value).is_some()),
        "trim" => attrs.get(name).is_none_or(|value| read_crop(value).is_some()),
        "credit" => attrs.get(name).is_none_or(|word| CreditPlace::of_word(word).word() == word),
        _ => true,
    };
    ["alt", "fig-alt", "width", "trim", "credit"].into_iter().filter(|name| is_read(name)).collect()
}

/// Reads `left bottom right top`.
fn read_crop(text: &str) -> Option<Crop> {
    // Collecting into a `Result` stops at the first word that is not a number.
    let numbers: Vec<f64> = text.split_whitespace().map(str::parse).collect::<Result<_, _>>().ok()?;
    match numbers.as_slice() {
        [left, bottom, right, top] => Some(Crop { left: *left, bottom: *bottom, right: *right, top: *top }),
        _ => None,
    }
}

/// Reads a figure of one picture from its line; `None` when the line is not one.
pub(super) fn read_line(reader: &Reader, line: &str) -> Option<Draft> {
    let parsed = parse_line(line)?;
    let mut block = BlockAttrs::default();
    read_common(&parsed.attrs, &names(&parsed.attrs), &mut block);
    let figure = Figure {
        pictures: vec![picture_of(&parsed, false)],
        caption: reader.text(parsed.caption),
        width: parsed.attrs.get("width").and_then(read_percent),
    };
    Some((block, BlockKind::Figure(figure)))
}

/// Reads a figure from the inside of its `:::` block: picture lines, and the caption of
/// the whole in what is left.
pub(super) fn read_panels(reader: &Reader, attrs: &Attrs, inside: &[&str]) -> Draft {
    let mut block = BlockAttrs::default();
    let width = attrs.get("width").is_none_or(|width| read_percent(width).is_some());
    read_common(attrs, if width { &[PANELS, "width"] } else { &[PANELS] }, &mut block);
    let mut figure = Figure { width: attrs.get("width").and_then(read_percent), ..Figure::default() };
    let mut caption = Vec::new();
    for line in inside.iter().filter(|line| !line.trim().is_empty()) {
        match parse_line(line) {
            Some(parsed) => {
                let own = reader.text(parsed.caption);
                figure.pictures.push(Picture { caption: own, ..picture_of(&parsed, true) });
            }
            None => caption.push(line.trim()),
        }
    }
    figure.caption = reader.text(&caption.join("\n"));
    (block, BlockKind::Figure(figure))
}

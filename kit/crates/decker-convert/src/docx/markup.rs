//! Small pieces of WordprocessingML, the XML of Word, and its units.
//!
//! Word measures in several units: lengths of the page and of paragraphs in twentieths
//! of a point ("twips"), sizes of type in half points, pictures in English Metric Units
//! (12 700 to the point). The functions here turn decker's points into each.
//!
//! A paragraph is `<w:p>`, its properties (style, indents, numbering) in `<w:pPr>` first,
//! then its content. Word reads the properties only in the order its schema gives, so
//! the callers build them in that order.

pub(super) use crate::math::omml::xml;

/// The first line of every XML part.
pub(crate) const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";

/// The namespaces of the parts that hold text: Word's own (`w:`), relationships (`r:`),
/// math (`m:`), and those of pictures (`wp:`, `a:`, `pic:`).
pub(super) const NAMESPACES: &str = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
     xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" \
     xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\" \
     xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" \
     xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
     xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"";

/// A length in points as twentieths of a point, Word's unit for the page and paragraphs.
pub(super) fn twips(points: f64) -> i64 {
    // `as` turns the rounded number into an integer; lengths of a page fit easily.
    (points * 20.0).round() as i64
}

/// A size of type in points as half points, Word's unit for sizes of type.
pub(super) fn half_points(points: f64) -> i64 {
    (points * 2.0).round() as i64
}

/// A length in points as English Metric Units, the unit of pictures.
pub(crate) fn emu(points: f64) -> i64 {
    (points * 12_700.0).round() as i64
}

/// A paragraph: its properties (the inside of `<w:pPr>`, empty for none) and its
/// content.
pub(super) fn paragraph(properties: &str, content: &str) -> String {
    if properties.is_empty() {
        format!("<w:p>{content}</w:p>")
    } else {
        format!("<w:p><w:pPr>{properties}</w:pPr>{content}</w:p>")
    }
}

/// The property that sets the paragraph style `id`.
pub(super) fn style(id: &str) -> String {
    format!("<w:pStyle w:val=\"{}\"/>", xml(id))
}

/// The content of a run that prints `text`. `xml:space="preserve"` keeps the spaces at
/// its ends, which XML would otherwise drop.
pub(super) fn text(text: &str) -> String {
    format!("<w:t xml:space=\"preserve\">{}</w:t>", xml(text))
}

/// A run of plain text, with properties (the inside of `<w:rPr>`, empty for none) and no
/// tracked change: for what decker adds (a number, a word), not the document's text.
pub(super) fn plain_run(properties: &str, words: &str) -> String {
    if words.is_empty() {
        return String::new();
    }
    if properties.is_empty() {
        format!("<w:r>{}</w:r>", text(words))
    } else {
        format!("<w:r><w:rPr>{properties}</w:rPr>{}</w:r>", text(words))
    }
}

/// A name for a bookmark, from a label or a key: Word wants letters, digits and `_`,
/// 40 characters at most. A name that starts with `_` is hidden from the person's list
/// of bookmarks, as Word does for its own references.
pub(super) fn bookmark_name(prefix: &str, label: &str, rank: usize) -> String {
    let safe: String = label.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).take(24).collect();
    format!("{prefix}{rank}_{safe}")
}

/// The name of the bookmark around the number alone of what has the bookmark `_Ref3_fig_tank`: `_RefN3_fig_tank`.
pub(super) fn number_bookmark(bookmark: &str) -> String {
    bookmark.replacen("_Ref", "_RefN", 1)
}

/// A name of a style of the document's own as an identifier of Word: its letters and
/// digits. `Style` for a name that has none.
pub(super) fn style_id(name: &str) -> String {
    let id: String = name.chars().filter(char::is_ascii_alphanumeric).collect();
    if id.is_empty() {
        String::from("Style")
    } else {
        id
    }
}

/// A color as Word writes it: six hexadecimal digits in capitals, without `#`.
pub(crate) fn color(color: decker_text::Color) -> String {
    color.to_hex().trim_start_matches('#').to_uppercase()
}

/// A paragraph that ends a section: its properties hold the section's (`<w:sectPr>`).
pub(super) fn section_break(section: &str) -> String {
    format!("<w:p><w:pPr>{section}</w:pPr></w:p>")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_are_word_s() {
        assert_eq!((twips(12.0), half_points(10.5), emu(1.0)), (240, 21, 12_700));
    }

    #[test]
    fn names_are_made_safe() {
        assert_eq!(bookmark_name("_Ref", "fig:tank-1", 3), "_Ref3_fig_tank_1");
        assert_eq!(style_id("Key point!"), "Keypoint");
        assert_eq!(style_id("é"), "Style");
        assert_eq!(
            plain_run("<w:b/>", "a<b"),
            "<w:r><w:rPr><w:b/></w:rPr><w:t xml:space=\"preserve\">a&lt;b</w:t></w:r>"
        );
    }
}

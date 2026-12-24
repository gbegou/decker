//! One entry of a bibliography as a style prints it, for a manager that shows the person what
//! readers will see. It is the library Typst itself uses (hayagriva), without a page.

use hayagriva::archive::ArchivedStyle;
use hayagriva::citationberg::{CitationFormat, FontStyle, FontWeight, LocaleCode, Style, StyleCategory, VerticalAlign};
use hayagriva::{
    BibliographyDriver, BibliographyRequest, CitationItem, CitationRequest, ElemChild, ElemChildren, Formatted,
};

use crate::mend::readable_bib;

/// The entries of a BibTeX text as a bundled style prints them (`apa`, `ieee`…), one HTML text
/// each; in the order of the text, which a style
/// that sorts does not change. An entry that cannot be read is left out.
///
/// The HTML is safe to put in a page: the words of an entry, which may come from anywhere, are
/// escaped, and only `<em>`, `<strong>`, `<sup>` and `<sub>` are around them.
///
/// ```
/// let bib = "@book{a, title = {Tides}, author = {Roe, Anna}, publisher = {Made Up}, year = 2001}";
/// let shown = decker_typeset::formatted(bib, "apa");
/// assert!(shown[0].1.contains("Roe") && shown[0].1.contains("(2001)"), "{shown:?}");
/// assert!(decker_typeset::formatted(bib, "no-such-style").is_empty());
/// ```
#[must_use]
pub fn formatted(bib: &str, style: &str) -> Vec<(String, String)> {
    let Some(Style::Independent(style)) = ArchivedStyle::by_name(style).map(|style| style.get()) else {
        return Vec::new();
    };
    let Ok(entries) = hayagriva::io::from_biblatex_str(&readable_bib(bib).text) else { return Vec::new() };
    let locales = hayagriva::archive::locales();
    let mut shown = Vec::new();
    for entry in &entries {
        // One at a time: a numbered style then numbers each 1, and the number is dropped.
        let mut driver = BibliographyDriver::new();
        let item = vec![CitationItem::with_entry(entry)];
        driver.citation(CitationRequest::from_items(item, &style, &locales));
        let request = BibliographyRequest { style: &style, locale: Some(LocaleCode::en_us()), locale_files: &locales };
        let Some(printed) = driver.finish(request).bibliography else { continue };
        if let Some(item) = printed.items.first() {
            let mut html = String::new();
            write(&item.content, &mut html);
            shown.push((entry.key().to_string(), html));
        }
    }
    shown
}

/// Whether a bundled style names the authors in a citation, `(Roe, 2001)`, rather than a number; `None` for a
/// name that is not one of a bundled style.
///
/// ```
/// use decker_typeset::cites_by_author;
///
/// assert_eq!(cites_by_author("annual-reviews-author-date"), Some(true));
/// assert_eq!((cites_by_author("ieee"), cites_by_author("no-such-style")), (Some(false), None));
/// ```
#[must_use]
pub fn cites_by_author(style: &str) -> Option<bool> {
    let style = ArchivedStyle::by_name(style)?.get();
    let mut formats = style.info().category.iter().filter_map(|category| match category {
        StyleCategory::CitationFormat { format } => Some(*format),
        StyleCategory::Field { .. } => None,
    });
    Some(formats.next().is_some_and(|format| !matches!(format, CitationFormat::Numeric | CitationFormat::Label)))
}

/// Writes what a style made, as HTML. The library has its own way, which does not escape.
fn write(children: &ElemChildren, html: &mut String) {
    for child in &children.0 {
        match child {
            ElemChild::Text(text) | ElemChild::Link { text, .. } => write_text(text, html),
            ElemChild::Elem(elem) => write(&elem.children, html),
            ElemChild::Markup(source) => escape(source, html),
            ElemChild::Transparent { .. } => {}
        }
    }
}

/// Writes words with their style around them.
fn write_text(text: &Formatted, html: &mut String) {
    let style = &text.formatting;
    let tags = [
        ("em", style.font_style == FontStyle::Italic),
        ("strong", style.font_weight == FontWeight::Bold),
        ("sup", style.vertical_align == VerticalAlign::Sup),
        ("sub", style.vertical_align == VerticalAlign::Sub),
    ];
    let around: Vec<&str> = tags.iter().filter(|(_, wanted)| *wanted).map(|(tag, _)| *tag).collect();
    around.iter().for_each(|tag| html.push_str(&format!("<{tag}>")));
    escape(&text.text, html);
    around.iter().rev().for_each(|tag| html.push_str(&format!("</{tag}>")));
}

/// Writes words so that a page shows them as they are.
fn escape(text: &str, html: &mut String) {
    for c in text.chars() {
        match c {
            '&' => html.push_str("&amp;"),
            '<' => html.push_str("&lt;"),
            '>' => html.push_str("&gt;"),
            '"' => html.push_str("&quot;"),
            _ => html.push(c),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::formatted;

    #[test]
    fn a_title_cannot_bring_its_own_html() {
        let bib = "@article{a, title = {Tides <img src=x onerror=alert(1)> & co}, author = {Roe, Anna}, \
                   journal = {J <b>}, year = 2001}";
        let html = &formatted(bib, "apa")[0].1;
        assert!(!html.contains("<img") && !html.contains("<b>") && html.contains("&lt;img"), "{html}");
        assert!(html.contains("<em>"), "the style is kept: {html}");
    }

    #[test]
    fn a_numbered_style_gives_no_number() {
        let bib = "@article{a, title = {Tides}, author = {Roe, Anna}, journal = {J}, year = 2001}";
        let html = &formatted(bib, "ieee")[0].1;
        assert!(!html.contains("[1]") && html.contains("Roe"), "{html}");
    }
}

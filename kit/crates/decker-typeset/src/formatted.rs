//! One entry of a bibliography as a style prints it, for a manager that shows the person what
//! readers will see. It is the library Typst itself uses (hayagriva), without a page.
//!
//! It also answers what a style does with a citation (names or numbers, which brackets), which the
//! writer has to know to print the words around one.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use hayagriva::archive::ArchivedStyle;
use hayagriva::citationberg::taxonomy::Locator;
use hayagriva::citationberg::{
    CitationFormat, FontStyle, FontWeight, LocaleCode, Style, StyleCategory, StyleClass, VerticalAlign,
};
use hayagriva::{
    BibliographyDriver, BibliographyRequest, CitationItem, CitationRequest, ElemChild, ElemChildren, Formatted,
    LocatorPayload, SpecificLocator, TransparentLocator,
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

/// The brackets a bundled style puts around a whole citation, inside which words of the person go: `(see Roe,
/// 2001; also Doe, 1999)`. `None` for a style that puts them around each entry, as that of the IEEE does (the
/// words are then before them: `see [1], also [2]`), that has none (a raised number, a note), or that is not a
/// bundled one.
///
/// ```
/// use decker_typeset::citation_brackets;
///
/// assert_eq!((citation_brackets("apa"), citation_brackets("vancouver")), (Some(('(', ')')), Some(('(', ')'))));
/// assert_eq!((citation_brackets("ieee"), citation_brackets("nature")), (None, None));
/// ```
#[must_use]
pub fn citation_brackets(style: &str) -> Option<(char, char)> {
    let Style::Independent(style) = ArchivedStyle::by_name(style)?.get() else { return None };
    let layout = style.citation.layout;
    if layout.vertical_align == Some(VerticalAlign::Sup) {
        return None;
    }
    // The American Physical Society has a space before its bracket.
    let bracket = |affix: Option<String>| affix?.trim().chars().next();
    let around = (bracket(layout.prefix)?, bracket(layout.suffix)?);
    matches!(around, ('(', ')') | ('[', ']')).then_some(around)
}

/// What a citation of a style can say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Ways {
    /// Whether it names the authors, `(Roe, 2001)`: not a number, nor the mark of a note.
    pub(crate) by_author: bool,
    /// Whether it prints a place in the work, `p. 3`.
    pub(crate) has_locators: bool,
    /// The brackets around a whole citation, as [`citation_brackets`] gives them.
    pub(crate) brackets: Option<(char, char)>,
    /// Whether it prints raised numbers, those of Nature.
    pub(crate) raised: bool,
    /// Whether it writes "Roe & Doe".
    pub(crate) ampersand: bool,
}

/// What the citations of a bundled style can say. A style of the person's own, which only Typst reads,
/// is taken to say all.
pub(crate) fn ways_of(style: &str) -> Ways {
    /// The styles asked already: a document asks for its own at each key.
    static KNOWN: Mutex<BTreeMap<String, Ways>> = Mutex::new(BTreeMap::new());
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(ways) = known.get(style) {
        return *ways;
    }
    let all = Ways { by_author: true, has_locators: true, brackets: None, raised: false, ampersand: false };
    let ways = tried(style).unwrap_or(all);
    known.insert(style.to_string(), ways);
    ways
}

/// Tries a style on an entry with a place in it; `None` when it is not a bundled style.
fn tried(name: &str) -> Option<Ways> {
    let Style::Independent(style) = ArchivedStyle::by_name(name)?.get() else { return None };
    let notes = matches!(style.settings.class, StyleClass::Note);
    let bib = "@book{a, title = {Tides}, author = {Roe, Anna and Doe, Ben}, year = 2001}";
    let entries = hayagriva::io::from_biblatex_str(bib).ok()?;
    let locales = hayagriva::archive::locales();
    // As Typst gives it: something the style only has to put in its place.
    let place = SpecificLocator(Locator::Custom, LocatorPayload::Transparent(TransparentLocator::new(())));
    let mut driver = BibliographyDriver::new();
    let item = CitationItem::with_locator(entries.iter().next()?, Some(place));
    driver.citation(CitationRequest::from_items(vec![item], &style, &locales));
    let request = BibliographyRequest { style: &style, locale: Some(LocaleCode::en_us()), locale_files: &locales };
    let printed = driver.finish(request).citations;
    let has_locators = printed.first().is_some_and(|printed| has_place(&printed.citation));
    let mut words = String::new();
    printed.iter().for_each(|printed| write(&printed.citation, &mut words));
    Some(Ways {
        by_author: !notes && cites_by_author(name)?,
        has_locators,
        brackets: citation_brackets(name),
        raised: style.citation.layout.vertical_align == Some(VerticalAlign::Sup),
        ampersand: words.contains("&amp;"),
    })
}

/// Whether the place in the work is somewhere in what a style made.
fn has_place(children: &ElemChildren) -> bool {
    children.0.iter().any(|child| match child {
        ElemChild::Transparent { .. } => true,
        ElemChild::Elem(elem) => has_place(&elem.children),
        _ => false,
    })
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

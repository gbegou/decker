//! The resolved layout: everything the outputs need, worked out once.
//!
//! A [`Layout`] is what the author chose. Printing it takes a few more steps: "auto"
//! becomes a number, the font becomes the list of fonts to try, a numbering pattern is
//! taken apart, `{title}` in a running head becomes a field, the word for a figure is
//! found in the language. [`resolve`] does all of that, so that the Typst, LaTeX and Word
//! outputs only print what they are given and always agree.

use crate::math_fonts::math_fonts_beside;
use crate::model::{FloatPlace, Heads, IndentFirst, LatexClass, Layout, NameStyle, Numbering};
use crate::numbering::{Numeral, Pattern};
use crate::words::{words, Words};

/// The style of citations when the layout names none: numbers in square brackets.
pub const USUAL_CITATION_STYLE: &str = "ieee";

/// How many levels of headings there are.
pub const HEADING_LEVELS: usize = 6;

/// A layout ready to be printed. Lengths are in points.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedLayout {
    /// The sheet and the block of text on it.
    pub page: ResolvedPage,
    /// The running text.
    pub text: ResolvedText,
    /// The titles of sections.
    pub headings: ResolvedHeadings,
    /// How equations, figures, tables and pages are numbered.
    pub numbering: Numbering,
    /// How the items of numbered lists are labeled.
    pub list_numbering: Pattern,
    /// Captions and the names in them.
    pub captions: ResolvedCaptions,
    /// Whether tables are ruled around every cell.
    pub table_grid: bool,
    /// Where figures and tables with a caption stand, when they do not say.
    pub floats: FloatPlace,
    /// Whether symbols link to their line in the list of symbols.
    pub symbol_links: bool,
    /// The title of the list of symbols.
    pub symbols_title: String,
    /// The head of every page but the first; of those on the right only, printed on both sides.
    pub header: ResolvedHeads,
    /// The head of the pages on the left, printed on both sides.
    pub left_header: ResolvedHeads,
    /// Whether the heads are in italics.
    pub header_italic: bool,
    /// Whether a thin line is under them.
    pub header_rule: bool,
    /// Whether the first page has the running head too.
    pub header_on_first: bool,
    /// The foot of every page.
    pub footer: ResolvedHeads,
    /// Where notes are printed, and their numbers.
    pub notes: ResolvedNotes,
    /// The style citations are printed in: a name Typst knows, or a CSL file.
    pub citation_style: String,
    /// The standard the PDF conforms to; empty for none.
    pub pdf_standard: String,
    /// The LaTeX class of the LaTeX export; its name is empty for none.
    pub latex_class: LatexClass,
    /// The Typst template applied instead of this layout; empty for none.
    pub typst_template: String,
    /// The words of the document's language.
    pub words: &'static Words,
}

/// The sheet and the block of text on it, in points.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedPage {
    /// The width of the sheet.
    pub width: f64,
    /// The height of the sheet.
    pub height: f64,
    /// The margin at the top.
    pub top: f64,
    /// The margin at the bottom.
    pub bottom: f64,
    /// The margin at the left (inside, when two-sided).
    pub left: f64,
    /// The margin at the right (outside, when two-sided).
    pub right: f64,
    /// The number of columns, at least 1.
    pub columns: usize,
    /// The gap between two columns.
    pub gutter: f64,
    /// The width of the block of text, all columns together.
    pub text_width: f64,
    /// The width of one column.
    pub column_width: f64,
    /// Printed on both sides.
    pub two_sided: bool,
    /// The word printed across every page; empty for none.
    pub watermark: String,
    /// The title on a page of its own.
    pub title_page: bool,
    /// A letter, with a subject line in the place of the title block.
    pub letter: bool,
}

/// The running text.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedText {
    /// The fonts to try, in order; empty for the font decker comes with.
    pub fonts: Vec<String>,
    /// The fonts to try for formulas, in order, before the one decker comes with.
    pub math_fonts: Vec<String>,
    /// The size, in points.
    pub size: f64,
    /// The space between two lines, as a multiple of the size.
    pub leading: f64,
    /// Lines end together at the right.
    pub justify: bool,
    /// Words are cut at the end of lines.
    pub hyphenate: bool,
    /// How far the first line of a paragraph is pushed in, in points.
    pub indent: f64,
    /// So is that of the first paragraph after a heading.
    pub indent_first: bool,
    /// The space between two paragraphs, as a multiple of the size.
    pub paragraph_spacing: f64,
    /// Lines are numbered in the margin.
    pub line_numbers: bool,
}

/// The titles of sections.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedHeadings {
    /// The fonts to try, in order; empty for those of the text.
    pub fonts: Vec<String>,
    /// The size of the headings of each level, from level 1, in points.
    pub sizes: [f64; HEADING_LEVELS],
    /// Headings are bold.
    pub bold: bool,
    /// The space above a heading, in points.
    pub above: f64,
    /// The space below a heading, in points.
    pub below: f64,
    /// How headings are numbered; `None` when they are not.
    pub numbering: Option<Pattern>,
    /// How those of the appendices are: `A.1`, with a dot at the end when the others have one.
    pub appendices: Pattern,
    /// Each heading prints the number of its own level only (see [`Pattern::own`]); not in the
    /// appendices, where `1` alone would say nothing.
    pub own_number_only: bool,
    /// The words between a heading and the figure soon after it stay on the page of both.
    pub keep_figure: bool,
    /// Headings of level 1 are chapters.
    pub chapters: bool,
}

/// Captions and the names in them.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedCaptions {
    /// The caption of a table is above it.
    pub table_above: bool,
    /// What a figure is called: the layout's word, or the language's.
    pub figure: String,
    /// What a table is called.
    pub table: String,
    /// How the name and the number are printed.
    pub name_style: NameStyle,
    /// The size of the captions of pictures side by side, as a share of that of the text.
    pub panel_size: f64,
}

/// A piece of a running head.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeadPiece {
    /// Words printed as they are.
    Words(String),
    /// The title of the document.
    Title,
    /// The names of its authors; nothing when they are hidden for a blind review.
    Authors,
    /// The date of the document, as it is written there.
    Date,
    /// The title of the heading of a level that the page is in.
    Heading {
        /// The level, from 1.
        level: u8,
        /// Whether its number is printed before it.
        numbered: bool,
    },
    /// The number of the page.
    Page,
    /// The number of pages.
    Pages,
}

/// What is printed at the head or the foot of a page, each of its three places taken
/// apart into pieces.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ResolvedHeads {
    /// The pieces at the left; none when nothing is printed there.
    pub left: Vec<HeadPiece>,
    /// The pieces in the center.
    pub center: Vec<HeadPiece>,
    /// The pieces at the right.
    pub right: Vec<HeadPiece>,
}

impl ResolvedHeads {
    /// Whether nothing is printed.
    pub fn is_empty(&self) -> bool {
        self.left.is_empty() && self.center.is_empty() && self.right.is_empty()
    }

    /// The same for a page on the left of the open book: what is at the outer edge stays there.
    #[must_use]
    pub fn mirrored(&self) -> ResolvedHeads {
        ResolvedHeads { left: self.right.clone(), center: self.center.clone(), right: self.left.clone() }
    }
}

/// Where notes are printed, and how they are numbered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedNotes {
    /// Printed together at the end instead of at the foot of pages.
    pub endnotes: bool,
    /// How they are numbered.
    pub numeral: Numeral,
}

/// The fields a running head may hold but those for headings, as they are written and what they
/// stand for.
const FIELDS: [(&str, HeadPiece); 5] = [
    ("title", HeadPiece::Title),
    ("authors", HeadPiece::Authors),
    ("date", HeadPiece::Date),
    ("page", HeadPiece::Page),
    ("pages", HeadPiece::Pages),
];

/// The fields that print the title of a heading, by level.
const HEADING_FIELDS: [&str; 3] = ["chapter", "section", "subsection"];

/// The names of all the fields of running heads, to tell a person which there are.
pub fn head_fields() -> Vec<String> {
    let others = FIELDS.iter().map(|(name, _)| String::from(*name));
    others.chain(HEADING_FIELDS.iter().flat_map(|name| [name.to_string(), format!("numbered {name}")])).collect()
}

/// What a field stands for, by the name between its braces; `None` for a name nothing has.
fn field(name: &str, chapters: bool) -> Option<HeadPiece> {
    if let Some((_, piece)) = FIELDS.iter().find(|(known, _)| *known == name) {
        return Some(piece.clone());
    }
    let title = name.strip_prefix("numbered ");
    let rank = HEADING_FIELDS.iter().position(|known| *known == title.unwrap_or(name))?;
    // Without chapters, the sections are the headings of level 1, and `{chapter}` prints them too.
    let level = if chapters { rank + 1 } else { rank.max(1) };
    Some(HeadPiece::Heading { level: u8::try_from(level).unwrap_or(1), numbered: title.is_some() })
}

/// Takes the text of a running head apart: its fields, and the words between them. What is
/// between braces and is no field is words, and goes in `unknown` too.
fn pieces(text: &str, chapters: bool, unknown: &mut Vec<String>) -> Vec<HeadPiece> {
    let mut pieces = Vec::new();
    let (mut words, mut rest) = (String::new(), text);
    while let Some((before, after)) = rest.split_once('{') {
        words.push_str(before);
        let Some((name, next)) = after.split_once('}') else {
            words.push('{');
            rest = after;
            continue;
        };
        if let Some(piece) = field(name, chapters) {
            if !words.is_empty() {
                pieces.push(HeadPiece::Words(std::mem::take(&mut words)));
            }
            pieces.push(piece);
            rest = next;
        } else {
            // Another field may start before the brace that closes this one.
            words.push('{');
            rest = after;
            if !name.contains('{') {
                unknown.push(name.to_string());
            }
        }
    }
    words.push_str(rest);
    if !words.is_empty() {
        pieces.push(HeadPiece::Words(words));
    }
    pieces
}

/// Takes the three places of a head apart.
fn heads(heads: &Heads, chapters: bool) -> ResolvedHeads {
    let place = |text: &str| pieces(text, chapters, &mut Vec::new());
    ResolvedHeads { left: place(&heads.left), center: place(&heads.center), right: place(&heads.right) }
}

/// What the heads and feet of a layout have between braces that is no field: `{autor}`.
///
/// ```
/// use decker_layout::{unknown_head_fields, Layout};
///
/// let mut layout = Layout::default();
/// layout.running.header.left = "{title}, {autor}".into();
/// assert_eq!(unknown_head_fields(&layout), ["autor"]);
/// ```
pub fn unknown_head_fields(layout: &Layout) -> Vec<String> {
    let running = &layout.running;
    let mut unknown = Vec::new();
    for heads in [&running.header, &running.left_header, &running.footer] {
        for text in [&heads.left, &heads.center, &heads.right] {
            pieces(text, false, &mut unknown);
        }
    }
    unknown
}

/// A font and the fonts tried after it; empty when no font is named.
fn fonts(font: &str, fallback: &[String]) -> Vec<String> {
    if font.is_empty() {
        return Vec::new();
    }
    let mut fonts = vec![font.to_string()];
    fonts.extend(fallback.iter().cloned());
    fonts
}

/// The layout's own word when it has one, the language's otherwise.
fn name(own: &str, of_language: &str) -> String {
    if own.is_empty() { of_language } else { own }.to_string()
}

/// Works out a layout for printing, for a document in a language (`en`, `fr-CA`).
///
/// ```
/// use decker_layout::{resolve, Layout};
///
/// let resolved = resolve(&Layout::default(), "fr");
/// assert!((resolved.page.text_width - 453.5).abs() < 0.1, "A4 less two margins of 25 mm, in points");
/// assert_eq!(resolved.text.paragraph_spacing, 1.2);
/// assert_eq!(resolved.captions.table, "Tableau");
/// ```
pub fn resolve(layout: &Layout, language: &str) -> ResolvedLayout {
    let words = words(language);
    let running = &layout.running;
    let chapters = layout.headings.chapters;
    let mut footer = heads(&running.footer, chapters);
    // The page number is in the center of the foot, unless the footer says it itself or has other words there.
    let says_page =
        [&footer.left, &footer.center, &footer.right].into_iter().any(|text| text.contains(&HeadPiece::Page));
    if running.page_numbers && !says_page && footer.center.is_empty() {
        footer.center = vec![HeadPiece::Page];
    }
    let header = heads(&running.header, chapters);
    let left_header =
        if running.left_header.is_empty() { header.mirrored() } else { heads(&running.left_header, chapters) };
    ResolvedLayout {
        page: page(layout),
        text: text(layout, words),
        headings: headings(layout),
        numbering: layout.numbering.clone(),
        list_numbering: Pattern::parse(&layout.lists.numbering),
        captions: ResolvedCaptions {
            table_above: layout.captions.table_above,
            figure: name(&layout.captions.figure_name, &words.figure),
            table: name(&layout.captions.table_name, &words.table),
            name_style: layout.captions.name_style,
            panel_size: layout.captions.panel_size,
        },
        table_grid: layout.tables.grid,
        floats: match (layout.figures.top, layout.figures.bottom) {
            (true, true) => FloatPlace::Nearest,
            (true, false) => FloatPlace::Top,
            (false, true) => FloatPlace::Bottom,
            (false, false) => FloatPlace::Here,
        },
        symbol_links: layout.symbols.links,
        symbols_title: name(&layout.symbols.title, &words.symbols),
        header,
        left_header,
        header_italic: running.header_italic,
        header_rule: running.header_rule,
        header_on_first: running.first_page_header,
        footer,
        notes: ResolvedNotes {
            endnotes: layout.notes.endnotes,
            numeral: layout.notes.numbering.trim().chars().find_map(Numeral::from_char).unwrap_or(Numeral::Arabic),
        },
        citation_style: name(layout.citations.style.trim(), USUAL_CITATION_STYLE),
        pdf_standard: layout.output.pdf_standard.clone(),
        latex_class: layout.output.latex_class.clone(),
        typst_template: layout.output.typst_template.clone(),
        words,
    }
}

impl ResolvedLayout {
    /// Whether a passage in this language has other words than the document: "Table" for "Tableau".
    pub fn has_other_words(&self, language: &str) -> bool {
        !std::ptr::eq(self.words, words(language))
    }

    /// The layout for a passage in another language: the same with the words of that language, the
    /// names that the layout gives to figures and tables too.
    #[must_use]
    pub fn in_language(&self, language: &str) -> ResolvedLayout {
        let mut layout = self.clone();
        if self.has_other_words(language) {
            layout.words = words(language);
            layout.captions.figure.clone_from(&layout.words.figure);
            layout.captions.table.clone_from(&layout.words.table);
        }
        layout
    }
}

/// The sheet and its block of text.
fn page(layout: &Layout) -> ResolvedPage {
    let page = &layout.page;
    let columns = usize::from(page.columns.max(1));
    let text_width = page.width.points() - page.margins.left.points() - page.margins.right.points();
    // A count of columns is small: turning it into a fraction loses nothing.
    #[allow(clippy::cast_precision_loss)]
    let column_width = (text_width - page.gutter.points() * (columns - 1) as f64) / columns as f64;
    ResolvedPage {
        width: page.width.points(),
        height: page.height.points(),
        top: page.margins.top.points(),
        bottom: page.margins.bottom.points(),
        left: page.margins.left.points(),
        right: page.margins.right.points(),
        columns,
        gutter: page.gutter.points(),
        text_width,
        column_width,
        two_sided: page.two_sided,
        watermark: page.watermark.clone(),
        title_page: page.title_page,
        letter: page.letter,
    }
}

/// The running text.
fn text(layout: &Layout, words: &Words) -> ResolvedText {
    let text = &layout.text;
    // Paragraphs that are indented follow each other like lines; the others are set
    // apart.
    let usual = if text.indent.points() > 0.0 { text.leading } else { 1.2 };
    ResolvedText {
        fonts: fonts(&text.font, &text.fallback),
        math_fonts: match text.math_font.trim() {
            "" => math_fonts_beside(&text.font).iter().map(ToString::to_string).collect(),
            chosen => vec![chosen.to_string()],
        },
        size: text.size.points(),
        leading: text.leading,
        justify: text.justify,
        hyphenate: text.hyphenate,
        indent: text.indent.points(),
        indent_first: text.indent.points() > 0.0
            && match text.indent_first {
                IndentFirst::Auto => words.indents_first,
                IndentFirst::Always => true,
                IndentFirst::Never => false,
            },
        paragraph_spacing: text.paragraph_spacing.unwrap_or(usual),
        line_numbers: text.line_numbers,
    }
}

/// The titles of sections.
fn headings(layout: &Layout) -> ResolvedHeadings {
    let headings = &layout.headings;
    let given = headings.sizes.map(|size| size.points());
    // Levels deeper than the sizes given have the last of them.
    let sizes = std::array::from_fn(|level| given[level.min(given.len() - 1)]);
    let numbering = headings.numbered.then(|| Pattern::parse(&headings.numbering));
    let main = numbering.as_ref().filter(|_| !headings.own_number_only);
    ResolvedHeadings {
        appendices: Pattern::of_appendices(main),
        fonts: fonts(&headings.font, &layout.text.fallback),
        sizes,
        bold: headings.bold,
        above: headings.above.points(),
        below: headings.below.points(),
        numbering,
        own_number_only: headings.own_number_only,
        keep_figure: headings.keep_figure,
        chapters: headings.chapters,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bases::newest_base;
    use crate::length::Length;

    #[test]
    fn the_block_of_text_is_what_the_margins_and_the_gutter_leave() {
        let two = resolve(newest_base("Two-column article").unwrap(), "en");
        assert_eq!(two.page.columns, 2);
        let whole = Length::mm(210.0 - 2.0 * 17.0).points();
        assert!((two.page.text_width - whole).abs() < 1e-9);
        assert!((two.page.column_width - (whole - Length::mm(6.0).points()) / 2.0).abs() < 1e-9);
        for base in crate::bases::bases() {
            assert!(resolve(base, "en").page.text_width > 300.0, "{}", base.base);
        }
    }

    #[test]
    fn the_space_between_paragraphs_follows_the_indent_unless_it_is_given() {
        let mut layout = Layout::default();
        assert_eq!(resolve(&layout, "en").text.paragraph_spacing, 1.2);
        layout.text.indent = Length(12.0);
        assert_eq!(resolve(&layout, "en").text.paragraph_spacing, layout.text.leading);
        layout.text.paragraph_spacing = Some(0.8);
        assert_eq!(resolve(&layout, "en").text.paragraph_spacing, 0.8);
    }

    #[test]
    fn running_heads_are_taken_apart_into_fields_and_words() {
        let read = |text: &str, chapters: bool| pieces(text, chapters, &mut Vec::new());
        let words = |words: &str| HeadPiece::Words(words.into());
        assert_eq!(read("{page} / {pages}", false), [HeadPiece::Page, words(" / "), HeadPiece::Pages]);
        assert_eq!(read("Draft of {title}", false), [words("Draft of "), HeadPiece::Title]);
        assert_eq!(read("{autor}, {date} {", false), [words("{autor}, "), HeadPiece::Date, words(" {")]);
        let level = |level, numbered| HeadPiece::Heading { level, numbered };
        assert_eq!(read("{section}{numbered subsection}", false), [level(1, false), level(2, true)]);
        assert_eq!(read("{numbered chapter}{section}", true), [level(1, true), level(2, false)]);
        assert_eq!(read("", false), []);
    }

    #[test]
    fn the_page_number_is_at_the_foot_unless_the_footer_says_otherwise() {
        let plain = resolve(&Layout::default(), "en");
        assert_eq!(plain.footer.center, [HeadPiece::Page]);
        let mut layout = Layout::default();
        layout.running.footer.left = "Midterm".into();
        assert_eq!(resolve(&layout, "en").footer.center, [HeadPiece::Page], "words at the left leave it there");
        layout.running.footer.right = "{page}".into();
        assert!(resolve(&layout, "en").footer.center.is_empty(), "it is printed once");
        let jfm = resolve(newest_base("JFM").unwrap(), "en");
        assert!(jfm.footer.is_empty(), "JFM has its page number at the head");
        assert_eq!(jfm.header.right, [HeadPiece::Page]);
        let report = resolve(newest_base("Technical report").unwrap(), "en");
        assert_eq!(report.footer.center.len(), 3);
    }

    #[test]
    fn names_fonts_and_numberings_are_worked_out() {
        let mut layout = newest_base("JFM").unwrap().clone();
        layout.captions.figure_name = "Fig.".into();
        layout.notes.numbering = "*".into();
        let resolved = resolve(&layout, "de");
        assert_eq!((resolved.captions.figure.as_str(), resolved.captions.table.as_str()), ("Fig.", "Tabelle"));
        assert_eq!(resolved.text.fonts, ["Times New Roman", "TeX Gyre Termes", "Libertinus Serif"]);
        assert!(resolved.headings.fonts.is_empty());
        assert_eq!(
            resolved.headings.numbering.as_ref().map(|pattern| pattern.format(&[2, 1])).as_deref(),
            Some("2.1.")
        );
        assert_eq!(resolved.headings.sizes, [10.0; HEADING_LEVELS]);
        assert_eq!(resolved.notes.numeral, Numeral::Symbol);
        assert_eq!(resolved.citation_style, "annual-reviews-author-date");
        layout.citations.style = " apa ".into();
        assert_eq!(resolve(&layout, "de").citation_style, "apa");
        layout.headings.numbered = false;
        assert_eq!(resolve(&layout, "de").headings.numbering, None);
    }
}

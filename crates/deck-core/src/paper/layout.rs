//! The layout of a written document: everything about its look that is
//! not its content. Typst renders it (`deck_typst::paper::layout`); it is
//! exported to and imported from Typst templates and LaTeX preambles, and
//! may name the LaTeX class the LaTeX export uses as it is (a journal's,
//! an institution's).

use serde::{Deserialize, Serialize};

/// Page margins, in points.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Margins {
    pub top: f64,
    pub bottom: f64,
    pub left: f64,
    pub right: f64,
}

impl Margins {
    pub fn all(v: f64) -> Self {
        Self { top: v, bottom: v, left: v, right: v }
    }
}

/// The LaTeX class a layout stands for: the LaTeX export uses it, and the
/// on-screen look only approximates it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct LatexClass {
    /// `article`, `report`, `jfm`, `elsarticle`…
    pub name: String,
    /// The class options (`12pt`, `twocolumn`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    /// Lines for the preamble, after the class (packages, settings).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub preamble: String,
}

/// A running header or footer: three texts, at the left, the centre and
/// the right of the page. In a text, `{title}` prints the document's
/// title, `{authors}` its authors, `{section}` the title of the current
/// level 1 section, `{page}` the page number and `{pages}` the number of
/// pages.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Running {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub left: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub center: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub right: String,
}

impl Running {
    /// Nothing is printed.
    pub fn is_empty(&self) -> bool {
        self.left.is_empty() && self.center.is_empty() && self.right.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    /// The layout's name (`A4 article`, `JFM`).
    #[serde(default)]
    pub name: String,
    /// The page, in points.
    pub width: f64,
    pub height: f64,
    pub margins: Margins,
    /// One or two columns of text.
    #[serde(default = "one")]
    pub columns: u8,
    /// The gap between two columns, in points.
    #[serde(default = "gutter")]
    pub gutter: f64,
    /// The text font; the engine's serif default when `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    /// The fonts tried, in order, for the characters the text font lacks
    /// (or when it is not installed). Used with a text font only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub font_fallback: Vec<String>,
    /// The text size, in points.
    pub size: f64,
    /// The space between lines, as a multiple of the text size (0.65 is
    /// Typst's default leading).
    #[serde(default = "leading")]
    pub leading: f64,
    #[serde(default = "yes")]
    pub justify: bool,
    /// Words are hyphenated at the end of lines of justified text (as
    /// Typst does by default); never when false.
    #[serde(default = "yes", skip_serializing_if = "Clone::clone")]
    pub hyphenate: bool,
    /// The first line of a paragraph is indented by this many points
    /// (0: paragraphs are spaced instead).
    #[serde(default)]
    pub indent: f64,
    /// The space between two paragraphs, as a multiple of the text size.
    /// `None` is the usual one: 1.2 when paragraphs are not indented, the
    /// space between lines when they are (see
    /// [`Layout::paragraph_spacing`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub par_spacing: Option<f64>,
    /// Headings are numbered (1, 1.1…).
    #[serde(default = "yes")]
    pub heading_numbers: bool,
    /// How headings are numbered when they are, as a Typst numbering
    /// pattern: `1.1`, `1.1.` (a final dot), `I.A.1`, `A.1`.
    #[serde(default = "heading_numbering")]
    pub heading_numbering: String,
    /// The font of the headings; the text font when `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heading_font: Option<String>,
    /// The size of level 1, 2 and 3 headings, in points.
    #[serde(default = "heading_sizes")]
    pub heading_sizes: [f64; 3],
    /// Headings are bold.
    #[serde(default = "yes")]
    pub heading_bold: bool,
    /// The space above and below a heading, in points.
    #[serde(default = "heading_above")]
    pub heading_above: f64,
    #[serde(default = "heading_below")]
    pub heading_below: f64,
    /// Pages are numbered at the foot.
    #[serde(default = "yes")]
    pub page_numbers: bool,
    /// The lines of the text are numbered in the margin, through the
    /// document: what journals ask of manuscripts sent for review.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub line_numbers: bool,
    /// The running header, printed on every page but the first.
    #[serde(default, skip_serializing_if = "Running::is_empty")]
    pub header: Running,
    /// The running footer, on every page. When not empty it replaces the
    /// page number of `page_numbers`: write `{page}` in it.
    #[serde(default, skip_serializing_if = "Running::is_empty")]
    pub footer: Running,
    /// The caption of a table is above it (a figure's is always below).
    #[serde(default = "yes")]
    pub table_caption_above: bool,
    /// What captions and references call a figure ("Fig."); empty for
    /// the word of the document's language ("Figure").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub figure_name: String,
    /// What they call a table; empty for the language's word.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub table_name: String,
    /// Tables are numbered I, II, III… (as IEEE journals do).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub roman_tables: bool,
    /// Equations are numbered within level 1 sections, (2.1), (2.2)…,
    /// instead of (1), (2)… through the document.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub equations_by_section: bool,
    /// Figures and tables are numbered within level 1 sections, Figure 2.1,
    /// Table 2.1…, as theses and reports number them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub figures_by_section: bool,
    /// Level 1 headings are chapters, as in theses, reports and books:
    /// each starts a page, under "Chapter 1".
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub chapters: bool,
    /// The pages before the main matter (the title page, the abstract, the
    /// contents) are numbered i, ii, iii…, and the main matter from 1 again.
    /// It starts at the first level 1 heading that is numbered.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub roman_front_matter: bool,
    /// The notes are endnotes: numbered in the text, printed together
    /// under *Notes* at the end of the document, as some journals and the
    /// humanities have them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub endnotes: bool,
    /// Printed on both sides of the sheet, for binding: the left margin is
    /// the inner one (at the right of even pages), the running heads are
    /// mirrored on even pages, and chapters start on an odd page.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub two_sided: bool,
    /// A word printed faintly across every page (`DRAFT`, `CONFIDENTIAL`);
    /// empty for none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub watermark: String,
    /// The title, the authors and the date on a page of their own, which
    /// has no number; the abstract follows on the next page, page 1.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub title_page: bool,
    /// Tables ruled around every cell, as many reports and forms have them,
    /// rather than with a rule above, below and under the header only.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub table_grid: bool,
    /// Equation numbers at the left of the column, as some journals and
    /// fields have them, rather than at the right.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub equation_numbers_left: bool,
    /// How numbered lists are numbered, as a Typst numbering pattern whose
    /// symbols are those of the levels: `1.` (every level), `1.a.i.`,
    /// `1)a)i)`, `(1)(a)(i)`.
    #[serde(default = "list_numbering", skip_serializing_if = "is_default_list_numbering")]
    pub list_numbering: String,
    /// How footnotes are numbered, as a Typst numbering symbol: `1` (the
    /// default), `*` (*, †, ‡…), `a`, `A`, `i`, `I`.
    #[serde(default = "footnote_numbering", skip_serializing_if = "is_default_footnote_numbering")]
    pub footnote_numbering: String,
    /// The standard the PDF conforms to, as Typst names them: `a-2b` (for
    /// archives: PDF/A), `ua-1` (accessible: PDF/UA); empty for none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub pdf_standard: String,
    /// The LaTeX class it stands for, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latex_class: Option<LatexClass>,
    /// A Typst template of the document's `typst/` folder to apply as it
    /// is (`template.typ`, whose `template` function wraps the document),
    /// instead of the settings above, for display, PDF and the Typst
    /// project; the settings stay those of the LaTeX and Word exports.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub typst_template: Option<String>,
}

fn one() -> u8 {
    1
}
fn gutter() -> f64 {
    18.0
}
fn leading() -> f64 {
    0.65
}
fn yes() -> bool {
    true
}
fn heading_sizes() -> [f64; 3] {
    [14.0, 12.0, 11.0]
}
fn footnote_numbering() -> String {
    "1".into()
}
// serde hands the field itself.
#[allow(clippy::ptr_arg)]
fn is_default_footnote_numbering(symbol: &String) -> bool {
    matches!(symbol.trim(), "1" | "")
}
fn list_numbering() -> String {
    "1.".into()
}
// serde hands the field itself.
#[allow(clippy::ptr_arg)]
fn is_default_list_numbering(pattern: &String) -> bool {
    pattern.trim() == "1."
}
fn heading_numbering() -> String {
    "1.1".into()
}
fn heading_above() -> f64 {
    18.0
}
fn heading_below() -> f64 {
    9.0
}

impl Default for Layout {
    /// A4, 25 mm margins, 11 pt, one column.
    fn default() -> Self {
        Self {
            name: "A4 article".into(),
            width: 595.28,
            height: 841.89,
            margins: Margins::all(70.87),
            columns: 1,
            gutter: gutter(),
            font: None,
            font_fallback: Vec::new(),
            size: 11.0,
            leading: leading(),
            justify: true,
            indent: 0.0,
            par_spacing: None,
            heading_numbers: true,
            heading_numbering: heading_numbering(),
            heading_font: None,
            heading_sizes: heading_sizes(),
            heading_bold: true,
            heading_above: heading_above(),
            heading_below: heading_below(),
            page_numbers: true,
            line_numbers: false,
            header: Running::default(),
            footer: Running::default(),
            table_caption_above: true,
            figure_name: String::new(),
            table_name: String::new(),
            roman_tables: false,
            equations_by_section: false,
            figures_by_section: false,
            chapters: false,
            latex_class: None,
            typst_template: None,
            roman_front_matter: false,
            endnotes: false,
            two_sided: false,
            watermark: String::new(),
            title_page: false,
            table_grid: false,
            equation_numbers_left: false,
            list_numbering: list_numbering(),
            footnote_numbering: footnote_numbering(),
            hyphenate: true,
            pdf_standard: String::new(),
        }
    }
}

/// A number in capital Roman numerals: 4 is IV (0 is written as it is).
pub fn roman(n: usize) -> String {
    if n == 0 || n >= 4000 {
        return n.to_string();
    }
    let mut n = n;
    let mut out = String::new();
    for (value, letters) in [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ] {
        while n >= value {
            out.push_str(letters);
            n -= value;
        }
    }
    out
}

impl Layout {
    /// The parts of the label of a numbered list's items: what comes
    /// before the numeral, each level's numeral (`1`, `a`, `A`, `i`, `I`;
    /// the last one for deeper levels) and what comes after, as Typst
    /// labels nested lists (`(1)(a)` labels a second level `(a)`).
    pub fn list_label_parts(&self) -> (String, Vec<char>, String) {
        let pattern = self.list_numbering.trim();
        let is_symbol = |c: char| matches!(c, '1' | 'a' | 'A' | 'i' | 'I');
        let symbols: Vec<char> = pattern.chars().filter(|c| is_symbol(*c)).collect();
        if symbols.is_empty() {
            return (String::new(), vec!['1'], ".".into());
        }
        let first = pattern.find(is_symbol).unwrap_or(0);
        let last = pattern.rfind(is_symbol).unwrap_or(0);
        (pattern[..first].to_string(), symbols, pattern[last + 1..].to_string())
    }

    /// The numbering pattern of these parts (see [`Layout::list_label_parts`]).
    pub fn list_pattern(prefix: &str, symbols: &[char], suffix: &str) -> String {
        match symbols {
            [] => "1.".into(),
            [one, rest @ ..] if rest.iter().all(|s| s == one) => format!("{prefix}{one}{suffix}"),
            _ => symbols.iter().map(|s| format!("{prefix}{s}{suffix}")).collect(),
        }
    }

    /// The space between two paragraphs, as a multiple of the text size:
    /// `par_spacing`, or the usual one for the indent.
    pub fn paragraph_spacing(&self) -> f64 {
        self.par_spacing.unwrap_or(if self.indent > 0.0 { self.leading } else { 1.2 })
    }

    /// The width of the text block (of all the columns), in points.
    pub fn text_width(&self) -> f64 {
        self.width - self.margins.left - self.margins.right
    }
}

/// The layouts offered for a new document; the first is the default.
pub fn presets() -> Vec<Layout> {
    let a4 = Layout::default();
    let letter = Layout {
        name: "US Letter article".into(),
        width: 612.0,
        height: 792.0,
        margins: Margins::all(72.0),
        ..a4.clone()
    };
    let two_columns = Layout {
        name: "Two-column article".into(),
        margins: Margins { top: 56.69, bottom: 62.36, left: 48.19, right: 48.19 },
        columns: 2,
        gutter: 17.01,
        size: 10.0,
        leading: 0.55,
        indent: 10.0,
        heading_sizes: [11.0, 10.0, 10.0],
        heading_above: 14.0,
        heading_below: 7.0,
        ..a4.clone()
    };
    // Wide margins, headings in the sans-serif font bundled with decker,
    // the title and the section at the head of the pages.
    let report = Layout {
        name: "Technical report".into(),
        margins: Margins::all(85.04),
        heading_font: Some("DejaVu Sans".into()),
        heading_sizes: [15.0, 12.5, 11.0],
        heading_above: 22.0,
        heading_below: 11.0,
        header: Running { left: "{title}".into(), center: String::new(), right: "{section}".into() },
        footer: Running { left: String::new(), center: "{page} / {pages}".into(), right: String::new() },
        ..a4.clone()
    };
    // The Journal of Fluid Mechanics: a 174 mm by 247 mm page, a text
    // block 32 picas wide in a Times-like font, sections numbered with a
    // final dot and equations within them, the page number at the head.
    let jfm = Layout {
        name: "JFM".into(),
        width: 493.23,
        height: 700.16,
        margins: Margins { top: 62.0, bottom: 56.0, left: 54.61, right: 54.61 },
        font: Some("Times New Roman".into()),
        font_fallback: vec!["TeX Gyre Termes".into(), "Libertinus Serif".into()],
        size: 10.0,
        leading: 0.6,
        indent: 10.0,
        heading_numbering: "1.1.".into(),
        heading_sizes: [10.0, 10.0, 10.0],
        heading_above: 14.0,
        heading_below: 7.0,
        page_numbers: false,
        header: Running { left: String::new(), center: "{title}".into(), right: "{page}".into() },
        equations_by_section: true,
        latex_class: Some(LatexClass { name: "jfm".into(), options: Vec::new(), preamble: String::new() }),
        ..a4.clone()
    };
    // The classes of other publishers, as their templates set them: the
    // page is approximate, the LaTeX export is the class's own.
    let class = |name: &str, options: &[&str]| {
        Some(LatexClass {
            name: name.into(),
            options: options.iter().map(|o| o.to_string()).collect(),
            preamble: String::new(),
        })
    };
    let journal = Layout {
        size: 10.0,
        leading: 0.526,
        indent: 10.0,
        heading_sizes: [12.0, 10.0, 10.0],
        heading_above: 18.0,
        heading_below: 9.0,
        ..a4.clone()
    };
    let elsevier = Layout {
        name: "Elsevier article".into(),
        margins: Margins { top: 113.45, bottom: 138.66, left: 103.37, right: 103.37 },
        size: 12.0,
        leading: 0.534,
        indent: 12.0,
        heading_sizes: [12.0, 12.0, 12.0],
        latex_class: class("elsarticle", &["preprint", "12pt"]),
        ..journal.clone()
    };
    let ieee = Layout {
        name: "IEEE journal".into(),
        width: 612.0,
        height: 792.0,
        margins: Margins { top: 54.0, bottom: 72.0, left: 45.0, right: 45.0 },
        columns: 2,
        gutter: 11.96,
        font: Some("Times New Roman".into()),
        font_fallback: vec!["TeX Gyre Termes".into(), "Libertinus Serif".into()],
        heading_sizes: [10.0, 10.0, 10.0],
        latex_class: class("IEEEtran", &["journal"]),
        ..journal.clone()
    };
    let revtex = Layout {
        name: "APS (REVTeX)".into(),
        width: 612.0,
        height: 792.0,
        margins: Margins { top: 72.0, bottom: 72.0, left: 54.0, right: 54.0 },
        columns: 2,
        gutter: 18.0,
        heading_sizes: [10.0, 10.0, 10.0],
        latex_class: class("revtex4-2", &["aps", "reprint"]),
        ..journal.clone()
    };
    let lncs = Layout {
        name: "Springer LNCS".into(),
        margins: Margins { top: 132.66, bottom: 162.14, left: 124.72, right: 124.72 },
        latex_class: class("llncs", &[]),
        ..journal
    };
    vec![a4, letter, two_columns, report, jfm, elsevier, ieee, revtex, lncs]
}

#[cfg(test)]
mod tests {
    #[test]
    fn numbers_in_roman_numerals() {
        let all: Vec<String> = [1, 4, 9, 14, 40, 1994].into_iter().map(super::roman).collect();
        assert_eq!(all, ["I", "IV", "IX", "XIV", "XL", "MCMXCIV"]);
    }

    use super::*;

    #[test]
    fn presets_are_named_and_the_first_is_the_default() {
        let all = presets();
        assert_eq!(all[0], Layout::default());
        let names: Vec<&str> = all.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "A4 article",
                "US Letter article",
                "Two-column article",
                "Technical report",
                "JFM",
                "Elsevier article",
                "IEEE journal",
                "APS (REVTeX)",
                "Springer LNCS"
            ]
        );
        let classes: Vec<&str> = all.iter().filter_map(|l| l.latex_class.as_ref()).map(|c| c.name.as_str()).collect();
        assert_eq!(classes, ["jfm", "elsarticle", "IEEEtran", "revtex4-2", "llncs"]);
        for l in &all {
            assert!(l.text_width() > 300.0, "{}", l.name);
        }
    }

    #[test]
    fn a_layout_saved_before_the_new_fields_still_reads() {
        let old = r#"{"name":"Old","width":595.28,"height":841.89,
            "margins":{"top":70.0,"bottom":70.0,"left":60.0,"right":60.0},"size":10.0}"#;
        let l: Layout = serde_json::from_str(old).unwrap();
        let expected = Layout {
            name: "Old".into(),
            margins: Margins { top: 70.0, bottom: 70.0, left: 60.0, right: 60.0 },
            size: 10.0,
            ..Layout::default()
        };
        assert_eq!(l, expected);
        // And what is written reads back the same.
        for l in presets() {
            let json = serde_json::to_string(&l).unwrap();
            assert_eq!(serde_json::from_str::<Layout>(&json).unwrap(), l);
        }
    }

    #[test]
    fn the_paragraph_spacing_follows_the_indent() {
        let mut l = Layout::default();
        assert_eq!(l.paragraph_spacing(), 1.2);
        l.indent = 12.0;
        assert_eq!(l.paragraph_spacing(), l.leading);
        l.par_spacing = Some(0.8);
        assert_eq!(l.paragraph_spacing(), 0.8);
    }
}

//! The layout: every option of how a document looks, in groups.
//!
//! Each group is a structure with a default value, so that an option is added in one
//! place: its field, documented, and its default. `serde` then reads and writes it; the
//! outputs find it in the resolved layout (`resolve.rs`).
//!
//! The defaults here are those of the base layout "A4 article". The other bases
//! (`bases.rs`) are files that say what they change.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::length::Length;
use crate::unread::Unread;

/// The name of the base layout the defaults of this file describe.
pub const DEFAULT_BASE: &str = "A4 article";

/// How a document looks on the page.
///
/// `#[serde(default)]` lets a file leave out any group or option, which then takes its
/// default; `deny_unknown_fields` refuses a misspelled name rather than ignoring it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Layout {
    /// The name of the base layout this one started from (`A4 article`, `JFM`). A file
    /// stores only what differs from it.
    pub base: String,
    /// The version of that base. A base that changes gets a new version and the old one
    /// is kept, so that a document made with it does not change by itself.
    pub base_version: u32,
    /// The sheet, its margins, its columns.
    pub page: Page,
    /// The font and the paragraphs of the running text.
    pub text: TextOptions,
    /// The titles of sections.
    pub headings: Headings,
    /// How equations, figures, tables and pages are numbered.
    pub numbering: Numbering,
    /// The signs and numbers of lists.
    pub lists: Lists,
    /// Captions of figures and tables.
    pub captions: Captions,
    /// The rules of tables.
    pub tables: Tables,
    /// Where figures and tables stand.
    pub figures: Figures,
    /// The symbols of the notations.
    pub symbols: Symbols,
    /// What is printed at the head and the foot of pages.
    pub running: Running,
    /// Footnotes and endnotes.
    pub notes: Notes,
    /// Citations and the list of entries cited.
    pub citations: Citations,
    /// What concerns one output only: the PDF, LaTeX, a Typst template.
    pub output: Output,
    /// The options decker does not know: see [`crate::unread`].
    #[serde(skip_serializing_if = "Unread::is_empty")]
    #[ts(as = "Option<Unread>", optional)]
    pub unread: Unread,
}

impl Default for Layout {
    /// The base "A4 article": A4, 25 mm margins, 11 pt, one column.
    fn default() -> Layout {
        Layout {
            base: DEFAULT_BASE.to_string(),
            base_version: 1,
            page: Page::default(),
            text: TextOptions::default(),
            headings: Headings::default(),
            numbering: Numbering::default(),
            lists: Lists::default(),
            captions: Captions::default(),
            tables: Tables::default(),
            figures: Figures::default(),
            symbols: Symbols::default(),
            running: Running::default(),
            notes: Notes::default(),
            citations: Citations::default(),
            output: Output::default(),
            unread: Unread::new(),
        }
    }
}

/// The margins of a page.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Margins {
    /// At the top.
    pub top: Length,
    /// At the bottom.
    pub bottom: Length,
    /// At the left; the inner margin when the document is printed on both sides.
    pub left: Length,
    /// At the right; the outer margin when the document is printed on both sides.
    pub right: Length,
}

impl Margins {
    /// The same margin on the four sides.
    pub fn all(margin: Length) -> Margins {
        Margins { top: margin, bottom: margin, left: margin, right: margin }
    }
}

impl Default for Margins {
    /// 25 mm all around.
    fn default() -> Margins {
        Margins::all(Length::mm(25.0))
    }
}

/// The sheet, its margins, its columns.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Page {
    /// The width of the sheet.
    pub width: Length,
    /// The height of the sheet.
    pub height: Length,
    /// The blank left on the four sides of the block of text.
    pub margins: Margins,
    /// The number of columns of text.
    pub columns: u8,
    /// The gap between two columns.
    pub gutter: Length,
    /// Printed on both sides of the sheet, for binding: the left margin is the inner one,
    /// the running heads are mirrored on even pages, and chapters start on an odd page.
    pub two_sided: bool,
    /// A word printed faintly across every page (`DRAFT`); empty for none.
    pub watermark: String,
    /// The title, the authors and the date on a page of their own, which has no number.
    pub title_page: bool,
    /// The document is a letter: its title is the subject line, under the sender, the recipient and the date, which are
    /// paragraphs in styles of these names. Its other details (authors, abstract…) are not printed.
    pub letter: bool,
}

impl Default for Page {
    /// A4 with 25 mm margins, one column.
    fn default() -> Page {
        Page {
            width: Length::mm(210.0),
            height: Length::mm(297.0),
            margins: Margins::default(),
            columns: 1,
            gutter: Length(18.0),
            two_sided: false,
            watermark: String::new(),
            title_page: false,
            letter: false,
        }
    }
}

/// Whether the first paragraph after a heading has the indent of the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum IndentFirst {
    /// As books in the language of the document do: yes in French and in Spanish, no elsewhere.
    #[default]
    Auto,
    /// Yes, whatever the language.
    Always,
    /// No, whatever the language.
    Never,
}

/// The font and the paragraphs of the running text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct TextOptions {
    /// The font of the text; empty for the serif font decker comes with.
    pub font: String,
    /// The fonts tried, in order, for the characters the font lacks, or when it is not
    /// installed.
    pub fallback: Vec<String>,
    /// The font of formulas; empty for the one that goes with the font of the text.
    pub math_font: String,
    /// The size of the text.
    pub size: Length,
    /// The space between two lines, as a multiple of the size of the text.
    pub leading: f64,
    /// Lines are stretched to end together at the right.
    pub justify: bool,
    /// Words are cut at the end of lines.
    pub hyphenate: bool,
    /// How far the first line of a paragraph is pushed in; zero for paragraphs set apart
    /// by a space instead.
    pub indent: Length,
    /// Whether the first paragraph after a heading is pushed in too.
    pub indent_first: IndentFirst,
    /// The space between two paragraphs, as a multiple of the size of the text. `None`,
    /// written `"auto"`, is the usual one: 1.2 when paragraphs are not indented, the
    /// space between lines when they are.
    #[serde(with = "auto")]
    #[ts(type = "number | \"auto\"")]
    #[schemars(schema_with = "auto::schema")]
    pub paragraph_spacing: Option<f64>,
    /// The lines are numbered in the margin, as journals ask of manuscripts sent for
    /// review.
    pub line_numbers: bool,
}

impl Default for TextOptions {
    /// 11 pt, justified, paragraphs set apart by a space.
    fn default() -> TextOptions {
        TextOptions {
            font: String::new(),
            fallback: Vec::new(),
            math_font: String::new(),
            size: Length(11.0),
            leading: 0.65,
            justify: true,
            hyphenate: true,
            indent: Length(0.0),
            indent_first: IndentFirst::Auto,
            paragraph_spacing: None,
            line_numbers: false,
        }
    }
}

/// The titles of sections.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Headings {
    /// The font of the headings; empty for the font of the text.
    pub font: String,
    /// The sizes of headings of level 1, 2 and 3; deeper ones have the last.
    pub sizes: [Length; 3],
    /// Headings are bold.
    pub bold: bool,
    /// The space above a heading.
    pub above: Length,
    /// The space below a heading.
    pub below: Length,
    /// Headings are numbered.
    pub numbered: bool,
    /// How they are numbered, as a pattern of the numerals of each level: `1.1`, `1.1.`
    /// (with a last full stop), `I.A.1`, `A.1`. A letter counts only when it stands alone, so words can be
    /// there too: `Exercise 1`.
    pub numbering: String,
    /// Each heading prints the number of its own level only: `A.` over the first part of section
    /// II, as IEEE and the American Physical Society do. References still say `II.A`.
    pub own_number_only: bool,
    /// A heading, the few words after it and the figure or the table that follows them are on one page.
    pub keep_figure: bool,
    /// Headings of level 1 are chapters, as in theses and books: each starts a page,
    /// under "Chapter 1".
    pub chapters: bool,
}

impl Default for Headings {
    /// Bold, numbered 1, 1.1, 1.1.1.
    fn default() -> Headings {
        Headings {
            font: String::new(),
            sizes: [Length(14.0), Length(12.0), Length(11.0)],
            bold: true,
            above: Length(18.0),
            below: Length(9.0),
            numbered: true,
            numbering: String::from("1.1"),
            own_number_only: false,
            keep_figure: false,
            chapters: false,
        }
    }
}

/// How equations, figures, tables and pages are numbered.
///
/// `#[derive(Default)]` gives every field its own default: `false` for a boolean.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Numbering {
    /// Equations are numbered within sections of level 1, (2.1), (2.2)…, instead of
    /// through the document.
    pub equations_by_section: bool,
    /// Figures and tables are numbered within sections of level 1, Figure 2.1…
    pub figures_by_section: bool,
    /// Tables are numbered I, II, III…, under captions that say TABLE I, as the journals that
    /// number them so print them. References in the text say Table I.
    pub roman_tables: bool,
    /// The numbers of equations are at the left instead of the right.
    pub equations_left: bool,
    /// The pages before the first numbered section are numbered i, ii, iii…, and the rest
    /// from 1 again.
    pub roman_front_matter: bool,
}

/// How lists look.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Lists {
    /// How numbered lists are numbered, as a pattern of the numerals of each level: `1.`
    /// (every level), `1.a.i.`, `(1)(a)(i)`.
    pub numbering: String,
}

impl Default for Lists {
    /// 1., 2., 3. at every level.
    fn default() -> Lists {
        Lists { numbering: String::from("1.") }
    }
}

/// Captions of figures and tables.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Captions {
    /// The caption of a table is above it. (That of a figure is always below.)
    pub table_above: bool,
    /// What captions and references call a figure (`Fig.`); empty for the word of the
    /// document's language.
    pub figure_name: String,
    /// What they call a table; empty for the word of the language.
    pub table_name: String,
    /// How the name and the number at the start of a caption are printed.
    pub name_style: NameStyle,
    /// The size of the captions of pictures side by side, `(a)`, as a share of the size of the text.
    pub panel_size: f64,
}

/// How `Figure 2.1` is printed at the start of a caption.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum NameStyle {
    /// As the rest of the caption.
    #[default]
    Plain,
    /// In bold.
    Bold,
    /// In small capitals, as LaTeX prints it in French. Only some fonts have them.
    SmallCaps,
}

impl Default for Captions {
    /// Captions above tables, the words of the language.
    fn default() -> Captions {
        Captions {
            table_above: true,
            figure_name: String::new(),
            table_name: String::new(),
            name_style: NameStyle::Plain,
            panel_size: 1.0,
        }
    }
}

/// Citations and the list of entries cited.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Citations {
    /// The style they are printed in: a name Typst knows (`ieee`, `apa`,
    /// `chicago-author-date`…) or a CSL file of the document's folder (`journal.csl`).
    /// Empty for decker's usual style, numbers in square brackets.
    pub style: String,
}

/// How tables look.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Tables {
    /// Ruled around every cell, rather than above, below and under the header only.
    pub grid: bool,
}

/// Where figures and tables stand.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Figures {
    /// Those with a caption move to the top of a page or of a column, as LaTeX and most journals
    /// print them, and the text fills the place they left. Otherwise they stand where they are
    /// written.
    pub top: bool,
    /// They move to the foot of a page or of a column. With `top` too, to the nearest of the two.
    pub bottom: bool,
}

/// Where a figure or a table stands on the pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum FloatPlace {
    /// Where it is written.
    #[default]
    Here,
    /// At the top of a page or of a column. The text fills the place it left.
    Top,
    /// At the foot of one.
    Bottom,
    /// At the top or at the foot, the nearest that has the room.
    Nearest,
    /// On a page of its own, while the text goes on before and after.
    Page,
}

impl FloatPlace {
    /// All of them, in the order a person chooses from.
    pub const ALL: [FloatPlace; 5] =
        [FloatPlace::Here, FloatPlace::Top, FloatPlace::Bottom, FloatPlace::Nearest, FloatPlace::Page];

    /// Its name in the file of a document: `place="top"`.
    pub fn word(self) -> &'static str {
        match self {
            FloatPlace::Here => "here",
            FloatPlace::Top => "top",
            FloatPlace::Bottom => "bottom",
            FloatPlace::Nearest => "nearest",
            FloatPlace::Page => "page",
        }
    }

    /// The one that has this name, if there is one.
    pub fn of_word(word: &str) -> Option<FloatPlace> {
        FloatPlace::ALL.into_iter().find(|place| place.word() == word)
    }

    /// Whether it may stand at the top of a page, over the text that is written before it.
    pub fn may_be_at_top(self) -> bool {
        matches!(self, FloatPlace::Top | FloatPlace::Nearest)
    }
}

/// The symbols of the notations.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Symbols {
    /// In a document that prints its list of symbols, each symbol of a formula is a link to its line
    /// there, and each line says the page where the symbol is first used.
    pub links: bool,
    /// The order of the list of symbols, and of the list of acronyms.
    pub order: ListOrder,
    /// The title of the list of symbols; empty for "List of Symbols" in the language of the document.
    pub title: String,
}

/// The order of the entries in a list of symbols or of acronyms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum ListOrder {
    /// As the notations window lists them, where a person moves them up and down.
    #[default]
    Listed,
    /// By the letters of the symbols, Latin then Greek.
    Alphabetical,
    /// As the text first uses them; those it does not use come last.
    FirstUse,
}

/// What is printed at the head or at the foot of a page: three texts, at the left, the
/// center and the right.
///
/// In a text, `{title}` prints the title of the document, `{authors}` its authors, `{date}` its
/// date, `{page}` the number of the page and `{pages}` the number of pages. `{chapter}`,
/// `{section}` and `{subsection}` print the title of the one the page is in, and
/// `{numbered chapter}` (`section`, `subsection`) its number too: "Chapter 2. The tides". A
/// heading of level 1 is a chapter where the layout has chapters, a section elsewhere.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Heads {
    /// The text at the left; empty for none.
    pub left: String,
    /// The text in the center; empty for none.
    pub center: String,
    /// The text at the right; empty for none.
    pub right: String,
}

impl Heads {
    /// Whether nothing is printed.
    pub fn is_empty(&self) -> bool {
        self.left.is_empty() && self.center.is_empty() && self.right.is_empty()
    }
}

/// What is printed at the head and the foot of pages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Running {
    /// The head of every page but the first, and those where a chapter starts.
    pub header: Heads,
    /// The head of the pages on the left, printed on both sides of the sheet. Empty: the same as
    /// the others, left and right changed over.
    pub left_header: Heads,
    /// The head is printed in italics.
    pub header_italic: bool,
    /// A thin line is printed under the head.
    pub header_rule: bool,
    /// The header is printed on the first page too.
    pub first_page_header: bool,
    /// The foot of every page. A text in the center takes the place of the page number of `page_numbers`: write
    /// `{page}` in it, or anywhere else in the footer to have the number there.
    pub footer: Heads,
    /// Pages are numbered, in the center of the foot unless the footer says otherwise.
    pub page_numbers: bool,
}

impl Default for Running {
    /// The page number at the foot, nothing else.
    fn default() -> Running {
        Running {
            header: Heads::default(),
            left_header: Heads::default(),
            header_italic: false,
            header_rule: false,
            first_page_header: false,
            footer: Heads::default(),
            page_numbers: true,
        }
    }
}

/// Footnotes and endnotes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Notes {
    /// The notes are printed together at the end of the document instead of at the foot
    /// of pages.
    pub endnotes: bool,
    /// How notes are numbered: `1`, `*` (*, †, ‡…), `a`, `A`, `i`, `I`.
    pub numbering: String,
}

impl Default for Notes {
    /// Footnotes numbered 1, 2, 3.
    fn default() -> Notes {
        Notes { endnotes: false, numbering: String::from("1") }
    }
}

/// The LaTeX class the LaTeX export uses as it is: a journal's, an institution's.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct LatexClass {
    /// The name of the class (`jfm`, `elsarticle`); empty for none, and the export then
    /// writes the layout out with `article`.
    pub name: String,
    /// Its options (`preprint`, `12pt`).
    pub options: Vec<String>,
    /// Lines added to the preamble.
    pub preamble: String,
}

/// What concerns one output only.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Output {
    /// The standard the PDF conforms to, as Typst names them: `a-2b` (PDF/A, for
    /// archives), `ua-1` (PDF/UA, accessible); empty for none.
    pub pdf_standard: String,
    /// The LaTeX class of the LaTeX export.
    pub latex_class: LatexClass,
    /// A Typst template of the document's folder (`template.typ`) applied as it is,
    /// instead of the options of this layout, on screen and in the PDF; empty for none.
    pub typst_template: String,
}

/// Reading and writing an optional number as the number or the word `auto`.
///
/// A `mod` inside a file is a small module of its own; `#[serde(with = "auto")]` on a
/// field tells `serde` to use the two functions here for that field.
mod auto {
    use serde::{Deserialize, Deserializer, Serializer};

    /// The word that stands for "no value of its own".
    const AUTO: &str = "auto";

    /// The JSON schema of the field: a number, or the word `auto`.
    pub fn schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({ "anyOf": [{ "type": "number" }, { "const": AUTO }] })
    }

    /// Writes the number, or `auto` for `None`.
    // `serde` hands the field by reference: the signature is not ours to choose.
    #[allow(clippy::ref_option)]
    pub fn serialize<S: Serializer>(value: &Option<f64>, serializer: S) -> Result<S::Ok, S::Error> {
        match value {
            Some(number) => serializer.serialize_f64(*number),
            None => serializer.serialize_str(AUTO),
        }
    }

    /// Reads a number, or `auto` as `None`.
    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<f64>, D::Error> {
        /// A number or a word.
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Written {
            /// `0.8`.
            Number(f64),
            /// `auto`.
            Word(String),
        }
        match Written::deserialize(deserializer)? {
            Written::Number(number) => Ok(Some(number)),
            Written::Word(word) if word == AUTO => Ok(None),
            Written::Word(word) => Err(serde::de::Error::custom(format!("`{word}` is neither a number nor `auto`"))),
        }
    }
}

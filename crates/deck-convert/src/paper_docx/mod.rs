//! A written document as a Word file (`.docx`), for those who work with
//! Word: a document to go on writing there, not a picture of the pages.
//!
//! - The text keeps its structure: styles for the title block, the
//!   headings (numbered by Word when the layout numbers them), the lists,
//!   the captions; real footnotes; the page, the columns, the fonts and
//!   the running head and foot of the layout.
//! - The formulas are Word equations ([`crate::typst_omml`]).
//! - Equations, figures and tables are numbered with `SEQ` fields, and
//!   `@label` is a `REF` field to a bookmark: Word renumbers them.
//! - Citations and the reference list are written as text, numbered or
//!   by author and year: Word has no citation styles to hand them to.
//!
//! Pictures that Word does not read (SVG, a Typst figure) are drawn as
//! PNG by the Typst engine, when the crate is built with it.

mod comments;
mod parts;

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Component, Path};

use deck_core::bib::{BibFile, Entry};
use deck_core::model::{Revision, RevisionKind, Script};
use deck_core::notations::{flat_name, NotationSet};
use deck_core::paper::{contents_list, BlockKind, Contents, Linked, Paper, Running};
use deck_core::{Color, Run};

use crate::paper_latex::text::{inline_math, typst_names};
use crate::typst_omml::{to_omml, xml, Definition};

/// What an export wrote.
#[derive(Debug, Default, Clone)]
pub struct DocxExport {
    pub warnings: Vec<String>,
}

/// Twentieths of a point, Word's unit of length.
fn twips(points: f64) -> i64 {
    (points * 20.0).round() as i64
}

/// English Metric Units, the unit of drawings.
fn emu(points: f64) -> i64 {
    (points * 12700.0).round() as i64
}

/// The words Word prints, in the document's language: abstract, keywords,
/// references, and what a reference calls a section, an equation, a
/// figure and a table.
struct Words {
    abstract_title: &'static str,
    keywords: &'static str,
    references: &'static str,
    section: &'static str,
    appendix: &'static str,
    equation: &'static str,
    figure: String,
    table: String,
    listing: &'static str,
}

fn words(language: &str) -> Words {
    match language.split(['-', '_']).next().unwrap_or("") {
        "fr" => Words {
            abstract_title: "Résumé",
            keywords: "Mots-clés :",
            references: "Références",
            section: "Section",
            appendix: deck_core::paper::appendix_word(language),
            equation: "Équation",
            figure: "Figure".into(),
            table: "Tableau".into(),
            listing: "Listing",
        },
        "de" => Words {
            abstract_title: "Zusammenfassung",
            keywords: "Schlagwörter:",
            references: "Literatur",
            section: "Abschnitt",
            appendix: deck_core::paper::appendix_word(language),
            equation: "Gleichung",
            figure: "Abbildung".into(),
            table: "Tabelle".into(),
            listing: "Listing",
        },
        "es" => Words {
            abstract_title: "Resumen",
            keywords: "Palabras clave:",
            references: "Referencias",
            section: "Sección",
            appendix: deck_core::paper::appendix_word(language),
            equation: "Ecuación",
            figure: "Figura".into(),
            table: "Tabla".into(),
            listing: "Listado",
        },
        _ => Words {
            abstract_title: "Abstract",
            keywords: "Keywords:",
            references: "References",
            section: "Section",
            appendix: deck_core::paper::appendix_word(language),
            equation: "Equation",
            figure: "Figure".into(),
            table: "Table".into(),
            listing: "Listing",
        },
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Section,
    /// A level 1 heading when they are chapters.
    Chapter,
    Appendix,
    Equation,
    Figure,
    Table,
    Listing,
    /// A theorem-like block: its number is its word and number (`Lemma 2`).
    Theorem,
    /// A panel of a figure: its number is the figure's and its letter (`2a`).
    Panel,
}

/// The letter of a figure's panel: a, b… z, then aa, ab…
fn panel_letter(k: usize) -> String {
    let letter = |n: usize| char::from(b'a' + (n % 26) as u8);
    if k < 26 {
        letter(k).to_string()
    } else {
        format!("{}{}", letter(k / 26 - 1), letter(k))
    }
}

/// A labelled block: what `@label` prints and the bookmark it links to.
#[derive(Clone)]
struct Target {
    kind: Kind,
    number: String,
    bookmark: String,
}

/// A picture ready for the package.
struct Picture {
    /// Its part in `word/media/`.
    name: String,
    bytes: Vec<u8>,
}

struct Writer<'a> {
    paper: &'a Paper,
    dir: &'a Path,
    /// The text refers to the pages of blocks: Word fills them in.
    page_refs: bool,
    words: Words,
    notations: Option<NotationSet>,
    /// The language of the notations' texts (the document's unless it says another).
    notation_language: String,
    bibliography: Option<BibFile>,
    /// Citations by author and year, instead of numbers.
    author_year: bool,
    /// The keys cited, in the order of their first citation.
    cited: Vec<String>,
    /// The acronyms already written in full.
    expanded: Vec<String>,
    labels: HashMap<String, Target>,
    /// The numbers of figures and tables numbered within sections (`2.1`), by block id.
    numbers: HashMap<u64, String>,
    footnotes: Vec<String>,
    /// The notes are endnotes (the layout's): `footnotes` holds them.
    endnotes: bool,
    pictures: Vec<Picture>,
    /// The numbering instances of the ordered lists (each starts at 1).
    /// The numbering instances of the numbered lists: the number each
    /// level starts at.
    ordered_lists: Vec<[u32; 6]>,
    bookmarks: usize,
    /// The ids of tracked changes written so far.
    revisions: usize,
    drawings: usize,
    /// The comments' passages in each block (by id): where they start and
    /// end, and the ids of the comment and its replies.
    marks: HashMap<u64, Vec<(usize, usize, Vec<usize>)>>,
    /// The comments written, with their ids.
    commented: Vec<(usize, Vec<usize>)>,
    warnings: Vec<String>,
    #[cfg(feature = "typst")]
    engine: Option<deck_typst::Engine>,
}

/// The first numbering instance of an ordered list (1 numbers the
/// headings, 2 is the bullets).
const FIRST_ORDERED: usize = 3;

/// The numbering instance of the sections of the appendices (A, A.1…).
pub(crate) const APPENDICES: usize = 1000;

/// Where the main matter starts in the body, until the section of the
/// front matter is written there.
const MAIN_MATTER: &str = "<!--decker main matter-->";
/// The borders of a table ruled round every cell, after its top and
/// bottom ones.
const GRID_BORDERS: &str = "<w:left w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/><w:right w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/><w:insideH w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/><w:insideV w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/>";
/// Where the title page ends, in the title block.
const TITLE_PAGE: &str = "<!--decker title page-->";

/// Where a page turned sideways starts and ends: the section before it
/// ends there, then its own, written once the sections are known.
const SIDEWAYS: &str = "<!--decker landscape-->";
const UPRIGHT: &str = "<!--decker portrait-->";

/// Where blocks across the columns of a two-column page start and end:
/// a section of one column between two of the layout's, all continuous.
const WIDE: &str = "<!--decker wide-->";
const NARROW: &str = "<!--decker narrow-->";

/// The paragraph styles of the document's own its paragraphs are in.
fn own_styles(paper: &Paper) -> Vec<&str> {
    let mut out: Vec<&str> = vec![];
    for block in &paper.blocks {
        if let BlockKind::Styled { style, .. } = &block.kind {
            if !out.contains(&style.as_str()) {
                out.push(style);
            }
        }
    }
    out
}

/// The character styles of the document's own its text is in.
fn own_char_styles(paper: &Paper) -> Vec<&str> {
    let mut out: Vec<&str> = vec![];
    for run in paper.blocks.iter().filter_map(|b| b.runs()).flatten() {
        if let Some(style) = &run.style {
            if !out.contains(&style.as_str()) {
                out.push(style);
            }
        }
    }
    out
}

/// The id of a character style in Word: its name, unless a paragraph
/// style has it.
pub(crate) fn char_style_id(paper: &Paper, style: &str) -> String {
    if own_styles(paper).contains(&style) {
        format!("{style}Char")
    } else {
        style.to_string()
    }
}

/// Writes `paper`, whose folder is `paper_dir`, as the Word file `out`.
pub fn export_docx(paper: &Paper, paper_dir: &Path, out: &Path) -> Result<DocxExport, String> {
    let mut writer = Writer::new(paper, paper_dir);
    let body = writer.body();
    let references = writer.reference_list();
    let title = writer.title_block();
    let layout = &paper.layout;
    // The title on a page of its own: a section, centred, unnumbered, its
    // head the watermark's alone; the next one starts at page 1.
    let title_page = title.contains(TITLE_PAGE);
    let title = title.replacen(TITLE_PAGE, &format!("<w:p><w:pPr>{}</w:pPr></w:p>", parts::title_page(layout)), 1);
    let restart = |section: String| -> String {
        if !title_page || section.contains("w:start=") {
            section
        } else if section.contains("<w:pgNumType") {
            section.replacen("<w:pgNumType", "<w:pgNumType w:start=\"1\"", 1)
        } else {
            parts::page_numbers(&section, "<w:pgNumType w:start=\"1\"/>")
        }
    };
    // The title block spans the columns: a section of its own.
    let split = layout.columns >= 2 && !title.is_empty() && !title.ends_with("</w:sectPr></w:pPr></w:p>");
    // A front matter numbered i, ii…: the sections before the main matter
    // are so numbered, the main matter's starts at 1.
    let front = body.contains(MAIN_MATTER);
    let numbered = |section: String, roman: bool| match (front, roman) {
        (false, _) => section,
        (true, true) => parts::page_numbers(&section, "<w:pgNumType w:fmt=\"lowerRoman\"/>"),
        (true, false) => parts::page_numbers(&section, "<w:pgNumType w:fmt=\"decimal\" w:start=\"1\"/>"),
    };
    // Whether the first page of a section has the title (and no head).
    let titled = !title_page;
    let mut section =
        numbered(parts::section(layout, layout.columns, !split && !front && titled, split && !front), false);
    if !split && !front {
        section = restart(section);
    }
    let mut document = String::from(parts::DOCUMENT_START);
    document += &title;
    if split {
        let _ = write!(
            document,
            "<w:p><w:pPr>{}</w:pPr></w:p>",
            restart(numbered(parts::section(layout, 1, titled, false), true))
        );
    }
    let mut front_section = numbered(parts::section(layout, layout.columns, !split && titled, split), true);
    if !split {
        front_section = restart(front_section);
    }
    let body = body.replacen(MAIN_MATTER, &format!("<w:p><w:pPr>{front_section}</w:pPr></w:p>"), 1);
    // Pages turned sideways: the section before ends where one starts, its
    // own where it ends, numbered on (in the style of the front matter
    // before the main matter's start).
    // Blocks across the columns: a section of one column, started and
    // followed on the same page.
    let mut turned = String::with_capacity(body.len());
    let mut rest = body.as_str();
    let mut in_front = front;
    // Whether the section running started on the page before it.
    let mut started_continuous = split;
    let mut marked = false;
    let sideways = {
        let mut l = layout.clone();
        (l.width, l.height) = (layout.height.max(layout.width), layout.width.min(layout.height));
        l
    };
    while let Some((at, marker)) = [SIDEWAYS, UPRIGHT, WIDE, NARROW]
        .into_iter()
        .filter_map(|m| rest.find(m).map(|i| (i, m)))
        .min_by_key(|(i, _)| *i)
    {
        let (before, after) = rest.split_at(at);
        if in_front && before.contains("w:start=\"1\"") {
            // The main matter starts a page.
            in_front = false;
            started_continuous = false;
        }
        turned.push_str(before);
        let (page, columns) = match marker {
            UPRIGHT => (&sideways, 1),
            NARROW => (layout, 1),
            _ => (layout, layout.columns),
        };
        let mut section = parts::section(page, columns, false, started_continuous);
        started_continuous = marker == WIDE || marker == NARROW;
        marked = true;
        if front {
            let format = if in_front { "lowerRoman" } else { "decimal" };
            section = parts::page_numbers(&section, &format!("<w:pgNumType w:fmt=\"{format}\"/>"));
        }
        let _ = write!(turned, "<w:p><w:pPr>{section}</w:pPr></w:p>");
        rest = &after[marker.len()..];
    }
    turned.push_str(rest);
    let body = turned;
    // The last section starts as the one before it ended says.
    if marked {
        section = section.replace("<w:type w:val=\"continuous\"/>", "");
        if started_continuous {
            section = section.replacen("<w:pgSz", "<w:type w:val=\"continuous\"/><w:pgSz", 1);
        }
    }
    document += &body;
    document += &references;
    document += &section;
    document += "</w:body></w:document>";

    let foot = match (&paper.layout.footer, paper.layout.page_numbers) {
        (footer, _) if !footer.is_empty() => footer.clone(),
        (_, true) => Running { center: "{page}".into(), ..Running::default() },
        _ => Running::default(),
    };
    let header = writer.running(&paper.layout.header.clone(), "Header");
    let footer = writer.running(&foot, "Footer");
    // The left-hand pages of a two-sided document: left and right swapped.
    let mirrored = |r: &Running| Running { left: r.right.clone(), center: r.center.clone(), right: r.left.clone() };
    let header_even = writer.running(&mirrored(&paper.layout.header), "Header");
    let footer_even = writer.running(&mirrored(&foot), "Footer");

    // Word fills a table of contents and the pages referred to when it
    // opens the file, asking first.
    let contents =
        paper.blocks.iter().any(|b| matches!(&b.kind, BlockKind::Raw { typst, .. } if contents_list(typst).is_some()));
    let mut settings = if contents || writer.page_refs {
        parts::SETTINGS.replace("<w:updateFields w:val=\"false\"/>", "<w:updateFields w:val=\"true\"/>")
    } else {
        parts::SETTINGS.to_string()
    };
    // In the order of Word's schema: two-sided, the margins inside and
    // outside; edits going on as tracked changes; words hyphenated as
    // Typst does (justified text only); the even pages' own head.
    let mut options = String::new();
    if paper.layout.two_sided {
        options += "<w:mirrorMargins/>";
    }
    if paper.meta.track_changes {
        options += "<w:trackRevisions/>";
    }
    if paper.layout.hyphenate && paper.layout.justify {
        options += "<w:autoHyphenation/>";
    }
    if paper.layout.two_sided {
        options += "<w:evenAndOddHeaders/>";
    }
    settings = settings.replace("<w:updateFields ", &format!("{options}<w:updateFields "));
    // Footnotes numbered *, †… or a, b: Word's numerals for them.
    let format = match paper.layout.footnote_numbering.trim() {
        "*" => "chicago",
        "a" => "lowerLetter",
        "A" => "upperLetter",
        "i" => "lowerRoman",
        "I" => "upperRoman",
        _ => "",
    };
    if !format.is_empty() {
        settings = settings.replacen("<w:footnotePr>", &format!("<w:footnotePr><w:numFmt w:val=\"{format}\"/>"), 1);
        document = parts::footnote_format(&document, format);
    }
    let mark = paper.layout.watermark.as_str();
    let mut files: Vec<(String, Vec<u8>)> = vec![
        (
            "[Content_Types].xml".into(),
            {
                let types = parts::content_types(&writer.pictures, !writer.commented.is_empty());
                // A Word template (`.dotx`): its main part is a template's.
                if out.extension().is_some_and(|e| e.eq_ignore_ascii_case("dotx")) {
                    types.replace("wordprocessingml.document.main", "wordprocessingml.template.main")
                } else {
                    types
                }
            }
            .into_bytes(),
        ),
        ("_rels/.rels".into(), parts::RELS.into()),
        ("docProps/core.xml".into(), parts::core(paper).into_bytes()),
        ("word/document.xml".into(), document.into_bytes()),
        (
            "word/styles.xml".into(),
            parts::styles(
                &paper.layout,
                &paper.meta.language,
                &own_styles(paper),
                &own_char_styles(paper)
                    .into_iter()
                    .map(|s| (s.to_string(), char_style_id(paper, s)))
                    .collect::<Vec<_>>(),
            )
            .into_bytes(),
        ),
        (
            "word/numbering.xml".into(),
            parts::numbering(&paper.layout, &paper.meta.language, &writer.ordered_lists).into_bytes(),
        ),
        ("word/settings.xml".into(), settings.into_bytes()),
        (
            "word/footnotes.xml".into(),
            parts::footnotes(if writer.endnotes { &[] } else { &writer.footnotes }).into_bytes(),
        ),
        (
            "word/endnotes.xml".into(),
            parts::endnotes(if writer.endnotes { &writer.footnotes } else { &[] }).into_bytes(),
        ),
        (
            "word/_rels/document.xml.rels".into(),
            parts::document_rels(&writer.pictures, !writer.commented.is_empty()).into_bytes(),
        ),
        ("word/header1.xml".into(), parts::running_part("hdr", &header, mark).into_bytes()),
        ("word/footer1.xml".into(), parts::running_part("ftr", &footer, "").into_bytes()),
        ("word/header2.xml".into(), parts::running_part("hdr", &header_even, mark).into_bytes()),
        ("word/footer2.xml".into(), parts::running_part("ftr", &footer_even, "").into_bytes()),
        ("word/header3.xml".into(), parts::running_part("hdr", "", mark).into_bytes()),
    ];
    if !writer.commented.is_empty() {
        let numbered: Vec<comments::Numbered> = writer
            .commented
            .iter()
            .map(|(index, ids)| comments::Numbered { comment: &paper.comments[*index], ids: ids.clone() })
            .collect();
        files.push(("word/comments.xml".into(), comments::part(&numbered).into_bytes()));
        files.push(("word/commentsExtended.xml".into(), comments::extended(&numbered).into_bytes()));
    }
    for picture in std::mem::take(&mut writer.pictures) {
        files.push((format!("word/media/{}", picture.name), picture.bytes));
    }
    parts::write_package(out, &files)?;
    Ok(DocxExport { warnings: writer.warnings })
}

impl<'a> Writer<'a> {
    fn new(paper: &'a Paper, dir: &'a Path) -> Self {
        let mut warnings = vec![];
        let (notations, notation_language) = match crate::paper_latex::read_notations(paper, dir) {
            Ok(Some((set, language))) => (Some(set), language),
            Ok(None) => (None, String::new()),
            Err(e) => {
                warnings.push(format!("notations: {e}: their names stay as text"));
                (None, String::new())
            }
        };
        let mut author_year = false;
        let bibliography = paper.bibliography.as_ref().and_then(|bib| {
            let style = deck_core::cite::nearest_style(&bib.style, &dir.join("typst")).to_lowercase();
            author_year = ["apa", "harvard", "author-date", "mla", "psychological"].iter().any(|s| style.contains(s));
            let path = dir.join("typst").join(&bib.file);
            if !bib.file.to_lowercase().ends_with(".bib") {
                warnings
                    .push(format!("bibliography {}: only .bib files are read: its citations stay as text", bib.file));
                return None;
            }
            match std::fs::read_to_string(&path) {
                Ok(text) => Some(BibFile::parse(&text)),
                Err(e) => {
                    warnings.push(format!("bibliography {}: {e}: its citations stay as text", bib.file));
                    None
                }
            }
        });
        let mut writer = Self {
            paper,
            dir,
            page_refs: false,
            words: {
                // The layout may name figures and tables otherwise ("Fig.").
                let mut words = words(&paper.meta.language);
                if !paper.layout.figure_name.trim().is_empty() {
                    words.figure = paper.layout.figure_name.trim().to_string();
                }
                if !paper.layout.table_name.trim().is_empty() {
                    words.table = paper.layout.table_name.trim().to_string();
                }
                words
            },
            notations,
            notation_language,
            bibliography,
            author_year,
            cited: vec![],
            expanded: vec![],
            labels: HashMap::new(),
            numbers: HashMap::new(),
            footnotes: vec![],
            endnotes: paper.layout.endnotes,
            pictures: vec![],
            ordered_lists: vec![],
            bookmarks: 0,
            revisions: 0,
            drawings: 0,
            marks: HashMap::new(),
            commented: vec![],
            warnings,
            #[cfg(feature = "typst")]
            engine: None,
        };
        writer.number();
        writer.place_comments();
        writer
    }

    fn warn(&mut self, warning: String) {
        if !self.warnings.contains(&warning) {
            self.warnings.push(warning);
        }
    }

    /// Numbers the labelled blocks, as Typst does.
    fn number(&mut self) {
        let layout = &self.paper.layout;
        let mut sections = [0usize; 6];
        let (mut equations, mut figures, mut tables, mut listings, mut theorems) = (0, 0, 0, 0, 0);
        let start = self.paper.appendix_start();
        for (index, block) in self.paper.blocks.iter().enumerate() {
            let appendices = start.is_some_and(|start| index >= start);
            let first = |n: usize| if appendices { deck_core::paper::appendix_letter(n) } else { n.to_string() };
            let (kind, number, label) = match &block.kind {
                BlockKind::Heading { level, numbered, label, .. } => {
                    if start == Some(index) {
                        sections = [0; 6];
                    }
                    let level = (*level).clamp(1, 6) as usize;
                    let mut number = String::new();
                    if *numbered && layout.heading_numbers {
                        sections[level - 1] += 1;
                        sections[level..].iter_mut().for_each(|n| *n = 0);
                        let rest = sections[1..level].iter().map(|n| format!(".{n}")).collect::<String>();
                        number = format!("{}{rest}", first(sections[0]));
                        if level == 1 && layout.equations_by_section {
                            equations = 0;
                        }
                        if level == 1 && layout.figures_by_section {
                            (figures, tables) = (0, 0);
                        }
                    }
                    let kind = match appendices {
                        true => Kind::Appendix,
                        false if level == 1 && layout.chapters => Kind::Chapter,
                        false => Kind::Section,
                    };
                    (kind, number, label)
                }
                BlockKind::Equation { numbered: true, label, .. } => {
                    equations += 1;
                    let number = if layout.equations_by_section {
                        format!("{}.{equations}", first(sections[0]))
                    } else {
                        equations.to_string()
                    };
                    (Kind::Equation, number, label)
                }
                BlockKind::Figure { label, panels, .. } => {
                    figures += 1;
                    let shown = if layout.figures_by_section {
                        let number = format!("{}.{figures}", first(sections[0]));
                        self.numbers.insert(block.id, number.clone());
                        number
                    } else {
                        figures.to_string()
                    };
                    // The panels: "Figure 2a" links to the letter of each.
                    for (k, panel) in panels.iter().enumerate() {
                        if panel.label.is_empty() || self.labels.contains_key(&panel.label) {
                            continue;
                        }
                        let safe: String = panel
                            .label
                            .chars()
                            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                            .take(24)
                            .collect();
                        let bookmark = format!("_Ref{}_{safe}", self.labels.len() + 1);
                        let number = format!("{shown}{}", panel_letter(k));
                        self.labels.insert(panel.label.clone(), Target { kind: Kind::Panel, number, bookmark });
                    }
                    (Kind::Figure, shown, label)
                }
                BlockKind::Table { label, .. } => {
                    tables += 1;
                    let mut number =
                        if layout.roman_tables { deck_core::paper::roman(tables) } else { tables.to_string() };
                    if layout.figures_by_section {
                        number = format!("{}.{number}", first(sections[0]));
                        self.numbers.insert(block.id, number.clone());
                    }
                    (Kind::Table, number, label)
                }
                BlockKind::Code { label, .. } => {
                    listings += 1;
                    (Kind::Listing, listings.to_string(), label)
                }
                BlockKind::Theorem { kind, label, .. } if kind != "proof" => {
                    theorems += 1;
                    let word = deck_core::paper::theorem_word(kind, &self.paper.meta.language);
                    (Kind::Theorem, format!("{word} {theorems}"), label)
                }
                _ => continue,
            };
            if label.is_empty() || self.labels.contains_key(label) {
                continue;
            }
            let safe: String =
                label.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).take(24).collect();
            let bookmark = format!("_Ref{}_{safe}", self.labels.len() + 1);
            self.labels.insert(label.clone(), Target { kind, number, bookmark });
        }
    }

    /// Finds the comments' passages and numbers the comments.
    fn place_comments(&mut self) {
        let mut next = 0;
        let mut lost = 0;
        for (index, comment) in self.paper.comments.iter().enumerate() {
            let Some(place) = self.paper.comment_place(comment) else {
                lost += 1;
                continue;
            };
            let ids: Vec<usize> = (next..=next + comment.replies.len()).collect();
            next += ids.len();
            self.marks.entry(place.block).or_default().push((place.start, place.end, ids.clone()));
            self.commented.push((index, ids));
        }
        if lost > 0 {
            self.warn(format!("{lost} comment(s) on words no longer in the text are left out"));
        }
    }

    /// Styled text with the passages of its comments.
    fn marked_runs(&mut self, block: u64, runs: &[Run]) -> String {
        self.marked_piece(block, 0, runs)
    }

    /// A piece of a block's text, from `base` in [`Block::text`], with the
    /// passages of its comments that are within it (a table's caption
    /// and each of its cells is one).
    fn marked_piece(&mut self, block: u64, base: usize, runs: &[Run]) -> String {
        let len: usize = runs.iter().map(|r| r.text.chars().count()).sum();
        let Some(all) = self.marks.remove(&block) else { return self.runs(runs) };
        let (marks, rest): (Vec<_>, Vec<_>) =
            all.into_iter().partition(|(start, end, _)| *start >= base && *end <= base + len);
        if !rest.is_empty() {
            self.marks.insert(block, rest);
        }
        let marks: Vec<_> = marks.into_iter().map(|(start, end, ids)| (start - base, end - base, ids)).collect();
        if marks.is_empty() {
            return self.runs(runs);
        }
        let safe = comments::safe_points(runs);
        // The places where a passage starts or ends, in order: ends first.
        let mut points: Vec<(usize, bool, &[usize])> = vec![];
        for (start, end, ids) in &marks {
            let (start, end) = comments::widen(&safe, *start, *end);
            points.push((start, true, ids));
            points.push((end, false, ids));
        }
        points.sort_by_key(|(at, start, _)| (*at, *start));
        let mut out = String::new();
        let mut at = 0;
        for (point, start, ids) in points {
            if point > at {
                out += &self.runs(&comments::slice(runs, at, point));
                at = point;
            }
            out += &if start { comments::range_start(ids) } else { comments::range_end(ids) };
        }
        out += &self.runs(&comments::slice(runs, at, usize::MAX));
        out
    }

    /// Marks the whole of what a block wrote (from `from` in `out`) as
    /// the passage of its comments.
    fn mark_block(&mut self, block: u64, out: &mut String, from: usize) {
        let Some(marks) = self.marks.remove(&block) else { return };
        let ids: Vec<usize> = marks.into_iter().flat_map(|(_, _, ids)| ids).collect();
        let end = comments::range_end(&ids);
        match out[from..].rfind("</w:p>") {
            Some(last) => out.insert_str(from + last, &end),
            None => *out += &Self::paragraph("", "", &end),
        }
        // In the first paragraph, after its properties: Word and
        // LibreOffice read a passage that starts there.
        let start = comments::range_start(&ids);
        let at = out[from..].find("<w:p>").or_else(|| out[from..].find("<w:p ")).map(|p| {
            let open = from + p + out[from + p..].find('>').map_or(0, |e| e + 1);
            match out[open..].starts_with("<w:pPr>") {
                true => out[open..].find("</w:pPr>").map_or(open, |e| open + e + "</w:pPr>".len()),
                false => open,
            }
        });
        out.insert_str(at.unwrap_or(from), &start);
    }

    // ----- inline text -----

    /// The properties of a run of text.
    fn properties(&mut self, run: &Run) -> String {
        let mut out = String::new();
        if let Some(style) = &run.style {
            let _ = write!(out, "<w:rStyle w:val=\"{}\"/>", xml(&char_style_id(self.paper, style)));
        }
        if let Some(font) = &run.font {
            let font = xml(font);
            let _ = write!(out, "<w:rFonts w:ascii=\"{font}\" w:hAnsi=\"{font}\" w:cs=\"{font}\"/>");
        }
        if run.bold {
            out += "<w:b/>";
        }
        if run.italic {
            out += "<w:i/>";
        }
        // In the order of Word's schema.
        if run.smallcaps {
            out += "<w:smallCaps/>";
        }
        if run.strike {
            out += "<w:strike/>";
        }
        if let Some(color) = run.color.filter(|c| *c != Color::BLACK) {
            let _ = write!(out, "<w:color w:val=\"{}\"/>", color.to_hex().trim_start_matches('#').to_uppercase());
        }
        if let Some(size) = run.size {
            let _ = write!(out, "<w:sz w:val=\"{}\"/>", (size * 2.0).round() as i64);
        }
        if run.highlight {
            out += "<w:highlight w:val=\"yellow\"/>";
        }
        if run.underline {
            out += "<w:u w:val=\"single\"/>";
        }
        match run.script {
            Script::Super => out += "<w:vertAlign w:val=\"superscript\"/>",
            Script::Sub => out += "<w:vertAlign w:val=\"subscript\"/>",
            Script::Normal => {}
        }
        out
    }

    /// Styled text as the runs of a paragraph.
    fn runs(&mut self, runs: &[Run]) -> String {
        let mut out = String::new();
        for run in runs {
            let properties = self.properties(run);
            let mut written = String::new();
            if run.math {
                written += &self.math(&run.text, false);
            } else {
                for (i, piece) in run.text.split('\n').enumerate() {
                    if i > 0 {
                        written += "<w:r><w:br/></w:r>";
                    }
                    written += &self.inline(piece, &properties);
                }
                if let Some(term) = deck_core::paper::index_term(run) {
                    written += &Self::index_entry(&term);
                }
            }
            // A formula is kept whole: Word marks the runs of the text.
            match &run.revision {
                Some(revision) if !run.math => out += &self.revision(revision, &written),
                _ => out += &written,
            }
        }
        out
    }

    /// Runs inside a tracked change: `w:ins`, or `w:del` with their text
    /// as deleted text.
    fn revision(&mut self, revision: &Revision, runs: &str) -> String {
        self.revisions += 1;
        let author = if revision.author.trim().is_empty() { "Unknown" } else { revision.author.trim() };
        let date =
            if revision.date.is_empty() { String::new() } else { format!(" w:date=\"{}\"", xml(&revision.date)) };
        let head = format!("w:id=\"{}\" w:author=\"{}\"{date}", self.revisions, xml(author));
        match revision.kind {
            RevisionKind::Insertion => format!("<w:ins {head}>{runs}</w:ins>"),
            RevisionKind::Deletion => {
                let runs = runs
                    .replace("<w:t ", "<w:delText ")
                    .replace("<w:t>", "<w:delText>")
                    .replace("</w:t>", "</w:delText>")
                    .replace("<w:instrText ", "<w:delInstrText ")
                    .replace("</w:instrText>", "</w:delInstrText>");
                format!("<w:del {head}>{runs}</w:del>")
            }
        }
    }

    /// An `XE` field: the mark of an index entry, which shows nothing.
    fn index_entry(term: &str) -> String {
        let term = term.replace('\\', "\\\\").replace('"', "\\\"").replace(':', "\\:");
        format!(
            "<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> XE \"{}\" </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r>",
            xml(&term)
        )
    }

    /// The index: an `INDEX` field in two columns under its title, showing
    /// the terms without their pages until Word updates it.
    fn index(&mut self) -> String {
        let german = self.paper.meta.language.starts_with("de");
        let title = if german { "Register" } else { "Index" };
        let mut out = Self::paragraph("TOCHeading", "", &Self::text(title, ""));
        let mut terms: Vec<String> = vec![];
        for block in &self.paper.blocks {
            for run in block.runs().into_iter().flatten() {
                if let Some(term) = deck_core::paper::index_term(run) {
                    if !terms.contains(&term) {
                        terms.push(term);
                    }
                }
            }
        }
        terms.sort_by_key(|t| t.to_lowercase());
        let shown = if terms.is_empty() { "Update the field to make the index.".to_string() } else { terms.join("; ") };
        out += &Self::paragraph("", "", &Self::field("INDEX \\c \"2\" \\h \"A\"", &shown, ""));
        out
    }

    /// A run of plain text.
    fn text(text: &str, properties: &str) -> String {
        if text.is_empty() {
            return String::new();
        }
        let properties = if properties.is_empty() { String::new() } else { format!("<w:rPr>{properties}</w:rPr>") };
        format!("<w:r>{properties}<w:t xml:space=\"preserve\">{}</w:t></w:r>", xml(text))
    }

    /// Text with its `$…$` formulas, its `@name` references, citations and
    /// acronyms, and its `^[…]` footnotes.
    fn inline(&mut self, text: &str, properties: &str) -> String {
        let mut out = String::new();
        for (note, piece) in deck_core::paper::notes(text) {
            if note {
                let content = self.inline(&piece[2..piece.len() - 1], "");
                self.footnotes.push(content);
                let (kind, style) = if self.endnotes { ("endnote", "Endnote") } else { ("footnote", "Footnote") };
                let _ = write!(
                    out,
                    "<w:r><w:rPr><w:rStyle w:val=\"{style}Reference\"/></w:rPr><w:{kind}Reference w:id=\"{}\"/></w:r>",
                    self.footnotes.len()
                );
                continue;
            }
            for (math, part) in inline_math(piece) {
                if math {
                    out += &self.math(&typst_names(part), false);
                    continue;
                }
                for linked in deck_core::paper::links(part) {
                    match linked {
                        Linked::Text(text) => out += &self.references(text, properties),
                        Linked::Link { label, url, .. } => {
                            // A `HYPERLINK` field: it needs no relationship, so
                            // it works in notes and running heads too.
                            let target = deck_core::paper::link_target(url).replace('"', "%22");
                            let style = format!("<w:rStyle w:val=\"Hyperlink\"/>{properties}");
                            out += &Self::field(&xml(&format!("HYPERLINK \"{target}\"")), label.unwrap_or(url), &style);
                        }
                    }
                }
            }
        }
        out
    }

    /// A field, with the text it shows until Word updates it.
    fn field(instruction: &str, shown: &str, properties: &str) -> String {
        let properties = if properties.is_empty() { String::new() } else { format!("<w:rPr>{properties}</w:rPr>") };
        format!(
            "<w:r>{properties}<w:fldChar w:fldCharType=\"begin\"/></w:r><w:r>{properties}<w:instrText xml:space=\"preserve\"> {instruction} </w:instrText></w:r><w:r>{properties}<w:fldChar w:fldCharType=\"separate\"/></w:r><w:r>{properties}<w:t xml:space=\"preserve\">{}</w:t></w:r><w:r>{properties}<w:fldChar w:fldCharType=\"end\"/></w:r>",
            xml(shown)
        )
    }

    fn bookmark(&mut self, name: &str, content: &str) -> String {
        self.bookmarks += 1;
        let id = self.bookmarks;
        format!("<w:bookmarkStart w:id=\"{id}\" w:name=\"{}\"/>{content}<w:bookmarkEnd w:id=\"{id}\"/>", xml(name))
    }

    /// What a name after `@` stands for.
    fn known(&self, name: &str) -> bool {
        self.labels.contains_key(name)
            || self.bibliography.as_ref().is_some_and(|b| b.entry(name).is_some())
            || self.notations.as_ref().is_some_and(|set| set.acronyms.iter().any(|a| a.name == name))
    }

    /// Text without formulas: its references, citations and acronyms.
    fn references(&mut self, text: &str, properties: &str) -> String {
        let mut spans: Vec<(usize, usize, String, bool)> = deck_core::cite::citations(text, &|k| self.known(k))
            .into_iter()
            .map(|(start, end, key)| (start, end, key.to_string(), false))
            .collect();
        // `@{name}`: an acronym or a notation.
        let mut from = 0;
        while let Some(i) = text[from..].find("@{") {
            let start = from + i;
            from = start + 2;
            let Some(len) = text[from..].find('}') else { break };
            let name = &text[from..from + len];
            let notation = self.notations.as_ref().is_some_and(|set| set.notations.iter().any(|n| n.name == name));
            if self.known(name) || notation {
                from += len + 1;
                spans.push((start, from, name.to_string(), true));
            }
        }
        spans.sort_by_key(|s| s.0);

        let mut out = String::new();
        let mut at = 0;
        let mut i = 0;
        while i < spans.len() {
            let (start, end, name, _) = spans[i].clone();
            if start < at {
                i += 1;
                continue;
            }
            out += &Self::text(&text[at..start], properties);
            at = end;
            i += 1;
            let supplement = deck_core::cite::supplement(text, end);
            let page = supplement.filter(|(_, word)| deck_core::cite::is_page(word));
            if let (Some(target), Some((after, _))) = (self.labels.get(&name).cloned(), page) {
                // `@fig:a[page]`: the page of its bookmark, which Word fills in.
                at = after;
                self.page_refs = true;
                let word = deck_core::cite::page_word(&self.paper.meta.language);
                out += &Self::text(&format!("{word}\u{a0}"), properties);
                out += &Self::field(&format!("PAGEREF {} \\h", target.bookmark), "?", properties);
            } else if let (Some(target), Some((after, word))) = (self.labels.get(&name).cloned(), supplement) {
                // Another word, or none: the number, linked to the block.
                at = after;
                if !word.is_empty() {
                    out += &Self::text(&format!("{word}\u{a0}"), properties);
                }
                out += &format!(
                    "<w:hyperlink w:anchor=\"{}\" w:history=\"0\">{}</w:hyperlink>",
                    xml(&target.bookmark),
                    Self::text(&target.number, properties)
                );
            } else if let Some(target) = self.labels.get(&name).cloned() {
                let word = match target.kind {
                    Kind::Section => self.words.section,
                    Kind::Chapter => deck_core::paper::chapter_word(&self.paper.meta.language),
                    Kind::Appendix => self.words.appendix,
                    Kind::Equation => self.words.equation,
                    Kind::Figure | Kind::Panel => &self.words.figure,
                    Kind::Table => &self.words.table,
                    Kind::Listing => self.words.listing,
                    Kind::Theorem => "",
                }
                .to_string();
                match target.kind {
                    // A panel's bookmark holds its letter: a link to it.
                    Kind::Panel => {
                        out += &format!(
                            "<w:hyperlink w:anchor=\"{}\" w:history=\"0\">{}</w:hyperlink>",
                            xml(&target.bookmark),
                            Self::text(&format!("{word}\u{a0}{}", target.number), properties)
                        );
                    }
                    // The bookmark of a figure or a table holds its word and its number.
                    Kind::Theorem => {
                        out += &Self::field(&format!("REF {} \\h", target.bookmark), &target.number, properties);
                    }
                    Kind::Figure | Kind::Table | Kind::Listing => {
                        let shown = format!("{word} {}", target.number);
                        out += &Self::field(&format!("REF {} \\h", target.bookmark), &shown, properties);
                    }
                    Kind::Section | Kind::Chapter | Kind::Appendix if target.number.is_empty() => {
                        out += &Self::field(&format!("REF {} \\h", target.bookmark), &word, properties);
                    }
                    Kind::Section | Kind::Chapter | Kind::Appendix => {
                        out += &Self::text(&format!("{word}\u{a0}"), properties);
                        out += &Self::field(&format!("REF {} \\r \\h", target.bookmark), &target.number, properties);
                    }
                    Kind::Equation => {
                        out += &Self::text(&format!("{word}\u{a0}"), properties);
                        out += &Self::field(&format!("REF {} \\h", target.bookmark), &target.number, properties);
                    }
                }
            } else if self.bibliography.as_ref().is_some_and(|b| b.entry(&name).is_some()) {
                // Citations that follow each other are one; a locator
                // (`@smith[p. 12]`) goes with its key.
                let locator = |end: usize, at: &mut usize| match deck_core::cite::supplement(text, end) {
                    Some((after, locator)) => {
                        *at = after;
                        locator.to_string()
                    }
                    None => String::new(),
                };
                let mut keys = vec![(name, locator(end, &mut at))];
                while let Some((next_start, next_end, next, false)) = spans.get(i).cloned() {
                    if next_start < at {
                        i += 1;
                        continue;
                    }
                    let gap = &text[at..next_start];
                    let cites = self.bibliography.as_ref().is_some_and(|b| b.entry(&next).is_some());
                    if !cites || self.labels.contains_key(&next) || !gap.chars().all(char::is_whitespace) {
                        break;
                    }
                    at = next_end;
                    keys.push((next, locator(next_end, &mut at)));
                    i += 1;
                }
                out += &self.citation(&keys, properties);
            } else if let Some(acronym) =
                self.notations.as_ref().and_then(|set| set.acronyms.iter().find(|a| a.name == name)).cloned()
            {
                let set = self.notations.as_ref().unwrap();
                let (language, default) = (self.notation_language.as_str(), set.default_language().to_string());
                let form = |t: &deck_core::notations::Translated| {
                    t.resolve(language, &default).map(|r| r.typst.clone()).unwrap_or_default()
                };
                let (short, long) = (form(&acronym.short), form(&acronym.long));
                let first = !acronym.abbreviation && !long.is_empty() && !self.expanded.contains(&name);
                let shown = if first {
                    self.expanded.push(name.clone());
                    format!("{long} ({short})")
                } else {
                    short
                };
                out += &self.inline(&shown, properties);
            } else {
                // A notation in the text: its symbol.
                out += &self.math(&name, false);
            }
        }
        out += &Self::text(&text[at..], properties);
        out
    }

    /// The family name of an entry's first author, and whether there are more.
    fn authors_short(entry: &Entry) -> String {
        let people = entry.get("author").or_else(|| entry.get("editor")).unwrap_or("");
        let count = people.split(" and ").filter(|p| !p.trim().is_empty()).count();
        let first = entry.first_author();
        match count {
            0 => entry.key.clone(),
            1 => first,
            2 => {
                let second = Entry {
                    fields: vec![deck_core::bib::Field {
                        name: "author".into(),
                        value: people.split(" and ").nth(1).unwrap_or("").to_string(),
                        raw: false,
                    }],
                    ..Entry::default()
                }
                .first_author();
                format!("{first} and {second}")
            }
            _ => format!("{first} et al."),
        }
    }

    /// Citations as text, linked to their entries in the list.
    fn citation(&mut self, located: &[(String, String)], properties: &str) -> String {
        let keys: Vec<String> = located.iter().map(|(key, _)| key.clone()).collect();
        let keys = keys.as_slice();
        let mut parts = vec![];
        for (key, locator) in located {
            if !self.cited.contains(key) {
                self.cited.push(key.clone());
            }
            let shown = if self.author_year {
                let entry = self.bibliography.as_ref().and_then(|b| b.entry(key)).cloned().unwrap_or_default();
                let year = clean(entry.get("year").or_else(|| entry.get("date")).unwrap_or("n.d."));
                format!("{}, {}", Self::authors_short(&entry), year.chars().take(4).collect::<String>())
            } else {
                (self.cited.iter().position(|k| k == key).unwrap_or(0) + 1).to_string()
            };
            parts.push(format!(
                "<w:hyperlink w:anchor=\"{}\" w:history=\"0\">{}</w:hyperlink>{}",
                xml(&cite_bookmark(key)),
                Self::text(&shown, properties),
                if locator.is_empty() { String::new() } else { Self::text(&format!(", {locator}"), properties) }
            ));
        }
        let (open, separator, close) = if self.author_year { ("(", "; ", ")") } else { ("[", ", ", "]") };
        let shown = format!(
            "{}{}{}",
            Self::text(open, properties),
            parts.join(&Self::text(separator, properties)),
            Self::text(close, properties)
        );
        // The citation is also a field of the kind Zotero and Mendeley
        // write, with the data of its works: their plugins take it over,
        // and decker's import reads the works back.
        let items: Vec<serde_json::Value> = located
            .iter()
            .filter_map(|(key, locator)| Some((self.bibliography.as_ref().and_then(|b| b.entry(key))?, locator)))
            .map(|(entry, locator)| {
                let mut item = serde_json::json!({ "id": entry.key, "itemData": csl(entry) });
                if let Some((label, place)) = csl_locator(locator) {
                    item["label"] = label.into();
                    item["locator"] = place.into();
                }
                item
            })
            .collect();
        if items.is_empty() {
            return shown;
        }
        let plain: String = {
            let numbers: Vec<String> = keys
                .iter()
                .map(|key| (self.cited.iter().position(|k| k == key).unwrap_or(0) + 1).to_string())
                .collect();
            if self.author_year {
                let parts: Vec<String> = keys
                    .iter()
                    .map(|key| {
                        let entry = self.bibliography.as_ref().and_then(|b| b.entry(key)).cloned().unwrap_or_default();
                        let year = clean(entry.get("year").or_else(|| entry.get("date")).unwrap_or("n.d."));
                        format!("{}, {}", Self::authors_short(&entry), year.chars().take(4).collect::<String>())
                    })
                    .collect();
                format!("({})", parts.join("; "))
            } else {
                format!("[{}]", numbers.join(", "))
            }
        };
        let field = serde_json::json!({
            "citationID": format!("decker-{}", keys.join("-")),
            "properties": { "formattedCitation": plain, "plainCitation": plain, "noteIndex": 0 },
            "citationItems": items,
            "schema": "https://github.com/citation-style-language/schema/raw/master/csl-citation.json",
        });
        format!(
            "<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> ADDIN ZOTERO_ITEM CSL_CITATION {} </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r>{shown}<w:r><w:fldChar w:fldCharType=\"end\"/></w:r>",
            xml(&field.to_string())
        )
    }

    // ----- maths -----

    fn definition(set: &NotationSet, name: &str) -> Option<Definition> {
        // `@{name}` in a definition is the notation of that name.
        let named = |text: &str| {
            let mut out = String::new();
            let mut rest = text;
            while let Some(i) = rest.find("@{") {
                let Some(len) = rest[i + 2..].find('}') else { break };
                out.push_str(&rest[..i]);
                out.push(' ');
                out.push_str(&rest[i + 2..i + 2 + len]);
                out.push(' ');
                rest = &rest[i + 3 + len..];
            }
            out + rest
        };
        if let Some(n) = set.notations.iter().find(|n| n.name == name || flat_name(&n.name) == name) {
            return Some(Definition {
                arguments: n.arguments as usize,
                source: named(&n.symbol.typst),
                style: (!n.style.is_empty()).then(|| n.style.clone()),
            });
        }
        let style = set.styles.iter().find(|s| s.name == name || flat_name(&s.name) == name)?;
        Some(Definition { arguments: 1, source: named(&style.template.typst), style: None })
    }

    /// A formula as a Word equation: in the line, or displayed.
    fn math(&mut self, source: &str, display: bool) -> String {
        let converted = {
            let set = self.notations.as_ref();
            to_omml(source, &|name| set.and_then(|set| Self::definition(set, name)))
        };
        match converted {
            Ok(omml) if display => format!("<m:oMathPara><m:oMath>{omml}</m:oMath></m:oMathPara>"),
            Ok(omml) => format!("<m:oMath>{omml}</m:oMath>"),
            Err(e) => {
                let short: String = source.chars().take(40).collect();
                self.warn(format!("the formula {short} is written as its source: {e}"));
                Self::text(source, "<w:rFonts w:ascii=\"Consolas\" w:hAnsi=\"Consolas\"/>")
            }
        }
    }

    // ----- blocks -----

    fn paragraph(style: &str, extra: &str, content: &str) -> String {
        let style = if style.is_empty() { String::new() } else { format!("<w:pStyle w:val=\"{style}\"/>") };
        let properties =
            if style.is_empty() && extra.is_empty() { String::new() } else { format!("<w:pPr>{style}{extra}</w:pPr>") };
        format!("<w:p>{properties}{content}</w:p>")
    }

    /// The title, the authors with their affiliations, the date, the
    /// abstract and the keywords.
    fn title_block(&mut self) -> String {
        let meta = &self.paper.meta;
        let mut out = String::new();
        if !meta.title.trim().is_empty() {
            let content = self.inline(meta.title.trim(), "");
            out += &Self::paragraph("Title", "", &content);
        }
        if !meta.authors.is_empty() {
            let several = meta.affiliations.len() > 1;
            let mut content = String::new();
            for (i, author) in meta.authors.iter().enumerate() {
                if i > 0 {
                    content += &Self::text(", ", "");
                }
                content += &self.inline(&author.name, "");
                let mut marks: Vec<String> = vec![];
                if several {
                    marks.extend(
                        author
                            .affiliations
                            .iter()
                            .filter(|&&a| a < meta.affiliations.len())
                            .map(|a| (a + 1).to_string()),
                    );
                }
                if author.corresponding && !author.email.is_empty() {
                    marks.push("*".into());
                }
                content += &Self::text(&marks.join(","), "<w:vertAlign w:val=\"superscript\"/>");
            }
            out += &Self::paragraph("Author", "", &content);
            for (i, affiliation) in meta.affiliations.iter().enumerate() {
                let mut content = String::new();
                if several {
                    content += &Self::text(&(i + 1).to_string(), "<w:vertAlign w:val=\"superscript\"/>");
                }
                content += &self.inline(affiliation, "");
                out += &Self::paragraph("Affiliation", "", &content);
            }
            for author in meta.authors.iter().filter(|a| a.corresponding && !a.email.is_empty()) {
                let content = Self::text("*", "<w:vertAlign w:val=\"superscript\"/>") + &Self::text(&author.email, "");
                out += &Self::paragraph("Affiliation", "", &content);
            }
        }
        if !meta.date.trim().is_empty() {
            let content = self.inline(meta.date.trim(), "");
            out += &Self::paragraph("Date", "", &content);
        }
        if self.paper.layout.title_page && !out.is_empty() {
            out += TITLE_PAGE;
        }
        if !meta.abstract_text.trim().is_empty() {
            let content = Self::text(&format!("{}. ", self.words.abstract_title), "<w:b/>")
                + &self.inline(meta.abstract_text.trim(), "");
            out += &Self::paragraph("Abstract", "", &content);
        }
        if !meta.keywords.is_empty() {
            let content = Self::text(&format!("{} ", self.words.keywords), "<w:b/>")
                + &self.inline(&meta.keywords.join(", "), "");
            out += &Self::paragraph("Abstract", "", &content);
        }
        out
    }

    /// The caption of a figure or a table: its word and number (a `SEQ`
    /// field in the bookmark `@label` refers to), then its text.
    fn caption(&mut self, block: u64, kind: Kind, number: usize, label: &str, caption: &[Run]) -> String {
        let (word, sequence) = match kind {
            Kind::Table => (self.words.table.clone(), "Table"),
            Kind::Listing => (self.words.listing.to_string(), "Listing"),
            _ => (self.words.figure.clone(), "Figure"),
        };
        let roman = kind == Kind::Table && self.paper.layout.roman_tables;
        let (format, shown) =
            if roman { ("ROMAN", deck_core::paper::roman(number)) } else { ("ARABIC", number.to_string()) };
        // Numbered within sections: the number as it is, as equations are.
        let number = match self.numbers.get(&block) {
            Some(within) if kind != Kind::Listing => Self::text(within, ""),
            _ => Self::field(&format!("SEQ {sequence} \\* {format}"), &shown, ""),
        };
        let mut name = Self::text(&format!("{word} "), "") + &number;
        if let Some(target) = self.labels.get(label).cloned() {
            name = self.bookmark(&target.bookmark, &name);
        }
        let text = self.marked_runs(block, caption);
        let separator = if text.is_empty() { "" } else { ": " };
        Self::paragraph("Caption", "", &format!("{name}{}{text}", Self::text(separator, "")))
    }

    /// A paragraph that parts two tables, as small as Word allows.
    const SPACER: &'static str = "<w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"20\" w:lineRule=\"exact\"/><w:rPr><w:sz w:val=\"2\"/></w:rPr></w:pPr></w:p>";

    fn body(&mut self) -> String {
        let paper = self.paper;
        let layout = &paper.layout;
        let column = if layout.columns >= 2 {
            (layout.text_width() - layout.gutter * (f64::from(layout.columns) - 1.0)) / f64::from(layout.columns)
        } else {
            layout.text_width()
        };
        let mut out = String::new();
        let (mut figures, mut tables, mut listings, mut theorems) = (0, 0, 0, 0);
        // The numbering instance of the list being written.
        let mut list: Option<usize> = None;
        // The numbers of its items at each level, so far.
        let mut counts = [0u32; 6];
        // Whether the last thing written is a table: two tables would merge.
        let mut appendices = false;
        let mut table_last = false;
        // The block written last, and where it starts: its comments wrap it.
        let mut last: Option<(u64, usize)> = None;
        let main_matter = paper.main_matter_start().map(|i| paper.blocks[i].id);
        let mut sideways = false;
        let mut across = false;
        for block in &paper.blocks {
            if let Some((id, from)) = last.take() {
                self.mark_block(id, &mut out, from);
            }
            if std::mem::take(&mut sideways) {
                out.push_str(UPRIGHT);
            }
            let wide = block.wide() && !block.landscape() && paper.layout.columns > 1;
            if across && !wide {
                out.push_str(NARROW);
                across = false;
            }
            if block.landscape() {
                out.push_str(SIDEWAYS);
                sideways = true;
            }
            if wide && !across {
                out.push_str(WIDE);
                across = true;
            }
            if main_matter == Some(block.id) {
                // The front matter's section ends here (written once the
                // sections are known).
                out.push_str(MAIN_MATTER);
            }
            last = Some((block.id, out.len()));
            if !matches!(block.kind, BlockKind::ListItem { ordered: true, .. }) {
                list = None;
                counts = [0; 6];
            }
            let was_table = std::mem::replace(&mut table_last, false);
            match &block.kind {
                BlockKind::Heading { level, runs, numbered, label, appendix } => {
                    appendices |= *appendix && *level == 1;
                    let level = (*level).clamp(1, 3);
                    let mut content = self.marked_runs(block.id, runs);
                    if let Some(target) = self.labels.get(label).cloned() {
                        content = self.bookmark(&target.bookmark, &content);
                    }
                    // A heading out of the numbering.
                    let extra = if layout.heading_numbers && !numbered {
                        "<w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"0\"/></w:numPr>".to_string()
                    } else if layout.heading_numbers && appendices {
                        // Lettered: the numbering of the appendices.
                        format!("<w:numPr><w:ilvl w:val=\"{}\"/><w:numId w:val=\"{APPENDICES}\"/></w:numPr>", level - 1)
                    } else {
                        String::new()
                    };
                    out += &Self::paragraph(&format!("Heading{level}"), &extra, &content);
                }
                BlockKind::Paragraph(paragraph) => {
                    let content = self.marked_runs(block.id, &paragraph.runs);
                    out += &Self::paragraph("", "", &content);
                }
                BlockKind::ListItem { level, ordered, runs, start } => {
                    let l = usize::from(*level).min(5);
                    let instance = if *ordered {
                        if let Some(n) = start {
                            // An instance of its own, starting there; the
                            // levels around it go on with their numbers.
                            let mut from = [1u32; 6];
                            for (k, count) in counts.iter().enumerate().take(l) {
                                from[k] = count + 1;
                            }
                            from[l] = *n;
                            self.ordered_lists.push(from);
                            list = Some(FIRST_ORDERED + self.ordered_lists.len() - 1);
                        }
                        *list.get_or_insert_with(|| {
                            self.ordered_lists.push([1; 6]);
                            FIRST_ORDERED + self.ordered_lists.len() - 1
                        })
                    } else {
                        2
                    };
                    if *ordered {
                        counts[l] = start.unwrap_or(counts[l] + 1);
                        counts[l + 1..].fill(0);
                    }
                    let extra = format!(
                        "<w:numPr><w:ilvl w:val=\"{}\"/><w:numId w:val=\"{instance}\"/></w:numPr>",
                        (*level).min(5)
                    );
                    let content = self.marked_runs(block.id, runs);
                    out += &Self::paragraph("ListParagraph", &extra, &content);
                }
                BlockKind::Equation { source, numbered, label } => {
                    let math = self.math(source, true);
                    let target = self.labels.get(label).cloned();
                    if !*numbered {
                        out += &Self::paragraph("Equation", "", &math);
                        continue;
                    }
                    // The number at the right: a row of three cells.
                    let number = match &target {
                        Some(target) => target.number.clone(),
                        None => self.equation_number(block.id),
                    };
                    let mut shown = if layout.equations_by_section {
                        Self::text(&number, "")
                    } else {
                        Self::field("SEQ Equation \\* ARABIC", &number, "")
                    };
                    if let Some(target) = target {
                        shown = self.bookmark(&target.bookmark, &shown);
                    }
                    let side = twips(column * 0.12);
                    let middle = twips(column) - 2 * side;
                    let cell = |width: i64, content: String| {
                        format!("<w:tc><w:tcPr><w:tcW w:w=\"{width}\" w:type=\"dxa\"/><w:vAlign w:val=\"center\"/></w:tcPr>{content}</w:tc>")
                    };
                    // The number at the right, or at the left as the layout says.
                    let left = layout.equation_numbers_left;
                    let numbered_cell = cell(
                        side,
                        Self::paragraph(
                            "Equation",
                            if left { "<w:jc w:val=\"left\"/>" } else { "<w:jc w:val=\"right\"/>" },
                            &format!("{}{shown}{}", Self::text("(", ""), Self::text(")", "")),
                        ),
                    );
                    if was_table {
                        out += Self::SPACER;
                    }
                    let _ = write!(
                        out,
                        "<w:tbl><w:tblPr><w:tblW w:w=\"{}\" w:type=\"dxa\"/><w:tblLayout w:type=\"fixed\"/><w:tblCellMar><w:left w:w=\"0\" w:type=\"dxa\"/><w:right w:w=\"0\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr><w:tblGrid><w:gridCol w:w=\"{side}\"/><w:gridCol w:w=\"{middle}\"/><w:gridCol w:w=\"{side}\"/></w:tblGrid><w:tr>{}{}{}</w:tr></w:tbl>",
                        twips(column),
                        if left { numbered_cell.clone() } else { cell(side, Self::paragraph("Equation", "", "")) },
                        cell(middle, Self::paragraph("Equation", "", &math)),
                        if left { cell(side, Self::paragraph("Equation", "", "")) } else { numbered_cell.clone() },
                    );
                    table_last = true;
                }
                BlockKind::Figure { caption, label, width, panels, .. } if !panels.is_empty() => {
                    figures += 1;
                    // The panels side by side in a table without borders,
                    // each with its letter and caption under it.
                    let row = panels.len().min(4);
                    let fraction = width.unwrap_or(1.0) / row as f64 * 0.95;
                    let cell = (column * 20.0 / row as f64).round() as i64;
                    let mut table = String::from(
                        "<w:tbl><w:tblPr><w:tblW w:w=\"0\" w:type=\"auto\"/><w:jc w:val=\"center\"/><w:tblLayout w:type=\"fixed\"/></w:tblPr><w:tblGrid>",
                    );
                    for _ in 0..row {
                        table += &format!("<w:gridCol w:w=\"{cell}\"/>");
                    }
                    table += "</w:tblGrid>";
                    let pieces = block.pieces();
                    for (r, chunk) in panels.chunks(row).enumerate() {
                        table += "<w:tr>";
                        for (c, panel) in chunk.iter().enumerate() {
                            let k = r * row + c;
                            let picture = match self.picture(&panel.src, Some(fraction), column, "", None) {
                                Ok(drawing) => drawing,
                                Err(e) => {
                                    self.warn(format!("figure {}: {e}: its place is kept", panel.src));
                                    Self::text(&format!("[{}]", panel.src), "<w:i/>")
                                }
                            };
                            let mut letter = Self::text(&format!("({})", panel_letter(k)), "");
                            if let Some(target) = self.labels.get(&panel.label).cloned() {
                                letter = self.bookmark(&target.bookmark, &letter);
                            }
                            let base = pieces.get(k + 1).map_or(0, |p| p.0);
                            let text = self.marked_piece(block.id, base, &panel.caption);
                            let space = if text.is_empty() { "" } else { " " };
                            table += &format!(
                                "<w:tc><w:tcPr><w:tcW w:w=\"{cell}\" w:type=\"dxa\"/><w:vAlign w:val=\"bottom\"/></w:tcPr>{}{}</w:tc>",
                                Self::paragraph("Figure", "", &picture),
                                Self::paragraph("Caption", "<w:jc w:val=\"center\"/>", &format!("{letter}{}{text}", Self::text(space, "")))
                            );
                        }
                        table += "</w:tr>";
                    }
                    table += "</w:tbl>";
                    out += &table;
                    out += &self.caption(block.id, Kind::Figure, figures, label, caption);
                }
                BlockKind::Figure { src, caption, label, width, alt, crop, .. } => {
                    figures += 1;
                    match self.picture(src, *width, column, alt, *crop) {
                        Ok(drawing) => out += &Self::paragraph("Figure", "", &drawing),
                        Err(e) => {
                            self.warn(format!("figure {src}: {e}: its place is kept"));
                            out += &Self::paragraph("Figure", "", &Self::text(&format!("[{src}]"), "<w:i/>"));
                        }
                    }
                    out += &self.caption(block.id, Kind::Figure, figures, label, caption);
                }
                BlockKind::Table { rows, header, align, spans, widths, caption, label, .. } => {
                    tables += 1;
                    let caption_len = caption.iter().map(|r| r.text.chars().count()).sum::<usize>();
                    let caption = self.caption(block.id, Kind::Table, tables, label, caption);
                    if layout.table_caption_above {
                        out += &caption;
                    } else if was_table {
                        out += Self::SPACER;
                    }
                    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
                    let mut table = String::from(
                        "<w:tbl><w:tblPr><w:tblW w:w=\"0\" w:type=\"auto\"/><w:jc w:val=\"center\"/><w:tblBorders><w:top w:val=\"single\" w:sz=\"8\" w:space=\"0\" w:color=\"000000\"/><w:bottom w:val=\"single\" w:sz=\"8\" w:space=\"0\" w:color=\"000000\"/></w:tblBorders><w:tblCellMar><w:left w:w=\"120\" w:type=\"dxa\"/><w:right w:w=\"120\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr><w:tblGrid>",
                    );
                    // A column of a set width: that share of the text's, in twentieths of a point.
                    let twips =
                        |c: usize| widths.get(c).filter(|w| **w > 0.0).map(|w| (f64::from(*w) * column * 20.0).round());
                    for c in 0..columns {
                        let _ = write!(table, "<w:gridCol w:w=\"{}\"/>", twips(c).unwrap_or(1800.0));
                    }
                    table += "</w:tblGrid>";
                    // Ruled round every cell.
                    if layout.table_grid {
                        table = table.replacen("</w:tblBorders>", &format!("{GRID_BORDERS}</w:tblBorders>"), 1);
                    }
                    // Where each cell starts in the table's text.
                    let mut at = caption_len;
                    for (i, row) in rows.iter().enumerate() {
                        let head = *header && i == 0 && rows.len() > 1;
                        table += if head { "<w:tr><w:trPr><w:tblHeader/></w:trPr>" } else { "<w:tr>" };
                        for column in 0..columns {
                            let content = match row.get(column) {
                                Some(cell) => {
                                    at += 1;
                                    let content = self.marked_piece(block.id, at, cell);
                                    at += cell.iter().map(|r| r.text.chars().count()).sum::<usize>();
                                    content
                                }
                                None => String::new(),
                            };
                            let merge = spans.iter().find(|s| s.contains(i, column));
                            if merge.is_some_and(|s| column != s.column) {
                                continue;
                            }
                            let mut merged = String::new();
                            if let Some(s) = merge {
                                if s.columns > 1 {
                                    let _ = write!(merged, "<w:gridSpan w:val=\"{}\"/>", s.columns);
                                }
                                if s.rows > 1 {
                                    merged += if i == s.row { "<w:vMerge w:val=\"restart\"/>" } else { "<w:vMerge/>" };
                                }
                            }
                            let content = if merge.is_some_and(|s| i != s.row) { String::new() } else { content };
                            let width = match twips(column) {
                                Some(w) if merge.is_none_or(|s| s.columns == 1) => {
                                    format!("<w:tcW w:w=\"{w}\" w:type=\"dxa\"/>")
                                }
                                _ => "<w:tcW w:w=\"0\" w:type=\"auto\"/>".to_string(),
                            };
                            let border = if head {
                                "<w:tcBorders><w:bottom w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/></w:tcBorders>"
                            } else {
                                ""
                            };
                            let _ = write!(
                                table,
                                "<w:tc><w:tcPr>{width}{merged}{border}</w:tcPr>{}</w:tc>",
                                Self::paragraph(
                                    "TableText",
                                    match align.get(column) {
                                        Some(deck_core::model::Align::Center) => "<w:jc w:val=\"center\"/>",
                                        Some(deck_core::model::Align::Right) => "<w:jc w:val=\"right\"/>",
                                        _ => "",
                                    },
                                    &content
                                )
                            );
                        }
                        table += "</w:tr>";
                    }
                    table += "</w:tbl>";
                    out += &table;
                    if layout.table_caption_above {
                        table_last = true;
                    } else {
                        out += &caption;
                    }
                }
                BlockKind::Quote { runs } => {
                    let content = self.runs(runs);
                    out += &Self::paragraph("Quote", "", &content);
                }
                // A paragraph style of the document's own, of that name.
                BlockKind::Styled { style, runs } => {
                    let content = self.runs(runs);
                    out += &Self::paragraph(style, "", &content);
                }
                BlockKind::Theorem { kind, name, runs, label } => {
                    let language = &self.paper.meta.language;
                    let name = if name.trim().is_empty() { String::new() } else { format!(" ({})", name.trim()) };
                    let head = if kind == "proof" {
                        let word = if name.is_empty() {
                            deck_core::paper::theorem_word(kind, language)
                        } else {
                            name.trim().trim_matches(['(', ')']).to_string()
                        };
                        Self::text(&format!("{word}. "), "<w:i/>")
                    } else {
                        theorems += 1;
                        let word = deck_core::paper::theorem_word(kind, language);
                        // One sequence for them all, as on the page.
                        let mut number = Self::text(&format!("{word} "), "<w:b/>")
                            + &Self::field("SEQ Theorem \\* ARABIC", &theorems.to_string(), "<w:b/>");
                        if let Some(target) = self.labels.get(label).cloned() {
                            number = self.bookmark(&target.bookmark, &number);
                        }
                        number + &Self::text(&format!("{name}. "), "<w:b/>")
                    };
                    let slanted = matches!(kind.as_str(), "theorem" | "lemma" | "proposition" | "corollary");
                    let runs: Vec<Run> =
                        runs.iter().map(|r| Run { italic: r.italic != slanted, ..r.clone() }).collect();
                    let mut content = head + &self.marked_runs(block.id, &runs);
                    if kind == "proof" {
                        content += &Self::text("\u{a0}\u{220e}", "");
                    }
                    out += &Self::paragraph("Normal", "", &content);
                }
                BlockKind::Code { source, caption, label, .. } => {
                    listings += 1;
                    let source = source.trim_end_matches('\n');
                    for line in source.split('\n') {
                        let line = line.replace('\t', "    ");
                        out += &Self::paragraph("SourceCode", "", &Self::text(&line, ""));
                    }
                    out += &self.caption(block.id, Kind::Listing, listings, label, caption);
                }
                BlockKind::Raw { typst, .. } if deck_core::paper::is_page_break(typst) => {
                    out += "<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>";
                }
                BlockKind::Raw { typst, .. } => match (deck_core::paper::notation_list(typst), contents_list(typst)) {
                    (Some((notations, title)), _) => out += &self.notation_list(notations, title),
                    (_, Some((kind, title))) => out += &self.contents(kind, title),
                    _ if deck_core::paper::is_index(typst) => out += &self.index(),
                    _ => self.warn("a block of Typst markup is left out: Word has nothing to read it".into()),
                },
            }
        }
        if let Some((id, from)) = last {
            self.mark_block(id, &mut out, from);
        }
        if table_last {
            out += Self::SPACER;
        }
        if sideways {
            out.push_str(UPRIGHT);
        }
        if across {
            out.push_str(NARROW);
        }
        out
    }

    /// The number of a numbered equation without a label.
    fn equation_number(&self, id: u64) -> String {
        let layout = &self.paper.layout;
        let (mut section, mut count) = (0, 0);
        let start = self.paper.appendix_start();
        let mut appendices = false;
        for (index, block) in self.paper.blocks.iter().enumerate() {
            if start == Some(index) {
                (section, appendices) = (0, true);
            }
            match &block.kind {
                BlockKind::Heading { level: 1, numbered: true, .. } if layout.heading_numbers => {
                    section += 1;
                    if layout.equations_by_section {
                        count = 0;
                    }
                }
                BlockKind::Equation { numbered: true, .. } => count += 1,
                _ => {}
            }
            if block.id == id {
                break;
            }
        }
        if layout.equations_by_section && appendices {
            format!("{}.{count}", deck_core::paper::appendix_letter(section))
        } else if layout.equations_by_section {
            format!("{section}.{count}")
        } else {
            count.to_string()
        }
    }

    /// The reference list: the entries cited, numbered in the order of
    /// their citation, or by author.
    fn reference_list(&mut self) -> String {
        let Some(bibliography) = self.bibliography.clone() else { return String::new() };
        if self.cited.is_empty() {
            return String::new();
        }
        self.warn(format!(
            "the citations and the reference list are written as text, {}: Word has no citation styles",
            if self.author_year { "by author and year" } else { "numbered" }
        ));
        let mut keys = self.cited.clone();
        if self.author_year {
            keys.sort_by_key(|key| {
                bibliography.entry(key).map(|e| e.first_author().to_lowercase()).unwrap_or_default()
            });
        }
        let extra = "<w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"0\"/></w:numPr>";
        let mut out = Self::paragraph("Heading1", extra, &Self::text(self.words.references, ""));
        for (i, key) in keys.iter().enumerate() {
            let Some(entry) = bibliography.entry(key) else { continue };
            let mut content = String::new();
            if !self.author_year {
                content += &Self::text(&format!("[{}]\t", i + 1), "");
            }
            for (text, italic) in reference(entry) {
                content += &Self::text(&text, if italic { "<w:i/>" } else { "" });
            }
            let content = self.bookmark(&cite_bookmark(key), &content);
            out += &Self::paragraph("Bibliography", "", &content);
        }
        out
    }

    /// A table of contents, or the list of the figures or of the tables:
    /// a `TOC` field under its title, showing the headings (the captions)
    /// without their pages until Word updates it.
    fn contents(&mut self, kind: Contents, title: Option<String>) -> String {
        let title = title.unwrap_or_else(|| kind.title(&self.paper.meta.language).to_string());
        let mut out = String::new();
        if !title.trim().is_empty() {
            let content = self.inline(title.trim(), "");
            out += &Self::paragraph("TOCHeading", "", &content);
        }
        let instruction = match kind {
            Contents::Sections => "TOC \\o \"1-3\" \\h \\z \\u",
            Contents::Figures => "TOC \\h \\z \\c \"Figure\"",
            Contents::Tables => "TOC \\h \\z \\c \"Table\"",
        };
        let (mut figures, mut tables) = (0, 0);
        let mut entries: Vec<(String, String)> = vec![];
        for block in &self.paper.blocks {
            match (&block.kind, kind) {
                (BlockKind::Heading { level, .. }, Contents::Sections) if *level <= 3 => {
                    entries.push((format!("TOC{level}"), block.text()));
                }
                (BlockKind::Figure { .. }, _) => {
                    figures += 1;
                    if kind == Contents::Figures {
                        entries.push((
                            "TableofFigures".into(),
                            format!("{} {figures}: {}", self.words.figure, block.text()),
                        ));
                    }
                }
                (BlockKind::Table { caption, .. }, _) => {
                    tables += 1;
                    if kind == Contents::Tables {
                        let caption: String = caption.iter().map(|r| r.text.as_str()).collect();
                        entries.push(("TableofFigures".into(), format!("{} {tables}: {caption}", self.words.table)));
                    }
                }
                _ => {}
            }
        }
        if entries.is_empty() {
            entries.push(("TOC1".into(), String::new()));
        }
        let begin = format!(
            "<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> {instruction} </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r>"
        );
        let last = entries.len() - 1;
        for (i, (style, text)) in entries.iter().enumerate() {
            let mut content = if i == 0 { begin.clone() } else { String::new() };
            content += &Self::text(text.trim(), "");
            if i == last {
                content += "<w:r><w:fldChar w:fldCharType=\"end\"/></w:r>";
            }
            out += &Self::paragraph(style, "", &content);
        }
        out
    }

    /// The list of the notations (symbol, description, units) or of the
    /// acronyms (short and long forms), by group, under its title: a
    /// table without borders, as the page shows it.
    fn notation_list(&mut self, notations: bool, title: Option<String>) -> String {
        let Some(set) = self.notations.clone() else {
            self.warn("a list of notations is left out: the document has no notations".into());
            return String::new();
        };
        let (language, default) = (self.notation_language.clone(), set.default_language().to_string());
        let text = |t: &deck_core::notations::Translated| {
            t.resolve(&language, &default).map(|r| r.typst.clone()).unwrap_or_default()
        };
        let mut out = String::new();
        let title = title.unwrap_or_else(|| if notations { "Nomenclature" } else { "Acronyms" }.into());
        if !title.trim().is_empty() {
            let extra = "<w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"0\"/></w:numPr>";
            let content = self.inline(title.trim(), "");
            out += &Self::paragraph("Heading1", extra, &content);
        }
        let cell = |content: &str, span: usize| {
            let span = if span > 1 { format!("<w:gridSpan w:val=\"{span}\"/>") } else { String::new() };
            format!(
                "<w:tc><w:tcPr><w:tcW w:w=\"0\" w:type=\"auto\"/>{span}</w:tcPr>{}</w:tc>",
                Self::paragraph("TableText", "", content)
            )
        };
        let mut rows = String::new();
        for section in set.list(notations) {
            let heading = section.title.map(&text).unwrap_or_default();
            if !heading.trim().is_empty() {
                let style = if section.depth == 0 { "<w:b/>" } else { "<w:i/>" };
                let content = self.inline(heading.trim(), style);
                rows += &format!("<w:tr>{}</w:tr>", cell(&content, 3));
            }
            for n in section.notations {
                let mut call = flat_name(&n.name);
                if n.arguments > 0 {
                    call = format!("{call}({})", vec!["dot.c"; n.arguments as usize].join(", "));
                }
                let symbol = self.math(&call, false);
                let description = self.inline(text(&n.description).trim(), "");
                let units = self.inline(n.units.typst.trim(), "");
                rows += &format!("<w:tr>{}{}{}</w:tr>", cell(&symbol, 1), cell(&description, 1), cell(&units, 1));
            }
            for a in section.acronyms {
                let short = self.inline(text(&a.short).trim(), "");
                let (long, about) = (text(&a.long), text(&a.description));
                let long = if about.trim().is_empty() { long } else { format!("{}: {}", long.trim(), about.trim()) };
                let long = self.inline(long.trim(), "");
                rows += &format!("<w:tr>{}{}</w:tr>", cell(&short, 1), cell(&long, 2));
            }
        }
        if rows.is_empty() {
            return out;
        }
        out += "<w:tbl><w:tblPr><w:tblW w:w=\"5000\" w:type=\"pct\"/><w:tblCellMar><w:left w:w=\"0\" w:type=\"dxa\"/><w:right w:w=\"240\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr><w:tblGrid><w:gridCol w:w=\"1400\"/><w:gridCol w:w=\"6000\"/><w:gridCol w:w=\"1400\"/></w:tblGrid>";
        out += &rows;
        out += "</w:tbl>";
        out += Self::SPACER;
        out
    }

    /// A running head or foot: its three parts at the left, the centre
    /// and the right, its fields as Word's.
    fn running(&mut self, running: &Running, style: &str) -> String {
        if running.is_empty() {
            return String::new();
        }
        let meta = &self.paper.meta;
        let authors = meta.authors.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ");
        let part = |text: &str| {
            let mut out = String::new();
            let mut rest = text;
            let mut plain = String::new();
            'text: while !rest.is_empty() {
                for (field, value) in [
                    ("{title}", Ok(meta.title.as_str())),
                    ("{authors}", Ok(authors.as_str())),
                    ("{section}", Err("STYLEREF \"heading 1\"")),
                    ("{pages}", Err("NUMPAGES")),
                    ("{page}", Err("PAGE")),
                ] {
                    if let Some(after) = rest.strip_prefix(field) {
                        match value {
                            Ok(text) => plain.push_str(text),
                            Err(instruction) => {
                                out += &Self::text(&plain, "");
                                plain.clear();
                                out += &Self::field(instruction, if field == "{section}" { "" } else { "1" }, "");
                            }
                        }
                        rest = after;
                        continue 'text;
                    }
                }
                let c = rest.chars().next().unwrap_or(' ');
                plain.push(c);
                rest = &rest[c.len_utf8()..];
            }
            out + &Self::text(&plain, "")
        };
        let tab = "<w:r><w:tab/></w:r>";
        let content = format!("{}{tab}{}{tab}{}", part(&running.left), part(&running.center), part(&running.right));
        Self::paragraph(style, "", &content)
    }

    // ----- pictures -----

    /// The drawing of a figure's file, `fraction` of the column wide, cut
    /// by `crop` (points off its left, bottom, right and top edges).
    fn picture(
        &mut self,
        src: &str,
        fraction: Option<f64>,
        column: f64,
        alt: &str,
        crop: Option<[f64; 4]>,
    ) -> Result<String, String> {
        let relative = Path::new(src);
        if src.is_empty() || !relative.components().all(|c| matches!(c, Component::Normal(_))) {
            return Err("its file is not in the document's folder".into());
        }
        let source = self.dir.join(relative);
        if !source.is_file() {
            return Err("its file is missing".into());
        }
        let name = src.to_lowercase();
        let extension = name.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
        let (bytes, extension, natural) = match extension {
            "png" | "jpg" | "jpeg" | "gif" => {
                let bytes = std::fs::read(&source).map_err(|e| e.to_string())?;
                let (w, h) = deck_core::transfer::image_size(&bytes).ok_or("its size cannot be read")?;
                (bytes, if extension == "jpg" { "jpeg" } else { extension }, (f64::from(w), f64::from(h)))
            }
            "svg" | "typ" => {
                let text = std::fs::read_to_string(&source).map_err(|e| e.to_string())?;
                // A Typst figure is typeset in the width it is given, as on the page.
                let room = if extension == "typ" { column * fraction.unwrap_or(1.0).clamp(0.01, 1.0) } else { column };
                let (bytes, w, h) = self.drawn(extension, &text, room)?;
                (bytes, "png", (w, h))
            }
            _ if name.ends_with(".fig.json") => {
                let text = std::fs::read_to_string(&source).map_err(|e| e.to_string())?;
                let (bytes, w, h) = self.drawn("fig.json", &text, column)?;
                (bytes, "png", (w, h))
            }
            other => {
                return Err(format!("Word reads no .{other} picture here (PNG, JPEG, GIF, SVG and Typst figures)"))
            }
        };
        if natural.0 <= 0.0 || natural.1 <= 0.0 {
            return Err("it is empty".into());
        }
        // Word's crop: thousandths of a percent of the picture's size, off
        // each edge; the part left keeps its proportions.
        let [left, bottom, right, top] = crop.unwrap_or_default().map(|v| v.max(0.0));
        let cut = |a: f64, b: f64, whole: f64| ((a / whole).min(0.45), (b / whole).min(0.45));
        let ((l, r), (t, b)) = (cut(left, right, natural.0), cut(top, bottom, natural.1));
        let shown = (natural.0 * (1.0 - l - r), natural.1 * (1.0 - t - b));
        let width = match fraction {
            Some(_) if extension == "png" && name.ends_with(".typ") => shown.0.min(column),
            Some(fraction) => column * fraction.clamp(0.01, 1.0),
            None => shown.0.min(column),
        };
        let height = width * shown.1 / shown.0;
        let source_rect = if l + r + t + b > 0.0 {
            let k = |v: f64| (v * 100_000.0).round() as i64;
            format!("<a:srcRect l=\"{}\" t=\"{}\" r=\"{}\" b=\"{}\"/>", k(l), k(t), k(r), k(b))
        } else {
            String::new()
        };
        let index = self.pictures.len() + 1;
        self.pictures.push(Picture { name: format!("image{index}.{extension}"), bytes });
        self.drawings += 1;
        let id = self.drawings;
        let (cx, cy) = (emu(width), emu(height));
        Ok(format!(
            "<w:r><w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\"><wp:extent cx=\"{cx}\" cy=\"{cy}\"/><wp:docPr id=\"{id}\" name=\"Picture {id}\" descr=\"{}\"/><wp:cNvGraphicFramePr><a:graphicFrameLocks noChangeAspect=\"1\"/></wp:cNvGraphicFramePr><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic><pic:nvPicPr><pic:cNvPr id=\"{id}\" name=\"{}\"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed=\"rIdImage{index}\"/>{source_rect}<a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>",
            xml(if alt.trim().is_empty() { src } else { alt.trim() }),
            xml(src),
        ))
    }

    #[cfg(not(feature = "typst"))]
    fn drawn(&mut self, extension: &str, _text: &str, _column: f64) -> Result<(Vec<u8>, f64, f64), String> {
        Err(format!(
            "Word reads no .{extension} file, and this build cannot draw it (deck-convert's typst feature does)"
        ))
    }

    /// An SVG picture or a Typst figure as a PNG, with its size in points.
    #[cfg(feature = "typst")]
    fn drawn(&mut self, extension: &str, text: &str, column: f64) -> Result<(Vec<u8>, f64, f64), String> {
        let layout = &self.paper.layout;
        let engine = self.engine.get_or_insert_with(|| deck_typst::Engine::for_deck(self.dir));
        let svg = if extension == "fig.json" {
            let dir = self.dir;
            engine.drawing_svg(self.paper, text, |name| std::fs::read(dir.join(name)).ok())?
        } else if extension == "typ" {
            let defaults = deck_core::TextDefaults { font: layout.font.clone(), size: Some(layout.size), color: None };
            let image = engine
                .render_figure(&self.paper.math_preamble, text, column.max(72.0), &defaults)
                .map_err(|e| format!("Typst cannot typeset it ({e})"))?;
            format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{w}" height="{h}" viewBox="0 0 {w} {h}">{}</svg>"#,
                image.content,
                w = image.width,
                h = image.height
            )
        } else {
            text.to_string()
        };
        let literal = svg.replace('\\', "\\\\").replace('"', "\\\"");
        let page = format!(
            "#set page(width: auto, height: auto, margin: 0pt, fill: none)\n#image(bytes(\"{literal}\"), format: \"svg\")\n"
        );
        engine.render_png(&page).map_err(|e| format!("it cannot be drawn ({e})"))
    }
}

/// The bookmark of an entry of the reference list.
/// A locator as CSL has it: `p. 12` is page `12`, `chap. 3` chapter `3`;
/// other text is a page given as it is. `None` for none.
fn csl_locator(locator: &str) -> Option<(&'static str, String)> {
    let locator = locator.trim();
    if locator.is_empty() {
        return None;
    }
    for (prefix, label) in
        [("pp.", "page"), ("p.", "page"), ("chap.", "chapter"), ("sec.", "section"), ("§", "section")]
    {
        if let Some(rest) = locator.strip_prefix(prefix) {
            return Some((label, rest.trim().to_string()));
        }
    }
    Some(("page", locator.to_string()))
}

fn cite_bookmark(key: &str) -> String {
    let safe: String = key.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).take(30).collect();
    format!("_Cite_{safe}")
}

/// A BibTeX value as text: without braces and the usual TeX escapes.
fn clean(value: &str) -> String {
    let mut out = String::new();
    let mut chars = value.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' | '}' => {}
            '~' => out.push('\u{a0}'),
            '-' if chars.peek() == Some(&'-') => {
                chars.next();
                if chars.peek() == Some(&'-') {
                    chars.next();
                    out.push('—');
                } else {
                    out.push('–');
                }
            }
            '\\' => match chars.peek() {
                Some(&next) if "&%$#_{}".contains(next) => {
                    out.push(next);
                    chars.next();
                }
                // An accent command (`\'e`): the letter is kept.
                Some(&next) if "'`^\"~=.".contains(next) => {
                    chars.next();
                }
                _ => {}
            },
            c => out.push(c),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A BibTeX entry as a CSL item, the data Zotero and Mendeley keep in a
/// citation.
fn csl(entry: &Entry) -> serde_json::Value {
    use serde_json::{json, Map, Value};
    let kind = match entry.kind.as_str() {
        "article" => "article-journal",
        "book" | "booklet" => "book",
        "inproceedings" | "conference" | "proceedings" => "paper-conference",
        "incollection" | "inbook" => "chapter",
        "phdthesis" | "mastersthesis" | "thesis" => "thesis",
        "techreport" | "report" => "report",
        "online" | "electronic" => "webpage",
        _ => "document",
    };
    let mut item = Map::new();
    item.insert("id".into(), json!(entry.key));
    item.insert("type".into(), json!(kind));
    item.insert("citation-key".into(), json!(entry.key));
    for role in ["author", "editor"] {
        let Some(value) = entry.get(role) else { continue };
        let names: Vec<Value> = value
            .split(" and ")
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .map(|name| {
                if name.starts_with('{') && name.ends_with('}') {
                    return json!({ "literal": clean(name) });
                }
                match name.split_once(',') {
                    Some((family, given)) => json!({ "family": clean(family), "given": clean(given) }),
                    None => match name.rsplit_once(' ') {
                        Some((given, family)) => json!({ "family": clean(family), "given": clean(given) }),
                        None => json!({ "family": clean(name) }),
                    },
                }
            })
            .collect();
        item.insert(role.into(), Value::Array(names));
    }
    let container = if kind == "article-journal" { "journal" } else { "booktitle" };
    for (bib, csl) in [
        ("title", "title"),
        (container, "container-title"),
        ("volume", "volume"),
        ("number", "issue"),
        ("pages", "page"),
        ("publisher", "publisher"),
        ("address", "publisher-place"),
        ("school", "publisher"),
        ("institution", "publisher"),
        ("doi", "DOI"),
        ("url", "URL"),
        ("isbn", "ISBN"),
        ("note", "note"),
        ("howpublished", "container-title"),
    ] {
        if let Some(value) = entry.get(bib) {
            let value = clean(value);
            if !value.is_empty() && !item.contains_key(csl) {
                item.insert(csl.into(), json!(if csl == "page" { value.replace(['–', '—'], "-") } else { value }));
            }
        }
    }
    let year = clean(entry.get("year").or_else(|| entry.get("date")).unwrap_or(""));
    let year: String = year.chars().take_while(char::is_ascii_digit).collect();
    if let Ok(year) = year.parse::<i64>() {
        item.insert("issued".into(), json!({ "date-parts": [[year]] }));
    }
    Value::Object(item)
}

/// The names of a BibTeX list of people, given name first.
fn people(value: &str) -> String {
    let names: Vec<String> = value
        .split(" and ")
        .map(|name| match name.split_once(',') {
            Some((family, given)) => format!("{} {}", clean(given), clean(family)),
            None => clean(name),
        })
        .filter(|name| !name.trim().is_empty())
        .collect();
    match names.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// An entry of the reference list, as pieces of text with whether each
/// is in italics.
fn reference(entry: &Entry) -> Vec<(String, bool)> {
    let get = |name: &str| entry.get(name).map(clean).filter(|v| !v.is_empty());
    let mut out: Vec<(String, bool)> = vec![];
    if let Some(authors) = entry.get("author").or_else(|| entry.get("editor")).map(people).filter(|a| !a.is_empty()) {
        out.push((format!("{authors}. "), false));
    }
    let container = get("journal").or_else(|| get("booktitle")).or_else(|| get("series"));
    if let Some(title) = get("title") {
        // A book's title is the work; an article's is in its journal.
        out.push((format!("{title}. "), container.is_none()));
    }
    let mut details = vec![];
    if let Some(volume) = get("volume") {
        details.push(match get("number") {
            Some(number) => format!("{volume}({number})"),
            None => volume,
        });
    }
    if let Some(pages) = get("pages") {
        details.push(pages);
    }
    for field in ["publisher", "school", "institution", "address"] {
        details.extend(get(field));
    }
    details.extend(get("year").or_else(|| get("date")));
    match container {
        Some(container) => {
            out.push((container, true));
            if !details.is_empty() {
                out.push((format!(", {}.", details.join(", ")), false));
            } else {
                out.push((".".into(), false));
            }
        }
        None if !details.is_empty() => out.push((format!("{}.", details.join(", ")), false)),
        None => {}
    }
    if let Some(doi) = get("doi") {
        out.push((format!(" doi:{doi}"), false));
    } else if let Some(url) = get("url") {
        out.push((format!(" {url}"), false));
    }
    if out.is_empty() {
        out.push((entry.key.clone(), false));
    }
    out
}

#[cfg(test)]
mod tests;

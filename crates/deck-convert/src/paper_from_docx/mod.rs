//! Word documents (`.docx`) read into written documents.
//!
//! The body of `word/document.xml` is read paragraph by paragraph, after
//! the styles the paragraphs use:
//!
//! - headings by their outline level (`heading 1`…), numbered when Word
//!   numbers them; lettered ones, or titled "Appendix", start the
//!   appendices;
//! - `Title`, and the title block decker's Word export writes (`Author`,
//!   `Affiliation`, `Date`, `Abstract`); a paragraph starting with
//!   "Abstract" or "Keywords" fills the title block too;
//! - lists by their numbering (bullets or numbers, with their levels);
//! - equations (`m:oMathPara`, alone or numbered with "(1)" after a tab
//!   or in a table, as Word writes them) converted to Typst, and the
//!   formulas in the text;
//! - pictures as figures, with the caption next to them (`Caption`),
//!   tables likewise; charts as Typst figures holding their data
//!   (`figures/chart1.typ`, see [`chart`]), SmartArt likewise with its
//!   text (see [`smartart`]);
//! - footnotes as `^[…]`, cross-references (`REF` fields to bookmarks) as
//!   `@label`;
//! - citations of Zotero, Mendeley, EndNote and Word's own manager as `@key` with their entries in
//!   `typst/references.bib`; a reference list typed as text becomes
//!   entries that keep their text, and its numbers `[1]` in the text
//!   citations;
//! - the page (size, margins, columns), the font and the language.
//!
//! A table of contents (or list of figures, of tables) Word made becomes
//! decker's, which Typst fills. What has no place in the structure (text
//! boxes) is reported.

mod chart;
pub mod cite;
mod comments;
pub mod omml;
mod smartart;

use std::collections::{HashMap, HashSet};
use std::path::Path;

use roxmltree::{Document, Node};

use deck_core::cite::Bibliography;
use deck_core::model::{Align, Color, Paragraph, Revision, RevisionKind, Run, Script};
use deck_core::paper::{contents_list, tidy_spans, BlockKind, Contents, Panel, Paper, Span, PAPER_FILE};

use crate::pptx::package::Package;
use omml::{Converter, NS_M, NS_W};

const NS_R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const NS_A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const NS_WP: &str = "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing";
const NS_V: &str = "urn:schemas-microsoft-com:vml";
const DOCUMENT: &str = "word/document.xml";
const EMU_PER_PT: f64 = 12700.0;

/// The start and the end of a reference or a citation in a text, until
/// the labels and the keys are known: `\u{E000}R name \u{E002} shown
/// \u{E001}`, `\u{E000}C key \u{E001}`.
const OPEN: char = '\u{E000}';
const CLOSE: char = '\u{E001}';
const SHOWN: char = '\u{E002}';

/// What a Word document became.
#[derive(Debug, Default)]
pub struct DocxImport {
    pub paper: Paper,
    /// The files to write in the document's folder: pictures, the
    /// bibliography.
    pub files: Vec<(String, Vec<u8>)>,
    /// What was not carried, or is to check, one sentence each.
    pub warnings: Vec<String>,
}

/// Reads the Word document `docx` and writes it as a document folder in
/// `out` (which must not hold a document already).
pub fn import_document(docx: &Path, out: &Path) -> Result<DocxImport, String> {
    let import = read_docx(docx)?;
    if out.join(PAPER_FILE).exists() {
        return Err(format!("{} already holds a document", out.display()));
    }
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    for (name, bytes) in &import.files {
        let path = out.join(name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    std::fs::write(out.join(PAPER_FILE), deck_core::paper::markdown::to_markdown(&import.paper))
        .map_err(|e| format!("{}: {e}", out.display()))?;
    Ok(import)
}

/// Reads a Word document.
pub fn read_docx(docx: &Path) -> Result<DocxImport, String> {
    let package = Package::open(docx).map_err(|e| format!("{e:#}"))?;
    let xml =
        package.xml(DOCUMENT).map_err(|_| "This is not a Word document: it has no word/document.xml.".to_string())?;
    let document = Document::parse(&xml).map_err(|e| format!("word/document.xml: {e}"))?;
    let mut reader = Reader::new(&package);
    reader.footnotes(&package);
    reader.hyperlinks = external_links(&package, DOCUMENT);
    let body = document
        .root_element()
        .children()
        .find(|n| n.has_tag_name((NS_W, "body")))
        .ok_or("word/document.xml has no body")?;
    reader.layout(body);
    reader.blocks(body);
    reader.finish();
    reader.paper.tidy_list_starts();
    let defined = deck_core::paper::define_styles(&mut reader.paper);
    if !defined.is_empty() {
        reader.warnings.push(crate::paper_from_latex::styles_defined(&defined));
    }
    // Word was recording the edits as tracked changes: decker goes on.
    if let Ok(settings) = package.xml("word/settings.xml") {
        if let Ok(settings) = Document::parse(&settings) {
            reader.paper.meta.track_changes = settings
                .descendants()
                .find(|n| n.has_tag_name((NS_W, "trackRevisions")))
                .is_some_and(|n| !matches!(attr(n, "val"), Some("0" | "false" | "off")));
            // How footnotes are numbered: Word's numerals for them.
            let format = settings
                .descendants()
                .filter(|n| n.has_tag_name((NS_W, "numFmt")))
                .find(|n| n.parent().is_some_and(|p| p.has_tag_name((NS_W, "footnotePr"))))
                .and_then(|n| attr(n, "val"));
            reader.paper.layout.footnote_numbering = match format {
                Some("chicago") => "*",
                Some("lowerLetter") => "a",
                Some("upperLetter") => "A",
                Some("lowerRoman") => "i",
                Some("upperRoman") => "I",
                _ => "1",
            }
            .into();
            // Words hyphenated, or not (Word's default).
            reader.paper.layout.hyphenate = settings
                .descendants()
                .find(|n| n.has_tag_name((NS_W, "autoHyphenation")))
                .is_some_and(|n| !matches!(attr(n, "val"), Some("0" | "false" | "off")));
            // Mirrored margins: a two-sided document.
            reader.paper.layout.two_sided = settings
                .descendants()
                .find(|n| n.has_tag_name((NS_W, "mirrorMargins")))
                .is_some_and(|n| !matches!(attr(n, "val"), Some("0" | "false" | "off")));
        }
    }
    // Word's watermark: WordArt in a header, named so.
    for part in ["word/header1.xml", "word/header2.xml", "word/header3.xml", "word/header4.xml"] {
        let Ok(header) = package.xml(part) else { continue };
        let Ok(header) = Document::parse(&header) else { continue };
        let found = header.descendants().find(|n| {
            n.tag_name().name() == "textpath"
                && n.parent().and_then(|s| s.attribute("id")).is_some_and(|id| id.contains("WaterMark"))
        });
        if let Some(text) = found.and_then(|n| n.attribute("string")).filter(|t| !t.trim().is_empty()) {
            reader.paper.layout.watermark = text.trim().to_string();
            break;
        }
    }
    Ok(DocxImport { paper: reader.paper, files: reader.files, warnings: reader.warnings })
}

/// A paragraph style, as far as the import needs it.
#[derive(Debug, Clone, Default)]
struct Style {
    /// Lower case (`heading 1`, `caption`, `title`).
    name: String,
    based_on: Option<String>,
    /// 0 for a first-level heading.
    outline: Option<u8>,
    /// Its numbering: `(numId, ilvl)`.
    numbering: Option<(String, u8)>,
    /// Its paragraphs start a page.
    page_break: bool,
    /// A style of the document's own, not one of Word's.
    custom: bool,
    /// A character style of the document's own (not one Word links to a
    /// paragraph style).
    character: bool,
}

/// A field being read: its instruction, then what it shows.
#[derive(Debug, Default)]
struct Field {
    instruction: String,
    shown: Vec<Run>,
    showing: bool,
    /// The data stored with the field (`w:fldData`, in base64), decoded.
    data: String,
}

/// What a paragraph holds, read.
#[derive(Debug, Default)]
struct Inline {
    runs: Vec<Run>,
    bookmarks: Vec<String>,
    /// Displayed formulas (`m:oMathPara`), as Typst.
    display: Vec<String>,
    /// Pictures: their file in the package, their width in points and
    /// their description.
    /// Their part, width, description and crop (shares of the picture
    /// off its left, bottom, right and top edges).
    pictures: Vec<(String, f64, String, [f64; 4])>,
    page_break: bool,
    /// The page break came after some text: the next page starts after
    /// the paragraph.
    break_after_text: bool,
    /// Paragraphs of text boxes, read after this one.
    boxes: Vec<String>,
}

impl Inline {
    fn text(&self) -> String {
        self.runs.iter().map(|r| r.text.as_str()).collect()
    }
}

struct Reader<'p> {
    package: &'p Package,
    /// The tracked change the runs being read are in.
    revision: Option<Revision>,
    paper: Paper,
    files: Vec<(String, Vec<u8>)>,
    warnings: Vec<String>,
    styles: HashMap<String, Style>,
    /// `numId` → the format of each level (`decimal`, `bullet`…).
    numbering: HashMap<String, HashMap<u8, String>>,
    /// The number each level of a numbering starts at, where not 1.
    numbering_starts: HashMap<String, HashMap<u8, u32>>,
    /// The text of each level of each numbering (`%1.`).
    numbering_texts: HashMap<String, HashMap<u8, String>>,
    /// The numbering of the first numbered list.
    list_numbering: Option<String>,
    /// The numbering of the first numbered heading.
    heading_numbering: Option<String>,
    /// Whether a numbered equation was read (its side is the layout's).
    equation_side_seen: bool,
    /// The numbers given so far at each level of each numbering.
    list_counts: HashMap<String, [u32; 9]>,
    /// The relationships of the document: id → part.
    relationships: HashMap<String, String>,
    footnotes: HashMap<String, String>,
    endnotes: HashMap<String, String>,
    /// The fields open, from a paragraph to a later one.
    fields: Vec<Field>,
    /// Bookmark → the block it is in.
    bookmarks: HashMap<String, u64>,
    /// The bookmarks of the panels of figures: the figure and the panel.
    panel_bookmarks: HashMap<String, (u64, usize)>,
    /// Bookmarks seen before the paragraph they mark.
    pending_bookmarks: Vec<String>,
    /// The first block of the section being read.
    section_start: usize,
    /// A caption read before its table.
    pending_caption: Option<(Vec<Run>, Vec<String>)>,
    /// A table of contents whose field just started, to place.
    pending_contents: Option<Contents>,
    /// An `INDEX` field started in the paragraph: the index goes there.
    pending_index: bool,
    /// The title over the next table of contents (style `TOC Heading`).
    contents_title: Option<String>,
    /// The id of the block the last paragraph or table made.
    last_block: Option<u64>,
    /// Works cited by a reference manager: key and entry.
    works: Vec<(String, String)>,
    /// A reference manager's work id → its key.
    work_keys: HashMap<String, String>,
    /// The sources of Word's own citation manager, as CSL items.
    word_sources: Vec<serde_json::Value>,
    /// The reference list typed as text: key and entry.
    typed_references: Vec<(String, String)>,
    /// The first author's name, the year and the key of the entries of
    /// an author–year list.
    typed_names: Vec<(String, String, String)>,
    /// Citations of a reference manager shown as author and year.
    author_year: usize,
    /// Inside the list of references (after its heading, or in a
    /// reference manager's bibliography field).
    in_references: bool,
    /// Inside the abstract (after its heading).
    in_abstract: bool,
    /// Headings: block id, numbered by Word, numbered by hand.
    headings: Vec<(u64, bool, bool)>,
    /// The section that starts the appendices.
    appendix: Option<u64>,
    /// The text width, in points, for the widths of pictures.
    text_width: f64,
    /// Pictures written, by part.
    written: HashMap<String, String>,
    /// The addresses of the links of the part being read, by id.
    hyperlinks: HashMap<String, String>,
    /// The number of the marks of each comment, by its Word id.
    comment_numbers: HashMap<String, usize>,
    /// The paragraph read ends with a page break.
    break_after: bool,
    said: HashSet<&'static str>,
}

impl<'p> Reader<'p> {
    fn new(package: &'p Package) -> Self {
        let mut reader = Reader {
            package,
            paper: Paper::default(),
            files: vec![],
            warnings: vec![],
            styles: HashMap::new(),
            numbering: HashMap::new(),
            numbering_starts: HashMap::new(),
            numbering_texts: HashMap::new(),
            list_numbering: None,
            heading_numbering: None,
            equation_side_seen: false,
            list_counts: HashMap::new(),
            relationships: HashMap::new(),
            footnotes: HashMap::new(),
            endnotes: HashMap::new(),
            fields: vec![],
            bookmarks: HashMap::new(),
            panel_bookmarks: HashMap::new(),
            pending_bookmarks: vec![],
            section_start: 0,
            pending_caption: None,
            pending_contents: None,
            pending_index: false,
            revision: None,
            contents_title: None,
            last_block: None,
            works: vec![],
            work_keys: HashMap::new(),
            word_sources: vec![],
            typed_references: vec![],
            typed_names: vec![],
            in_references: false,
            author_year: 0,
            in_abstract: false,
            headings: vec![],
            appendix: None,
            text_width: 450.0,
            written: HashMap::new(),
            comment_numbers: HashMap::new(),
            break_after: false,
            hyperlinks: HashMap::new(),
            said: HashSet::new(),
        };
        reader.paper.layout.name = "Word document".into();
        reader.read_styles();
        // Endnotes only: the layout's notes are endnotes. Both: footnotes.
        if let Ok(document) = package.xml("word/document.xml") {
            let (foot, end) = (document.contains("footnoteReference"), document.contains("endnoteReference"));
            reader.paper.layout.endnotes = end && !foot;
            if end && foot {
                reader.warn("the document has both footnotes and endnotes: all are footnotes".into());
            }
        }
        // Word's own citation manager keeps its sources in a part of their own.
        for name in package.names() {
            if name.starts_with("customXml/item") && !name.contains("Props") && name.ends_with(".xml") {
                if let Ok(xml) = package.xml(name) {
                    if xml.contains("officeDocument/2006/bibliography") {
                        reader.word_sources.extend(cite::word_sources(&xml));
                    }
                }
            }
        }
        reader.read_numbering();
        if let Ok(rels) = package.rels(DOCUMENT) {
            reader.relationships = rels.into_iter().map(|r| (r.id, r.target)).collect();
        }
        reader
    }

    fn warn(&mut self, warning: String) {
        if !self.warnings.contains(&warning) {
            self.warnings.push(warning);
        }
    }

    /// Warns once about a kind of thing.
    fn once(&mut self, what: &'static str, warning: &str) {
        if self.said.insert(what) {
            self.warnings.push(warning.to_string());
        }
    }

    // ----- the parts besides the body -----

    fn read_styles(&mut self) {
        let Ok(xml) = self.package.xml("word/styles.xml") else { return };
        let Ok(doc) = Document::parse(&xml) else { return };
        let root = doc.root_element();
        // The defaults: the font, its size, the language.
        if let Some(rpr) = root.descendants().find(|n| n.has_tag_name((NS_W, "rPrDefault"))) {
            self.run_defaults(rpr);
        }
        for style in root.children().filter(|n| n.has_tag_name((NS_W, "style"))) {
            let Some(id) = attr(style, "styleId") else { continue };
            let name = child(style, "name").and_then(|n| attr(n, "val")).unwrap_or(id).to_lowercase();
            let based_on = child(style, "basedOn").and_then(|n| attr(n, "val")).map(str::to_string);
            let ppr = child(style, "pPr");
            let outline =
                ppr.and_then(|p| child(p, "outlineLvl")).and_then(|n| attr(n, "val")).and_then(|v| v.parse().ok());
            let numbering = ppr.and_then(|p| child(p, "numPr")).and_then(num_pr);
            let page_break = ppr
                .and_then(|p| child(p, "pageBreakBefore"))
                .is_some_and(|n| attr(n, "val").is_none_or(|v| v != "0" && v != "false"));
            if attr(style, "type") == Some("paragraph") && attr(style, "default") == Some("1") {
                if let Some(rpr) = child(style, "rPr") {
                    self.run_defaults(rpr);
                }
            }
            let custom = attr(style, "customStyle").is_some_and(|v| v == "1" || v == "true");
            let character = custom && attr(style, "type") == Some("character") && child(style, "link").is_none();
            self.styles
                .insert(id.to_string(), Style { name, based_on, outline, numbering, page_break, custom, character });
        }
    }

    /// The document's font, size and language from run properties.
    fn run_defaults(&mut self, node: Node) {
        if let Some(fonts) = node.descendants().find(|n| n.has_tag_name((NS_W, "rFonts"))) {
            if let Some(font) = attr(fonts, "ascii").or_else(|| attr(fonts, "hAnsi")) {
                self.paper.layout.font = Some(font.to_string());
            }
        }
        if let Some(size) = node.descendants().find(|n| n.has_tag_name((NS_W, "sz"))).and_then(|n| attr(n, "val")) {
            if let Ok(half) = size.parse::<f64>() {
                self.paper.layout.size = half / 2.0;
            }
        }
        if let Some(lang) = node.descendants().find(|n| n.has_tag_name((NS_W, "lang"))).and_then(|n| attr(n, "val")) {
            self.paper.meta.language = lang.split('-').next().unwrap_or("").to_lowercase();
        }
    }

    fn read_numbering(&mut self) {
        let Ok(xml) = self.package.xml("word/numbering.xml") else { return };
        let Ok(doc) = Document::parse(&xml) else { return };
        let mut abstracts: HashMap<String, HashMap<u8, String>> = HashMap::new();
        let mut abstract_starts: HashMap<String, HashMap<u8, u32>> = HashMap::new();
        let mut abstract_texts: HashMap<String, HashMap<u8, String>> = HashMap::new();
        let starts_of = |parent: roxmltree::Node, tag: &str, value: &str| -> HashMap<u8, u32> {
            parent
                .children()
                .filter(|n| n.has_tag_name((NS_W, tag)))
                .filter_map(|l| {
                    let level = attr(l, "ilvl")?.parse().ok()?;
                    let start = child(l, value).and_then(|n| attr(n, "val"))?.parse().ok()?;
                    Some((level, start))
                })
                .collect()
        };
        for a in doc.root_element().children().filter(|n| n.has_tag_name((NS_W, "abstractNum"))) {
            let Some(id) = attr(a, "abstractNumId") else { continue };
            abstract_starts.insert(id.to_string(), starts_of(a, "lvl", "start"));
            let texts: HashMap<u8, String> = a
                .children()
                .filter(|n| n.has_tag_name((NS_W, "lvl")))
                .filter_map(|l| {
                    let level = attr(l, "ilvl")?.parse().ok()?;
                    let text = child(l, "lvlText").and_then(|t| attr(t, "val"))?;
                    Some((level, text.to_string()))
                })
                .collect();
            abstract_texts.insert(id.to_string(), texts);
            let levels = a
                .children()
                .filter(|n| n.has_tag_name((NS_W, "lvl")))
                .filter_map(|l| {
                    let level = attr(l, "ilvl")?.parse().ok()?;
                    let format = child(l, "numFmt").and_then(|n| attr(n, "val")).unwrap_or("decimal");
                    Some((level, format.to_string()))
                })
                .collect();
            abstracts.insert(id.to_string(), levels);
        }
        for num in doc.root_element().children().filter(|n| n.has_tag_name((NS_W, "num"))) {
            let (Some(id), Some(of)) = (attr(num, "numId"), child(num, "abstractNumId").and_then(|n| attr(n, "val")))
            else {
                continue;
            };
            if let Some(levels) = abstracts.get(of) {
                self.numbering.insert(id.to_string(), levels.clone());
            }
            if let Some(text) = abstract_texts.get(of) {
                self.numbering_texts.insert(id.to_string(), text.clone());
            }
            // The instance's own starts over its abstract numbering's.
            let mut starts = abstract_starts.get(of).cloned().unwrap_or_default();
            starts.extend(starts_of(num, "lvlOverride", "startOverride"));
            self.numbering_starts.insert(id.to_string(), starts);
        }
    }

    /// The format of a level of a numbering: `bullet`, `decimal`,
    /// `upperLetter`…
    fn format(&self, numbering: &(String, u8)) -> Option<&str> {
        if numbering.0 == "0" {
            return None;
        }
        self.numbering.get(&numbering.0).and_then(|levels| levels.get(&numbering.1)).map(String::as_str)
    }

    fn footnotes(&mut self, package: &Package) {
        for (part, endnotes) in [("word/footnotes.xml", false), ("word/endnotes.xml", true)] {
            let Ok(xml) = package.xml(part) else { continue };
            let Ok(doc) = Document::parse(&xml) else { continue };
            self.hyperlinks = external_links(package, part);
            let tag = if endnotes { "endnote" } else { "footnote" };
            for note in doc.root_element().children().filter(|n| n.has_tag_name((NS_W, tag))) {
                if attr(note, "type").is_some_and(|t| t != "normal") {
                    continue;
                }
                let Some(id) = attr(note, "id") else { continue };
                let mut text = String::new();
                for p in note.children().filter(|n| n.has_tag_name((NS_W, "p"))) {
                    let mut inline = Inline::default();
                    self.inline(p, &mut inline);
                    let piece = inline.text();
                    if !piece.trim().is_empty() {
                        if !text.is_empty() {
                            text.push(' ');
                        }
                        text.push_str(piece.trim());
                    }
                }
                let target = if endnotes { &mut self.endnotes } else { &mut self.footnotes };
                target.insert(id.to_string(), text);
            }
        }
    }

    /// The page, its margins and columns, from the body's last section.
    fn layout(&mut self, body: Node) {
        let Some(section) = body.children().rfind(|n| n.has_tag_name((NS_W, "sectPr"))) else { return };
        let twips = |node: Option<Node>, name: &str| -> Option<f64> {
            node.and_then(|n| attr(n, name)).and_then(|v| v.parse::<f64>().ok()).map(|v| v / 20.0)
        };
        let layout = &mut self.paper.layout;
        let size = child(section, "pgSz");
        if let (Some(w), Some(h)) = (twips(size, "w"), twips(size, "h")) {
            (layout.width, layout.height) = (w, h);
        }
        let margins = child(section, "pgMar");
        for (name, value) in [("top", &mut layout.margins.top), ("bottom", &mut layout.margins.bottom)] {
            if let Some(v) = twips(margins, name) {
                *value = v.abs();
            }
        }
        for (names, value) in
            [(["left", "start"], &mut layout.margins.left), (["right", "end"], &mut layout.margins.right)]
        {
            if let Some(v) = names.iter().find_map(|n| twips(margins, n)) {
                *value = v;
            }
        }
        // Lines numbered (Word numbers none without a count), whatever it
        // counts by or restarts at.
        layout.line_numbers = child(section, "lnNumType")
            .and_then(|n| attr(n, "countBy"))
            .and_then(|v| v.parse::<u32>().ok())
            .is_some_and(|by| by > 0);
        if let Some(columns) = child(section, "cols") {
            let count: u8 = attr(columns, "num").and_then(|v| v.parse().ok()).unwrap_or(1);
            layout.columns = count.clamp(1, 2);
            if let Some(space) = twips(Some(columns), "space") {
                layout.gutter = space;
            }
            if count > 2 {
                self.warnings.push(format!("the document has {count} columns: it is set in two"));
            }
        }
        // A front matter numbered i, ii…: a section before the last one
        // numbered in roman numerals, the last one not.
        let roman = |section: Node| {
            child(section, "pgNumType")
                .and_then(|n| attr(n, "fmt"))
                .is_some_and(|f| f.eq_ignore_ascii_case("lowerRoman") || f.eq_ignore_ascii_case("upperRoman"))
        };
        let earlier = body.descendants().filter(|n| n.has_tag_name((NS_W, "sectPr")) && *n != section);
        self.paper.layout.roman_front_matter = !roman(section) && earlier.into_iter().any(roman);
        self.text_width = (self.paper.layout.width - self.paper.layout.margins.left - self.paper.layout.margins.right)
            / f64::from(self.paper.layout.columns);
    }

    // ----- the body -----

    fn blocks(&mut self, node: Node) {
        for n in node.children().filter(|n| n.is_element()) {
            match (n.tag_name().namespace(), n.tag_name().name()) {
                (Some(NS_W), "p") => {
                    self.paragraph(n);
                    // The end of a section: one turned sideways, in a document
                    // upright, puts its figures and tables on landscape pages.
                    if let Some(section) = child(n, "pPr").and_then(|p| child(p, "sectPr")) {
                        // A first section of the title alone, centred on its
                        // page: a title page.
                        if self.paper.blocks.is_empty()
                            && !self.paper.meta.title.is_empty()
                            && child(section, "vAlign").and_then(|v| attr(v, "val")) == Some("center")
                        {
                            self.paper.layout.title_page = true;
                        }
                        let upright = self.paper.layout.width <= self.paper.layout.height;
                        // One of one column in a document of two: its figures
                        // and tables go across the columns.
                        if self.paper.layout.columns > 1 && !sideways(section) && section_columns(section) == 1 {
                            for block in &mut self.paper.blocks[self.section_start..] {
                                if let BlockKind::Figure { wide, .. } | BlockKind::Table { wide, .. } = &mut block.kind
                                {
                                    *wide = true;
                                }
                            }
                        }
                        if upright && sideways(section) {
                            for block in &mut self.paper.blocks[self.section_start..] {
                                if let BlockKind::Figure { landscape, .. } | BlockKind::Table { landscape, .. } =
                                    &mut block.kind
                                {
                                    *landscape = true;
                                }
                            }
                        }
                        self.section_start = self.paper.blocks.len();
                    }
                }
                (Some(NS_W), "tbl") => self.table(n),
                (Some(NS_W), "sdt") => {
                    if let Some(content) = child(n, "sdtContent") {
                        // A table of contents Word made: its field is read in
                        // it, else it is one all the same.
                        let gallery = n.descendants().find(|d| d.has_tag_name((NS_W, "docPartGallery")));
                        let before = self.paper.blocks.len();
                        self.blocks(content);
                        if gallery.and_then(|g| attr(g, "val")).is_some_and(|v| v.contains("Table of Contents"))
                            && !self.paper.blocks[before..].iter().any(
                                |b| matches!(&b.kind, BlockKind::Raw { typst, .. } if contents_list(typst).is_some()),
                            )
                        {
                            self.contents(Contents::Sections);
                        }
                    }
                }
                (Some(NS_W), "customXml" | "smartTag") => self.blocks(n),
                (Some(NS_W), "bookmarkStart") => {
                    if let Some(name) = attr(n, "name") {
                        self.pending_bookmarks.push(name.to_string());
                    }
                }
                _ => {}
            }
        }
    }

    /// The style of a paragraph and the styles it is based on, nearest first.
    fn style_chain(&self, id: Option<&str>) -> Vec<&Style> {
        let mut out = vec![];
        let mut next = id.map(str::to_string);
        while let Some(id) = next {
            let Some(style) = self.styles.get(&id) else { break };
            if out.len() > 10 {
                break;
            }
            out.push(style);
            next = style.based_on.clone();
        }
        out
    }

    fn paragraph(&mut self, p: Node) {
        self.break_after = false;
        self.paragraph_blocks(p);
        if std::mem::take(&mut self.break_after) {
            self.push(deck_core::paper::page_break(), vec![]);
        }
    }

    fn paragraph_blocks(&mut self, p: Node) {
        let ppr = child(p, "pPr");
        let style_id = ppr.and_then(|n| child(n, "pStyle")).and_then(|n| attr(n, "val"));
        let chain = self.style_chain(style_id);
        let style_name = chain.first().map(|s| s.name.clone()).unwrap_or_default();
        let custom = chain.first().filter(|s| s.custom).map(|s| deck_core::paper::style_name(&s.name));
        let outline = ppr
            .and_then(|n| child(n, "outlineLvl"))
            .and_then(|n| attr(n, "val"))
            .and_then(|v| v.parse::<u8>().ok())
            .or_else(|| chain.iter().find_map(|s| s.outline))
            .or_else(|| style_name.strip_prefix("heading ").and_then(|l| l.parse::<u8>().ok()).map(|l| l - 1));
        let numbering = ppr
            .and_then(|n| child(n, "numPr"))
            .and_then(num_pr)
            .or_else(|| chain.iter().find_map(|s| s.numbering.clone()));
        let chapter = outline == Some(0) && chain.iter().any(|s| s.page_break);
        let align = match ppr.and_then(|n| child(n, "jc")).and_then(|n| attr(n, "val")) {
            Some("center") => Align::Center,
            Some("right" | "end") => Align::Right,
            Some("both" | "distribute") => Align::Justify,
            _ => Align::Left,
        };

        let mut inline = Inline::default();
        // A field that spans paragraphs (a table of contents, a reference
        // manager's bibliography) hides what it shows.
        let hidden_before = self.hiding();
        self.inline(p, &mut inline);
        if let Some(kind) = self.pending_contents.take() {
            self.contents(kind);
        }
        if std::mem::take(&mut self.pending_index) {
            self.contents_title = None;
            self.push(
                BlockKind::Raw {
                    typst: deck_core::paper::INDEX_TYPST.to_string(),
                    latex: deck_core::paper::INDEX_LATEX.to_string(),
                },
                vec![],
            );
        }
        let hidden = hidden_before && self.hiding() || hidden_before && inline.text().trim().is_empty();
        let mut bookmarks = std::mem::take(&mut self.pending_bookmarks);
        bookmarks.extend(std::mem::take(&mut inline.bookmarks));
        if style_name == "toc heading" && !inline.text().trim().is_empty() {
            self.contents_title = Some(plain(&inline.text()));
            return;
        }
        if hidden || style_name.starts_with("toc ") || style_name == "table of figures" {
            return;
        }
        let alone = inline.text().trim().is_empty() && inline.display.is_empty() && inline.pictures.is_empty();
        if inline.page_break && alone {
            self.push(deck_core::paper::page_break(), bookmarks);
            return;
        }
        // A break in a paragraph, or a paragraph set to start a page: a
        // page break before it.
        let before = ppr
            .and_then(|n| child(n, "pageBreakBefore"))
            .is_some_and(|n| attr(n, "val").is_none_or(|v| v != "0" && v != "false"));
        // A first-level heading style that starts a page: chapters.
        if chapter {
            self.paper.layout.chapters = true;
        } else if inline.page_break && !inline.break_after_text || before {
            self.push(deck_core::paper::page_break(), vec![]);
        }
        self.break_after = inline.page_break && inline.break_after_text;
        let text = inline.text();
        let trimmed = text.trim();

        // Headings.
        if let Some(level) = outline.filter(|l| *l < 9).map(|l| l + 1) {
            if !trimmed.is_empty() {
                self.heading(level, inline, numbering, bookmarks);
                return;
            }
        }
        match style_name.as_str() {
            "title" => {
                let title = plain(&text);
                let meta = &mut self.paper.meta;
                meta.title = if meta.title.is_empty() { title } else { format!("{} {title}", meta.title) };
                return;
            }
            "subtitle" if !self.paper.meta.title.is_empty() => {
                self.paper.meta.title = format!("{}: {}", self.paper.meta.title, plain(&text));
                return;
            }
            "author" => return self.authors(p),
            // pandoc's abstract: its title, then its paragraphs.
            "abstract title" | "abstracttitle" => return,
            "abstract" if !trimmed.is_empty() => {
                // "Abstract. …" and "Keywords: …" in the style of the abstract.
                if self.title_part(&style_name, trimmed) {
                    return;
                }
                let meta = &mut self.paper.meta;
                if !meta.abstract_text.is_empty() {
                    meta.abstract_text.push_str("\n\n");
                }
                meta.abstract_text.push_str(&runs_text(&inline.runs));
                return;
            }
            "affiliation" => return self.affiliation(p),
            "date" => {
                self.paper.meta.date = plain(&text);
                return;
            }
            // pandoc's list of references, made by citeproc.
            "bibliography" if !trimmed.is_empty() => {
                self.reference(trimmed, &bookmarks, None);
                return;
            }
            // Code: decker's and pandoc's `Source Code`, Word's `HTML
            // Preformatted` and `Plain Text`, a line or a block per paragraph.
            "source code" | "html preformatted" | "plain text" => {
                let line: String = inline.runs.iter().map(|r| r.text.as_str()).collect();
                let last = self.last_block.and_then(|id| self.paper.blocks.iter_mut().find(|b| b.id == id));
                // The lines that follow each other are one listing (its
                // caption, after it, ends it).
                if let Some(BlockKind::Code { source, .. }) = last.map(|b| &mut b.kind) {
                    source.push('\n');
                    source.push_str(&line);
                    return;
                }
                // A caption above the code is its caption.
                let (caption, more) = self.pending_caption.take().unwrap_or_default();
                let code = BlockKind::Code { source: line, language: String::new(), caption, label: String::new() };
                self.push(code, bookmarks.into_iter().chain(more).collect());
                return;
            }
            // Word's `caption`, pandoc's `Image Caption` and `Table Caption`.
            name if name.ends_with("caption") => {
                self.caption(inline.runs, bookmarks);
                return;
            }
            _ => {}
        }
        // The title block, written as text.
        if self.title_part(&style_name, trimmed) {
            return;
        }
        // A heading typed as a bold paragraph: "2.1 Method", "References".
        let bold = inline.runs.iter().filter(|r| !r.text.trim().is_empty()).all(|r| r.bold);
        if bold && numbering.is_none() && trimmed.chars().count() < 100 && !trimmed.ends_with(['.', ':', ',']) {
            let lower = trimmed.to_lowercase();
            let number = trimmed.split_whitespace().next().unwrap_or("");
            let named = REFERENCE_TITLES.contains(&lower.as_str()) || matches!(lower.as_str(), "abstract" | "summary");
            if named || strip_number(trimmed).is_some_and(|rest| rest.starts_with(char::is_uppercase)) {
                let level = if named { 1 } else { number.trim_end_matches('.').split('.').count().min(6) as u8 };
                self.once(
                    "bold headings",
                    "bold paragraphs numbered like sections (\"2.1 Method\") are read as headings: check their levels",
                );
                self.heading(level, inline, None, bookmarks);
                return;
            }
        }
        if self.in_references {
            if !trimmed.is_empty() {
                self.reference(trimmed, &bookmarks, numbering.as_ref());
            }
            return;
        }
        if self.in_abstract && !trimmed.is_empty() {
            let meta = &mut self.paper.meta;
            if !meta.abstract_text.is_empty() {
                meta.abstract_text.push_str("\n\n");
            }
            meta.abstract_text.push_str(&runs_text(&inline.runs));
            return;
        }

        // Equations: a paragraph that is a displayed formula, maybe with its number.
        if !inline.display.is_empty() {
            let number = trimmed.trim_matches(|c: char| c.is_whitespace());
            if number.is_empty() || is_number(number) {
                let source = inline.display.join(" \\\n");
                self.equation(&source, !number.is_empty(), bookmarks);
                self.pictures(&inline.pictures);
                return;
            }
            // Text with a displayed formula in it: the formula is inline.
            for formula in &inline.display {
                inline.runs.push(Run::plain(format!(" ${formula}$ ")));
            }
        }
        let pictures = std::mem::take(&mut inline.pictures);
        let picture_bookmarks = if pictures.is_empty() { vec![] } else { bookmarks.clone() };
        let boxes = std::mem::take(&mut inline.boxes);
        if !trimmed.is_empty() {
            let runs = merge(inline.runs);
            match numbering.as_ref().and_then(|n| self.format(n).map(|f| (f.to_string(), n.1))) {
                Some((format, level)) if format != "none" => {
                    let ordered = format != "bullet";
                    if ordered && self.list_numbering.is_none() {
                        self.list_numbering = numbering.as_ref().map(|n| n.0.clone());
                    }
                    // Its number in Word: the start of its level the first
                    // time, then one more; the levels inside start again.
                    let start = numbering.as_ref().filter(|_| ordered).map(|(id, _)| {
                        let l = usize::from(level.min(8));
                        let first = self.numbering_starts.get(id).and_then(|s| s.get(&level)).copied().unwrap_or(1);
                        let counts = self.list_counts.entry(id.clone()).or_insert([0; 9]);
                        counts[l] = if counts[l] == 0 { first } else { counts[l] + 1 };
                        counts[l + 1..].fill(0);
                        counts[l]
                    });
                    self.push(
                        BlockKind::ListItem { level: level.min(8), ordered, runs: strip_runs(runs), start },
                        bookmarks,
                    );
                }
                _ => {
                    let runs = strip_runs(runs);
                    // "Theorem 2 (Stokes). …", "Proof. …": a theorem.
                    if let Some((kind, name, runs)) = theorem(&runs) {
                        let theorem = BlockKind::Theorem { kind, name, runs, label: String::new() };
                        self.push(theorem, bookmarks);
                    } else if matches!(style_name.as_str(), "quote" | "intense quote" | "block text") {
                        // Word's quotations, pandoc's `Block Text`.
                        self.push(BlockKind::Quote { runs }, bookmarks);
                    } else if let Some(style) = custom.filter(|s| !s.is_empty()) {
                        // A paragraph style of the document's own.
                        self.push(BlockKind::Styled { style, runs }, bookmarks);
                    } else {
                        self.push(BlockKind::Paragraph(Paragraph { runs, align, bullet: None }), bookmarks);
                    }
                }
            }
        } else if !bookmarks.is_empty() && pictures.is_empty() {
            self.pending_bookmarks = bookmarks.clone();
        }
        self.pictures(&pictures);
        if !pictures.is_empty() {
            // A bookmark of the paragraph of a picture marks the figure.
            if let Some(id) = self.last_block {
                for b in &picture_bookmarks {
                    self.bookmarks.entry(b.clone()).or_insert(id);
                }
            }
        }
        for text in boxes {
            self.once("boxes", "the text of text boxes is read as paragraphs where the box is anchored");
            self.push(BlockKind::Paragraph(Paragraph::plain(text)), vec![]);
        }
    }

    /// Whether a field open from an earlier paragraph hides its text.
    fn hiding(&self) -> bool {
        self.fields.iter().any(|f| {
            let i = f.instruction.trim_start().to_uppercase();
            i.starts_with("TOC")
                || i.starts_with("INDEX")
                || i.contains("BIBLIOGRAPHY")
                || i.contains("ZOTERO_BIBL")
                || i.contains("EN.REFLIST")
        })
    }

    /// A table of contents (or list of figures or tables), under the
    /// title of style `TOC Heading` or the heading typed just before it.
    fn contents(&mut self, kind: Contents) {
        let mut title = self.contents_title.take();
        if title.is_none() {
            if let Some(BlockKind::Heading { runs, .. }) = self.paper.blocks.last().map(|b| &b.kind) {
                let text = plain(&runs_text(runs));
                let lower = text.to_lowercase();
                let words = [
                    "content",
                    "figures",
                    "tables",
                    "list of",
                    "sommaire",
                    "matières",
                    "inhalt",
                    "verzeichnis",
                    "índice",
                    "indice",
                    "sumário",
                    "liste",
                    "elenco",
                    "lista",
                ];
                if words.iter().any(|w| lower.contains(w)) {
                    self.paper.blocks.pop();
                    title = Some(text);
                }
            }
        }
        let language = self.paper.meta.language.clone();
        let title = title.filter(|t| t.trim() != kind.title(&language));
        self.push(kind.block(title.as_deref(), &language), vec![]);
    }

    fn push(&mut self, kind: BlockKind, bookmarks: Vec<String>) -> u64 {
        let id = self.paper.push(kind);
        for b in bookmarks {
            self.bookmarks.entry(b).or_insert(id);
        }
        self.last_block = Some(id);
        id
    }

    fn heading(&mut self, level: u8, inline: Inline, numbering: Option<(String, u8)>, bookmarks: Vec<String>) {
        let mut text = plain(&runs_text(&inline.runs));
        let lower = text.to_lowercase();
        let lower = lower.trim_end_matches([':', '.']);
        self.in_abstract = false;
        self.in_references = false;
        // The sections the title block or the bibliography stand for.
        if matches!(lower, "abstract" | "summary" | "résumé" | "zusammenfassung" | "resumen")
            && self.headings.is_empty()
        {
            self.in_abstract = true;
            return;
        }
        if REFERENCE_TITLES.contains(&lower) {
            self.in_references = true;
            return;
        }
        let format = numbering.as_ref().and_then(|n| self.format(n)).map(str::to_string);
        let mut numbered = format.as_deref().is_some_and(|f| f != "none" && f != "bullet");
        if numbered && self.heading_numbering.is_none() {
            self.heading_numbering = numbering.as_ref().map(|n| n.0.clone());
        }
        let mut by_hand = false;
        if !numbered {
            if let Some(rest) = strip_number(&text) {
                text = rest;
                by_hand = true;
            }
        }
        let appendix_word = APPENDIX_WORDS.iter().find(|w| lower.starts_with(*w));
        let lettered = format.as_deref() == Some("upperLetter");
        if level == 1 && self.appendix.is_none() && (lettered || appendix_word.is_some()) {
            if let Some(word) = appendix_word {
                // "Appendix A. Derivation", "Appendix: Derivation".
                let rest = text[word.len()..].trim_start();
                let rest = rest
                    .strip_prefix(|c: char| c.is_ascii_uppercase())
                    .filter(|r| r.is_empty() || r.starts_with([' ', '.', ':', '–', '—', '-']))
                    .unwrap_or(rest);
                let rest = rest.trim_start_matches([' ', '.', ':', '–', '—', '-']).trim();
                if !rest.is_empty() {
                    text = rest.to_string();
                }
                numbered = true;
            }
            let runs = vec![Run::plain(text)];
            let id = self
                .push(BlockKind::Heading { level, runs, numbered, label: String::new(), appendix: true }, bookmarks);
            self.appendix = Some(id);
            self.headings.push((id, numbered, by_hand));
            return;
        }
        let runs = if by_hand || text != plain(&runs_text(&inline.runs)) {
            vec![Run::plain(text)]
        } else {
            strip_runs(merge(inline.runs))
        };
        let runs: Vec<Run> =
            runs.into_iter().map(|r| Run { bold: false, size: None, font: None, color: None, ..r }).collect();
        let id =
            self.push(BlockKind::Heading { level, runs, numbered, label: String::new(), appendix: false }, bookmarks);
        self.headings.push((id, numbered, by_hand));
    }

    /// A paragraph of the title block written as text: "Abstract. …",
    /// "Keywords: …". Returns whether it was one.
    fn title_part(&mut self, style: &str, text: &str) -> bool {
        let lower = text.to_lowercase();
        for word in ["abstract", "summary", "résumé"] {
            if let Some(rest) = lower.strip_prefix(word) {
                if self.headings.is_empty()
                    && rest.starts_with(['.', ':', '—', '–', '-', ' '])
                    && (style == "abstract" || !rest.trim().is_empty())
                {
                    let at = text.len() - rest.len();
                    let rest = text[at..].trim_start_matches(['.', ':', '—', '–', '-', ' ']).trim();
                    if rest.is_empty() {
                        return false;
                    }
                    self.paper.meta.abstract_text = rest.to_string();
                    return true;
                }
            }
        }
        for word in KEYWORD_WORDS {
            if let Some(rest) = lower.strip_prefix(word) {
                if rest.starts_with(['.', ':', '—', '–', '-', ' ']) {
                    let at = text.len() - rest.len();
                    let rest = text[at..].trim_start_matches(['.', ':', '—', '–', '-', ' ']);
                    let separator = if rest.contains(';') { ';' } else { ',' };
                    let words: Vec<String> = rest
                        .split(separator)
                        .map(|w| w.trim().trim_end_matches('.').to_string())
                        .filter(|w| !w.is_empty())
                        .collect();
                    if words.is_empty() {
                        return false;
                    }
                    self.paper.meta.keywords = words;
                    return true;
                }
            }
        }
        false
    }

    /// The authors as decker's Word export writes them: names separated by
    /// commas, the marks of their affiliations in superscript.
    fn authors(&mut self, p: Node) {
        let mut authors: Vec<deck_core::paper::Author> = vec![];
        let mut marks: Vec<String> = vec![];
        for (text, superscript) in scripted_text(p) {
            if superscript {
                if let Some(last) = marks.last_mut() {
                    last.push_str(&text);
                }
                continue;
            }
            for (i, name) in text.split(',').enumerate() {
                let name = name.trim();
                if i == 0
                    && !name.is_empty()
                    && authors.last().is_some_and(|_| marks.last().is_some_and(|m| m.is_empty()))
                {
                    // The name goes on, after a run break.
                    let last = authors.last_mut().unwrap();
                    last.name.push_str(name);
                    continue;
                }
                if !name.is_empty() {
                    authors.push(deck_core::paper::Author { name: name.to_string(), ..Default::default() });
                    marks.push(String::new());
                }
            }
        }
        for (author, marks) in authors.iter_mut().zip(&marks) {
            for mark in marks.split(',').map(str::trim) {
                if mark == "*" {
                    author.corresponding = true;
                } else if let Ok(n) = mark.parse::<usize>() {
                    author.affiliations.push(n.saturating_sub(1));
                }
            }
        }
        self.paper.meta.authors.extend(authors);
    }

    /// An affiliation (`¹Department…`), or the address of the
    /// corresponding author (`*ada@example.org`).
    fn affiliation(&mut self, p: Node) {
        let parts = scripted_text(p);
        let mark: String = parts.iter().take_while(|(_, s)| *s).map(|(t, _)| t.as_str()).collect();
        let text: String =
            parts.iter().skip_while(|(_, s)| *s).map(|(t, _)| t.as_str()).collect::<String>().trim().to_string();
        let meta = &mut self.paper.meta;
        if mark.trim() == "*" {
            if let Some(author) = meta.authors.iter_mut().find(|a| a.corresponding && a.email.is_empty()) {
                author.email = text;
            }
            return;
        }
        meta.affiliations.push(text);
        // One affiliation, no marks: every author's.
        if mark.is_empty() && meta.affiliations.len() == 1 {
            for a in meta.authors.iter_mut().filter(|a| a.affiliations.is_empty()) {
                a.affiliations.push(0);
            }
        }
    }

    fn equation(&mut self, source: &str, numbered: bool, bookmarks: Vec<String>) {
        let mut source = source.trim().to_string();
        let mut numbered = numbered;
        // Word's own numbering: `formula#(1)`.
        if let Some(at) = source.rfind(" \\# ") {
            if is_number(source[at + 4..].trim()) {
                source.truncate(at);
                numbered = true;
            }
        }
        let source = self.checked(&source);
        self.push(BlockKind::Equation { source, numbered, label: String::new() }, bookmarks);
    }

    /// A formula that typesets, or its text in quotes, reported.
    fn checked(&mut self, typst: &str) -> String {
        let none = |_: &str| -> Option<usize> { None };
        match crate::typst_math::convert(typst, &none) {
            Ok(_) => typst.to_string(),
            Err(e) => {
                let short: String = typst.chars().take(60).collect();
                self.warn(format!("a formula is not converted ({e}) and shows its text: {short}"));
                format!("\"{}\"", typst.replace('\\', "\\\\").replace('"', "\\\""))
            }
        }
    }

    /// The figures of the pictures of a paragraph.
    fn pictures(&mut self, pictures: &[(String, f64, String, [f64; 4])]) {
        for (part, width, description, shares) in pictures {
            let Some(src) = self.picture_file(part) else { continue };
            // The crop in points of the picture, read at 72 pixels an inch.
            let crop = shares.iter().any(|s| *s > 0.0).then(|| {
                let bytes = self.files.iter().find(|(f, _)| *f == src).map(|(_, b)| b.as_slice());
                bytes.and_then(deck_core::transfer::image_size).map(|(w, h)| {
                    let (w, h) = (f64::from(w), f64::from(h));
                    let round = |v: f64| (v * 100.0).round() / 100.0;
                    [round(shares[0] * w), round(shares[1] * h), round(shares[2] * w), round(shares[3] * h)]
                })
            });
            let fraction = (width / self.text_width).clamp(0.05, 1.0);
            let width = ((fraction * 100.0).round() / 100.0).min(1.0);
            let (caption, bookmarks) = self.pending_caption.take().unwrap_or_default();
            self.push(
                BlockKind::Figure {
                    src,
                    caption,
                    label: String::new(),
                    width: Some(width),
                    panels: vec![],
                    alt: alt_text(description),
                    landscape: false,
                    wide: false,
                    crop: crop.flatten(),
                },
                bookmarks,
            );
        }
    }

    /// The file of a picture in the document's folder, written once.
    fn picture_file(&mut self, part: &str) -> Option<String> {
        if let Some(name) = self.written.get(part) {
            return Some(name.clone());
        }
        if part.contains("/charts/") && part.ends_with(".xml") {
            return self.chart_file(part);
        }
        if part.contains("/diagrams/") && part.ends_with(".xml") {
            return self.smartart_file(part);
        }
        let bytes = self.package.part(part).ok()?.to_vec();
        let file = part.rsplit('/').next().unwrap_or(part).to_string();
        let extension = file.rsplit('.').next().unwrap_or("").to_lowercase();
        if matches!(extension.as_str(), "emf" | "wmf" | "tif" | "tiff") {
            self.warn(format!(
                "picture {file} is in a format decker cannot show ({extension}): replace it with a PNG, JPEG or SVG"
            ));
        }
        let mut name = format!("assets/{file}");
        let mut n = 2;
        while self.files.iter().any(|(f, _)| *f == name) {
            name = format!("assets/{n}-{file}");
            n += 1;
        }
        self.files.push((name.clone(), bytes));
        self.written.insert(part.to_string(), name.clone());
        Some(name)
    }

    /// The Typst figure of a chart part, written once: `figures/chart1.typ`.
    fn chart_file(&mut self, part: &str) -> Option<String> {
        let Some(source) = self.package.xml(part).ok().and_then(|xml| chart::typst(&xml)) else {
            self.once(
                "chart kinds",
                "charts decker cannot draw (surface charts, or with no data) are left out: paste them as pictures",
            );
            return None;
        };
        self.once("charts", "charts are redrawn by Typst figures (figures/chart1.typ…): their data is in the figure, their colors are decker's");
        let n = self.files.iter().filter(|(f, _)| f.starts_with("figures/chart")).count() + 1;
        let name = format!("figures/chart{n}.typ");
        self.files.push((name.clone(), source.into_bytes()));
        self.written.insert(part.to_string(), name.clone());
        Some(name)
    }

    /// The Typst figure of SmartArt's data part, written once:
    /// `figures/smartart1.typ`.
    fn smartart_file(&mut self, part: &str) -> Option<String> {
        let source = self.package.xml(part).ok().and_then(|xml| smartart::typst(&xml))?;
        self.once("smartart", "SmartArt is redrawn by Typst figures (figures/smartart1.typ…): its text and structure are kept, its look is decker's");
        let n = self.files.iter().filter(|(f, _)| f.starts_with("figures/smartart")).count() + 1;
        let name = format!("figures/smartart{n}.typ");
        self.files.push((name.clone(), source.into_bytes()));
        self.written.insert(part.to_string(), name.clone());
        Some(name)
    }

    /// A caption: of the figure or the table just before, or of the next
    /// table or figure.
    fn caption(&mut self, runs: Vec<Run>, bookmarks: Vec<String>) {
        let (runs, number) = strip_caption_name(merge(runs));
        let runs = strip_runs(runs);
        // `Figure 2.1`: numbered within sections.
        if let Some((section, within)) = number.split_once('.') {
            let section_like = section.chars().all(|c| c.is_ascii_digit())
                || section.len() == 1 && section.chars().all(|c| c.is_ascii_uppercase());
            let number_like = !within.is_empty() && within.chars().all(|c| c.is_ascii_digit() || "IVXLCDM".contains(c));
            if !section.is_empty() && section_like && number_like {
                self.paper.layout.figures_by_section = true;
            }
        }
        let last = self.last_block.and_then(|id| self.paper.blocks.iter_mut().find(|b| b.id == id));
        if let Some(block) = last {
            if let BlockKind::Figure { caption, .. }
            | BlockKind::Table { caption, .. }
            | BlockKind::Code { caption, .. } = &mut block.kind
            {
                if caption.is_empty() {
                    *caption = runs;
                    let id = block.id;
                    for b in bookmarks {
                        self.bookmarks.entry(b).or_insert(id);
                    }
                    // A caption after this one belongs to the next block.
                    self.last_block = None;
                    return;
                }
            }
        }
        self.pending_caption = Some((runs, bookmarks));
    }

    fn table(&mut self, table: Node) {
        let rows: Vec<Node> = table.children().filter(|n| n.has_tag_name((NS_W, "tr"))).collect();
        // A numbered equation, as Word lays it out: the formula and its
        // number in the cells of one row.
        if rows.len() == 1 {
            let cells: Vec<Node> = rows[0].children().filter(|n| n.has_tag_name((NS_W, "tc"))).collect();
            let formula = cells.iter().find_map(|c| {
                c.descendants().find(|n| n.has_tag_name((NS_M, "oMathPara")) || n.has_tag_name((NS_M, "oMath")))
            });
            if let Some(formula) = formula {
                let mut bookmarks = vec![];
                let mut number = String::new();
                // Whether the number is in a cell before the formula's.
                let mut left = None;
                let mut formula_seen = false;
                for cell in &cells {
                    let mut inline = Inline::default();
                    for p in cell.children().filter(|n| n.has_tag_name((NS_W, "p"))) {
                        self.inline(p, &mut inline);
                    }
                    formula_seen |= cell.descendants().any(|n| n == formula);
                    let text = inline.text();
                    if !text.trim().is_empty() && left.is_none() {
                        left = Some(!formula_seen);
                    }
                    number.push_str(text.trim());
                    bookmarks.extend(inline.bookmarks);
                }
                if number.is_empty() || is_number(&number) {
                    if !number.is_empty() && !self.equation_side_seen {
                        self.equation_side_seen = true;
                        self.paper.layout.equation_numbers_left = left == Some(true);
                    }
                    let source = Converter::formula(formula);
                    self.equation(&source, !number.is_empty(), bookmarks);
                    return;
                }
            }
        }
        let mut out: Vec<Vec<Vec<Run>>> = vec![];
        // The alignment of each cell's first paragraph.
        let mut aligns: Vec<Vec<deck_core::model::Align>> = vec![];
        let mut header = false;
        let mut pictures = vec![];
        let mut bookmarks = vec![];
        // Each cell's pictures, text and bookmarks: panels, maybe.
        // Ruled between its columns, by its borders or Word's Table Grid
        // style: a table ruled round its cells.
        let properties = child(table, "tblPr");
        let inside = properties
            .and_then(|p| child(p, "tblBorders"))
            .and_then(|b| child(b, "insideV"))
            .and_then(|v| attr(v, "val"))
            .is_some_and(|v| !matches!(v, "none" | "nil"));
        let styled = properties
            .and_then(|p| child(p, "tblStyle"))
            .and_then(|s| attr(s, "val"))
            .is_some_and(|s| s.eq_ignore_ascii_case("TableGrid"));
        if inside || styled {
            self.paper.layout.table_grid = true;
        }
        let mut cell_parts: Vec<CellParts> = vec![];
        // The merged cells, across (gridSpan) and down (vMerge).
        let mut spans: Vec<Span> = vec![];
        for (r, row) in rows.iter().enumerate() {
            if r == 0 {
                header = child(*row, "trPr").is_some_and(|p| child(p, "tblHeader").is_some());
            }
            let mut cells = vec![];
            let mut row_aligns = vec![];
            for cell in row.children().filter(|n| n.has_tag_name((NS_W, "tc"))) {
                let jc = cell
                    .children()
                    .find(|n| n.has_tag_name((NS_W, "p")))
                    .and_then(|p| child(p, "pPr"))
                    .and_then(|p| child(p, "jc"))
                    .and_then(|j| attr(j, "val"));
                let align = match jc {
                    Some("center") => deck_core::model::Align::Center,
                    Some("right" | "end") => deck_core::model::Align::Right,
                    _ => deck_core::model::Align::Left,
                };
                let tcpr = child(cell, "tcPr");
                let span: usize = tcpr
                    .and_then(|p| child(p, "gridSpan"))
                    .and_then(|n| attr(n, "val"))
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(1);
                let continued =
                    tcpr.and_then(|p| child(p, "vMerge")).is_some_and(|m| attr(m, "val") != Some("restart"));
                let column = cells.len();
                let span = span.clamp(1, 50);
                let above = spans.iter_mut().find(|s| s.column == column && s.row + s.rows == r);
                match above {
                    Some(above) if continued => above.rows += 1,
                    _ if continued && r > 0 => spans.push(Span { row: r - 1, column, rows: 2, columns: span }),
                    _ => spans.push(Span { row: r, column, rows: 1, columns: span }),
                }
                let mut inline = Inline::default();
                for (k, p) in cell.children().filter(|n| n.has_tag_name((NS_W, "p"))).enumerate() {
                    if k > 0 {
                        inline.runs.push(Run::plain(" "));
                    }
                    self.inline(p, &mut inline);
                }
                for formula in &inline.display {
                    inline.runs.push(Run::plain(format!("${formula}$")));
                }
                let runs = if continued { vec![] } else { strip_runs(merge(inline.runs)) };
                cell_parts.push((inline.pictures.clone(), runs.clone(), inline.bookmarks.clone()));
                pictures.extend(std::mem::take(&mut inline.pictures));
                bookmarks.extend(std::mem::take(&mut inline.bookmarks));
                cells.push(runs);
                for _ in 0..span.max(1) {
                    row_aligns.push(align);
                }
                for _ in 1..span.max(1) {
                    cells.push(vec![]);
                }
            }
            out.push(cells);
            aligns.push(row_aligns);
        }
        let text: usize = out.iter().flatten().flatten().map(|r| r.text.trim().len()).sum();
        // A table that lays out pictures, one a cell, under each its
        // letter "(a)": the panels of a figure.
        let lettered = |runs: &[Run]| panel_letter_end(&runs_text(runs)).is_some();
        let with_pictures: Vec<_> = cell_parts.iter().filter(|c| !c.0.is_empty()).collect();
        if !with_pictures.is_empty()
            && text < 600
            && with_pictures.iter().all(|c| c.0.len() == 1 && (c.1.is_empty() || lettered(&c.1)))
            && cell_parts.iter().filter(|c| lettered(&c.1)).count() >= 2
        {
            let mut panels = vec![];
            let mut marks = vec![];
            for (k, (pictures, runs, bookmarks)) in with_pictures.into_iter().enumerate() {
                let Some(src) = self.picture_file(&pictures[0].0) else { continue };
                // The letter goes, and what is before it: Typst writes it.
                let mut runs = runs.clone();
                let mut cut = panel_letter_end(&runs_text(&runs)).unwrap_or(0);
                for run in runs.iter_mut() {
                    let len = run.text.len();
                    if cut >= len {
                        run.text.clear();
                        cut -= len;
                    } else {
                        run.text = run.text[cut..].to_string();
                        break;
                    }
                }
                runs.retain(|r| !r.text.is_empty());
                panels.push(Panel { src, caption: strip_runs(runs), label: String::new() });
                marks.extend(bookmarks.iter().map(|b| (b.clone(), k)));
            }
            // Its caption follows it (one before it belongs to something else).
            if let Some((runs, more)) = self.pending_caption.take() {
                self.push(BlockKind::Paragraph(Paragraph { runs, ..Default::default() }), more);
            }
            let figure = BlockKind::Figure {
                src: String::new(),
                caption: vec![],
                label: String::new(),
                width: None,
                panels,
                alt: String::new(),
                landscape: false,
                wide: false,
                crop: None,
            };
            let id = self.push(figure, vec![]);
            for (b, k) in marks {
                self.panel_bookmarks.entry(b).or_insert((id, k));
            }
            return;
        }
        // A table that lays out pictures: its pictures.
        if !pictures.is_empty() && text < 200 {
            self.pictures(&pictures);
            return;
        }
        if r#out.is_empty() {
            return;
        }
        if !header {
            header =
                out[0].iter().all(|cell| !cell.is_empty() && cell.iter().all(|r| r.bold || r.text.trim().is_empty()));
        }
        // The header's bold is the table's, not its text's.
        if header {
            for cell in &mut out[0] {
                for run in cell.iter_mut() {
                    run.bold = false;
                }
            }
        }
        let (caption, more) = self.pending_caption.take().unwrap_or_default();
        bookmarks.extend(more);
        // A column is aligned as its last row is (the header is often centred).
        let mut align = aligns.last().cloned().unwrap_or_default();
        while align.last() == Some(&deck_core::model::Align::Left) {
            align.pop();
        }
        let columns = out.iter().map(Vec::len).max().unwrap_or(0);
        for row in &mut out {
            row.resize(columns, vec![]);
        }
        let spans = tidy_spans(&spans, out.len(), columns);
        self.push(
            BlockKind::Table {
                rows: out,
                header,
                align,
                spans,
                caption,
                label: String::new(),
                widths: vec![],
                landscape: false,
                wide: false,
            },
            bookmarks,
        );
        self.pictures(&pictures);
    }

    /// A paragraph of the list of references.
    fn reference(&mut self, text: &str, bookmarks: &[String], numbering: Option<&(String, u8)>) {
        // decker's own export: the bookmark is the key.
        let own = bookmarks.iter().find_map(|b| b.strip_prefix("_Cite_")).map(str::to_string);
        let mut text = text.to_string();
        let number = if let Some(rest) = text.strip_prefix('[') {
            let end = rest.find(']').unwrap_or(0);
            let n = rest[..end].trim().parse::<usize>().ok();
            if n.is_some() {
                text = rest[end + 1..].trim().to_string();
            }
            n
        } else if numbering.is_some() {
            Some(self.typed_references.len() + 1)
        } else {
            None
        };
        let key = own.unwrap_or_else(|| match number {
            Some(n) => format!("ref{n}"),
            // An author–year list: the key of the first author and the year.
            None => match author_year(&text) {
                Some((name, year)) => {
                    let base = format!("{}{year}", ascii_key(&name));
                    let mut key = base.clone();
                    let mut letter = b'a';
                    while self.typed_references.iter().any(|(k, _)| *k == key) {
                        key = format!("{base}{}", letter as char);
                        letter += 1;
                    }
                    self.typed_names.push((name, year, key.clone()));
                    key
                }
                None => format!("ref{}", self.typed_references.len() + 1),
            },
        });
        self.typed_references.push((key, text));
    }

    // ----- the text -----

    /// Reads what a paragraph (or any run container) holds into `out`.
    fn inline(&mut self, node: Node, out: &mut Inline) {
        for n in node.children().filter(|n| n.is_element()) {
            let ns = n.tag_name().namespace();
            let name = n.tag_name().name();
            if ns == Some(NS_M) {
                match name {
                    "oMathPara" => out.display.push(Converter::formula(n)),
                    "oMath" => {
                        let formula = Converter::formula(n);
                        let formula = self.checked(&formula);
                        self.emit(out, Run::plain(format!("${formula}$")));
                    }
                    _ => {}
                }
                continue;
            }
            if ns != Some(NS_W) {
                continue;
            }
            match name {
                "r" => self.run(n, out),
                "hyperlink" => {
                    let anchor = attr(n, "anchor").unwrap_or("");
                    let url = n.attribute((NS_R, "id")).and_then(|id| self.hyperlinks.get(id)).cloned();
                    if let Some(key) = anchor.strip_prefix("_Cite_") {
                        self.emit(out, Run::plain(format!("{OPEN}C{key}{CLOSE}")));
                    } else if anchor.starts_with("_Ref") && self.fields.is_empty() {
                        // A link to a bookmark of a cross-reference (decker's
                        // to the panels of figures): a reference.
                        let mut inside = Inline::default();
                        self.inline(n, &mut inside);
                        let shown = inside.text();
                        self.emit(out, Run::plain(format!("{OPEN}R{anchor}{SHOWN}{shown}{CLOSE}")));
                    } else if let Some(url) = url.filter(|_| self.fields.is_empty()) {
                        let mut inside = Inline::default();
                        self.inline(n, &mut inside);
                        for run in link_runs(inside.runs, &url) {
                            self.emit(out, run);
                        }
                    } else {
                        self.inline(n, out);
                    }
                }
                "fldSimple" => {
                    let instruction = attr(n, "instr").unwrap_or("").to_string();
                    self.fields.push(Field { instruction, showing: true, ..Field::default() });
                    self.inline(n, out);
                    self.end_field(out);
                }
                "bookmarkStart" => {
                    if let Some(name) = attr(n, "name") {
                        if name != "_GoBack" {
                            out.bookmarks.push(name.to_string());
                        }
                    }
                }
                "commentRangeStart" | "commentRangeEnd" => {
                    let id = attr(n, "id").unwrap_or("").to_string();
                    let count = self.comment_numbers.len();
                    let number = *self.comment_numbers.entry(id).or_insert(count);
                    let mark =
                        if name == "commentRangeStart" { comments::start(number) } else { comments::end(number) };
                    if let Some(mark) = mark {
                        self.emit(out, Run::plain(mark.to_string()));
                    }
                }
                // Tracked changes, kept as such.
                "ins" | "moveTo" | "del" | "moveFrom" => {
                    let kind =
                        if matches!(name, "ins" | "moveTo") { RevisionKind::Insertion } else { RevisionKind::Deletion };
                    let revision = Revision {
                        kind,
                        author: attr(n, "author").unwrap_or("").to_string(),
                        date: attr(n, "date").unwrap_or("").to_string(),
                    };
                    let outer = self.revision.replace(revision);
                    self.inline(n, out);
                    self.revision = outer;
                }
                "smartTag" | "customXml" | "sdtContent" => self.inline(n, out),
                "sdt" => {
                    if let Some(content) = child(n, "sdtContent") {
                        self.inline(content, out);
                    }
                }
                _ => {}
            }
        }
    }

    /// Puts a run where it goes: in the field being shown, or in the text.
    fn emit(&mut self, out: &mut Inline, run: Run) {
        match self.fields.last_mut() {
            Some(field) if field.showing => field.shown.push(run),
            Some(_) => {}
            None => out.runs.push(run),
        }
    }

    fn run(&mut self, r: Node, out: &mut Inline) {
        let rpr = child(r, "rPr");
        let on = |name: &str| {
            rpr.and_then(|p| child(p, name)).is_some_and(|n| !matches!(attr(n, "val"), Some("0" | "false" | "off")))
        };
        let vertical = rpr.and_then(|p| child(p, "vertAlign")).and_then(|n| attr(n, "val")).unwrap_or("");
        let style = Run {
            bold: on("b"),
            italic: on("i"),
            underline: rpr
                .and_then(|p| child(p, "u"))
                .is_some_and(|n| !matches!(attr(n, "val"), Some("none" | "0" | "false"))),
            strike: on("strike") || on("dstrike"),
            smallcaps: on("smallCaps"),
            // Highlighted in any colour, or shaded as Word's "text
            // highlight" of other programs.
            highlight: rpr
                .and_then(|p| child(p, "highlight"))
                .is_some_and(|n| !matches!(attr(n, "val"), Some("none") | None))
                || rpr
                    .and_then(|p| child(p, "shd"))
                    .and_then(|n| attr(n, "fill"))
                    .is_some_and(|f| !matches!(f.to_ascii_lowercase().as_str(), "auto" | "ffffff" | "")),
            script: match vertical {
                "superscript" => Script::Super,
                "subscript" => Script::Sub,
                _ => Script::Normal,
            },
            color: rpr
                .and_then(|p| child(p, "color"))
                .and_then(|n| attr(n, "val"))
                .filter(|v| *v != "auto" && *v != "000000")
                .and_then(|v| Color::from_hex(&format!("#{v}")).ok()),
            size: rpr
                .and_then(|p| child(p, "sz"))
                .and_then(|n| attr(n, "val"))
                .and_then(|v| v.parse::<f64>().ok())
                .map(|h| h / 2.0)
                .filter(|s| (s - self.paper.layout.size).abs() > 0.25),
            // A character style of the document's own.
            style: rpr
                .and_then(|p| child(p, "rStyle"))
                .and_then(|n| attr(n, "val"))
                .and_then(|id| self.styles.get(id))
                .filter(|s| s.character)
                .map(|s| deck_core::paper::style_name(&s.name))
                .filter(|s| !s.is_empty()),
            ..Run::default()
        };
        let symbol_font = rpr
            .and_then(|p| child(p, "rFonts"))
            .and_then(|n| attr(n, "ascii"))
            .is_some_and(|f| f.eq_ignore_ascii_case("symbol"));
        let mut text = String::new();
        let flush = |reader: &mut Self, out: &mut Inline, text: &mut String| {
            if text.is_empty() {
                return;
            }
            reader.emit(out, Run { text: escape(text), revision: reader.revision.clone(), ..style.clone() });
            text.clear();
        };
        for n in r.children().filter(|n| n.is_element()) {
            match (n.tag_name().namespace(), n.tag_name().name()) {
                (Some(NS_W), "t" | "delText") => {
                    let t = n.text().unwrap_or("");
                    if symbol_font {
                        text.extend(t.chars().map(symbol));
                    } else {
                        text.push_str(t);
                    }
                }
                (Some(NS_W), "tab") | (Some(NS_W), "ptab") => text.push(' '),
                (Some(NS_W), "noBreakHyphen") => text.push('-'),
                (Some(NS_W), "sym") => {
                    let code = attr(n, "char").and_then(|c| u32::from_str_radix(c, 16).ok()).unwrap_or(0);
                    let code = if code >= 0xF000 { code - 0xF000 } else { code };
                    if let Some(c) = char::from_u32(code) {
                        text.push(if attr(n, "font").is_some_and(|f| f.eq_ignore_ascii_case("symbol")) {
                            symbol(c)
                        } else {
                            c
                        });
                    }
                }
                (Some(NS_W), "br") => match attr(n, "type") {
                    Some("page") => {
                        flush(self, out, &mut text);
                        out.break_after_text |= !out.text().trim().is_empty();
                        out.page_break = true;
                    }
                    Some("column") => {}
                    _ => {
                        flush(self, out, &mut text);
                        self.emit(out, Run::plain("\n"));
                    }
                },
                (Some(NS_W), "cr") => {
                    flush(self, out, &mut text);
                    self.emit(out, Run::plain("\n"));
                }
                (Some(NS_W), "lastRenderedPageBreak") => {}
                (Some(NS_W), "fldChar") => {
                    flush(self, out, &mut text);
                    match attr(n, "fldCharType") {
                        Some("begin") => {
                            let data = n
                                .children()
                                .find(|c| c.has_tag_name((NS_W, "fldData")))
                                .and_then(|d| d.text())
                                .map(|text| {
                                    use base64::Engine;
                                    let text: String = text.chars().filter(|c| !c.is_whitespace()).collect();
                                    let bytes =
                                        base64::engine::general_purpose::STANDARD.decode(text).unwrap_or_default();
                                    String::from_utf8_lossy(&bytes).into_owned()
                                })
                                .unwrap_or_default();
                            self.fields.push(Field { data, ..Field::default() })
                        }
                        Some("separate") => {
                            if let Some(field) = self.fields.last_mut() {
                                field.showing = true;
                                let instruction = field.instruction.trim();
                                if instruction.to_uppercase().starts_with("TOC") {
                                    self.pending_contents = Some(toc_kind(instruction));
                                }
                                if instruction.to_uppercase().starts_with("INDEX") {
                                    self.pending_index = true;
                                }
                            }
                        }
                        Some("end") => self.end_field(out),
                        _ => {}
                    }
                }
                (Some(NS_W), "instrText" | "delInstrText") => {
                    if let Some(field) = self.fields.last_mut() {
                        if !field.showing {
                            field.instruction.push_str(n.text().unwrap_or(""));
                        }
                    }
                }
                (Some(NS_W), "footnoteReference") | (Some(NS_W), "endnoteReference") => {
                    flush(self, out, &mut text);
                    let id = attr(n, "id").unwrap_or("");
                    let endnote = n.tag_name().name() == "endnoteReference";
                    let note = if endnote { self.endnotes.get(id) } else { self.footnotes.get(id) };
                    if let Some(note) = note.cloned() {
                        self.emit(out, Run::plain(format!("^[{note}]")));
                    }
                }
                (Some(NS_W), "drawing") => {
                    flush(self, out, &mut text);
                    self.drawing(n, out);
                }
                (Some(NS_W), "pict") | (Some(NS_W), "object") => {
                    flush(self, out, &mut text);
                    self.vml(n, out);
                }
                (Some(NS_M), "oMath") => {
                    flush(self, out, &mut text);
                    let formula = Converter::formula(n);
                    let formula = self.checked(&formula);
                    self.emit(out, Run::plain(format!("${formula}$")));
                }
                _ => {}
            }
        }
        flush(self, out, &mut text);
        // Text boxes in a drawing of this run.
        for content in r.descendants().filter(|n| n.has_tag_name((NS_W, "txbxContent"))) {
            for p in content.children().filter(|n| n.has_tag_name((NS_W, "p"))) {
                let mut inner = Inline::default();
                self.inline(p, &mut inner);
                let text = inner.text();
                if !text.trim().is_empty() {
                    out.boxes.push(text.trim().to_string());
                }
            }
        }
    }

    /// Citations of works a reference manager describes (CSL items): `@key`
    /// marks, each work's entry written once.
    fn cite(&mut self, items: Vec<serde_json::Value>, shown: &str) -> Vec<Run> {
        if shown.chars().any(char::is_alphabetic) && shown.chars().filter(char::is_ascii_digit).count() >= 4 {
            self.author_year += 1;
        }
        let mut text = String::new();
        for item in items {
            let id = item.get("id").map(|v| v.to_string()).unwrap_or_default();
            let key = match self.work_keys.get(&id) {
                Some(key) => key.clone(),
                None => {
                    let taken: Vec<String> = self.works.iter().map(|(k, _)| k.clone()).collect();
                    let key = cite::key(&item, &taken);
                    self.works.push((key.clone(), cite::bibtex(&item, &key)));
                    if !id.is_empty() {
                        self.work_keys.insert(id, key.clone());
                    }
                    key
                }
            };
            text.push_str(&format!("{OPEN}C{key}{CLOSE}"));
            if let Some(locator) = item.get(cite::LOCATOR).and_then(serde_json::Value::as_str) {
                text.push_str(&format!("[{}]", locator.replace(['[', ']'], "")));
            }
        }
        vec![Run::plain(text)]
    }

    /// Ends the innermost field: what it shows goes in the text, as it is
    /// or as what its instruction stands for.
    fn end_field(&mut self, out: &mut Inline) {
        let Some(field) = self.fields.pop() else { return };
        let instruction = field.instruction.trim().to_string();
        let word = instruction.split_whitespace().next().unwrap_or("").to_uppercase();
        let shown: String = field.shown.iter().map(|r| r.text.as_str()).collect();
        let runs: Vec<Run> = match word.as_str() {
            "REF" => {
                let target = instruction.split_whitespace().nth(1).unwrap_or("").to_string();
                vec![Run::plain(format!("{OPEN}R{target}{SHOWN}{shown}{CLOSE}"))]
            }
            // The page of a bookmark.
            "PAGEREF" => {
                let target = instruction.split_whitespace().nth(1).unwrap_or("").to_string();
                vec![Run::plain(format!("{OPEN}P{target}{SHOWN}{shown}{CLOSE}"))]
            }
            "ADDIN" if instruction.contains("CSL_CITATION") => match cite::csl_citation(&instruction) {
                Some(items) => self.cite(items, &shown),
                None => field.shown,
            },
            // EndNote's data of a citation, stored apart: the citation's.
            "ADDIN" if instruction.contains("EN.CITE.DATA") => {
                if let Some(citation) = self.fields.last_mut() {
                    citation.instruction.push_str(&field.data);
                }
                vec![]
            }
            "ADDIN" if instruction.contains("EN.CITE") => match cite::endnote(&instruction) {
                Some(items) => self.cite(items, &shown),
                None => {
                    self.once("endnote", "some citations of EndNote hold no readable data and stay as their text: export the library as BibTeX to cite them");
                    field.shown
                }
            },
            "CITATION" => {
                let items: Vec<serde_json::Value> = cite::word_citation(&instruction)
                    .iter()
                    .filter_map(|tag| self.word_sources.iter().find(|s| s["id"] == tag.as_str()).cloned())
                    .collect();
                if items.is_empty() {
                    self.once(
                        "word citations",
                        "citations of Word's own manager whose source is not in the document stay as their text",
                    );
                    field.shown
                } else {
                    self.cite(items, &shown)
                }
            }
            // An address, not a place of the document (`\l "bookmark"`).
            "HYPERLINK" => {
                // `HYPERLINK "address"`, or unquoted; `\l "bookmark"` is a place.
                let rest = instruction[word.len()..].trim_start();
                let url = match rest.strip_prefix('"') {
                    Some(quoted) => quoted.split('"').next(),
                    None => rest.split_whitespace().next().filter(|u| !u.starts_with('\\')),
                };
                match url {
                    Some(url) => link_runs(field.shown, url),
                    None => field.shown,
                }
            }
            "TOC" | "BIBLIOGRAPHY" | "INDEX" => vec![],
            // An index entry: the word before it.
            "XE" => {
                if self.fields.is_empty() {
                    deck_core::paper::mark_last_word(&mut out.runs, &xe_term(&instruction));
                }
                vec![]
            }
            "ADDIN" if instruction.contains("BIBL") || instruction.contains("EN.REFLIST") => vec![],
            _ => field.shown,
        };
        for run in runs {
            self.emit(out, run);
        }
    }

    /// The picture of a DrawingML drawing, with its width.
    fn drawing(&mut self, drawing: Node, out: &mut Inline) {
        let blip = drawing.descendants().find(|n| n.has_tag_name((NS_A, "blip")));
        let id = blip.and_then(|b| b.attribute((NS_R, "embed")).or_else(|| b.attribute((NS_R, "link"))));
        // A chart, or SmartArt's data: its part, drawn by a Typst figure
        // (see `picture_file`).
        let chart =
            drawing.descendants().find(|n| n.tag_name().name() == "chart").and_then(|c| c.attribute((NS_R, "id")));
        let smartart =
            drawing.descendants().find(|n| n.tag_name().name() == "relIds").and_then(|c| c.attribute((NS_R, "dm")));
        let Some(part) = id.or(chart).or(smartart).and_then(|id| self.relationships.get(id)).cloned() else {
            if drawing.descendants().any(|n| n.tag_name().name() == "chart") {
                self.once(
                    "chart data",
                    "some charts are left out: their data is not in the document (paste them as pictures)",
                );
            } else if drawing.descendants().any(|n| n.tag_name().name() == "relIds") {
                self.once("smartart data", "some SmartArt is left out: its data is not in the document");
            }
            return;
        };
        let width = drawing
            .descendants()
            .find(|n| n.has_tag_name((NS_WP, "extent")))
            .and_then(|e| e.attribute("cx"))
            .and_then(|cx| cx.parse::<f64>().ok())
            .map(|cx| cx / EMU_PER_PT)
            .unwrap_or(self.text_width * 0.8);
        let description = drawing
            .descendants()
            .find(|n| n.has_tag_name((NS_WP, "docPr")))
            .and_then(|d| d.attribute("descr"))
            .unwrap_or("")
            .to_string();
        // Word's crop: thousandths of a percent off each edge.
        let crop = drawing.descendants().find(|n| n.has_tag_name((NS_A, "srcRect"))).map_or([0.0; 4], |rect| {
            let share = |name: &str| {
                rect.attribute(name).and_then(|v| v.parse::<f64>().ok()).map_or(0.0, |v| (v / 100_000.0).max(0.0))
            };
            [share("l"), share("b"), share("r"), share("t")]
        });
        out.pictures.push((part, width, description, crop));
    }

    /// A picture of the older VML kind.
    fn vml(&mut self, node: Node, out: &mut Inline) {
        let Some(data) = node.descendants().find(|n| n.has_tag_name((NS_V, "imagedata"))) else { return };
        let Some(part) = data.attribute((NS_R, "id")).and_then(|id| self.relationships.get(id)).cloned() else {
            return;
        };
        let width = node
            .descendants()
            .find(|n| n.has_tag_name((NS_V, "shape")))
            .and_then(|s| s.attribute("style"))
            .and_then(|style| style.split(';').find_map(|p| p.trim().strip_prefix("width:")))
            .and_then(|w| w.trim().strip_suffix("pt").and_then(|v| v.parse::<f64>().ok()))
            .unwrap_or(self.text_width * 0.8);
        if node.has_tag_name((NS_W, "object")) {
            self.once("objects", "embedded objects (old equations, OLE) are read as their pictures");
        }
        out.pictures.push((part, width, String::new(), [0.0; 4]));
    }

    // ----- the end -----

    fn finish(&mut self) {
        // How numbered lists are numbered: the first one's levels.
        if let Some(id) = self.list_numbering.clone() {
            let levels = self.numbering.get(&id).cloned().unwrap_or_default();
            let symbols: Vec<char> = (0..3u8)
                .map(|level| match levels.get(&level).map(String::as_str) {
                    Some("lowerLetter") => 'a',
                    Some("upperLetter") => 'A',
                    Some("lowerRoman") => 'i',
                    Some("upperRoman") => 'I',
                    _ => '1',
                })
                .collect();
            let first = self.numbering_texts.get(&id).and_then(|t| t.get(&0)).cloned().unwrap_or_else(|| "%1.".into());
            let (prefix, suffix) = first.split_once("%1").unwrap_or(("", "."));
            self.paper.layout.list_numbering = deck_core::paper::Layout::list_pattern(prefix, &symbols, suffix);
        }
        // A template without headings: numbered as its Heading 1 style is.
        let template_numbered = self.headings.is_empty()
            && match self.styles.values().find(|s| s.name == "heading 1").and_then(|s| s.numbering.clone()) {
                Some((id, _)) if self.format(&(id.clone(), 0)).is_some_and(|f| f != "none") => {
                    self.heading_numbering.get_or_insert(id);
                    true
                }
                _ => false,
            };
        // How the headings are numbered: the numerals of Word's levels.
        if let Some(levels) = self.heading_numbering.as_ref().and_then(|id| self.numbering.get(id)) {
            let symbol = |level: u8| match levels.get(&level).map(String::as_str) {
                Some("lowerLetter") => 'a',
                Some("upperLetter") => 'A',
                Some("lowerRoman") => 'i',
                Some("upperRoman") => 'I',
                _ => '1',
            };
            let symbols = [symbol(0), symbol(1), symbol(2)];
            let mut pattern = if symbols.iter().all(|c| *c == '1') {
                "1.1".to_string()
            } else if symbols[1] == symbols[2] {
                format!("{}.{}", symbols[0], symbols[1])
            } else {
                format!("{}.{}.{}", symbols[0], symbols[1], symbols[2])
            };
            let first = self.heading_numbering.as_ref().and_then(|id| self.numbering_texts.get(id));
            if first.and_then(|t| t.get(&0)).is_some_and(|t| t.trim_end().ends_with('.')) {
                pattern.push('.');
            }
            self.paper.layout.heading_numbering = pattern;
        }
        // Headings: numbered when Word or the author numbers them.
        let numbered_somewhere = template_numbered || self.headings.iter().any(|(_, word, hand)| *word || *hand);
        self.paper.layout.heading_numbers = numbered_somewhere;
        if numbered_somewhere {
            let unnumbered: HashSet<u64> =
                self.headings.iter().filter(|(_, w, h)| !w && !h).map(|(id, _, _)| *id).collect();
            for block in &mut self.paper.blocks {
                let id = block.id;
                if let BlockKind::Heading { numbered, appendix, .. } = &mut block.kind {
                    *numbered = !unnumbered.contains(&id) || *appendix;
                }
            }
        } else {
            for block in &mut self.paper.blocks {
                if let BlockKind::Heading { numbered, .. } = &mut block.kind {
                    *numbered = true;
                }
            }
        }

        // Labels for what the text refers to, and for the bookmarks of decker's export.
        let mut referred: HashSet<String> = HashSet::new();
        for block in &self.paper.blocks {
            for text in block_texts(&block.kind) {
                let mut rest = text;
                while let Some(at) = rest.find(OPEN) {
                    let after = &rest[at + OPEN.len_utf8()..];
                    if let Some(name) = after.strip_prefix('R').or_else(|| after.strip_prefix('P')) {
                        let end = name.find(SHOWN).unwrap_or(name.len());
                        referred.insert(name[..end].to_string());
                    }
                    rest = after;
                }
            }
        }
        let mut labels: HashMap<String, String> = HashMap::new();
        let mut used: HashSet<String> = HashSet::new();
        let mut names: Vec<(String, u64)> = self.bookmarks.iter().map(|(b, id)| (b.clone(), *id)).collect();
        names.sort_by_key(|(b, id)| (*id, b.clone()));
        let mut counts: HashMap<&str, usize> = HashMap::new();
        for (bookmark, id) in names {
            let own = own_label(&bookmark);
            if own.is_none() && !referred.contains(&bookmark) {
                continue;
            }
            let Some(block) = self.paper.blocks.iter_mut().find(|b| b.id == id) else { continue };
            let prefix = match &block.kind {
                BlockKind::Heading { .. } => "sec",
                BlockKind::Equation { .. } => "eq",
                BlockKind::Figure { .. } => "fig",
                BlockKind::Table { .. } => "tab",
                BlockKind::Code { .. } => "lst",
                BlockKind::Theorem { kind, .. } if kind != "proof" => "thm",
                _ => continue,
            };
            let existing = block.label().to_string();
            let label = if !existing.is_empty() {
                existing
            } else {
                let mut label = own.unwrap_or_else(|| {
                    let n = counts.entry(prefix).or_insert(0);
                    *n += 1;
                    format!("{prefix}:{n}")
                });
                while used.contains(&label) {
                    label.push('x');
                }
                match &mut block.kind {
                    BlockKind::Heading { label: l, .. }
                    | BlockKind::Equation { label: l, .. }
                    | BlockKind::Figure { label: l, .. }
                    | BlockKind::Table { label: l, .. }
                    | BlockKind::Code { label: l, .. }
                    | BlockKind::Theorem { label: l, .. } => *l = label.clone(),
                    _ => {}
                }
                label
            };
            // An equation referred to needs its number.
            if let BlockKind::Equation { numbered, .. } = &mut block.kind {
                *numbered = true;
            }
            used.insert(label.clone());
            labels.insert(bookmark, label);
        }

        // The panels of figures.
        let mut panel_names: Vec<(String, (u64, usize))> =
            self.panel_bookmarks.iter().map(|(b, at)| (b.clone(), *at)).collect();
        panel_names.sort_by_key(|(b, at)| (*at, b.clone()));
        for (bookmark, (id, k)) in panel_names {
            let own = own_label(&bookmark);
            if own.is_none() && !referred.contains(&bookmark) {
                continue;
            }
            let Some(block) = self.paper.blocks.iter_mut().find(|b| b.id == id) else { continue };
            let BlockKind::Figure { panels, .. } = &mut block.kind else { continue };
            let Some(panel) = panels.get_mut(k) else { continue };
            if panel.label.is_empty() {
                let mut label = own.unwrap_or_else(|| {
                    let n = counts.entry("fig").or_insert(0);
                    *n += 1;
                    format!("fig:{n}")
                });
                while used.contains(&label) {
                    label.push('x');
                }
                panel.label = label;
            }
            used.insert(panel.label.clone());
            labels.insert(bookmark, panel.label.clone());
        }

        // The bibliography: the works of a reference manager, or the list typed as text.
        let mut keys: Vec<String> = vec![];
        let mut bib = String::new();
        for (key, entry) in &self.works {
            keys.push(key.clone());
            bib.push_str(entry);
            bib.push('\n');
        }
        let typed = std::mem::take(&mut self.typed_references);
        let numbered_list = !typed.is_empty() && self.works.is_empty();
        if numbered_list {
            for (key, text) in &typed {
                keys.push(key.clone());
                let text = text.replace(['{', '}'], "");
                bib.push_str(&format!("@misc{{{key},\n  note = {{{text}}},\n}}\n\n"));
            }
            self.warn("the references typed in the document are kept as they are printed, in typst/references.bib: their authors, titles and years are not told apart".into());
        }
        if !bib.is_empty() {
            self.files.push(("typst/references.bib".into(), bib.into_bytes()));
            // Numbers, as most documents typed in Word cite, unless the
            // document cites authors and years.
            let style =
                if self.author_year > 0 || numbered_list && !self.typed_names.is_empty() { "apa" } else { "ieee" };
            self.paper.bibliography = Some(Bibliography { file: "references.bib".into(), style: style.into() });
        }

        // The texts: references, citations.
        let numbers: HashMap<String, String> =
            typed.iter().filter_map(|(k, _)| k.strip_prefix("ref").map(|n| (n.to_string(), k.clone()))).collect();
        let kinds: HashMap<String, &'static str> = self
            .paper
            .blocks
            .iter()
            .filter(|b| !b.label().is_empty())
            .map(|b| {
                let kind = match &b.kind {
                    BlockKind::Equation { .. } => "eq",
                    _ => "other",
                };
                (b.label().to_string(), kind)
            })
            .collect();
        let names = std::mem::take(&mut self.typed_names);
        let cited = std::cell::RefCell::new(HashSet::<String>::new());
        let fix = |text: &str| -> String {
            let text = resolve(text, &labels, &kinds);
            if !numbered_list {
                return text;
            }
            let text = author_year_citations(&numbered_citations(&text, &numbers), &names);
            let mut cited = cited.borrow_mut();
            for (key, _) in &typed {
                if text.contains(&format!("@{key}")) {
                    cited.insert(key.clone());
                }
            }
            text
        };
        for block in &mut self.paper.blocks {
            match &mut block.kind {
                BlockKind::Heading { runs, .. }
                | BlockKind::ListItem { runs, .. }
                | BlockKind::Theorem { runs, .. }
                | BlockKind::Quote { runs } => fix_runs(runs, &fix),
                BlockKind::Paragraph(p) => fix_runs(&mut p.runs, &fix),
                BlockKind::Figure { caption, .. } | BlockKind::Code { caption, .. } => fix_runs(caption, &fix),
                BlockKind::Table { rows, caption, .. } => {
                    fix_runs(caption, &fix);
                    for cell in rows.iter_mut().flatten() {
                        fix_runs(cell, &fix);
                    }
                }
                _ => {}
            }
        }
        let meta = &mut self.paper.meta;
        meta.abstract_text = fix(&meta.abstract_text);
        let uncited = typed.iter().filter(|(k, _)| !cited.borrow().contains(k)).count();
        if numbered_list && uncited > 0 {
            self.warnings.push(format!(
                "{uncited} of the {} references typed in the document are not cited where decker could see it: cite them with @key, or they are not printed",
                typed.len()
            ));
        }
        if meta.title.is_empty() {
            if let Some(title) = core_title(self.package) {
                meta.title = title;
            }
        }
        if self.paper.blocks.is_empty() {
            self.paper.paragraph("");
        }
        // The comments, once the text is final.
        let lost = comments::place(&mut self.paper, comments::read(self.package), &self.comment_numbers);
        let meta = &mut self.paper.meta;
        meta.title = comments::strip(&meta.title);
        meta.abstract_text = comments::strip(&meta.abstract_text);
        for affiliation in &mut meta.affiliations {
            *affiliation = comments::strip(affiliation);
        }
        if lost > 0 {
            self.warnings.push(format!(
                "{lost} comment(s) are on no words decker could find: they are kept, detached from the text"
            ));
        }
    }
}

/// The links of a part (`TargetMode="External"`), by relationship id.
fn external_links(package: &Package, part: &str) -> HashMap<String, String> {
    let (dir, file) = part.rsplit_once('/').unwrap_or(("", part));
    let Ok(xml) = package.xml(&format!("{dir}/_rels/{file}.rels")) else { return HashMap::new() };
    let Ok(doc) = Document::parse(&xml) else { return HashMap::new() };
    doc.root_element()
        .children()
        .filter(|n| {
            n.attribute("TargetMode") == Some("External")
                && n.attribute("Type").is_some_and(|t| t.ends_with("/hyperlink"))
        })
        .filter_map(|n| Some((n.attribute("Id")?.to_string(), n.attribute("Target")?.to_string())))
        .collect()
}

/// The text of a link as decker writes it: `[label](url)`, or the address
/// alone when it is what the link shows. Not an address decker links to:
/// the text alone.
fn link_runs(runs: Vec<Run>, url: &str) -> Vec<Run> {
    let url = url.trim().replace(' ', "%20").replace(')', "%29");
    let text: String = runs.iter().map(|r| r.text.as_str()).collect();
    if !deck_core::paper::is_url(&url) || text.trim().is_empty() || text.contains('\n') {
        return runs;
    }
    let style = runs.first().cloned().unwrap_or_default();
    let label = text.trim().replace('[', "(").replace(']', ")");
    // An address shown as it is (`www.x.org` going to `https://www.x.org`).
    let bare = matches!(deck_core::paper::links(&label)[..], [deck_core::paper::Linked::Link { url: shown, .. }]
        if deck_core::paper::link_target(shown) == url);
    let link = if bare { label } else { format!("[{label}]({url})") };
    // The spaces around the words stay outside the link.
    let lead = &text[..text.len() - text.trim_start().len()];
    let trail = &text[text.trim_end().len()..];
    vec![Run { text: format!("{lead}{link}{trail}"), math: false, ..style }]
}

/// The texts of a block where references may be.
/// What a `TOC` field lists: the captions of figures or tables with
/// `\c "Figure"` (by its word), else the headings.
fn toc_kind(instruction: &str) -> Contents {
    let mut words = instruction.split_whitespace();
    while let Some(word) = words.next() {
        if word == "\\c" {
            let label = words.next().unwrap_or("").trim_matches('"').to_lowercase();
            return if label.starts_with("tab") || label.starts_with("tav") {
                Contents::Tables
            } else {
                Contents::Figures
            };
        }
    }
    Contents::Sections
}

fn block_texts(kind: &BlockKind) -> Vec<&str> {
    match kind {
        BlockKind::Heading { runs, .. }
        | BlockKind::ListItem { runs, .. }
        | BlockKind::Theorem { runs, .. }
        | BlockKind::Quote { runs } => runs.iter().map(|r| r.text.as_str()).collect(),
        BlockKind::Paragraph(p) => p.runs.iter().map(|r| r.text.as_str()).collect(),
        BlockKind::Figure { caption, .. } | BlockKind::Code { caption, .. } => {
            caption.iter().map(|r| r.text.as_str()).collect()
        }
        BlockKind::Table { rows, caption, .. } => {
            caption.iter().chain(rows.iter().flatten().flatten()).map(|r| r.text.as_str()).collect()
        }
        _ => vec![],
    }
}

fn fix_runs(runs: &mut [Run], fix: &dyn Fn(&str) -> String) {
    for run in runs.iter_mut() {
        if run.text.contains([OPEN, '[', '(']) {
            run.text = fix(&run.text);
        }
    }
}

/// The label decker's Word export gave a bookmark (`_Ref3_eq_dispersion`
/// is `eq:dispersion`).
fn own_label(bookmark: &str) -> Option<String> {
    let rest = bookmark.strip_prefix("_Ref")?;
    let at = rest.find('_')?;
    if !rest[..at].chars().all(|c| c.is_ascii_digit()) || at == 0 {
        return None;
    }
    let name = &rest[at + 1..];
    if name.is_empty() {
        return None;
    }
    for prefix in ["eq", "fig", "tab", "sec", "lst", "thm", "lem", "prop", "cor", "def", "rem"] {
        if let Some(after) = name.strip_prefix(prefix).and_then(|r| r.strip_prefix('_')) {
            return Some(format!("{prefix}:{after}"));
        }
    }
    Some(name.to_string())
}

/// The words that name what a reference points to, which Typst writes
/// itself (`Figure 2`): left out before a reference.
const DESIGNATORS: &[&str] = &[
    "section",
    "sections",
    "sect.",
    "sec.",
    "§",
    "equation",
    "equations",
    "eq.",
    "eqs.",
    "eqn.",
    "figure",
    "figures",
    "fig.",
    "figs.",
    "table",
    "tables",
    "tab.",
    "listing",
    "listings",
    "appendix",
    "chapter",
    "abschnitt",
    "gleichung",
    "abbildung",
    "abb.",
    "tabelle",
    "anhang",
    "équation",
    "tableau",
    "annexe",
    "sección",
    "ecuación",
    "figura",
    "tabla",
    "listado",
    "apéndice",
    "theorem",
    "lemma",
    "proposition",
    "corollary",
    "definition",
    "remark",
    "example",
    "théorème",
    "lemme",
    "corollaire",
    "définition",
    "remarque",
    "exemple",
];

/// A text with its references and citations written as `@name`.
fn resolve(text: &str, labels: &HashMap<String, String>, kinds: &HashMap<String, &str>) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(OPEN) {
        let before = &rest[..at];
        let after = &rest[at + OPEN.len_utf8()..];
        let Some(end) = after.find(CLOSE) else { break };
        let inner = &after[..end];
        rest = &after[end + CLOSE.len_utf8()..];
        if let Some(key) = inner.strip_prefix('C') {
            out.push_str(before);
            out.push_str(&format!("{OPEN}@{key}{CLOSE}"));
            continue;
        }
        let page = inner.starts_with('P');
        let inner = &inner[1..];
        let (name, shown) = inner.split_once(SHOWN).unwrap_or((inner, ""));
        match labels.get(name) {
            // "page 3": the word goes, the reference prints it.
            Some(label) if page => {
                let trimmed = before.trim_end_matches([' ', '\u{a0}']);
                let word_at = trimmed.rfind(|c: char| c.is_whitespace() || c == '(').map_or(0, |at| at + 1);
                let word = trimmed[word_at..].trim_end_matches('.').to_lowercase();
                let pages = ["page", "p", "pp", "seite", "s", "página", "pagina", "sida", "side", "strona", "страница"];
                out.push_str(if pages.contains(&word.as_str()) { &trimmed[..word_at] } else { before });
                out.push_str(&format!("@{label}[page]"));
            }
            Some(label) => {
                // "see Figure 2": the word goes, Typst writes it.
                let mut before = before.to_string();
                let trimmed = before.trim_end_matches([' ', '\u{a0}']);
                let lower = trimmed.to_lowercase();
                if let Some(word) = DESIGNATORS.iter().find(|w| lower.ends_with(*w)) {
                    let cut = trimmed.len() - word.len();
                    let boundary = cut == 0 || !trimmed[..cut].chars().last().is_some_and(char::is_alphanumeric);
                    if boundary {
                        before.truncate(cut);
                    }
                }
                // "(3)": an equation's parentheses are Typst's too.
                let equation = kinds.get(label) == Some(&"eq");
                if equation && before.ends_with('(') && rest.starts_with(')') {
                    before.pop();
                    rest = &rest[1..];
                }
                out.push_str(&before);
                out.push('@');
                out.push_str(label);
                // A letter after a reference would lengthen its name.
                if rest.starts_with(|c: char| c.is_alphanumeric() || c == '_' || c == ':') {
                    out.push('\u{200B}');
                }
            }
            None => {
                out.push_str(before);
                out.push_str(&escape(shown));
            }
        }
    }
    out.push_str(rest);
    citations(&out)
}

/// Citations next to each other, with what Word wrote around them
/// (`[1, 2]`, `(Lovelace, 1843; Fourier, 1822)`), as `@a @b`.
fn citations(text: &str) -> String {
    let marked = |s: &str| s.starts_with(OPEN) && s[OPEN.len_utf8()..].starts_with('@');
    let mut out = String::new();
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut i = 0;
    while i < chars.len() {
        let (at, c) = chars[i];
        if c == OPEN && marked(&text[at..]) {
            // A group: citations separated by commas, semicolons or spaces.
            let mut keys = vec![];
            let mut k = i;
            loop {
                let (p, _) = chars[k];
                let Some(end) = text[p..].find(CLOSE) else { break };
                keys.push(text[p + OPEN.len_utf8() + 1..p + end].to_string());
                k = chars.iter().position(|(q, _)| *q == p + end + CLOSE.len_utf8()).unwrap_or(chars.len());
                let mut j = k;
                while j < chars.len() && matches!(chars[j].1, ',' | ';' | ' ' | '\u{a0}') {
                    j += 1;
                }
                if j < chars.len() && chars[j].1 == OPEN && marked(&text[chars[j].0..]) {
                    k = j;
                    continue;
                }
                break;
            }
            // The brackets around the group are Typst's to write.
            let trimmed = out.trim_end_matches(' ').len();
            if out[..trimmed].ends_with(['[', '(']) && k < chars.len() && matches!(chars[k].1, ']' | ')') {
                out.truncate(trimmed - 1);
                if !out.is_empty() && !out.ends_with(' ') {
                    out.push(' ');
                }
                k += 1;
            }
            out.push_str(&keys.iter().map(|key| format!("@{key}")).collect::<Vec<_>>().join(" "));
            if k < chars.len() && (chars[k].1.is_alphanumeric() || chars[k].1 == '_') {
                out.push('\u{200B}');
            }
            i = k;
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

/// `[1]`, `[1, 3]`, `[2–4]` as citations of the numbered references.
fn numbered_citations(text: &str, numbers: &HashMap<String, String>) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('[') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let Some(end) = after.find(']') else {
            out.push('[');
            rest = after;
            continue;
        };
        let inside = &after[..end];
        let mut keys = vec![];
        let mut ok = !inside.trim().is_empty();
        for part in inside.split([',', ';']) {
            let part = part.trim();
            let range: Vec<&str> = part.split(['–', '-', '—']).map(str::trim).collect();
            match range.as_slice() {
                [one] => match numbers.get(*one) {
                    Some(key) => keys.push(key.clone()),
                    None => ok = false,
                },
                [from, to] => match (from.parse::<usize>(), to.parse::<usize>()) {
                    (Ok(a), Ok(b)) if a <= b && b - a < 50 => {
                        for n in a..=b {
                            match numbers.get(&n.to_string()) {
                                Some(key) => keys.push(key.clone()),
                                None => ok = false,
                            }
                        }
                    }
                    _ => ok = false,
                },
                _ => ok = false,
            }
        }
        if ok {
            out.push_str(&keys.iter().map(|k| format!("@{k}")).collect::<Vec<_>>().join(" "));
        } else {
            out.push('[');
            out.push_str(inside);
            out.push(']');
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

/// The first author's family name and the year of a reference typed as
/// text: `Smith, A. (2020). Waves.` gives `("Smith", "2020")`.
fn author_year(text: &str) -> Option<(String, String)> {
    let name: String = text.trim().chars().take_while(|c| c.is_alphabetic() || matches!(c, '-' | '\'' | '’')).collect();
    if name.chars().count() < 2 || !name.starts_with(char::is_uppercase) {
        return None;
    }
    let year = text
        .split(|c: char| !c.is_ascii_digit())
        .find(|w| w.len() == 4 && (w.starts_with("1") || w.starts_with("20")))?;
    Some((name, year.to_string()))
}

/// A name in letters for a key: `Ångström` is `angstrom`.
fn ascii_key(name: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    name.nfd().filter(char::is_ascii_alphanumeric).collect::<String>().to_lowercase()
}

/// `(Smith, 2020; Jones et al., 2019)` as citations of the entries of an
/// author–year list. A group where one citation is not known stays as it is.
fn author_year_citations(text: &str, names: &[(String, String, String)]) -> String {
    if names.is_empty() {
        return text.to_string();
    }
    let find = |part: &str| -> Option<&str> {
        let part = part.trim();
        let part = ["e.g.,", "e.g.", "see also", "see", "cf."]
            .iter()
            .find_map(|w| part.strip_prefix(w))
            .unwrap_or(part)
            .trim();
        let digits = part.rfind(|c: char| c.is_ascii_digit())?;
        let year_start = part[..=digits].rfind(|c: char| !c.is_ascii_digit()).map_or(0, |i| i + 1);
        let year = &part[year_start..=digits];
        let suffix = part[digits + 1..].trim();
        let who = part[..year_start].trim().trim_end_matches(',').trim();
        let first = who.split([' ', ',']).next().unwrap_or("");
        let candidates: Vec<&(String, String, String)> =
            names.iter().filter(|(n, y, _)| n == first && y == year).collect();
        match (candidates.as_slice(), suffix) {
            ([one], "") => Some(one.2.as_str()),
            (many, s) if s.len() == 1 => {
                let index = (s.as_bytes()[0].checked_sub(b'a')?) as usize;
                many.get(index).map(|c| c.2.as_str())
            }
            _ => None,
        }
    };
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('(') {
        let after = &rest[at + 1..];
        let Some(end) = after.find(')') else { break };
        let inside = &after[..end];
        let keys: Option<Vec<&str>> = inside.split(';').map(find).collect();
        match keys {
            Some(keys) if !keys.is_empty() => {
                let before = rest[..at].trim_end_matches([' ', '\u{a0}']);
                out.push_str(before);
                if !before.is_empty() {
                    out.push(' ');
                }
                out.push_str(&keys.iter().map(|k| format!("@{k}")).collect::<Vec<_>>().join(" "));
                if after[end + 1..].starts_with(|c: char| c.is_alphanumeric()) {
                    out.push(' ');
                }
            }
            _ => {
                out.push_str(&rest[..at + 1]);
                out.push_str(inside);
                out.push(')');
            }
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

/// Text from Word, written for the document: a dollar is not a formula.
fn escape(text: &str) -> String {
    text.replace('$', "$dollar$")
}

/// A character of the Symbol font, as Unicode.
fn symbol(c: char) -> char {
    const FROM: &str = "abgdezhqiklmnxoprstuvwcyjfABGDEZHQIKLMNXOPRSTUWCYF";
    const TO: &str = "αβγδεζηθικλμνξοπρστυϖωχψϕφΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡΣΤΥΩΧΨΦ";
    match FROM.chars().position(|f| f == c) {
        Some(i) => TO.chars().nth(i).unwrap_or(c),
        None => c,
    }
}

/// Runs of the same style as one.
fn merge(runs: Vec<Run>) -> Vec<Run> {
    let mut out: Vec<Run> = vec![];
    for run in runs {
        if run.text.is_empty() {
            continue;
        }
        match out.last_mut() {
            Some(last) if Run { text: String::new(), ..last.clone() } == Run { text: String::new(), ..run.clone() } => {
                last.text.push_str(&run.text)
            }
            _ => out.push(run),
        }
    }
    out
}

/// Runs without the spaces at their ends, nor the marks of references
/// still unresolved (they are resolved in `finish`).
fn strip_runs(mut runs: Vec<Run>) -> Vec<Run> {
    if let Some(first) = runs.first_mut() {
        first.text = first.text.trim_start().to_string();
    }
    if let Some(last) = runs.last_mut() {
        last.text = last.text.trim_end().to_string();
    }
    runs.retain(|r| !r.text.is_empty());
    runs
}

/// `Figure 2: `, `Table 1. ` or `Table IV. ` at the start of a caption:
/// Typst writes it. The caption without it, and its number (`2`, `2.1`).
fn strip_caption_name(mut runs: Vec<Run>) -> (Vec<Run>, String) {
    let text: String = runs.iter().map(|r| r.text.as_str()).collect();
    let trimmed = text.trim_start();
    let lead = text.len() - trimmed.len();
    let word_end = trimmed.find(|c: char| c.is_whitespace() || c == '\u{a0}').unwrap_or(0);
    if word_end == 0 {
        return (runs, String::new());
    }
    let after_word = trimmed[word_end..].trim_start_matches([' ', '\u{a0}']);
    let number_end =
        after_word.find(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '-')).unwrap_or(after_word.len());
    let number = after_word[..number_end].trim_end_matches('.');
    // A number, a letter (appendix A), or Roman numerals (Table IV).
    let roman = number.len() <= 8 && number.chars().all(|c| "IVXLCDM".contains(c));
    if number.is_empty()
        || !number.chars().any(|c| c.is_ascii_digit())
            && !(number.len() == 1 && number.chars().all(|c| c.is_ascii_uppercase()))
            && !roman
    {
        return (runs, String::new());
    }
    let number = number.to_string();
    let rest = &after_word[number_end..];
    let rest = rest.trim_start_matches([' ', '\u{a0}', ':', '.', '–', '—', '-', '|']);
    let mut cut = lead + (trimmed.len() - rest.len());
    for run in runs.iter_mut() {
        let len = run.text.len();
        if cut >= len {
            run.text.clear();
            cut -= len;
        } else {
            run.text = run.text[cut..].to_string();
            break;
        }
    }
    runs.retain(|r| !r.text.is_empty());
    (runs, number)
}

/// A theorem as Word shows it: its head in bold (`Theorem 2 (Stokes). `,
/// `Lemme 3. `), a proof's in italics (`Proof. `, `Proof of Theorem 1. `),
/// in English or French. Its kind, its name and its text, without the
/// head, the italics of the statement nor the square that ends a proof.
fn theorem(runs: &[Run]) -> Option<(String, String, Vec<Run>)> {
    let first = runs.first()?;
    let text: String = runs.iter().map(|r| r.text.as_str()).collect();
    let word_end = text.find(|c: char| !c.is_alphabetic()).unwrap_or(text.len());
    let word = &text[..word_end];
    let kind = deck_core::paper::THEOREMS
        .iter()
        .map(|(k, _)| *k)
        .find(|k| ["en", "fr"].iter().any(|l| deck_core::paper::theorem_word(k, l) == word))
        .or_else(|| (word == "Preuve").then_some("proof"))?;
    let proof = kind == "proof";
    if !(if proof { first.italic || first.bold } else { first.bold }) || !first.text.starts_with(word) {
        return None;
    }
    let rest = &text[word_end..];
    let (name, after) = if proof {
        // "Proof. " or "Proof of Theorem 1. ": the head ends at the first full stop.
        let end = rest.find(". ").or_else(|| rest.strip_suffix('.').map(|r| r.len()))?;
        let more = &rest[..end];
        if more.chars().count() > 60 || !(more.is_empty() || more.starts_with(' ')) {
            return None;
        }
        let name = if more.is_empty() { String::new() } else { shown_text(&text[..word_end + end]) };
        (name, &rest[end + 1..])
    } else {
        let r = rest.trim_start_matches([' ', '\u{a0}']);
        let number = r.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(r.len());
        let digits = r[..number].trim_end_matches('.');
        if digits.is_empty() || !digits.starts_with(|c: char| c.is_ascii_digit()) {
            return None;
        }
        let r = r[digits.len()..].trim_start_matches([' ', '\u{a0}']);
        let (name, r) = match r.strip_prefix('(') {
            Some(inner) => {
                let close = inner.find(')')?;
                (shown_text(inner[..close].trim()), inner[close + 1..].trim_start_matches([' ', '\u{a0}']))
            }
            None => (String::new(), r),
        };
        (name, r.strip_prefix('.')?)
    };
    if !(after.is_empty() || after.starts_with([' ', '\u{a0}'])) {
        return None;
    }
    // The runs without the head.
    let mut cut = text.len() - after.len();
    let mut out: Vec<Run> = runs.to_vec();
    for run in out.iter_mut() {
        let len = run.text.len();
        if cut >= len {
            run.text.clear();
            cut -= len;
        } else {
            run.text = run.text[cut..].to_string();
            break;
        }
    }
    out.retain(|r| !r.text.is_empty());
    let mut out = strip_runs(out);
    if proof {
        if let Some(last) = out.last_mut() {
            last.text = last.text.trim_end_matches(['∎', '□', '■', ' ', '\u{a0}']).to_string();
        }
        out.retain(|r| !r.text.is_empty());
    }
    // A statement set in italics: the italics are the theorem's (a
    // formula, upright in Word, among them).
    let formula = |r: &Run| {
        let t = r.text.trim();
        t.is_empty() || t.len() > 1 && t.starts_with('$') && t.ends_with('$')
    };
    if out.iter().any(|r| !formula(r)) && out.iter().filter(|r| !formula(r)).all(|r| r.italic) {
        for run in &mut out {
            run.italic = false;
        }
    }
    Some((kind.to_string(), name, merge(out)))
}

/// Text with the marks of its references replaced by what they show.
fn shown_text(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(OPEN) {
        out.push_str(&rest[..at]);
        let after = &rest[at + OPEN.len_utf8()..];
        let Some(end) = after.find(CLOSE) else { return out };
        let inner = &after[..end];
        out.push_str(inner.split_once(SHOWN).map(|(_, s)| s).unwrap_or(""));
        rest = &after[end + CLOSE.len_utf8()..];
    }
    out.push_str(rest);
    out
}

/// The number of columns of a section (1 when it does not say).
fn section_columns(section: Node) -> u8 {
    child(section, "cols").and_then(|c| attr(c, "num")).and_then(|n| n.parse().ok()).unwrap_or(1)
}

/// Whether a section's pages are turned sideways.
fn sideways(section: Node) -> bool {
    let Some(size) = child(section, "pgSz") else { return false };
    let number = |name: &str| attr(size, name).and_then(|v| v.parse::<f64>().ok());
    attr(size, "orient") == Some("landscape") || matches!((number("w"), number("h")), (Some(w), Some(h)) if w > h)
}

/// The alternative text of a picture: its description, unless that is
/// only the name of its file.
fn alt_text(description: &str) -> String {
    let d = description.trim();
    let file = !d.contains(' ')
        && d.rsplit_once('.')
            .is_some_and(|(_, e)| (1..=5).contains(&e.len()) && e.chars().all(|c| c.is_ascii_alphanumeric()));
    if file {
        String::new()
    } else {
        d.to_string()
    }
}

/// A cell of a table: its pictures (part, width, description), its text
/// and its bookmarks.
type CellParts = (Vec<(String, f64, String, [f64; 4])>, Vec<Run>, Vec<String>);

/// Where the letter of a panel ends in its caption: after `(a)` or `a)`
/// at its start or after a space.
fn panel_letter_end(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    (0..bytes.len()).find_map(|i| {
        if i > 0 && !bytes[i - 1].is_ascii_whitespace() {
            return None;
        }
        let at = if bytes[i] == b'(' { i + 1 } else { i };
        let letter = bytes.get(at).is_some_and(u8::is_ascii_lowercase);
        (letter && bytes.get(at + 1) == Some(&b')') && bytes.get(at + 2).is_none_or(|b| b.is_ascii_whitespace()))
            .then_some(at + 2)
    })
}

/// The text of runs, its styles left out (for the title block).
fn runs_text(runs: &[Run]) -> String {
    runs.iter().map(|r| r.text.as_str()).collect::<String>()
}

/// Text as one line.
fn plain(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `(1)`, `(2.3)`, `(A.1)`: the number of an equation.
fn is_number(text: &str) -> bool {
    let text = text.trim();
    let Some(inner) = text.strip_prefix('(').and_then(|t| t.strip_suffix(')')) else { return false };
    !inner.is_empty() && inner.len() < 12 && inner.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
}

/// A heading's number typed by hand (`2.1 Method`, `3. Results`): the
/// title without it.
fn strip_number(text: &str) -> Option<String> {
    let end = text.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(text.len());
    let number = &text[..end];
    if number.is_empty() || !number.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    // A year is not a number of a section.
    if !number.contains('.') && number.parse::<u32>().map_or(true, |n| n > 99) {
        return None;
    }
    let rest = &text[end..];
    if !rest.starts_with([' ', '\u{a0}', '\t']) {
        return None;
    }
    let rest = rest.trim();
    (!rest.is_empty()).then(|| rest.to_string())
}

/// The texts of a paragraph, with whether each is superscript.
fn scripted_text(p: Node) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = vec![];
    for r in p.descendants().filter(|n| n.has_tag_name((NS_W, "r"))) {
        let superscript = child(r, "rPr")
            .and_then(|p| child(p, "vertAlign"))
            .and_then(|n| attr(n, "val"))
            .is_some_and(|v| v == "superscript");
        let text: String = r.children().filter(|n| n.has_tag_name((NS_W, "t"))).filter_map(|n| n.text()).collect();
        if text.is_empty() {
            continue;
        }
        match out.last_mut() {
            Some((last, s)) if *s == superscript => last.push_str(&text),
            _ => out.push((text, superscript)),
        }
    }
    out
}

/// The title in the document's properties.
fn core_title(package: &Package) -> Option<String> {
    let xml = package.xml("docProps/core.xml").ok()?;
    let doc = Document::parse(&xml).ok()?;
    let title = doc.descendants().find(|n| n.tag_name().name() == "title")?.text()?.trim().to_string();
    (!title.is_empty()).then_some(title)
}

fn num_pr(node: Node) -> Option<(String, u8)> {
    let id = child(node, "numId").and_then(|n| attr(n, "val"))?.to_string();
    let level = child(node, "ilvl").and_then(|n| attr(n, "val")).and_then(|v| v.parse().ok()).unwrap_or(0);
    Some((id, level))
}

fn child<'a, 'i>(node: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    node.children().find(|c| c.has_tag_name((NS_W, name)))
}

/// A `w:` attribute.
fn attr<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    node.attribute((NS_W, name)).or_else(|| node.attribute(name))
}

const REFERENCE_TITLES: &[&str] = &[
    "references",
    "reference",
    "bibliography",
    "literature",
    "literature cited",
    "works cited",
    "references cited",
    "références",
    "références bibliographiques",
    "bibliographie",
    "literatur",
    "literaturverzeichnis",
    "referencias",
    "bibliografía",
    "riferimenti",
    "bibliografia",
];

const APPENDIX_WORDS: &[&str] = &["appendix", "annexe", "anhang", "apéndice", "appendice", "annex"];

const KEYWORD_WORDS: &[&str] = &[
    "keywords",
    "key words",
    "key-words",
    "index terms",
    "mots-clés",
    "mots clés",
    "mots-clefs",
    "schlüsselwörter",
    "schlagwörter",
    "palabras clave",
];

/// The term of an `XE "term"` field: unquoted, with `term:sub`
/// subentries joined by a comma.
fn xe_term(instruction: &str) -> String {
    let rest = instruction.trim_start()[2..].trim_start();
    let quoted = match rest.strip_prefix('"') {
        Some(inner) => {
            let mut term = String::new();
            let mut chars = inner.chars();
            while let Some(c) = chars.next() {
                match c {
                    '\\' => term.extend(chars.next().map(|c| if c == ':' { '\u{1}' } else { c })),
                    '"' => break,
                    c => term.push(c),
                }
            }
            term
        }
        None => rest.split_whitespace().next().unwrap_or("").to_string(),
    };
    let parts: Vec<String> = quoted.split(':').map(|p| p.replace('\u{1}', ":").trim().to_string()).collect();
    parts.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests;

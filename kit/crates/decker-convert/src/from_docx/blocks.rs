//! The body: each paragraph and table, said what it is from its style and content.
//!
//! The body of `word/document.xml` is a list of paragraphs (`<w:p>`) and tables
//! (`<w:tbl>`), with content controls (`<w:sdt>`) around some. A paragraph is read
//! (`inline.rs`), then its role decides what block it is: its style first (decker's
//! export names each), then what it holds (a displayed formula, a picture), then what
//! it starts with (a number, a theorem's head in bold).
//!
//! A paragraph that ends a section of pages holds the section's properties
//! (`<w:sectPr>`): the blocks of a section turned sideways are `landscape`, those of a
//! section of one column in a document of two are `wide`.

use decker_doc::{BlockAttrs, BlockKind, ListItem, Listing, Paragraph, Quote, Styled};
use decker_text::Text;
use roxmltree::Node;

use super::inline::Line;
use super::package::{attr, child, is, on, value};
use super::styles::Role;
use super::{text, Container, Importer};

/// Twentieths of a point in a point.
const TWIPS: f64 = 20.0;

/// The kinds of theorem that decker's style `Theorem` sets; the other kinds but proofs
/// are set in `Definition`.
const THEOREMS: [&str; 5] = ["theorem", "lemma", "proposition", "corollary", "conjecture"];

impl Importer<'_> {
    /// Reads the size of the page and its columns from the last section's properties:
    /// the width of a column of text, which the widths of pictures and tables are
    /// shares of.
    pub(super) fn page(&mut self, body: Node<'_, '_>) {
        let Some(section) = child(body, "sectPr") else { return };
        let twips = |node: Option<Node<'_, '_>>, name: &str| {
            node.and_then(|node| attr(node, name)).and_then(|value| value.parse::<f64>().ok())
        };
        let size = child(section, "pgSz");
        let margins = child(section, "pgMar");
        let (Some(width), Some(left), Some(right)) =
            (twips(size, "w"), twips(margins, "left"), twips(margins, "right"))
        else {
            return;
        };
        let columns = child(section, "cols");
        let count = twips(columns, "num").unwrap_or(1.0).max(1.0);
        let space = twips(columns, "space").unwrap_or(720.0);
        self.columns = count;
        self.full_width = (width - left - right) / TWIPS;
        self.text_width = ((width - left - right) - space * (count - 1.0)) / count / TWIPS;
        if let (Some(height), Some(top), Some(bottom)) =
            (twips(size, "h"), twips(margins, "top"), twips(margins, "bottom"))
        {
            self.landscape_width = (height - top - bottom) / TWIPS;
        }
    }

    /// Reads the blocks of the body, or of a content control in it.
    pub(super) fn body(&mut self, body: Node<'_, '_>) {
        for node in body.children().filter(Node::is_element) {
            if is(node, "p") {
                self.paragraph(node);
            } else if is(node, "tbl") {
                self.table(node);
            } else if is(node, "sdt") {
                if let Some(inside) = child(node, "sdtContent") {
                    self.body(inside);
                }
            } else if is(node, "customXml") {
                self.body(node);
            }
        }
        self.one_affiliation();
    }

    /// A paragraph of the body.
    fn paragraph(&mut self, node: Node<'_, '_>) {
        let properties = child(node, "pPr");
        let outline = value(properties, "outlineLvl").and_then(|level| level.parse().ok());
        let role = self.styles.role(value(properties, "pStyle"), outline);
        if on(properties, "pageBreakBefore") {
            self.push(BlockAttrs::default(), BlockKind::PageBreak, Vec::new());
        }
        // The entries of a table of contents, which Word makes again.
        let in_contents = self.fields.iter().any(|field| field.instruction.trim_start().starts_with("TOC"));
        let line = self.line(node);
        if let Some(listing) = line.listing {
            self.listing(listing);
        } else if !in_contents && !matches!(role, Role::ContentsEntry | Role::ContentsTitle) {
            self.paragraph_with_breaks(node, role, line);
        }
        self.boxed(node);
        if let Some(section) = properties.and_then(|properties| child(properties, "sectPr")) {
            self.section_end(section);
        }
    }

    /// A paragraph that may hold a page break: the break is a block before it, or after
    /// it when it comes after the paragraph's words.
    fn paragraph_with_breaks(&mut self, node: Node<'_, '_>, role: Role, line: Line) {
        if !line.page_break {
            self.block(node, role, line);
            return;
        }
        if !line.break_after_text {
            self.push(BlockAttrs::default(), BlockKind::PageBreak, Vec::new());
        }
        let after = line.break_after_text;
        self.block(node, role, line);
        if after {
            self.push(BlockAttrs::default(), BlockKind::PageBreak, Vec::new());
        }
    }

    /// A list the document makes: a table of contents, a list of figures, the index, a
    /// list of entries.
    fn listing(&mut self, listing: Listing) {
        if listing == Listing::Bibliography {
            self.bibliography_entry();
            return;
        }
        let last = self.blocks.last().map(|block| &block.kind);
        if last != Some(&BlockKind::Listing(listing)) {
            self.push(BlockAttrs::default(), BlockKind::Listing(listing), Vec::new());
        }
    }

    /// An entry of a printed bibliography, which decker makes again from the bibliography: the list
    /// is noted where it is, without its title.
    fn bibliography_entry(&mut self) {
        if self.bibliography_at.is_some() {
            return;
        }
        let titled = match self.blocks.last().map(|block| &block.kind) {
            Some(BlockKind::Heading(heading)) => self.is_references_title(&heading.text.to_plain()),
            _ => false,
        };
        if titled {
            self.blocks.pop();
        }
        self.bibliography_at = Some(self.blocks.len());
    }

    /// Whether a title is that of a list of entries.
    pub(super) fn is_references_title(&self, title: &str) -> bool {
        let title = title.trim().to_lowercase();
        let own = decker_layout::words(&self.document.meta.language).references.to_lowercase();
        title == own || ["references", "bibliography", "works cited", "literature"].contains(&title.as_str())
    }

    /// A paragraph read, made the block its role and content say.
    fn block(&mut self, node: Node<'_, '_>, role: Role, line: Line) {
        if role == Role::Bibliography {
            self.bibliography_entry();
            return;
        }
        // The title decker puts over the notes of the end is printed again from the layout.
        if line.bookmarks.iter().any(|name| name == crate::docx::NOTES_BOOKMARK) {
            return;
        }
        let blank = text::is_blank(&line.text());
        if blank && line.display.is_empty() && line.drawings.is_empty() && line.bookmarks.is_empty() {
            return;
        }
        if self.front(&role, &line) {
            return;
        }
        let attrs = BlockAttrs { revision: block_revision(&line), ..BlockAttrs::default() };
        if !line.display.is_empty() {
            self.equations(&line, attrs, line.bookmarks.clone());
        } else if !line.drawings.is_empty() {
            self.figure_paragraph(&line, line.bookmarks.clone());
        } else if role == Role::Caption {
            self.caption(&line);
        } else if role == Role::Credit {
            self.picture_credit(&line, attrs);
        } else if role == Role::CreditEntry {
            self.listing(Listing::Credits);
        } else if role == Role::Code {
            self.code_line(&line, attrs);
        } else if !blank {
            self.text_block(node, role, line, attrs);
        }
    }

    /// A paragraph of words: a heading, a list item, a quotation, a theorem, a styled
    /// paragraph, or a paragraph, which may continue the block before.
    fn text_block(&mut self, node: Node<'_, '_>, role: Role, line: Line, attrs: BlockAttrs) {
        let properties = child(node, "pPr");
        let numbering = properties.and_then(|properties| child(properties, "numPr")).and_then(super::styles::numbering);
        let numbering = numbering.or_else(|| self.styles.numbering(value(properties, "pStyle")));
        let numbering = numbering.filter(|(id, _)| id != "0");
        let text = text::trimmed(line.text());
        let bookmarks = line.bookmarks.clone();
        match role {
            Role::Heading(level) => self.heading(level, text, properties, attrs, bookmarks),
            _ if numbering.is_some() && !matches!(role, Role::Theorem(_)) => {
                let (id, level) = numbering.unwrap_or_default();
                self.list_item(&id, level, text, attrs, bookmarks);
            }
            Role::ListParagraph if self.container == Container::Item => self.continued(text, attrs, bookmarks),
            Role::Quote if self.container == Container::Quote => self.continued(text, attrs, bookmarks),
            Role::Quote => {
                self.push(attrs, BlockKind::Quote(Quote { text }), bookmarks);
            }
            Role::Term => {
                let message = "Definition lists were converted to paragraphs with the term in bold.";
                self.once("docx.definition-list", message);
                self.push(attrs, BlockKind::Paragraph(Paragraph { text: text::bold(text) }), bookmarks);
            }
            Role::Own(name) if self.container == Container::Styled(name.clone()) => {
                self.continued(text, attrs, bookmarks);
            }
            Role::Own(style) => {
                let enclosures = &decker_layout::words(&self.document.meta.language).letter.enclosures;
                let is_list = style == decker_doc::ENCLOSURES && self.document.layout.page.letter;
                let without = is_list.then(|| super::front::without_start(&text, enclosures)).flatten();
                let text = without.map_or(text, super::text::trimmed);
                self.push(attrs, BlockKind::Styled(Styled { style, text }), bookmarks);
            }
            role => self.paragraph_or_theorem(&role, &line, text, attrs),
        }
    }

    /// A paragraph that continues the block before: under a list item, in a quotation,
    /// a theorem or a styled paragraph.
    pub(super) fn continued(&mut self, text: Text, attrs: BlockAttrs, bookmarks: Vec<String>) {
        let attrs = BlockAttrs { continues: true, ..attrs };
        self.push(attrs, BlockKind::Paragraph(Paragraph { text }), bookmarks);
    }

    /// An item of a list, numbered by `numbering.xml` or bulleted.
    fn list_item(&mut self, id: &str, level: u8, text: Text, attrs: BlockAttrs, bookmarks: Vec<String>) {
        let ordered = self.numbering.format(id, level).is_some_and(|format| format != "bullet" && format != "none");
        let start = if ordered {
            self.counter.item(&self.numbering, id, level)
        } else {
            self.counter.bullet(level);
            None
        };
        let item = ListItem { level, ordered, start, text };
        self.push(attrs, BlockKind::ListItem(item), bookmarks);
    }

    /// The end of a section of pages: its blocks are turned sideways, or across the
    /// columns, when the section says.
    ///
    /// decker turns a block, on a page of its own, not a section: of a section of several blocks,
    /// only its figures, tables and code are turned, for which a page is turned, and its words
    /// stay on the pages around. Each of its paragraphs would have a page otherwise.
    fn section_end(&mut self, section: Node<'_, '_>) {
        let landscape = child(section, "pgSz").and_then(|size| attr(size, "orient")) == Some("landscape");
        let columns = child(section, "cols").and_then(|columns| attr(columns, "num")).and_then(|n| n.parse().ok());
        let wide = self.columns > 1.0 && columns.unwrap_or(1.0) < self.columns;
        let room = if landscape { self.landscape_width } else { self.full_width };
        let scale = self.text_width / room;
        // What is inside another block turns with it.
        let own = self.blocks[self.section_start..].iter().filter(|block| !block.attrs.continues).count();
        let is_kept = |kind: &BlockKind| {
            own > 1 && !matches!(kind, BlockKind::Figure(_) | BlockKind::Table(_) | BlockKind::Code(_))
        };
        let mut left_upright = false;
        for block in &mut self.blocks[self.section_start..] {
            let upright = is_kept(&block.kind);
            left_upright |= landscape && upright;
            let turned = landscape && !upright;
            block.attrs.landscape |= turned && !block.attrs.continues;
            block.attrs.wide |= wide && !landscape;
            if turned || wide && !landscape {
                // The widths were read as shares of a column of text.
                rescale(&mut block.kind, scale);
            }
        }
        self.section_start = self.blocks.len();
        if left_upright {
            self.once(
                "docx.sideways",
                "Some pages are turned sideways. Their figures and tables are, each on a page of its own; their words \
                 are on upright pages.",
            );
        }
    }
}

/// The tracked change of a whole paragraph: that of its mark, when all its words have
/// it too (a paragraph inserted or deleted whole, not a paragraph split or joined).
fn block_revision(line: &Line) -> Option<decker_text::Revision> {
    let mark = line.mark.clone()?;
    let text = line.text();
    let all = text.is_empty() || text::common_revision(&text).as_ref() == Some(&mark);
    all.then_some(mark)
}

/// Changes the widths of a figure or a table, read as shares of one room, into shares of
/// another, `scale` times as wide.
fn rescale(kind: &mut BlockKind, scale: f64) {
    let share = |width: &mut Option<f64>| {
        if let Some(width) = width {
            *width = (*width * scale * 100.0).round() / 100.0;
        }
    };
    match kind {
        BlockKind::Figure(figure) => share(&mut figure.width),
        BlockKind::Table(table) => table.columns.iter_mut().for_each(|column| share(&mut column.width)),
        _ => {}
    }
}

/// The style decker's export sets a kind of theorem in.
pub(super) fn theorem_style(kind: &str) -> &'static str {
    match kind {
        "proof" => "Proof",
        kind if THEOREMS.contains(&kind) => "Theorem",
        _ => "Definition",
    }
}

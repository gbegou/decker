//! The body of the document: the title block, then each block as Word paragraphs and
//! tables, then the list of entries when the document does not say where it goes, and the
//! properties of the last section of pages.
//!
//! The document is a flat list of blocks; a block that continues another (the second
//! paragraph of a quotation, a paragraph under a list item) says so. The writer keeps the
//! block such paragraphs belong to ([`Container`]) and gives them its style.
//!
//! A block turned sideways, or across the columns of a page in columns, is a section of
//! pages of its own: the section before it ends with a paragraph holding its properties
//! (`<w:sectPr>`), as Word does when one inserts a section break. So is a chapter, whose first
//! page has no running head, which Word says of a section only; printed on both sides, it
//! starts on a page on the right, and Word leaves a blank page before it when it must. And the notes kept for the end are
//! printed at the end of the section before the list of entries, as on decker's own pages.

use decker_doc::{letter_part, Block, BlockKind, Heading, ListItem, Listing, Theorem, ENCLOSURES, SIGNATURE};
use decker_text::{InlineKind, Revision, Text};

use super::answers::with_next;
use super::markup::{paragraph, plain_run, section_break, style, style_id, xml};
use super::numbering::{APPENDICES, BULLETS, LEVELS};
use super::sections::{PageNumbers, Shape, Start};
use super::Writer;

/// The paragraph Word needs between two tables, which it would otherwise join into one:
/// as small as Word allows.
const SPACER: &str = "<w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"20\" w:lineRule=\"exact\"/>\
                      <w:rPr><w:sz w:val=\"2\"/></w:rPr></w:pPr></w:p>";

/// The block the next blocks may continue.
#[derive(Debug, Clone, PartialEq)]
enum Container {
    /// None: a paragraph that says it continues is an ordinary one.
    Nothing,
    /// A quotation.
    Quote,
    /// A paragraph in a style of the document's own, by its id in Word.
    Styled(String),
    /// A list item, at its level.
    Item(u8),
    /// A theorem, with the id of its paragraph style.
    Theorem(&'static str),
}

/// The name of the bookmark on the title of the notes kept for the end.
pub(crate) const NOTES_BOOKMARK: &str = "_DeckerNotes";

/// A block that others may be inside of, and the list it goes on with.
struct Open {
    /// What the blocks inside it belong to.
    container: Container,
    /// The instance of Word's numbering of the numbered list being written there, if one is.
    list: Option<usize>,
    /// The numbers of the items of that list at each level, so far.
    counts: [u32; LEVELS],
}

/// Where the writer is in the flow of the body.
struct Flow {
    /// The block being written after those it is inside of, the outermost first.
    open: Vec<Open>,
    /// The shape of the pages of the current section.
    shape: Shape,
    /// Where the current section starts.
    start: Start,
    /// The first page of the current section opens the document or a chapter: it has no
    /// running head.
    opens: bool,
    /// How the pages of the current section are numbered.
    pages: PageNumbers,
    /// What was written last ends with a table.
    after_table: bool,
    /// The first line of a paragraph written now is pushed in, as on the pages: after another, and after a
    /// heading where the layout says so.
    indented: bool,
}

impl Flow {
    /// Goes to the next block, which is inside `depth` others. An item goes on with the list before it there.
    fn enter(&mut self, depth: usize, container: Container) {
        self.open.truncate(depth + 1);
        let goes_on = self.open.len() > depth && matches!(container, Container::Item(_));
        let before = if goes_on { self.open.pop() } else { None };
        self.open.truncate(depth);
        let (list, counts) = before.map_or((None, [0; LEVELS]), |before| (before.list, before.counts));
        self.open.push(Open { container, list, counts });
    }

    /// The blocks that the one being written is inside of, the outermost first.
    fn around(&self) -> &[Open] {
        &self.open[..self.open.len().saturating_sub(1)]
    }
}

impl Writer<'_> {
    /// The body: what goes inside `<w:body>`.
    pub(super) fn body(&mut self) -> String {
        let normal = Shape { landscape: false, columns: self.layout.page.columns };
        let document = self.document;
        let main_matter = document.main_matter();
        let mut flow = Flow {
            open: Vec::new(),
            shape: normal,
            start: Start::Page,
            opens: !self.layout.header_on_first,
            pages: if main_matter.is_some() { PageNumbers::Front } else { PageNumbers::GoOn },
            after_table: false,
            indented: false,
        };
        let mut out = self.title_block();
        if !out.is_empty() && normal.columns > 1 {
            // The title block spans the columns: a section of one column of its own.
            flow.shape = Shape { landscape: false, columns: 1 };
        }
        // A chapter asks for its page itself: with this one there would be an empty page. So does the first
        // section after the pages numbered i, ii, iii.
        let asks = |block: &Block| self.starts_page(block) || Some(block.id) == main_matter;
        let asked = document.blocks().first().is_some_and(asks);
        if !out.is_empty() && self.layout.page.title_page && !asked {
            out.push_str("<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>");
        }
        let before_subject = self.layout.page.letter.then(|| decker_doc::before_subject(document.blocks()));
        for (rank, block) in document.blocks().iter().enumerate() {
            if before_subject == Some(rank) {
                out.push_str(&self.subject());
            }
            self.block = block.id;
            let after = &document.blocks()[rank + 1..];
            let is_signed = self.layout.page.letter && after.first().and_then(letter_part) == Some(SIGNATURE);
            self.keep_next = decker_doc::leads_to_answer(after) || is_signed;
            self.letter = self.numbers.letters.get(block.id).map(String::from);
            let before = self.before_block(block, &mut flow, out.is_empty());
            out.push_str(&before);
            let written = self.write_block(block, &mut flow);
            if flow.after_table && written.starts_with("<w:tbl>") {
                out.push_str(SPACER);
            }
            if !written.is_empty() {
                flow.after_table = written.ends_with("</w:tbl>");
            }
            out.push_str(&written);
        }
        self.keep_next = false;
        self.block = decker_doc::BlockId(0);
        self.letter = None;
        if self.bibliography.any() && !self.listed {
            out.push_str(&self.before_entries(&mut flow, normal));
            out.push_str(&self.bibliography());
            flow.after_table = false;
        }
        let title = self.notes_title(&mut flow);
        out.push_str(&title);
        let open = self.marks.close_all();
        if flow.after_table || !open.is_empty() {
            // Word wants a paragraph after a table, and comments end in one.
            out.push_str(&paragraph("", &open));
        }
        // Notes of what follows the list of entries have nowhere else to go.
        self.notes_due = true;
        out.push_str(&self.section(flow.shape, flow.start, flow.opens, flow.pages));
        out
    }

    /// What comes before a block: the end of the section, when the block starts another. `first`: nothing
    /// is written yet.
    fn before_block(&mut self, block: &Block, flow: &mut Flow, first: bool) -> String {
        let wanted = if block.attrs.continues { flow.shape } else { self.shape_of(block) };
        let entries = matches!(block.kind, BlockKind::Listing(Listing::Bibliography)) && self.bibliography.any();
        let chapter = self.starts_page(block) && self.chapters_are_sections();
        if flow.pages == PageNumbers::Front && block.kind.starts_main_matter() {
            let ended = match (first, chapter) {
                (true, _) => String::new(),
                (false, true) => self.begin_chapter(flow, wanted),
                (false, false) => self.end_section(flow, wanted, Start::Page),
            };
            flow.pages = PageNumbers::StartAgain;
            ended
        } else if entries && !self.listed {
            self.before_entries(flow, wanted)
        } else if chapter && !first {
            self.begin_chapter(flow, wanted)
        } else {
            self.turn(flow, wanted)
        }
    }

    /// Whether a block starts a page: a chapter, or a list whose title is that of one, in a
    /// document with chapters.
    fn starts_page(&self, block: &Block) -> bool {
        let starts = match &block.kind {
            BlockKind::Heading(heading) => heading.level <= 1,
            BlockKind::Listing(_) => true,
            _ => false,
        };
        starts && !block.attrs.continues && self.layout.headings.chapters
    }

    /// Ends the section before the list of entries, for the notes kept for the end to be printed
    /// there.
    fn before_entries(&mut self, flow: &mut Flow, wanted: Shape) -> String {
        // Word prints the notes of the whole document at the end of the first section that
        // does not hold them back.
        self.notes_due = self.layout.notes.endnotes;
        let mut ended = self.notes_title(flow);
        ended.push_str(&if self.chapters_are_sections() {
            self.begin_chapter(flow, wanted)
        } else if self.notes_due {
            let start = if self.layout.headings.chapters { Start::Page } else { Start::Here };
            self.end_section(flow, wanted, start)
        } else {
            self.turn(flow, wanted)
        });
        self.notes_due = false;
        ended
    }

    /// The title over the notes kept for the end, once, when there are any: Word prints them
    /// after the last paragraph of a section, without a word of its own.
    fn notes_title(&mut self, flow: &mut Flow) -> String {
        let has_note = |text: &Text| text.inlines().iter().any(|inline| matches!(inline.kind, InlineKind::Note(_)));
        let noted = |block: &Block| block.kind.parts().iter().filter_map(|part| block.kind.text(part)).any(has_note);
        // Those of the title block are written already.
        let kept = self.layout.notes.endnotes && self.document.blocks().iter().any(noted);
        if !kept || std::mem::replace(&mut self.notes_titled, true) {
            return String::new();
        }
        let wanted = Shape { landscape: false, columns: self.layout.page.columns };
        let mut out = if self.chapters_are_sections() {
            // The section before does not print the notes: the one of the title does.
            let due = std::mem::replace(&mut self.notes_due, false);
            let ended = self.begin_chapter(flow, wanted);
            self.notes_due = due;
            ended
        } else {
            String::new()
        };
        // A heading without a number, as on decker's own pages. The importer knows it by its
        // bookmark, and makes no heading of it.
        let properties = format!("{}<w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"0\"/></w:numPr>", style("Heading1"));
        let words = plain_run("", &self.layout.words.notes);
        let titled = self.bookmarked(NOTES_BOOKMARK, &words);
        out.push_str(&paragraph(&properties, &titled));
        flow.after_table = false;
        out
    }

    /// The shape of the pages a block wants.
    fn shape_of(&self, block: &Block) -> Shape {
        let columns = self.layout.page.columns;
        let wide = block.attrs.wide && columns > 1 && !block.attrs.landscape;
        Shape { landscape: block.attrs.landscape, columns: if wide { 1 } else { columns } }
    }

    /// Ends the current section when the next block wants pages of another shape. A
    /// section that only changes its columns continues on the same page.
    fn turn(&mut self, flow: &mut Flow, wanted: Shape) -> String {
        if wanted == flow.shape {
            return String::new();
        }
        let start = if wanted.landscape == flow.shape.landscape { Start::Here } else { Start::Page };
        self.end_section(flow, wanted, start)
    }

    /// Ends the current section and starts the one of a chapter, whose first page has no running
    /// head.
    fn begin_chapter(&mut self, flow: &mut Flow, wanted: Shape) -> String {
        let start = if self.layout.page.two_sided { Start::Right } else { Start::Page };
        let ended = self.end_section(flow, wanted, start);
        flow.opens = true;
        ended
    }

    /// Ends the current section; the next has the shape `wanted` and starts at `start`.
    fn end_section(&mut self, flow: &mut Flow, wanted: Shape, start: Start) -> String {
        let ended = section_break(&self.section(flow.shape, flow.start, flow.opens, flow.pages));
        if flow.pages == PageNumbers::StartAgain {
            flow.pages = PageNumbers::GoOn;
        }
        flow.start = start;
        flow.shape = wanted;
        flow.opens = false;
        flow.after_table = false;
        ended
    }

    /// One block.
    fn write_block(&mut self, block: &Block, flow: &mut Flow) -> String {
        self.block_revision = block.attrs.revision.clone();
        self.block_language = block.attrs.language.clone();
        flow.enter(usize::from(block.attrs.depth()), self.container(&block.kind));
        let out = match &block.kind {
            BlockKind::Paragraph(paragraph) => {
                let mut properties = continued(flow.around(), &self.layout) + &self.indent_of(block, flow);
                if properties.is_empty() && self.layout.text.indent > 0.0 && !flow.indented {
                    properties = String::from("<w:ind w:firstLine=\"0\"/>");
                }
                let content = self.text(&paragraph.text);
                self.paragraph(&properties, &content)
            }
            BlockKind::Heading(heading) => self.heading(block, heading),
            BlockKind::ListItem(item) => self.list_item(item, flow),
            BlockKind::Equation(equation) => self.equation(block, equation),
            BlockKind::Figure(figure) => self.figure(block, figure),
            BlockKind::Table(table) => self.table(block, table),
            BlockKind::Code(code) => self.code(block, code),
            BlockKind::Theorem(theorem) => self.theorem(block, theorem, flow),
            BlockKind::Quote(quote) => {
                let content = self.text(&quote.text);
                self.paragraph(&style("Quote"), &content)
            }
            BlockKind::Styled(styled) => {
                let mut content = self.text(&styled.text);
                if self.layout.page.letter && letter_part(block) == Some(ENCLOSURES) {
                    content.insert_str(0, &plain_run("", &self.layout.words.letter.enclosures));
                }
                self.paragraph(&style(&style_id(&styled.style)), &content)
            }
            BlockKind::Answer(answer) => self.answer(block, answer, &continued(flow.around(), &self.layout)),
            BlockKind::PageBreak => self.paragraph("", "<w:r><w:br w:type=\"page\"/></w:r>"),
            BlockKind::Listing(listing) => self.listing(*listing),
            BlockKind::Raw(_) => {
                self.warn("docx.raw", String::from("A block of raw Typst or LaTeX has no Word form: it was left out."));
                String::new()
            }
        };
        flow.indented = match &block.kind {
            BlockKind::Paragraph(_) => flow.around().is_empty(),
            BlockKind::Heading(_) => self.layout.text.indent_first,
            _ => false,
        };
        self.block_revision = None;
        self.block_language = None;
        out
    }

    /// The indent of a paragraph of a theorem or a quotation that is itself in an item of a list: that of the text
    /// of the item. Empty anywhere else.
    fn indent_of(&self, block: &Block, flow: &Flow) -> String {
        let in_other = |open: &Open| !matches!(open.container, Container::Item(_));
        if block.kind.holds_blocks() || flow.around().last().is_some_and(in_other) {
            flow.around().iter().rev().find_map(|open| item_indent(&open.container, &self.layout)).unwrap_or_default()
        } else {
            String::new()
        }
    }

    /// What blocks continuing one of this kind belong to.
    fn container(&self, kind: &BlockKind) -> Container {
        match kind {
            BlockKind::Quote(_) => Container::Quote,
            BlockKind::Styled(styled) => Container::Styled(style_id(&styled.style)),
            BlockKind::ListItem(item) => Container::Item(item.level),
            BlockKind::Theorem(theorem) => Container::Theorem(theorem_style(&theorem.kind)),
            _ => Container::Nothing,
        }
    }

    /// A paragraph of the block being written: when the whole block is a tracked change,
    /// its paragraph mark is one too, so that accepting or rejecting it joins or keeps the
    /// paragraphs as they were.
    pub(super) fn paragraph(&mut self, properties: &str, content: &str) -> String {
        // A question stays on the page of the space for its answer.
        let kept = self.keep_next.then(|| with_next(properties));
        let properties = kept.as_deref().unwrap_or(properties);
        match self.block_revision.clone() {
            Some(revision) => {
                let mark = self.mark(&revision);
                paragraph(&format!("{properties}<w:rPr>{mark}</w:rPr>"), content)
            }
            None => paragraph(properties, content),
        }
    }

    /// The element that marks a paragraph mark as inserted or deleted.
    fn mark(&mut self, revision: &Revision) -> String {
        let id = self.next_id();
        let element = match revision.change {
            decker_text::Change::Inserted => "ins",
            decker_text::Change::Deleted => "del",
        };
        let author = if revision.author.trim().is_empty() { "Unknown" } else { revision.author.trim() };
        let date =
            if revision.date.is_empty() { String::new() } else { format!(" w:date=\"{}\"", xml(&revision.date)) };
        format!("<w:{element} w:id=\"{id}\" w:author=\"{}\"{date}/>", xml(author))
    }

    /// Content between the start and the end of a bookmark.
    pub(super) fn bookmarked(&mut self, name: &str, content: &str) -> String {
        let id = self.next_id();
        format!("<w:bookmarkStart w:id=\"{id}\" w:name=\"{}\"/>{content}<w:bookmarkEnd w:id=\"{id}\"/>", xml(name))
    }

    /// Content in the bookmark of a label, when there is one.
    pub(super) fn labelled(&mut self, label: Option<&String>, content: String) -> String {
        match label.and_then(|label| self.bookmarks.get(label)).cloned() {
            Some(name) => self.bookmarked(&name, &content),
            None => content,
        }
    }

    /// A heading, in its style, which numbers it when the layout numbers headings.
    fn heading(&mut self, block: &Block, heading: &Heading) -> String {
        let level = heading.level.clamp(1, 6);
        let mut properties = style(&format!("Heading{level}"));
        let numbered = self.layout.headings.numbering.is_some();
        let appendix = self
            .numbers
            .blocks
            .get(&block.id)
            .is_some_and(|number| number.kind == decker_doc::Counted::Appendix && !number.text.is_empty());
        if numbered && !heading.numbered {
            // Out of the numbering the style gives.
            properties.push_str("<w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"0\"/></w:numPr>");
        } else if numbered && appendix {
            properties.push_str(&format!(
                "<w:numPr><w:ilvl w:val=\"{}\"/><w:numId w:val=\"{APPENDICES}\"/></w:numPr>",
                level - 1
            ));
        }
        let content = self.text(&heading.text);
        let content = self.labelled(block.attrs.label.as_ref(), content);
        let content = self.placed_in_lists(block.id, content);
        self.paragraph(&properties, &content)
    }

    /// An item of a list. Items numbered one after the other share an instance of Word's
    /// numbering; an item with a number of its own starts a new one.
    fn list_item(&mut self, item: &ListItem, flow: &mut Flow) -> String {
        let level = usize::from(item.level).min(LEVELS - 1);
        // `write_block` has just put it there.
        let Some(open) = flow.open.last_mut() else { return String::new() };
        let instance = if item.ordered {
            if let Some(start) = item.start {
                // The levels above go on with their numbers; this one starts there.
                let mut starts = [1u32; LEVELS];
                for (depth, count) in open.counts.iter().enumerate().take(level) {
                    starts[depth] = count + 1;
                }
                starts[level] = start;
                open.list = Some(self.new_list(starts));
            }
            match open.list {
                Some(instance) => instance,
                None => {
                    let instance = self.new_list([1; LEVELS]);
                    open.list = Some(instance);
                    instance
                }
            }
        } else {
            BULLETS
        };
        if item.ordered {
            open.counts[level] = item.start.unwrap_or(open.counts[level] + 1);
            open.counts[level + 1..].fill(0);
        }
        let properties = format!(
            "{}<w:numPr><w:ilvl w:val=\"{level}\"/><w:numId w:val=\"{instance}\"/></w:numPr>",
            style("ListParagraph")
        );
        let content = self.text(&item.text);
        self.paragraph(&properties, &content)
    }

    /// A theorem: its word and number in bold (a `SEQ` field Word renumbers), its name in
    /// brackets, then its text. A proof starts with its word in italics and ends with a
    /// square.
    fn theorem(&mut self, block: &Block, theorem: &Theorem, flow: &Flow) -> String {
        let name = theorem.name.trim();
        let mut head = String::new();
        if theorem.kind == "proof" {
            let word = if name.is_empty() { self.layout.words.theorem("proof") } else { name.to_string() };
            head.push_str(&plain_run("<w:i/>", &format!("{word}. ")));
        } else {
            let numbered = match self.numbers.blocks.get(&block.id).cloned() {
                Some(number) => {
                    let shown = plain_run("<w:b/>", &number.text);
                    // Word cannot count those apart.
                    let field = if number.apart {
                        shown
                    } else {
                        self.counted(&sequence_name(&theorem.kind), number.count, "ARABIC", &shown)
                    };
                    plain_run("<w:b/>", &format!("{} ", number.word)) + &field
                }
                // A remark or an example: its word alone.
                None => plain_run("<w:b/>", &self.layout.words.theorem(&theorem.kind)),
            };
            head.push_str(&self.labelled(block.attrs.label.as_ref(), numbered));
            let named = if name.is_empty() { String::from(". ") } else { format!(" ({name}). ") };
            head.push_str(&plain_run("<w:b/>", &named));
        }
        let mut content = head + &self.text(&theorem.text);
        if theorem.kind == "proof" {
            content.push_str(&plain_run("", "\u{a0}\u{220e}"));
        }
        let properties = style(theorem_style(&theorem.kind)) + &self.indent_of(block, flow);
        self.paragraph(&properties, &content)
    }
}

/// The properties of a paragraph that continues a block.
fn continued(around: &[Open], layout: &decker_layout::ResolvedLayout) -> String {
    match around.last().map(|open| &open.container) {
        None | Some(Container::Nothing) => String::new(),
        Some(Container::Quote) => style("Quote"),
        Some(Container::Styled(id)) => style(id),
        Some(Container::Theorem(id)) => style(id),
        Some(item) => style("ListParagraph") + &item_indent(item, layout).unwrap_or_default(),
    }
}

/// The indent of what is under the text of an item of a list, without a number; `None` for another block.
fn item_indent(container: &Container, layout: &decker_layout::ResolvedLayout) -> Option<String> {
    let Container::Item(level) = container else { return None };
    let left = super::markup::twips(super::numbering::list_step(layout) * (f64::from(*level) + 1.0));
    Some(format!("<w:ind w:left=\"{left}\" w:firstLine=\"0\"/>"))
}

/// The name of the counter Word numbers a kind of theorem with: each kind has its own, as on
/// the pages (`Theorem`, `Lemma`). Word takes letters and digits in it.
fn sequence_name(kind: &str) -> String {
    let mut letters = kind.chars().filter(|letter| letter.is_alphanumeric());
    // `to_uppercase` gives one or more letters: `collect` joins them.
    let first: String = letters.next().map(|letter| letter.to_uppercase().collect()).unwrap_or_default();
    first + &letters.collect::<String>()
}

/// The paragraph style of a kind of theorem: theorems, lemmas, propositions and
/// corollaries are slanted; definitions, remarks and examples are not.
fn theorem_style(kind: &str) -> &'static str {
    match kind {
        "theorem" | "lemma" | "proposition" | "corollary" | "conjecture" => "Theorem",
        "proof" => "Proof",
        _ => "Definition",
    }
}

//! From a document to Typst source.
//!
//! [`write()`] turns a [`Document`] into the source the [`crate::Engine`] compiles: a call
//! of the template's `document` function with the layout and the title block, then the
//! blocks one after the other, each a call of a function of the template
//! (`template/decker.typ`). How things look is decided there; this module only says what
//! there is.
//!
//! With the source comes the way back from it ([`Written`]): which stretch of source is
//! which block, and where the characters of each text went.
//!
//! # Where to start reading
//!
//! - `blocks.rs`: one function per kind of block.
//! - `inline.rs`: a text, element by element.
//! - `setup.rs`: the layout and the title block as Typst values.
//! - `options.rs`: what is said besides the document.
//! - `text_writer.rs`: the same for the texts of a slide.

mod alone;
mod blocks;
mod chapter;
mod citations;
mod credits;
mod equations;
mod held;
mod inline;
mod keep;
mod lists;
mod math;
mod options;
mod raw;
mod setup;
pub(crate) mod symbols;
mod tables;
mod text_writer;
mod units;
pub use tables::is_long;
pub(crate) use tables::{empty_column_width, INSET_ACROSS, INSET_ALONG};

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::Range;

use decker_doc::{group_end, Block, BlockId, BlockKind, Document, Numbers, Part, Target};
use decker_layout::{resolve, ResolvedLayout};
use decker_science::notations::NOTATIONS_MODULE;
use decker_science::values::VALUES_FILE;
use decker_text::{InlineKind, Text};

use crate::source::{Call, Content, Piece, Placed};

pub(crate) use alone::{write_alone, AllPrinted, Counted, Neighbour, Printed, WrittenAlone};
pub(crate) use blocks::{referable_labels, BLOCK_LABEL};
pub(crate) use chapter::STARTS_HERE;
pub use chapter::{ChapterAlone, ChapterPlaces};
pub(crate) use credits::{credit_line, listed};
pub use held::Held;
pub(crate) use inline::{ATOM_LABEL, TEXT_LABEL};
pub use math::{decimal_commas, formula_as_typed, formula_problem};
pub(crate) use math::{is_sound, printed};
pub use options::{AcronymForms, ByParts, Changes, Earlier, Options, UserTemplate};
pub use raw::{only_sets, raw_as_typed};
pub(crate) use setup::{language, language_call, region};
pub(crate) use text_writer::{NumberedNotes, TextWriter};

/// The name of the file of Typst definitions of a document, beside its text.
pub const DEFINITIONS_FILE: &str = "definitions.typ";

/// The name the source gives the module of the definitions: a function of the module is
/// what a style of the same name says.
pub(crate) const DEFINITIONS_NAME: &str = "definitions";

/// The name the source gives the function of the document's own template.
const TEMPLATE_NAME: &str = "user-template";

/// The source of a document and the way back from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    /// The Typst source.
    pub source: String,
    /// Where each block went in the source, in the order of the source. A block that
    /// belongs to another (a paragraph of a theorem) is inside the other's range.
    pub blocks: Vec<(Range<usize>, BlockId)>,
    /// The texts of the document that were written: a number in [`Placed::text`] is a
    /// rank in this list.
    pub texts: Vec<WrittenText>,
    /// Where the characters of those texts went in the source, in its order.
    pub placed: Vec<Placed>,
    /// Whether the layout puts the caption of a table above it.
    pub(crate) table_captions_above: bool,
    /// What each label stands for.
    pub(crate) targets: HashMap<String, Target>,
    /// Where the start of the source ends: what brings the template and sets the layout.
    pub(crate) start: usize,
    /// Where the source can be cut into parts that each start a page (`parts/`): before the
    /// chapters and the lists after the first thing printed. Empty in a document without
    /// chapters.
    pub(crate) chapters: Vec<usize>,
}

/// A text of the document that was written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenText {
    /// The block it is in. The texts of the title block are under [`TITLE_BLOCK`].
    pub block: BlockId,
    /// Which text of the block.
    pub part: Part,
    /// The name it has in the labels of the source: the number of its block, and its rank
    /// among the texts of that block (`12-0`). A name that counted the texts of the whole
    /// document would change after each block added before it, and Typst would then lay out
    /// again all that bears it.
    pub name: String,
    /// How many places it has.
    pub len: usize,
    /// The formulas in it that are printed as their source because Typst cannot read
    /// them, each with what is wrong.
    pub wrong: Vec<WrongFormula>,
}

/// A formula inside a text that cannot be typeset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrongFormula {
    /// What the person typed, in Typst's math syntax.
    pub source: String,
    /// What is wrong with it.
    pub message: String,
}

/// What a person can do when a name is not known, to Typst or in the file of values: `None` when something else is said.
///
/// A notation written before it is added, or renamed or deleted by a co-author, leaves one.
///
/// ```
/// let hint = decker_typeset::hint_for_name("unknown variable: rate").unwrap();
/// assert!(hint.starts_with("No notation is named rate."));
/// assert_eq!(decker_typeset::hint_for_name("unexpected argument"), None);
/// ```
pub fn hint_for_name(said: &str) -> Option<String> {
    if crate::says_missing_value(said) {
        return Some(format!("Check the name, or add the value to {VALUES_FILE}."));
    }
    let (_, after) = said.split_once("unknown variable: ")?;
    let name = after.split(|letter: char| letter.is_whitespace() || letter == ';').next().unwrap_or_default();
    Some(format!(
        "No notation is named {name}. Open Notations to add it or to take it from your library. If it was renamed, \
         use its new name."
    ))
}

impl WrongFormula {
    /// A displayed formula that Typst cannot read; `None` for one it can, and for an empty one: it is there to be
    /// typed in.
    pub fn displayed(source: &str) -> Option<WrongFormula> {
        let is_empty = source.trim().is_empty();
        let message = formula_problem(source).filter(|_| !is_empty)?;
        Some(WrongFormula { source: String::from(source), message })
    }

    /// The sentence that says so to the person.
    pub fn sentence(&self) -> String {
        let source: Vec<&str> = self.source.split_whitespace().collect();
        format!("Could not typeset the formula \u{201c}{}\u{201d}: {}.", source.join(" "), self.message)
    }
}

/// The id the texts of the title block are noted under, which no block has: the title
/// as its `Body`, the abstract as its `Caption`.
pub const TITLE_BLOCK: BlockId = BlockId(0);

/// What the functions of this module share while a document is written.
struct Writer<'a> {
    /// The document being written.
    document: &'a Document,
    /// Its layout, worked out.
    layout: ResolvedLayout,
    /// Whether a figure or a table spans the columns of a page, and shortens them.
    spanned: bool,
    /// What was asked.
    options: &'a Options,
    /// The language of the block being written: its own, else that of the document.
    language: String,
    /// The labels a cross-reference can name: those of numbered things.
    labels: BTreeSet<String>,
    /// Those of what a tracked change removes alone, with the words of a reference to them.
    uncounted: BTreeMap<String, Target>,
    /// The numbers of the document; for a chapter typeset alone, those of the whole.
    numbers: Cow<'a, Numbers>,
    /// For blocks written alone, what the labels of the whole document stand for.
    targets: Option<&'a HashMap<String, Target>>,
    /// How many notes counted apart are written, by the letter before their numbers.
    notes_apart: BTreeMap<String, usize>,
    /// The entries to cite unseen before the first part counted apart that cites (`Numbers::cited_first`).
    cited_first: Vec<String>,
    /// The letter of the part counted apart that is being written; `None` outside one.
    letter: Option<String>,
    /// The comments that are dealt with.
    resolved: BTreeSet<u64>,
    /// The labels already put on a block: a label used twice stays on the first.
    labelled: BTreeSet<String>,
    /// The texts written so far.
    texts: Vec<WrittenText>,
    /// How many texts of each block were written so far (see [`WrittenText::name`]).
    named: HashMap<BlockId, usize>,
    /// The blocks written so far: the tag of a region is a rank in this list.
    blocks: Vec<BlockId>,
    /// Whether an entry of the bibliography was cited.
    cited: bool,
    /// Whether the list of entries cited was written: Typst allows one.
    listed: bool,
    /// Whether a note was written that is printed with the others at the end.
    endnoted: bool,
    /// Whether something was written that is sure to be printed.
    shown: bool,
    /// Whether a place where a page may start was met.
    opened: bool,
    /// Whether the notes kept for the end were printed.
    notes_listed: bool,
    /// Whether the blocks being written are inside another, where a page cannot start.
    nested: bool,
    /// The numbers of the notes when the caller counts them (a presentation); `None` when
    /// Typst does.
    notes: Option<NumberedNotes>,
    /// Whether the blocks being written are front matter with pages numbered i, ii,
    /// iii: so until the first numbered section, when the layout asks for it.
    front: bool,
    /// Whether the appendices have started: the sections written now are lettered.
    appendices: bool,
    /// Whether the block written now comes just after a heading.
    after_heading: bool,
    /// What stands for the rest of the document when a few of its blocks are written alone
    /// (`alone.rs`); `None` when the document is written whole.
    alone: Option<alone::Alone<'a>>,
    /// The row the equation written now stands in, when it is lined up with others or has a letter.
    row: Option<equations::Row>,
    /// Whether each symbol links to its line in the list of symbols (`symbols.rs`).
    symbol_links: bool,
    /// Whether the list of symbols is written already.
    symbols_listed: bool,
    /// The notations that no formula written so far uses, when the list says where each is first used.
    unused: BTreeSet<String>,
    /// Whether what is written is the text itself: not a title or a caption, which a list may print again.
    in_flow: bool,
}

impl Writer<'_> {
    /// Gives a number to a text about to be written. Its length is noted when it is
    /// ([`Writer::text`]).
    fn text_number(&mut self, block: BlockId, part: Part) -> usize {
        let rank = self.named.entry(block).or_default();
        let name = format!("{}-{rank}", block.0);
        *rank += 1;
        self.texts.push(WrittenText { block, part, name, len: 0, wrong: Vec::new() });
        self.texts.len() - 1
    }
}

/// Writes a document as Typst source.
///
/// ```
/// use decker_doc::{BlockKind, Document, Paragraph};
/// use decker_text::Text;
/// use decker_typeset::{write, Engine, Files, Options};
///
/// let mut document = Document::new();
/// let id = document.push(BlockKind::Paragraph(Paragraph { text: Text::plain("Deep water.") }));
/// let written = write(&document, &Options::default());
/// assert!(written.source.ends_with("Deep water.\n\n"));
/// assert_eq!(written.blocks.len(), 1);
/// assert_eq!(written.texts[written.placed[0].text].block, id);
///
/// let compiled = Engine::new().compile(&written.source, &Files::none())?;
/// assert_eq!(compiled.page_count(), 1);
/// # Ok::<(), decker_typeset::CompileError>(())
/// ```
pub fn write(document: &Document, options: &Options) -> Written {
    let (content, writer) = content(document, options);
    let rendered = content.render();
    let mut marks = rendered.marks.into_iter();
    Written {
        start: marks.next().unwrap_or(0),
        chapters: marks.collect(),
        table_captions_above: writer.layout.caption("table").above,
        targets: writer.numbers.labels.clone(),
        source: rendered.text,
        blocks: rendered.regions.into_iter().map(|(range, tag)| (range, writer.blocks[tag])).collect(),
        texts: writer.texts,
        placed: rendered.placed,
    }
}

/// Writes a document as Typst source for a person to go on with: what is exported. The pages are
/// those of [`write()`], but nothing in the source leads back to the document.
///
/// ```
/// use decker_doc::format::read;
/// use decker_typeset::{write_readable, Options};
///
/// let text = "# Waves {#sec:waves}\n\nWaves are **steep**, see @sec:waves.\n";
/// let document = read(text, &Default::default())?;
/// let source = write_readable(&document, &Options::default());
/// assert!(source.ends_with("= Waves <sec:waves>\n\nWaves are *steep*, see @sec:waves.\n"), "{source}");
/// # Ok::<(), decker_doc::format::FormatError>(())
/// ```
pub fn write_readable(document: &Document, options: &Options) -> String {
    write_readable_placed(document, options).0
}

/// As [`write_readable`], with the place of each block, in bytes. The place of a block inside
/// another (a paragraph of a theorem) is inside that of the other.
pub fn write_readable_placed(document: &Document, options: &Options) -> (String, Vec<(BlockId, Range<usize>)>) {
    let (content, writer) = content(document, options);
    let (mut source, parts) = content.readable(&crate::borrowed::rules(&options.scripts));
    source.truncate(source.trim_end().len());
    source.push('\n');
    let regions = parts.into_iter().flat_map(|part| part.regions);
    let places = regions.filter_map(|(range, tag)| Some((*writer.blocks.get(tag)?, range)));
    (source, places.collect())
}

/// A document as a tree of Typst, and the writer that made it.
fn content<'a>(document: &'a Document, options: &'a Options) -> (Content, Writer<'a>) {
    let mut writer = Writer::new(document, options);
    // Without a numbered section there is no main matter to tell the front matter from.
    let alone = options.alone.as_deref();
    writer.front = alone.map_or_else(|| document.main_matter().is_some(), |alone| alone.front);
    let mut content = Content::new();
    content.pieces.push(Piece::Markup(String::from("#import \"decker.typ\"\n")));
    if options.notations.is_some() {
        content.pieces.push(Piece::Markup(format!("#import \"{NOTATIONS_MODULE}\": *\n")));
    }
    content.pieces.push(Piece::Markup(imports(options)));
    content.rule(setup::document_call(&mut writer));
    if let Some(call) = setup::template_call(&writer) {
        content.rule(call);
    }
    if let Some(alone) = alone {
        writer.start_alone(alone, &mut content);
    }
    content.mark();
    let mut blocks = document.blocks();
    if writer.layout.page.letter && alone.is_none() {
        // The subject of a letter is under the sender, the recipient and the date.
        let (before, after) = blocks.split_at(decker_doc::before_subject(blocks));
        writer.write_blocks(before, &mut content);
        content.value(Call::new("decker.subject"));
        content.paragraph_break();
        blocks = after;
    }
    writer.write_blocks(blocks, &mut content);
    if let Some(alone) = alone {
        writer.end_alone(alone, &mut content);
        return (content, writer);
    }
    // Entries are cited and the document does not say where to list them: at the end.
    if writer.cited && !writer.listed {
        writer.write_endnotes(&mut content);
        writer.start_part(&mut content);
        writer.start_page(&mut content);
        content.value(writer.bibliography());
        content.paragraph_break();
    }
    writer.write_endnotes(&mut content);
    (content, writer)
}

/// The Typst files made for a compilation, each as its path and its text: the notations,
/// the definitions and the template of the document, when it has them.
pub(crate) fn modules(options: &Options) -> Vec<(&str, &str)> {
    let mut found = Vec::new();
    if let Some(text) = &options.notations {
        found.push((NOTATIONS_MODULE, text.as_str()));
        found.extend(options.notation_files.iter().map(|(name, text)| (name.as_str(), text.as_str())));
    }
    if let Some(text) = &options.definitions {
        found.push((DEFINITIONS_FILE, text.as_str()));
    }
    if let Some(template) = &options.template {
        found.push((template.file.as_str(), template.text.as_str()));
    }
    found
}

/// The lines that bring the definitions and the template of the document into the source.
pub(crate) fn imports(options: &Options) -> String {
    let mut lines = String::new();
    if options.definitions.is_some() {
        let file = DEFINITIONS_FILE;
        lines.push_str(&format!("#import \"{file}\"\n#import \"{file}\": *\n"));
    }
    if let Some(template) = &options.template {
        lines.push_str(&format!("#import {:?}: template as {TEMPLATE_NAME}\n", template.file));
    }
    lines
}

impl<'a> Writer<'a> {
    /// A writer at the start of a document, with nothing written yet.
    fn new(document: &'a Document, options: &'a Options) -> Writer<'a> {
        let layout = resolve(&document.layout, &document.meta.language);
        let spanned = tables::has_spanning(document, &layout);
        let numbers = match &options.alone {
            Some(alone) => Cow::Borrowed(&alone.numbers),
            None => Cow::Owned(decker_doc::numbers(document, &layout)),
        };
        let labels = blocks::referable_labels(document, &numbers.letters, &options.failed);
        let (labelled, texts, blocks) = (BTreeSet::new(), Vec::new(), Vec::new());
        let symbol_links = symbols::links(document, &layout, options);
        Writer {
            document,
            layout,
            spanned,
            options,
            language: document.meta.language.clone(),
            labels,
            uncounted: held::uncounted_references(document, &numbers, options.changes),
            notes_apart: BTreeMap::new(),
            // A chapter alone is told the order of the whole.
            cited_first: if options.alone.is_some() { Vec::new() } else { numbers.cited_first.clone() },
            numbers,
            targets: None,
            resolved: document.comments.iter().filter(|one| one.resolved).map(|one| one.id.0).collect(),
            labelled,
            texts,
            named: HashMap::new(),
            blocks,
            cited: false,
            listed: false,
            endnoted: false,
            shown: false,
            opened: false,
            notes_listed: false,
            nested: false,
            front: false,
            appendices: false,
            after_heading: false,
            notes: None,
            alone: None,
            row: None,
            symbol_links,
            symbols_listed: false,
            unused: if symbol_links { options.symbols.as_ref().clone() } else { BTreeSet::new() },
            in_flow: false,
            letter: None,
        }
    }
}

impl Writer<'_> {
    /// Whether the layout pushes in the first line of its paragraphs.
    fn indents(&self) -> bool {
        self.layout.text.indent > 0.0
    }

    /// Writes blocks one after the other. A block that holds others (a theorem and its
    /// paragraphs, the items of a list) is written with them.
    fn write_blocks(&mut self, blocks: &[Block], out: &mut Content) {
        let mut index = 0;
        // Blocks written alone may come after a heading: `write_alone` says so.
        let mut after_heading = std::mem::take(&mut self.after_heading);
        while index < blocks.len() {
            let block = &blocks[index];
            self.after_heading = after_heading;
            after_heading = matches!(block.kind, BlockKind::Heading(_));
            // The blocks that belong to this one follow it, marked as continuing it.
            let mut end = index + 1;
            let mut written = Content::new();
            if matches!(block.kind, BlockKind::ListItem(_)) {
                // A list is its items, whatever their level, and what continues them.
                while end < blocks.len()
                    && (blocks[end].attrs.continues || matches!(blocks[end].kind, BlockKind::ListItem(_)))
                {
                    end += 1;
                }
                self.write_list(&blocks[index..end], &mut written);
            } else if let Some(row) = self.row_of(&blocks[index..]) {
                end = index + self.write_row(row, &blocks[index..], &mut written);
            } else {
                // What follows a block that holds none is beside it.
                if block.kind.holds_blocks() {
                    end = group_end(blocks, index);
                }
                self.write_block(block, &blocks[index + 1..end], &mut written);
            }
            let stays = keep::stays_with_next(blocks, index..end, &self.layout);
            if stays {
                // Typst pushes in a paragraph that follows another, but not the first of a block.
                let is_paragraph = |block: &Block| matches!(block.kind, BlockKind::Paragraph(_));
                if is_paragraph(block) && index > 0 && is_paragraph(&blocks[index - 1]) && self.indents() {
                    let mut pushed = Content::new();
                    pushed.value(Call::new("decker.indent"));
                    pushed.append(written);
                    written = pushed;
                }
                written = written.inside("decker.with-next");
            }
            out.append(written);
            out.paragraph_break();
            index = end;
        }
        self.after_heading = false;
    }

    /// Starts a page for a chapter, or for a list whose title is one, when the layout has
    /// chapters. It is written before the block: Typst refuses the whole document for a page
    /// that starts inside a box, and a list or a tracked change is one. Blocks written alone are
    /// already at the start of a page: another would leave them without one.
    fn start_page(&mut self, out: &mut Content) {
        // So is a chapter alone, at its start.
        let is_there = self.alone.is_some() || self.options.alone.is_some() && !self.opened;
        self.opened = true;
        if self.layout.headings.chapters && !self.nested && !is_there {
            let odd = self.layout.page.two_sided;
            let call = Call::new("decker.chapter-page");
            out.value(if odd { call.named("odd", true) } else { call });
            out.paragraph_break();
        }
    }

    /// Notes that the source can be cut here (see [`Written::chapters`]). What follows must start
    /// a page and print something on it: a part of its own is never without a page. So must what
    /// comes before.
    fn start_part(&mut self, out: &mut Content) {
        if self.shown && self.layout.headings.chapters && !self.nested {
            out.mark();
        }
        self.shown = true;
    }

    /// Prints the notes kept for the end, once: before the list of entries, as books do, or
    /// after everything when there is none. The list may stand before a chapter that has
    /// notes too: the whole document is looked at, not what is written so far.
    fn write_endnotes(&mut self, out: &mut Content) {
        let has_note = |text: &Text| text.inlines().iter().any(|inline| matches!(inline.kind, InlineKind::Note(_)));
        let noted = |block: &Block| block.kind.parts().iter().filter_map(|part| block.kind.text(part)).any(has_note);
        let kept = self.layout.notes.endnotes && (self.endnoted || self.document.blocks().iter().any(noted));
        if kept && !self.nested && !std::mem::replace(&mut self.notes_listed, true) {
            // Of notes still to be written it is not known that they will be printed.
            if self.endnoted {
                self.start_part(out);
            }
            self.start_page(out);
            out.value(Call::new("decker.listing").arg("notes"));
            out.paragraph_break();
        }
    }

    /// Writes blocks that are inside another.
    fn write_inside(&mut self, blocks: &[Block], out: &mut Content) {
        let nested = std::mem::replace(&mut self.nested, true);
        self.write_blocks(blocks, out);
        self.nested = nested;
    }

    /// Does something in the language of a block, when it has one of its own.
    fn in_language<T>(&mut self, block: &Block, work: impl FnOnce(&mut Self) -> T) -> T {
        let own = block.attrs.language.clone().unwrap_or_else(|| self.language.clone());
        let outer = std::mem::replace(&mut self.language, own);
        let done = work(self);
        self.language = outer;
        done
    }

    /// The words of the language of the block being written.
    fn words(&self) -> &'static decker_layout::Words {
        decker_layout::words(&self.language)
    }

    /// Notes a block as written and gives the tag of its region.
    fn tag(&mut self, block: BlockId) -> usize {
        self.blocks.push(block);
        self.blocks.len() - 1
    }
}

#[cfg(test)]
mod tests;

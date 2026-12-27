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

mod alone;
mod blocks;
mod chapter;
mod citations;
mod credits;
mod held;
mod inline;
mod lists;
mod math;
mod setup;
mod tables;
pub use tables::is_long;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::Range;
use std::sync::Arc;

use decker_doc::{Block, BlockId, BlockKind, Document, Part};
use decker_layout::{resolve, ResolvedLayout};
use decker_science::bib::BibEntry;
use decker_science::notations::NOTATIONS_MODULE;
use decker_science::NotationSet;
use decker_text::{InlineKind, Text};

use crate::source::{Call, Content, Piece, Placed, Value};

pub(crate) use alone::{write_alone, AllPrinted, Counted, Neighbour, Printed, WrittenAlone};
pub(crate) use blocks::{referable_labels, BLOCK_LABEL};
pub(crate) use chapter::STARTS_HERE;
pub use chapter::{ChapterAlone, ChapterPlaces};
pub(crate) use credits::{credit_line, listed};
pub use held::Held;
pub(crate) use inline::{ATOM_LABEL, TEXT_LABEL};
pub(crate) use math::is_sound;
pub(crate) use setup::{language, language_call, region};

/// The name of the file of Typst definitions of a document, beside its text.
pub const DEFINITIONS_FILE: &str = "definitions.typ";

/// The name the source gives the module of the definitions: a function of the module is
/// what a style of the same name says.
pub(crate) const DEFINITIONS_NAME: &str = "definitions";

/// The name the source gives the function of the document's own template.
const TEMPLATE_NAME: &str = "user-template";

/// How tracked changes are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Changes {
    /// What was added is marked, what was removed is struck.
    #[default]
    Marked,
    /// As if every change were accepted.
    Final,
    /// As if every change were rejected.
    Original,
}

/// Whether each chapter of a document is typeset apart, which makes a long one much quicker to
/// bring up to date after a key. The pages are the same, and so is a PDF of them
/// ([`crate::Compiled::is_by_parts`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ByParts {
    /// Never: for what is typeset once.
    #[default]
    Never,
    /// When the document is long enough to gain by it: for a window.
    WhenLong,
    /// Whenever it can be: for the tests.
    Always,
}

/// What [`write()`] is told besides the document.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// How tracked changes are shown.
    pub changes: Changes,
    /// The keys of the entries that can be cited: those of the bibliography.
    pub entries: BTreeSet<String>,
    /// The entries of the BibTeX files, by key: who their authors are, to name them in a sentence.
    /// Shared, as these options are copied at each key.
    pub authors: Arc<BTreeMap<String, BibEntry>>,
    /// The acronyms that can be used, by key.
    pub acronyms: BTreeMap<String, AcronymForms>,
    /// The Typst module of the document's notations (the first file of
    /// `decker_science::NotationSet::to_typst_files`): formulas can then use their
    /// names. `None` for a document without notations.
    pub notations: Option<String>,
    /// The files that module imports, by name: the definitions and a module for each prefix, when
    /// some names have one (`blq.thickness`). They count only when `notations` is there.
    pub notation_files: Vec<(String, String)>,
    /// The text of the file of Typst definitions of the document ([`DEFINITIONS_FILE`]):
    /// its functions and `#let`s are usable in formulas and Typst blocks, and a function
    /// named like a paragraph style or a character style is that style. `None` for a
    /// document without. Given to Typst as a module of the source.
    pub definitions: Option<String>,
    /// The template of the document's own that typesets it, when its layout names one.
    pub template: Option<UserTemplate>,
    /// The blocks Typst could not typeset, with what it said: they are written as a box
    /// that says so, so that the rest of the document is shown.
    pub failed: BTreeMap<BlockId, String>,
    /// The formulas inside texts that Typst could not typeset, by their source, with what
    /// it said: each is printed as its source, in red, and the text around it as usual.
    /// By source, because the same formula is refused wherever it is.
    pub refused: BTreeMap<String, String>,
    /// Whether each chapter is typeset apart.
    pub by_parts: ByParts,
    /// The numbers to print, in a document whose numbers wait to be updated; `None` for those the
    /// document has, which Typst counts.
    pub held: Option<Held>,
    /// What the other chapters decide, when the document is one chapter of another typeset alone.
    /// Shared, as these options are copied at each key.
    pub alone: Option<Arc<ChapterAlone>>,
    /// The letters of other scripts, by the font they are printed with: a source to export names it
    /// for them. What decker typesets itself finds that font again.
    pub scripts: BTreeMap<String, BTreeSet<char>>,
}

/// The forms of an acronym: its short and long form in the document's language, and in
/// each other language of the notations where they read differently. The template picks
/// the forms of the language where the acronym is printed (a passage in French prints the
/// French forms).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AcronymForms {
    /// The short form.
    pub short: String,
    /// The long form; empty for an abbreviation, which is never spelled out.
    pub long: String,
    /// The other languages (as the notations name them: `fr`, `pt-BR`), each with its
    /// short and long form.
    pub languages: Vec<(String, String, String)>,
}

/// A Typst template of the document's folder, named by the layout and applied as it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserTemplate {
    /// Its file, as the folder names it: `journal.typ`.
    pub file: String,
    /// Its text.
    pub text: String,
}

impl Options {
    /// Adds the notations of a document: its formulas can use their names, its texts
    /// their acronyms. `language` is that of the document.
    ///
    /// `mut self` takes the options, changes them and gives them back, so that calls
    /// chain: `Options::default().with_notations(&set, "en").with_bibliography(&bib)`.
    #[must_use]
    pub fn with_notations(mut self, set: &NotationSet, language: &str) -> Options {
        let here = set.language_at(None, language);
        for acronym in &set.acronyms {
            // The two forms in one language of the set.
            let forms = |one: &str| {
                let form = |text| set.text_in(text, one).map(|found| found.typst.clone()).unwrap_or_default();
                (form(&acronym.short), if acronym.abbreviation { String::new() } else { form(&acronym.long) })
            };
            let (short, long) = forms(here);
            let languages = set
                .languages
                .iter()
                .filter(|one| *one != here)
                .map(|one| (one, forms(one)))
                .filter(|(_, other)| *other != (short.clone(), long.clone()))
                .map(|(one, (short, long))| (one.clone(), short, long))
                .collect();
            self.acronyms.insert(acronym.name.clone(), AcronymForms { short, long, languages });
        }
        // The first file is the module the source imports; there is always one.
        let mut files = set.to_typst_files(language).into_iter();
        self.notations = files.next().map(|(_, text)| text);
        self.notation_files = files.collect();
        self
    }

    /// Adds the entries of a bibliography file, given as its text: they can be cited.
    #[must_use]
    pub fn with_bibliography(mut self, bib: &str) -> Options {
        self.entries.extend(decker_science::bib::bib_keys(bib));
        let authors = Arc::make_mut(&mut self.authors);
        for entry in decker_science::BibFile::parse(bib).entries().filter(|entry| !entry.authors().is_empty()) {
            let mut people = BibEntry::default();
            for field in ["author", "editor"] {
                entry.get(field).into_iter().for_each(|names| people.set(field, names));
            }
            authors.entry(entry.key.clone()).or_insert(people);
        }
        self
    }
}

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
    /// Its source.
    pub source: String,
    /// What is wrong with it.
    pub message: String,
}

impl WrongFormula {
    /// The sentence that says so to the person.
    pub fn sentence(&self) -> String {
        format!("Could not typeset the formula \u{201c}{}\u{201d}: {}.", self.source.trim(), self.message)
    }
}

/// The id the texts of the title block are noted under, which no block has: the title
/// as its `Body`, the abstract as its `Caption`.
pub const TITLE_BLOCK: BlockId = BlockId(0);

/// What the functions of this module share while a document is written.
struct Writer<'a> {
    /// The document.
    document: &'a Document,
    /// Its layout, worked out.
    layout: ResolvedLayout,
    /// Whether a figure or a table spans the columns of a page, and shortens them.
    spanned: bool,
    /// What was asked.
    options: &'a Options,
    /// The labels a cross-reference can name: those of numbered things.
    labels: BTreeSet<String>,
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
    /// What stands for the rest of the document when a few of its blocks are written alone
    /// (`alone.rs`); `None` when the document is written whole.
    alone: Option<alone::Alone<'a>>,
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
    writer.write_blocks(document.blocks(), &mut content);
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
        let mut layout = resolve(&document.layout, &document.meta.language);
        let spanned = tables::has_spanning(document, &layout);
        // Typst prints what floats in a column shortened by a figure over them all past the foot of
        // the page when it is higher than that column: there, only what spans the columns floats.
        layout.figures_top &= !spanned;
        let labels = blocks::referable_labels(document, &options.failed);
        let (labelled, texts, blocks) = (BTreeSet::new(), Vec::new(), Vec::new());
        Writer {
            document,
            layout,
            spanned,
            options,
            labels,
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
            notes: None,
            alone: None,
        }
    }
}

/// How the notes of a text are written when it is not Typst that counts them: a slide is
/// printed several times (once a click, once a layer), and its notes keep their numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NumberedNotes {
    /// The number of the next note.
    pub(crate) next: usize,
    /// Whether the note is printed at the foot of the page, or only its mark is written.
    pub(crate) printed: bool,
}

/// The writer of texts, for what is not a block of a document: the texts of the elements
/// of a presentation (`crate::slides`).
///
/// It is the document's own writer, over a document with no blocks (only a title block
/// and a layout), so that a citation, a note, a formula, an acronym or a tracked change is
/// printed in a slide exactly as in a document: that code is written once.
pub(crate) struct TextWriter<'a> {
    /// The document's writer.
    writer: Writer<'a>,
}

impl<'a> TextWriter<'a> {
    /// A writer of texts for a document that only lends its title block, layout and
    /// bibliography (its blocks are not looked at).
    pub(crate) fn new(document: &'a Document, options: &'a Options) -> TextWriter<'a> {
        TextWriter { writer: Writer::new(document, options) }
    }

    /// Writes a text, noted as the text `part` of `block`; gives it and its number (a
    /// rank in [`TextWriter::into_texts`]). An empty text is an anchor the caret can stand in.
    pub(crate) fn text(&mut self, text: &decker_text::Text, block: BlockId, part: Part) -> (Content, usize) {
        let number = self.writer.text_number(block, part);
        (self.writer.text_or_anchor(text, number), number)
    }

    /// Writes stretches of a text one by one, as [`TextWriter::text`] writes it whole.
    pub(crate) fn stretches(
        &mut self,
        text: &decker_text::Text,
        ranges: &[std::ops::Range<usize>],
        block: BlockId,
        part: Part,
    ) -> (Vec<Content>, usize) {
        let number = self.writer.text_number(block, part);
        self.writer.texts[number].len = text.len();
        let write = |range: &std::ops::Range<usize>| {
            let stretch = text.slice(range.clone()).unwrap_or_default();
            self.writer.stretch(&stretch, number, range.start)
        };
        (ranges.iter().map(write).collect(), number)
    }

    /// Says the numbers of the notes written from now on, and whether they are printed.
    pub(crate) fn number_notes(&mut self, notes: NumberedNotes) {
        self.writer.notes = Some(notes);
    }

    /// Says whether the notes written from now on are printed, or only marked; gives what
    /// it was, to put it back.
    pub(crate) fn print_notes(&mut self, printed: bool) -> bool {
        let Some(notes) = &mut self.writer.notes else { return true };
        std::mem::replace(&mut notes.printed, printed)
    }

    /// The call that lists the entries cited, when a text cited one: Typst refuses a
    /// citation without a bibliography somewhere. `None` when nothing was cited.
    pub(crate) fn bibliography(&mut self) -> Option<Call> {
        (self.writer.cited && !self.writer.listed).then(|| self.writer.bibliography())
    }

    /// The call that lists the entries cited without a title of its own, for a list placed
    /// where the person wants it (a "References" slide): `None` when the document names no
    /// bibliography file, or the list was given already (Typst prints it once).
    pub(crate) fn references(&mut self) -> Option<Call> {
        if self.writer.listed || self.writer.document.meta.bibliography.is_empty() {
            return None;
        }
        let mut call = self.writer.bibliography();
        // The title the list would have is replaced by none: the slide has its own.
        call.args.retain(|arg| arg.name.as_deref() != Some("title"));
        Some(call.named("title", Value::None))
    }

    /// The acronyms, as the template's `setup` wants them.
    pub(crate) fn acronyms(&self) -> Value {
        setup::acronyms(self.writer.options)
    }

    /// The texts written so far, by their numbers: those written by
    /// [`TextWriter::text`] and those inside them (notes).
    pub(crate) fn into_texts(self) -> Vec<WrittenText> {
        self.writer.texts
    }
}

impl Writer<'_> {
    /// Writes blocks one after the other. A block that holds others (a theorem and its
    /// paragraphs, the items of a list) is written with them.
    fn write_blocks(&mut self, blocks: &[Block], out: &mut Content) {
        let mut index = 0;
        while index < blocks.len() {
            let block = &blocks[index];
            // The blocks that belong to this one follow it, marked as continuing it.
            let mut end = index + 1;
            if matches!(block.kind, BlockKind::ListItem(_)) {
                // A list is its items, whatever their level, and what continues them.
                while end < blocks.len()
                    && (blocks[end].attrs.continues || matches!(blocks[end].kind, BlockKind::ListItem(_)))
                {
                    end += 1;
                }
                self.write_list(&blocks[index..end], out);
            } else {
                while end < blocks.len() && blocks[end].attrs.continues {
                    end += 1;
                }
                self.write_block(block, &blocks[index + 1..end], out);
            }
            out.paragraph_break();
            index = end;
        }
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

    /// Notes a block as written and gives the tag of its region.
    fn tag(&mut self, block: BlockId) -> usize {
        self.blocks.push(block);
        self.blocks.len() - 1
    }
}

#[cfg(test)]
mod tests;

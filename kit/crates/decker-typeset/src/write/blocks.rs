//! One function per kind of block.
//!
//! Each writes *what* the block is, as a call (`#decker.figure(…)`); *how* it looks is in
//! `template/decker.typ`, which defines those functions. To change the style of something, change
//! the template; come here only when the template lacks a fact about the block.

use std::collections::{BTreeMap, BTreeSet};

use decker_doc::{
    from_inside, Block, BlockId, BlockKind, Code, CreditPlace, Document, Figure, Heading, Letters, Listing, Part,
    Theorem,
};
use decker_layout::FloatPlace;
use decker_text::language::has_decimal_comma;
use decker_text::nesting::brackets;
use decker_text::Change;

use super::inline::{with_change, wrap};
use super::{credit_line, keep, language_call, math, Changes, Writer, DEFINITIONS_NAME};
use crate::quotes::printed_quotes;
use crate::said::in_a_box;
use crate::source::{Call, Content, Piece, Value};

/// How many brackets inside one another raw Typst may have.
const DEEPEST_RAW: usize = 200;

/// The start of the labels that say which block a box on the page belongs to:
/// `decker-b-12` is block 12.
pub(crate) const BLOCK_LABEL: &str = "decker-b-";

/// The labels a cross-reference can name: those of blocks that have a number. Typst
/// refuses a reference to anything else, and to a block set aside because it could
/// not be typeset (`failed`): its label is not on the page either.
pub(crate) fn referable_labels(
    document: &Document,
    letters: &Letters,
    failed: &BTreeMap<BlockId, String>,
) -> BTreeSet<String> {
    let mut labels = BTreeSet::new();
    for block in document.blocks() {
        // A heading that is counted apart has no number.
        let without_number = letters.get(block.id).is_some() && matches!(block.kind, BlockKind::Heading(_));
        if failed.contains_key(&block.id) || without_number {
            continue;
        }
        if let (Some(label), true) = (&block.attrs.label, has_number(&block.kind)) {
            labels.insert(label.clone());
        }
        if let BlockKind::Figure(figure) = &block.kind {
            if figure.pictures.len() > 1 {
                labels.extend(figure.pictures.iter().filter_map(|picture| picture.label.clone()));
            }
        }
    }
    labels
}

/// Whether a block cites an entry.
pub(super) fn cites(block: &Block) -> bool {
    let texts = block.kind.parts();
    texts.iter().filter_map(|part| block.kind.text(part)).any(|text| !decker_doc::citations(text).is_empty())
}

/// Whether a block of this kind is numbered, so that it can be referred to.
fn has_number(kind: &BlockKind) -> bool {
    match kind {
        BlockKind::Heading(heading) => heading.numbered,
        BlockKind::Equation(equation) => equation.numbered && math::is_sound(&equation.source),
        // A table or a listing with a label is given a number even without a caption.
        BlockKind::Figure(_) | BlockKind::Table(_) | BlockKind::Code(_) => true,
        BlockKind::Theorem(theorem) => theorem.is_numbered(),
        _ => false,
    }
}

impl Writer<'_> {
    /// Writes a block and the blocks that belong to it (`inside`). What a part counted apart numbers has its own
    /// numbers, S1, S2…, which are written: Typst is told to forget it after.
    pub(super) fn write_block(&mut self, block: &Block, inside: &[Block], out: &mut Content) {
        self.cite_before_apart(block, inside, out);
        let notes = self.enter_apart(block);
        self.write_one(block, inside, out);
        if let Some(back) = self.leave_apart(notes, block, inside) {
            out.pieces.push(Piece::Markup(back));
        }
    }

    /// Before the first part counted apart that cites, cites the entries of the text unseen, for the numbers they have.
    pub(super) fn cite_before_apart(&mut self, block: &Block, inside: &[Block], out: &mut Content) {
        let is_first =
            !self.cited_first.is_empty() && self.alone.is_none() && self.numbers.letters.get(block.id).is_some();
        if is_first && (cites(block) || inside.iter().any(cites)) {
            let first = std::mem::take(&mut self.cited_first);
            self.cite_unseen(&first, out);
        }
    }

    /// Notes that a block is written which starts a part counted apart, and gives how many notes there are before; `None`
    /// for any other block.
    pub(super) fn enter_apart(&mut self, block: &Block) -> Option<usize> {
        let letter = self.numbers.letters.get(block.id).filter(|_| self.letter.is_none())?.to_string();
        let notes = self.notes_apart.get(&letter).copied().unwrap_or_default();
        self.letter = Some(letter);
        Some(notes)
    }

    /// Notes the end of a part counted apart, given what [`Writer::enter_apart`] gave at its start. The answer is the
    /// Typst that takes what it numbers off the counters.
    pub(super) fn leave_apart(&mut self, notes: Option<usize>, block: &Block, inside: &[Block]) -> Option<String> {
        let (notes, letter) = (notes?, self.letter.take()?);
        let written = self.notes_apart.get(&letter).copied().unwrap_or_default() - notes;
        let whole = std::iter::once(block).chain(inside);
        Some(super::alone::Counted::taken_back(whole, written, &self.options.failed, &self.layout))
            .filter(|back| !back.is_empty())
    }

    /// Writes a block, counted apart or not.
    fn write_one(&mut self, block: &Block, inside: &[Block], out: &mut Content) {
        let tag = self.tag(block.id);
        if let Some(message) = self.options.failed.get(&block.id) {
            let mut broken = Content::new();
            broken.value(Call::new("decker.broken-block").arg(in_a_box(message)));
            out.region(broken, tag);
            return;
        }
        let mut rules = Content::new();
        // A heading that starts the appendices changes how all that follows is numbered:
        // the rule is written before it, outside anything that wraps the block. Only the
        // first starts them: another one marked so is the next appendix, not A again.
        let counts = self.letter.is_none() && !self.is_uncounted(block);
        if counts && !self.appendices && matches!(&block.kind, BlockKind::Heading(heading) if heading.appendix) {
            self.appendices = true;
            rules.rule(super::setup::numbered_as_appendices("decker.appendices", &self.layout));
        }
        // So does the first numbered section after front matter numbered i, ii, iii:
        // the pages count from 1 again.
        if self.front && counts && block.kind.starts_main_matter() {
            self.front = false;
            let rule = Call::new("decker.main-matter");
            // The blank page a chapter may need before it is still of the front matter.
            let odd = self.layout.page.two_sided && self.layout.headings.chapters;
            rules.rule(if odd { rule.named("odd", true) } else { rule });
        }
        let mut content = self.in_language(block, |writer| writer.kind(block, inside));
        // The label is on the block itself, inside what may wrap it.
        // A label used twice is kept on the first block that has it.
        if let Some(label) = block.attrs.label.as_ref().filter(|label| self.takes_label(block, label)) {
            content.label(label);
        }
        if self.place_of(block) == FloatPlace::Page {
            content = content.inside("decker.own-page");
        }
        if block.kind.holds_blocks() && keep::holds_space(inside) {
            content = self.kept(content);
        }
        // Inside another block there is no page to turn.
        if block.attrs.landscape && !self.nested {
            content = content.inside("decker.landscape");
        }
        if let Some(call) = block.attrs.language.as_deref().and_then(language_call) {
            content = wrap(call, content);
        }
        if let Some(content) = with_change(content, block.attrs.revision.as_ref(), self.options.changes, true) {
            if starts_part(block) {
                self.start_part(out);
            }
            out.append(rules);
            self.shown |= !matches!(block.kind, BlockKind::Listing(_) | BlockKind::Raw(_));
            if matches!(block.kind, BlockKind::Listing(Listing::Bibliography)) {
                self.write_endnotes(out);
            }
            if starts_page(block) {
                self.start_page(out);
            }
            out.region(content, tag);
        } else {
            out.append(rules);
        }
    }

    /// Whether a block, or a panel of it, is the one its label stands for on these pages: the first that is printed
    /// and counted.
    pub(super) fn takes_label(&mut self, block: &Block, label: &str) -> bool {
        let printed = match block.attrs.revision.as_ref().map(|revision| revision.change) {
            Some(Change::Deleted) => match self.options.changes {
                // The words of a reference to it are written: see `held.rs`.
                Changes::Marked => false,
                Changes::Final => false,
                Changes::Original => true,
            },
            Some(Change::Inserted) => self.options.changes != Changes::Original,
            None => true,
        };
        printed && self.labelled.insert(label.to_string())
    }

    /// Writes what a block is.
    fn kind(&mut self, block: &Block, inside: &[Block]) -> Content {
        let mut out = Content::new();
        self.in_flow = !matches!(block.kind, BlockKind::Heading(_) | BlockKind::Figure(_) | BlockKind::Table(_));
        let body = |writer: &mut Writer, text| {
            let number = writer.text_number(block.id, Part::Body);
            writer.text_or_anchor(text, number)
        };
        match &block.kind {
            BlockKind::Paragraph(paragraph) => {
                // Typst pushes in a paragraph that follows another only.
                if self.after_heading && self.layout.text.indent_first {
                    out.value(Call::new("decker.indent"));
                }
                out.append(body(self, &paragraph.text));
            }
            BlockKind::Heading(heading) => {
                let title = body(self, &heading.text);
                let counts = heading.numbered && self.letter.is_none() && !self.is_uncounted(block);
                out.value(self.with_held_heading(heading_call(heading, counts), block).arg(title));
            }
            // The items of a list are written together (`lists.rs`); one alone is a list.
            BlockKind::ListItem(_) => self.write_list(std::slice::from_ref(block), &mut out),
            BlockKind::Equation(equation) => {
                let values = self.options.values_in(block.id);
                let printed = math::printed(&equation.source, has_decimal_comma(&self.language), &values);
                self.mark_first_uses(&equation.source, &mut out);
                self.equation(block, equation, &printed, &mut out);
            }
            BlockKind::Figure(figure) => {
                let call = self.figure(block, figure);
                out.value(self.with_held_number(call, block));
            }
            BlockKind::Table(table) => {
                let call = self.table(block, table);
                out.value(self.with_held_number(call, block));
            }
            BlockKind::Code(code) => {
                let call = self.code(block, code);
                out.value(self.with_held_number(call, block));
            }
            BlockKind::Theorem(theorem) => {
                let text = body(self, &theorem.text);
                let whole = self.with_inside(text, inside);
                return self.theorem(block, theorem, whole);
            }
            BlockKind::Quote(quote) => {
                let text = body(self, &quote.text);
                out = self.with_inside(text, inside).inside("decker.quote-block");
            }
            BlockKind::Styled(styled) => {
                let text = body(self, &styled.text);
                out.value(self.styled_call(&styled.style).arg(self.with_inside(text, inside)));
            }
            BlockKind::Answer(answer) => out.value(self.answer(block, answer)),
            BlockKind::PageBreak => out.value(Call::new("pagebreak").named("weak", true)),
            BlockKind::Listing(listing) => self.boxed_listing(block, *listing, &mut out),
            // Nested without end, it would fill the stack of Typst's parser, which ends the
            // whole program: it is shown as a block that cannot be typeset.
            BlockKind::Raw(raw) if brackets(&raw.typst) > DEEPEST_RAW => {
                out.value(Call::new("decker.broken-block").arg(in_a_box("its brackets are nested too deeply")));
            }
            BlockKind::Raw(raw) => out.pieces.push(Piece::Own(super::raw::in_its_block(raw))),
        }
        out
    }

    /// The call that prints a block in a style of one's own, without its text.
    fn styled_call(&self, style: &str) -> Call {
        let call = Call::new("decker.styled-block").arg(style);
        // With definitions of the document, a function of that name is the style.
        match self.options.definitions {
            Some(_) => call.named("defs", Value::Name(DEFINITIONS_NAME.into())),
            None => call,
        }
    }

    /// Writes a list the document builds from itself. What it prints is not made from this source: the box around it
    /// says which block it is.
    fn boxed_listing(&mut self, block: &Block, listing: Listing, out: &mut Content) {
        let Some(call) = self.listing(listing) else { return };
        // The space above a title is lost at the top of a box: the box has it.
        let above = Value::Pt(self.layout.headings.above);
        out.value(Call::new("block").named("above", above).arg(call));
        out.label(&format!("{BLOCK_LABEL}{}", block.id.0));
    }

    /// The call that prints a list the document builds from itself; `None` when there
    /// is nothing to build it from.
    fn listing(&mut self, listing: Listing) -> Option<Call> {
        let notations = self.options.notations.is_some();
        match listing {
            Listing::Contents => Some(Call::new("decker.listing").arg("contents")),
            Listing::Figures => Some(Call::new("decker.listing").arg("figures")),
            Listing::Tables => Some(Call::new("decker.listing").arg("tables")),
            Listing::Codes => Some(Call::new("decker.listing").arg("listings")),
            Listing::Credits => Some(Call::new("decker.picture-credits").arg(Value::Array(self.credits()))),
            Listing::Index => Some(Call::new("decker.listing").arg("index")),
            // The lists of the notations are printed by functions of their module.
            Listing::Symbols => notations.then(|| self.symbols_call()),
            Listing::Acronyms => notations.then(|| {
                let title = self.words().acronyms.as_str();
                Call::new("notation-acronyms").named("title", title)
            }),
            Listing::Bibliography => {
                let wanted = !self.listed && !self.document.meta.bibliography.is_empty();
                wanted.then(|| self.bibliography())
            }
        }
    }

    /// The call that prints the entries cited, from the files the document names.
    pub(super) fn bibliography(&mut self) -> Call {
        self.listed = true;
        let files = self.document.meta.bibliography.iter().map(|file| Value::string(file)).collect();
        let mut title = Content::new();
        title.text(&self.layout.words.references);
        Call::new("bibliography")
            .arg(Value::Array(files))
            .named("title", title)
            .named("style", self.layout.citation_style.as_str())
    }

    /// The first paragraph of a block, then the blocks that belong to it.
    pub(super) fn with_inside(&mut self, mut first: Content, inside: &[Block]) -> Content {
        if !inside.is_empty() {
            let inside = &*from_inside(inside);
            if !first.is_empty() && decker_doc::leads_to_answer(inside) {
                first = first.inside("decker.with-next");
            }
            first.paragraph_break();
            self.write_inside(inside, &mut first);
            // A paragraph ended here would put the sign at the end of a proof on a line of its own.
            if first.pieces.last() == Some(&Piece::Break) {
                first.pieces.pop();
            }
        }
        first
    }

    /// A theorem, or what is only grouped as one is and prints nothing of its own; `whole` is all it holds.
    fn theorem(&self, block: &Block, theorem: &Theorem, whole: Content) -> Content {
        if theorem.is_plain() {
            return whole;
        }
        let mut out = Content::new();
        out.value(self.with_held_number(self.theorem_call(theorem), block).arg(whole));
        out
    }

    /// The call that prints a theorem, without its body yet.
    fn theorem_call(&self, theorem: &Theorem) -> Call {
        // Typst changes the marks of a text, not those of a name given to a function.
        let name = printed_quotes(&theorem.name, &self.language);
        let name = if name.is_empty() { Value::None } else { Value::string(&name) };
        Call::new("decker.theorem-block")
            .named("kind", theorem.kind.as_str())
            .named("title", self.layout.in_language(&self.language).name_of(&theorem.kind))
            .named("name", name)
    }

    /// The call that prints a figure.
    fn figure(&mut self, block: &Block, figure: &Figure) -> Call {
        let several = figure.pictures.len() > 1;
        let mut pictures = Vec::new();
        let mut panels = Vec::new();
        for (index, picture) in figure.pictures.iter().enumerate() {
            // A drawing is shown by the SVG picture made of it (`drawing.rs`).
            let source = if picture.is_drawing() {
                decker_doc::drawing_picture(&picture.source, "svg")
            } else {
                picture.source.clone()
            };
            let mut call = Call::new("decker.picture").arg(source.as_str());
            // Panels share the width of the figure; a picture alone takes all of it.
            call = call
                .named("width", if several || figure.width.is_some() { Value::Percent(100.0) } else { Value::Auto });
            if !picture.alt.is_empty() {
                call = call.named("alt", picture.alt.as_str());
            }
            if let Some(crop) = picture.crop {
                let cut = [("left", crop.left), ("bottom", crop.bottom), ("right", crop.right), ("top", crop.top)];
                call = call.named("crop", Value::dict(cut.map(|(side, points)| (side, Value::Pt(points)))));
            }
            if let Some(credit) =
                self.document.meta.credit(&picture.source).filter(|_| picture.credit != CreditPlace::Hidden)
            {
                call = Call::new("decker.credited").arg(call).arg(credit_line(credit));
            }
            // The picture is in a box that says which block it is: a picture on the page
            // does not say where in the source it comes from.
            let mut content = Content::new();
            content.value(Call::new("box").arg(call));
            content.label(&format!("{BLOCK_LABEL}{}", block.id.0));
            pictures.push(Value::Content(content));
            if several {
                let number = self.text_number(block.id, Part::Picture(index));
                let caption = Value::Content(self.text(&picture.caption, number));
                let label = picture.label.as_ref().filter(|label| self.takes_label(block, label));
                let label = label.map_or(Value::None, |label| Value::Label(label.clone()));
                let mut panel = vec![("caption", caption)];
                if label != Value::None {
                    // Its words, which describe it to a screen reader.
                    panel.push(("words", Value::string(&picture.caption.to_plain())));
                }
                panel.push(("label", label));
                panels.push(Value::dict(panel));
            }
        }
        let number = self.text_number(block.id, Part::Caption);
        let caption = self.text(&figure.caption, number);
        let place = self.place_of(block);
        let call = Call::new("decker.figure-block")
            .arg(pictures)
            .named("caption", if caption.is_empty() { Value::None } else { Value::Content(caption) })
            .named("width", figure.width.map_or(Value::Auto, |share| Value::Percent(share * 100.0)))
            .named("panels", panels)
            .named("widths", figure.panel_rows().map(widths_of).unwrap_or_default())
            .named("wide", block.attrs.wide)
            .named("one-column", block.attrs.wide && self.layout.page.columns < 2);
        floating(call, place)
    }

    /// Where a figure or a table stands. What no caption names stands where it is written, unless it says otherwise;
    /// so does what is inside another block, and a table of several pages.
    pub(super) fn place_of(&self, block: &Block) -> FloatPlace {
        let (captioned, long) = match &block.kind {
            BlockKind::Figure(figure) => (!figure.caption.is_empty(), false),
            BlockKind::Table(table) => {
                (!table.caption.is_empty(), super::tables::is_long(table, block.attrs.wide, &self.layout))
            }
            _ => return FloatPlace::Here,
        };
        if self.nested || long || block.attrs.landscape {
            return FloatPlace::Here;
        }
        let by_layout = if captioned || block.attrs.label.is_some() { self.layout.floats } else { FloatPlace::Here };
        let place = block.attrs.place.unwrap_or(by_layout);
        // Typst prints what floats in a column shortened by a figure over them all past the foot of the page when it
        // is higher than that column: there, only what spans the columns floats.
        let in_column = !block.attrs.wide && place != FloatPlace::Page;
        if self.spanned && in_column {
            FloatPlace::Here
        } else {
            place
        }
    }

    /// The call that prints a listing of code.
    fn code(&mut self, block: &Block, code: &Code) -> Call {
        let number = self.text_number(block.id, Part::Caption);
        let caption = self.text(&code.caption, number);
        let language = if code.language.is_empty() { Value::None } else { Value::string(&code.language) };
        let height = code.source.lines().count() as f64 * 1.5 * self.layout.text.size;
        Call::new("decker.code-block")
            .arg(code.source.as_str())
            .named("language", language)
            .named("captioned", !caption.is_empty() || block.attrs.label.is_some())
            .named("caption", if caption.is_empty() { Value::None } else { Value::Content(caption) })
            .named("long", super::tables::is_much(height, &self.layout))
    }
}

/// Whether a block starts a page in a layout with chapters: a chapter, or a list, whose title
/// looks like that of a chapter.
fn starts_page(block: &Block) -> bool {
    match &block.kind {
        BlockKind::Heading(heading) => heading.level <= 1,
        BlockKind::Listing(_) => true,
        _ => false,
    }
}

/// Whether the source can be cut before a block that starts a page: when it is sure to print
/// something. A list may have nothing to list; a table of contents still has its title.
fn starts_part(block: &Block) -> bool {
    match &block.kind {
        BlockKind::Heading(heading) => heading.level <= 1,
        BlockKind::Listing(listing) => matches!(listing, Listing::Contents),
        _ => false,
    }
}

/// The call that prints a heading, without its title yet. `counts` says whether it has a number.
fn heading_call(heading: &Heading, counts: bool) -> Call {
    let call = Call::new("heading").named("level", heading.level.max(1));
    if counts {
        call
    } else {
        call.named("numbering", Value::None)
    }
}

/// The call of a figure or a table with the place it floats to, when it does. A page of its own is around it: it does
/// not float inside.
pub(super) fn floating(call: Call, place: FloatPlace) -> Call {
    match place {
        FloatPlace::Here | FloatPlace::Page => call,
        FloatPlace::Top | FloatPlace::Bottom | FloatPlace::Nearest => call.named("place", place.word()),
    }
}

/// The widths of the panels of a figure, row by row, as the template reads them: `((40%, 60%), (50%,))`.
fn widths_of(rows: Vec<Vec<f64>>) -> Vec<Value> {
    let row = |row: Vec<f64>| row.into_iter().map(|share| Value::Percent(share * 100.0)).collect();
    rows.into_iter().map(|shares| Value::Array(row(shares))).collect()
}

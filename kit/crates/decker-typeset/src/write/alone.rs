//! A few blocks written alone, for the echo of a key (`crate::echo`).
//!
//! What the rest of the document decides cannot be asked of Typst here, since the rest is not
//! there. It is told instead:
//!
//! - the **numbers** the blocks start from (the second section, the fifth formula) are counted
//!   on the document and set at the start ([`Counted`]);
//! - what a **reference** or a **citation** prints is not made again: an empty box of the same
//!   size stands in its place, and what the page showed is put back in it afterwards
//!   ([`Printed`]). One that is new prints `…` until the whole document is typeset;
//! - a **note** prints its mark only: its text is at the foot of the page and stays there.
//!
//! Before and after the blocks, a word stands for the neighbors ([`Neighbour`]): whether a
//! paragraph starts with an indent depends on the one before it, and where the second word
//! lands says how far what follows moves.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use decker_doc::{Block, BlockId, BlockKind, Document, Numbers, Target};
use decker_layout::ResolvedLayout;
use typst::layout::Frame;

use super::{imports, math, setup, Content, Options, Piece, Writer, Written, NOTATIONS_MODULE};
use crate::source::{Call, Value};

/// How tall the page of the blocks is: none is cut at its end.
const TALL: f64 = 100_000.0;

/// Something an atom printed on the pages: a reference, a citation, an acronym.
#[derive(Debug, Clone)]
pub(crate) struct Printed {
    /// The text it is in, by its name in the labels, and its place there.
    pub(crate) at: (String, usize),
    /// What was drawn.
    pub(crate) frame: Frame,
    /// The words before it, each in a box of its own: those of an acronym spelled out.
    pub(crate) words: Vec<Frame>,
    /// Whether Typst says of the letters drawn that they come from the atom: so it is for a
    /// citation, not for a reference. The place of the atom is then as tall as its letters.
    pub(crate) traced: bool,
}

/// What was printed, by the source it was printed from.
pub(crate) type AllPrinted = HashMap<String, Vec<Printed>>;

/// What stands next to the blocks: a word of the same kind as what is there, since the space
/// between two things depends on what both are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Neighbour {
    /// The word, as Typst.
    markup: String,
    /// Whether it stands for a heading: the paragraph after it may be pushed in.
    is_heading: bool,
}

impl Neighbour {
    /// What stands for a block; nothing for `None`, the start of the document.
    pub(crate) fn of(block: Option<&Block>, layout: &ResolvedLayout) -> Neighbour {
        let Some(block) = block else { return Neighbour { markup: String::new(), is_heading: false } };
        let is_heading = matches!(block.kind, BlockKind::Heading(_));
        let markup = match &block.kind {
            BlockKind::Paragraph(_) => "x",
            // The title of a chapter starts a page.
            BlockKind::Heading(heading) if heading.level > 1 || !layout.headings.chapters => {
                let level = heading.level.max(1);
                let markup = format!("#heading(level: {level}, numbering: none)[x]\n\n");
                return Neighbour { markup, is_heading };
            }
            BlockKind::Equation(_) => "#decker.equation(numbered: false, $ x $)",
            BlockKind::Figure(_) => "#figure(kind: image, supplement: none, numbering: none)[x]",
            BlockKind::Table(_) => "#figure(kind: table, supplement: none, numbering: none)[x]",
            BlockKind::Quote(_) => "#decker.quote-block[x]",
            BlockKind::ListItem(_) => "#list[x]",
            _ => "#block[x]",
        };
        Neighbour { markup: format!("{markup}\n\n"), is_heading }
    }

    /// What stands after the blocks when they are the last of the document.
    pub(crate) fn end() -> Neighbour {
        Neighbour { markup: String::from("#block[x]\n\n"), is_heading: false }
    }
}

/// How many of each numbered thing come before the blocks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Counted {
    /// The number of the last section, a rank for each level.
    headings: Vec<usize>,
    /// The formulas (since the last section, when they are counted by section).
    equations: usize,
    /// The figures, tables and listings, and the theorems, by their Typst kind.
    figures: BTreeMap<String, usize>,
    /// The notes, numbered through the whole document.
    pub(super) notes: usize,
    /// Those counted apart, by the letter before their numbers.
    pub(super) notes_apart: BTreeMap<String, usize>,
    /// Whether the appendices have started.
    pub(super) appendices: bool,
}

impl Counted {
    /// What there is once these blocks come after it; `numbers` are those of the document they are in.
    #[must_use]
    pub(crate) fn and(mut self, blocks: &[Block], numbers: &Numbers, layout: &ResolvedLayout) -> Counted {
        for block in blocks {
            let rank = numbers.ranks.get(&block.id).copied();
            // Of what is counted apart, only the notes are counted by whoever writes.
            if let Some(letter) = numbers.letters.get(block.id) {
                *self.notes_apart.entry(letter.to_string()).or_default() += notes_of(block);
            } else {
                self.count(block, rank, layout);
            }
        }
        self
    }

    /// The Typst that takes the numbered things among these blocks off the counters. Typst counts what is counted
    /// apart too, though its numbers are written. `notes` is how many notes were written there, `failed` the blocks
    /// that are not written since Typst refuses them.
    pub(super) fn taken_back<'b>(
        inside: impl Iterator<Item = &'b Block>,
        notes: usize,
        failed: &BTreeMap<BlockId, String>,
        layout: &ResolvedLayout,
    ) -> String {
        let mut own = Counted::default();
        let mut refused: Option<u8> = None;
        for one in inside {
            // A block that Typst refused is not written, nor what is in it: nothing of it was counted.
            if refused.is_some_and(|depth| one.attrs.depth() > depth) {
                continue;
            }
            refused = failed.contains_key(&one.id).then(|| one.attrs.depth());
            // Typst counts every equation whose number is written, those that share one too.
            if refused.is_none() && !matches!(one.kind, BlockKind::Heading(_)) {
                own.count(one, None, layout);
            }
        }
        let back = |counter: &str, count: usize| format!("#counter({counter}).update(n => n - {count})");
        let mut out = String::new();
        if notes > 0 && !layout.notes.endnotes {
            out.push_str(&back("footnote", notes));
        }
        if own.equations > 0 {
            out.push_str(&back("math.equation", own.equations));
        }
        for (kind, count) in &own.figures {
            out.push_str(&back(&format!("figure.where(kind: {})", typst_kind(kind)), *count));
        }
        out
    }

    /// Counts a block. One that a tracked change removes has notes, and no number.
    /// `rank` is that of an equation among those of its row that share a number.
    fn count(&mut self, block: &Block, rank: Option<usize>, layout: &ResolvedLayout) {
        self.notes += notes_of(block);
        if block.is_struck() {
            return;
        }
        let mut figure = |kind: &str| *self.figures.entry(kind.to_string()).or_default() += 1;
        match &block.kind {
            BlockKind::Heading(heading) => {
                if heading.appendix && !self.appendices {
                    self.appendices = true;
                    self.headings.clear();
                }
                let level = usize::from(heading.level.max(1));
                if heading.numbered {
                    self.headings.resize(level, 0);
                    self.headings[level - 1] += 1;
                }
                // A heading without a number starts no section: the numbers go on.
                if level == 1 && heading.numbered && layout.numbering.equations_by_section {
                    self.equations = 0;
                }
                if level == 1 && heading.numbered && layout.numbering.figures_by_section {
                    self.figures.remove("image");
                    self.figures.remove("table");
                }
            }
            BlockKind::Equation(equation) if equation.numbered && math::is_sound(&equation.source) => {
                // The equations of a row with letters have one number.
                self.equations += usize::from(rank.is_none_or(|rank| rank == 0));
            }
            BlockKind::Figure(_) => figure("image"),
            BlockKind::Table(table) if !table.caption.is_empty() || block.attrs.label.is_some() => figure("table"),
            BlockKind::Code(code) if !code.caption.is_empty() || block.attrs.label.is_some() => figure("raw"),
            BlockKind::Theorem(theorem) if theorem.is_numbered() => {
                figure(&format!("decker-{}", theorem.kind));
            }
            _ => {}
        }
    }

    /// The Typst that sets the counters.
    pub(super) fn markup(&self) -> String {
        let mut out = String::new();
        if !self.headings.is_empty() {
            let numbers: Vec<String> = self.headings.iter().map(ToString::to_string).collect();
            out.push_str(&format!("#counter(heading).update(({},))\n", numbers.join(",")));
        }
        if self.equations > 0 {
            out.push_str(&format!("#counter(math.equation).update({})\n", self.equations));
        }
        for (kind, count) in &self.figures {
            out.push_str(&format!("#counter(figure.where(kind: {})).update({count})\n", typst_kind(kind)));
        }
        out
    }
}

/// A kind of figure as Typst reads it: those that are Typst's own are functions, not strings.
fn typst_kind(kind: &str) -> String {
    match kind {
        "image" | "table" | "raw" => kind.to_string(),
        own => format!("{own:?}"),
    }
}

/// How many notes a block has.
fn notes_of(block: &Block) -> usize {
    block.kind.parts().iter().filter_map(|part| block.kind.text(part)).map(notes_in).sum()
}

/// How many notes a text has, those inside notes included.
fn notes_in(text: &decker_text::Text) -> usize {
    let notes = text.inlines().iter().filter_map(|inline| match &inline.kind {
        decker_text::InlineKind::Note(note) => Some(1 + notes_in(&note.content)),
        _ => None,
    });
    notes.sum()
}

/// What the writer keeps while it writes blocks alone.
pub(super) struct Alone<'a> {
    /// What the pages show.
    printed: &'a AllPrinted,
    /// The number of the last note written.
    notes: usize,
    /// What is to be put back, by the label of its box.
    boxes: HashMap<String, Printed>,
}

impl Alone<'_> {
    /// The box that stands for an atom, given what the atom would have written and the label
    /// of its box.
    pub(super) fn stand_in(&mut self, content: Content, at: (&str, usize), label: String) -> Content {
        let source = content.inside("box").render().text;
        let same = self.printed.get(&source).map_or(&[][..], Vec::as_slice);
        // The one of the same text nearest to the place, else any: the same reference prints
        // the same thing nearly everywhere.
        let near = same.iter().filter(|one| one.at.0 == at.0).min_by_key(|one| one.at.1.abs_diff(at.1));
        let mut out = Content::new();
        if let Some(one) = near.or(same.first()) {
            for (rank, frame) in one.words.iter().enumerate() {
                let label = format!("{label}.{rank}");
                out.value(empty_box(frame));
                out.label(&label);
                out.text(" ");
                self.boxes.insert(label, Printed { frame: frame.clone(), words: Vec::new(), ..one.clone() });
            }
            out.value(empty_box(&one.frame));
            self.boxes.insert(label.clone(), one.clone());
        } else {
            out.value(Call::new("box").arg("…"));
        }
        out.label(&label);
        out
    }

    /// The number of the next note.
    pub(super) fn next_note(&mut self) -> usize {
        self.notes += 1;
        self.notes
    }
}

/// A box with nothing in it, as large as what was drawn.
fn empty_box(frame: &Frame) -> Call {
    let (size, baseline) = (frame.size(), frame.baseline());
    Call::new("box")
        .named("width", Value::Pt(size.x.to_pt()))
        .named("height", Value::Pt(size.y.to_pt()))
        .named("baseline", Value::Pt((size.y - baseline).to_pt()))
}

/// Blocks written alone.
pub(crate) struct WrittenAlone {
    /// Their source and the way back from it.
    pub(crate) written: Written,
    /// What is to be put in the empty boxes, by their labels.
    pub(crate) boxes: HashMap<String, Printed>,
}

/// Writes the blocks of `document`, an excerpt of another, alone on a page as wide as a column
/// and very tall. `labels` are those the whole document has, with what they stand for, `beside` is what stands before and
/// after the blocks.
pub(crate) fn write_alone(
    document: &Document,
    options: &Options,
    printed: &AllPrinted,
    (labels, targets): (&BTreeSet<String>, &HashMap<String, Target>),
    counted: &Counted,
    beside: (Neighbour, Neighbour),
) -> WrittenAlone {
    let mut writer = Writer::new(document, options);
    writer.labels.clone_from(labels);
    writer.targets = Some(targets);
    writer.alone = Some(Alone { printed, notes: counted.notes, boxes: HashMap::new() });
    writer.appendices = counted.appendices;
    writer.notes_apart.clone_from(&counted.notes_apart);
    let page = &mut writer.layout.page;
    page.height = TALL;
    page.width = page.left + page.column_width + page.right;
    page.columns = 1;
    page.title_page = false;
    page.watermark.clear();
    for heads in [&mut writer.layout.header, &mut writer.layout.footer] {
        *heads = decker_layout::ResolvedHeads::default();
    }
    let mut content = Content::new();
    content.pieces.push(Piece::Markup(String::from("#import \"decker.typ\"\n")));
    if options.notations.is_some() {
        content.pieces.push(Piece::Markup(format!("#import \"{NOTATIONS_MODULE}\": *\n")));
    }
    content.pieces.push(Piece::Markup(imports(options)));
    content.rule(setup::document_call(&mut writer));
    if counted.appendices {
        content.rule(setup::numbered_as_appendices("decker.appendices", &writer.layout));
    }
    content.pieces.push(Piece::Markup(counted.markup() + &beside.0.markup));
    writer.after_heading = beside.0.is_heading;
    writer.write_blocks(document.blocks(), &mut content);
    // Where the word after lands tells how tall the blocks are.
    content.pieces.push(Piece::Markup(beside.1.markup));
    let rendered = content.render();
    let boxes = writer.alone.take().map(|alone| alone.boxes).unwrap_or_default();
    let written = Written {
        start: 0,
        chapters: Vec::new(),
        table_captions_above: writer.layout.caption("table").above,
        targets: HashMap::new(),
        source: rendered.text,
        blocks: rendered.regions.into_iter().map(|(range, tag)| (range, writer.blocks[tag])).collect(),
        texts: writer.texts,
        placed: rendered.placed,
    };
    WrittenAlone { written, boxes }
}

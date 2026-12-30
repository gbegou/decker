//! Blocks: the pieces a document is made of.
//!
//! A document is a flat list of [`Block`]s. A block has an identity ([`BlockId`]), what every
//! block may have ([`BlockAttrs`]: a label, a language…) and a [`BlockKind`]: a paragraph, or a
//! heading, or a figure, each with its own fields. A list inside a theorem is not a tree: its
//! blocks say that they continue the one before ([`BlockAttrs::continues`]). A flat list keeps
//! places, operations and comparisons simple.
//!
//! A block with several texts (a figure has a caption, a table its cells) names them with
//! [`Part`]. To add a kind, follow "Add a kind of block" in `docs/dev/recipes.md`.

use decker_layout::FloatPlace;
use decker_text::{Change, Revision, Text};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::answers::AnswerSpace;
use crate::figure::Figure;
use crate::table::Table;

/// The identity of a block while the document is open.
///
/// Positions, comments and operations name a block by its id, never by its rank in the
/// document, so that they stay right when blocks are added or moved around it. An id is
/// given by the document ([`crate::Document::insert`]) and never used twice.
///
/// `BlockId(pub u64)` is a "newtype": a number wrapped in a type of its own, so that the
/// compiler refuses a block id where another number is expected, and the reverse.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS, schemars::JsonSchema,
)]
pub struct BlockId(pub u64);

/// A block: a paragraph, a heading, a figure… with what every block may have.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Block {
    /// Its identity.
    pub id: BlockId,
    /// What any kind of block may have.
    pub attrs: BlockAttrs,
    /// What the block is, with what belongs to that kind.
    pub kind: BlockKind,
}

impl Block {
    /// Whether a tracked change adds the whole block.
    pub fn is_added(&self) -> bool {
        self.attrs.revision.as_ref().is_some_and(|revision| revision.change == Change::Inserted)
    }

    /// Whether a tracked change removes the whole block: it is shown struck until somebody decides.
    pub fn is_struck(&self) -> bool {
        self.attrs.revision.as_ref().is_some_and(|revision| revision.change == Change::Deleted)
    }
}

/// What any block may have, whatever its kind.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct BlockAttrs {
    /// The label cross-references name the block by: `fig:tank`. `None` for a block
    /// nothing refers to.
    pub label: Option<String>,
    /// The block belongs to the one before it: a second paragraph of a theorem, an
    /// equation inside a list item, the next paragraph of a quotation. The document stays
    /// a flat list of blocks; this, with `deeper`, is all the nesting there is.
    ///
    /// It has a meaning after a [`Theorem`], a [`Quote`], a [`Styled`] block or a
    /// [`ListItem`], and after another block that continues one of those.
    pub continues: bool,
    /// How much deeper than that it is: 1 for the second paragraph of a solution that is itself in a
    /// list item, 0 for most blocks (see [`BlockAttrs::depth`]).
    #[serde(default, skip_serializing_if = "is_zero")]
    #[ts(as = "Option<u8>", optional)]
    pub deeper: u8,
    /// On a page of its own turned sideways, for a wide table or figure.
    pub landscape: bool,
    /// Across all the columns of a page in columns.
    pub wide: bool,
    /// Where a figure or a table stands on the pages; `None` as the layout says.
    #[serde(default)]
    pub place: Option<FloatPlace>,
    /// The tracked change the whole block is part of: it was added or removed by someone,
    /// and that is still to accept or reject.
    pub revision: Option<Revision>,
    /// The language of the whole block as a tag (`fr`, `en-GB`), or `zxx` for "no language,
    /// do not check". `None` is the language of the document. A language on a run of
    /// words wins over this one.
    pub language: Option<String>,
    /// The tags of the editions it is in, `only="teacher"`; empty for all of them (see [`crate::Edition`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub only: Vec<String>,
    /// The tags of the `::: {only="…"}` it is written inside of, the outermost first, when it needs those as well as its
    /// own. Empty for nearly every block.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<Vec<String>>>", optional)]
    pub around: Vec<Vec<String>>,
    /// The attributes decker does not know, as they are written: `.boxed level="3"`. They change nothing on the pages.
    /// They are kept, for the program or the newer decker that wrote them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub unread: Option<String>,
}

/// Whether a depth is nothing to write.
// `serde` gives the value by reference.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero(depth: &u8) -> bool {
    *depth == 0
}

/// What a block is.
///
/// Each kind is a structure of its own, with a default value, so that a field added to one
/// kind touches that structure, its reading and writing in the file, and the outputs that
/// print it; nothing else.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum BlockKind {
    /// A paragraph of text.
    Paragraph(Paragraph),
    /// The title of a section.
    Heading(Heading),
    /// An item of a list.
    ListItem(ListItem),
    /// A displayed formula.
    Equation(Equation),
    /// A figure: one picture or several, with a caption.
    Figure(Figure),
    /// A table.
    Table(Table),
    /// A listing of code.
    Code(Code),
    /// A theorem, a lemma, a definition, a proof…
    Theorem(Theorem),
    /// A quotation set off from the text.
    Quote(Quote),
    /// A paragraph in a named style of the document.
    Styled(Styled),
    /// The space left for an answer.
    Answer(AnswerSpace),
    /// The page ends here.
    PageBreak,
    /// A list built from the document: its table of contents, its figures, its index…
    Listing(Listing),
    /// Markup the model does not describe, given for each output.
    Raw(Raw),
}

/// A paragraph.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Paragraph {
    /// Its words, with the formulas, notes and citations among them; empty for a paragraph just
    /// added.
    pub text: Text,
}

/// The title of a section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Heading {
    /// 1 for a section (or a chapter, when the layout has chapters), 2 for a subsection,
    /// and so on.
    pub level: u8,
    /// The title.
    pub text: Text,
    /// Whether it takes a number. Not so for "Acknowledgements" or "References".
    pub numbered: bool,
    /// The appendices start here: this section and the following ones are lettered
    /// (Appendix A, B…).
    pub appendix: bool,
    /// The file its chapter is kept in, from the folder of the document
    /// (`chapters/tank.md`); `None` when it is in the file of the document. It counts for a
    /// heading of level 1 alone (see [`crate::Document::chapter_files`]).
    #[serde(default)]
    pub file: Option<String>,
    /// The language of the section, as a tag (`en`): that of its title and of all that follows up
    /// to the next heading of its level or above, but for the blocks that name another. `None`:
    /// the language there was before.
    #[serde(default)]
    pub section_language: Option<String>,
}

impl Default for Heading {
    /// A numbered section title, empty.
    ///
    /// `Default` is written by hand here because the derived one would give level 0 and
    /// no number, which is not what a new heading is.
    fn default() -> Heading {
        Heading { level: 1, text: Text::new(), numbered: true, appendix: false, file: None, section_language: None }
    }
}

/// An item of a list. Items that follow each other make the list; a deeper `level` makes a
/// list inside the item before.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct ListItem {
    /// 0 for the outermost list.
    pub level: u8,
    /// Numbered (1., 2.…) rather than bulleted.
    pub ordered: bool,
    /// The number of a numbered item that does not follow the one before (a list that
    /// starts at 4); the next items count on from it.
    pub start: Option<u32>,
    /// The text of the item.
    pub text: Text,
}

/// A displayed formula.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Equation {
    /// The formula in Typst's math syntax.
    pub source: String,
    /// Whether it takes a number.
    pub numbered: bool,
    /// What it says, in words, for people who listen to the PDF; empty for the words decker
    /// makes from the formula (`decker-typeset/src/spoken`).
    #[serde(default)]
    pub alt: String,
    /// Whether it goes with the equation right above it, the `=` of both in one column
    /// ([`crate::EquationRows`]).
    #[serde(default)]
    pub aligned: bool,
    /// Whether it shares its number with those aligned under it, each with a letter: 3a, 3b.
    #[serde(default)]
    pub lettered: bool,
}

impl Default for Equation {
    /// An empty numbered formula.
    fn default() -> Equation {
        Equation { source: String::new(), numbered: true, alt: String::new(), aligned: false, lettered: false }
    }
}

/// A listing of code, shown as it is in a monospaced font.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Code {
    /// The code.
    pub source: String,
    /// Its language (`python`, `rust`…), for the colors of its syntax; empty for plain
    /// text.
    pub language: String,
    /// Its caption ("Listing 1: …"); empty for none.
    pub caption: Text,
}

/// A statement of mathematics: a theorem, a lemma, a definition… or a proof. Blocks that
/// follow with [`BlockAttrs::continues`] belong to it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Theorem {
    /// What it is: `theorem`, `lemma`, `proposition`, `corollary`, `definition`, `remark`,
    /// `example`, `proof`, or a kind of the author's own, which the file writes
    /// `::: {.theorem kind="postulate"}`.
    pub kind: String,
    /// The file has the kind as a class alone, `::: {.toc}`. When it is none of [`Theorem::KINDS`],
    /// it is taken for a slip: the text is printed plainly, and Problems says so.
    #[serde(default)]
    pub undeclared: bool,
    /// Its name, printed in brackets after its number ("Stokes"); empty for none.
    pub name: String,
    /// Its first paragraph.
    pub text: Text,
}

impl Theorem {
    /// The kind of a solution, which the files leave out unless the document shows them (see
    /// [`crate::Edition`]).
    pub const SOLUTION: &'static str = "solution";

    /// The kinds people know, which the file names with a class: `::: {.lemma}`.
    pub const KINDS: [&'static str; 19] = [
        "theorem",
        "lemma",
        "proposition",
        "corollary",
        "definition",
        "remark",
        "example",
        "proof",
        "conjecture",
        "assumption",
        "hypothesis",
        "claim",
        "exercise",
        "problem",
        "solution",
        "notation",
        "axiom",
        "case",
        "property",
    ];

    /// Whether it is printed as plain text, being of a kind nobody declared.
    ///
    /// ```
    /// use decker_doc::Theorem;
    ///
    /// let read = |kind: &str| Theorem { kind: kind.into(), undeclared: true, ..Theorem::default() };
    /// assert!(read("toc").is_plain());
    /// assert!(!read("lemma").is_plain());
    /// ```
    pub fn is_plain(&self) -> bool {
        self.undeclared && !Theorem::KINDS.contains(&self.kind.as_str())
    }

    /// Whether it takes a number, so that it can be referred to: a proof, a remark, an example and a
    /// solution do not.
    ///
    /// ```
    /// use decker_doc::Theorem;
    ///
    /// assert!(Theorem { kind: "lemma".into(), ..Theorem::default() }.is_numbered());
    /// assert!(!Theorem { kind: "remark".into(), ..Theorem::default() }.is_numbered());
    /// ```
    pub fn is_numbered(&self) -> bool {
        !self.is_plain() && !matches!(self.kind.as_str(), "proof" | "remark" | "example" | Theorem::SOLUTION)
    }
}

impl Default for Theorem {
    /// An empty theorem.
    fn default() -> Theorem {
        Theorem { kind: String::from("theorem"), undeclared: false, name: String::new(), text: Text::new() }
    }
}

/// A quotation set off from the text.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Quote {
    /// Its first paragraph.
    pub text: Text,
}

/// A paragraph in a style of the document's own (a warning box, a key point).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Styled {
    /// The name of the paragraph style, defined in the layout.
    pub style: String,
    /// Its first paragraph.
    pub text: Text,
}

/// A list the document builds from itself, printed where this block stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum Listing {
    /// The table of contents.
    Contents,
    /// The list of figures.
    Figures,
    /// The list of tables.
    Tables,
    /// The list of code listings.
    Codes,
    /// The index.
    Index,
    /// The list of symbols, from the notations.
    Symbols,
    /// The list of acronyms.
    Acronyms,
    /// The entries cited.
    Bibliography,
    /// The credits of the pictures, shown beside them or not.
    Credits,
}

/// Markup the model does not describe, written by hand for each output.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Raw {
    /// Typst markup, typeset as it is.
    pub typst: String,
    /// What the LaTeX export writes in its place; when empty the block is left out of that
    /// export, with a warning.
    pub latex: String,
    /// Whether the rules and the names of the Typst markup (`#set`, `#show`, `#let`, `#import`) also hold for
    /// all that follows. Without it they end with the block.
    #[serde(default)]
    pub from_here: bool,
}

/// Which text of a block: a block can hold several (a figure has a caption and one per
/// picture, a table has one per cell).
///
/// With a block id and an offset, a part makes a [`crate::Position`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum Part {
    /// The text of a paragraph, heading, list item, theorem, quotation or styled block.
    Body,
    /// The caption of a figure, a table or a listing.
    Caption,
    /// The text of a table cell. Rows and columns count from 0.
    Cell {
        /// The rank of its row, from 0, header rows counted.
        row: usize,
        /// The rank of its column, from 0.
        column: usize,
    },
    /// The caption of one picture of a figure, counting from 0.
    Picture(usize),
    /// The content of the note whose mark stands at offset `at` of the text `of`.
    ///
    /// `Box` puts the inner part behind a pointer: a type cannot contain itself directly,
    /// since its size would have no end.
    Note {
        /// The text the note's mark stands in.
        of: Box<Part>,
        /// The offset of the mark in that text.
        at: usize,
    },
}

impl BlockKind {
    /// Whether the main matter of a document starts at a block of this kind: a numbered section (or
    /// chapter) that is not an appendix.
    pub fn starts_main_matter(&self) -> bool {
        matches!(self, BlockKind::Heading(heading) if heading.level <= 1 && heading.numbered && !heading.appendix)
    }

    /// Whether blocks can continue a block of this kind ([`BlockAttrs::continues`]): so
    /// it is for a theorem, a quotation, a styled paragraph and a list item.
    pub fn holds_blocks(&self) -> bool {
        matches!(self, BlockKind::Theorem(_) | BlockKind::Quote(_) | BlockKind::Styled(_) | BlockKind::ListItem(_))
    }

    /// The text of a part, when the kind has that part.
    pub fn text(&self, part: &Part) -> Option<&Text> {
        match (self, part) {
            (BlockKind::Paragraph(paragraph), Part::Body) => Some(&paragraph.text),
            (BlockKind::Heading(heading), Part::Body) => Some(&heading.text),
            (BlockKind::ListItem(item), Part::Body) => Some(&item.text),
            (BlockKind::Theorem(theorem), Part::Body) => Some(&theorem.text),
            (BlockKind::Quote(quote), Part::Body) => Some(&quote.text),
            (BlockKind::Styled(styled), Part::Body) => Some(&styled.text),
            (BlockKind::Code(code), Part::Caption) => Some(&code.caption),
            (BlockKind::Figure(figure), Part::Caption) => Some(&figure.caption),
            (BlockKind::Figure(figure), Part::Picture(number)) => figure.pictures.get(*number).map(|p| &p.caption),
            (BlockKind::Table(table), Part::Caption) => Some(&table.caption),
            (BlockKind::Table(table), Part::Cell { row, column }) => table.cell(*row, *column),
            (_, Part::Note { of, at }) => match &self.text(of)?.at(*at)?.kind {
                decker_text::InlineKind::Note(note) => Some(&note.content),
                _ => None,
            },
            _ => None,
        }
    }

    /// The text of a part, lent for changing.
    pub fn text_mut(&mut self, part: &Part) -> Option<&mut Text> {
        match (self, part) {
            (BlockKind::Paragraph(paragraph), Part::Body) => Some(&mut paragraph.text),
            (BlockKind::Heading(heading), Part::Body) => Some(&mut heading.text),
            (BlockKind::ListItem(item), Part::Body) => Some(&mut item.text),
            (BlockKind::Theorem(theorem), Part::Body) => Some(&mut theorem.text),
            (BlockKind::Quote(quote), Part::Body) => Some(&mut quote.text),
            (BlockKind::Styled(styled), Part::Body) => Some(&mut styled.text),
            (BlockKind::Code(code), Part::Caption) => Some(&mut code.caption),
            (BlockKind::Figure(figure), Part::Caption) => Some(&mut figure.caption),
            (BlockKind::Figure(figure), Part::Picture(number)) => {
                figure.pictures.get_mut(*number).map(|picture| &mut picture.caption)
            }
            (BlockKind::Table(table), Part::Caption) => Some(&mut table.caption),
            (BlockKind::Table(table), Part::Cell { row, column }) => table.cell_mut(*row, *column),
            (kind, Part::Note { of, at }) => match kind.text_mut(of)?.atom_at_mut(*at)? {
                decker_text::InlineKind::Note(note) => Some(&mut note.content),
                _ => None,
            },
            _ => None,
        }
    }

    /// The parts the block has, in reading order. Notes are not listed: they are reached
    /// through the text their mark stands in. A picture alone in its figure has no caption
    /// of its own beside the figure's, unless a file gave it one: typing never goes there.
    pub fn parts(&self) -> Vec<Part> {
        match self {
            BlockKind::Paragraph(_) | BlockKind::Heading(_) | BlockKind::ListItem(_) => vec![Part::Body],
            BlockKind::Theorem(_) | BlockKind::Quote(_) | BlockKind::Styled(_) => vec![Part::Body],
            BlockKind::Code(_) => vec![Part::Caption],
            BlockKind::Figure(figure) => {
                let alone = figure.pictures.len() == 1;
                let captioned = figure.pictures.iter().enumerate().filter(|(_, one)| !alone || !one.caption.is_empty());
                let mut parts: Vec<Part> = captioned.map(|(rank, _)| Part::Picture(rank)).collect();
                parts.push(Part::Caption);
                parts
            }
            BlockKind::Table(table) => {
                let mut parts = Vec::new();
                for row in 0..table.rows.len() {
                    parts.extend((0..table.columns.len()).map(|column| Part::Cell { row, column }));
                }
                parts.push(Part::Caption);
                parts
            }
            BlockKind::Equation(_) | BlockKind::Answer(_) => Vec::new(),
            BlockKind::PageBreak | BlockKind::Listing(_) | BlockKind::Raw(_) => Vec::new(),
        }
    }
}

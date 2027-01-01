//! What stays on one page: a question and the space for its answer, a heading and the figure under its first words.
//!
//! A question that holds its space (an item of a list, an exercise) is put whole in `decker.keep`, which is not cut.
//! What is only beside it, a paragraph under a heading, is put in `decker.with-next`, which goes to the next page with
//! what follows. So is a sentence that ends with a colon, before the list or the equation it introduces. A heading does
//! so by itself.

use std::ops::Range;

use decker_doc::{leads_to_answer, letter_part, AnswerForm, AnswerSpace, Block, BlockKind, Part, SIGNATURE};
use decker_layout::ResolvedLayout;
use decker_text::Text;

use super::inline::wrap;
use super::{Writer, BLOCK_LABEL};
use crate::source::{Call, Content, Value};

/// How many blocks stay with what follows them. With more, half a page could be left white.
const MOST: usize = 3;
/// The letters of the longest paragraph that goes to the next page with what it introduces, about six lines. Of a
/// longer one, Typst leaves at least two lines at the foot of the page, and the white would be larger.
const LONGEST: usize = 500;
/// The points in a centimeter.
const CENTIMETER: f64 = 72.0 / 2.54;

/// Whether some of these blocks, which are inside another, is the space for the answer to that one. A space deeper in
/// is that of another question.
pub(super) fn holds_space(inside: &[Block]) -> bool {
    let lowest = inside.iter().map(|block| block.attrs.depth()).min();
    inside.iter().any(|block| Some(block.attrs.depth()) == lowest && block.kind.answer().is_some())
}

/// Whether the block at the ranks `at`, with what it holds, stays with the one after it.
pub(super) fn stays_with_next(blocks: &[Block], at: Range<usize>, layout: &ResolvedLayout) -> bool {
    let block = &blocks[at.start];
    // A heading does by itself; a solution is after the space it is beside.
    let is_text = !matches!(block.kind, BlockKind::Heading(_) | BlockKind::Answer(_) | BlockKind::PageBreak);
    if !is_text || !block.readers().are_all() {
        return false;
    }
    // The last words of a letter stay with the name under them.
    let is_signed =
        || layout.page.letter && blocks.get(at.end).is_some_and(|next| letter_part(next) == Some(SIGNATURE));
    leads_to_answer(&blocks[at.end..])
        || is_signed()
        || introduces(block, blocks.get(at.end))
        || layout.headings.keep_figure && is_before_figure(blocks, at)
}

/// Whether a block is a paragraph that ends with a colon, and the one after it is what it introduces: a list, an
/// equation, a table.
fn introduces(block: &Block, next: Option<&Block>) -> bool {
    use BlockKind::{Code, Equation, Figure, ListItem, Quote, Styled, Table, Theorem};
    let BlockKind::Paragraph(paragraph) = &block.kind else { return false };
    let is_introduced = next.is_some_and(|next| {
        matches!(
            next.kind,
            Code(_) | Equation(_) | Figure(_) | ListItem(_) | Quote(_) | Styled(_) | Table(_) | Theorem(_)
        )
    });
    is_introduced && paragraph.text.len() <= LONGEST && paragraph.text.to_plain().trim_end().ends_with([':', '：'])
}

/// Whether a block is between a heading and the figure or the table that comes soon after it.
fn is_before_figure(blocks: &[Block], at: Range<usize>) -> bool {
    let is_text = |block: &&Block| matches!(block.kind, BlockKind::Paragraph(_) | BlockKind::Equation(_));
    let between = blocks[..at.start].iter().rev().take_while(is_text).count();
    let heading = blocks[..at.start - between].last().is_some_and(|one| matches!(one.kind, BlockKind::Heading(_)));
    let left = blocks[at.start..].iter().take_while(is_text).count();
    let after = blocks.get(at.start + left).map(|one| &one.kind);
    heading && between + left <= MOST && matches!(after, Some(BlockKind::Figure(_) | BlockKind::Table(_)))
}

impl Writer<'_> {
    /// The height of the text of a page, in points.
    fn page_room(&self) -> f64 {
        let page = &self.layout.page;
        page.height - page.top - page.bottom
    }

    /// A question that holds the space for its answer, kept on one page.
    pub(super) fn kept(&self, question: Content) -> Content {
        wrap(Call::new("decker.keep").arg(Value::Pt(self.page_room())), question)
    }

    /// Whether an answer space comes just after the empty first line of its question, as in a booklet.
    fn is_beside_number(&self, block: &Block) -> bool {
        // The depth of `block` is that among the blocks written with it.
        let blocks = self.document.blocks();
        let Some(rank) = self.document.index_of(block.id).filter(|rank| *rank > 0) else { return false };
        let question = &blocks[rank - 1];
        let is_inside = question.attrs.depth() < blocks[rank].attrs.depth();
        is_inside && question.kind.text(&Part::Body).is_some_and(Text::is_empty)
    }

    /// The call that draws the space for an answer.
    pub(super) fn answer(&self, block: &Block, answer: &AnswerSpace) -> Call {
        let form = match answer.form {
            AnswerForm::Lines => "lines",
            AnswerForm::Blank => "blank",
            AnswerForm::Box => "box",
            AnswerForm::Squares => "squares",
            AnswerForm::None => "none",
        };
        let mut call = Call::new("decker.answer-space").arg(form);
        // What is drawn does not say which block it is.
        call = call.named("name", Value::Label(format!("{BLOCK_LABEL}{}", block.id.0)));
        if answer.height() * CENTIMETER > self.page_room() {
            call = call.named("long", true);
        }
        if answer.height() > 0.0 {
            call = call.named("height", Value::Pt(answer.height() * CENTIMETER));
        }
        if answer.rows() > 0 {
            #[allow(clippy::cast_precision_loss)]
            let rows = answer.rows() as f64;
            let pitch = answer.height() / rows * CENTIMETER;
            call = call.named("rows", i64::try_from(answer.rows()).unwrap_or(0)).named("pitch", Value::Pt(pitch));
        }
        match answer.points_said(&self.language) {
            Some(points) if self.is_beside_number(block) => call.named("points", points.as_str()).named("beside", true),
            Some(points) => call.named("points", points.as_str()),
            None => call,
        }
    }
}

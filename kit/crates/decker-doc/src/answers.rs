//! Answer spaces: where the students write, under a question of an exam or in a booklet of its own.
//!
//! A question says once what space it gets: `::: {.answer lines="6"}`. An [`Edition`](crate::Edition) then says what
//! becomes of all of them ([`Answers`]): they are printed under the questions, in a booklet beside them
//! (`booklet.rs`), or nowhere.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::block::{Block, BlockId, BlockKind};
use crate::document::Document;

/// The space left for an answer: `::: {.answer lines="6" points="2"}`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct AnswerSpace {
    /// What is drawn there.
    pub form: AnswerForm,
    /// How many lines it has when it is ruled, else its height in centimeters.
    pub size: f64,
    /// The points of the question, which are printed whatever the space; `None` when it says none.
    #[serde(default)]
    pub points: Option<f64>,
}

/// What an answer space looks like.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum AnswerForm {
    /// Ruled lines.
    #[default]
    Lines,
    /// Nothing but white paper.
    Blank,
    /// An empty frame.
    Box,
    /// Squared paper.
    Squares,
    /// No space: the question is answered elsewhere, on a drawing for example.
    None,
}

/// What an edition does with the answer spaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Answers {
    /// Each is under its question: one booklet for all.
    #[default]
    Space,
    /// Only they are printed, each with the number and the points of its question.
    Booklet,
    /// None is printed: the students answer in another booklet.
    None,
}

impl AnswerForm {
    /// All of them, in the order a list offers them.
    pub const ALL: [AnswerForm; 5] =
        [AnswerForm::Lines, AnswerForm::Blank, AnswerForm::Box, AnswerForm::Squares, AnswerForm::None];

    /// The size of a new space of this form.
    pub fn usual_size(self) -> f64 {
        match self {
            AnswerForm::Lines => 6.0,
            AnswerForm::None => 0.0,
            _ => 5.0,
        }
    }
}

impl Default for AnswerSpace {
    /// Six ruled lines.
    fn default() -> AnswerSpace {
        AnswerSpace { form: AnswerForm::Lines, size: AnswerForm::Lines.usual_size(), points: None }
    }
}

impl AnswerSpace {
    /// How far apart the ruled lines are, in centimeters.
    pub const LINE: f64 = 0.8;
    /// The side of a square of squared paper, in centimeters.
    pub const SQUARE: f64 = 0.5;
    /// The most lines a space has, and the most centimeters: no page is longer.
    pub const LONGEST: f64 = 100.0;

    /// Its height in centimeters, 0 for no space. Squared paper has whole squares.
    ///
    /// ```
    /// use decker_doc::{AnswerForm, AnswerSpace};
    ///
    /// assert_eq!(AnswerSpace::default().height(), 6.0 * AnswerSpace::LINE);
    /// let squares = AnswerSpace { form: AnswerForm::Squares, size: 4.8, points: None };
    /// assert_eq!(squares.height(), 5.0);
    /// ```
    pub fn height(&self) -> f64 {
        let size = self.size.clamp(0.0, Self::LONGEST);
        match self.form {
            AnswerForm::None => 0.0,
            AnswerForm::Lines => size.round() * Self::LINE,
            AnswerForm::Squares => (size / Self::SQUARE).round() * Self::SQUARE,
            AnswerForm::Blank | AnswerForm::Box => size,
        }
    }

    /// How many lines or rows of squares it has; 0 for the other forms.
    pub fn rows(&self) -> usize {
        let pitch = match self.form {
            AnswerForm::Lines => Self::LINE,
            AnswerForm::Squares => Self::SQUARE,
            _ => return 0,
        };
        // `height` is between 0 and a few hundred pitches.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let rows = (self.height() / pitch).round() as usize;
        rows
    }

    /// Its points as they are printed, `(2 points)`; `None` when it has none.
    pub fn points_said(&self, language: &str) -> Option<String> {
        let points = self.points?;
        let comma = decker_text::language::has_decimal_comma(language);
        Some(format!("({})", decker_layout::words(language).count_of_points(points, comma)))
    }
}

impl BlockKind {
    /// The answer space it is, when it is one.
    pub fn answer(&self) -> Option<&AnswerSpace> {
        match self {
            BlockKind::Answer(answer) => Some(answer),
            _ => None,
        }
    }
}

/// The answer spaces whose question has its solution among these blocks, just before or after: the solution takes the
/// place. Other blocks with tags may be between them, marking advice for example.
pub(crate) fn answered(blocks: &[Block]) -> BTreeSet<BlockId> {
    let beside = |at: usize, others: &mut dyn Iterator<Item = &Block>| {
        let depth = blocks[at].attrs.depth();
        let level = others.take_while(|other| other.attrs.depth() >= depth).filter(|one| one.attrs.depth() == depth);
        level.map_while(|one| one.tags().next().map(|_| one)).any(|one| one.kind.is_solution())
    };
    let spaces = blocks.iter().enumerate().filter(|(_, block)| block.kind.answer().is_some());
    let answered = spaces
        .filter(|(at, _)| beside(*at, &mut blocks[at + 1..].iter()) || beside(*at, &mut blocks[..*at].iter().rev()));
    answered.map(|(_, block)| block.id).collect()
}

/// Whether the space for an answer comes among the next few of these blocks, with no heading or solution before it: what
/// precedes them is of the question.
pub fn leads_to_answer(blocks: &[Block]) -> bool {
    /// How far to look: with more, half a page could be left white to keep them together.
    const NEAR: usize = 3;
    let ends = |block: &&Block| {
        matches!(block.kind, BlockKind::Heading(_) | BlockKind::PageBreak | BlockKind::Listing(_))
            || block.tags().next().is_some()
    };
    blocks.iter().take(NEAR).take_while(|block| !ends(block)).any(|block| block.kind.answer().is_some())
}

impl Document {
    /// Whether it has an answer space.
    pub fn has_answers(&self) -> bool {
        self.blocks().iter().any(|block| block.kind.answer().is_some())
    }

    /// Takes the space out of these answer spaces. Their points stay; one without points goes.
    pub(crate) fn close_answers(&mut self, closed: &BTreeSet<BlockId>) {
        for block in self.blocks_mut().iter_mut().filter(|block| closed.contains(&block.id)) {
            if let BlockKind::Answer(answer) = &mut block.kind {
                answer.form = AnswerForm::None;
            }
        }
        self.keep_blocks(|block| {
            let is_empty = block.kind.answer().is_some_and(|one| one.form == AnswerForm::None && one.points.is_none());
            !is_empty
        });
    }
}

//! The questions of a document, which can be a bank: an ordinary document whose questions are picked for an exam.
//!
//! A question is a numbered item of an outermost list, or an exercise or a problem, with all it holds: its parts, its
//! solution, its answer space. The exam gets a copy of its own ([`Document::with_questions`]).

use std::collections::BTreeMap;
use std::ops::Range;

use decker_text::InlineKind;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::block::{Block, BlockId, BlockKind};
use crate::diff::{each_inline, each_text, without_comments};
use crate::document::Document;
use crate::edition::{hidden_from, Edition};
use crate::format::ItemNumbers;
use crate::numbers::numbers;
use crate::points::points_among;

/// A question, as somebody who picks some reads it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Question {
    /// Its rank in the document, from 0: how it is asked for.
    pub rank: usize,
    /// Its first words, or the name it has in brackets.
    pub text: String,
    /// The heading it is under; empty for none.
    pub section: String,
    /// The points of its answer spaces, added up; `None` when none says points.
    pub points: Option<f64>,
    /// Its tags, which say what it is in a bank: a subject, a difficulty.
    pub tags: Vec<String>,
    /// The named values it uses.
    pub values: Vec<String>,
    /// Whether it has a solution.
    pub has_solution: bool,
}

/// A question of an open document, with what each of its editions prints of it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct PaperQuestion {
    /// Its first block.
    pub block: BlockId,
    /// Its number as it is printed: `3` in a list, `Exercise 2` for an exercise.
    pub number: String,
    /// The question.
    pub question: Question,
    /// The editions that print it, in their order.
    pub printed: Vec<PrintedQuestion>,
}

/// What an edition prints of a question.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct PrintedQuestion {
    /// The edition, by its id.
    pub edition: String,
    /// The points it prints, added up; `None` when it prints none.
    pub points: Option<f64>,
    /// Whether it prints a solution.
    pub has_solution: bool,
}

/// How many letters of a question are listed.
const LETTERS: usize = 160;

/// The level of an item of a numbered list outside any other block; `None` for any other block.
fn numbered_level(block: &Block) -> Option<u8> {
    match &block.kind {
        BlockKind::ListItem(item) if item.ordered && block.attrs.depth() == 0 => Some(item.level),
        _ => None,
    }
}

/// Whether an exercise or a problem starts at a block.
pub(crate) fn is_exercise(block: &Block) -> bool {
    let is_one = |kind: &str| matches!(kind, "exercise" | "problem");
    matches!(&block.kind, BlockKind::Theorem(theorem) if block.attrs.depth() == 0 && is_one(&theorem.kind))
}

/// Whether a question starts at a block.
pub(crate) fn is_question(block: &Block) -> bool {
    is_exercise(block) || numbered_level(block) == Some(0)
}

/// Where the question or the block that holds the one at `at` ends: the rank after its last block.
pub(crate) fn end_from(blocks: &[Block], at: usize) -> usize {
    let is_inside = |block: &Block| match &block.kind {
        BlockKind::ListItem(item) => block.attrs.depth() > 0 || item.level > 0,
        _ => block.attrs.depth() > 0,
    };
    blocks[at + 1..].iter().position(|block| !is_inside(block)).map_or(blocks.len(), |count| at + 1 + count)
}

impl Document {
    /// Where each question is: the ranks of its blocks.
    fn question_places(&self) -> Vec<Range<usize>> {
        let blocks = self.blocks();
        let starts = (0..blocks.len()).filter(|at| is_question(&blocks[*at]) && !blocks[*at].is_struck());
        starts.map(|at| at..end_from(blocks, at)).collect()
    }

    /// The blocks of each question, in order: a numbered item of an outermost list, an exercise or a problem, with all
    /// it holds.
    pub fn question_blocks(&self) -> Vec<&[Block]> {
        self.question_places().into_iter().map(|place| &self.blocks()[place]).collect()
    }

    /// The questions, in order.
    ///
    /// ```
    /// use decker_doc::format::read;
    ///
    /// let text = "# Pumps\n\n1.  How fast, for $val.Q$?\n\n    ::: {.answer lines=\"4\" points=\"2\"}\n    :::\n\n\
    ///             ::: {.exercise only=\"hard\"}\nWhat power?\n:::\n";
    /// let questions = read(text, &Default::default())?.questions();
    /// assert_eq!((questions[0].text.as_str(), questions[0].points), ("How fast, for val.Q?", Some(2.0)));
    /// assert_eq!((questions[1].section.as_str(), questions[1].tags.join(" ").as_str()), ("Pumps", "hard"));
    /// # Ok::<(), decker_doc::format::FormatError>(())
    /// ```
    pub fn questions(&self) -> Vec<Question> {
        let blocks = self.blocks();
        let heading = |before: usize| {
            blocks[..before].iter().rev().find_map(|block| match &block.kind {
                BlockKind::Heading(heading) => Some(heading.text.to_words()),
                _ => None,
            })
        };
        let places = self.question_places().into_iter().enumerate();
        let question = |(rank, place): (usize, Range<usize>)| {
            let own = &blocks[place.clone()];
            let points: Vec<f64> = own.iter().filter_map(|block| block.kind.answer()?.points).collect();
            let mut values: Vec<String> = self.excerpt(own).value_uses().into_iter().map(|(name, _)| name).collect();
            values.sort();
            values.dedup();
            Question {
                rank,
                text: first_words(own),
                section: heading(place.start).unwrap_or_default(),
                points: (!points.is_empty()).then(|| points.iter().sum()),
                tags: own[0].readers().tags().map(String::from).collect(),
                values,
                has_solution: own.iter().any(|block| block.kind.is_solution()),
            }
        };
        places.map(question).collect()
    }

    /// The questions with their numbers (one with tags is counted apart, `B1`), and what each of these editions prints
    /// of them.
    ///
    /// ```
    /// use decker_doc::{format::read, Edition};
    ///
    /// let text = "1.  One?\n\n    ::: {.answer points=\"2\"}\n    :::\n\n    ::: {.solution}\n    Yes.\n    :::\n\n\
    ///             2.  Two?\n\n::: {.exercise only=\"bonus\"}\nThree?\n:::\n";
    /// let document = read(text, &Default::default())?;
    /// let found = document.paper_questions(&[Edition::built_in("paper", [""; 0]), Edition::built_in("key", ["solution"])]);
    /// assert_eq!(found.iter().map(|one| one.number.as_str()).collect::<Vec<_>>(), ["1", "2", "Exercise B1"]);
    /// assert_eq!(found[0].printed.iter().map(|one| one.has_solution).collect::<Vec<_>>(), [false, true]);
    /// assert_eq!((found[0].printed[0].points, found[2].printed.len()), (Some(2.0), 0));
    /// # Ok::<(), decker_doc::format::FormatError>(())
    /// ```
    pub fn paper_questions(&self, editions: &[Edition]) -> Vec<PaperQuestion> {
        let blocks = self.blocks();
        let numbers = numbers(self, &decker_layout::resolve(&self.layout, &self.meta.language));
        let mut items = ItemNumbers::default();
        let outer = blocks.iter().filter(|block| block.attrs.depth() == 0);
        let items: BTreeMap<BlockId, u32> = outer.map(|block| (block.id, items.next(&block.kind))).collect();
        let hidden: Vec<_> = editions.iter().map(|edition| hidden_from(blocks, &edition.shows)).collect();
        let printed = |own: &[Block]| {
            let shown = editions.iter().zip(&hidden).filter(|(_, hidden)| !hidden.contains_key(&own[0].id));
            let of = |(edition, hidden): (&Edition, &BTreeMap<BlockId, _>)| PrintedQuestion {
                edition: edition.id.clone(),
                points: points_among(own, &edition.shows),
                has_solution: own.iter().any(|block| block.kind.is_solution() && !hidden.contains_key(&block.id)),
            };
            shown.map(of).collect()
        };
        let number = |block: &Block| match numbers.blocks.get(&block.id) {
            Some(number) => format!("{} {}", number.word, number.text),
            None => items.get(&block.id).map(u32::to_string).unwrap_or_default(),
        };
        let found = self.question_blocks().into_iter().zip(self.questions());
        found
            .map(|(own, question)| PaperQuestion {
                block: own[0].id,
                number: number(&own[0]),
                question,
                printed: printed(own),
            })
            .collect()
    }

    /// The whole text as another document takes it in: with neither comments nor changes to decide, each part shown
    /// only by the editions that have one of the tags `only` (no tag: by all, as here). Its empty paragraphs are left.
    ///
    /// ```
    /// use decker_doc::format::read;
    ///
    /// let page = read("Name\n\n::: {only=\"b\"}\nSeat\n:::\n", &Default::default())?.to_take_in(&["cover".into()]);
    /// let tags: Vec<_> = page.blocks().iter().map(|block| block.readers().tags().collect::<Vec<_>>().join(" ")).collect();
    /// assert_eq!(tags, ["cover", "cover b"]);
    /// # Ok::<(), decker_doc::format::FormatError>(())
    /// ```
    #[must_use]
    pub fn to_take_in(&self, only: &[String]) -> Document {
        // A document starts with an empty paragraph, which is often still there.
        let is_empty = |block: &Block| matches!(&block.kind, BlockKind::Paragraph(one) if one.text.is_empty());
        let mut document = self.excerpt(&[]);
        for block in self.blocks().iter().filter(|block| !block.is_struck() && !is_empty(block)) {
            let (mut attrs, mut kind) = (block.attrs.clone(), block.kind.clone());
            attrs.revision = None;
            if !only.is_empty() {
                attrs.put_in(only);
            }
            each_text(&mut kind, |_, text| *text = without_comments(&std::mem::take(text).accepted()));
            document.insert(document.blocks().len(), attrs, kind);
        }
        document
    }

    /// A document with copies of these questions alone, in the order they are asked for. They have neither comments nor
    /// changes to decide. Their own tags are left behind: in a bank they say what a question is, in an exam they would
    /// say which editions print it.
    #[must_use]
    pub fn with_questions(&self, ranks: &[usize]) -> Document {
        let places = self.question_places();
        let mut document = self.excerpt(&[]);
        for place in ranks.iter().filter_map(|rank| places.get(*rank)) {
            for (at, block) in self.blocks()[place.clone()].iter().enumerate().filter(|(_, block)| !block.is_struck()) {
                let (mut attrs, mut kind) = (block.attrs.clone(), block.kind.clone());
                attrs.revision = None;
                if at == 0 {
                    (attrs.only, attrs.around) = (Vec::new(), Vec::new());
                }
                if let BlockKind::ListItem(item) = &mut kind {
                    item.start = None;
                }
                each_text(&mut kind, |_, text| *text = without_comments(&std::mem::take(text).accepted()));
                document.insert(document.blocks().len(), attrs, kind);
            }
        }
        document
    }

    /// The last block of what the block `id` is in, at the top of the document: a question, a list, a theorem. What is
    /// put after it is inside nothing.
    pub fn last_beside(&self, id: BlockId) -> Option<BlockId> {
        let at = self.index_of(id)?;
        self.blocks().get(end_from(self.blocks(), at) - 1).map(|block| block.id)
    }

    /// Gives labels other names, where they are and where something refers to them.
    pub fn rename_labels(&mut self, names: &BTreeMap<String, String>) {
        let new = |label: &mut String| {
            if let Some(to) = names.get(label.as_str()) {
                label.clone_from(to);
            }
        };
        self.each_attrs(|attrs| attrs.label.iter_mut().for_each(new));
        for kind in self.kinds_mut() {
            if let BlockKind::Figure(figure) = kind {
                figure.pictures.iter_mut().filter_map(|picture| picture.label.as_mut()).for_each(new);
            }
        }
        each_inline(self, &mut |inline| {
            if let InlineKind::Reference(reference) = &mut inline.kind {
                reference.labels_mut().for_each(new);
            }
        });
    }
}

/// What a question is listed by: its name, else its first words.
fn first_words(blocks: &[Block]) -> String {
    if let Some(BlockKind::Theorem(theorem)) = blocks.first().map(|block| &block.kind) {
        if !theorem.name.trim().is_empty() {
            return theorem.name.trim().to_string();
        }
    }
    let mut texts =
        blocks.iter().filter_map(|block| block.kind.text(&crate::block::Part::Body)).map(|text| text.to_words());
    let words = texts.find(|text| !text.is_empty()).unwrap_or_default();
    match words.char_indices().nth(LETTERS) {
        Some((end, _)) => format!("{}…", words[..end].trim_end()),
        None => words,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::{read, write};

    #[test]
    fn a_question_comes_with_all_it_holds_and_without_its_own_tags() {
        let text = "Read this first.\n\n1.  One.\n\n    ::: {.solution}\n    So.\n    :::\n\n    1.  Part.\n\n2.  Two.\n\n\
                    ::: {.exercise #exr:a only=\"easy\"}\nThree, see @exr:a.\n\n::: {only=\"marking\"}\nGive one point.\n:::\n:::\n\nEnd.\n";
        let bank = read(text, &Default::default()).expect("a document");
        assert_eq!(bank.questions().len(), 3);
        let mut picked = bank.with_questions(&[2, 0]);
        picked.rename_labels(&BTreeMap::from([("exr:a".to_string(), "exr:b".to_string())]));
        let written = write(&picked).expect("written");
        assert_eq!(
            written,
            "::: {#exr:b .exercise}\nThree, see @exr:b.\n\n::: {only=\"marking\"}\nGive one point.\n:::\n:::\n\n\
             1. One.\n\n    ::: {.solution}\n    So.\n    :::\n\n    1. Part.\n"
        );
    }
}

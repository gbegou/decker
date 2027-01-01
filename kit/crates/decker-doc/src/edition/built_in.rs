//! The editions nobody has to make, and the one that is used when nobody chooses.
//!
//! | | Without a choice | Also there |
//! |---|---|---|
//! | A document | the first of its own; without any, the one that shows no tag | the questions, the answer booklet, everything |
//! | A presentation | the **talk** for an audience, the **handout** for a reader | the other of the two, everything |
//!
//! None of these has a name here: the window has the words for their ids (`edition.*` in its table of words), and the
//! command line says the ids.

use crate::answers::Answers;
use crate::block::Block;
use crate::document::Document;

use super::{tags_of, Edition, ExamPart};

/// The edition that shows every tag. Each document and each presentation has it.
pub const EVERYTHING: &str = "all";
/// The edition of a presentation for its audience, and the tag it shows.
pub const TALK: &str = "talk";
/// The edition of a presentation for whoever reads it, and the tag it shows.
pub const HANDOUT: &str = "handout";
/// The edition with the answer spaces alone, which a document with some has.
const BOOKLET: &str = "booklet";
/// The edition without the answer spaces, which such a document has when it has no editions of its own.
const QUESTIONS: &str = "questions";

/// Who a file of a presentation is for, which says the edition it is without a choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Audience {
    /// People who watch: decker Talk, present mode, the PDF of clicks, PowerPoint, the notes of the speaker.
    Watches,
    /// People who read: the PDF of one page a slide, on a screen or on paper, the pictures, the Typst project.
    Reads,
}

/// The id of the edition of a presentation that is used when nobody chooses. That of a document is the first of
/// [`Document::editions`].
pub fn usual_of_slides(audience: Audience) -> &'static str {
    match audience {
        Audience::Watches => TALK,
        Audience::Reads => HANDOUT,
    }
}

/// The editions that "all editions" means, among those a person can choose: each of them, but the one that shows
/// everything only when nobody made any. Someone who made editions said with them what each reader gets, and nobody was
/// meant to get the drafts and the tags of all the others at once. The window ticks the same ones by itself
/// (`toHandOut` in `editions.svelte.ts`).
pub fn to_hand_out(editions: &[Edition]) -> Vec<&Edition> {
    let is_offered = |edition: &&Edition| ["", QUESTIONS, BOOKLET, EVERYTHING].contains(&edition.id.as_str());
    let has_own = editions.iter().any(|edition| !is_offered(&edition));
    editions.iter().filter(|edition| !has_own || edition.id != EVERYTHING).collect()
}

impl Document {
    /// The editions a person can choose: those of the document, the one used by itself first, then the one that shows
    /// everything. Empty when nothing has a tag and there are no editions.
    pub fn editions(&self) -> Vec<Edition> {
        self.editions_among(self.blocks())
    }

    /// The same when `blocks` are those of the whole document, of which this is a chapter.
    pub fn editions_among<'a>(&self, blocks: impl IntoIterator<Item = &'a Block>) -> Vec<Edition> {
        let blocks: Vec<&Block> = blocks.into_iter().collect();
        let mut shows = tags_of(blocks.iter().copied());
        let has_answers = blocks.iter().any(|block| block.kind.answer().is_some());
        let of_exam = |id: &str, answers| Edition {
            id: id.into(),
            exam: ExamPart { answers, ..ExamPart::default() },
            ..Edition::default()
        };
        let mut offered = self.meta.editions.clone();
        if offered.is_empty() {
            if shows.is_empty() && !has_answers {
                return offered;
            }
            offered.push(Edition::default());
            offered.extend(has_answers.then(|| of_exam(QUESTIONS, Answers::None)));
        }
        let is_booklet = |edition: &Edition| edition.exam.answers == Answers::Booklet || edition.id == BOOKLET;
        if has_answers && !offered.iter().any(is_booklet) {
            offered.push(of_exam(BOOKLET, Answers::Booklet));
        }
        shows.extend(offered.iter().flat_map(|edition| edition.shows.clone()));
        if offered.iter().all(|edition| edition.id != EVERYTHING) {
            offered.push(Edition::built_in(EVERYTHING, shows));
        }
        offered
    }
}

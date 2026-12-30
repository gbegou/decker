//! Editions: the copies made from one document, such as a paper and its key, or a report for the client and one for
//! the company.
//!
//! A block can carry **tags**, words of the author's own: `::: {only="internal"}`. An [`Edition`] says which tags it
//! shows. A block without tags is in every edition; one with tags is in those that show one of them. A solution,
//! `::: {.solution}`, has the tag `solution` by what it is.
//!
//! What an edition does not show is not written at all, in any format: the exports start from
//! [`Document::as_printed`], which has none of it, nor any sign that there was more. The window always shows all, since
//! that is where it is written. The first edition is the one used when nobody chooses; without editions, all that has a
//! tag is left out.
//!
//! What a tag numbers is counted apart, with a letter ([`ApartParts`]): the solutions have S1, S2…, and what is only
//! for the teacher T1, T2…. The editions then number everything else alike. A tag can be counted with the rest instead
//! ([`TagSettings::with_the_rest`]).

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use decker_layout::unread::Unread;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::answers::{answered, AnswerForm, Answers};
use crate::block::{Block, BlockId, BlockKind, Part, Theorem};
use crate::document::Document;
use crate::meta::Metadata;

/// The name of the edition that shows every tag, which each document has without saying so.
pub const EVERYTHING: &str = "all";
/// The edition with the answer spaces alone, which a document with some has without saying so.
const BOOKLET: &str = "booklet";
/// The edition without the answer spaces, which such a document has when it has no editions of its own.
const QUESTIONS: &str = "questions";
/// The edition of a document that is itself what one edition shows: the reader is not told which one.
const PRINTED: &str = "printed";
/// The letter before the numbers of the solutions.
const SOLUTION_LETTER: &str = "S";

/// One of the copies made from a document: `[editions.key]` in the file.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Edition {
    /// What it is called in the file and on the command line: `key`.
    pub id: String,
    /// What people read: "Key"; empty to read the id.
    #[serde(default)]
    pub name: String,
    /// The tags it shows. What has other tags only is left out.
    #[serde(default)]
    pub shows: Vec<String>,
    /// The file of the folder whose named values it prints, `values-B.toml`; empty for `values.toml`.
    #[serde(default)]
    pub values: String,
    /// What it does with the answer spaces.
    #[serde(default)]
    pub answers: Answers,
    /// Whether an answer booklet has the words of the questions too.
    #[serde(default)]
    pub question_text: bool,
    /// The fields decker does not know: see [`decker_layout::unread`].
    #[serde(default, skip_serializing_if = "Unread::is_empty")]
    #[ts(as = "Option<Unread>", optional)]
    pub unread: Unread,
}

impl Edition {
    /// What people read.
    pub fn title(&self) -> &str {
        if self.name.trim().is_empty() {
            &self.id
        } else {
            &self.name
        }
    }
}

/// How what has a tag is numbered: `[tags.teacher]` in the file. A tag needs none of this to be used.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct TagSettings {
    /// The tag.
    pub tag: String,
    /// The letter before its numbers; empty for the first letter of the tag. Two tags with one letter are counted
    /// together.
    #[serde(default)]
    pub letter: String,
    /// Whether it is counted with the rest: the numbers after it are then others in an edition without it.
    #[serde(default)]
    pub with_the_rest: bool,
    /// The fields decker does not know: see [`decker_layout::unread`].
    #[serde(default, skip_serializing_if = "Unread::is_empty")]
    #[ts(as = "Option<Unread>", optional)]
    pub unread: Unread,
}

/// The letter before the numbers of what has a tag; `None` when it is counted with the rest.
fn letter(tag: &str, settings: &[TagSettings]) -> Option<String> {
    let own = settings.iter().find(|one| one.tag == tag);
    if own.is_some_and(|own| own.with_the_rest) {
        return None;
    }
    let chosen = own.map(|own| own.letter.trim()).filter(|letter| !letter.is_empty());
    let first = || tag.chars().find(|sign| sign.is_alphabetic()).map(|sign| sign.to_uppercase().to_string());
    Some(chosen.map(String::from).or_else(first).unwrap_or_else(|| "X".to_string()))
}

/// Says of each block whether what it numbers is counted apart, while the blocks are read one after the other.
#[derive(Debug, Clone, Default)]
pub struct ApartParts {
    /// How the tags are numbered.
    settings: Vec<TagSettings>,
    /// How deep the block being read that is counted apart is, and its letter; `None` outside one.
    open: Option<(u8, String)>,
}

impl ApartParts {
    /// For the blocks of a document with this title block.
    pub fn of(meta: &Metadata) -> ApartParts {
        ApartParts { settings: meta.tags.clone(), open: None }
    }

    /// The letter before the numbers of the next block, when it is a solution or has a tag, or is in such a block.
    pub fn next(&mut self, block: &Block) -> Option<&str> {
        let depth = block.attrs.depth();
        if self.open.as_ref().is_none_or(|(open, _)| depth <= *open) {
            self.open = self.starts(block).map(|letter| (depth, letter));
        }
        self.open.as_ref().map(|(_, letter)| letter.as_str())
    }

    /// The letter of a block by what it is itself. Of several tags, the first counts.
    fn starts(&self, block: &Block) -> Option<String> {
        if block.kind.is_solution() {
            return Some(SOLUTION_LETTER.to_string());
        }
        letter(block.attrs.only.first()?, &self.settings)
    }
}

/// The blocks among these that an edition that shows the tags `shows` leaves out, with all they hold.
///
/// ```
/// use decker_doc::{format::read, left_out};
///
/// let text = "1. Question.\n\n    ::: {.solution}\n    One.\n\n    Two.\n    :::\n\n    More.\n";
/// let document = read(text, &Default::default())?;
/// assert_eq!(left_out(document.blocks(), &[]).len(), 2);
/// assert_eq!(left_out(document.blocks(), &["solution".into()]).len(), 0);
/// # Ok::<(), decker_doc::format::FormatError>(())
/// ```
pub fn left_out<'a>(blocks: impl IntoIterator<Item = &'a Block>, shows: &[String]) -> BTreeSet<BlockId> {
    let is_shown = |tag: &str| shows.iter().any(|shown| shown == tag);
    let mut open: Option<u8> = None;
    let is_out = |block: &&Block| {
        let depth = block.attrs.depth();
        if open.is_none_or(|open| depth <= open) {
            let only = &block.attrs.only;
            let is_out = block.kind.is_solution() && !is_shown(Theorem::SOLUTION)
                || !only.is_empty() && !only.iter().any(|tag| is_shown(tag));
            open = is_out.then_some(depth);
        }
        open.is_some()
    };
    blocks.into_iter().filter(is_out).map(|block| block.id).collect()
}

impl BlockKind {
    /// Whether it is a solution: `::: {.solution}`.
    pub fn is_solution(&self) -> bool {
        matches!(self, BlockKind::Theorem(theorem) if theorem.kind == Theorem::SOLUTION)
    }
}

impl Block {
    /// The tags it has: its own, and `solution` for a solution.
    pub fn tags(&self) -> impl Iterator<Item = &str> {
        let own = self.kind.is_solution().then_some(Theorem::SOLUTION);
        own.into_iter().chain(self.attrs.only.iter().map(String::as_str))
    }
}

/// The tags in words that a person or a program wrote, each once. A tag has no space.
///
/// ```
/// assert_eq!(decker_doc::tags_in(["teacher  internal", "teacher"]), ["teacher", "internal"]);
/// ```
pub fn tags_in(words: impl IntoIterator<Item = impl AsRef<str>>) -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    for words in words {
        for tag in words.as_ref().split_whitespace() {
            if !tags.iter().any(|one| one == tag) {
                tags.push(tag.to_string());
            }
        }
    }
    tags
}

/// The tags that some of these blocks have.
pub fn tags_of<'a>(blocks: impl IntoIterator<Item = &'a Block>) -> BTreeSet<String> {
    blocks.into_iter().flat_map(|block| block.tags().map(String::from).collect::<Vec<_>>()).collect()
}

/// The files of the pictures that the blocks of a document show.
fn pictures_of(document: &Document) -> BTreeSet<String> {
    let figures = document.blocks().iter().filter_map(|block| match &block.kind {
        BlockKind::Figure(figure) => Some(&figure.pictures),
        _ => None,
    });
    figures.flatten().map(|picture| picture.source.clone()).collect()
}

/// The tags a block still says in what an edition shows. The reader sees the letter of the first one, when it is
/// counted apart; any other would only tell that there are other editions.
fn told(only: &[String], shows: &[String], settings: &[TagSettings]) -> Vec<String> {
    let first = only.iter().find(|tag| shows.contains(tag));
    first.filter(|tag| letter(tag, settings).is_some()).cloned().into_iter().collect()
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
        let mut offered = self.meta.editions.clone();
        if offered.is_empty() {
            if shows.is_empty() && !has_answers {
                return offered;
            }
            offered.push(Edition::default());
            if has_answers {
                let answers = Answers::None;
                offered.push(Edition { id: QUESTIONS.into(), name: "Questions".into(), answers, ..Edition::default() });
            }
        }
        let has_booklet = |edition: &Edition| edition.answers == Answers::Booklet || edition.id == BOOKLET;
        if has_answers && !offered.iter().any(has_booklet) {
            let answers = Answers::Booklet;
            offered.push(Edition { id: BOOKLET.into(), name: "Answer booklet".into(), answers, ..Edition::default() });
        }
        shows.extend(offered.iter().flat_map(|edition| edition.shows.clone()));
        if offered.iter().all(|edition| edition.id != EVERYTHING) {
            let shows = shows.into_iter().collect();
            offered.push(Edition { id: EVERYTHING.into(), name: "Everything".into(), shows, ..Edition::default() });
        }
        offered
    }

    /// The tags that the edition used by itself shows.
    pub fn shown_tags(&self) -> &[String] {
        self.meta.editions.first().map(|edition| edition.shows.as_slice()).unwrap_or_default()
    }

    /// The document with the edition `id` in the place of the one used by itself, for one file; as it is for `None`.
    /// `blocks` are those of the whole document, when this is a chapter.
    ///
    /// # Errors
    ///
    /// A sentence, when the document has no such edition.
    ///
    /// ```
    /// use decker_doc::format::read;
    ///
    /// let text = "+++\n[editions.client]\n\n[editions.internal]\nshows = [\"cost\"]\n+++\n\nAll.\n\n\
    ///             ::: {only=\"cost\"}\nThe cost.\n:::\n";
    /// let document = read(text, &Default::default())?;
    /// let blocks = |id| document.in_edition(id, document.blocks()).map(|one| one.as_printed().blocks().len());
    /// assert_eq!((blocks(None), blocks(Some("internal")), blocks(Some("all"))), (Ok(1), Ok(2), Ok(2)));
    /// assert_eq!(blocks(Some("press")).unwrap_err(),
    ///            "The document has no edition \"press\". It has: client, internal, all.");
    /// # Ok::<(), decker_doc::format::FormatError>(())
    /// ```
    pub fn in_edition<'a>(
        &self,
        id: Option<&str>,
        blocks: impl IntoIterator<Item = &'a Block>,
    ) -> Result<Cow<'_, Document>, String> {
        let Some(id) = id.filter(|id| !id.is_empty()) else { return Ok(Cow::Borrowed(self)) };
        let mut offered = self.editions_among(blocks);
        let Some(at) = offered.iter().position(|edition| edition.id == id) else {
            // On a document where nothing has a tag, everything is what it is.
            if id == EVERYTHING {
                return Ok(Cow::Borrowed(self));
            }
            let named = offered.iter().map(|edition| edition.id.as_str()).filter(|id| !id.is_empty());
            let known = named.collect::<Vec<_>>().join(", ");
            let known = if known.is_empty() { String::from("It has none.") } else { format!("It has: {known}.") };
            return Err(format!("The document has no edition \"{id}\". {known}"));
        };
        let chosen = offered.remove(at);
        offered.insert(0, chosen);
        let mut document = self.clone();
        document.meta.editions = offered;
        Ok(Cow::Owned(document))
    }

    /// The tags of a block that comes after what is at a rank and a depth, as Enter makes one: those of the block before
    /// it at that depth.
    pub(crate) fn only_beside(&self, index: usize, depth: u8) -> Vec<String> {
        let before = self.blocks()[..index].iter().rev().find(|block| block.attrs.depth() <= depth);
        before.filter(|block| block.attrs.depth() == depth).map(|block| block.attrs.only.clone()).unwrap_or_default()
    }

    /// The tags of a block put at a rank and a depth between two others: those they have, when they have the same.
    pub(crate) fn only_between(&self, index: usize, depth: u8) -> Vec<String> {
        let before = self.only_beside(index, depth);
        let after = self.blocks().get(index).filter(|block| block.attrs.depth() == depth);
        after.filter(|after| after.attrs.only == before).map(|_| before).unwrap_or_default()
    }

    /// The blocks that its files leave out, with all they hold.
    pub fn blocks_left_out(&self) -> BTreeSet<BlockId> {
        left_out(self.blocks(), self.shown_tags())
    }

    /// Whether its files leave something out.
    pub fn leaves_out(&self) -> bool {
        let is_booklet = self.meta.editions.first().is_some_and(|edition| edition.answers == Answers::Booklet);
        is_booklet && self.has_answers() || !self.blocks_left_out().is_empty()
    }

    /// The blocks that a file of this edition does not print, or prints as a number alone: what it leaves out, the answer
    /// spaces it closes, and in an answer booklet the questions.
    ///
    /// ```
    /// use decker_doc::{format::read, Answers, Edition};
    ///
    /// let document = read("Read this.\n\n1. Why?\n\n    ::: {.answer}\n    :::\n", &Default::default())?;
    /// let left = |answers| document.not_printed(&Edition { answers, ..Edition::default() }).len();
    /// assert_eq!((left(Answers::Space), left(Answers::Booklet), left(Answers::None)), (0, 2, 1));
    /// # Ok::<(), decker_doc::format::FormatError>(())
    /// ```
    pub fn not_printed(&self, edition: &Edition) -> BTreeSet<BlockId> {
        if !self.has_answers() {
            return left_out(self.blocks(), &edition.shows);
        }
        let mut asked = self.clone();
        asked.meta.editions = vec![edition.clone()];
        let printed = asked.as_printed();
        let still: BTreeMap<BlockId, &Block> = printed.blocks().iter().map(|block| (block.id, block)).collect();
        let is_same = |block: &Block| {
            let Some(now) = still.get(&block.id) else { return false };
            let has_words = |block: &Block| block.kind.text(&Part::Body).is_some_and(|text| !text.is_empty());
            let is_open = |block: &Block| block.kind.answer().is_some_and(|answer| answer.form != AnswerForm::None);
            has_words(block) == has_words(now) && is_open(block) == is_open(now)
        };
        self.blocks().iter().filter(|block| !is_same(block)).map(|block| block.id).collect()
    }

    /// The document as its files show it: without what its edition leaves out, nor the comments on it, and without
    /// the names of the editions.
    ///
    /// ```
    /// use decker_doc::format::{read, write};
    ///
    /// let text = "Question.\n\n::: {.solution}\nAnswer.\n:::\n\n::: {only=\"teacher ideas\"}\nHint.\n:::\n";
    /// let mut document = read(text, &Default::default())?;
    /// assert_eq!(write(&document.as_printed())?, "Question.\n");
    /// document.meta.editions = vec![decker_doc::Edition { shows: vec!["ideas".into()], ..Default::default() }];
    /// let printed = write(&document.as_printed())?;
    /// assert!(printed.ends_with("Question.\n\n::: {only=\"ideas\"}\nHint.\n:::\n"), "{printed}");
    /// # Ok::<(), decker_doc::format::FormatError>(())
    /// ```
    #[must_use]
    pub fn as_printed(&self) -> Cow<'_, Document> {
        let has_none = self.meta.editions.is_empty() && self.meta.tags.is_empty();
        // Without editions, the answer spaces are printed as they are.
        if has_none && self.blocks().iter().all(|block| block.tags().next().is_none()) {
            return Cow::Borrowed(self);
        }
        let hidden = self.blocks_left_out();
        let mut printed = self.clone();
        if !hidden.is_empty() {
            printed.leave_out(&hidden, self);
        }
        printed.lay_out_answers(self.meta.editions.first().unwrap_or(&Edition::default()));
        let shows = self.shown_tags();
        printed.each_attrs(|attrs| attrs.only = told(&attrs.only, shows, &self.meta.tags));
        let still = tags_of(printed.blocks());
        printed.meta.tags.retain(|one| still.contains(&one.tag));
        printed.meta.editions.clear();
        if !still.is_empty() {
            let shows = still.into_iter().collect();
            printed.meta.editions.push(Edition { id: PRINTED.into(), shows, ..Edition::default() });
        }
        // What waits for a choice may hold what is left out, and is for those who write the document.
        printed.proposals.clear();
        printed.differences.clear();
        Cow::Owned(printed)
    }

    /// Does with the answer spaces what an edition says. A solution that is there takes the place of the space.
    fn lay_out_answers(&mut self, edition: &Edition) {
        if !self.has_answers() {
            return;
        }
        let closed = match edition.answers {
            Answers::None => self.blocks().iter().map(|block| block.id).collect(),
            _ => answered(self.blocks()),
        };
        if edition.answers == Answers::Booklet {
            self.as_booklet(edition);
        }
        self.close_answers(&closed);
    }

    /// Takes blocks out of the document `whole`, of which this is a copy, and what is known of them alone.
    pub(crate) fn leave_out(&mut self, hidden: &BTreeSet<BlockId>, whole: &Document) {
        let before = pictures_of(whole);
        self.keep_blocks(|block| !hidden.contains(&block.id));
        // Nor what the title block knows of the pictures that only they show.
        let still = pictures_of(self);
        self.meta.pictures.retain(|one| still.contains(&one.file) || !before.contains(&one.file));
        // What is said of them would tell it. A comment stays only with the words it is on.
        let shown = self.commented();
        self.comments.retain(|comment| shown.contains(&comment.id.0));
    }

    /// The ids of the comments whose passage is in the title block or in the blocks.
    pub fn commented(&self) -> BTreeSet<u64> {
        let mut texts = vec![&self.meta.title, &self.meta.summary];
        for block in self.blocks() {
            texts.extend(block.kind.parts().iter().filter_map(|part| block.kind.text(part)));
        }
        texts.into_iter().flat_map(|text| text.inlines()).flat_map(|inline| inline.comments.iter().copied()).collect()
    }
}

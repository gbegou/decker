//! A document as the files of its edition have it.
//!
//! The exports start from [`Document::as_printed`], which has none of what the edition hides. So no exporter has to
//! know that there are editions.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use crate::answers::{answered, AnswerForm, Answers};
use crate::block::{Block, BlockAttrs, BlockId, BlockKind, Part};
use crate::document::Document;

use super::tags::letter;
use super::{hidden_from, tags_of, Edition, TagSettings, EVERYTHING};

/// The edition of a document that is itself what one edition shows: the reader is not told which one.
const PRINTED: &str = "printed";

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
fn told(attrs: &BlockAttrs, shows: &[String], settings: &[TagSettings]) -> Vec<String> {
    let shown = |any: &Vec<String>| any.iter().find(|tag| shows.contains(tag)).cloned();
    let mut first = attrs.around.iter().chain([&attrs.only]).filter_map(shown);
    first.find(|tag| letter(tag, settings).is_some()).into_iter().collect()
}

impl Document {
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

    /// What a new block has when it comes after what is at a rank and a depth, as Enter makes one: the tags of the block
    /// before it at that depth.
    pub(crate) fn tagged_beside(&self, index: usize, depth: u8) -> BlockAttrs {
        let before = self.blocks()[..index].iter().rev().find(|block| block.attrs.depth() <= depth);
        before.filter(|block| block.attrs.depth() == depth).map(|block| block.attrs.tags_alone()).unwrap_or_default()
    }

    /// What a new block has when it is put at a rank and a depth between two others: the tags they have, when they have
    /// the same.
    pub(crate) fn tagged_between(&self, index: usize, depth: u8) -> BlockAttrs {
        let before = self.tagged_beside(index, depth);
        let after = self.blocks().get(index).filter(|block| block.attrs.depth() == depth);
        after.filter(|after| after.attrs.has_tags_of(&before)).map(|_| before).unwrap_or_default()
    }

    /// The blocks that its files leave out, with all they hold.
    fn hidden(&self) -> BTreeSet<BlockId> {
        hidden_from(self.blocks(), self.shown_tags()).into_keys().collect()
    }

    /// Whether its files leave something out.
    pub fn hides_any(&self) -> bool {
        let is_booklet = self.meta.editions.first().is_some_and(|edition| edition.exam.answers == Answers::Booklet);
        is_booklet && self.has_answers() || !self.hidden().is_empty()
    }

    /// The blocks that a file of this edition does not print, or prints as a number alone: what it leaves out, the answer
    /// spaces it closes, and in an answer booklet the questions.
    ///
    /// ```
    /// use decker_doc::{format::read, Answers, Edition, ExamPart};
    ///
    /// let document = read("Read this.\n\n1. Why?\n\n    ::: {.answer}\n    :::\n", &Default::default())?;
    /// let exam = |answers| ExamPart { answers, ..ExamPart::default() };
    /// let left = |answers| document.not_printed(&Edition { exam: exam(answers), ..Edition::default() }).len();
    /// assert_eq!((left(Answers::Space), left(Answers::Booklet), left(Answers::None)), (0, 2, 1));
    /// # Ok::<(), decker_doc::format::FormatError>(())
    /// ```
    pub fn not_printed(&self, edition: &Edition) -> BTreeSet<BlockId> {
        if !self.has_answers() {
            return hidden_from(self.blocks(), &edition.shows).into_keys().collect();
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
        if has_none && self.blocks().iter().all(|block| block.readers().are_all()) {
            return Cow::Borrowed(self);
        }
        let hidden = self.hidden();
        let mut printed = self.clone();
        if !hidden.is_empty() {
            printed.leave_out(&hidden, self);
        }
        printed.lay_out_answers(self.meta.editions.first().unwrap_or(&Edition::default()));
        let shows = self.shown_tags();
        printed.each_attrs(|attrs| {
            attrs.only = told(attrs, shows, &self.meta.tags);
            attrs.around.clear();
        });
        let still = tags_of(printed.blocks());
        printed.meta.tags.retain(|one| still.contains(&one.tag));
        printed.meta.editions.clear();
        if !still.is_empty() {
            printed.meta.editions.push(Edition::built_in(PRINTED, still));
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
        let closed = match edition.exam.answers {
            Answers::None => self.blocks().iter().map(|block| block.id).collect(),
            _ => answered(self.blocks()),
        };
        if edition.exam.answers == Answers::Booklet {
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

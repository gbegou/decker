//! The tags: words that an author puts on something, and the letter that numbers what has one.
//!
//! What a tag numbers is counted apart, with a letter: the solutions have S1, S2…, and what is only for the teacher T1,
//! T2…. The editions then number everything else alike. A tag can be counted with the rest instead
//! ([`TagSettings::with_the_rest`]).

use std::collections::{BTreeMap, BTreeSet};

use decker_layout::unread::Unread;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::block::{Block, BlockAttrs, BlockId};
use crate::document::Document;
use crate::meta::Metadata;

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

/// The letter before the numbers of what has a tag, S for `solution`; `None` when it is counted with the rest.
fn letter(tag: &str, settings: &[TagSettings]) -> Option<String> {
    let own = settings.iter().find(|one| one.tag == tag);
    if own.is_some_and(|own| own.with_the_rest) {
        return None;
    }
    let chosen = own.map(|own| own.letter.trim()).filter(|letter| !letter.is_empty());
    let first = || tag.chars().find(|sign| sign.is_alphabetic()).map(|sign| sign.to_uppercase().to_string());
    Some(chosen.map(String::from).or_else(first).unwrap_or_else(|| "X".to_string()))
}

/// The letter of each block that is counted apart. It is worked out once for a document and kept in
/// [`crate::Numbers::letters`]: whoever writes the document reads it there.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Letters(BTreeMap<BlockId, String>);

impl Letters {
    /// Those of some blocks, in the order of the text, of a document with this title block.
    pub fn of<'a>(blocks: impl IntoIterator<Item = &'a Block>, meta: &Metadata) -> Letters {
        let mut parts = ApartParts { settings: &meta.tags, open: None };
        let letter = |block: &Block| Some((block.id, parts.next(block)?.to_string()));
        Letters(blocks.into_iter().filter_map(letter).collect())
    }

    /// The letter before the numbers of a block, when it has a tag or is in such a block; `None` for one that is
    /// counted with the text.
    pub fn get(&self, block: BlockId) -> Option<&str> {
        self.0.get(&block).map(String::as_str)
    }

    /// The letter of a tag in a document with this title block; `None` when it is counted with the rest.
    pub fn of_tag(meta: &Metadata, tag: &str) -> Option<String> {
        letter(tag, &meta.tags)
    }
}

/// Says of each block whether what it numbers is counted apart, while the blocks are read one after the other.
struct ApartParts<'a> {
    /// How the tags are numbered.
    settings: &'a [TagSettings],
    /// How deep the block being read that is counted apart is, and its letter; `None` outside one.
    open: Option<(u8, String)>,
}

impl ApartParts<'_> {
    /// The letter before the numbers of the next block, when it has a tag or is in such a block.
    fn next(&mut self, block: &Block) -> Option<&str> {
        let depth = block.attrs.depth();
        if self.open.as_ref().is_none_or(|(open, _)| depth <= *open) {
            self.open = self.starts(block).map(|letter| (depth, letter));
        }
        self.open.as_ref().map(|(_, letter)| letter.as_str())
    }

    /// The letter of a block by what it is itself: that of the outermost of its conditions that is counted apart. Of
    /// several tags in one, the first counts.
    fn starts(&self, block: &Block) -> Option<String> {
        block.readers().conditions().find_map(|any| letter(any.first()?, self.settings))
    }
}

impl Document {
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

/// These tags, one of them with another name; each stays once.
///
/// ```
/// let tags = ["key".to_string(), "team".to_string()];
/// assert_eq!(decker_doc::renamed_tag(&tags, "key", "team"), ["team"]);
/// ```
pub fn renamed_tag(tags: &[String], from: &str, to: &str) -> Vec<String> {
    tags_in(tags.iter().map(|tag| if tag == from { to } else { tag }))
}

impl Metadata {
    /// Gives a tag another name in the editions and in its settings. When the new name has settings, those stay.
    pub fn rename_tag(&mut self, from: &str, to: &str) {
        for edition in &mut self.editions {
            edition.shows = renamed_tag(&edition.shows, from, to);
        }
        if self.tags.iter().any(|one| one.tag == to) {
            self.tags.retain(|one| one.tag != from);
        }
        self.tags.iter_mut().filter(|one| one.tag == from).for_each(|one| one.tag = to.to_string());
    }
}

/// The tags that some of these blocks have.
pub fn tags_of<'a>(blocks: impl IntoIterator<Item = &'a Block>) -> BTreeSet<String> {
    blocks.into_iter().flat_map(|block| block.readers().tags().map(String::from).collect::<Vec<_>>()).collect()
}

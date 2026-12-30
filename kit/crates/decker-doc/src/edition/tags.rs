//! The tags: words that an author puts on something, and the letter that numbers what has one.
//!
//! What a tag numbers is counted apart, with a letter: the solutions have S1, S2…, and what is only for the teacher T1,
//! T2…. The editions then number everything else alike. A tag can be counted with the rest instead
//! ([`TagSettings::with_the_rest`]).

use std::collections::BTreeSet;

use decker_layout::unread::Unread;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::block::Block;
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
pub(super) fn letter(tag: &str, settings: &[TagSettings]) -> Option<String> {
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

    /// The letter of a tag in a document with this title block; `None` when it is counted with the rest.
    pub fn letter_of(meta: &Metadata, tag: &str) -> Option<String> {
        letter(tag, &meta.tags)
    }

    /// The letter before the numbers of the next block, when it has a tag or is in such a block.
    pub fn next(&mut self, block: &Block) -> Option<&str> {
        let depth = block.attrs.depth();
        if self.open.as_ref().is_none_or(|(open, _)| depth <= *open) {
            self.open = self.starts(block).map(|letter| (depth, letter));
        }
        self.open.as_ref().map(|(_, letter)| letter.as_str())
    }

    /// The letter of a block by what it is itself: that of the outermost of its conditions that is counted apart. Of
    /// several tags in one, the first counts.
    fn starts(&self, block: &Block) -> Option<String> {
        block.readers().conditions().find_map(|any| letter(any.first()?, &self.settings))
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
    blocks.into_iter().flat_map(|block| block.readers().tags().map(String::from).collect::<Vec<_>>()).collect()
}

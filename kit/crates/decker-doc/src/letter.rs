//! The parts of a letter: paragraphs in a style of one of these names, which a layout of a letter
//! (`page.letter`, the base "Letter") puts in their places. In another layout they are styles like others.

use crate::block::{Block, BlockKind};

/// Who writes: a name and an address.
pub const SENDER: &str = "sender";
/// Whom the letter is for.
pub const RECIPIENT: &str = "recipient";
/// The place and the date.
pub const PLACE_DATE: &str = "place-date";
/// The name at the end, with room above it to sign.
pub const SIGNATURE: &str = "signature";
/// What comes with the letter.
pub const ENCLOSURES: &str = "enclosures";

/// All of them, in the order of a letter.
pub const LETTER_PARTS: [&str; 5] = [SENDER, RECIPIENT, PLACE_DATE, SIGNATURE, ENCLOSURES];

/// The part of a letter that a block is; `None` for any other block.
pub fn letter_part(block: &Block) -> Option<&'static str> {
    let BlockKind::Styled(styled) = &block.kind else { return None };
    LETTER_PARTS.into_iter().find(|part| *part == styled.style)
}

/// How many blocks are before the subject of a letter, which is the title of the document: the sender, the recipient
/// and the date, in any order, with what continues them.
pub fn before_subject(blocks: &[Block]) -> usize {
    let is_head = |block: &&Block| {
        block.attrs.continues || letter_part(block).is_some_and(|part| [SENDER, RECIPIENT, PLACE_DATE].contains(&part))
    };
    blocks.iter().take_while(is_head).count()
}

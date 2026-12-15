//! Comments: notes of review on passages of the text, not printed.
//!
//! A comment holds what was said. The passage it is about is carried by the text itself:
//! each element of the passage has the id of the comment (see
//! [`decker_text::Text::with_comment`]), so the passage follows its words through every
//! edit with nothing to keep in step here.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The identity of a comment. It is saved in the file, since the text refers to it.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS, schemars::JsonSchema,
)]
pub struct CommentId(pub u64);

/// A comment, with the replies to it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Comment {
    /// Its identity.
    pub id: CommentId,
    /// What it says.
    pub note: Message,
    /// The replies, oldest first.
    pub replies: Vec<Message>,
    /// Whether it is dealt with: such comments are shown apart.
    pub resolved: bool,
}

/// What someone wrote: a comment or a reply.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Message {
    /// The words.
    pub text: String,
    /// Who wrote them; empty when not known.
    pub author: String,
    /// When, as an ISO 8601 date and time in UTC (`2026-12-07T14:30:00Z`); empty when not
    /// known.
    pub date: String,
}

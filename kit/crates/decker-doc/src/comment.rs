//! Comments: notes of review on passages of the text, not printed.
//!
//! A comment holds what was said. The passage it is about is carried by the text itself:
//! each element of the passage has the id of the comment (see
//! [`decker_text::Text::with_comment`]), so the passage follows its words through every
//! edit with nothing to keep in step here.

use decker_layout::unread::Unread;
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

impl Comment {
    /// Whether two files hold the same comment: what was said, by whom and when, which nobody changes
    /// afterwards. Its number is only good in one file. Without a date it cannot be told: "check this"
    /// may have been said twice, and one of two remarks would go with the other.
    pub(crate) fn is_the_same_as(&self, other: &Comment) -> bool {
        !self.note.date.is_empty() && self.note == other.note
    }

    /// Takes what another copy of this comment has: the replies written there only, by their dates. It
    /// is dealt with once both say so.
    pub(crate) fn join(&mut self, copy: Comment) {
        let news: Vec<Message> = copy.replies.into_iter().filter(|reply| !self.replies.contains(reply)).collect();
        if !news.is_empty() {
            self.replies.extend(news);
            // Dates written so sort as text.
            self.replies.sort_by(|a, b| a.date.cmp(&b.date));
        }
        self.resolved &= copy.resolved;
    }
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
    /// The fields decker does not know: see [`decker_layout::unread`].
    #[serde(default, skip_serializing_if = "Unread::is_empty")]
    #[ts(as = "Option<Unread>", optional)]
    pub unread: Unread,
}

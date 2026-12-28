//! The comments of two copies: each once, with the replies of both.

use std::collections::BTreeSet;

use crate::comment::{Comment, Message};
use crate::document::Document;

/// The comments of the merged document, and the ids of those that are gone from it: their marks go too. The three
/// documents give the same id to the same comment.
pub(super) fn merged(base: &Document, ours: &Document, theirs: &Document) -> (Vec<Comment>, BTreeSet<u64>) {
    let of = |document: &'_ Document, id| document.comments.iter().find(|one| one.id == id).cloned();
    let mut ids: Vec<_> = [ours, theirs, base].iter().flat_map(|one| &one.comments).map(|one| one.id).collect();
    ids.sort_unstable();
    ids.dedup();
    let (mut kept, mut gone) = (Vec::new(), BTreeSet::new());
    for id in ids {
        let (before, own, their) = (of(base, id), of(ours, id), of(theirs, id));
        let comment = match (own, their) {
            (Some(own), Some(their)) => Some(both(before.as_ref(), own, &their)),
            // One of us deleted it. It comes back if the other answered it since.
            (Some(one), None) | (None, Some(one)) => Some(one).filter(|one| before.as_ref() != Some(one)),
            (None, None) => None,
        };
        match comment {
            Some(comment) => kept.push(comment),
            None => drop(gone.insert(id.0)),
        }
    }
    (kept, gone)
}

/// A comment both have: our replies and theirs, by their dates. It is resolved as whoever changed that left it.
fn both(before: Option<&Comment>, mut ours: Comment, theirs: &Comment) -> Comment {
    let news = theirs.replies.iter().filter(|reply| !ours.replies.contains(reply)).cloned();
    let news: Vec<Message> = news.collect();
    if !news.is_empty() {
        ours.replies.extend(news);
        // Dates written so sort as text. Replies without a date stay in the order they are in.
        ours.replies.sort_by(|a, b| a.date.cmp(&b.date));
    }
    ours.resolved = match before {
        Some(before) if theirs.resolved == before.resolved => ours.resolved,
        Some(_) => theirs.resolved,
        None => ours.resolved && theirs.resolved,
    };
    ours
}

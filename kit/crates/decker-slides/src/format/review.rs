//! Comments and proposed changes in the file.
//!
//! Slides and elements have no ids in the file: they are named by their rank, counted from 1
//! (`slide = 3`, `element = [2]`; `[2, 1]` is the first element of the group that is the
//! second). A proposal holds the slide as it was and as it would be; `was` and `from` say which
//! elements are the same ones, so that what the person changed since can still be told from
//! what is proposed.
//!
//! ```toml
//! [[comments]]
//! id = 1
//! slide = 3
//! element = [2]
//! text = "Too dense"
//! author = "Ana"
//!
//! [[proposals]]
//! id = 2
//! label = "Split slide 3"
//! author = "Helper"
//! change = "remove"
//! slide = 4
//!
//! [[proposals]]
//! id = 3
//! label = "A calmer accent"
//! change = "design"
//! design = "Ocean"
//!
//! [[proposals.fields]]
//! path = ["style", "accent"]
//! before = "#0b6e99"
//! to = "#7a1f2b"
//! ```

use decker_doc::{Comment, CommentId, Message, ProposedField};
use decker_layout::unread::{kept, table};
use serde::{Deserialize, Serialize};

use super::read::Reader;
use super::records::{is_default, SlideRecord};
use super::unread::part;
use super::{write, FormatError};
use crate::element::{Element, ElementId};
use crate::presentation::{Container, Presentation};
use crate::review::{CommentOn, Proposal, Proposed, Review, SlideComment};
use crate::slide::{Slide, SlideId};

/// A comment as written.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
#[schemars(deny_unknown_fields)]
pub(super) struct CommentRecord {
    /// Its number.
    pub id: u64,
    /// The slide it is about, from 1; absent for the whole presentation.
    #[serde(skip_serializing_if = "is_default")]
    pub slide: usize,
    /// The element it is about: its rank on the slide, then in each group.
    #[serde(skip_serializing_if = "is_default")]
    pub element: Vec<usize>,
    /// What it says.
    pub text: String,
    /// Who wrote it.
    #[serde(skip_serializing_if = "is_default")]
    pub author: String,
    /// When.
    #[serde(skip_serializing_if = "is_default")]
    pub date: String,
    /// Whether it is dealt with.
    #[serde(skip_serializing_if = "is_default")]
    pub resolved: bool,
    /// The replies.
    #[serde(skip_serializing_if = "is_default")]
    pub replies: Vec<ReplyRecord>,
    /// What it says that decker does not know, by name; [`super::unread`] fills it.
    #[serde(flatten, skip_deserializing)]
    #[schemars(skip)]
    pub unread: toml::Table,
}

/// A reply as written.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
#[schemars(deny_unknown_fields)]
pub(super) struct ReplyRecord {
    /// What it says.
    pub text: String,
    /// Who wrote it.
    #[serde(skip_serializing_if = "is_default")]
    pub author: String,
    /// When.
    #[serde(skip_serializing_if = "is_default")]
    pub date: String,
    /// What it says that decker does not know, by name; [`super::unread`] fills it.
    #[serde(flatten, skip_deserializing)]
    #[schemars(skip)]
    pub unread: toml::Table,
}

/// What a proposal does, as written.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(super) enum ChangeRecord {
    /// Adds `to`.
    Add,
    /// Takes `slide` out.
    Remove,
    /// Makes `slide` be `to`.
    #[default]
    Change,
    /// Moves `slide`.
    Move,
    /// Changes `fields` of the layout or the theme `design`.
    Design,
    /// Changes `fields` of the title block or the settings.
    Head,
}

/// A proposal as written.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
#[schemars(deny_unknown_fields)]
pub(super) struct ProposalRecord {
    /// Its number.
    pub id: u64,
    /// What it does, in words.
    pub label: String,
    /// Who proposed it.
    #[serde(skip_serializing_if = "is_default")]
    pub author: String,
    /// When.
    #[serde(skip_serializing_if = "is_default")]
    pub date: String,
    /// What it does.
    pub change: ChangeRecord,
    /// The slide it is about, from 1.
    #[serde(skip_serializing_if = "is_default")]
    pub slide: usize,
    /// The slide it goes after, from 1; absent for the start.
    #[serde(skip_serializing_if = "is_default")]
    pub after: usize,
    /// The number of the proposal that adds the slide it goes after, when that slide is only
    /// proposed too.
    #[serde(skip_serializing_if = "is_default")]
    pub after_proposal: u64,
    /// For each element of `before`, its rank on the slide as it is; 0 when it is gone.
    #[serde(skip_serializing_if = "is_default")]
    pub was: Vec<usize>,
    /// For each element of `to`, its rank in `before`; 0 when it is new.
    #[serde(skip_serializing_if = "is_default")]
    pub from: Vec<usize>,
    /// The name of the layout or the theme it is about.
    #[serde(skip_serializing_if = "is_default")]
    pub design: String,
    /// The fields of that layout or theme, or of the title block, that would change.
    #[serde(skip_serializing_if = "is_default")]
    pub fields: Vec<ProposedField>,
    /// The slide as it was.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<SlideRecord>,
    /// The slide as it would be.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<SlideRecord>,
    /// What it says that decker does not know, by name; [`super::unread`] fills it.
    #[serde(flatten, skip_deserializing)]
    #[schemars(skip)]
    pub unread: toml::Table,
}

/// The rank of a slide from 1; 0 when it is gone.
fn slide_rank(presentation: &Presentation, id: Option<SlideId>) -> usize {
    id.and_then(|id| presentation.slide_index(id)).map_or(0, |rank| rank + 1)
}

/// The ranks that lead to an element of a slide; empty when it is gone.
fn path_to(presentation: &Presentation, id: ElementId) -> Vec<usize> {
    let mut path = Vec::new();
    let mut place = presentation.locate(id);
    while let Some((container, rank)) = place {
        path.insert(0, rank + 1);
        place = match container {
            Container::Group(group) => presentation.locate(group),
            _ => None,
        };
    }
    path
}

/// The element some ranks lead to.
fn at_path<'a>(elements: &'a [Element], path: &[usize]) -> Option<&'a Element> {
    let (first, rest) = path.split_first()?;
    let element = elements.get(first.checked_sub(1)?)?;
    if rest.is_empty() {
        return Some(element);
    }
    at_path(element.kind.children(), rest)
}

/// For each element of a list, the rank of the one of the same id in another, from 1; 0 for
/// none.
fn ranks_in(elements: &[Element], other: &[Element]) -> Vec<usize> {
    let rank = |element: &Element| other.iter().position(|own| own.id == element.id).map_or(0, |rank| rank + 1);
    elements.iter().map(rank).collect()
}

/// The comments as written.
pub(super) fn comments(presentation: &Presentation) -> Vec<CommentRecord> {
    let record = |one: &SlideComment| {
        let note = &one.comment.note;
        let reply = |reply: &Message| ReplyRecord {
            text: reply.text.clone(),
            author: reply.author.clone(),
            date: reply.date.clone(),
            unread: table(&reply.unread),
        };
        let slide = slide_rank(presentation, one.on.slide);
        CommentRecord {
            id: one.comment.id.0,
            slide,
            element: one.on.element.filter(|_| slide > 0).map(|id| path_to(presentation, id)).unwrap_or_default(),
            text: note.text.clone(),
            author: note.author.clone(),
            date: note.date.clone(),
            resolved: one.comment.resolved,
            replies: one.comment.replies.iter().map(reply).collect(),
            unread: table(&note.unread),
        }
    };
    presentation.review.comments.iter().map(record).collect()
}

/// The proposals as written. One about a slide that is gone is left out: it can no longer be
/// made, and there is no rank to name the slide by.
pub(super) fn proposals(presentation: &Presentation) -> Vec<ProposalRecord> {
    presentation.review.proposals.iter().filter_map(|one| proposal(presentation, one)).collect()
}

/// A proposal as written.
fn proposal(presentation: &Presentation, proposal: &Proposal) -> Option<ProposalRecord> {
    let mut record = ProposalRecord {
        id: proposal.id,
        label: proposal.label.clone(),
        author: proposal.author.clone(),
        date: proposal.date.clone(),
        slide: slide_rank(presentation, proposal.what.slide()),
        unread: table(&proposal.unread),
        ..ProposalRecord::default()
    };
    let after = |record: &mut ProposalRecord, id: Option<SlideId>| {
        record.after = slide_rank(presentation, id);
        let adds = |one: &&Proposal| matches!(&one.what, Proposed::Add { slide, .. } if Some(slide.id) == id);
        if record.after == 0 {
            record.after_proposal = presentation.review.proposals.iter().find(adds).map_or(0, |one| one.id);
        }
    };
    match &proposal.what {
        Proposed::Add { after: id, slide } => {
            record.change = ChangeRecord::Add;
            after(&mut record, *id);
            record.to = Some(write::slide(slide));
        }
        Proposed::Remove { .. } => record.change = ChangeRecord::Remove,
        Proposed::Design { name, changes } => {
            record.change = ChangeRecord::Design;
            record.design.clone_from(name);
            record.fields.clone_from(changes);
        }
        Proposed::Head { changes } => {
            record.change = ChangeRecord::Head;
            record.fields.clone_from(changes);
        }
        Proposed::Move { after: id, .. } => {
            record.change = ChangeRecord::Move;
            after(&mut record, *id);
        }
        Proposed::Change { before, slide } => {
            record.was = ranks_in(&before.elements, &presentation.slide(slide.id)?.elements);
            record.from = ranks_in(&slide.elements, &before.elements);
            record.before = Some(write::slide(before));
            record.to = Some(write::slide(slide));
        }
    }
    // The fields a proposal changes are decker's own: nothing else is kept in them.
    part(&mut record.unread, "fields");
    let of_no_slide = matches!(record.change, ChangeRecord::Add | ChangeRecord::Design | ChangeRecord::Head);
    (of_no_slide || record.slide > 0).then_some(record)
}

impl Reader<'_> {
    /// The comments and proposals, once the slides are read.
    pub(super) fn review(
        &mut self,
        comments: Vec<CommentRecord>,
        proposals: Vec<ProposalRecord>,
    ) -> Result<Review, FormatError> {
        let mut review =
            Review { comments: comments.into_iter().map(|one| self.comment(one)).collect(), proposals: Vec::new() };
        // Which slide each proposal adds, for those that go after it.
        let mut added: Vec<(u64, SlideId)> = Vec::new();
        for record in proposals {
            let (id, label) = (record.id, record.label.clone());
            let (author, date, unread) = (record.author.clone(), record.date.clone(), kept(&record.unread));
            // One that names a slide that is not there (a file edited by hand) is left out.
            let Some(what) = self.proposed(record, &added)? else { continue };
            if let Proposed::Add { slide, .. } = &what {
                added.push((id, slide.id));
            }
            review.proposals.push(Proposal { id, label, author, date, what, unread });
        }
        Ok(review)
    }

    /// A slide by its rank from 1.
    fn ranked(&self, rank: usize) -> Option<&Slide> {
        self.presentation.slides().get(rank.checked_sub(1)?)
    }

    /// A comment from what is written.
    fn comment(&self, record: CommentRecord) -> SlideComment {
        let slide = self.ranked(record.slide);
        let element = slide.and_then(|slide| at_path(&slide.elements, &record.element)).map(|element| element.id);
        let message = |text, author, date, unread: toml::Table| Message { text, author, date, unread: kept(&unread) };
        SlideComment {
            on: CommentOn { slide: slide.map(|slide| slide.id), element },
            comment: Comment {
                id: CommentId(record.id),
                note: message(record.text, record.author, record.date, record.unread),
                replies: record
                    .replies
                    .into_iter()
                    .map(|one| message(one.text, one.author, one.date, one.unread))
                    .collect(),
                resolved: record.resolved,
            },
        }
    }

    /// What a proposal does, from what is written.
    fn proposed(&mut self, record: ProposalRecord, added: &[(u64, SlideId)]) -> Result<Option<Proposed>, FormatError> {
        match record.change {
            ChangeRecord::Design => {
                return Ok(Some(Proposed::Design { name: record.design, changes: record.fields }));
            }
            ChangeRecord::Head => return Ok(Some(Proposed::Head { changes: record.fields })),
            ChangeRecord::Add | ChangeRecord::Remove | ChangeRecord::Change | ChangeRecord::Move => {}
        }
        let own = self.ranked(record.slide).cloned();
        let adds = added.iter().find(|(id, _)| *id == record.after_proposal).map(|(_, slide)| *slide);
        let after = self.ranked(record.after).map(|slide| slide.id).or(adds);
        let to = record.to.map(|slide| self.slide(slide)).transpose()?;
        let before = record.before.map(|slide| self.slide(slide)).transpose()?;
        Ok(match (record.change, own, before, to) {
            (ChangeRecord::Add, _, _, Some(slide)) => Some(Proposed::Add { after, slide }),
            (ChangeRecord::Remove, Some(own), _, _) => Some(Proposed::Remove { slide: own.id }),
            (ChangeRecord::Move, Some(own), _, _) => Some(Proposed::Move { slide: own.id, after }),
            (ChangeRecord::Change, Some(own), Some(before), Some(to)) => {
                let before = known_as(before, &own, &record.was);
                let slide = known_as(to, &before, &record.from);
                Some(Proposed::Change { before: Box::new(before), slide })
            }
            _ => None,
        })
    }
}

/// A slide that is another state of `own`: it takes its id, and each element the id of the one
/// of the given rank.
fn known_as(mut slide: Slide, own: &Slide, ranks: &[usize]) -> Slide {
    slide.id = own.id;
    for (element, rank) in slide.elements.iter_mut().zip(ranks) {
        if let Some(same) = rank.checked_sub(1).and_then(|rank| own.elements.get(rank)) {
            element.id = same.id;
        }
    }
    slide
}

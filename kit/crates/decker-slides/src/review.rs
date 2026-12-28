//! What there is to review in a presentation: comments, and changes that were proposed.
//!
//! It is the review of a document (`decker_doc::review`) for slides. The comments are the
//! same [`Comment`]; a proposal is signed as a tracked change is, and is accepted or
//! rejected by the same [`decker_doc::edit::Decision`]. One thing differs: **where a proposal
//! is kept**. In a document the words inserted and deleted stay in the text, one after the
//! other. Two states of a slide cannot lie one over the other and still be read, and every
//! output would have to leave one of them out. So the slides are always those that are
//! agreed on, and a [`Proposal`] beside them says what a slide would become. Outputs,
//! numbers and searches need know nothing of it; a window shows the slide as it would be.
//!
//! What a proposal means after the slide changed in the meantime is worked out by element
//! ([`merged`]): what only one side changed is taken from that side; where both changed the
//! same element, the proposal no longer applies, and says so.

use decker_doc::{Comment, CommentId, ProposedField};
use decker_layout::unread::Unread;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::design_changes::{changes_of, head_changes, head_with, with_changes};
use crate::edit::design_operations;
use crate::element::{Element, ElementId, ElementKind};
use crate::operation::Operation;
use crate::presentation::{Container, Presentation};
use crate::slide::{Slide, SlideId};

/// The comments and the proposed changes of a presentation.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[ts(rename = "SlidesReview")]
#[schemars(rename = "SlidesReview")]
pub struct Review {
    /// The comments, oldest first.
    pub comments: Vec<SlideComment>,
    /// The changes that wait for a decision, oldest first.
    pub proposals: Vec<Proposal>,
}

/// A comment, with what it is about.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct SlideComment {
    /// What it is about.
    pub on: CommentOn,
    /// The comment and its replies.
    pub comment: Comment,
}

/// What a comment is about. It may be gone from the presentation: the comment stays, to be
/// dealt with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct CommentOn {
    /// The slide; `None` for the presentation as a whole.
    pub slide: Option<SlideId>,
    /// The element of that slide; `None` for the slide as a whole.
    pub element: Option<ElementId>,
}

/// A change somebody proposed, about one slide, one layout, one theme, or the title block.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Proposal {
    /// What tells it from the others of this presentation.
    pub id: u64,
    /// What it does, in the words of who proposed it: "Split slide 4".
    pub label: String,
    /// Who proposed it.
    pub author: String,
    /// When, as an ISO 8601 date and time in UTC.
    pub date: String,
    /// The change.
    pub what: Proposed,
    /// The fields decker does not know, those of its parts by their way: see [`decker_layout::unread`].
    #[serde(default, skip_serializing_if = "Unread::is_empty")]
    #[ts(as = "Option<Unread>", optional)]
    pub unread: Unread,
}

/// What a proposal would do.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum Proposed {
    /// Add a slide.
    Add {
        /// The slide it goes after, which may itself be proposed; `None` for the start.
        after: Option<SlideId>,
        /// The slide.
        slide: Slide,
    },
    /// Take a slide out.
    Remove {
        /// The slide.
        slide: SlideId,
    },
    /// Change a slide.
    Change {
        /// The slide as it was when this was proposed: what tells what was changed since.
        before: Box<Slide>,
        /// The slide as it would be.
        slide: Slide,
    },
    /// Change a layout or a theme.
    Design {
        /// Its name.
        name: String,
        /// The fields that would change.
        changes: Vec<ProposedField>,
    },
    /// Change the title block or the settings of the presentation.
    Head {
        /// The fields that would change.
        changes: Vec<ProposedField>,
    },
    /// Move a slide.
    Move {
        /// The slide.
        slide: SlideId,
        /// The slide it goes after; `None` for the start.
        after: Option<SlideId>,
    },
}

impl Proposed {
    /// The slide it is about; `None` for a layout, a theme or the title block.
    pub fn slide(&self) -> Option<SlideId> {
        match self {
            Proposed::Add { slide, .. } | Proposed::Change { slide, .. } => Some(slide.id),
            Proposed::Remove { slide } | Proposed::Move { slide, .. } => Some(*slide),
            Proposed::Design { .. } | Proposed::Head { .. } => None,
        }
    }
}

/// Why a proposal cannot be accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Stale {
    /// What it is about is gone.
    #[error("The slide, layout or theme of this change has been deleted or renamed.")]
    Gone,
    /// The same thing was changed since.
    #[error(
        "What this proposal changes has changed since. Reject the proposal, or undo the other change \
     first."
    )]
    Changed,
}

impl Review {
    /// A number no comment and no proposal has.
    pub fn next_id(&self) -> u64 {
        let comments = self.comments.iter().map(|one| one.comment.id.0);
        comments.chain(self.proposals.iter().map(|one| one.id)).max().unwrap_or(0) + 1
    }

    /// A comment by its id.
    pub fn comment_mut(&mut self, id: CommentId) -> Option<&mut SlideComment> {
        self.comments.iter_mut().find(|one| one.comment.id == id)
    }

    /// The largest id of a slide or an element inside the proposals: new ones must be larger.
    pub(crate) fn largest_id(&self) -> u64 {
        let mut largest = 0;
        let mut copy = self.clone();
        copy.change_ids(&mut |id| {
            largest = largest.max(id);
            id
        });
        largest
    }

    /// Gives other ids to every slide and element named or held here.
    pub(crate) fn change_ids(&mut self, new: &mut dyn FnMut(u64) -> u64) {
        for one in &mut self.comments {
            one.on.slide = one.on.slide.map(|id| SlideId(new(id.0)));
            one.on.element = one.on.element.map(|id| ElementId(new(id.0)));
        }
        for proposal in &mut self.proposals {
            match &mut proposal.what {
                Proposed::Add { after, slide } => {
                    *after = after.map(|id| SlideId(new(id.0)));
                    change_slide(slide, new);
                }
                Proposed::Remove { slide } => slide.0 = new(slide.0),
                Proposed::Change { before, slide } => {
                    change_slide(before, new);
                    change_slide(slide, new);
                }
                // A layout is known by its name, and what it draws is not proposed.
                Proposed::Design { .. } | Proposed::Head { .. } => {}
                Proposed::Move { slide, after } => {
                    slide.0 = new(slide.0);
                    *after = after.map(|id| SlideId(new(id.0)));
                }
            }
        }
    }
}

/// Gives other ids to a slide and its elements.
fn change_slide(slide: &mut Slide, new: &mut dyn FnMut(u64) -> u64) {
    slide.id.0 = new(slide.id.0);
    change_elements(&mut slide.elements, new);
}

/// Gives other ids to elements and those inside them.
fn change_elements(elements: &mut [Element], new: &mut dyn FnMut(u64) -> u64) {
    for element in elements {
        element.id.0 = new(element.id.0);
        if let ElementKind::Group(group) = &mut element.kind {
            change_elements(&mut group.elements, new);
        }
    }
}

/// Whether two elements say the same, whatever the ids of what they hold: those are given
/// again each time a file is read.
fn same(one: Option<&Element>, other: Option<&Element>) -> bool {
    let blank = |element: &Element| {
        let mut element = [element.clone()];
        change_elements(&mut element, &mut |_| 0);
        element
    };
    one.map(blank) == other.map(blank)
}

/// An element of a slide by its id, not looking inside groups: a group changes as one thing.
fn directly(slide: &Slide, id: ElementId) -> Option<&Element> {
    slide.elements.iter().find(|element| element.id == id)
}

/// Whether two states of a slide say the same.
pub(crate) fn same_slide(one: &Slide, other: &Slide) -> bool {
    one.attrs == other.attrs
        && one.notes == other.notes
        && one.elements.len() == other.elements.len()
        && one.elements.iter().zip(&other.elements).all(|(a, b)| a.id == b.id && same(Some(a), Some(b)))
}

/// One of three values: the wanted one where only the proposal changed it.
fn chosen<'a, T: PartialEq>(before: &T, now: &'a T, wanted: &'a T) -> Result<&'a T, Stale> {
    if wanted == before || now == wanted {
        Ok(now)
    } else if now == before {
        Ok(wanted)
    } else {
        Err(Stale::Changed)
    }
}

/// An element that both changed, when one changed its place and the other its content: it may have followed
/// its layout, or been moved by the person, while its new text waited.
fn both(before: &Element, wanted: &Element, now: &Element) -> Result<Element, Stale> {
    // Content is compared whatever the ids inside, as in `same`.
    let alike = |one: &Element, other: &Element| {
        same(
            Some(&Element { attrs: one.attrs.clone(), ..other.clone() }),
            Some(&Element { id: other.id, ..one.clone() }),
        )
    };
    let attrs = chosen(&before.attrs, &now.attrs, &wanted.attrs)?.clone();
    let kind = match (alike(wanted, before) || alike(now, wanted), alike(now, before)) {
        (true, _) => &now.kind,
        (false, true) => &wanted.kind,
        (false, false) => return Err(Stale::Changed),
    };
    Ok(Element { id: now.id, attrs, kind: kind.clone() })
}

/// A slide with a proposed change made to it: `before` is the slide the change was proposed
/// for, `wanted` what it was to become, `now` the slide as it is.
///
/// # Errors
///
/// [`Stale::Changed`] when both changed the same element, the notes or the settings.
pub fn merged(before: &Slide, wanted: &Slide, now: &Slide) -> Result<Slide, Stale> {
    let pick = |id: ElementId| -> Result<Option<Element>, Stale> {
        let (old, new, own) = (directly(before, id), directly(wanted, id), directly(now, id));
        if same(new, old) || same(own, new) {
            Ok(own.cloned())
        } else if same(own, old) {
            Ok(new.cloned())
        } else if let (Some(old), Some(new), Some(own)) = (old, new, own) {
            both(old, new, own).map(Some)
        } else {
            Err(Stale::Changed)
        }
    };
    let mut elements: Vec<Element> = Vec::new();
    // The order is the proposed one; what was added since stays in front of what it was in
    // front of.
    for element in &wanted.elements {
        elements.extend(pick(element.id)?);
    }
    for (rank, element) in now.elements.iter().enumerate() {
        if directly(wanted, element.id).is_some() {
            continue;
        }
        if let Some(kept) = pick(element.id)? {
            let under = now.elements[..rank].iter().rev().find_map(|own| elements.iter().position(|e| e.id == own.id));
            elements.insert(under.map_or(0, |under| under + 1), kept);
        }
    }
    Ok(Slide {
        id: now.id,
        attrs: chosen(&before.attrs, &now.attrs, &wanted.attrs)?.clone(),
        notes: chosen(&before.notes, &now.notes, &wanted.notes)?.clone(),
        elements,
    })
}

impl Presentation {
    /// The operations that make a proposal; the proposal itself stays in the review.
    ///
    /// # Errors
    ///
    /// [`Stale`] when it no longer applies.
    pub fn operations_of(&self, what: &Proposed) -> Result<Vec<Operation>, Stale> {
        match what {
            Proposed::Add { after, slide } => {
                if self.slide(slide.id).is_some() {
                    return Err(Stale::Changed);
                }
                Ok(vec![Operation::InsertSlide { index: self.rank_after(*after), slide: slide.clone() }])
            }
            Proposed::Remove { slide } => {
                self.slide(*slide).ok_or(Stale::Gone)?;
                Ok(vec![Operation::RemoveSlide { slide: *slide }])
            }
            Proposed::Change { before, slide } => {
                let now = self.slide(slide.id).ok_or(Stale::Gone)?;
                Ok(remade(now, &merged(before, slide, now)?))
            }
            Proposed::Design { name, changes } => {
                let design = with_changes(self, name, changes)?;
                design_operations(self, name, design).map_err(|_| Stale::Changed)
            }
            Proposed::Head { changes } => {
                let (meta, settings) = head_with(self, changes)?;
                let mut operations = Vec::new();
                if meta != self.meta {
                    operations.push(Operation::SetMetadata { meta: Box::new(meta) });
                }
                if settings != self.settings {
                    operations.push(Operation::SetSettings { settings });
                }
                Ok(operations)
            }
            Proposed::Move { slide, after } => {
                let from = self.slide_index(*slide).ok_or(Stale::Gone)?;
                let to = self.rank_after(*after);
                // The slide is taken out before it is put back.
                Ok(vec![Operation::MoveSlide { slide: *slide, to: if from < to { to - 1 } else { to } }])
            }
        }
    }

    /// The rank after a slide. When that slide is only proposed, the one it would follow
    /// counts instead; when it is gone, the end.
    fn rank_after(&self, after: Option<SlideId>) -> usize {
        let mut after = after;
        // Each turn follows one proposal; there are no more turns than proposals.
        for _ in 0..=self.review.proposals.len() {
            let Some(id) = after else { return 0 };
            if let Some(rank) = self.slide_index(id) {
                return rank + 1;
            }
            let anchor = self.review.proposals.iter().find_map(|one| match &one.what {
                Proposed::Add { after, slide } if slide.id == id => Some(*after),
                _ => None,
            });
            match anchor {
                Some(next) => after = next,
                None => break,
            }
        }
        self.slides().len()
    }

    /// The presentation as it would be with the changes proposed that still apply, and the ids
    /// of those that do not. The proposals stay in its review.
    pub fn as_proposed(&self) -> (Presentation, Vec<u64>) {
        let mut copy = self.clone();
        let mut stale = Vec::new();
        for proposal in &self.review.proposals {
            let applied = copy.operations_of(&proposal.what).map(|operations| {
                let transaction = crate::operation::Transaction { name: String::new(), operations };
                copy.apply_all(transaction)
            });
            if !matches!(applied, Ok(Ok(_))) {
                stale.push(proposal.id);
            }
        }
        (copy, stale)
    }

    /// The changes that would make this presentation's title block, slides, layouts and themes those of
    /// another, which was made from it (slides and elements that are the same have the same ids). They are in an
    /// order in which they apply: the design first, whose changes move boxes on the slides.
    pub fn changes_to(&self, wanted: &Presentation) -> Vec<Proposed> {
        let mut designed = self.clone();
        let head = head_changes(self, wanted);
        let mut all = Vec::new();
        if !head.is_empty() {
            all.push(Proposed::Head { changes: head });
        }
        for name in self.themes().iter().map(|one| &one.name).chain(self.layouts().iter().map(|one| &one.name)) {
            let changes = changes_of(name, self, wanted);
            if changes.is_empty() {
                continue;
            }
            let what = Proposed::Design { name: name.clone(), changes };
            let applied = designed.operations_of(&what).map(|operations| {
                designed.apply_all(crate::operation::Transaction { name: String::new(), operations })
            });
            if matches!(applied, Ok(Ok(_))) {
                all.push(what);
            }
        }
        all.extend(self.slide_changes(&designed, wanted));
        all
    }

    /// The changes of slides alone. `designed` is this presentation with the changes of the design
    /// made: where a box has only followed them, there is nothing more to propose.
    fn slide_changes(&self, designed: &Presentation, wanted: &Presentation) -> Vec<Proposed> {
        let gone = self.slides().iter().filter(|slide| wanted.slide(slide.id).is_none());
        let mut changes: Vec<Proposed> = gone.map(|slide| Proposed::Remove { slide: slide.id }).collect();
        let staying = self.staying(wanted);
        let mut after = None;
        for slide in wanted.slides() {
            match self.slide(slide.id) {
                None => changes.push(Proposed::Add { after, slide: slide.clone() }),
                Some(_) => {
                    if !staying.contains(&slide.id) {
                        changes.push(Proposed::Move { slide: slide.id, after });
                    }
                    if let Some(before) = designed.slide(slide.id).filter(|before| !same_slide(before, slide)) {
                        changes.push(Proposed::Change { before: Box::new(before.clone()), slide: slide.clone() });
                    }
                }
            }
            after = Some(slide.id);
        }
        changes
    }

    /// The slides that need not move to have the order of another presentation: the longest
    /// run of slides that are in the same order in both.
    fn staying(&self, wanted: &Presentation) -> Vec<SlideId> {
        let ranks: Vec<(SlideId, usize)> =
            self.slides().iter().filter_map(|slide| Some((slide.id, wanted.slide_index(slide.id)?))).collect();
        // For each slide, the longest run that ends with it.
        let mut runs: Vec<Vec<SlideId>> = Vec::new();
        for (at, (id, rank)) in ranks.iter().enumerate() {
            let earlier = ranks[..at].iter().zip(&runs).filter(|((_, own), _)| own < rank);
            let mut run = earlier.map(|(_, run)| run).max_by_key(|run| run.len()).cloned().unwrap_or_default();
            run.push(*id);
            runs.push(run);
        }
        runs.into_iter().max_by_key(Vec::len).unwrap_or_default()
    }
}

/// The operations that make a slide another state of itself. What differs is taken out and put
/// back, with its id: finer operations would only matter to the caret, which is elsewhere.
fn remade(now: &Slide, wanted: &Slide) -> Vec<Operation> {
    let container = Container::Slide(now.id);
    let mut operations = Vec::new();
    if now.attrs != wanted.attrs {
        operations.push(Operation::SetSlideAttrs { slide: now.id, attrs: wanted.attrs.clone() });
    }
    if now.notes != wanted.notes {
        let with = wanted.notes.clone();
        operations.push(Operation::ReplaceNotes { slide: now.id, start: 0, end: now.notes.len(), with });
    }
    let mut order: Vec<ElementId> = Vec::new();
    for element in &now.elements {
        if directly(wanted, element.id) == Some(element) {
            order.push(element.id);
        } else {
            operations.push(Operation::RemoveElement { element: element.id });
        }
    }
    for (index, element) in wanted.elements.iter().enumerate() {
        match order.iter().position(|id| *id == element.id) {
            Some(rank) if rank == index => {}
            Some(rank) => {
                order.remove(rank);
                order.insert(index, element.id);
                operations.push(Operation::MoveElement { element: element.id, container: container.clone(), index });
            }
            None => {
                order.insert(index, element.id);
                let element = element.clone();
                operations.push(Operation::InsertElement { container: container.clone(), index, element });
            }
        }
    }
    operations
}

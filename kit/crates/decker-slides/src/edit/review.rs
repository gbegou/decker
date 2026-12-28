//! Commands of review: comments on slides and elements, and what is proposed for them.
//!
//! The names are those of a document (`decker_doc::edit::Editor`). All that is said and
//! proposed is changed as a whole by one operation ([`Operation::SetReview`]): it is small,
//! and its inverse is what was there.

use decker_doc::edit::Decision;
use decker_doc::{Comment, CommentId, Message, ProposedField};
use decker_layout::unread::Unread;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{transaction, Change, Draft, EditError, Editor, Selection};
use crate::operation::Operation;
use crate::presentation::Presentation;
use crate::review::{same_slide, CommentOn, Proposal, Proposed, Review, SlideComment};

/// A command of review, as data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum ReviewCommand {
    /// [`Editor::add_comment`].
    Comment {
        /// What it is about.
        on: CommentOn,
        /// What it says.
        words: String,
    },
    /// [`Editor::reply`].
    Reply {
        /// The comment.
        id: CommentId,
        /// The answer.
        words: String,
    },
    /// [`Editor::set_resolved`].
    SetResolved {
        /// The comment.
        id: CommentId,
        /// Whether it is dealt with.
        resolved: bool,
    },
    /// [`Editor::remove_comment`].
    RemoveComment {
        /// The comment.
        id: CommentId,
    },
    /// [`Editor::decide`].
    Decide {
        /// The proposals, by id; `None` for all.
        proposals: Option<Vec<u64>>,
        /// Whether they are made.
        decision: Decision,
    },
}

impl Editor<'_> {
    /// Runs a command of review given as data. What is selected stays so.
    ///
    /// # Errors
    ///
    /// The error of the method: see each. Nothing is changed then.
    pub fn run_review(&mut self, command: ReviewCommand, selection: &Selection) -> Result<Change, EditError> {
        match command {
            ReviewCommand::Comment { on, words } => Ok(self.add_comment(selection, on, &words)?.1),
            ReviewCommand::Reply { id, words } => self.reply(selection, id, &words),
            ReviewCommand::SetResolved { id, resolved } => self.set_resolved(selection, id, resolved),
            ReviewCommand::RemoveComment { id } => self.remove_comment(selection, id),
            ReviewCommand::Decide { proposals, decision } => self.decide(selection, proposals.as_deref(), decision),
        }
    }

    /// Adds a comment on a slide, an element or the whole presentation, and gives its id.
    ///
    /// # Errors
    ///
    /// [`EditError::NoSlide`] or [`EditError::NoElement`] when there is no such thing.
    pub fn add_comment(
        &mut self,
        selection: &Selection,
        on: CommentOn,
        words: &str,
    ) -> Result<(CommentId, Change), EditError> {
        if let Some(slide) = on.slide.filter(|slide| self.presentation.slide(*slide).is_none()) {
            return Err(EditError::NoSlide(slide));
        }
        if let Some(element) = on.element {
            self.element(element)?;
        }
        let id = CommentId(self.presentation.review.next_id());
        let comment = Comment { id, note: self.signed(words), replies: Vec::new(), resolved: false };
        let change =
            self.reviewed("Add comment", selection, |review| review.comments.push(SlideComment { on, comment }))?;
        Ok((id, change))
    }

    /// Adds a reply to a comment.
    ///
    /// # Errors
    ///
    /// [`EditError::NoComment`] if there is no such comment.
    pub fn reply(&mut self, selection: &Selection, id: CommentId, words: &str) -> Result<Change, EditError> {
        let reply = self.signed(words);
        self.commented("Reply", selection, id, |comment| comment.replies.push(reply))
    }

    /// Marks a comment as dealt with, or as open again.
    ///
    /// # Errors
    ///
    /// [`EditError::NoComment`] if there is no such comment.
    pub fn set_resolved(&mut self, selection: &Selection, id: CommentId, resolved: bool) -> Result<Change, EditError> {
        self.commented("Resolve comment", selection, id, |comment| comment.resolved = resolved)
    }

    /// Removes a comment.
    ///
    /// # Errors
    ///
    /// [`EditError::NoComment`] if there is no such comment.
    pub fn remove_comment(&mut self, selection: &Selection, id: CommentId) -> Result<Change, EditError> {
        self.commented("Delete comment", selection, id, |_| {})?;
        self.reviewed("Delete comment", selection, |review| review.comments.retain(|one| one.comment.id != id))
    }

    /// Makes changes that were proposed, or drops them.
    ///
    /// # Errors
    ///
    /// [`EditError::Stale`] when one cannot be made any more (the same element was changed since),
    /// [`EditError::LastSlide`] when none would be left; nothing is changed then.
    pub fn decide(
        &mut self,
        selection: &Selection,
        ids: Option<&[u64]>,
        decision: Decision,
    ) -> Result<Change, EditError> {
        let chosen = |proposal: &Proposal| ids.is_none_or(|ids| ids.contains(&proposal.id));
        let mut draft = Draft::of(self.presentation);
        if decision == Decision::Accept {
            for proposal in self.presentation.review.proposals.iter().filter(|proposal| chosen(proposal)) {
                for operation in draft.presentation().operations_of(&proposal.what)? {
                    draft.apply(operation)?;
                }
            }
            if draft.presentation().slides().is_empty() {
                return Err(EditError::LastSlide);
            }
        }
        let mut review = self.presentation.review.clone();
        review.proposals.retain(|proposal| !chosen(proposal));
        draft.apply(Operation::SetReview { review: Box::new(review) })?;
        let name = match decision {
            Decision::Accept => "Accept changes",
            Decision::Reject => "Reject changes",
        };
        self.make(name, draft, selection)
    }

    /// Proposes the changes of a draft instead of making them. The draft must have been made of
    /// this presentation [as proposed](crate::Presentation::as_proposed), so that what was
    /// proposed before is part of it: a proposal that is still as it was stays, one that was
    /// changed again is replaced, one that was taken back goes.
    ///
    /// # Errors
    ///
    /// [`EditError::Unfit`] when the draft changes something else than slides,
    /// the title block, and the fields of layouts and themes.
    pub fn propose(&mut self, label: &str, draft: &Draft, selection: &Selection) -> Result<Change, EditError> {
        let (own, wanted) = (&*self.presentation, draft.presentation());
        let same_files =
            own.meta.bibliography == wanted.meta.bibliography && own.meta.track_changes == wanted.meta.track_changes;
        if !same_designs(own, wanted) || !same_files {
            return Err(EditError::Unfit(
                "Only changes to slides, to the title block, and to the formatting of layouts and themes can be \
                 proposed.",
            ));
        }
        let mut review = own.review.clone();
        let (_, stale) = own.as_proposed();
        // What no longer applies was not part of the draft: it waits as it is.
        let (mut kept, mut earlier): (Vec<Proposal>, Vec<Proposal>) =
            review.proposals.drain(..).partition(|proposal| stale.contains(&proposal.id));
        let mut id = own.review.next_id();
        for what in own.changes_to(wanted) {
            if let Some(at) = earlier.iter().position(|old| says_same(&old.what, &what)) {
                kept.push(earlier.remove(at));
                continue;
            }
            let (author, date) = (self.stamp.author.clone(), self.stamp.date.clone());
            kept.push(Proposal { id, label: label.to_string(), author, date, what, unread: Unread::new() });
            id += 1;
        }
        review.proposals = kept;
        self.commit(transaction(label, vec![Operation::SetReview { review: Box::new(review) }]), selection.clone())
    }

    /// Changes one comment.
    fn commented(
        &mut self,
        name: &str,
        selection: &Selection,
        id: CommentId,
        change: impl FnOnce(&mut Comment),
    ) -> Result<Change, EditError> {
        if self.presentation.review.comment_mut(id).is_none() {
            return Err(EditError::NoComment(id));
        }
        self.reviewed(name, selection, |review| {
            if let Some(one) = review.comment_mut(id) {
                change(&mut one.comment);
            }
        })
    }

    /// Changes what is said and proposed, as one command.
    fn reviewed(
        &mut self,
        name: &str,
        selection: &Selection,
        change: impl FnOnce(&mut Review),
    ) -> Result<Change, EditError> {
        let mut review = self.presentation.review.clone();
        change(&mut review);
        self.commit(transaction(name, vec![Operation::SetReview { review: Box::new(review) }]), selection.clone())
    }

    /// Words signed by who is editing.
    fn signed(&self, words: &str) -> Message {
        let (author, date) = (self.stamp.author.clone(), self.stamp.date.clone());
        Message { text: words.to_string(), author, date, ..Message::default() }
    }
}

/// Whether two presentations have the same layouts and themes, which draw the same elements: what may
/// differ is their formatting.
fn same_designs(own: &Presentation, wanted: &Presentation) -> bool {
    let themes = own.themes().iter().map(|one| (&one.name, &one.elements));
    let layouts = own.layouts().iter().map(|one| (&one.name, &one.elements));
    themes.eq(wanted.themes().iter().map(|one| (&one.name, &one.elements)))
        && layouts.eq(wanted.layouts().iter().map(|one| (&one.name, &one.elements)))
}

/// Whether two proposals would do the same. The slide a change was made from is not compared:
/// it may have been changed by the person since.
fn says_same(old: &Proposed, new: &Proposed) -> bool {
    match (old, new) {
        (Proposed::Change { slide: old, .. }, Proposed::Change { slide: new, .. }) => same_slide(old, new),
        // The value a field had is not compared either.
        (Proposed::Design { name, changes }, Proposed::Design { name: own, changes: again }) => {
            name == own && ask_the_same(changes, again)
        }
        (Proposed::Head { changes }, Proposed::Head { changes: again }) => ask_the_same(changes, again),
        (old, new) => old == new,
    }
}

/// Whether two lists of changes give the same fields the same values, whatever those were.
fn ask_the_same(old: &[ProposedField], new: &[ProposedField]) -> bool {
    old.iter().map(|one| (&one.path, &one.to)).eq(new.iter().map(|one| (&one.path, &one.to)))
}

#[cfg(test)]
mod tests {
    use decker_text::Text;

    use super::*;
    use crate::edit::{add_slide, Stamp};
    use crate::{
        format, Container, Element, ElementAttrs, ElementId, ElementKind, Part, Presentation, SlideAttrs, SlideId,
    };
    use crate::{TextBody, TextBox};

    /// A presentation of three slides, each with two text boxes.
    fn talk() -> Presentation {
        let mut presentation = Presentation::new();
        for words in ["Tides", "Moon", "Sun"] {
            let slide = presentation.push_slide(SlideAttrs { name: words.into(), ..SlideAttrs::default() });
            for more in ["one", "two"] {
                let body = TextBody::plain(&[&format!("{words} {more}")]);
                let kind = ElementKind::Text(TextBox { body, ..TextBox::default() });
                presentation.push_element(&Container::Slide(slide), ElementAttrs::default(), kind);
            }
        }
        presentation
    }

    /// An editor of the assistant.
    fn editor(presentation: &mut Presentation) -> Editor<'_> {
        Editor::new(presentation, Stamp { author: "Helper".into(), date: "2026-12-22T10:00:00Z".into() })
    }

    /// The id of an element, by the ranks of its slide and its own.
    fn element(presentation: &Presentation, slide: usize, rank: usize) -> ElementId {
        presentation.slides()[slide].elements[rank].id
    }

    /// Types at the start of a text box.
    fn typed(element: ElementId, words: &str) -> Operation {
        Operation::ReplaceText { element, part: Part::Paragraph(0), start: 0, end: 0, with: Text::plain(words) }
    }

    /// Proposes some operations.
    fn propose(presentation: &mut Presentation, label: &str, operations: Vec<Operation>) {
        let mut draft = Draft::of(&presentation.as_proposed().0);
        for operation in operations {
            draft.apply(operation).expect("applies");
        }
        editor(presentation).propose(label, &draft, &Selection::Nothing).expect("proposed");
    }

    /// The words of a text box.
    fn said(element: &Element) -> String {
        element.kind.text(&Part::Paragraph(0)).expect("a text").to_plain()
    }

    /// The names of the slides, in order.
    fn names(presentation: &Presentation) -> Vec<&str> {
        presentation.slides().iter().map(|slide| slide.attrs.name.as_str()).collect()
    }

    /// Decides everything.
    fn decide_all(presentation: &mut Presentation, decision: Decision) -> Result<Change, EditError> {
        editor(presentation).decide(&Selection::Nothing, None, decision)
    }

    #[test]
    fn a_proposal_changes_nothing_until_it_is_accepted() {
        let mut presentation = talk();
        let before = presentation.clone();
        let first = element(&presentation, 0, 0);
        propose(&mut presentation, "Warmer", vec![typed(first, "Warm ")]);
        assert_eq!(presentation.slides(), before.slides());
        assert_eq!(presentation.review.proposals[0].author, "Helper");
        let mut refused = presentation.clone();
        decide_all(&mut refused, Decision::Reject).expect("dropped");
        assert_eq!(refused, before);
        let change = decide_all(&mut presentation, Decision::Accept).expect("made");
        assert_eq!(said(&presentation.slides()[0].elements[0]), "Warm Tides one");
        assert!(presentation.review.proposals.is_empty());
        presentation.apply_all(change.undo).expect("undone");
        assert_eq!(presentation.review.proposals.len(), 1);
    }

    #[test]
    fn what_the_person_changed_since_is_kept_unless_it_is_the_same_element() {
        let mut presentation = talk();
        let (first, second) = (element(&presentation, 0, 0), element(&presentation, 0, 1));
        propose(&mut presentation, "Warmer", vec![typed(first, "Warm ")]);
        presentation.apply(typed(second, "Cold ")).expect("typed");
        let mut both = presentation.clone();
        decide_all(&mut both, Decision::Accept).expect("made");
        let labels: Vec<String> = both.slides()[0].elements.iter().map(said).collect();
        assert_eq!(labels, ["Warm Tides one", "Cold Tides two"]);
        presentation.apply(typed(first, "Icy ")).expect("typed");
        assert!(matches!(decide_all(&mut presentation, Decision::Accept), Err(EditError::Stale(_))));
        assert_eq!(presentation.as_proposed().1.len(), 1);
    }

    #[test]
    fn slides_are_added_moved_and_removed_in_any_order_of_decision() {
        let mut presentation = talk();
        let (tides, moon) = (presentation.slides()[0].id, presentation.slides()[1].id);
        let mut draft = Draft::of(&presentation);
        for (at, name) in [(1, "A"), (2, "B")] {
            let new = draft.run(|copy| add_slide(copy, at, None)).expect("added");
            let attrs = SlideAttrs { name: name.into(), ..SlideAttrs::default() };
            draft.apply(Operation::SetSlideAttrs { slide: new, attrs }).expect("named");
        }
        draft.apply(Operation::RemoveSlide { slide: moon }).expect("removed");
        draft.apply(Operation::MoveSlide { slide: tides, to: 3 }).expect("moved");
        assert_eq!(names(draft.presentation()), ["A", "B", "Sun", "Tides"]);
        editor(&mut presentation).propose("Rework", &draft, &Selection::Nothing).expect("proposed");
        assert_eq!(names(&presentation), ["Tides", "Moon", "Sun"]);
        assert_eq!(names(&presentation.as_proposed().0), ["A", "B", "Sun", "Tides"]);
        // The other way round, one by one: B finds its place without A.
        let ids: Vec<u64> = presentation.review.proposals.iter().rev().map(|one| one.id).collect();
        for id in ids {
            editor(&mut presentation).decide(&Selection::Nothing, Some(&[id]), Decision::Accept).expect("made");
        }
        assert_eq!(names(&presentation), ["A", "B", "Sun", "Tides"]);
    }

    #[test]
    fn a_second_proposal_builds_on_the_first() {
        let mut presentation = talk();
        let (first, other) = (element(&presentation, 0, 0), element(&presentation, 2, 0));
        propose(&mut presentation, "Warmer", vec![typed(first, "Warm ")]);
        propose(&mut presentation, "Other", vec![typed(other, "Hot ")]);
        propose(&mut presentation, "Warmest", vec![typed(first, "Very ")]);
        let labels: Vec<&str> = presentation.review.proposals.iter().map(|one| one.label.as_str()).collect();
        assert_eq!(labels, ["Warmest", "Other"]);
        decide_all(&mut presentation, Decision::Accept).expect("made");
        assert_eq!(said(&presentation.slides()[0].elements[0]), "Very Warm Tides one");
    }

    #[test]
    fn comments_and_proposals_are_written_and_read_back() {
        let mut presentation = talk();
        let (first, second) = (element(&presentation, 1, 1), presentation.slides()[1].id);
        let on = CommentOn { slide: Some(second), element: Some(first) };
        let (id, _) = editor(&mut presentation).add_comment(&Selection::Nothing, on, "Too dense").expect("added");
        editor(&mut presentation).reply(&Selection::Nothing, id, "Cut in two?").expect("answered");
        editor(&mut presentation).add_comment(&Selection::Nothing, CommentOn::default(), "Shorter").expect("added");
        propose(&mut presentation, "Warmer", vec![typed(first, "Warm ")]);
        propose(&mut presentation, "Order", vec![Operation::MoveSlide { slide: SlideId(1), to: 2 }]);
        let text = format::write(&presentation).expect("written");
        let mut read = format::read(&text, &std::collections::BTreeSet::new()).expect("read");
        assert_eq!(read, presentation.renumbered());
        assert_eq!(read.review.comments[0].on.element, Some(element(&read, 1, 1)));
        // The ids are new, and the proposal still knows its element.
        let own = element(&read, 1, 0);
        read.apply(typed(own, "New ")).expect("typed");
        decide_all(&mut read, Decision::Accept).expect("made");
        let labels: Vec<String> = read.slides()[0].elements.iter().map(said).collect();
        assert_eq!(labels, ["New Moon one", "Warm Moon two"]);
        assert_eq!(names(&read), ["Moon", "Sun", "Tides"]);
    }
}

//! The layout of two copies made one, option by option.

use decker_layout::Layout;

use crate::document::Document;
use crate::edit::Stamp;
use crate::layout_proposal::{written, LayoutProposal};
use crate::proposed_field::ProposedField;

/// What a change of theirs is called in the Review panel, when we changed the same option.
const LABEL: &str = "Same option changed by both";

/// Gives a document our layout with the options only they changed. An option both changed differently stays as ours,
/// and theirs waits as a proposal, like one of an assistant. Gives whether there is one.
pub(super) fn merge(document: &mut Document, copies: (&Document, &Document, &Document), stamp: &Stamp) -> bool {
    let (base, ours, theirs) = copies;
    let (old, own, their) = (written(&base.layout), written(&ours.layout), written(&theirs.layout));
    let ours_changed = ProposedField::between(&old, &own);
    let is_ours = |change: &ProposedField| {
        ours_changed.iter().any(|own| own.path.starts_with(&change.path) || change.path.starts_with(&own.path))
    };
    let (clashing, free): (Vec<_>, Vec<_>) = ProposedField::between(&old, &their).into_iter().partition(is_ours);
    let with = |changes: Vec<ProposedField>, layout: &Layout| {
        LayoutProposal { changes, ..LayoutProposal::default() }.over(layout)
    };
    // Together the options may make no layout: theirs then waits whole.
    let joined = with(free, &ours.layout);
    document.layout = joined.as_ref().unwrap_or(&ours.layout).clone();
    document.proposals = document.proposals_of_both(base, ours, theirs);
    if joined.is_err() {
        return propose(document, &theirs.layout, stamp);
    }
    // Theirs of the options both changed, whatever we made of them.
    let now = written(&document.layout);
    let value = |change: &ProposedField| change.path.iter().try_fold(&now, |inside, name| inside.get(name)).cloned();
    let clashing = clashing.into_iter().map(|change| ProposedField { before: value(&change), ..change }).collect();
    match with(clashing, &document.layout) {
        Ok(wanted) => propose(document, &wanted, stamp),
        Err(_) => propose(document, &theirs.layout, stamp),
    }
}

/// Has another layout wait for a decision, unless it is the one there is.
fn propose(document: &mut Document, wanted: &Layout, stamp: &Stamp) -> bool {
    let changes = ProposedField::between(&written(&document.layout), &written(wanted));
    if changes.is_empty() {
        return false;
    }
    let id = document.proposals.iter().map(|one| one.id).max().unwrap_or(0) + 1;
    let (author, date) = (stamp.author.clone(), stamp.date.clone());
    document.proposals.push(LayoutProposal {
        id,
        label: LABEL.to_string(),
        author,
        date,
        changes,
        ..LayoutProposal::default()
    });
    true
}

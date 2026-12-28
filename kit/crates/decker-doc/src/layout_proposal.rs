//! Changes of the layout of a document that wait for a decision.
//!
//! The words an assistant proposes are tracked changes, in the text. The layout has no text: what is
//! proposed for it is kept beside the document as the options that would change ([`ProposedField`]), by the
//! names they have in the header of the file. Its state is always the one agreed on, so that the pages and
//! every export need know nothing of a proposal.
//!
//! The options compared are those the file has: the template, and what differs from it. So a proposed
//! template keeps the options the person changed since.
//!
//! See `docs/dev/architecture/design-proposals.md`.

use decker_layout::unread::Unread;
use decker_layout::Layout;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::document::Document;
use crate::edit::Stamp;
use crate::proposed_field::{ChangedSince, ProposedField};

/// The option a window does not show: which version of the template, which comes with it.
const UNSEEN: &str = "base_version";

/// A change of the layout somebody proposed.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(default)]
pub struct LayoutProposal {
    /// What tells it from the others of this document.
    pub id: u64,
    /// What it does, in the words of who proposed it: "Set in two columns".
    pub label: String,
    /// Who proposed it.
    pub author: String,
    /// When, as an ISO 8601 date and time in UTC.
    pub date: String,
    /// The options that would change.
    pub changes: Vec<ProposedField>,
    /// The fields decker does not know, to be written again.
    #[serde(flatten, with = "decker_layout::unread::among")]
    #[ts(skip)]
    #[schemars(skip)]
    pub unread: Unread,
}

/// A proposal as a window shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct ProposedLayout {
    /// The proposal. The values of its changes are those the pages have and would have, where the file only
    /// says what differs from the template.
    pub proposal: LayoutProposal,
    /// Whether it can no longer be accepted: one of its options was changed since.
    pub stale: bool,
}

/// The options of a layout as the file has them.
pub(crate) fn written(layout: &Layout) -> Value {
    layout
        .to_table()
        .ok()
        .and_then(|table| serde_json::to_value(table).ok())
        .unwrap_or_else(|| Value::Object(Map::new()))
}

/// The value of an option of a layout, whether or not it is that of the template.
fn value_of(all: &Value, path: &[String]) -> Option<Value> {
    path.iter().try_fold(all, |inside, name| inside.get(name)).cloned()
}

/// Whether one of two options is the other, or holds it.
fn overlap(one: &ProposedField, other: &ProposedField) -> bool {
    one.path.starts_with(&other.path) || other.path.starts_with(&one.path)
}

impl LayoutProposal {
    /// A layout with this change made to it.
    ///
    /// # Errors
    ///
    /// [`ChangedSince`] when one of the options was changed since, or decker does not have the template.
    pub fn over(&self, layout: &Layout) -> Result<Layout, ChangedSince> {
        let mut options = written(layout);
        ProposedField::lay_all(&self.changes, &mut options)?;
        let table: toml::Table = serde_json::from_value(options).map_err(|_| ChangedSince)?;
        Layout::from_table(&table).map_err(|_| ChangedSince)
    }

    /// The proposal as a window shows it, beside the layout there is.
    fn shown(&self, layout: &Layout) -> ProposedLayout {
        let mut proposal = self.clone();
        proposal.changes.retain(|change| change.path != [UNSEEN]);
        let proposed = self.over(layout);
        let whole = |layout: &Layout| serde_json::to_value(layout).unwrap_or_default();
        if let Ok(proposed) = &proposed {
            let (now, then) = (whole(layout), whole(proposed));
            for change in &mut proposal.changes {
                change.before = value_of(&now, &change.path);
                change.to = value_of(&then, &change.path);
            }
        }
        ProposedLayout { proposal, stale: proposed.is_err() }
    }
}

impl Document {
    /// The changes proposed for the layout, as a window shows them.
    pub(crate) fn proposed_layouts(&self) -> Vec<ProposedLayout> {
        self.proposals.iter().map(|proposal| proposal.shown(&self.layout)).collect()
    }

    /// The proposals with one more, which would make the layout another. An option proposed again is taken
    /// out of the earlier ones: the last word counts.
    pub(crate) fn proposals_with(&self, wanted: &Layout, label: &str, stamp: &Stamp) -> Vec<LayoutProposal> {
        let mut proposals = self.proposals.clone();
        let changes = ProposedField::between(&written(&self.layout), &written(wanted));
        if changes.is_empty() {
            return proposals;
        }
        for earlier in &mut proposals {
            earlier.changes.retain(|old| !changes.iter().any(|new| overlap(old, new)));
        }
        let id = proposals.iter().map(|one| one.id).max().unwrap_or(0) + 1;
        proposals.retain(|earlier| !earlier.changes.is_empty());
        let (author, date) = (stamp.author.clone(), stamp.date.clone());
        proposals.push(LayoutProposal { id, label: label.to_string(), author, date, changes, unread: Unread::new() });
        proposals
    }

    /// Our proposals and those of a co-author that we do not have, without those that one of us decided since `base`,
    /// nor those that would change nothing any more.
    pub(crate) fn proposals_of_both(&self, base: &Document, ours: &Document, theirs: &Document) -> Vec<LayoutProposal> {
        let same =
            |one: &LayoutProposal, other: &LayoutProposal| LayoutProposal { id: other.id, ..one.clone() } == *other;
        let has = |document: &Document, one: &LayoutProposal| document.proposals.iter().any(|own| same(one, own));
        let mut all = ours.proposals.clone();
        all.retain(|one| !has(base, one) || has(theirs, one));
        for one in theirs.proposals.iter().filter(|one| !has(base, one)) {
            if !all.iter().any(|own| same(one, own)) {
                let id = all.iter().map(|own| own.id).max().unwrap_or(0) + 1;
                all.push(LayoutProposal { id, ..one.clone() });
            }
        }
        all.retain(|one| one.over(&self.layout).as_ref() != Ok(&self.layout));
        all
    }
}

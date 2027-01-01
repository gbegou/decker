//! The label of a block, or of a panel of a figure: given, changed or removed, with the
//! cross-references that use it.
//!
//! It promises that no reference is left pointing at nothing: a label that changes takes its
//! references along, and one that is still referred to is not removed. A label two things would
//! share is refused, with a message for the person who typed it ([`LabelError`]).

use decker_text::{InlineKind, Text};

use super::{Change, EditError, Editor};
use crate::block::{BlockId, BlockKind};
use crate::label::{label_fault, renamed, word_for};
use crate::operation::Operation;

/// Why a label cannot be changed as asked. Each message is for the person who typed it.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum LabelError {
    /// It has something that cannot be in a label.
    #[error("Could not change the label: \"{label}\" has {fault}. Use letters, digits and : . _ - only.")]
    Letters {
        /// The label asked for.
        label: String,
        /// What it has: "a space".
        fault: String,
    },
    /// It has a sign at an end, where a sentence would take it for punctuation.
    #[error("Could not change the label: \"{label}\" has {fault}. A label starts and ends with a letter or a digit.")]
    Ends {
        /// The label asked for.
        label: String,
        /// What it has: `":" at its end`.
        fault: String,
    },
    /// Something else has it.
    #[error("Could not change the label: another {kind} is labeled \"{label}\". Choose another label.")]
    Taken {
        /// The label asked for.
        label: String,
        /// What has it: "figure".
        kind: &'static str,
    },
    /// Something of another chapter has it, and only one chapter is open.
    #[error("Could not change the label: something in another chapter is labeled \"{label}\". Choose another label.")]
    Elsewhere {
        /// The label asked for.
        label: String,
    },
    /// Another chapter refers to it, and only one chapter is open.
    #[error("Could not change the label here: another chapter refers to \"{label}\". Change it in the main document.")]
    Referred {
        /// The label as it is.
        label: String,
    },
    /// It is the name of something else that is written `@name`.
    #[error("Could not change the label: \"{label}\" is {name}. Choose another label.")]
    Named {
        /// The label asked for.
        label: String,
        /// What it names already: "a citation key", "an acronym".
        name: &'static str,
    },
    /// It is to be removed, and cross-references use it.
    #[error("{}", in_use(*.0))]
    InUse(
        /// How many.
        usize,
    ),
}

/// The message for a label that cannot be removed, for this many cross-references.
fn in_use(count: usize) -> String {
    match count {
        1 => String::from("Could not remove the label: a cross-reference uses it. Change or delete it first."),
        _ => format!("Could not remove the label: {count} cross-references use it. Change or delete them first."),
    }
}

impl Editor<'_> {
    /// Gives a label to a block, or to a panel of a figure (`picture`, its rank), or takes
    /// it away with `None`. Every cross-reference to the old label follows, in captions,
    /// cells, notes and the abstract, in the same step of undo. It is not tracked: nothing
    /// that is printed changes.
    ///
    /// ```
    /// use decker_doc::edit::{Editor, Stamp};
    /// use std::collections::BTreeSet;
    ///
    /// let mut document = decker_doc::format::read("# One {#a}\n\nSee @a.\n", &BTreeSet::new())?;
    /// let block = document.blocks()[0].id;
    /// Editor::new(&mut document, Stamp::default()).set_label(block, None, Some("sec:one"))?;
    /// assert!(decker_doc::format::write(&document)?.ends_with("# One {#sec:one}\n\nSee @sec:one.\n"));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`EditError::Label`] when the label cannot be used, is that of something else, or is
    /// still referred to; [`EditError::NoBlock`] when there is no such block or panel.
    pub fn set_label(
        &mut self,
        block: BlockId,
        picture: Option<usize>,
        label: Option<&str>,
    ) -> Result<Change, EditError> {
        let old = self.label_of(block, picture)?;
        // An empty label is none.
        let label = label.filter(|label| !label.is_empty());
        if old.as_deref() == label {
            return self.commit("Change label", Vec::new(), None);
        }
        if let Some(label) = label {
            self.check_label(label)?;
        }
        let mut operations = vec![self.labeling(block, picture, label)?];
        // The cross-references stay with the block they point at. When two blocks had the
        // label, they point at the first: changing the second leaves them.
        let followed = old.as_deref().filter(|old| self.document.labeled(old) == Some((block, picture)));
        if let Some(old) = followed {
            operations.extend(self.following(old, label)?);
        }
        let name = match (&old, label) {
            (None, _) => "Add label",
            (Some(_), Some(_)) => "Rename label",
            (Some(_), None) => "Remove label",
        };
        self.commit(name, operations, None)
    }

    /// The label a block or a panel has.
    fn label_of(&self, block: BlockId, picture: Option<usize>) -> Result<Option<String>, EditError> {
        let found = self.find(block)?.1;
        match (picture, &found.kind) {
            (None, _) => Ok(found.attrs.label.clone()),
            (Some(rank), BlockKind::Figure(figure)) => {
                figure.pictures.get(rank).map(|picture| picture.label.clone()).ok_or(EditError::NoBlock(block))
            }
            _ => Err(EditError::NoBlock(block)),
        }
    }

    /// Refuses a label that cannot be used, or that something else has.
    fn check_label(&self, label: &str) -> Result<(), LabelError> {
        if let Some(fault) = label_fault(label) {
            let label = label.to_string();
            let at_an_end = fault.starts_with('"');
            return Err(if at_an_end {
                LabelError::Ends { label, fault }
            } else {
                LabelError::Letters { label, fault }
            });
        }
        let holder = self.document.labeled(label).and_then(|(block, _)| self.document.block(block));
        match holder {
            Some(block) => Err(LabelError::Taken { label: label.to_string(), kind: word_for(&block.kind) }),
            None => Ok(()),
        }
    }

    /// The operation that gives the label.
    fn labeling(&self, id: BlockId, picture: Option<usize>, label: Option<&str>) -> Result<Operation, EditError> {
        let block = self.find(id)?.1;
        let label = label.map(str::to_string);
        if let (Some(rank), BlockKind::Figure(figure)) = (picture, &block.kind) {
            let mut figure = figure.clone();
            if let Some(picture) = figure.pictures.get_mut(rank) {
                picture.label = label;
            }
            return Ok(Operation::SetKind { block: id, kind: BlockKind::Figure(figure) });
        }
        let mut attrs = block.attrs.clone();
        attrs.label = label;
        Ok(Operation::SetAttrs { block: id, attrs })
    }

    /// The operations that make the cross-references to `old` point to `label`. Refused
    /// when there are some and the label is to be removed.
    fn following(&self, old: &str, label: Option<&str>) -> Result<Vec<Operation>, LabelError> {
        let mut found = self.document.references_found();
        found.retain(|one| matches!(&one.inline.kind, InlineKind::Reference(reference) if reference.labels().any(|label| label == old)));
        let meta = &self.document.meta;
        let Some(label) = label else {
            let elsewhere = [&meta.title, &meta.summary].into_iter().filter_map(|text| renamed(text, old, "")).count();
            let count = found.len() + elsewhere;
            return if count == 0 { Ok(Vec::new()) } else { Err(LabelError::InUse(count)) };
        };
        let mut operations = Vec::new();
        for one in found {
            let mut inline = one.inline;
            if let InlineKind::Reference(reference) = &mut inline.kind {
                reference.labels_mut().filter(|one| *one == old).for_each(|one| *one = label.to_string());
            }
            // A reference is one place in its text: it is replaced by the changed one.
            operations.push(Operation::ReplaceText {
                block: one.at.block,
                part: one.at.part,
                start: one.at.offset,
                end: one.at.offset + 1,
                with: Text::from_inlines(vec![inline]),
            });
        }
        let (title, summary) = (renamed(&meta.title, old, label), renamed(&meta.summary, old, label));
        if title.is_some() || summary.is_some() {
            let mut meta = meta.clone();
            meta.title = title.unwrap_or(meta.title);
            meta.summary = summary.unwrap_or(meta.summary);
            operations.push(Operation::SetMetadata { meta: Box::new(meta) });
        }
        Ok(operations)
    }
}

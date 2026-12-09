//! Bookmarks made labels, and references tied to them.
//!
//! A cross-reference of Word points at a bookmark; the bookmark is in the block it
//! names (around "Figure 2" in a caption, around a heading's title). Once all blocks are
//! read, each block that has a bookmark something points at gets a label, and each
//! reference the label of its bookmark's block.
//!
//! decker's export names a bookmark after its label (`_Ref3_fig_tank` for `fig:tank`), so
//! the label comes back from the name ([`own_label`]); a bookmark of Word's own
//! (`_Ref123456789`) gets a label made from what its block is (`fig:1`). A reference
//! whose bookmark is in no block is the words it showed.

use std::collections::{BTreeSet, HashMap};

use decker_doc::BlockKind;
use decker_text::{Inline, InlineKind, Run, Text};

use super::fields::PENDING;
use super::Importer;

/// The beginnings of labels that decker writes with a colon (`fig:tank`), which the name
/// of a bookmark writes with `_`.
const PREFIXES: [&str; 11] = ["eq", "fig", "tab", "sec", "lst", "thm", "lem", "prop", "cor", "def", "rem"];

impl Importer<'_> {
    /// Gives labels to the blocks that have bookmarks pointed at, and ties references to
    /// them.
    pub(super) fn tie_labels(&mut self) {
        let mut referenced = BTreeSet::new();
        self.each_text(&mut |inline| {
            if let InlineKind::Reference(reference) = &inline.kind {
                if let Some((bookmark, _)) = pending(&reference.label) {
                    referenced.insert(bookmark.to_string());
                }
            }
        });
        // Copied, because the blocks are changed while it is read.
        let kept = self.kept.names.clone();
        let mut labels: HashMap<String, String> = HashMap::new();
        let mut taken: BTreeSet<String> = BTreeSet::new();
        for rank in 0..self.blocks.len() {
            let prefix = prefix(&self.blocks[rank].kind);
            for bookmark in self.blocks[rank].bookmarks.clone() {
                if let Some(label) = self.blocks[rank].attrs.label.clone() {
                    labels.insert(bookmark, label);
                    continue;
                }
                let Some(label) = new_label(&bookmark, prefix, &kept, &referenced, &mut taken) else { continue };
                self.blocks[rank].attrs.label = Some(label.clone());
                labels.insert(bookmark, label);
            }
            for (bookmark, panel) in self.blocks[rank].panels.clone() {
                let Some(label) = new_label(&bookmark, "fig", &kept, &referenced, &mut taken) else { continue };
                if let BlockKind::Figure(figure) = &mut self.blocks[rank].kind {
                    if let Some(picture) = figure.pictures.get_mut(panel) {
                        picture.label = Some(label.clone());
                    }
                }
                labels.insert(bookmark, label);
            }
        }
        let mut lost = false;
        self.each_text(&mut |inline| tie(inline, &labels, &mut lost));
        if lost {
            self.once(
                "docx.reference",
                "Some cross-references point at nothing of the document: their words are kept.",
            );
        }
    }

    /// Calls `work` on each element of each text of the document, inside notes too.
    fn each_text(&mut self, work: &mut impl FnMut(&mut Inline)) {
        for block in &mut self.blocks {
            for part in block.kind.parts() {
                if let Some(text) = block.kind.text_mut(&part) {
                    walk(text, work);
                }
            }
        }
        walk(&mut self.document.meta.title, work);
        walk(&mut self.document.meta.summary, work);
    }
}

/// Calls `work` on each element of a text, and of the notes in it.
fn walk(text: &mut Text, work: &mut impl FnMut(&mut Inline)) {
    let mut inlines = std::mem::take(text).into_inlines();
    for inline in &mut inlines {
        if let InlineKind::Note(note) = &mut inline.kind {
            walk(&mut note.content, work);
        }
        work(inline);
    }
    *text = Text::from_inlines(inlines);
}

/// Ties a reference to the label of its bookmark, or makes it the words it showed when
/// its bookmark names no block (and sets `lost`).
fn tie(inline: &mut Inline, labels: &HashMap<String, String>, lost: &mut bool) {
    let InlineKind::Reference(reference) = &mut inline.kind else { return };
    let Some((bookmark, shown)) = pending(&reference.label) else { return };
    match labels.get(bookmark) {
        Some(label) => reference.label = label.clone(),
        None => {
            *lost = true;
            let text = shown.to_string();
            inline.kind = InlineKind::Run(Run { text, style: decker_text::CharStyle::default() });
        }
    }
}

/// The bookmark and the words shown of a reference not tied yet.
fn pending(label: &str) -> Option<(&str, &str)> {
    label.strip_prefix(PENDING)?.split_once(PENDING)
}

/// The label of a bookmark: the one decker's export kept for it (`kept`) or named it
/// after, else one made from `prefix` when something points at it; `None` for a bookmark
/// nothing needs.
fn new_label(
    bookmark: &str,
    prefix: &str,
    kept: &HashMap<String, String>,
    referenced: &BTreeSet<String>,
    taken: &mut BTreeSet<String>,
) -> Option<String> {
    let base = match kept.get(bookmark).cloned().or_else(|| own_label(bookmark)) {
        Some(label) => label,
        None if referenced.contains(bookmark) => format!("{prefix}:1"),
        None => return None,
    };
    let mut label = base.clone();
    let mut rank = 2;
    while taken.contains(&label) {
        label = match base.strip_suffix(":1") {
            Some(head) => format!("{head}:{rank}"),
            None => format!("{base}-{rank}"),
        };
        rank += 1;
    }
    taken.insert(label.clone());
    Some(label)
}

/// The label decker's export named a bookmark after: `_Ref3_fig_tank` is `fig:tank`.
fn own_label(bookmark: &str) -> Option<String> {
    let rest = bookmark.strip_prefix("_Ref")?;
    let (rank, name) = rest.split_once('_')?;
    if rank.is_empty() || !rank.chars().all(|c| c.is_ascii_digit()) || name.is_empty() {
        return None;
    }
    for prefix in PREFIXES {
        if let Some(after) = name.strip_prefix(prefix).and_then(|rest| rest.strip_prefix('_')) {
            return Some(format!("{prefix}:{after}"));
        }
    }
    Some(name.to_string())
}

/// What a label made for a block starts with.
fn prefix(kind: &BlockKind) -> &'static str {
    match kind {
        BlockKind::Heading(_) => "sec",
        BlockKind::Figure(_) => "fig",
        BlockKind::Table(_) => "tab",
        BlockKind::Equation(_) => "eq",
        BlockKind::Code(_) => "lst",
        BlockKind::Theorem(_) => "thm",
        _ => "par",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bookmarks_of_decker_give_their_labels_back() {
        assert_eq!(own_label("_Ref3_fig_tank").as_deref(), Some("fig:tank"));
        assert_eq!(own_label("_Ref12_results").as_deref(), Some("results"));
        assert_eq!(own_label("_Ref123456789"), None);
        assert_eq!(own_label("_Toc3_x"), None);
        let mut taken = BTreeSet::new();
        let referenced: BTreeSet<String> = ["_Ref1".to_string(), "_Ref2".to_string()].into();
        assert_eq!(new_label("_Ref1", "fig", &HashMap::new(), &referenced, &mut taken).as_deref(), Some("fig:1"));
        assert_eq!(new_label("_Ref2", "fig", &HashMap::new(), &referenced, &mut taken).as_deref(), Some("fig:2"));
        assert_eq!(new_label("_Hlk5", "fig", &HashMap::new(), &referenced, &mut taken), None);
    }
}

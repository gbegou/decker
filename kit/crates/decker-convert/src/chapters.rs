//! The chapters of a source in several files, for the importers: a chapter that comes from a file
//! `\include{tank}` or `#include "tank.typ"` names is kept in a file of its own in the document too
//! (`docs/dev/architecture/chapters.md`).
//!
//! The files are put in their places before the source is read, as one text. Which heading comes from
//! which is told by its place in that text.

use std::collections::BTreeSet;
use std::ops::Range;

use decker_doc::edit::{Editor, Stamp};
use decker_doc::{is_chapter_file_name, same_file_key, BlockAttrs, BlockId, BlockKind, Document, Operation};

/// The folder the file of a chapter goes in when the source has it beside the main one.
const FOLDER: &str = "chapters";

/// A file that was put in a source: its name, without its extension, and where its text is, in bytes.
pub(crate) type Put = (String, Range<usize>);

/// The files put in a source, and those a chapter was found in.
#[derive(Debug, Default)]
pub(crate) struct Chapters {
    /// The files. Those inside another come after it.
    files: Vec<Put>,
    /// The names given already.
    taken: BTreeSet<String>,
}

impl Chapters {
    /// Those of a source with these files in it.
    pub(crate) fn of(files: &[Put]) -> Chapters {
        Chapters { files: files.to_vec(), taken: BTreeSet::new() }
    }

    /// Says in the blocks from the rank `from` on, read at `at` of the source, which file they are kept
    /// in, when one starts a chapter. The first chapter of a file has its name; the others have an empty
    /// one until [`name`] gives them theirs.
    pub(crate) fn keep(&mut self, at: usize, blocks: &mut [(BlockAttrs, BlockKind)], from: usize) {
        let inside = self.files.iter().rev().find(|(_, text)| text.contains(&at));
        let Some((file, _)) = inside else { return };
        for (attrs, kind) in blocks.iter_mut().skip(from) {
            let BlockKind::Heading(heading) = kind else { continue };
            if heading.level != 1 || attrs.continues {
                continue;
            }
            let file = file.trim_start_matches("./");
            let own = if file.contains('/') { format!("{file}.md") } else { format!("{FOLDER}/{file}.md") };
            let free = is_chapter_file_name(&own) && self.taken.insert(same_file_key(&own));
            heading.file = Some(if free { own } else { String::new() });
        }
    }
}

/// Gives a name to the files of the chapters that have none of their own: the second of a source file, or
/// one whose file is out of the folder.
pub(crate) fn name(document: &mut Document) {
    let unnamed: Vec<(BlockId, BlockKind)> = document
        .blocks()
        .iter()
        .filter_map(|block| match &block.kind {
            BlockKind::Heading(heading) if heading.file.as_deref() == Some("") => {
                let without = decker_doc::Heading { file: None, ..heading.clone() };
                Some((block.id, BlockKind::Heading(without)))
            }
            _ => None,
        })
        .collect();
    for (block, kind) in &unnamed {
        // The block was just found: changing it cannot fail.
        let _ = document.apply(Operation::SetKind { block: *block, kind: kind.clone() });
    }
    for (block, _) in unnamed {
        // One that is no chapter (it is among the lists of the end) stays in the main file.
        let _ = Editor::new(document, Stamp::default()).keep_in_files(&[block]);
    }
}

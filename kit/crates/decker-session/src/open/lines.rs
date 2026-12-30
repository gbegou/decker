//! At which line of which file each block is, for what the command line says of it.
//!
//! A document read from a file does not keep its lines, and a file written by hand is not as decker writes it. So each
//! block is looked for by its first words, in order: what is found is where the words are, and a block that is not
//! found has no line.

use std::collections::BTreeMap;

use decker_doc::BlockId;

use super::OpenDocument;
use crate::on_disk::main_name;

/// The line of `lines`, from the rank `from` on, that starts as `wanted` does. A paragraph can be cut anywhere in a
/// file written by hand, so the shorter of the two decides.
fn found(lines: &[&str], from: usize, wanted: &str) -> Option<usize> {
    /// Fewer letters than this could be the start of anything, unless they are the whole line.
    const ENOUGH: usize = 12;
    let starts = |line: &str| {
        line == wanted
            || (wanted.len() >= ENOUGH && line.starts_with(wanted))
            || (line.len() >= ENOUGH && wanted.starts_with(line))
    };
    (from..lines.len()).find(|rank| starts(lines[*rank].trim()))
}

impl OpenDocument {
    /// The file of each block, from the folder of the document, and its line there, counted from 1. The blocks whose
    /// line is not known are left out.
    pub fn lines(&self) -> BTreeMap<BlockId, (String, usize)> {
        let Ok((text, places)) = decker_doc::format::write_placed(&self.document) else { return BTreeMap::new() };
        let main = self.chapter_alone().map_or_else(|| main_name(&self.folder), String::from);
        let mut files = vec![main.clone(); self.document.blocks().len()];
        if self.chapter_alone().is_none() {
            for chapter in self.document.chapter_files() {
                files[chapter.blocks].fill(chapter.file.to_string());
            }
        }
        // Each file, with the rank of the line the last block was found at.
        let mut read: BTreeMap<&str, (String, usize)> = BTreeMap::new();
        let mut all = BTreeMap::new();
        for (block, file) in self.document.blocks().iter().zip(&files) {
            let (source, from) = read
                .entry(file)
                .or_insert_with(|| (std::fs::read_to_string(self.folder.path().join(file)).unwrap_or_default(), 0));
            let place = places.iter().find(|(id, _)| *id == block.id).and_then(|(_, place)| text.get(place.clone()));
            let first = place.and_then(|words| words.lines().find(|line| !line.trim().is_empty())).map(str::trim);
            let lines: Vec<&str> = source.lines().collect();
            if let Some(rank) = first.and_then(|first| found(&lines, *from, first)) {
                *from = rank + 1;
                all.insert(block.id, (file.clone(), rank + 1));
            }
        }
        all
    }
}

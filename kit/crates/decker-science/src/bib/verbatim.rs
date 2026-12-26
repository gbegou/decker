//! Entries copied between files as the text they were written in, and the question
//! whether two entries are the same work.
//!
//! The library and a document's file are two `.bib` files that share entries. Copying
//! an entry from one to the other must lose nothing (a field this program does not know, a
//! comment inside the entry, the owner's layout), so the text of the entry travels as it is
//! ([`BibSource::entry_text`], [`BibSource::put_text`]). Deciding whether the two copies of a
//! key still agree is [`same_entry`], which ignores the order of the fields and how much
//! white space is in them.
//!
//! ```
//! use decker_science::bib::BibSource;
//!
//! let library = BibSource::parse("@misc{a,\n\tnote = {kept},\n\tkeywords = {x}\n}\n");
//! let mut mine = BibSource::parse("");
//! let text = library.entry_text("a").expect("the library has it");
//! assert_eq!(mine.put_text(text)?, "a");
//! assert_eq!(mine.text(), text.to_string() + "\n");
//! # Ok::<(), decker_science::BibError>(())
//! ```

use super::parse::{scan, Scanned};
use super::personal::is_private;
use super::source::{BibSource, Piece};
use super::{BibEntry, BibError};

/// Whether two entries are the same: one key, and [the same content](same_content).
pub fn same_entry(a: &BibEntry, b: &BibEntry) -> bool {
    a.key == b.key && same_content(a, b)
}

/// Whether two entries say the same, under whatever keys: the same type and fields, whatever the
/// order of the fields and the spacing inside their values. What a person keeps for themselves (their
/// summary, their file) does not count: a document has the entry without it.
pub fn same_content(a: &BibEntry, b: &BibEntry) -> bool {
    let squeeze = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let fields = |entry: &BibEntry| {
        let mut fields: Vec<(String, String)> =
            entry.fields.iter().map(|field| (field.name.clone(), squeeze(&field.value))).collect();
        fields.retain(|(name, value)| !value.is_empty() && !is_private(name));
        fields.sort();
        fields
    };
    a.kind == b.kind && fields(a) == fields(b)
}

impl BibSource {
    /// The text of the entry `key`, exactly as written in the file.
    pub fn entry_text(&self, key: &str) -> Option<&str> {
        self.pieces.iter().find_map(|piece| match piece {
            Piece::Entry { source, read } if read.entry.key == key => Some(source.as_str()),
            _ => None,
        })
    }

    /// Puts an entry given as text into the file: in the place of the entry of the same key
    /// when there is one, else at the end. The text is kept as it is. Returns its key.
    ///
    /// # Errors
    ///
    /// [`BibError::NoSuchKey`] (with an empty key) when the text holds no entry.
    pub fn put_text(&mut self, text: &str) -> Result<String, BibError> {
        let found = scan(text).into_iter().find_map(|piece| match piece {
            Scanned::Entry { source, read } => Some((source, read)),
            Scanned::Gap(_) => None,
        });
        let Some((source, read)) = found else { return Err(BibError::NoSuchKey(String::new())) };
        let key = read.entry.key.clone();
        match self.place_of(&key) {
            Some(at) => self.pieces[at] = Piece::Entry { source, read },
            None => self.append_text(source, read),
        }
        Ok(key)
    }

    /// The place of the first entry of key `key` among the pieces.
    fn place_of(&self, key: &str) -> Option<usize> {
        self.pieces.iter().position(|piece| matches!(piece, Piece::Entry { read, .. } if read.entry.key == key))
    }
}

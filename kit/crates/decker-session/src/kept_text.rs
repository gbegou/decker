//! Reading and writing a person's text file in the encoding it is in.
//!
//! A `.bib` file may be older than UTF-8. It is read as UTF-8 (with or without the mark some
//! Windows programs put first), else as Windows-1252, the encoding of old files of Western
//! languages, and written back the same way: another program of the person may expect it. A
//! character the old encoding does not have is refused, never replaced by a question mark.

use std::path::Path;

use crate::settings::{write_bytes, SettingsError};

/// How the text of a file is written as bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Encoding {
    /// UTF-8.
    #[default]
    Utf8,
    /// UTF-8 with a byte order mark first.
    Utf8Marked,
    /// Windows-1252, of which Latin-1 is nearly a part.
    Western,
}

/// What Windows-1252 has in the bytes 0x80 to 0x9F; the five it leaves empty stand for
/// themselves, so that every file comes back byte for byte.
const WESTERN: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’',
    '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
];

/// The mark that says UTF-8.
const MARK: &[u8] = &[0xEF, 0xBB, 0xBF];

impl Encoding {
    /// The text of some bytes, and how they were written.
    #[must_use]
    pub fn read(bytes: &[u8]) -> (String, Encoding) {
        let (rest, encoding) = match bytes.strip_prefix(MARK) {
            Some(rest) => (rest, Encoding::Utf8Marked),
            None => (bytes, Encoding::Utf8),
        };
        if let Ok(text) = std::str::from_utf8(rest) {
            return (text.to_string(), encoding);
        }
        let letter = |byte: &u8| match byte {
            0x80..=0x9F => WESTERN[usize::from(byte - 0x80)],
            _ => char::from(*byte),
        };
        (bytes.iter().map(letter).collect(), Encoding::Western)
    }

    /// The bytes of a text in this encoding.
    ///
    /// # Errors
    ///
    /// The first character the encoding does not have.
    pub fn write(self, text: &str) -> Result<Vec<u8>, char> {
        match self {
            Encoding::Utf8 => Ok(text.as_bytes().to_vec()),
            Encoding::Utf8Marked => Ok([MARK, text.as_bytes()].concat()),
            Encoding::Western => text
                .chars()
                .map(|c| match WESTERN.iter().position(|one| *one == c) {
                    // At most 31: it fits.
                    Some(at) => Ok(0x80 + at as u8),
                    None => u8::try_from(u32::from(c)).ok().filter(|byte| !(0x80..=0x9F).contains(byte)).ok_or(c),
                })
                .collect(),
        }
    }
}

/// Reads a text file.
///
/// # Errors
///
/// A sentence with the path and what the system says.
pub(crate) fn read(path: &Path) -> Result<(String, Encoding), String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(Encoding::read(&bytes))
}

/// Writes a text file, whole or not at all.
///
/// # Errors
///
/// A sentence: a character the encoding of the file does not have, or what the system says.
pub(crate) fn write(path: &Path, text: &str, encoding: Encoding) -> Result<(), String> {
    let bytes = encoding.write(text).map_err(|c| {
        format!(
            "{} is an old file (Windows-1252), which cannot hold “{c}”. Nothing was written. Convert the file to \
             UTF-8 first, or write the character as a LaTeX command.",
            path.display()
        )
    })?;
    write_bytes(path, &bytes).map_err(|error: SettingsError| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_byte_comes_back_in_the_encoding_it_had() {
        let all: Vec<u8> = (0..=255).collect();
        for bytes in [&b"caf\xc3\xa9"[..], b"\xef\xbb\xbfcaf\xc3\xa9", b"caf\xe9 \x80 \x81", &all] {
            let (text, encoding) = Encoding::read(bytes);
            assert_eq!(encoding.write(&text).as_deref(), Ok(bytes), "{encoding:?}");
        }
        assert_eq!(Encoding::read(b"\x93caf\xe9\x94").0, "“café”");
    }

    #[test]
    fn a_character_an_old_file_cannot_hold_is_refused_and_the_file_stays() {
        let place = tempfile::tempdir().expect("a folder");
        let path = place.path().join("old.bib");
        std::fs::write(&path, b"caf\xe9").expect("written");
        let refused = write(&path, "caf\u{e9} \u{3b1}", Encoding::Western).expect_err("no alpha");
        assert!(refused.contains('α') && refused.contains("Nothing was written"), "{refused}");
        assert_eq!(std::fs::read(&path).expect("read"), b"caf\xe9");
    }
}

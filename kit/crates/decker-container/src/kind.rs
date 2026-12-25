//! What a decker file holds, and how it says so.
//!
//! The first entry of the archive is a short text, `.decker`, that says what the file is
//! and which format it follows, so that a program can tell a decker document from any
//! other zip without unpacking it:
//!
//! ```text
//! decker-file 1 document
//! ```
//!
//! The words are the magic word, the format number and the kind. A later format that only
//! adds words at the end is still read by this one; a format with a higher number is
//! refused with a sentence that says to update decker.

/// The extension of a decker Write document.
pub const DOCUMENT_EXTENSION: &str = "dkw";

/// The extension of a decker Stage presentation.
pub const PRESENTATION_EXTENSION: &str = "dks";

/// The extension of a file of layouts: the layouts and the themes of a presentation, without its slides.
pub const LAYOUTS_EXTENSION: &str = "dkl";

/// The highest format number this version of decker reads: a presentation painted with the colors
/// of its theme by their names.
pub const FORMAT: u32 = 3;

/// The format of a document whose chapters are in files of their own.
pub(crate) const CHAPTERS_FORMAT: u32 = 2;

/// The first format, which everything else is written in.
pub(crate) const FIRST_FORMAT: u32 = 1;

/// The name of the first entry of the archive.
pub(crate) const HEADER_ENTRY: &str = ".decker";

/// The first word of the first entry.
const MAGIC: &str = "decker-file";

/// What a file holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A document: its folder holds `document.md`.
    Document,
    /// A presentation: its folder holds `presentation.toml`.
    Presentation,
    /// The layouts and themes of a presentation, to give to others: its folder holds a
    /// `presentation.toml` without slides.
    Layouts,
}

impl Kind {
    /// The extension of files of this kind, without the dot.
    ///
    /// ```
    /// use decker_container::Kind;
    /// assert_eq!(Kind::Document.extension(), "dkw");
    /// assert_eq!(Kind::Presentation.extension(), "dks");
    /// ```
    pub fn extension(self) -> &'static str {
        match self {
            Kind::Document => DOCUMENT_EXTENSION,
            Kind::Presentation => PRESENTATION_EXTENSION,
            Kind::Layouts => LAYOUTS_EXTENSION,
        }
    }

    /// The kind a path's ending says, whatever the letters' case; `None` for any other
    /// ending.
    ///
    /// ```
    /// use decker_container::Kind;
    /// use std::path::Path;
    /// assert_eq!(Kind::of_path(Path::new("Thèse finale.DKW")), Some(Kind::Document));
    /// assert_eq!(Kind::of_path(Path::new("talk.dks")), Some(Kind::Presentation));
    /// assert_eq!(Kind::of_path(Path::new("talk")), None);
    /// ```
    pub fn of_path(path: &std::path::Path) -> Option<Kind> {
        let extension = path.extension()?.to_string_lossy().to_lowercase();
        [Kind::Document, Kind::Presentation, Kind::Layouts].into_iter().find(|kind| kind.extension() == extension)
    }

    /// The name of the file that holds the text.
    pub(crate) fn main(self) -> &'static str {
        match self {
            Kind::Document => "document.md",
            Kind::Presentation | Kind::Layouts => "presentation.toml",
        }
    }

    /// The word the first entry uses for this kind.
    fn word(self) -> &'static str {
        match self {
            Kind::Document => "document",
            Kind::Presentation => "presentation",
            Kind::Layouts => "layouts",
        }
    }
}

/// The text of the first entry for a kind, in a format.
pub(crate) fn header(kind: Kind, format: u32) -> String {
    format!("{MAGIC} {format} {}\n", kind.word())
}

/// Whether the text of a document names files of chapters: `::: {.chapter file="tank.md"}`. It is
/// only looked for in the letters: this crate does not read documents, and a formula or a program
/// that says the same costs no more than a format number that is too careful.
pub(crate) fn names_chapters(text: &str) -> bool {
    text.lines().any(|line| line.starts_with(":::") && line.contains(".chapter") && line.contains("file="))
}

/// The names a color of the theme has in a presentation (`fill = "accent"`). A decker that does not
/// know them says that a color is wrong.
const ROLES: [&str; 9] = ["text", "background", "accent", "quiet", "color1", "color2", "color3", "color4", "color5"];

/// Whether the text of a presentation names a color of its theme, or gives the theme one that the
/// first decker does not know. Looked for in the letters, as [`names_chapters`] does.
pub(crate) fn names_roles(text: &str) -> bool {
    let named = |rest: &str| ROLES.iter().any(|role| rest.strip_prefix(role).is_some_and(|end| end.starts_with('"')));
    text.lines().any(|line| {
        // A color stands after a key (`fill = "accent"`), or in a text (`{color="accent"}`), where the
        // quotes may be escaped.
        let line = line.replace([' ', '\\'], "");
        let key = |key: &str| line.match_indices(key).any(|(at, _)| named(&line[at + key.len()..]));
        let painted = ["fill=\"", "color=\"", "highlight=\"", "background=\""];
        line.starts_with("quiet=") || painted.iter().any(|one| key(one))
    })
}

/// What a first entry says: the format number and the kind. `None` when it is not a decker
/// header at all.
pub(crate) fn read_header(text: &str) -> Option<(u32, Kind)> {
    let mut words = text.split_whitespace();
    if words.next()? != MAGIC {
        return None;
    }
    let format = words.next()?.parse().ok()?;
    let kind = match words.next()? {
        "document" => Kind::Document,
        "presentation" => Kind::Presentation,
        "layouts" => Kind::Layouts,
        _ => return None,
    };
    Some((format, kind))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_header_is_read_back_and_later_words_are_ignored() {
        assert_eq!(read_header(&header(Kind::Presentation, FORMAT)), Some((FORMAT, Kind::Presentation)));
        assert_eq!(read_header(&header(Kind::Layouts, FORMAT)), Some((FORMAT, Kind::Layouts)));
        assert_eq!(read_header("decker-file 2 document and more\n"), Some((2, Kind::Document)));
        assert_eq!(read_header("PK 1 document"), None);
        assert_eq!(read_header("decker-file one document"), None);
        assert_eq!(read_header("decker-file 1 poem"), None);
    }
}

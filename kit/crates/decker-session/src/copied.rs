//! What a person chooses of a file.

/// An edition, and other values than its own. An edition alone turns into one.
#[derive(Debug, Clone, Copy, Default)]
pub struct CopyOf<'a> {
    /// The id of the edition; `None` or empty for the one used by itself, which the kind of file says for slides.
    pub edition: Option<&'a str>,
    /// The file of the values; `None` for that of the edition.
    pub values: Option<&'a str>,
}

impl<'a> From<Option<&'a str>> for CopyOf<'a> {
    fn from(edition: Option<&'a str>) -> CopyOf<'a> {
        CopyOf { edition, values: None }
    }
}

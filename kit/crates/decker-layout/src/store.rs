//! How a layout is saved: as what differs from its base.
//!
//! A document does not store its whole layout, only the options that are not those of the
//! base it started from, with the name and the version of that base:
//!
//! ```toml
//! [layout]
//! base = "JFM"
//! base_version = 1
//!
//! [layout.text]
//! size = "11pt"
//! ```
//!
//! The file stays short and says what the author chose. Reading puts the options back on
//! top of the base.

use toml::{Table, Value};

use crate::bases::base;
use crate::limits::Refused;
use crate::model::Layout;
use crate::unread;

/// Why a layout could not be read or written.
#[derive(Debug, thiserror::Error)]
pub enum LayoutError {
    /// The layout names a base decker does not have: it comes from a newer decker, or the
    /// name is misspelled.
    #[error("there is no base layout named `{name}` in version {version}")]
    UnknownBase {
        /// The name asked for.
        name: String,
        /// The version asked for.
        version: u32,
    },
    /// An option has a value that cannot be read.
    #[error("the layout cannot be read: {0}")]
    Invalid(#[from] toml::de::Error),
    /// The layout could not be put in TOML.
    #[error("the layout cannot be written: {0}")]
    Unwritable(#[from] toml::ser::Error),
}

impl Layout {
    /// The layout as it is saved: the name and version of its base, then the options that
    /// differ from it, group by group.
    ///
    /// # Errors
    ///
    /// [`LayoutError::UnknownBase`] if the layout names a base decker does not have.
    ///
    /// ```
    /// use decker_layout::{Layout, Length};
    ///
    /// let mut layout = Layout::default();
    /// layout.text.size = Length::points_of(12.0);
    /// let saved = toml::to_string(&layout.to_table()?).expect("a table is written");
    /// assert_eq!(saved, "base = \"A4 article\"\nbase_version = 1\n\n[text]\nsize = \"12pt\"\n");
    /// assert_eq!(Layout::from_table(&layout.to_table()?)?, layout);
    /// # Ok::<(), decker_layout::LayoutError>(())
    /// ```
    pub fn to_table(&self) -> Result<Table, LayoutError> {
        let mut own = Table::try_from(self)?;
        own.remove("unread");
        let of_base = Table::try_from(self.with_these_kinds(self.known_base()?))?;
        let mut saved = Table::new();
        // The base is always said, even though it never differs from itself.
        saved.insert("base".into(), Value::String(self.base.clone()));
        saved.insert("base_version".into(), Value::Integer(i64::from(self.base_version)));
        saved.extend(difference(&of_base, &own));
        drop_empty(&mut saved);
        overlay(&mut saved, &unread::table(&self.unread));
        Ok(saved)
    }

    /// Reads a layout from what was saved: the options written, on top of those of the
    /// base named. A table that names no base is on top of the default one.
    ///
    /// # Errors
    ///
    /// [`LayoutError::UnknownBase`] if decker does not have the base;
    /// [`LayoutError::Invalid`] if an option has a value that cannot be read.
    pub fn from_table(saved: &Table) -> Result<Layout, LayoutError> {
        Layout::from_table_checked(saved).map(|(layout, _)| layout)
    }

    /// As [`Layout::from_table`], with the values that cannot be used, such as a page 0 points
    /// wide: those of the base are in their place (see `limits.rs`).
    ///
    /// # Errors
    ///
    /// The same as [`Layout::from_table`].
    ///
    /// An option decker does not know is kept in [`Layout::unread`], and told in the Problems panel.
    pub fn from_table_checked(saved: &Table) -> Result<(Layout, Vec<Refused>), LayoutError> {
        // Read alone, the table gives the name of the base (and the default options).
        let (named, _) = unread::read::<Layout>(saved.clone())?;
        let base = named.known_base()?;
        let mut whole = Table::try_from(base)?;
        overlay(&mut whole, saved);
        let (mut layout, unread) = unread::read::<Layout>(whole)?;
        layout.unread = unread;
        let refused = layout.keep_within_limits(base);
        Ok((layout, refused))
    }

    /// The base with an entry for each kind that has one here, with nothing in it: a kind is then saved as the options
    /// it changes, as every other group is.
    fn with_these_kinds(&self, base: &Layout) -> Layout {
        let mut base = base.clone();
        for kind in self.captions.kinds.keys() {
            base.captions.kinds.entry(kind.clone()).or_default();
        }
        for kind in self.references.kinds.keys() {
            base.references.kinds.entry(kind.clone()).or_default();
        }
        base
    }

    /// The base this layout names.
    fn known_base(&self) -> Result<&'static Layout, LayoutError> {
        base(&self.base, self.base_version)
            .ok_or_else(|| LayoutError::UnknownBase { name: self.base.clone(), version: self.base_version })
    }
}

/// What is in `new` and not the same in `old`: the entries that differ, and inside the
/// tables both have, only what differs there.
fn difference(old: &Table, new: &Table) -> Table {
    let mut changed = Table::new();
    for (key, value) in new {
        match (old.get(key), value) {
            (Some(same), _) if same == value => {}
            (Some(Value::Table(old_inner)), Value::Table(new_inner)) => {
                changed.insert(key.clone(), Value::Table(difference(old_inner, new_inner)));
            }
            _ => {
                changed.insert(key.clone(), value.clone());
            }
        }
    }
    changed
}

/// Takes out the tables with nothing in them: kinds whose options are all those of the document.
fn drop_empty(table: &mut Table) {
    for (_, value) in table.iter_mut() {
        if let Value::Table(inner) = value {
            drop_empty(inner);
        }
    }
    table.retain(|_, value| !matches!(value, Value::Table(inner) if inner.is_empty()));
}

/// Puts the entries of `over` in `under`, going inside the tables both have.
pub(crate) fn overlay(under: &mut Table, over: &Table) {
    for (key, value) in over {
        match (under.get_mut(key), value) {
            (Some(Value::Table(under_inner)), Value::Table(over_inner)) => overlay(under_inner, over_inner),
            _ => {
                under.insert(key.clone(), value.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bases::bases;
    use crate::length::Length;

    #[test]
    fn a_base_is_saved_as_its_name_alone() {
        for base in bases() {
            let saved = base.to_table().unwrap();
            assert_eq!(saved.len(), 2, "{}: {saved:?}", base.base);
            assert_eq!(&Layout::from_table(&saved).unwrap(), base);
        }
    }

    #[test]
    fn only_what_differs_from_the_base_is_saved() {
        let mut layout = crate::bases::newest_base("JFM").unwrap().clone();
        layout.page.margins.left = Length::mm(30.0);
        layout.text.paragraph_spacing = Some(0.8);
        layout.running.header.center = String::new();
        // Tables are compared, not their text: the order of the groups in the text depends
        // on how the `toml` crate is built.
        let expected: Table = "\
base = \"JFM\"
base_version = 1

[page.margins]
left = \"30mm\"

[running.header]
center = \"\"

[text]
paragraph_spacing = 0.8
"
        .parse()
        .unwrap();
        assert_eq!(layout.to_table().unwrap(), expected);
        assert_eq!(Layout::from_table(&layout.to_table().unwrap()).unwrap(), layout);
    }

    #[test]
    fn a_layout_with_an_unknown_base_is_refused_and_an_unknown_option_is_kept() {
        let table = |text: &str| text.parse::<Table>().unwrap();
        let unknown = Layout::from_table(&table("base = \"Nature\"")).unwrap_err();
        assert_eq!(unknown.to_string(), "there is no base layout named `Nature` in version 1");
        // A newer decker, or a slip: it changes nothing, and it is written again where it was.
        let newer = "base = \"JFM\"\nbase_version = 1\ngutter = true\n[page]\ncolums = 2\n[print]\n\"a b\" = [1]";
        let layout = Layout::from_table(&table(newer)).unwrap();
        let named: Vec<(&str, &str)> = layout.unread.iter().map(|(name, value)| (&name[..], &value[..])).collect();
        assert_eq!(named, [("gutter", "true"), ("page.colums", "2"), ("print", "{ \"a b\" = [1] }")]);
        assert_eq!(layout.to_table().unwrap(), table(newer));
        assert_eq!(Layout { unread: Default::default(), ..layout }, *crate::bases::newest_base("JFM").unwrap());
        let wrong = Layout::from_table(&table("[page]\ncolumns = \"two\"")).unwrap_err().to_string();
        assert!(wrong.contains("page.columns"), "{wrong}");
        assert_eq!(Layout::from_table(&Table::new()).unwrap(), Layout::default());
    }
}

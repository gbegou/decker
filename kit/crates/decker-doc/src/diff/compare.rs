//! What changed from a version of a document to a later one, to be read and not decided.
//!
//! The changes are found as those of a co-author are (see [`merge()`]): the version stands for the text both started
//! from and for ours, the later one for theirs. So a row added to a table is one row marked, and not the table twice.
//! Each change is then signed by the person who made it (`signed.rs`).
//!
//! The title block and the layout cannot hold a tracked change in the file. They are listed in [`Comparison::title`]
//! and [`Comparison::layout`], and whoever typesets the result marks the lines that are printed.

use decker_layout::Layout;
use serde::Serialize;
use ts_rs::TS;

use super::merge::{merge, Merged};
use super::signed::{self, NOBODY};
use super::words::diff_text;
use crate::difference::DifferenceOf;
use crate::document::Document;
use crate::edit::Stamp;
use crate::format::field;
use crate::layout_proposal::written;
use crate::meta::Metadata;
use crate::proposed_field::ProposedField;

/// The lines of the title block that are compared, by their names in the header of the file. The title and the abstract
/// are texts: they show their changes themselves.
const LINES: [&str; 7] = ["authors", "keywords", "date", "language", "hide_authors", "editions", "tags"];

/// A version of a document, between the one it is compared with and the present.
#[derive(Debug, Clone)]
pub struct VersionState {
    /// The document as it was.
    pub document: Document,
    /// Who saved it, and when.
    pub stamp: Stamp,
    /// The versions it was made from, by their rank in the list; two when changes were received.
    pub parents: Vec<usize>,
}

/// A line of the title block that changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct TitleChange {
    /// Its name in the header of the file: `date`.
    pub name: String,
    /// What it was, as the header has it; `None` when it was not there.
    pub before: Option<String>,
    /// What it is; `None` when it is gone.
    pub after: Option<String>,
    /// Who changed it.
    pub author: String,
}

/// What [`compare`] gives.
#[derive(Debug, Clone)]
pub struct Comparison {
    /// The later document, with what changed marked as tracked changes, in its title and its abstract as well.
    pub document: Document,
    /// The title block of the earlier one, to print what became of its lines.
    pub before_meta: Metadata,
    /// Its layout, for the running heads.
    pub before_layout: Layout,
    /// The lines of the title block that changed, but for the title and the abstract.
    pub title: Vec<TitleChange>,
    /// The options of the layout that changed.
    pub layout: Vec<ProposedField>,
    /// What moved, each in a sentence without its full stop.
    pub moved: Vec<String>,
}

/// Compares the first of `versions` with the last. Those between say who made each change: they are in order, each
/// after those it was made from. `None` when there is no version.
///
/// ```
/// use decker_doc::edit::Stamp;
/// use decker_doc::format::{read, write};
/// use decker_doc::VersionState;
///
/// let version = |text: &str, author: &str, parents: &[usize]| VersionState {
///     document: read(text, &std::collections::BTreeSet::new()).unwrap(),
///     stamp: Stamp { author: author.into(), date: String::new() },
///     parents: parents.to_vec(),
/// };
/// let versions = [
///     version("The tank is deep.\n", "Ana", &[]),
///     version("The long tank is deep.\n", "Ben", &[0]),
///     version("The long tank is shallow.\n", "Ana", &[1]),
/// ];
/// let compared = decker_doc::compare(&versions).unwrap();
/// assert_eq!(
///     write(&compared.document).unwrap(),
///     "The [long ]{.insertion author=\"Ben\"}tank is \
///      [deep]{.deletion author=\"Ana\"}[shallow]{.insertion author=\"Ana\"}.\n"
/// );
/// ```
pub fn compare(versions: &[VersionState]) -> Option<Comparison> {
    let (before, after) = (&versions.first()?.document, &versions.last()?.document);
    let mut earlier = before.clone();
    // They are compared line by line below.
    earlier.meta = after.meta.clone();
    earlier.layout = after.layout.clone();
    let unsigned = Stamp { author: NOBODY.to_string(), date: String::new() };
    let Merged { mut document, moved, .. } = merge(&earlier, &earlier, after, &unsigned);
    document.meta = after.meta.clone();
    document.meta.title = diff_text(&before.meta.title, &after.meta.title, NOBODY, "");
    document.meta.summary = diff_text(&before.meta.summary, &after.meta.summary, NOBODY, "");
    // The file made of it is called what the document is, without the words that are struck.
    let is_marked = before.meta.title != after.meta.title && !after.meta.title.is_empty();
    if document.meta.file.title.is_none() && is_marked {
        document.meta.file.title = Some(after.meta.title.to_plain());
    }
    document.proposals.clone_from(&after.proposals);
    document.differences.clone_from(&after.differences);
    signed::sign(&mut document, versions);

    let line = |document: &Document, name: &str| field::text(&document.meta, DifferenceOf::Title, name);
    let title = LINES.into_iter().filter_map(|name| {
        let (was, is) = (line(before, name), line(after, name));
        let author = signed::who(versions, |document| line(document, name)).author.clone();
        (was != is).then(|| TitleChange { name: name.to_string(), before: was, after: is, author })
    });
    Some(Comparison {
        title: title.collect(),
        layout: ProposedField::between(&written(&before.layout), &written(&after.layout)),
        moved,
        before_meta: before.meta.clone(),
        before_layout: before.layout.clone(),
        document,
    })
}

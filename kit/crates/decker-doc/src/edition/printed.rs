//! What a file is made from: a document, a chapter or a presentation as one edition has it.
//!
//! # Why this is a type
//!
//! A file must have nothing of what its edition leaves out: no block, no credit of a picture, no entry of the
//! bibliography, no symbol that only a hidden solution uses. The first exporters each had to remember to take all this
//! out, and each new one could forget some of it.
//!
//! [`Printed`] makes that a mistake the compiler finds. It is a small box around a [`Document`] or a presentation. In
//! Rust the fields of a type that are not marked `pub` can only be reached in the module that defines it, so the only
//! way to get a `Printed` is [`Printed::new`] (or `Presentation::printed`, for slides), which does all the leaving out
//! at once. A function that takes a `&Printed<Document>` can not be called with a `&Document`: whoever forgets the
//! edition reads "expected `&Printed<Document>`, found `&Document`" and the program is not built.
//!
//! `Printed<'a, T>` is read "a printed `T`". `T` is what is in the box, a document or a presentation. `'a` says that
//! the box may borrow the original instead of copying it, which it does when the edition leaves nothing out: such a file
//! costs no copy.
//!
//! # How to write a new exporter
//!
//! Take a `&Printed<Document>`, or a `&Printed<Presentation>`, and no other document beside it. Then:
//!
//! 1. Start from [`Printed::with_numbers`], where the formulas have the numbers of the named values. Only a file that
//!    Typst reads starts from [`Printed::with_names`], and must be given [`Printed::values`] too.
//! 2. Take the symbols and the acronyms from [`Printed::notations`]. Never read `notations.toml`.
//! 3. When the file has the bibliography beside it, leave out [`Printed::entries_left_out`]. In `decker-convert`,
//!    `Cleaner::of` does it for every file that is copied.
//! 4. Say [`Printed::left_out`] to the person, after what the exporter has to say itself.
//! 5. Add a line to `docs/dev/architecture/ways-out.md`. The test that reads this list then looks for hidden words in
//!    the new file.
//!
//! ```
//! use decker_doc::{format::read, Asked, Document, Printed};
//!
//! /// Writes the words of a document, a block on each line.
//! fn as_words(printed: &Printed<Document>) -> String {
//!     let document = printed.with_numbers();
//!     let words = |block: &decker_doc::Block| block.kind.text(&decker_doc::Part::Body).map(|text| text.to_plain());
//!     document.blocks().iter().filter_map(words).collect::<Vec<_>>().join("\n")
//! }
//!
//! let document = read("Question.\n\n::: {.solution}\nAnswer.\n:::\n", &Default::default())?;
//! assert_eq!(as_words(&Printed::of(&document)), "Question.");
//! let all = Printed::new(&document, Asked { edition: Some("all"), ..Asked::default() })?;
//! assert_eq!(as_words(&all), "Question.\nAnswer.");
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use decker_science::values::POINTS;
use decker_science::{NotationSet, Values};

use crate::block::{Block, BlockId};
use crate::diagnostic::Diagnostic;
use crate::document::Document;
use crate::meta::Metadata;
use crate::points::{exercise_points, points_among};

use super::report::parts_left_out;
use super::{Edition, Named};

/// What finds the values an edition prints, which may be in a file of the folder: a function given by the caller. The
/// `Box` holds it, so that it lives as long as what is asked.
pub type ValuesOf<'a> = Box<dyn Fn(&Edition) -> Result<Arc<Values>, String> + 'a>;

/// What a file is asked to be. `Asked::default()` is the edition used by itself, with nothing beside the document.
#[derive(Default)]
pub struct Asked<'a> {
    /// The id of the edition; `None` or empty for the one used by itself.
    pub edition: Option<&'a str>,
    /// What finds its named values; `None` when there are none.
    pub values: Option<ValuesOf<'a>>,
    /// The notations and the acronyms of the folder, if it has some.
    pub notations: Option<&'a NotationSet>,
    /// The file of the only chapter to write, when one is.
    pub chapter: Option<&'a str>,
    /// The blocks before and after those of the document, when it is a chapter open alone.
    pub around: (&'a [Block], &'a [Block]),
}

impl Asked<'_> {
    /// The values that an edition prints; none when nobody says where they are.
    ///
    /// # Errors
    ///
    /// A sentence, when they cannot be read.
    pub fn values_of(&self, edition: &Edition) -> Result<Arc<Values>, String> {
        self.values.as_ref().map_or_else(|| Ok(Arc::default()), |find| find(edition))
    }
}

/// What can be in a [`Printed`]: a document, or a presentation (`decker-slides`).
pub trait Prints: Clone {
    /// Its title block.
    fn title_block(&self) -> &Metadata;

    /// It with numbers in the place of the names of the values; itself when it uses none.
    /// `by_exercise` is what [`exercise_points`] says of it.
    fn numbered(&self, values: &Values, by_exercise: &BTreeMap<BlockId, f64>) -> Cow<'_, Self>;
}

impl Prints for Document {
    fn title_block(&self) -> &Metadata {
        &self.meta
    }

    fn numbered(&self, values: &Values, by_exercise: &BTreeMap<BlockId, f64>) -> Cow<'_, Document> {
        self.with_values(values, by_exercise)
    }
}

/// What an edition keeps of something, before the box is closed: what [`Printed::from_kept`] is made of.
pub struct Kept<'a, T: Clone> {
    /// What stays, or the original when all of it does.
    pub content: Cow<'a, T>,
    /// The entries and the notations that only what is left out names; `None` when nothing is left out.
    pub only_there: Option<Named>,
    /// What to say of what is left out.
    pub said: Vec<Diagnostic>,
}

/// A document or a presentation as the files of one edition have it: all that an exporter may know of it. The top of
/// this file says why it is a type, and how to write an exporter with it.
#[derive(Debug, Clone)]
pub struct Printed<'a, T: Prints> {
    /// What the edition shows; its formulas have the names of the values.
    content: Cow<'a, T>,
    /// The values, with the points of the edition added up.
    values: Arc<Values>,
    /// The points of the exercises, for the blocks that print them.
    by_exercise: Arc<BTreeMap<BlockId, f64>>,
    /// The notations, without those that only what is left out uses.
    notations: Option<Cow<'a, NotationSet>>,
    /// The entries and the notations that only what is left out names.
    only_there: Named,
    /// Whether something is left out.
    has_less: bool,
    /// The file of the only chapter to write.
    chapter: Option<String>,
    /// The blocks before and after, for a chapter open alone.
    around: (Vec<Block>, Vec<Block>),
    /// What to say of what is left out.
    said: Vec<Diagnostic>,
}

impl<'a, T: Prints> Printed<'a, T> {
    /// Closes the box on what an edition keeps. For the crate that knows how to leave things out of a `T`: any other
    /// one calls [`Printed::new`] or `Presentation::printed`.
    pub fn from_kept(kept: Kept<'a, T>, values: Arc<Values>, asked: &Asked<'a>) -> Printed<'a, T> {
        let Kept { content, only_there, said } = kept;
        let (has_less, only_there) = (only_there.is_some(), only_there.unwrap_or_default());
        let chapter = asked.chapter.map(String::from);
        let mut made = Printed {
            content,
            values,
            by_exercise: Arc::default(),
            notations: None,
            only_there,
            has_less,
            chapter,
            around: Default::default(),
            said,
        };
        made.notations = asked.notations.map(|set| made.still_named(set));
        made
    }

    /// What is printed, with the names of the values in its formulas: for Typst, which is given [`Printed::values`]
    /// beside it.
    pub fn with_names(&self) -> &T {
        &self.content
    }

    /// What is printed, with the numbers in its formulas: for every other format.
    pub fn with_numbers(&self) -> Cow<'_, T> {
        self.content.numbered(&self.values, &self.by_exercise)
    }

    /// The named values, and the points of the edition added up.
    pub fn values(&self) -> &Arc<Values> {
        &self.values
    }

    /// What `val.exercisePoints` is in each block that prints it ([`exercise_points`]).
    pub fn by_exercise(&self) -> &Arc<BTreeMap<BlockId, f64>> {
        &self.by_exercise
    }

    /// The notations and the acronyms of the folder, without those that only what is left out uses.
    pub fn notations(&self) -> Option<&NotationSet> {
        self.notations.as_deref()
    }

    /// The same for another form of these notations, such as the one mended for Typst; the set itself when nothing is
    /// to be taken out.
    pub fn still_named<'s>(&self, set: &'s NotationSet) -> Cow<'s, NotationSet> {
        if self.has_less {
            Cow::Owned(self.only_there.out_of(set))
        } else {
            Cow::Borrowed(set)
        }
    }

    /// The keys of the entries that only what is left out cites: a bibliography beside the file must not have them.
    pub fn entries_left_out(&self) -> &BTreeSet<String> {
        self.only_there.cited()
    }

    /// Whether something is left out.
    pub fn has_less(&self) -> bool {
        self.has_less
    }

    /// The file of the only chapter to write; `None` for all of them. A chapter keeps the numbers it has in the whole,
    /// so what is in the box is still the whole.
    pub fn chapter(&self) -> Option<&str> {
        self.chapter.as_deref()
    }

    /// The blocks before and after, as they are printed, when this is a chapter open alone: its numbers go on from
    /// theirs.
    pub fn around(&self) -> (&[Block], &[Block]) {
        (&self.around.0, &self.around.1)
    }

    /// What to say of what is left out: how much, and what refers to it.
    pub fn left_out(&self) -> &[Diagnostic] {
        &self.said
    }
}

impl<'a> Printed<'a, Document> {
    /// A document as the files of the edition asked for have it. All that a file needs is worked out here, once.
    ///
    /// # Errors
    ///
    /// A sentence, when the document has no such edition, or its values cannot be read.
    pub fn new(document: &'a Document, asked: Asked<'a>) -> Result<Printed<'a, Document>, String> {
        let (before, after) = asked.around;
        let all = || before.iter().chain(document.blocks()).chain(after);
        let chosen = document.in_edition(asked.edition, all())?;
        let edition = chosen.meta.editions.first().cloned().unwrap_or_default();
        let values = asked.values_of(&edition)?;
        let values = match points_among(all(), &edition.shows) {
            Some(points) => Arc::new(values.with_number(POINTS, points)),
            None => values,
        };
        let by_exercise = Arc::new(exercise_points(all(), &edition.shows));
        let said = parts_left_out(&chosen, &all().collect::<Vec<_>>());
        if before.is_empty() && after.is_empty() {
            let printed = Printed::from_kept(Kept { said, ..kept(chosen) }, values, &asked);
            return Ok(Printed { by_exercise, ..printed });
        }
        // A symbol that another chapter prints stays, and so do its numbers: the edition is made of the whole document,
        // and the chapter is cut out of it then.
        let mut whole = chosen.excerpt(&all().cloned().collect::<Vec<_>>());
        whole.comments.clone_from(&chosen.comments);
        let Kept { content, only_there, .. } = kept(Cow::Borrowed(&whole));
        let is_in = |blocks: &[Block]| {
            let ids: BTreeSet<BlockId> = blocks.iter().map(|block| block.id).collect();
            move |block: &Block| ids.contains(&block.id)
        };
        let part = |blocks| content.blocks().iter().filter(|block| is_in(blocks)(block)).cloned().collect();
        let around = (part(before), part(after));
        let own = match &content {
            Cow::Borrowed(_) => chosen,
            Cow::Owned(printed) => {
                let mut own = printed.clone();
                own.keep_blocks(is_in(document.blocks()));
                Cow::Owned(own)
            }
        };
        let printed = Printed::from_kept(Kept { content: own, only_there, said }, values, &asked);
        Ok(Printed { around, by_exercise, ..printed })
    }

    /// A document as the files of the edition used by itself have it, with nothing beside it.
    pub fn of(document: &'a Document) -> Printed<'a, Document> {
        Printed::closed(document, Asked::default())
    }

    /// The same with the notations of the folder.
    pub fn beside(document: &'a Document, notations: &'a NotationSet) -> Printed<'a, Document> {
        Printed::closed(document, Asked { notations: Some(notations), ..Asked::default() })
    }

    /// A document in the edition used by itself, without values.
    fn closed(document: &'a Document, asked: Asked<'a>) -> Printed<'a, Document> {
        let said = parts_left_out(document, &document.blocks().iter().collect::<Vec<_>>());
        Printed::from_kept(Kept { said, ..kept(Cow::Borrowed(document)) }, Arc::default(), &asked)
    }
}

/// What the edition used by itself keeps of a document.
fn kept(document: Cow<'_, Document>) -> Kept<'_, Document> {
    let has_less = document.hides_any();
    let only_there =
        has_less.then(|| Named::in_document(&document).but_for(&Named::in_document(&document.as_printed())));
    let content = match document {
        Cow::Borrowed(document) => document.as_printed(),
        Cow::Owned(document) => Cow::Owned(document.as_printed().into_owned()),
    };
    Kept { content, only_there, said: Vec::new() }
}

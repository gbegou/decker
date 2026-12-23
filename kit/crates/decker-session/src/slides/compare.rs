//! What changed between two states of a presentation, to show: the slides added, removed,
//! changed and moved, each with its page before and after.
//!
//! The states are copies ([`SlidesAt`]), so that they are compared and typeset away from the
//! thread the presentation is edited on. Which slide is which is found by
//! [`decker_slides::compare_slides`]; here a slide also counts as changed when a picture or a
//! video it shows has other content under the same name. What is common to all slides (themes,
//! layouts, notations) is said once, instead of on each slide.

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use decker_slides::{compare_slides, format, without_ids, Brought, Presentation, SlidePair};
use decker_typeset::slides::{typeset, Options, Pages, Typeset};
use decker_typeset::{Engine, Files};
use serde::Serialize;
use ts_rs::TS;

use super::carry::inside;
use super::OpenPresentation;
use crate::view::{page, PageView};

/// What changed between two states of a presentation.
#[derive(Debug, Clone, PartialEq, Default, Serialize, TS, schemars::JsonSchema)]
pub struct SlidesCompared {
    /// The slides that are not the same, in the order they are after; those removed where they
    /// were.
    pub changes: Vec<SlideDifference>,
    /// The themes, the layouts, the notations or the settings changed, which may change how
    /// every slide looks.
    pub design: bool,
}

/// What happened to a slide.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct SlideDifference {
    /// The slide before; `None` when it was added.
    pub before: Option<ComparedSlide>,
    /// The slide after; `None` when it was removed.
    pub after: Option<ComparedSlide>,
    /// Something on it changed.
    pub changed: bool,
    /// Its speaker notes changed: the pages do not show it.
    pub notes: bool,
    /// It is not where it was among the others.
    pub moved: bool,
}

/// A slide in one of the two states.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct ComparedSlide {
    /// Its rank among the slides, from 0.
    pub rank: usize,
    /// Its title, or its first words.
    pub title: String,
    /// Its page; `None` when it could not be typeset.
    pub page: Option<PageView>,
}

/// A presentation as it is at one moment, with all that is needed to typeset it.
#[derive(Debug)]
pub struct SlidesAt {
    /// What it holds, as its file would.
    presentation: Presentation,
    /// The files Typst may read.
    files: Files,
    /// What the typesetter is told.
    options: Options,
    /// Its folder.
    folder: PathBuf,
}

impl OpenPresentation {
    /// The presentation as it is now, what is not saved included, to compare with another state.
    pub fn as_now(&self) -> SlidesAt {
        let (files, options) = self.typesetting();
        // Written and read again, as the other state was: a number is the same number then.
        let read = format::write(&self.presentation).and_then(|text| format::read(&text, &self.companions.acronyms()));
        SlidesAt {
            presentation: read.unwrap_or_else(|_| self.presentation.clone()),
            files,
            options: Options { pages: Pages::Slides, ..options },
            folder: self.folder.path().to_path_buf(),
        }
    }
}

impl SlidesAt {
    /// The pages, one a slide; `None` when Typst refuses the presentation.
    fn typeset(&self, engine: &Engine) -> Option<Typeset> {
        let done = typeset(engine, &self.presentation, &self.files, &self.options);
        done.inspect_err(|error| log::warn!("a state to compare is not typeset: {error}")).ok()
    }

    /// A slide to show.
    fn shown(&self, pages: Option<&Typeset>, rank: usize) -> Option<ComparedSlide> {
        let slide = self.presentation.slides().get(rank)?;
        let page = pages.and_then(|done| page(&done.compiled, rank));
        Some(ComparedSlide { rank, title: slide.title(), page })
    }

    /// What applies to all the slides: when it differs, any of them may look otherwise.
    fn design(&self) -> impl PartialEq + '_ {
        let (all, texts) = (&self.presentation, &self.options.texts);
        let plain = |mut value: serde_json::Value| {
            without_ids(&mut value);
            value
        };
        let themes = plain(serde_json::to_value((all.themes(), all.layouts())).unwrap_or_default());
        (themes, &all.settings, &all.meta, &texts.notations)
    }
}

/// Compares two states of a presentation. Both are typeset, unless no slide changed.
pub fn compare(engine: &Engine, before: &SlidesAt, after: &SlidesAt) -> SlidesCompared {
    let mut pairs = compare_slides(before.presentation.slides(), after.presentation.slides());
    for pair in &mut pairs {
        pair.changed = pair.changed || !same_files(before, after, *pair);
    }
    pairs.retain(|pair| pair.changed || pair.notes || pair.moved || pair.before.is_none() || pair.after.is_none());
    let design = before.design() != after.design();
    if pairs.is_empty() {
        return SlidesCompared { changes: Vec::new(), design };
    }
    let (pages_before, pages_after) = (before.typeset(engine), after.typeset(engine));
    let change = |pair: SlidePair| SlideDifference {
        before: pair.before.and_then(|rank| before.shown(pages_before.as_ref(), rank)),
        after: pair.after.and_then(|rank| after.shown(pages_after.as_ref(), rank)),
        changed: pair.changed,
        notes: pair.notes,
        moved: pair.moved,
    };
    SlidesCompared { changes: pairs.into_iter().map(change).collect(), design }
}

/// Whether the pictures and videos of a slide are the same files before and after. A slide of
/// one side only has nothing to compare.
fn same_files(before: &SlidesAt, after: &SlidesAt, pair: SlidePair) -> bool {
    let (Some(_), Some(rank)) = (pair.before, pair.after) else { return true };
    let needs = Brought::slides(&after.presentation, &[rank]).needs();
    needs.files.union(&needs.quoted).all(|name| same_file(inside(&before.folder, name), inside(&after.folder, name)))
}

/// Whether two files, or two folders (a drawing), hold the same. Two that are not there do.
fn same_file(one: Option<PathBuf>, other: Option<PathBuf>) -> bool {
    let (one, other) = match (one, other) {
        (Some(one), Some(other)) => (one, other),
        (one, other) => return one.is_none() && other.is_none(),
    };
    if one.is_dir() && other.is_dir() {
        // What is not part of a drawing (a recovery copy) is not in a version either.
        let names = |folder: &Path| -> BTreeSet<OsString> {
            let entries = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.file_name());
            entries.filter(|name| !name.to_string_lossy().starts_with('.')).collect()
        };
        let all = names(&one);
        return all == names(&other)
            && all.into_iter().all(|name| same_file(Some(one.join(&name)), Some(other.join(&name))));
    }
    // The sizes are looked at first: a video is long to read.
    let size = |path: &Path| std::fs::metadata(path).ok().filter(std::fs::Metadata::is_file).map(|file| file.len());
    size(&one) == size(&other) && std::fs::read(&one).ok() == std::fs::read(&other).ok()
}

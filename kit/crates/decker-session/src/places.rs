//! On which pages the chapters of a document start, kept for who opens one alone.
//!
//! The numbers of sections, formulas and figures are counted from the text of the other chapters;
//! pages are known only once all is typeset. So the window of the whole document writes them in
//! `chapters/.places` each time its pages show what is saved. The file can be deleted: a chapter
//! alone then starts on page 1. It is no part of a version (`decker-history` leaves it out), where
//! it would make a conflict each time.

use std::collections::BTreeMap;
use std::io::ErrorKind;

use decker_doc::{BlockId, BlockKind, Document};
use decker_typeset::{ChapterPlaces, Compiled, Geometry};
use serde::{Deserialize, Serialize};

use crate::folder::Folder;
use crate::put_whole::put_whole;

/// The file, from the folder of the document.
pub(crate) const PLACES_FILE: &str = "chapters/.places";

/// What is written before the pages: somebody may look.
const ABOUT: &str = "# Written by decker: the pages of the last build, for the window of one chapter.\n\
                     # It can be deleted, and comes back.\n";

/// The pages of a document. Each number is the one its page counts, 1 again for the first of the
/// main matter.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Places {
    /// The last page.
    pages: usize,
    /// The first page of each chapter, by its file.
    chapters: BTreeMap<String, usize>,
    /// How many lines have a number before each chapter, by its file; empty when lines have none.
    lines: BTreeMap<String, usize>,
    /// The page of each label.
    labels: BTreeMap<String, usize>,
}

/// How many files are remembered: the paper and the key of an exam and of its variant, the copies of a report.
const REMEMBERED: usize = 4;

/// The pages of a file that `decker typeset` made, whose edition may have others than the window.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Built {
    /// The id of its edition; empty for a document without editions.
    pub edition: String,
    /// The file of its values, when it was not that of the edition.
    pub values: String,
    /// The files it was made from, each with a print of what it held (`open/last_build.rs`).
    pub made_from: BTreeMap<String, String>,
    /// Its pages.
    pub places: Places,
}

/// What the file holds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct OnPages {
    /// The pages of the window, which show every edition.
    pub window: Places,
    /// Those of the last files, one for each edition and values, the latest first; none when the command line made none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub built: Vec<Built>,
}

impl Places {
    /// Those of a document, from its pages. `None` when no chapter has a file: nobody needs them.
    pub fn of(document: &Document, compiled: &Compiled, geometry: &Geometry) -> Option<Places> {
        let page = |block: BlockId| compiled.page_number(geometry.block(block)?.boxes.first()?.page);
        let blocks = document.blocks();
        let files = document.chapter_files().into_iter().filter(|chapter| !chapter.unread);
        let titles: Vec<(String, BlockId)> =
            files.map(|chapter| (chapter.file.to_string(), blocks[chapter.blocks.start].id)).collect();
        let chapters: BTreeMap<String, usize> =
            titles.iter().filter_map(|(file, title)| Some((file.clone(), page(*title)?))).collect();
        if chapters.is_empty() {
            return None;
        }
        let layout = decker_layout::resolve(&document.layout, &document.meta.language);
        let columns = (!layout.headings.chapters).then_some(layout.page.columns);
        let before = |title: BlockId| Some(compiled.lines_before(geometry.block(title)?.boxes.first()?, columns));
        let numbered = titles.iter().filter(|_| layout.text.line_numbers);
        let lines = numbered.filter_map(|(file, title)| Some((file.clone(), before(*title)?))).collect();
        let mut labels = BTreeMap::new();
        for block in blocks {
            let Some(page) = page(block.id) else { continue };
            let panels = match &block.kind {
                BlockKind::Figure(figure) => figure.pictures.iter().filter_map(|one| one.label.clone()).collect(),
                _ => Vec::new(),
            };
            for label in block.attrs.label.iter().cloned().chain(panels) {
                labels.entry(label).or_insert(page);
            }
        }
        let pages = compiled.page_number(compiled.page_count().checked_sub(1)?)?;
        Some(Places { pages, chapters, lines, labels })
    }

    /// Whether the chapter of a file is on a page.
    pub fn has(&self, file: &str) -> bool {
        self.chapters.contains_key(file)
    }

    /// What the chapter of a file is told.
    pub fn for_chapter(self, file: &str) -> ChapterPlaces {
        let first = self.chapters.get(file).copied();
        let lines = self.lines.get(file).copied().unwrap_or(0);
        ChapterPlaces { first, pages: Some(self.pages), lines, labels: self.labels }
    }
}

impl Built {
    /// Whether another file is of the same edition, with the same values.
    fn is_like(&self, other: &Built) -> bool {
        (&self.edition, &self.values) == (&other.edition, &other.values)
    }
}

impl OnPages {
    /// Those that the last build left; none when there is no such file, or when it cannot be read:
    /// the next build writes it again.
    pub fn read(folder: &Folder) -> Option<OnPages> {
        let text = std::fs::read_to_string(folder.path().join(PLACES_FILE)).ok()?;
        toml::from_str(&text).ok()
    }

    /// Writes them, when they are not those that are there. The files known stay, but for an older one of the same edition and values. A folder that cannot be written in
    /// is no matter: a chapter alone then starts on page 1.
    pub fn keep(mut self, folder: &Folder) {
        let path = folder.path().join(PLACES_FILE);
        // Not the place to make the folder: it comes with the first chapter saved in it.
        let kept = OnPages::read(folder);
        let known = kept.iter().flat_map(|kept| kept.built.iter().cloned());
        for one in known {
            if !self.built.iter().any(|new| new.is_like(&one)) && self.built.len() < REMEMBERED {
                self.built.push(one);
            }
        }
        if kept.as_ref() == Some(&self) || !path.parent().is_some_and(std::path::Path::is_dir) {
            return;
        }
        let written = toml::to_string(&self).map_err(std::io::Error::other);
        let kept = written.and_then(|text| put_whole(&path, format!("{ABOUT}{text}").as_bytes(), true));
        if let Err(error) = kept {
            log::debug!("the pages of the chapters are not kept: {error}");
        }
    }

    /// Removes the file, and the folder when it is then empty: no chapter is kept in a file any more.
    pub fn forget(folder: &Folder) {
        match std::fs::remove_file(folder.path().join(PLACES_FILE)) {
            // With nothing else in it, the folder was only for the chapters. One that has files stays.
            Ok(()) => drop(std::fs::remove_dir(folder.path().join("chapters"))),
            Err(error) if error.kind() != ErrorKind::NotFound => log::debug!("{PLACES_FILE} stays: {error}"),
            Err(_) => {}
        }
    }
}

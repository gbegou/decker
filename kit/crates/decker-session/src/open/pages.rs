//! The pages of an open document: typeset whole, and echoed between two whole typesettings.
//!
//! [`OpenDocument::refresh`] does everything at once: it is what a program without a window
//! calls. The session's thread (`worker.rs`) takes the same steps one by one:
//!
//! 1. [`OpenDocument::preview`], when a long document is opened: its first pages;
//! 2. [`OpenDocument::job`], done on another thread, then [`OpenDocument::take`]: the whole;
//! 3. [`OpenDocument::echo`], after a key: what changed, on the pages of the last whole;
//! 4. [`OpenDocument::delta`], when the whole shows the document as it is: the pages with
//!    everything there is to say about them.

use decker_doc::{BlockKind, ChaptersKept, Diagnostic, Document};
use decker_typeset::{ByParts, EchoPage, Engine, Files, Options};
use serde::Serialize;
use ts_rs::TS;

use super::OpenDocument;
use crate::check::{check, Checked};
use crate::count::{count, Counts};
use crate::spelling_document::Misspellings;
use crate::view::{BlankPage, PageView};
use crate::whole::{Before, Early, Job, State, Whole};

/// How much of a long document is typeset first, in letters: some three pages.
const FIRST: usize = 9000;

/// What a figure, a table or a formula counts for in [`FIRST`]: the letters that would take as
/// much room.
const TALL: usize = 600;

/// What a window needs to show the document as it is now, after what it showed before.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct Delta {
    /// The revision of the document this describes.
    pub revision: u64,
    /// How many pages there are.
    pub page_count: usize,
    /// The pages that differ from those sent before. The others are still good.
    pub pages: Vec<PageView>,
    /// The pages that differ too and that nobody looks at: only their size is told, their
    /// picture comes when they are looked at (see [`View::look`](crate::View::look)).
    pub blank: Vec<BlankPage>,
    /// Everything there is to say about the document, the most serious first. The
    /// whole list each time: it replaces the one before.
    pub diagnostics: Vec<Diagnostic>,
    /// How long the document is.
    pub counts: Counts,
    /// Whether the document has changes that are not saved.
    pub modified: bool,
    /// Whether the numbers of the document wait to be updated (`Metadata::numbers_on_demand`).
    pub numbers_on_demand: bool,
    /// Whether they do, and the pages print some that are no longer right.
    pub old_numbers: bool,
    /// How many chapters there are, and how many are kept in files of their own.
    pub chapters: ChaptersKept,
    /// The name of the command the Edit menu offers to undo, if any.
    pub undo: Option<String>,
    /// The name of the command it offers to redo, if any.
    pub redo: Option<String>,
    /// The misspelled words of the blocks whose words changed since the last delta; `None`
    /// when nothing differs (see [`Misspellings`]).
    pub misspelt: Option<Misspellings>,
}

/// What a window needs to show a change at once, before the pages it is on are typeset again.
/// A [`Delta`] always follows, a moment after the last key, with everything right.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct EchoDelta {
    /// The revision of the document this describes.
    pub revision: u64,
    /// How many pages there are.
    pub page_count: usize,
    /// The pages typeset again since those sent before, as in [`Delta::pages`].
    pub pages: Vec<PageView>,
    /// As in [`Delta::blank`].
    pub blank: Vec<BlankPage>,
    /// The pages that show something newer than their picture, and how to draw them. The whole
    /// list each time: a page that is not in it is drawn as its picture.
    pub patches: Vec<EchoPage>,
    /// Whether the document has changes that are not saved.
    pub modified: bool,
    /// Whether the numbers of the document wait to be updated (`Metadata::numbers_on_demand`).
    pub numbers_on_demand: bool,
    /// Whether they do, and the pages print some that are no longer right.
    pub old_numbers: bool,
    /// How many chapters there are, and how many are kept in files of their own.
    pub chapters: ChaptersKept,
    /// The name of the command the Edit menu offers to undo, if any.
    pub undo: Option<String>,
    /// The name of the command it offers to redo, if any.
    pub redo: Option<String>,
}

impl OpenDocument {
    /// Typesets the document as it is now, runs the checks, and gives what a window
    /// needs to show it. It is for what runs once, an export or a check: a document someone
    /// writes in is brought up to date chapter by chapter ([`Session`](crate::Session)).
    pub fn refresh(&mut self, engine: &Engine) -> Delta {
        self.update_numbers();
        let mut job = self.job();
        job.options.by_parts = ByParts::Never;
        // All is up to date: Typst counts.
        job.options.held = None;
        let whole = job.run(engine);
        self.take(whole);
        self.delta()
    }

    /// All that is needed to typeset the document whole, as it is now, on any thread. A long one
    /// is typeset a chapter at a time (`parts/` of `decker-typeset`): the pages are the same.
    pub(crate) fn job(&mut self) -> Job {
        let (files, mut options) = self.sources();
        options.by_parts = ByParts::WhenLong;
        self.runs += 1;
        let (number, state) = (self.runs, self.state());
        Job { number, state, document: self.document.clone(), files, options, before: self.view.before() }
    }

    /// Takes the pages of a job done, unless newer ones came before. Gives whether they were
    /// taken.
    pub(crate) fn take(&mut self, whole: Whole) -> bool {
        let (asked, laid) = (whole.state.numbers, whole.laid.is_some());
        let taken = self.view.take(whole);
        if taken && laid {
            self.numbers_came(asked);
        }
        taken
    }

    /// Takes the first pages of a job that is not done (see [`Early`]). Gives whether they were
    /// taken.
    pub(crate) fn take_early(&mut self, early: Early) -> bool {
        self.view.take_early(early)
    }

    /// Whether the document as it is now was typeset whole (or refused by Typst).
    pub(crate) fn is_settled(&self) -> bool {
        self.view.shows(self.state())
    }

    /// Says that the pages may differ though the document did not change: a drawing was saved,
    /// a file was written outside.
    pub(crate) fn files_changed(&mut self) {
        self.refreshed += 1;
        if !self.drawings_left.is_empty() {
            self.look_for_drawings_left();
        }
    }

    /// The state of the document and of its files.
    pub(crate) fn state(&self) -> State {
        let files = (self.refreshed, self.companions.reads());
        State { revision: self.revision, files, numbers: self.updates_asked() }
    }

    /// The files of the document, and what the typesetter is told besides its text.
    fn sources(&mut self) -> (Files, Options) {
        let files = self.companions.files(&self.folder);
        let mut options = self.companions.options(&self.document.meta.language);
        let named = decker_layout::resolve(&self.document.layout, &self.document.meta.language).typst_template;
        options.template = self.companions.template(&self.folder, &named);
        options.held = self.held_numbers();
        options.alone = self.alone_for_pages();
        (files, options)
    }

    /// What the window does not know yet of the document, with everything there is to say about
    /// it. The pages are those last typeset whole.
    pub(crate) fn delta(&mut self) -> Delta {
        let (document, companions) = (&self.document, &self.companions);
        let checked = Checked { document, others: self.others(), companions, folder: Some(&self.folder) };
        let mut diagnostics: Vec<Diagnostic> = self.companions.diagnostics().cloned().collect();
        diagnostics.extend(self.chapter_problems());
        diagnostics.extend(self.view.said().iter().cloned());
        diagnostics.extend(check(&checked));
        // A stable sort keeps the order of the document among equals.
        diagnostics.sort_by_key(|one| one.severity);
        let (pages, blank) = self.view.news();
        Delta {
            revision: self.revision,
            page_count: self.view.page_count(),
            pages,
            blank,
            diagnostics,
            counts: count(&self.document),
            modified: self.is_modified(),
            numbers_on_demand: self.document.meta.numbers_on_demand,
            old_numbers: self.has_old_numbers(),
            chapters: self.document.chapters_kept(),
            undo: self.history.undo_name().map(str::to_string),
            redo: self.history.redo_name().map(str::to_string),
            misspelt: self.spelling.report(&self.document, &self.companions),
        }
    }

    /// Shows what changed since the last whole typesetting on its pages. `None` when it cannot
    /// be shown so (the layout changed, the notations): the whole must then be waited for.
    pub(crate) fn echo(&mut self, engine: &Engine) -> Option<EchoDelta> {
        let last = self.view.state();
        if last.is_some_and(|last| !last.same_files(self.state())) {
            return None;
        }
        let (files, options) = self.sources();
        self.view.echo(engine, &self.document, &files, &options).then(|| self.echoed())
    }

    /// The first pages of a long document that was never typeset; `None` when it is short, or
    /// they cannot be shown alone.
    pub(crate) fn preview(&mut self, engine: &Engine) -> Option<EchoDelta> {
        if self.view.state().is_some() {
            return None;
        }
        let last = first_blocks(&self.document)?;
        let until = self.document.blocks()[last].id;
        let (files, options) = self.sources();
        let document = self.document.excerpt(&self.document.blocks()[..=last]);
        let before = Before { ground: None, ..self.view.before() };
        let mut laid = Job { number: 0, state: self.state(), document, files, options, before }.run(engine).laid?;
        // The last page is not full: more comes on it with the rest of the document.
        if laid.prints.len() > 1 {
            laid.prints.pop();
        }
        self.view.open_with(laid, until);
        Some(self.echoed())
    }

    /// Sets which pages the window shows, first and last, and gives the pictures it lacks.
    pub fn look(&mut self, first: usize, last: usize) -> Vec<PageView> {
        self.view.look(Some((first, last)));
        self.view.news().0
    }

    /// What the window does not know yet of the pages, the echo included.
    fn echoed(&mut self) -> EchoDelta {
        let (pages, blank) = self.view.news();
        EchoDelta {
            revision: self.revision,
            page_count: self.view.page_count(),
            pages,
            blank,
            patches: self.view.patches(),
            modified: self.is_modified(),
            numbers_on_demand: self.document.meta.numbers_on_demand,
            old_numbers: self.has_old_numbers(),
            chapters: self.document.chapters_kept(),
            undo: self.history.undo_name().map(str::to_string),
            redo: self.history.redo_name().map(str::to_string),
        }
    }
}

/// The rank of the last block to typeset first; `None` when the document is not much longer.
fn first_blocks(document: &Document) -> Option<usize> {
    let size = |block: &decker_doc::Block| {
        let letters: usize =
            block.kind.parts().iter().filter_map(|part| block.kind.text(part)).map(decker_text::Text::len).sum();
        match block.kind {
            BlockKind::Paragraph(_) | BlockKind::Heading(_) | BlockKind::ListItem(_) => letters + 80,
            _ => letters + TALL,
        }
    };
    let mut room = FIRST;
    let last = document.blocks().iter().position(|block| {
        room = room.saturating_sub(size(block));
        room == 0
    })?;
    let left: usize = document.blocks()[last + 1..].iter().map(size).sum();
    (left > FIRST).then_some(last)
}

#[cfg(test)]
mod tests {
    use decker_doc::edit::Command;
    use decker_doc::BlockKind;

    use super::*;
    use crate::pdf_choices::PdfChoices;

    /// A document of two chapters, open, whose pages are made by parts.
    fn by_parts(engine: &Engine) -> (OpenDocument, tempfile::TempDir) {
        let place = tempfile::tempdir().expect("a folder");
        let text = "+++\ntitle = \"T\"\n[layout.headings]\nchapters = true\n+++\n\n::: {.contents}\n:::\n\n\
                    # One {#sec:one}\n\nSee @sec:two.\n\n# Two {#sec:two}\n\nSee @sec:one.\n\n$$ a = b $$\n";
        std::fs::write(place.path().join("document.md"), text).expect("written");
        let (mut open, _) = OpenDocument::open(place.path(), "Ana").expect("opens");
        let whole = job_by_parts(&mut open).run(engine);
        open.take(whole);
        assert!(open.view.compiled().is_some_and(decker_typeset::Compiled::is_by_parts));
        (open, place)
    }

    /// The next job of a document, by parts though it is short.
    fn job_by_parts(open: &mut OpenDocument) -> Job {
        let mut job = open.job();
        job.options.by_parts = ByParts::Always;
        job
    }

    /// What tells two pages apart: a fingerprint of each.
    fn prints(open: &OpenDocument) -> Vec<Option<u128>> {
        let compiled = open.view.compiled().expect("pages");
        (0..compiled.page_count()).map(|page| compiled.page_fingerprint(page)).collect()
    }

    #[test]
    fn a_pdf_of_the_pages_made_by_parts_has_all_that_one_of_the_whole_has() {
        let engine = Engine::new();
        let (mut open, _place) = by_parts(&engine);
        let pdf = open.pdf(&engine, &PdfChoices::default()).expect("there are pages").expect("the PDF is written");
        open.refresh(&engine);
        assert!(!open.view.compiled().is_some_and(decker_typeset::Compiled::is_by_parts));
        let whole = open.pdf(&engine, &PdfChoices::default()).expect("there are pages").expect("the PDF is written");
        // The time they were made is all that differs: `tests/parts.rs` of the typesetter, which
        // sets the clock, compares every byte.
        assert!(pdf.starts_with(b"%PDF") && pdf.len().abs_diff(whole.len()) < 50, "{} {}", pdf.len(), whole.len());
    }

    #[test]
    fn the_chapter_that_was_edited_is_shown_before_the_numbers_of_the_others_are_right() {
        let engine = Engine::new();
        let (mut open, _place) = by_parts(&engine);
        let before = prints(&open);
        let see = open.document.blocks()[2].id;
        let added = BlockKind::Equation(decker_doc::Equation { source: "c = d".into(), ..Default::default() });
        let command = Command::InsertBlock { after: Some(see), kind: Box::new(added), continues: false };
        open.run(command, None).expect("done");

        let come = std::sync::Mutex::new(Vec::new());
        let whole = job_by_parts(&mut open)
            .run_showing(&engine, Some(&|early| come.lock().expect("nobody else has it").push(early)));
        let mut come = come.into_inner().expect("nobody else has it");
        assert_eq!(come.len(), 1);
        assert!(open.take_early(come.remove(0)));
        let early = prints(&open);
        assert!(!open.is_settled(), "more is to come");

        assert!(open.take(whole) && open.is_settled());
        let after = prints(&open);
        // The title, the contents, the chapter of the new formula, the next one, whose formula is now (2).
        assert_eq!((early.len(), after.len()), (4, 4));
        assert!(early[2] != before[2] && early[2] == after[2], "the new formula is there at once");
        assert!(early[3] == before[3] && early[3] != after[3], "the next chapter waits for its number");
    }
}

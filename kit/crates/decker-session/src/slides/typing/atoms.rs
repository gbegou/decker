//! Formulas, citations and acronyms in the text of an element: put at the caret, chosen
//! after `@`, edited in their panel. The same gestures as in a document
//! (`open/input/insert.rs`), with the same offers (`complete.rs`).

use decker_science::bib::{BibSource, ImportReport};
use decker_slides::edit::{Command, EditError, Position, Selection};
use decker_text::{Inline, InlineKind, Text};

use crate::complete::{formula_closed, Names, Offer, Offered};
use crate::notations::NotationChange;
use crate::open::notations::insertion_of;
use crate::open::{BibEntriesChanged, Done};
use crate::others::Others;
use crate::slides::notations::formula_alone;
use crate::slides::OpenPresentation;

/// The file entries are put in when the presentation names no `.bib` file.
const NEW_BIBLIOGRAPHY: &str = "references.bib";

impl OpenPresentation {
    /// The names that can be offered while one is typed: those of the notations, of the
    /// bibliography and of the person's library, which is read here the first time.
    pub fn names(&mut self) -> Names<'_> {
        self.library.load(false);
        self.notation_library.load(false);
        Names {
            document: None,
            others: Others::default(),
            language: &self.presentation.meta.language,
            companions: &self.companions,
            library: self.library.source(),
            notation_library: self.notation_library.set(),
        }
    }

    /// Puts a text with what it holds (a formula, a citation) over the selection. When no text is
    /// being typed in, a formula goes to the one selected or to a box of its own, and nothing
    /// happens for the rest.
    pub(in crate::slides) fn put(&mut self, text: Text) -> Result<bool, EditError> {
        if text.is_empty() {
            return Ok(false);
        }
        if !matches!(self.selection, Selection::Text { .. }) {
            return formula_alone(&text).map_or(Ok(false), |source| self.put_formula(source));
        }
        self.run(Command::Insert(text))?;
        Ok(true)
    }

    /// Selects the `back` places before a bare caret; `None` when the selection is not one.
    fn select_back(&mut self, back: usize) -> Option<()> {
        let Selection::Text { from, to } = &self.selection else { return None };
        if from != to {
            return None;
        }
        let start = Position { offset: to.offset.saturating_sub(back), ..to.clone() };
        self.selection = Selection::Text { from: start, to: to.clone() };
        Some(())
    }

    /// Puts what an offer names in the place of the `back` characters before the caret.
    pub(super) fn complete(&mut self, back: usize, offer: &Offer) -> Result<bool, EditError> {
        if self.select_back(back).is_none() {
            return Ok(false);
        }
        self.typing = None;
        let depth = self.history.depth();
        if offer.kind == Offered::LibraryEntry {
            self.copy_from_library(&offer.candidate.insert)?;
        }
        if matches!(offer.kind, Offered::Notation | Offered::LibraryAcronym | Offered::LibraryNotation) {
            // It goes over what was typed, which is selected; the library's is copied into the presentation first.
            let names = vec![offer.candidate.insert.clone()];
            let is_mine = self.companions.notations.as_ref().is_some_and(|mine| mine.entry(&names[0]).is_some());
            if is_mine {
                let text = insertion_of(&names[0], self.companions.notations.as_ref());
                self.run(Command::Insert(text))?;
            } else {
                let change = NotationChange::FromLibrary { names, replace: false, insert: true };
                self.change_notations(change).map_err(|error| EditError::File(error.to_string()))?;
            }
            self.history.join_since(depth, "Insert notation");
            return Ok(true);
        }
        self.run(Command::Insert(Text::from_inlines(vec![offer.inline()])))?;
        self.history.join_since(depth, "Insert citation");
        Ok(true)
    }

    /// Copies an entry of the person's library into the presentation's `.bib` file, which is
    /// named in its settings when it is new. The file keeps the work when the citation is
    /// undone: an entry nobody cites is not printed.
    fn copy_from_library(&mut self, key: &str) -> Result<(), EditError> {
        let said = |error: &dyn std::fmt::Display| EditError::File(error.to_string());
        let Some(work) = self.library.source().and_then(|library| library.public_text(key)) else {
            return Ok(());
        };
        self.add_entries(|source| source.put_text(&work).map(|_| true).map_err(|error| said(&error)))
    }

    /// Adds the entries of a text (BibTeX, CSL-JSON or RIS) to the presentation's `.bib` file:
    /// they can then be cited on its slides. Entries that are there already are left. Gives
    /// what a document's bibliography manager is told of the same change.
    ///
    /// # Errors
    ///
    /// A sentence: the text holds no work that can be read, or the file cannot be written.
    pub fn import_bib_entries(&mut self, text: &str) -> Result<BibEntriesChanged, String> {
        let mut report = ImportReport::default();
        let rule = self.library.key_rule();
        let read = &mut report;
        let import = |source: &mut BibSource| {
            *read = source.import(text, &rule).map_err(|error| EditError::File(error.to_string()))?;
            Ok(!read.added.is_empty())
        };
        self.add_entries(import).map_err(|error| error.to_string())?;
        // The pages are typeset again: a citation of one of them may be waiting for it.
        self.revision += 1;
        let file = self.presentation.meta.bibliography.first().cloned().unwrap_or_default();
        let done = Done { revision: self.revision, caret: None };
        let (key, told_apart) = (report.added.first().cloned(), report.renamed.clone());
        Ok(BibEntriesChanged {
            done,
            file,
            key,
            import: Some(report),
            told_apart,
            ..BibEntriesChanged::nothing(self.revision)
        })
    }

    /// Changes the presentation's `.bib` file (the first it names, else a new one, which
    /// it then names) with `change`, which says whether it changed anything.
    pub(in crate::slides) fn add_entries(
        &mut self,
        change: impl FnOnce(&mut BibSource) -> Result<bool, EditError>,
    ) -> Result<(), EditError> {
        let said = |error: crate::folder::FolderError| EditError::File(error.to_string());
        // A CSL or YAML file of entries cannot take a BibTeX entry.
        let named = self.presentation.meta.bibliography.iter().find(|name| name.to_lowercase().ends_with(".bib"));
        let (name, is_new) = named.map_or((NEW_BIBLIOGRAPHY.to_string(), true), |name| (name.clone(), false));
        let mut source = BibSource::parse(&self.folder.read_beside(&name).map_err(said)?.unwrap_or_default());
        if !change(&mut source)? {
            return Ok(());
        }
        self.folder.write_beside(&name, Some(&source.text())).map_err(said)?;
        if is_new {
            let selection = self.selection.clone();
            let mut meta = self.presentation.meta.clone();
            meta.bibliography.push(name);
            self.run(Command::SetMetadata(Box::new(meta)))?;
            self.selection = selection;
        }
        self.companions.read_bibliography(&self.folder, &self.presentation.meta.bibliography);
        self.seen = self.stamps();
        Ok(())
    }

    /// The atom that is selected: the selection covers exactly one element of a text, and
    /// that element is not plain characters.
    pub(super) fn selected_atom(&self) -> Option<InlineKind> {
        let (from, to) = self.selection.text_range().ok()?;
        if from.part != to.part || to.offset != from.offset + 1 {
            return None;
        }
        let kind = &self.text_of(&from)?.at(from.offset)?.kind;
        (!matches!(kind, InlineKind::Run(_))).then(|| kind.clone())
    }

    /// Gives the selected atom a new content, and keeps it selected so that its panel can
    /// go on changing it.
    pub(super) fn set_atom(&mut self, kind: InlineKind) -> Result<bool, EditError> {
        if self.selected_atom().is_none_or(|now| now == kind) {
            return Ok(false);
        }
        let selection = self.selection.clone();
        self.run(Command::Insert(Text::from_inlines(vec![Inline::new(kind)])))?;
        // The new atom is where the old one was.
        self.selection = selection;
        Ok(true)
    }

    /// Makes a formula of what is between two dollars, when the second was just typed. It
    /// is a step of its own: undoing it gives the dollars back.
    pub(super) fn close_formula(&mut self) -> Result<(), EditError> {
        let Selection::Text { to, .. } = &self.selection else { return Ok(()) };
        let Some((start, source)) = self.text_of(to).and_then(|text| formula_closed(text, to.offset)) else {
            return Ok(());
        };
        let back = to.offset - start;
        if self.select_back(back).is_some() {
            self.typing = None;
            self.run(Command::Insert(Text::from_inlines(vec![Inline::math(&source)])))?;
            self.typing = None;
        }
        Ok(())
    }
}

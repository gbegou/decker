//! Receiving the copy of a co-author, and choosing between ours and theirs where both changed one thing.
//!
//! The whole of it is one step to undo: the text, the entries, the notations, the pictures. What each kind of file
//! becomes is worked out in `receiving/`, before anything is written.

use decker_doc::edit::{Editor, Stamp};
use decker_doc::{Difference, DifferenceOf, Document, Merged, Transaction};
use decker_science::bib::BibSource;
use decker_science::notations::{NotationSource, NOTATIONS_FILE};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Done, OpenDocument, Selection, SourceError};
use crate::history::FileEdit;
use crate::receiving::readable::{self, both};
use crate::receiving::{Files, TheirCopy, Told};

/// What the person chose between ours and theirs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum Keep {
    /// Ours stays, and theirs goes.
    Mine,
    /// Theirs takes the place of ours.
    Theirs,
    /// Ours stays, and theirs is kept under a name of its own.
    Both,
}

/// Gives the citations of a document other keys, one after the other.
fn follow(document: &mut Document, keys: &[(String, String)]) -> Result<(), SourceError> {
    for (from, to) in keys {
        Editor::new(document, Stamp::default()).rename_citations(from, to)?;
    }
    Ok(())
}

impl OpenDocument {
    /// The open document with the changes of a co-author's copy, and what becomes of the files beside it. Nothing is
    /// changed.
    fn received(&self, copy: &TheirCopy) -> Result<(Merged, Files), SourceError> {
        let stamp = Stamp { author: copy.author.clone(), date: crate::clock::now() };
        let rule = self.library.key_rule();
        let known = self.companions.acronyms();
        // Their text is read twice: which of its words are acronyms is known once the notations are merged, and
        // which of its pictures have other names here is not before it is read.
        let theirs = self.folder.parse(&copy.theirs, &known)?;
        let files = Files::plan(&self.folder, copy, (&theirs, &rule), stamp.clone())?;
        let acronyms = known.into_iter().chain(files.acronyms()).collect();
        let mut base = self.folder.parse(&copy.base, &acronyms)?;
        let mut theirs = self.folder.parse(&copy.theirs, &acronyms)?;
        let mut ours = self.document.clone();
        follow(&mut base, &files.followed.base)?;
        follow(&mut ours, &files.followed.ours)?;
        follow(&mut theirs, &files.followed.theirs)?;
        for (document, names) in
            [(&mut base, &files.renamed.base), (&mut ours, &files.renamed.ours), (&mut theirs, &files.renamed.theirs)]
        {
            for (from, to) in names {
                Editor::new(document, Stamp::default()).rename_notation(from, to)?;
            }
        }
        theirs.rename_pictures(&files.pictures);
        let mut merged = decker_doc::merge(&base, &ours, &theirs, &stamp);
        merged.document.sign(&stamp, &copy.signed);
        merged.differences += files.differences.len();
        merged.document.add_differences(files.differences.clone());
        Ok((merged, files))
    }

    /// Receives the copy of a co-author: what they changed in the text shows as tracked changes signed with their
    /// name, to accept or reject, and the files beside it are merged. Where both changed the same words, their
    /// wording is the change and ours what rejecting it keeps; what both changed outside the text waits in
    /// [`Document::differences`]. It is one step to undo. The second part of the answer is `None` when they changed
    /// nothing we do not have.
    ///
    /// # Errors
    ///
    /// [`SourceError::Read`] when one of the texts is not a document, or a file cannot be read or written. Nothing is
    /// changed then.
    pub fn receive(&mut self, copy: &TheirCopy) -> Result<(Told, Option<Done>), SourceError> {
        let (merged, files) = self.received(copy)?;
        let review = decker_doc::review(&merged.document);
        // Our own wait for the others.
        let words = review.changes.iter().filter(|one| one.revision.author != self.author).count();
        let to_review = words + review.layouts.iter().filter(|one| one.proposal.author != self.author).count();
        let done = self.change_together("Receive changes", files.edits, &merged.document)?;
        let Merged { conflicts, conflict_files, same_sentence, moved, differences, .. } = merged;
        let told_apart = files.told_apart;
        Ok((Told { to_review, conflicts, conflict_files, same_sentence, moved, differences, told_apart }, done))
    }

    /// Writes files beside the document and changes the document, as one step to undo. `None` when nothing changes.
    fn change_together(
        &mut self,
        name: &str,
        edits: Vec<FileEdit>,
        wanted: &Document,
    ) -> Result<Option<Done>, SourceError> {
        for (rank, edit) in edits.iter().enumerate() {
            if let Err(error) = self.folder.put_beside(&edit.name, edit.after.as_deref()) {
                // The files written so far go back as they were: the step did not happen.
                for edit in &edits[..rank] {
                    self.folder.put_beside(&edit.name, edit.before.as_deref())?;
                }
                return Err(error.into());
            }
        }
        self.typing = None;
        let depth = self.history.depth();
        let changed = self.turn_into(wanted)?;
        if changed.is_none() && edits.is_empty() {
            return Ok(None);
        }
        let names: Vec<String> = edits.iter().map(|edit| edit.name.clone()).collect();
        for edit in edits {
            self.history.did_file(Transaction { name: name.to_string(), operations: vec![] }, Selection::Nothing, edit);
        }
        self.history.join_since(depth, name);
        self.read_files_changed(names.iter().map(String::as_str));
        Ok(Some(self.changed(None)))
    }

    /// What there is to review, with ours beside theirs for the entries and the notations too.
    pub fn review(&self) -> decker_doc::Review {
        let mut review = decker_doc::review(&self.document);
        let notations = std::cell::OnceCell::new();
        for shown in &mut review.differences {
            let one = &shown.difference;
            let read = |file: &str| self.folder.read_beside(file).ok().flatten();
            let theirs = one.theirs.as_deref();
            match one.of {
                DifferenceOf::Entry => {
                    let source = read(&one.file).map(|text| BibSource::parse(&text));
                    shown.ours = source.and_then(|source| source.entry_text(&one.name).map(str::to_string));
                    (shown.ours_read, shown.theirs_read) = both(shown.ours.as_deref(), theirs, readable::of_entry);
                }
                DifferenceOf::Notation => {
                    let source: &NotationSource =
                        notations.get_or_init(|| NotationSource::parse(&read(NOTATIONS_FILE).unwrap_or_default()));
                    shown.ours = source.section(&one.name);
                    let of = |text: &str| readable::of_notation(source, &one.name, text);
                    (shown.ours_read, shown.theirs_read) = both(shown.ours.as_deref(), theirs, of);
                }
                _ => {}
            }
        }
        review
    }

    /// Chooses between ours and theirs, for something both changed. One step to undo.
    ///
    /// # Errors
    ///
    /// [`SourceError::Choice`] when there is no such difference or theirs no longer fits, such as a notation that
    /// needs another one deleted since; [`SourceError::Read`] when a file cannot be written. Nothing is changed then.
    pub fn choose(&mut self, id: u64, keep: Keep) -> Result<Option<Done>, SourceError> {
        let name = match keep {
            Keep::Mine => "Keep mine",
            Keep::Theirs => "Take theirs",
            Keep::Both => "Keep both",
        };
        self.choose_named(name, id, keep)
    }

    /// The same, as a step with a name of its own.
    ///
    /// # Errors
    ///
    /// As [`OpenDocument::choose`].
    pub fn choose_named(&mut self, name: &str, id: u64, keep: Keep) -> Result<Option<Done>, SourceError> {
        let found = self.document.differences.iter().find(|one| one.id == id).cloned();
        let one = found.ok_or_else(|| SourceError::Choice("This choice was made already".to_string()))?;
        let mut wanted = self.document.clone();
        wanted.differences.retain(|other| other.id != id);
        let edits = match one.of {
            DifferenceOf::File => self.file_chosen(&one, keep)?,
            DifferenceOf::Entry => self.entry_chosen(&one, keep)?,
            DifferenceOf::Notation => self.notation_chosen(&one, keep)?,
            DifferenceOf::Title | DifferenceOf::Picture => {
                if keep == Keep::Theirs {
                    let meta = self.document.meta_with_theirs(&one, &self.companions.acronyms());
                    wanted.meta = meta.ok_or_else(|| no_longer_fits(&one, "decker cannot read it"))?;
                }
                Vec::new()
            }
        };
        self.change_together(name, edits, &wanted)
    }

    /// The changes of the files that choosing between two whole files asks for.
    fn file_chosen(&self, one: &Difference, keep: Keep) -> Result<Vec<FileEdit>, SourceError> {
        let edit = |name: &str, after: Option<Vec<u8>>| -> Result<FileEdit, SourceError> {
            Ok(FileEdit { name: name.to_string(), before: self.folder.bytes_beside(name)?, after })
        };
        let copy = match &one.theirs {
            Some(copy) => Some((copy, self.folder.bytes_beside(copy)?)),
            None => None,
        };
        let edits = match (keep, copy) {
            (Keep::Theirs, Some((copy, Some(content)))) => vec![edit(&one.name, Some(content))?, edit(copy, None)?],
            (Keep::Theirs, Some((copy, None))) => {
                return Err(no_longer_fits(one, &format!("{copy} is not in the folder any more")));
            }
            (Keep::Theirs, None) => vec![edit(&one.name, None)?],
            (Keep::Mine, Some((copy, _))) => vec![edit(copy, None)?],
            (Keep::Mine, None) | (Keep::Both, _) => Vec::new(),
        };
        Ok(edits.into_iter().filter(|edit| edit.before != edit.after).collect())
    }

    /// The change of the bibliography that choosing between two entries asks for.
    fn entry_chosen(&self, one: &Difference, keep: Keep) -> Result<Vec<FileEdit>, SourceError> {
        let before = self.folder.read_beside(&one.file)?;
        let mut source = BibSource::parse(before.as_deref().unwrap_or_default());
        let done = match (keep, &one.theirs) {
            (Keep::Theirs, Some(text)) => source.put_text(text).map(drop),
            (Keep::Theirs, None) => {
                source.remove(&one.name);
                Ok(())
            }
            (Keep::Both, Some(text)) => source.put_beside(text, &self.library.key_rule()).map(drop),
            _ => return Ok(Vec::new()),
        };
        done.map_err(|error| no_longer_fits(one, &error.to_string()))?;
        Ok(vec![FileEdit::of_text(&one.file, before, source.text())])
    }

    /// The change of the notations that choosing between two of them asks for.
    fn notation_chosen(&self, one: &Difference, keep: Keep) -> Result<Vec<FileEdit>, SourceError> {
        let before = self.folder.read_beside(NOTATIONS_FILE)?;
        let mut source = NotationSource::parse(before.as_deref().unwrap_or_default());
        let done = match (keep, &one.theirs) {
            (Keep::Theirs, theirs) => source.take_named(&one.name, theirs.as_deref()),
            (Keep::Both, Some(text)) => source.put_beside(&one.name, text).map(drop),
            _ => return Ok(Vec::new()),
        };
        done.map_err(|error| no_longer_fits(one, &error.to_string()))?;
        Ok(vec![FileEdit::of_text(NOTATIONS_FILE, before, source.text().to_string())])
    }
}

/// The error of a choice that cannot be made any more.
fn no_longer_fits(one: &Difference, why: &str) -> SourceError {
    SourceError::Choice(format!("Could not take {} of {}: {}", one.name, one.author, why.trim_end_matches('.')))
}

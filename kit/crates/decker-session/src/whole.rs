//! Typesetting a document whole, away from the thread it is edited on.
//!
//! A [`Job`] is a copy of all that is needed: the document as it was at one moment (its
//! [`State`]), its files, the pages of the run before. It can so be done on another thread
//! while the person goes on typing; what comes out, a [`Whole`], is given back to the
//! [`View`](crate::View), which knows whether the document changed since.
//!
//! What the window will need first (the pictures of the pages it looks at) is drawn here too.

use std::collections::HashMap;
use std::sync::Arc;

use decker_doc::{Diagnostic, Document, Place};
use decker_typeset::{typeset_after, Engine, Files, Ground, Options, Typeset};

use crate::view::{file_problem, looked, missing_font_diagnostics, Told};

/// One state of a document and its files: two pages typeset from the same state are the same.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct State {
    /// The revision of the document.
    pub(crate) revision: u64,
    /// The state of its files (see [`State::same_files`]).
    pub(crate) files: (u64, u64),
}

impl State {
    /// Whether nothing but the text differs: the notations, the bibliography and the pictures
    /// are those of the other state.
    pub(crate) fn same_files(self, other: State) -> bool {
        self.files == other.files
    }
}

/// What the view had before a run.
#[derive(Debug)]
pub(crate) struct Before {
    /// Its pages: most of what the run does is found in them.
    pub(crate) ground: Option<Arc<Ground>>,
    /// What the window was told of each page.
    pub(crate) told: Vec<Told>,
    /// The pages it looks at.
    pub(crate) look: Option<(usize, usize)>,
}

/// A document to typeset whole.
#[derive(Debug)]
pub(crate) struct Job {
    /// Its number: runs are numbered as they are started.
    pub(crate) number: u64,
    /// The state of the document.
    pub(crate) state: State,
    /// The document.
    pub(crate) document: Document,
    /// Its files.
    pub(crate) files: Files,
    /// What the typesetter is told.
    pub(crate) options: Options,
    /// What the view has.
    pub(crate) before: Before,
}

/// Pages typeset, with what a view keeps of them.
#[derive(Debug)]
pub(crate) struct Laid {
    /// The pages.
    pub(crate) ground: Arc<Ground>,
    /// The fingerprint of each.
    pub(crate) prints: Vec<u128>,
    /// The pictures of those the window looks at and does not have, by rank.
    pub(crate) drawn: HashMap<usize, String>,
}

/// What came out of a run.
#[derive(Debug)]
pub(crate) struct Whole {
    /// The number of the job.
    pub(crate) number: u64,
    /// The state of the document that was typeset.
    pub(crate) state: State,
    /// The pages; `None` when Typst refused the document.
    pub(crate) laid: Option<Laid>,
    /// What the typesetter has to say.
    pub(crate) said: Vec<Diagnostic>,
}

impl Job {
    /// Typesets the document.
    pub(crate) fn run(self, engine: &Engine) -> Whole {
        let Job { number, state, document, files, options, before } = self;
        let last = before.ground.as_ref().map(|ground| ground.typeset());
        let done = match typeset_after(engine, &document, &files, &options, last) {
            Ok(done) => done,
            Err(error) => {
                let said: Vec<&str> = error.0.iter().map(|one| one.message.as_str()).collect();
                let message = format!("The document cannot be typeset: {}.", said.join("; "));
                let refusal = Diagnostic::error("typeset.refused", Place::Document, message)
                    .with_hint("The pages shown are those from before the change.");
                return Whole { number, state, laid: None, said: vec![refusal] };
            }
        };
        let mut said = said(&done);
        said.extend(missing_font_diagnostics(&decker_typeset::missing_document_fonts(engine, &files, &document)));
        let compiled = &done.compiled;
        let prints: Vec<u128> = (0..compiled.page_count()).filter_map(|page| compiled.page_fingerprint(page)).collect();
        let known = |index: usize| before.told.get(index).is_some_and(|told| told.drawn && told.print == prints[index]);
        let drawn = (0..prints.len())
            .filter(|index| looked(before.look, *index) && !known(*index))
            .filter_map(|index| Some((index, compiled.svg(index)?)))
            .collect();
        let laid = Laid { ground: Arc::new(Ground::new(done, document)), prints, drawn };
        Whole { number, state, laid: Some(laid), said }
    }
}

/// What the typesetter has to say about a run: the blocks it set aside, the notations
/// it could not read.
fn said(done: &Typeset) -> Vec<Diagnostic> {
    let mut diagnostics: Vec<Diagnostic> = done
        .failed
        .iter()
        .map(|(block, message)| {
            let message = format!("This block cannot be typeset: {message}.");
            Diagnostic::error("typeset.block", Place::Block(*block), message)
        })
        .collect();
    diagnostics.extend(wrong_formulas(done));
    // What Typst refused inside a drawing, placed at its figure.
    diagnostics.extend(done.drawings.iter().cloned());
    if let Some(problem) = &done.notations_problem {
        let place = Place::File { name: decker_science::notations::NOTATIONS_FILE.to_string(), line: None };
        diagnostics.push(
            Diagnostic::error("typeset.notations", place, format!("The notations cannot be typeset: {problem}."))
                .with_hint("The document is shown without them."),
        );
    }
    diagnostics.extend(done.file_problems.iter().map(file_problem));
    diagnostics
}

/// The formulas inside texts that are shown as their source, each placed at its block.
fn wrong_formulas(done: &Typeset) -> impl Iterator<Item = Diagnostic> + '_ {
    done.written.texts.iter().flat_map(|text| {
        let in_title = text.block == decker_typeset::TITLE_BLOCK;
        let place = if in_title { Place::Document } else { Place::Block(text.block) };
        text.wrong.iter().map(move |one| Diagnostic::error("typeset.formula", place.clone(), one.sentence()))
    })
}

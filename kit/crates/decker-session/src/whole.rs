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

use decker_doc::{BlockKind, Diagnostic, Document, Place};
use decker_typeset::{hint_for_name, too_wide, typeset_showing, Engine, Files, Ground, Options, Typeset, WrongFormula};

use crate::letters::{letters_said, place_in};
use crate::view::{file_problem, looked, missing_font_diagnostics, ShownSize, Told};

/// One state of a document and its files: two pages typeset from the same state are the same.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct State {
    /// The revision of the document.
    pub(crate) revision: u64,
    /// The state of its files (see [`State::same_files`]).
    pub(crate) files: (u64, u64),
    /// How many times its numbers were asked to be updated.
    pub(crate) numbers: u64,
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
    /// How large it shows them.
    pub(crate) size: ShownSize,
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
    /// The size those were made for.
    pub(crate) size: ShownSize,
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
    /// Whether nothing was typeset, as the document's own Typst code must first be tried elsewhere and
    /// the job could not wait.
    pub(crate) is_to_wait: bool,
    /// Whether the pages are without some of that code, which is still tried: they are shown meanwhile.
    pub(crate) is_early: bool,
}

/// The pages of a run that is not done: what was edited is right on them, the numbers in the
/// other chapters are still those of before.
#[derive(Debug)]
pub(crate) struct Early {
    /// The number of the job.
    pub(crate) number: u64,
    /// The revision of the document that was typeset.
    pub(crate) revision: u64,
    /// The pages.
    pub(crate) laid: Laid,
}

impl Job {
    /// Typesets the document.
    pub(crate) fn run(self, engine: &Engine) -> Whole {
        self.run_showing(engine, None)
    }

    /// Typesets the document, and gives `early` its pages before they are all right, when there is
    /// more to typeset than what was edited (see [`typeset_showing`]).
    /// Also when the document's own Typst code takes long to be tried elsewhere: the pages are then without it.
    pub(crate) fn run_showing(self, engine: &Engine, early: Option<&(dyn Fn(Early) + Sync)>) -> Whole {
        let (Some(early), Some(patience)) = (early, self.files.patience()) else { return self.run_once(engine, early) };
        let Before { ground, told, look, size } = &self.before;
        let meanwhile = Job {
            number: self.number,
            state: self.state,
            document: self.document.clone(),
            files: self.files.again_in_a_hurry(),
            options: self.options.clone(),
            before: Before { ground: ground.clone(), told: told.clone(), look: *look, size: size.clone() },
        };
        let revision = self.state.revision;
        let show = || {
            if let Whole { number, laid: Some(laid), is_early: true, is_to_wait: false, .. } =
                meanwhile.run_once(engine, None)
            {
                early(Early { number, revision, laid });
            }
        };
        patience.meanwhile(|| self.run_once(engine, Some(early)), show)
    }

    /// Typesets the document once.
    fn run_once(self, engine: &Engine, early: Option<&(dyn Fn(Early) + Sync)>) -> Whole {
        let Job { number, state, document, files, options, before } = self;
        let last = before.ground.as_ref().map(|ground| ground.typeset());
        let show = |done| {
            if let Some(early) = early {
                early(Early { number, revision: state.revision, laid: laid(done, document.clone(), &before) });
            }
        };
        let show: Option<&(dyn Fn(Typeset) + Sync)> = early.map(|_| &show as _);
        let done = match typeset_showing(engine, &document, &files, &options, last, show) {
            Ok(done) => done,
            Err(error) => {
                let is_to_wait = error.is_to_wait();
                let said: Vec<&str> = error.0.iter().map(|one| one.message.as_str()).collect();
                let message = format!("Could not typeset the document: {}.", said.join("; "));
                let refusal = Diagnostic::error("typeset.refused", Place::Document, message)
                    .with_hint("The pages shown are from before the change.");
                let is_to_wait = is_to_wait || files.had_to_wait();
                return Whole { number, state, laid: None, said: vec![refusal], is_to_wait, is_early: false };
            }
        };
        let (is_to_wait, is_early) = (files.had_to_wait(), files.has_stand_ins());
        let mut said = said(&done);
        said.extend(wrong_displayed(&document));
        said.extend(missing_font_diagnostics(&decker_typeset::missing_document_fonts(engine, &files, &document)));
        let apart = engine.letters_apart(&done.compiled);
        said.extend(letters_said(&apart, |apart| place_in(&document, apart)));
        let laid = laid(done, document, &before);
        let ground = &laid.ground;
        said.extend(too_wide(ground.document(), &ground.typeset().compiled, ground.geometry()));
        Whole { number, state, laid: Some(laid), said, is_to_wait, is_early }
    }
}

/// What a view keeps of pages typeset: draws those the window looks at and does not have.
fn laid(done: Typeset, document: Document, before: &Before) -> Laid {
    let compiled = &done.compiled;
    let prints: Vec<u128> = (0..compiled.page_count()).filter_map(|page| compiled.page_fingerprint(page)).collect();
    let known = |index: usize| before.told.get(index).is_some_and(|told| told.drawn && told.print == prints[index]);
    let wanted: Vec<usize> = (0..prints.len()).filter(|index| looked(before.look, *index) && !known(*index)).collect();
    let drawn = before.size.drawn(compiled, &wanted);
    Laid { ground: Arc::new(Ground::new(done, document)), prints, drawn, size: before.size.clone() }
}

/// What the typesetter has to say about a run: the blocks it set aside, the notations
/// it could not read.
fn said(done: &Typeset) -> Vec<Diagnostic> {
    let mut diagnostics: Vec<Diagnostic> = done
        .failed
        .iter()
        .map(|(block, message)| {
            let hint = hint_for_name(message);
            let sentence = format!("Could not typeset this block: {message}.");
            let said = decker_typeset::left_out("typeset.block", Place::Block(*block), message, sentence);
            match hint {
                Some(hint) => said.with_hint(hint),
                None => said,
            }
        })
        .collect();
    diagnostics.extend(wrong_formulas(done));
    // What Typst refused inside a drawing, placed at its figure.
    diagnostics.extend(done.drawings.iter().cloned());
    if let Some(problem) = &done.notations_problem {
        let place = Place::File { name: decker_science::notations::NOTATIONS_FILE.to_string(), line: None };
        diagnostics.push(
            Diagnostic::error("typeset.notations", place, format!("Could not typeset the notations: {problem}."))
                .with_hint("The document is shown without notations."),
        );
    }
    diagnostics.extend(done.file_problems.iter().map(file_problem));
    diagnostics
}

/// The displayed formulas that are shown as their source, each placed at its block.
fn wrong_displayed(document: &Document) -> impl Iterator<Item = Diagnostic> + '_ {
    document.blocks().iter().filter_map(|block| {
        let BlockKind::Equation(equation) = &block.kind else { return None };
        let wrong = WrongFormula::displayed(&equation.source)?;
        Some(Diagnostic::error("typeset.formula", Place::Block(block.id), wrong.sentence()))
    })
}

/// The formulas inside texts that are shown as their source, each placed at its block.
fn wrong_formulas(done: &Typeset) -> impl Iterator<Item = Diagnostic> + '_ {
    done.written.texts.iter().flat_map(|text| {
        let in_title = text.block == decker_typeset::TITLE_BLOCK;
        let place = if in_title { Place::Document } else { Place::Block(text.block) };
        text.wrong.iter().map(move |one| {
            let said = Diagnostic::error("typeset.formula", place.clone(), one.sentence());
            match hint_for_name(&one.message) {
                Some(hint) => said.with_hint(hint),
                None => said,
            }
        })
    })
}

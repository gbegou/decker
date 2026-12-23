//! The pages of an open document, and what changed in them since they were last sent.
//!
//! After a change the document is typeset again. Most pages come out the same: typing a
//! word on page 3 of 40 changes page 3, sometimes the pages after it. A window should
//! not draw forty pages for that, so the view remembers a fingerprint of each page and
//! reports only those that differ ([`View::refresh`]).

use decker_doc::{Diagnostic, Document, Place};
use decker_typeset::{typeset, Compiled, Engine, Files, Geometry, Options, Typeset};
use serde::Serialize;
use ts_rs::TS;

/// One page, as a window draws it.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct PageView {
    /// Its rank, from 0.
    pub index: usize,
    /// Its width, in points.
    pub width: f64,
    /// Its height, in points.
    pub height: f64,
    /// The number printed on it ("iv", "12"), when it has one.
    pub label: Option<String>,
    /// The page as an SVG picture.
    pub svg: String,
}

/// The typeset pages of a document, kept from one change to the next.
#[derive(Debug, Default)]
pub struct View {
    /// The last pages that could be typeset; `None` before the first run, or if none
    /// ever succeeded.
    typeset: Option<Typeset>,
    /// Where everything is on those pages.
    geometry: Option<Geometry>,
    /// The fingerprint of each page already reported.
    reported: Vec<u128>,
}

impl View {
    /// Typesets the document and gives the pages that differ from those reported
    /// before, with what the typesetter has to say.
    ///
    /// When Typst refuses the document as a whole (which setting failing blocks aside
    /// makes rare), the pages of the run before stay, no page is reported, and the
    /// refusal is a diagnostic.
    pub fn refresh(
        &mut self,
        engine: &Engine,
        document: &Document,
        files: &Files,
        options: &Options,
    ) -> (Vec<PageView>, Vec<Diagnostic>) {
        let done = match typeset(engine, document, files, options) {
            Ok(done) => done,
            Err(error) => {
                let said: Vec<&str> = error.0.iter().map(|one| one.message.as_str()).collect();
                let message = format!("The document cannot be typeset: {}.", said.join("; "));
                let refusal = Diagnostic::error("typeset.refused", Place::Document, message)
                    .with_hint("The pages shown are those from before the change.");
                return (Vec::new(), vec![refusal]);
            }
        };
        let compiled = &done.compiled;
        let fingerprints: Vec<u128> =
            (0..compiled.page_count()).filter_map(|page| compiled.page_fingerprint(page)).collect();
        // `zip` would stop at the shorter list; `get` gives `None` past the end of the
        // old one, so pages added at the end count as changed.
        let pages = fingerprints
            .iter()
            .enumerate()
            .filter(|(index, fingerprint)| self.reported.get(*index) != Some(fingerprint))
            .filter_map(|(index, _)| page(compiled, index))
            .collect();
        let mut diagnostics = said(&done);
        diagnostics.extend(missing_font_diagnostics(&decker_typeset::missing_document_fonts(engine, files, document)));
        self.reported = fingerprints;
        self.geometry = Some(Geometry::read(compiled, &done.written));
        self.typeset = Some(done);
        (pages, diagnostics)
    }

    /// Forgets which pages were reported: the next [`View::refresh`] gives them all. For
    /// a window that opens on a document already typeset.
    pub fn forget_reported(&mut self) {
        self.reported.clear();
    }

    /// How many pages there are.
    pub fn page_count(&self) -> usize {
        self.typeset.as_ref().map_or(0, |done| done.compiled.page_count())
    }

    /// Where everything is on the pages; `None` before the first run.
    pub fn geometry(&self) -> Option<&Geometry> {
        self.geometry.as_ref()
    }

    /// The compiled pages, for an export to PDF; `None` before the first run.
    pub fn compiled(&self) -> Option<&Compiled> {
        self.typeset.as_ref().map(|done| &done.compiled)
    }
}

/// One page of compiled pages, drawn.
pub(crate) fn page(compiled: &Compiled, index: usize) -> Option<PageView> {
    let (width, height) = compiled.page_size(index)?;
    Some(PageView { index, width, height, label: compiled.page_label(index), svg: compiled.svg(index)? })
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

/// A file of the document that Typst refused (its definitions, its template), as a
/// diagnostic at its line.
pub(crate) fn file_problem(problem: &decker_typeset::FileProblem) -> Diagnostic {
    let place = Place::File { name: problem.file.clone(), line: problem.line };
    let message = format!("{} cannot be used: {}.", problem.file, problem.message);
    Diagnostic::error("typeset.file", place, message).with_hint("The document is shown without this file.")
}

/// The diagnostics for fonts a layout names that are not there.
pub(crate) fn missing_font_diagnostics(missing: &[decker_typeset::MissingFont]) -> Vec<Diagnostic> {
    let place = || Place::File { name: decker_typeset::FONTS_FOLDER.to_string(), line: None };
    missing.iter().map(|font| Diagnostic::warning("typeset.font-missing", place(), font.message())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// A document from its text.
    fn document(text: &str) -> Document {
        decker_doc::format::read(text, &BTreeSet::new()).expect("a document")
    }

    /// The ranks of the pages a refresh reports.
    fn refreshed(view: &mut View, engine: &Engine, text: &str) -> (Vec<usize>, Vec<&'static str>) {
        let (pages, said) = view.refresh(engine, &document(text), &Files::none(), &Options::default());
        (pages.iter().map(|page| page.index).collect(), said.iter().map(|one| one.code).collect())
    }

    #[test]
    fn only_the_pages_that_changed_are_reported() {
        let engine = Engine::new();
        let mut view = View::default();
        let two_pages = "First page.\n\n\\newpage\n\nSecond page.\n";
        let (pages, _) = refreshed(&mut view, &engine, two_pages);
        assert_eq!(pages, [0, 1], "all of them the first time");
        assert_eq!(view.page_count(), 2);

        assert_eq!(refreshed(&mut view, &engine, two_pages).0, [] as [usize; 0], "nothing changed");
        let (pages, _) = refreshed(&mut view, &engine, &two_pages.replace("Second", "Last"));
        assert_eq!(pages, [1]);

        view.forget_reported();
        assert_eq!(refreshed(&mut view, &engine, two_pages).0.len(), 2);
    }

    #[test]
    fn a_formula_typst_refuses_is_a_diagnostic_and_the_pages_are_still_there() {
        let engine = Engine::new();
        let mut view = View::default();
        let (pages, said) = refreshed(&mut view, &engine, "Sound.\n\nThe speed $speed = 1$.\n");
        assert_eq!((pages, said), (vec![0], vec!["typeset.formula"]));
        assert!(view.geometry().is_some() && view.compiled().is_some());
    }
}

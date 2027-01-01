//! From a presentation to pages, in one call: what Typst refuses is set aside.
//!
//! Typst gives no page at all when one formula is wrong. So [`typeset()`] works by rounds: write,
//! compile, and if Typst refuses, find what the error is about, leave that out and begin again. It
//! looks, in this order, at the Typst definitions of the folder, a damaged picture, the notations,
//! the preamble, then the element whose source holds the place of the error. What was left out is in
//! the result ([`Typeset`]), and [`Typeset::diagnostics`] says it in words. Documents have the same
//! rounds, in `../typeset.rs`.

use std::collections::BTreeMap;

use decker_doc::{Diagnostic, Place};
use decker_science::notations::NOTATIONS_FILE;
use decker_slides::{ElementId, ElementKind, Presentation};

use super::{write, Options, Pages, Written};
use crate::engine::{CompileError, Compiled, Engine};
use crate::files::Files;
use crate::said::{missing_value, said_in};
use crate::typeset::formula_at;
use crate::write::{hint_for_name, WrongFormula};

/// How many times a presentation is written again with what Typst refused set aside.
/// Each round sets aside at least one more element (or the notations, or the preamble).
const ROUNDS: usize = 16;

/// A typeset presentation.
#[derive(Debug, Clone)]
pub struct Typeset {
    /// The pages.
    pub compiled: Compiled,
    /// The source they were compiled from, and what each page shows.
    pub written: Written,
    /// The elements Typst could not typeset, with what it said. Each is shown on its
    /// pages as a box that says so.
    pub failed: BTreeMap<ElementId, String>,
    /// How far apart the lines of its fonts are ([`Options::leadings`]).
    pub leadings: crate::Leadings,
    /// What Typst said of the notations, when it could not read their module: the
    /// presentation is then typeset without them.
    pub notations_problem: Option<String>,
    /// What Typst said of the presentation's preamble, when it refused it: the
    /// presentation is then typeset without it.
    pub preamble_problem: Option<String>,
    /// What Typst said of the Typst definitions of the presentation's folder, when it
    /// refused the file: the presentation is then typeset without it.
    pub file_problems: Vec<crate::FileProblem>,
}

/// Typesets a presentation.
///
/// One element Typst refuses (a formula that uses a name it does not know, a picture
/// whose file is missing, Typst markup with a mistake) does not stop the rest: the
/// element is set aside, shown as a box with what Typst said, and the presentation is
/// typeset again without it.
///
/// # Errors
///
/// [`CompileError`] when what Typst refuses is not in an element (so cannot be set
/// aside), or when too many elements are refused.
///
/// ```
/// use decker_slides::{Container, ElementAttrs, ElementKind, Formula, Presentation, Rect, SlideAttrs};
/// use decker_typeset::slides::{self, Options};
/// use decker_typeset::{Engine, Files};
///
/// let mut presentation = Presentation::new();
/// let slide = presentation.push_slide(SlideAttrs::default());
/// let attrs = ElementAttrs { rect: Rect::new(100.0, 100.0, 400.0, 100.0), ..ElementAttrs::default() };
/// // `speed` is not a name Typst's formulas know.
/// let wrong = ElementKind::Formula(Formula { source: "speed = d/t".into(), ..Formula::default() });
/// let id = presentation.push_element(&Container::Slide(slide), attrs, wrong).unwrap();
///
/// let typeset = slides::typeset(&Engine::new(), &presentation, &Files::none(), &Options::default())?;
/// assert_eq!(typeset.compiled.page_count(), 1);
/// assert_eq!(typeset.failed[&id], "unknown variable: speed");
/// let said = &typeset.diagnostics(&presentation)[0];
/// assert_eq!(said.message, "Could not typeset this element: unknown variable: speed.");
/// assert_eq!(said.place, decker_doc::Place::Slide { slide: slide.0, element: Some(id.0) });
/// # Ok::<(), decker_typeset::CompileError>(())
/// ```
pub fn typeset(
    engine: &Engine,
    presentation: &Presentation,
    files: &Files,
    options: &Options,
) -> Result<Typeset, CompileError> {
    typeset_after(engine, presentation, files, options, None)
}

/// Typesets a presentation as [`typeset()`] does, starting from its pages of a moment ago,
/// which makes it much quicker (see [`Engine::compile_after`]). `before` must have been
/// typeset with the same [`Options::pages`].
///
/// # Errors
///
/// As [`typeset()`].
pub fn typeset_after(
    engine: &Engine,
    presentation: &Presentation,
    files: &Files,
    options: &Options,
    before: Option<&Typeset>,
) -> Result<Typeset, CompileError> {
    // A copy the rounds can add to; the caller's options are not touched.
    let mut options = options.clone();
    if options.leadings.is_empty() {
        options.leadings = crate::leadings::leadings(engine, files, presentation, &options.fonts);
    }
    let (mut notations_problem, mut preamble_problem) = (None, None);
    let mut file_problems = Vec::new();
    let mut round = 0;
    loop {
        let written = write(presentation, &options);
        let modules = crate::write::modules(&options.texts);
        let errors = match engine.compile_after(&written.source, files, &modules, before.map(|it| &it.compiled)) {
            Ok(compiled) => {
                let Options { failed, leadings, .. } = options;
                return Ok(Typeset {
                    compiled,
                    written,
                    failed,
                    leadings,
                    notations_problem,
                    preamble_problem,
                    file_problems,
                });
            }
            Err(errors) => errors,
        };
        if errors.is_to_wait() {
            return Err(errors);
        }
        round += 1;
        // A mistake in the definitions file: without it, once.
        let named = [options.texts.definitions.as_ref().map(|_| crate::DEFINITIONS_FILE)];
        let in_an_element = |at: usize| element_at(&written, at).is_some();
        if let Some(problem) = crate::typeset::own_file_problem(&errors, &named, in_an_element) {
            options.texts.definitions = None;
            file_problems.push(problem);
            continue;
        }
        if round < ROUNDS
            && crate::damaged::set_aside(engine, files, &errors, pictures(presentation, &written), &mut options.failed)
        {
            continue;
        }
        if set_aside_refused_by_packages(engine, presentation, files, &written, before, &errors, &mut options) {
            continue;
        }
        if without_what_all_share(&errors, &written, &mut options, &mut notations_problem, &mut preamble_problem) {
            continue;
        }
        let known = options.failed.len() + options.texts.refused.len();
        set_aside(&errors, presentation, &written, &mut options);
        // No element is to blame: it may be the notes, which are then written as plain
        // words, once.
        if options.failed.len() + options.texts.refused.len() == known
            && options.pages == Pages::Notes
            && !options.plain_notes
        {
            options.plain_notes = true;
            continue;
        }
        // Nothing more to set aside: the errors are the answer.
        if options.failed.len() + options.texts.refused.len() == known || round == ROUNDS {
            return Err(errors);
        }
    }
}

/// Does without the notations or the preamble when the mistake is in them, once for each, and keeps what was said.
/// Gives whether it did.
fn without_what_all_share(
    errors: &CompileError,
    written: &Written,
    options: &mut Options,
    notations_problem: &mut Option<String>,
    preamble_problem: &mut Option<String>,
) -> bool {
    let first = || errors.0.first().map(|error| error.message.clone());
    // A mistake that is not in the source and comes with notations is taken to be theirs.
    if options.texts.notations.is_some() && errors.0.iter().all(|error| error.source.is_none()) {
        *notations_problem = first();
        options.texts.notations = None;
        return true;
    }
    let Some(preamble) = &written.preamble else { return false };
    let within = errors.0.iter().any(|error| error.source.as_ref().is_some_and(|at| preamble.contains(&at.start)));
    if within {
        *preamble_problem = first();
        options.without_preamble = true;
    }
    within
}

/// Sets aside the elements whose mistake a Typst package found, which Typst gives no place for (see
/// `blame.rs`). Gives whether there was one.
fn set_aside_refused_by_packages(
    engine: &Engine,
    presentation: &Presentation,
    files: &Files,
    written: &Written,
    before: Option<&Typeset>,
    errors: &CompileError,
    options: &mut Options,
) -> bool {
    let is_typst = |id| presentation.element(id).is_some_and(|element| matches!(element.kind, ElementKind::Typst(_)));
    let elements = written.elements.iter().map(|(range, one)| (range.clone(), one.element));
    let suspects = crate::blame::suspects(elements, before.map(|before| &before.failed), is_typst);
    let mut failed = std::mem::take(&mut options.failed);
    let compile = |failed: &std::collections::BTreeMap<ElementId, String>| {
        let options = Options { failed: failed.clone(), ..options.clone() };
        let source = write(presentation, &options).source;
        let from = before.map(|before| &before.compiled);
        engine.compile_after(&source, files, &crate::write::modules(&options.texts), from).err()
    };
    let found = crate::blame::set_aside(errors, &suspects, &mut failed, compile);
    options.failed = failed;
    found
}

/// The pictures the presentation shows, each with its element; for a video, the picture shown
/// before it plays.
fn pictures<'a>(presentation: &'a Presentation, written: &'a Written) -> impl Iterator<Item = (ElementId, &'a str)> {
    written.elements.iter().filter_map(|(_, one)| match &presentation.element(one.element)?.kind {
        ElementKind::Picture(picture) => Some((one.element, picture.picture.source.as_str())),
        ElementKind::Video(video) => Some((one.element, video.poster.as_deref()?)),
        _ => None,
    })
}

/// Notes in the options what Typst refused, each at its place: a formula alone, else the
/// element around it.
fn set_aside(errors: &CompileError, presentation: &Presentation, written: &Written, options: &mut Options) {
    for error in &errors.0 {
        let Some(at) = error.source.as_ref().map(|range| range.start) else { continue };
        if let Some(formula) = formula_at(&written.source, &written.placed, at) {
            let message = missing_value(error, &formula, &options.texts.values)
                .unwrap_or_else(|| said_in(error, &written.source, &formula));
            options.texts.refused.entry(formula).or_insert(message);
        } else if let Some(element) = element_at(written, at) {
            // `entry(…).or_insert_with(…)` keeps the first thing said of an element.
            let typed = typed_in(presentation, element);
            let message = missing_value(error, typed, &options.texts.values);
            let said = || message.unwrap_or_else(|| said_in(error, &written.source, typed));
            options.failed.entry(element).or_insert_with(said);
        }
    }
}

/// The formula or the Typst code of an element, as the person typed it; empty for another element.
fn typed_in(presentation: &Presentation, element: ElementId) -> &str {
    match presentation.element(element).map(|element| &element.kind) {
        Some(ElementKind::Formula(formula)) => &formula.source,
        Some(ElementKind::Typst(typst)) => &typst.source,
        _ => "",
    }
}

/// The element whose source holds a place of the source: the innermost one, when an
/// element is inside a group.
fn element_at(written: &Written, at: usize) -> Option<ElementId> {
    let holding = written.elements.iter().filter(|(range, _)| range.contains(&at));
    holding.min_by_key(|(range, _)| range.len()).map(|(_, written)| written.element)
}

impl Typeset {
    /// What there is to say of the typesetting, for the person: each element set aside,
    /// placed at its slide (the message does not repeat which: a window or the terminal
    /// names it from the place); the notations or the preamble left out.
    pub fn diagnostics(&self, presentation: &Presentation) -> Vec<Diagnostic> {
        let mut found = Vec::new();
        for (element, message) in &self.failed {
            // An element of a layout is on several slides: the first one names it.
            let slide = self.written.elements.iter().find(|(_, written)| written.element == *element);
            let place = slide.map_or(Place::Document, |(_, written)| Place::Slide {
                slide: written.slide.0,
                element: Some(element.0),
            });
            let hint = hint_for_name(message);
            // An element that was not written cannot have been refused; should it happen,
            // its label says which it is.
            let sentence = match &place {
                Place::Slide { .. } => format!("Could not typeset this element: {message}."),
                _ => {
                    let label = presentation.element(*element).map_or_else(String::new, |found| found.label());
                    format!("Could not typeset {label}: {message}.")
                }
            };
            found.push(
                crate::left_out("slides.element-refused", place, message, sentence)
                    .with_hint(hint.as_deref().unwrap_or("A box with this message takes its place on the slide.")),
            );
        }
        found.extend(self.wrong_formulas(presentation));
        if let Some(message) = &self.notations_problem {
            let place = Place::File { name: NOTATIONS_FILE.to_string(), line: None };
            found.push(
                Diagnostic::error("notations.refused", place, format!("Could not read the notations: {message}."))
                    .with_hint("The presentation is shown without notations."),
            );
        }
        found.extend(self.file_problems.iter().map(|problem| {
            let place = Place::File { name: problem.file.clone(), line: problem.line };
            let message = format!("Could not use {}: {}.", problem.file, problem.message);
            crate::left_out("typeset.file", place, &problem.message, message)
                .with_hint("The presentation is shown without this file.")
        }));
        if let Some(message) = &self.preamble_problem {
            found.push(
                Diagnostic::error(
                    "slides.preamble-refused",
                    Place::Document,
                    format!(
                        "Could not use the preamble: \
                 {message}."
                    ),
                )
                .with_hint("The presentation is shown without the preamble."),
            );
        }
        found
    }

    /// The formulas that are shown as their source, inside texts and alone, each placed at its
    /// element. An element printed on several slides says it once.
    fn wrong_formulas(&self, presentation: &Presentation) -> Vec<Diagnostic> {
        let mut said = std::collections::BTreeSet::new();
        let in_texts =
            self.written.texts.iter().flat_map(|text| text.wrong.iter().map(move |one| (text.element, one.clone())));
        let alone =
            self.written.elements.iter().filter_map(|(_, one)| match &presentation.element(one.element)?.kind {
                ElementKind::Formula(formula) => Some((one.element, WrongFormula::displayed(&formula.source)?)),
                _ => None,
            });
        in_texts
            .chain(alone)
            .filter(|(element, one)| said.insert((*element, one.source.clone())))
            .map(|(element, one)| {
                let slide = self.written.elements.iter().find(|(_, written)| written.element == element);
                let place = slide.map_or(Place::Document, |(_, written)| Place::Slide {
                    slide: written.slide.0,
                    element: Some(element.0),
                });
                let said = Diagnostic::error("typeset.formula", place, one.sentence());
                match hint_for_name(&one.message) {
                    Some(hint) => said.with_hint(hint),
                    None => said,
                }
            })
            .collect()
    }
}

//! The runs of Typst: a source laid out, again and again, until its numbers are right.
//!
//! A reference is printed before the thing it names has a number, a table of contents before
//! the pages are cut: Typst lays the document out with the numbers and places of a run
//! before, looks whether they still hold, and starts again when they do not. `typst::compile`
//! starts each time from nothing, so that after a single letter a long document is laid out
//! at least twice, and all that prints a number is worked out anew in the first run.
//!
//! [`run`] is the same loop with one difference: it can start from the numbers and places of
//! the last pages of the same document. After most keys these still hold, and one run is
//! enough, in which only the paragraph that changed is laid out.
//!
//! The pages are as right as those of `typst::compile`: the loop ends on the same condition,
//! that laying out with the numbers of the pages just made gives these pages.
//!
//! *Written for Typst 0.14, whose `compile_impl` (`typst/src/lib.rs`) this follows. What to
//! check at an upgrade: that function, line by line.*

use comemo::{Track, Tracked};
use typst::diag::{warning, SourceDiagnostic, SourceResult};
use typst::engine::{Engine, Route, Sink, Traced};
use typst::foundations::{Content, StyleChain, Target, TargetElem};
use typst::introspection::Introspector;
use typst::layout::PagedDocument;
use typst::syntax::{Source, Span};
use typst::{World, ROUTINES};

/// The most times a document is laid out: Typst's own number. One that is not settled then
/// (its numbers push one another about for ever) is taken as it is.
const MOST_RUNS: usize = 5;

/// What a run of Typst gave.
pub(crate) struct Ran {
    /// The pages, or what Typst refused.
    pub(crate) output: SourceResult<PagedDocument>,
    /// What it warned about.
    pub(crate) warnings: Vec<SourceDiagnostic>,
    /// How many times the document was laid out.
    pub(crate) rounds: usize,
}

/// Compiles the main source of a world to pages. `before` holds the numbers and places of the
/// pages of the same document a moment ago, to start from; without it, the start is from
/// nothing.
pub(crate) fn run(world: &dyn World, main: &Source, before: Option<&Introspector>) -> Ran {
    let mut sink = Sink::new();
    let mut rounds = 0;
    let output = pages(world.track(), main, before, &mut sink, &mut rounds);
    Ran { output, warnings: sink.warnings().into_iter().collect(), rounds }
}

/// The loop itself: evaluates the source once, then lays it out until the numbers hold.
fn pages(
    world: Tracked<dyn World + '_>,
    main: &Source,
    before: Option<&Introspector>,
    sink: &mut Sink,
    rounds: &mut usize,
) -> SourceResult<PagedDocument> {
    let content = evaluate(world, main, sink)?;
    let nothing = Introspector::default();
    // The numbers the next layout reads: those before, then those of the pages just made.
    let mut known = before.unwrap_or(&nothing);
    let mut document: PagedDocument;
    let last = loop {
        let mut said = Sink::new();
        // What the layout reads of the numbers is noted in the constraint, which can then
        // be asked whether other numbers would have given the same answers.
        let constraint = comemo::Constraint::new();
        document = lay_out(world, &content, known.track_with(&constraint), &mut said)?;
        *rounds += 1;
        if constraint.validate(&document.introspector) {
            break said;
        }
        if *rounds >= MOST_RUNS {
            said.warn(warning!(Span::detached(), "layout did not converge within 5 attempts"));
            break said;
        }
        known = &document.introspector;
    };
    sink.extend_from_sink(last);
    let delayed = sink.delayed();
    if delayed.is_empty() {
        Ok(document)
    } else {
        Err(delayed)
    }
}

/// Reads the main source of a world: what it says is to be laid out.
pub(crate) fn evaluate(world: Tracked<dyn World + '_>, main: &Source, sink: &mut Sink) -> SourceResult<Content> {
    let (traced, route) = (Traced::default(), Route::default());
    let module = typst_eval::eval(&ROUTINES, world, traced.track(), sink.track_mut(), route.track(), main)?;
    Ok(module.content())
}

/// Lays content out once, with the numbers and places in `known`.
pub(crate) fn lay_out(
    world: Tracked<dyn World + '_>,
    content: &Content,
    known: Tracked<Introspector>,
    sink: &mut Sink,
) -> SourceResult<PagedDocument> {
    let library = world.library();
    let base = StyleChain::new(&library.styles);
    let target = TargetElem::target.set(Target::Paged).wrap();
    let traced = Traced::default();
    let mut engine = Engine {
        world,
        introspector: known,
        traced: traced.track(),
        sink: sink.track_mut(),
        route: Route::default(),
        routines: &ROUTINES,
    };
    typst_layout::layout_document(&mut engine, content, base.chain(&target))
}

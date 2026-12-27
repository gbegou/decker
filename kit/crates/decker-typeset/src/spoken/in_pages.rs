//! The words of the formulas, put in the pages a PDF is made of.
//!
//! A reader who cannot see a formula has it read aloud, from words kept in the PDF. Those the author
//! wrote come first; this gives the others the words `decker` makes of them, when the PDF is made and
//! not before.

use decker_doc::{BlockKind, Document, Equation};
use typst::foundations::{Packed, StyleChain};
use typst::introspection::Tag;
use typst::layout::{Frame, FrameItem, PagedDocument};
use typst::math::EquationElem;

use super::spoken;
use crate::{typeset, Engine, Files, Options};

/// The words a PDF would give to a displayed formula, for somebody who decides whether to write
/// better ones; `None` for one that Typst refuses. `files` and `options` are those of the
/// document it is in: a notation is said as it is printed.
///
/// ```
/// use decker_typeset::{say_formula, Engine, Files, Options};
///
/// let words = say_formula(&Engine::new(), "x^2", "en", &Files::none(), &Options::default());
/// assert_eq!(words.as_deref(), Some("x squared"));
/// ```
pub fn say_formula(engine: &Engine, source: &str, language: &str, files: &Files, options: &Options) -> Option<String> {
    let mut document = Document::new();
    document.meta.language = language.to_string();
    let equation = Equation { source: source.to_string(), numbered: false, ..Equation::default() };
    document.push(BlockKind::Equation(equation));
    let done = typeset(engine, &document, files, options).ok()?;
    // A formula Typst refuses is set aside, and a message is on the page in its place.
    done.compiled.document.pages.iter().find_map(|page| first(&page.frame))
}

/// The words of the first formula of a frame.
fn first(frame: &Frame) -> Option<String> {
    frame.items().find_map(|(_, item)| match item {
        FrameItem::Group(group) => first(&group.frame),
        FrameItem::Tag(Tag::Start(element, _)) => said(element.to_packed::<EquationElem>()?),
        _ => None,
    })
}

/// The words decker makes for a formula; `None` for one that has some.
fn said(equation: &Packed<EquationElem>) -> Option<String> {
    if equation.alt.get_ref(StyleChain::default()).is_some() {
        return None;
    }
    let language = equation.locale.map(|locale| locale.lang.as_str().to_string()).unwrap_or_default();
    Some(spoken(&equation.body, &language))
}

/// Gives words to every formula that has none.
///
/// They are put in the finished pages, not in the source: the pages of the window need none, and
/// typing would wait for them. `typst-pdf` finds a formula by the mark in the page where it
/// starts, which holds the whole element.
pub(crate) fn describe(document: &mut PagedDocument) {
    for page in &mut document.pages {
        if let Some(frame) = described(&page.frame) {
            page.frame = frame;
        }
    }
}

/// A frame whose formulas have words; `None` when it has no formula to give any to, so that the
/// frame stays shared with the document it is a copy of.
fn described(frame: &Frame) -> Option<Frame> {
    let mut items = Vec::new();
    let mut changed = false;
    for (at, item) in frame.items() {
        let new = match item {
            FrameItem::Group(group) => described(&group.frame).map(|frame| {
                let mut group = group.clone();
                group.frame = frame;
                FrameItem::Group(group)
            }),
            FrameItem::Tag(tag) => with_words(tag).map(FrameItem::Tag),
            _ => None,
        };
        changed |= new.is_some();
        items.push((*at, new.unwrap_or_else(|| item.clone())));
    }
    if !changed {
        return None;
    }
    let mut copy = frame.clone();
    copy.clear();
    copy.push_multiple(items);
    Some(copy)
}

/// The mark where a formula without words starts, with words; `None` for any other mark.
fn with_words(tag: &Tag) -> Option<Tag> {
    let Tag::Start(element, flags) = tag else { return None };
    let equation = element.to_packed::<EquationElem>()?;
    let words = said(equation)?;
    let mut equation = equation.clone();
    equation.alt.set(Some(words.into()));
    Some(Tag::Start(equation.pack(), *flags))
}

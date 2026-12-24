//! The open documents described by their shape: what they are made of, never what they say.
//!
//! A bug often depends on the document (a figure in a theorem, two hundred slides, a file on
//! a network disk), and the document cannot be asked for. So the diagnostics count: the blocks
//! by kind, the words, the pages, what the checks found by the short name of each kind of
//! problem (`citation.unknown`), and say how the file stands: locked, unsaved, changed outside.

use std::collections::{BTreeMap, HashMap};
use std::sync::mpsc::RecvTimeoutError;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use decker_doc::Diagnostic;
use decker_session::{Companions, Event, OpenDocument, OpenPresentation};

use super::facts::{fact, within, Fact};
use super::tally::name_of;
use crate::host::Host;
use crate::messages::SessionId;

/// How long a document may take to describe itself.
const PATIENCE: Duration = Duration::from_secs(2);

/// What the checks last found in each open document: how many problems of each kind.
static PROBLEMS: Mutex<Option<HashMap<SessionId, BTreeMap<&'static str, usize>>>> = Mutex::new(None);

/// Notes what an event says of the problems of a document.
pub(crate) fn note(session: SessionId, event: &Event) {
    let found: &[Diagnostic] = match event {
        Event::Delta(delta) => &delta.diagnostics,
        Event::SlideDelta(delta) => &delta.diagnostics,
        _ => return,
    };
    let mut problems = PROBLEMS.lock().unwrap_or_else(PoisonError::into_inner);
    let mut counts = BTreeMap::new();
    for problem in found {
        *counts.entry(problem.code).or_default() += 1;
    }
    problems.get_or_insert_with(HashMap::new).insert(session, counts);
}

/// The problems last found in a document, by kind.
fn problems_of(session: SessionId) -> String {
    let problems = PROBLEMS.lock().unwrap_or_else(PoisonError::into_inner);
    problems.as_ref().and_then(|all| all.get(&session)).map_or("not known yet".to_string(), listed)
}

/// Counts as a line: `figure 3, heading 12`; `none` when there are none.
fn listed(counts: &BTreeMap<impl AsRef<str>, usize>) -> String {
    if counts.is_empty() {
        return "none".to_string();
    }
    let each: Vec<String> = counts.iter().map(|(name, count)| format!("{} {count}", name.as_ref())).collect();
    each.join(", ")
}

/// Things counted by the name of their kind.
fn by_kind<T: std::fmt::Debug>(all: impl Iterator<Item = T>) -> String {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for one in all {
        *counts.entry(name_of(&one)).or_default() += 1;
    }
    listed(&counts)
}

/// Yes or no, as a report says it.
fn yes(value: bool) -> &'static str {
    if value {
        "yes"
    } else {
        "no"
    }
}

/// What a document is made of.
fn of_document(open: &OpenDocument) -> Vec<Fact> {
    let document = open.document();
    let counts = decker_session::count(document);
    let mut facts = vec![
        fact("kind", "document"),
        fact(
            "blocks",
            format!("{}: {}", document.blocks().len(), by_kind(document.blocks().iter().map(|block| &block.kind))),
        ),
        fact(
            "length",
            format!("{} words, {} characters, {} pages", counts.words, counts.characters, open.view().page_count()),
        ),
        fact("language", document.meta.language.clone()),
        fact("revision", format!("{}, unsaved changes: {}", open.revision(), yes(open.is_modified()))),
    ];
    facts.extend(of_companions(open.companions()));
    facts
}

/// What a presentation is made of.
fn of_presentation(open: &OpenPresentation) -> Vec<Fact> {
    let presentation = open.presentation();
    let slides = presentation.slides();
    let elements = || slides.iter().flat_map(|slide| &slide.elements);
    let steps: usize = elements().map(|element| element.attrs.steps.len()).sum();
    let mut facts = vec![
        fact("kind", "presentation"),
        fact(
            "slides",
            format!(
                "{}, {} themes, {} layouts",
                slides.len(),
                presentation.themes().len(),
                presentation.layouts().len()
            ),
        ),
        fact("elements", format!("{}: {}", elements().count(), by_kind(elements().map(|element| &element.kind)))),
        fact("builds", steps.to_string()),
        fact("language", presentation.meta.language.clone()),
        fact("revision", format!("{}, unsaved changes: {}", open.revision(), yes(open.is_modified()))),
    ];
    facts.extend(of_companions(open.companions()));
    facts
}

/// The files beside a document that change how it is typeset.
fn of_companions(companions: &Companions) -> Vec<Fact> {
    let mut found = Vec::new();
    if companions.notations.is_some() {
        found.push("notations".to_string());
    }
    if !companions.bibliography.is_empty() {
        found.push(format!("{} bibliography files", companions.bibliography.len()));
    }
    if companions.definitions.is_some() {
        found.push("Typst definitions".to_string());
    }
    vec![fact("with", if found.is_empty() { "nothing beside it".to_string() } else { found.join(", ") })]
}

impl Host {
    /// Every open document, as its number and its facts. A document that does not answer in two
    /// seconds is said to be busy, which is itself worth knowing.
    pub(crate) fn shapes(&self) -> Vec<(SessionId, Vec<Fact>)> {
        let host = self.clone();
        let Some(ids) = within(PATIENCE, move || host.open_sessions()) else {
            return vec![(
                SessionId(0),
                vec![fact("documents", "the list of the open documents did not answer in 2 s")],
            )];
        };
        ids.into_iter().map(|id| (id, self.shape(id))).collect()
    }

    /// The facts of one open document.
    fn shape(&self, id: SessionId) -> Vec<Fact> {
        let host = self.clone();
        let asked = within(PATIENCE, move || {
            let document = host.ask_later(id, of_document);
            document.or_else(|| host.ask_slides_later(id, |open| of_presentation(open)))
        });
        let busy = || vec![fact("state", "busy: the document did not answer in 2 s")];
        let mut facts = match asked {
            None => busy(),
            Some(None) => vec![fact("kind", "Typst project")],
            Some(Some(answer)) => match answer.recv_timeout(PATIENCE) {
                Ok(facts) => facts,
                Err(RecvTimeoutError::Timeout) => busy(),
                Err(RecvTimeoutError::Disconnected) => vec![fact("state", "its thread has ended")],
            },
        };
        facts.push(fact("problems", problems_of(id)));
        let host = self.clone();
        facts.extend(
            within(PATIENCE, move || host.file_state(id))
                .unwrap_or_else(|| vec![fact("file", "being read or written for more than 2 s")]),
        );
        facts
    }
}

//! The notation manager's calls: the list of notations, changes to them, and the review
//! of a LaTeX preamble to import.
//!
//! What they do is in `decker-session` (`notations.rs`, `open/notations.rs`); the reading
//! of a preamble is in `decker-convert` (`from_latex/macros.rs`). This file carries the
//! calls to a session and its answers back, and fills in the one spelling of a symbol
//! (LaTeX or Typst) that a person left out.

use decker_convert::from_latex::{read_acronyms, read_macros};
use decker_convert::math::from_latex::to_typst;
use decker_convert::math::latex::to_latex;
use decker_session::{
    notations, review_acronym, review_macro, EntryEdit, EntryKind, ImportItem, MacroRead, MacroReview, NotationChange,
    ReviewStatus, Spelled,
};

use crate::host::Host;
use crate::messages::{Call, Reply};

/// One spelling of a symbol with the format left empty written from the other one. An
/// error says why it could not be: a symbol with arguments is not converted.
fn both_formats(mut spelling: Spelled, arguments: u8) -> Result<Spelled, String> {
    let (latex, typst) = (spelling.latex.trim().to_string(), spelling.typst.trim().to_string());
    if !latex.is_empty() && !typst.is_empty() {
        return Ok(spelling);
    }
    if arguments > 0 || latex.contains('#') || typst.contains('#') {
        return Err("A symbol with arguments needs a Typst form and a LaTeX form.".to_string());
    }
    if latex.is_empty() {
        spelling.latex = to_latex(&typst).map_err(|error| {
            format!(
                "Could not convert the Typst form to LaTeX: \
         {error}"
            )
        })?;
    } else {
        let converted = to_typst(&latex);
        if let Some(problem) = converted.problems.first() {
            return Err(format!("Could not convert the LaTeX form to Typst. {}", problem.message));
        }
        spelling.typst = converted.typst;
    }
    Ok(spelling)
}

/// `entry` with every spelling of its symbol written in both formats; a language left
/// without any symbol is dropped. The first spelling is the default language's, which the
/// others fall back on: it is needed.
fn both_spellings(mut entry: EntryEdit) -> Result<EntryEdit, String> {
    if entry.kind != EntryKind::Notation {
        return Ok(entry);
    }
    let named = |one: &Spelled| !(one.latex.trim().is_empty() && one.typst.trim().is_empty());
    entry.symbol.retain(named);
    if entry.symbol.is_empty() {
        return Err(format!("{} needs a symbol.", entry.name));
    }
    let arguments = entry.arguments;
    entry.symbol = entry.symbol.into_iter().map(|one| both_formats(one, arguments)).collect::<Result<_, _>>()?;
    Ok(entry)
}

/// The change with every symbol written in both formats, LaTeX and Typst, for whoever changes
/// the notations without the window: an assistant gives most symbols in Typst alone.
///
/// # Errors
///
/// A sentence, when one of the two cannot be written from the other.
pub fn completed(change: NotationChange) -> Result<NotationChange, String> {
    Ok(match change {
        NotationChange::Put { old, entry, was } => {
            NotationChange::Put { old, entry: Box::new(both_spellings(*entry)?), was }
        }
        NotationChange::Import { items } => {
            let mut done = Vec::new();
            for mut item in items {
                item.entry = both_spellings(item.entry)?;
                done.push(item);
            }
            NotationChange::Import { items: done }
        }
        other => other,
    })
}

/// The entries to add to a set from a LaTeX preamble, for whoever does not choose them one by one in
/// the window, and a sentence for each definition left out. An entry of the same name and another
/// meaning is left out unless `replace` is asked; one the set has already is neither.
#[must_use]
pub fn to_import(
    text: &str,
    set: Option<&decker_science::NotationSet>,
    replace: bool,
) -> (Vec<ImportItem>, Vec<String>) {
    let (mut items, mut left) = (Vec::new(), Vec::new());
    for review in reviewed(text, set) {
        let conflict = review.status == ReviewStatus::Conflict;
        match review.entry {
            _ if review.status == ReviewStatus::Same => {}
            Some(entry) if !conflict || replace => items.push(ImportItem { entry, replace: conflict }),
            _ => left.push(format!("{} was not added. {}", review.name, review.reason)),
        }
    }
    (items, left)
}

/// The definitions of a LaTeX preamble, and what accepting each would do to a set.
pub(crate) fn reviewed(text: &str, set: Option<&decker_science::NotationSet>) -> Vec<MacroReview> {
    let mut reviews: Vec<MacroReview> = Vec::new();
    for found in read_macros(text) {
        let read = MacroRead {
            name: found.name,
            parameters: found.parameters,
            latex: found.latex,
            typst: found.typst,
            problem: found.problem,
        };
        reviews.push(review_macro(&read, set));
    }
    for acronym in read_acronyms(text) {
        reviews.push(review_acronym(&acronym.name, &acronym.short, &acronym.long, set));
    }
    reviews
}

impl Host {
    /// Answers a call about the notations. Any other call is given back (`Err`), for the
    /// rest of the host to answer.
    pub(crate) fn notations_call(&self, call: Call) -> Result<Reply, Call> {
        let reply = match call {
            Call::Notations { session } if self.is_presentation_session(session) => {
                self.ask_slides(session, Box::new(|open| Reply::Notations(Box::new(open.notations()))))
            }
            Call::Notations { session } => self.question(
                session,
                Box::new(|open| {
                    Reply::Notations(Box::new(notations(
                        open.document(),
                        open.companions().notations.as_ref(),
                        Some(open.notation_library()),
                    )))
                }),
            ),
            Call::ChangeNotations { session, change } => self.change_notations(session, *change),
            Call::Values { session, file } => self.question(
                session,
                Box::new(move |open| match open.values(file.as_deref()) {
                    Ok(values) => Reply::Values(values),
                    Err(why) => Reply::Failed(why),
                }),
            ),
            Call::ChangeValues { session, file, change } => {
                let answered =
                    self.change_for(session, move |open| match open.change_values(file.as_deref(), *change) {
                        Ok(done) => (Reply::Done, Some(done)),
                        Err(why) => (Reply::Failed(why), None),
                    });
                answered.unwrap_or_else(|| crate::host::unknown(session))
            }
            Call::DrawSymbols { symbols } => Reply::Drawn(self.draw_symbols(&symbols)),
            Call::ReadPreamble { session, text } => self.read_preamble(session, text),
            other => return Err(other),
        };
        Ok(reply)
    }

    /// Draws symbols, from their Typst form, else from what their LaTeX form is in Typst.
    fn draw_symbols(&self, symbols: &[Spelled]) -> Vec<Option<String>> {
        let formulas: Vec<String> = symbols
            .iter()
            .map(|one| if one.typst.trim().is_empty() { to_typst(&one.latex).typst } else { one.typst.clone() })
            .collect();
        let formulas: Vec<&str> = formulas.iter().map(String::as_str).collect();
        decker_typeset::draw_formulas(&self.engine, &formulas)
    }

    /// Changes the notations in the session, which sends its pages again if the document
    /// changed.
    fn change_notations(&self, session: crate::SessionId, change: NotationChange) -> Reply {
        let change = match completed(change) {
            Ok(change) => change,
            Err(message) => return Reply::Failed(message),
        };
        if self.is_presentation_session(session) {
            return self.change_slides(session, move |open| {
                let before = open.revision();
                match open.change_notations(change) {
                    Ok(changed) => {
                        let is_new = changed.done.revision != before;
                        (Reply::NotationsChanged(Box::new(changed)), is_new)
                    }
                    Err(error) => (Reply::Failed(error.to_string()), false),
                }
            });
        }
        let answered = self.change_for(session, move |open| match open.change_notations(change) {
            Ok(changed) => {
                let done = changed.done.clone();
                (Reply::NotationsChanged(Box::new(changed)), Some(done))
            }
            Err(error) => (Reply::Failed(error.to_string()), None),
        });
        answered.unwrap_or_else(|| crate::host::unknown(session))
    }

    /// Reads the definitions of a LaTeX preamble and says, for each, what accepting it
    /// would do to the notations of the document.
    fn read_preamble(&self, session: crate::SessionId, text: String) -> Reply {
        if self.is_presentation_session(session) {
            let read = move |open: &mut decker_session::OpenPresentation| {
                Reply::PreambleRead(reviewed(&text, open.companions().notations.as_ref()))
            };
            return self.ask_slides(session, Box::new(read));
        }
        let asked = self.ask_for(session, move |open| reviewed(&text, open.companions().notations.as_ref()));
        match asked {
            Some(reviews) => Reply::PreambleRead(reviews),
            None => crate::host::unknown(session),
        }
    }
}

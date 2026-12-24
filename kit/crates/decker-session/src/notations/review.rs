//! The review of a LaTeX preamble: each macro and acronym it defines, against the entries the
//! document has, for the person to add, keep or replace.

use super::{EntryEdit, EntryKind, Spelled, Words};
use decker_science::notations::{NotationSet, Translated};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What the review of a definition of a LaTeX preamble found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum ReviewStatus {
    /// No entry has this name: it can be added.
    New,
    /// An entry of this name has the same symbol: there is nothing to do.
    Same,
    /// An entry of this name stands for something else: it can be kept or replaced.
    Conflict,
    /// It cannot be an entry; the reason says why.
    CannotConvert,
}

/// One definition of a LaTeX preamble, for the person to accept or not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct MacroReview {
    /// The name, without the backslash.
    pub name: String,
    /// How many arguments it takes.
    pub arguments: u8,
    /// The body as written in LaTeX.
    pub body: String,
    /// The body converted to Typst; empty when it cannot be.
    pub typst: String,
    /// What can be done with it.
    pub status: ReviewStatus,
    /// Why it conflicts or cannot be converted, as a sentence; empty otherwise.
    pub reason: String,
    /// The entry that accepting it adds or puts in place of the old one; `None` when it
    /// cannot be converted.
    pub entry: Option<EntryEdit>,
}

/// What the importer read of a macro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroRead {
    /// The name, without the backslash.
    pub name: String,
    /// How many arguments it takes.
    pub parameters: usize,
    /// The body as LaTeX.
    pub latex: String,
    /// The body as Typst math; empty when it could not be converted.
    pub typst: String,
    /// Why it cannot be converted, if it cannot.
    pub problem: Option<String>,
}

/// The review of a macro, against the entries the document has.
pub fn review_macro(found: &MacroRead, set: Option<&NotationSet>) -> MacroReview {
    let arguments = u8::try_from(found.parameters).unwrap_or(9);
    let blank = |status, reason: &str, entry| MacroReview {
        name: found.name.clone(),
        arguments,
        body: found.latex.clone(),
        typst: found.typst.clone(),
        status,
        reason: reason.to_string(),
        entry,
    };
    if let Some(problem) = &found.problem {
        return blank(ReviewStatus::CannotConvert, problem, None);
    }
    if !decker_science::notations::valid_name(&found.name) {
        let reason = "Use two letters or more and no digits: the name becomes a LaTeX command.";
        return blank(ReviewStatus::CannotConvert, reason, None);
    }
    // The preamble is in one language, whichever it is: its symbol goes in the default one.
    let language = set.map_or("en", NotationSet::default_language);
    let symbol = Spelled { language: language.to_string(), latex: found.latex.clone(), typst: found.typst.clone() };
    let entry = EntryEdit { arguments, symbol: vec![symbol], ..EntryEdit::empty(&found.name) };
    let existing = set.and_then(|set| set.notations.iter().find(|one| one.name == found.name));
    let old_symbol = existing.and_then(|old| old.symbol.resolve(language, language));
    match existing {
        Some(old)
            if old_symbol.is_some_and(|symbol| symbol.typst == found.typst && symbol.latex == found.latex)
                && old.arguments == arguments =>
        {
            blank(ReviewStatus::Same, "", Some(entry))
        }
        Some(_) => {
            let typst = old_symbol.map(|symbol| symbol.typst.as_str()).unwrap_or_default();
            let reason = format!("{} already stands for {typst}. Choose another name.", found.name);
            blank(ReviewStatus::Conflict, &reason, Some(entry))
        }
        None if set.is_some_and(|set| set.acronyms.iter().any(|one| one.name == found.name)) => {
            blank(ReviewStatus::Conflict, "An acronym already has this name.", Some(entry))
        }
        None => blank(ReviewStatus::New, "", Some(entry)),
    }
}

/// The review of an acronym of a preamble, against the entries the document has.
pub fn review_acronym(name: &str, short: &str, long: &str, set: Option<&NotationSet>) -> MacroReview {
    let blank = |status, reason: &str, entry| MacroReview {
        name: name.to_string(),
        arguments: 0,
        body: format!("{short}: {long}"),
        typst: String::new(),
        status,
        reason: reason.to_string(),
        entry,
    };
    if !decker_science::notations::valid_name(name) {
        let reason = "Use two letters or more and no digits.";
        return blank(ReviewStatus::CannotConvert, reason, None);
    }
    let language = set.map_or("en", NotationSet::default_language);
    let words = |text: &str| vec![Words { language: language.to_string(), text: text.to_string() }];
    let entry =
        EntryEdit { kind: EntryKind::Acronym, short: words(short), long: words(long), ..EntryEdit::empty(name) };
    let old = set.and_then(|set| set.acronyms.iter().find(|one| one.name == name));
    match old {
        Some(old) if said(&old.short, language) == short && said(&old.long, language) == long => {
            blank(ReviewStatus::Same, "", Some(entry))
        }
        Some(_) => {
            blank(ReviewStatus::Conflict, "An acronym with this name already stands for something else.", Some(entry))
        }
        None if set.is_some_and(|set| set.notations.iter().any(|one| one.name == name)) => {
            blank(ReviewStatus::Conflict, "A notation already has this name.", Some(entry))
        }
        None => blank(ReviewStatus::New, "", Some(entry)),
    }
}

/// The text of a translated field in the language, empty for none.
fn said(text: &Translated, language: &str) -> String {
    text.exact(language).map(|rendered| rendered.typst.clone()).unwrap_or_default()
}

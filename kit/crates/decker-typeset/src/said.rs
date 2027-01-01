//! What Typst says of a mistake, with where it is in what the person typed.
//!
//! "unexpected argument" says little of a long formula, and "expected comma" of a drawing of forty
//! lines. Typst knows the place, in the source decker wrote; here it becomes the words at fault and the
//! line of the code the person wrote.

use std::ops::Range;

use decker_doc::{BlockId, BlockKind, Document};
use decker_science::values::{uses, Values, EXERCISE_POINTS, POINTS, VALUES_FILE};

use crate::engine::Diagnostic;

/// The longest words that are quoted, in characters: more is not a place.
const QUOTED: usize = 40;

/// What a formula with `val.points` is told when no question has points.
const NO_POINTS: &str = "there are no points to add up";

/// The same for `val.exercisePoints`.
const NO_EXERCISE: &str = "this isn't in an exercise with points";

/// How the words about any other value start.
const NO_VALUE: &str = "no value is named ";

/// What is wrong when a formula uses a value the file does not have; `None` for any other mistake.
///
/// decker writes the numbers in the place of the names it knows, so a name that is left reaches Typst as it was typed.
/// Typst reads `val.D9` as the field `D9` of a variable `val`, and says "unknown variable: val": that is nothing the
/// person wrote, and it does not say which value.
pub(crate) fn missing_value(error: &Diagnostic, formula: &str, values: &Values) -> Option<String> {
    if !matches!(error.message.as_str(), "unknown variable: val" | "unknown variable: num") {
        return None;
    }
    let name = uses(formula).into_iter().map(|used| used.name).find(|name| values.get(name).is_none())?;
    Some(match name.as_str() {
        POINTS => NO_POINTS.to_string(),
        EXERCISE_POINTS => NO_EXERCISE.to_string(),
        _ => format!("no value is named {name} in {VALUES_FILE}"),
    })
}

/// Whether a sentence says that a value is missing, in the words `missing_value` finds for it.
pub fn says_missing_value(said: &str) -> bool {
    [NO_POINTS, NO_EXERCISE, NO_VALUE].iter().any(|words| said.contains(words))
}

/// What is wrong, as the box that takes the place of a block or of an element says it: a sentence, in the person's
/// language. The pages are made here and not by a window, which translates the other messages when it shows them. The
/// window says which language it shows (`Call::Speak`), and the open documents are then typeset again. It is the
/// language of the person and not of the document: the box is for who writes, and no reader sees it.
pub(crate) fn in_a_box(message: &str) -> String {
    let told = decker_words::told(message);
    let mut letters = told.chars();
    let first: String = letters.next().into_iter().flat_map(char::to_uppercase).collect();
    let stop = if told.ends_with(['.', '!', '?', '…']) { "" } else { "." };
    format!("{first}{}{stop}", letters.as_str())
}

/// What is wrong, the words at fault, and the line, for a mistake in `typed` (the formula or the code of
/// the person), which is somewhere in `source`.
///
/// `unexpected argument “z”`, or `expected comma after “4pt”, line 3`.
pub(crate) fn said_in(error: &Diagnostic, source: &str, typed: &str) -> String {
    let Some(at) = &error.source else { return error.message.clone() };
    // A mistake of the whole code, with what decker writes around it (`write/raw.rs`), has no place to say.
    let (whole, at_fault) = (typed.trim(), source.get(at.clone()).unwrap_or_default());
    if !whole.is_empty() && at_fault.len() > whole.len() && at_fault.contains(whole) {
        return error.message.clone();
    }
    match start_in(source, typed, at.start) {
        Some(start) => said_at(&error.message, typed, at.start.saturating_sub(start)..at.end.saturating_sub(start)),
        None => said_at(&error.message, source.get(at.clone()).unwrap_or_default(), 0..at.len()),
    }
}

/// The same for a mistake at a place of what was typed.
pub(crate) fn said_at(message: &str, typed: &str, at: Range<usize>) -> String {
    let mut said = String::from(message);
    let words = typed.get(at.clone()).unwrap_or_default().trim();
    let before = typed.get(..at.start).unwrap_or_default();
    let is_place = words != typed.trim() && !words.contains('\n') && words.chars().count() <= QUOTED;
    // A message that names what is wrong ("unexpected argument: z") needs no quotation.
    let is_named = message.rsplit_once(": ").is_some_and(|(_, name)| words.starts_with(name));
    if words.is_empty() {
        // Something is missing there: the word before it is the place.
        let last = before.split_whitespace().last().filter(|word| word.chars().count() <= QUOTED);
        said.extend(last.map(|word| format!(" after \u{201c}{word}\u{201d}")));
    } else if is_place && !is_named {
        said.push_str(&format!(" \u{201c}{words}\u{201d}"));
    }
    if typed.trim().contains('\n') {
        said.push_str(&format!(", line {}", before.matches('\n').count() + 1));
    }
    said
}

/// Where `typed` starts in `source`, for the one that a place of the source is in.
fn start_in(source: &str, typed: &str, at: usize) -> Option<usize> {
    let typed = typed.trim_end();
    if typed.is_empty() {
        return None;
    }
    // The last one that starts before the place: the same code can be on several slides.
    let start = source.match_indices(typed).map(|(start, _)| start).take_while(|start| *start <= at).last()?;
    (at <= start + typed.len()).then_some(start)
}

/// The Typst code of a block, as the person typed it; empty for a block that is not code.
pub(crate) fn typed_in(document: &Document, block: BlockId) -> &str {
    match document.block(block).map(|block| &block.kind) {
        Some(BlockKind::Raw(raw)) => &raw.typst,
        Some(BlockKind::Equation(equation)) => &equation.source,
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mistake at the words `at` of a source.
    fn error(message: &str, source: &str, at: &str) -> Diagnostic {
        let start = source.find(at).expect("the words are there");
        let source = Some(start..start + at.len());
        Diagnostic { message: message.into(), hints: Vec::new(), source, file: None, line: None, warning: false }
    }

    #[test]
    fn the_words_at_fault_are_quoted_and_the_line_is_that_of_the_code() {
        let formula = "$attach(x, y, z)$";
        let wrong = error("unexpected argument", formula, "z");
        assert_eq!(said_in(&wrong, formula, "attach(x, y, z)"), "unexpected argument \u{201c}z\u{201d}");
        let code = "#let a = 1\n#circle(\n  radius: 4pt fill: red)";
        let source = format!("Words.\n\n{code}\n\nMore.");
        let wrong = error("unexpected thing", &source, " fill");
        assert_eq!(said_in(&wrong, &source, code), "unexpected thing \u{201c}fill\u{201d}, line 3");
        let missing = Diagnostic {
            message: "expected comma".into(),
            source: wrong.source.map(|at| at.start..at.start),
            ..error("", "a", "a")
        };
        assert_eq!(said_in(&missing, &source, code), "expected comma after \u{201c}4pt\u{201d}, line 3");
    }

    #[test]
    fn a_value_that_is_missing_is_named_and_another_unknown_name_stays_as_it_is() {
        let values = Values::parse("[values.D1]\nvalue = 2\n").expect("values").0;
        let said = |message: &str, formula: &str| missing_value(&error(message, formula, "v"), formula, &values);
        let found = said("unknown variable: val", "v = val.D1 + val.D9").expect("a value is missing");
        assert_eq!(found, "no value is named D9 in values.toml");
        assert!(says_missing_value(&found));
        assert_eq!(in_a_box(&found), "No value is named D9 in values.toml.");
        assert!(said("unknown variable: num", "v = num.D9").is_some());
        assert_eq!(said("unknown variable: val", "v = val.points").as_deref(), Some(NO_POINTS));
        assert_eq!(said("unknown variable: speed", "v = speed + val.D9"), None, "the first mistake is another one");
    }

    #[test]
    fn what_the_message_says_already_is_not_said_again() {
        let wrong = error("unknown variable: per", "$per$", "per");
        assert_eq!(said_in(&wrong, "$per$", "per"), "unknown variable: per");
        let named = error("unexpected argument: z", "$vec(1, z: 3)$", "z: 3");
        assert_eq!(said_in(&named, "$vec(1, z: 3)$", "vec(1, z: 3)"), "unexpected argument: z");
        let elsewhere = Diagnostic { source: None, ..wrong };
        assert_eq!(said_in(&elsewhere, "$per$", "per"), "unknown variable: per");
    }
}

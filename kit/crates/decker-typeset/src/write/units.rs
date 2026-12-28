//! Units typed in a text, `W/(m² K)` or `kg m⁻³`: they stay on one line.
//!
//! Typst may end a line at any space, and after a slash. A unit is put in a box, which is never cut.

use std::ops::Range;

use decker_text::{InlineKind, Script, Text};

/// The most characters a unit has. What is longer may be cut: it could be wider than its column.
const MOST: usize = 20;

/// A character of a text, with what it says about units.
#[derive(Debug, Clone, Copy)]
struct Sign {
    /// The character.
    letter: char,
    /// Whether it is raised.
    raised: bool,
}

/// Where the units of several words are in a text, in order.
pub(super) fn units(text: &Text) -> Vec<Range<usize>> {
    // Most texts have none: they are not read letter by letter.
    let runs = || text.inlines().iter().filter_map(|inline| inline.as_run());
    let has_slash = runs().any(|run| run.text.contains("/("));
    if !has_slash && !runs().any(|run| run.style.script == Script::Superscript || run.text.contains('⁻')) {
        return Vec::new();
    }
    let mut signs: Vec<Sign> = Vec::with_capacity(text.len());
    for inline in text.inlines() {
        match &inline.kind {
            InlineKind::Run(run) => {
                let raised = run.style.script == Script::Superscript;
                signs.extend(run.text.chars().map(|letter| Sign { letter, raised }));
            }
            // A formula or a note takes one place, and is no part of a unit.
            _ => signs.push(Sign { letter: '\u{fffc}', raised: false }),
        }
    }
    let mut found: Vec<Range<usize>> = Vec::new();
    let mut at = 0;
    while at < signs.len() {
        // "(W/(m² K))": the unit starts after the bracket.
        at += usize::from(signs[at].letter == '(');
        match over_brackets(&signs, at).or_else(|| with_powers(&signs, at)) {
            Some(end) => {
                found.push(at..end);
                at = end;
            }
            // On to the next word.
            None => {
                at = signs[at..].iter().position(|sign| sign.letter == ' ').map_or(signs.len(), |next| at + next + 1)
            }
        }
    }
    found
}

/// The end of a unit such as `W/(m² K)` that starts at a place; `None` when there is none.
fn over_brackets(signs: &[Sign], from: usize) -> Option<usize> {
    let slash = from + signs[from..].iter().position(|sign| !is_of_a_unit(*sign))?;
    let is = |at: usize, letter: char| signs.get(at).is_some_and(|sign| sign.letter == letter);
    if slash == from || !is(slash, '/') || !is(slash + 1, '(') {
        return None;
    }
    let close = slash + 2 + signs[slash + 2..].iter().position(|sign| !is_of_a_unit(*sign) && sign.letter != ' ')?;
    let inside: String = signs[slash + 2..close].iter().map(|sign| sign.letter).collect();
    // Units have short names: "or the other" is not made of them.
    let is_name = |word: &str| word.chars().filter(|letter| letter.is_alphabetic()).count() <= 4;
    let is_short = close + 1 - from <= MOST && inside.split(' ').all(is_name);
    (is(close, ')') && is_short && !inside.is_empty()).then_some(close + 1)
}

/// The end of a unit such as `kg m⁻³ s⁻¹` that starts at a place: a word and those after it that have a negative
/// power.
fn with_powers(signs: &[Sign], from: usize) -> Option<usize> {
    let word = |from: usize| {
        let long = signs[from..].iter().position(|sign| !is_of_a_unit(*sign)).unwrap_or(signs.len() - from);
        (0 < long && long <= MOST / 3).then_some(from + long)
    };
    let mut end = word(from)?;
    let mut next = None;
    while signs.get(end).is_some_and(|sign| sign.letter == ' ') {
        let Some(after) = word(end + 1) else { break };
        let is_negative = |sign: &Sign| sign.letter == '⁻' || (sign.raised && "-−–".contains(sign.letter));
        if !signs[end + 1..after].iter().any(is_negative) || after - from > MOST {
            break;
        }
        end = after;
        next = Some(after);
    }
    next
}

/// Whether a character may be inside a unit, between two spaces.
fn is_of_a_unit(sign: Sign) -> bool {
    sign.letter.is_alphanumeric() || "·⋅°%⁻⁺".contains(sign.letter) || (sign.raised && "-−–+".contains(sign.letter))
}

#[cfg(test)]
mod tests {
    use decker_text::markdown::{read, Names};

    use super::*;

    #[test]
    fn units_of_several_words_are_found() {
        let found = |source: &str| -> Vec<String> {
            let text = read(source, &Names::default());
            let plain: Vec<char> = text.to_plain().chars().collect();
            units(&text).into_iter().map(|range| plain[range].iter().collect()).collect()
        };
        assert_eq!(found("A loss of 0.80 W/(m^2^ K) through (W/(m K)) it"), ["W/(m2 K)", "W/(m K)"]);
        assert_eq!(found("J/(kg K), W/(m² K)."), ["J/(kg K)", "W/(m² K)"]);
        assert_eq!(found("Of 3 kg m^-3^ s^−1^ and 5 N m⁻²"), ["kg m-3 s−1", "N m⁻²"]);
        for none in ["and/(or the other) way", "the 3^rd^ one", "yes/(no)$x$/(m K", "m^2^ and s", ""] {
            let found = found(none);
            assert!(found.iter().all(|unit| unit == "yes/(no)"), "{none}: {found:?}");
        }
    }
}

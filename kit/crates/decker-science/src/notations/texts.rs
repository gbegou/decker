//! The formulas inside the texts of a notation: its description and its units.
//!
//! These texts are Typst, as in `Work of $sigma$`. Typst reads them itself; the LaTeX and the Word
//! exports convert the formulas and the words apart, and ask this file which is which. Units are typed
//! quickly, `kg m^-3`, and printed as units: [`units_formula`] makes a formula of them.

/// A piece of a text of a notation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextPiece {
    /// Words, without the backslashes that Typst asks for before some signs.
    Words(String),
    /// A formula, without its dollar signs.
    Formula(String),
}

/// Cuts a text at its formulas. A dollar sign alone is a word.
///
/// ```
/// use decker_science::notations::{text_pieces, TextPiece};
///
/// let formula = TextPiece::Formula("sigma".into());
/// assert_eq!(text_pieces("Work of $sigma$"), [TextPiece::Words("Work of ".into()), formula]);
/// assert_eq!(text_pieces("In \\$ or $"), [TextPiece::Words("In $ or $".into())]);
/// ```
pub fn text_pieces(text: &str) -> Vec<TextPiece> {
    let mut pieces = Vec::new();
    let mut words = String::new();
    let mut rest = text;
    while let Some(sign) = rest.chars().next() {
        let after = &rest[sign.len_utf8()..];
        match (sign, after.chars().next()) {
            ('\\', Some(escaped)) if !escaped.is_alphanumeric() => {
                words.push(escaped);
                rest = &after[escaped.len_utf8()..];
            }
            ('$', _) if after.contains('$') => {
                let (formula, left) = after.split_once('$').unwrap_or((after, ""));
                if !words.is_empty() {
                    // `take` gives what the variable holds and leaves it empty.
                    pieces.push(TextPiece::Words(std::mem::take(&mut words)));
                }
                pieces.push(TextPiece::Formula(formula.trim().to_string()));
                rest = left;
            }
            _ => {
                words.push(sign);
                rest = after;
            }
        }
    }
    if !words.is_empty() {
        pieces.push(TextPiece::Words(words));
    }
    pieces
}

/// The figures and signs that are typed raised already, and what each stands for.
const RAISED: [(char, char); 12] = [
    ('⁰', '0'),
    ('¹', '1'),
    ('²', '2'),
    ('³', '3'),
    ('⁴', '4'),
    ('⁵', '5'),
    ('⁶', '6'),
    ('⁷', '7'),
    ('⁸', '8'),
    ('⁹', '9'),
    ('⁻', '-'),
    ('⁺', '+'),
];

/// Units as a Typst formula, their letters upright and their powers raised: `kg m^-3`, `m^(1/2)`,
/// `s^{-1}`, `W/(m^2 K)`. `None` for what is to print as it is typed: words ("none"), and what is already
/// more than letters (a formula, a call of Typst).
///
/// ```
/// use decker_science::notations::units_formula;
///
/// assert_eq!(units_formula("kg m^-3").as_deref(), Some(r#""kg" thin "m"^(-3)"#));
/// assert_eq!(units_formula("m^2/s").as_deref(), Some(r#""m"^(2)"/s""#));
/// assert_eq!(units_formula("m/s").as_deref(), Some(r#""m/s""#));
/// assert_eq!(units_formula("without unit"), None);
/// ```
pub fn units_formula(units: &str) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    // What is printed as it is, up to a power or a space.
    let mut letters = String::new();
    // Units have short names: a long word alone is a word of the language. A power or a quote says that it is a unit.
    let is_word = |word: &str| word.chars().filter(|sign| sign.is_alphabetic()).count() > 4;
    let mut is_unit = !units.split(|sign: char| sign.is_whitespace() || "/().·⋅*".contains(sign)).any(is_word);
    let mut signs = units.trim().chars().peekable();
    while let Some(sign) = signs.next() {
        let figure = |sign: char| RAISED.iter().find(|(raised, _)| *raised == sign).map(|(_, figure)| *figure);
        let mut power = String::new();
        match sign {
            '^' => {
                let close = match signs.peek() {
                    Some('(') => Some(')'),
                    Some('{') => Some('}'),
                    _ => None,
                };
                if let Some(close) = close {
                    signs.next();
                    power.extend(signs.by_ref().take_while(|sign| *sign != close));
                } else {
                    // `next_if` takes the next sign only when it is one of these.
                    power.extend(signs.next_if(|sign| "-−+".contains(*sign)));
                    while let Some(figure) = signs.next_if(char::is_ascii_digit) {
                        power.push(figure);
                    }
                }
            }
            _ if figure(sign).is_some() => {
                power.extend(figure(sign));
                while let Some(more) = signs.peek().copied().and_then(figure) {
                    power.push(more);
                    signs.next();
                }
            }
            // Quotes are how a formula of Typst says that letters are upright: they are here anyway.
            '"' => is_unit = true,
            _ if sign.is_alphanumeric() || "°%/().".contains(sign) => letters.push(sign),
            '·' | '⋅' | '*' | ' ' => {
                flush(&mut letters, &mut parts);
                parts.push(if sign == ' ' { " thin " } else { " dot.c " }.to_string());
            }
            _ => return None,
        }
        if matches!(sign, '^') || figure(sign).is_some() {
            let is_power = power.chars().any(|sign| sign.is_ascii_digit());
            if letters.is_empty() || !is_power || !power.chars().all(|sign| "-−+/. 0123456789".contains(sign)) {
                return None;
            }
            flush(&mut letters, &mut parts);
            if let Some(last) = parts.last_mut() {
                last.push_str(&format!("^({})", power.trim().replace('−', "-").replace('/', " slash ")));
            }
            is_unit = true;
        }
    }
    flush(&mut letters, &mut parts);
    // Nothing between a power and the letters after it: Typst would print a space there.
    (is_unit && !parts.is_empty()).then(|| parts.concat())
}

/// Ends the letters typed so far: a text of the formula.
fn flush(letters: &mut String, parts: &mut Vec<String>) {
    if !letters.is_empty() {
        parts.push(format!("\"{letters}\""));
        letters.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_are_read_however_their_powers_are_typed() {
        let read = |units: &str| units_formula(units).unwrap_or_default();
        for typed in ["m^-1", "m^(-1)", "m^{-1}", "m⁻¹", "\"m\"^(-1)"] {
            assert_eq!(read(typed), "\"m\"^(-1)", "{typed}");
        }
        assert_eq!(read("W/(m^2 K)"), "\"W/(m\"^(2) thin \"K)\"");
        assert_eq!(read("Pa*m^(1/2)"), "\"Pa\" dot.c \"m\"^(1 slash 2)");
        assert_eq!(read("\"Pa\""), "\"Pa\"");
        // Units without a power are printed as the others: in the same font, with the same spaces.
        assert_eq!(read("J/(kg K)"), "\"J/(kg\" thin \"K)\"");
        assert_eq!(read("%"), "\"%\"");
    }

    #[test]
    fn what_is_more_than_units_is_left_as_typed() {
        for typed in ["", "-", "without unit", "$m^(-1)$", "kg/m#super[3]", "^2", "m^n", "m^", "\\si{m^2}"] {
            assert_eq!(units_formula(typed), None, "{typed}");
        }
    }
}

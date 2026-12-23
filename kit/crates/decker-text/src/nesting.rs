//! How deep things may be inside one another.
//!
//! What reads brackets inside brackets calls itself for each level, and each call takes
//! some of the thread's stack. When the stack is full the whole program is ended by the
//! system: no error can be caught, and every open document goes with it. So a formula or a
//! text nested without end (a broken conversion, a file made to harm) must be noticed
//! before it is read. The limits are far above what anybody writes.

/// How many levels a formula may have: brackets in brackets, powers of powers, fractions
/// under fractions. Beyond, a formula is kept as its source and not drawn.
pub const DEEPEST_FORMULA: usize = 64;

/// How many levels a text or a document may have: a link in a note in a span, a quotation in
/// a list in a theorem. Beyond, the signs are read as the characters they are.
pub const DEEPEST_TEXT: usize = 32;

/// Whether a formula in Typst math has more levels than [`DEEPEST_FORMULA`].
///
/// ```
/// use decker_text::nesting::formula_is_too_deep;
///
/// assert!(!formula_is_too_deep("sqrt((a + b) / (c + d))^2"));
/// assert!(formula_is_too_deep(&"(".repeat(1000)));
/// assert!(formula_is_too_deep(&"x^".repeat(1000)));
/// ```
pub fn formula_is_too_deep(source: &str) -> bool {
    // For each bracket open: how many operators follow one another in it (`a^b^c` is two,
    // `a^b c^d` is one and one). Each makes a level, as a bracket does.
    let mut open: Vec<usize> = vec![0];
    let (mut depth, mut after_operator, mut after_space) = (0, false, true);
    let mut signs = source.chars();
    while let Some(sign) = signs.next() {
        match sign {
            '(' | '[' | '{' => {
                restart(&mut open, &mut depth, after_space && !after_operator);
                open.push(0);
                depth += 1;
                after_operator = false;
            }
            ')' | ']' | '}' => {
                if open.len() > 1 {
                    depth -= 1 + open.pop().unwrap_or_default();
                }
                after_operator = false;
            }
            '^' | '_' | '/' | '√' | '∛' | '∜' | '!' => {
                if let Some(chain) = open.last_mut() {
                    *chain += 1;
                    depth += 1;
                }
                // `a! b!` are two things side by side.
                after_operator = sign != '!';
            }
            _ if sign.is_whitespace() => {}
            _ => {
                // What a backslash is before is a character, and never a bracket.
                if sign == '\\' {
                    signs.next();
                }
                restart(&mut open, &mut depth, after_space && !after_operator);
                after_operator = false;
            }
        }
        after_space = sign.is_whitespace();
        if depth > DEEPEST_FORMULA {
            return true;
        }
    }
    false
}

/// How many brackets are open inside one another where a source has the most of them.
///
/// ```
/// assert_eq!(decker_text::nesting::brackets("a(b[c] {d}) (e)"), 2);
/// ```
pub fn brackets(source: &str) -> usize {
    let (mut open, mut most) = (0usize, 0);
    for sign in source.chars() {
        match sign {
            '(' | '[' | '{' => open += 1,
            ')' | ']' | '}' => open = open.saturating_sub(1),
            _ => {}
        }
        most = most.max(open);
    }
    most
}

/// Forgets the operators that followed one another, when a new thing starts beside them.
fn restart(open: &mut [usize], depth: &mut usize, starts: bool) {
    if let Some(chain) = open.last_mut().filter(|_| starts) {
        *depth -= *chain;
        *chain = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_formula_is_not_taken_for_a_deep_one() {
        let sum = "x_1^2 + (a / b)^3 - sqrt(y_2)/2 dot n! ".repeat(500);
        assert!(!formula_is_too_deep(&sum));
        assert!(!formula_is_too_deep(&"mat(1, 2; 3, 4) ".repeat(200)));
        assert!(!formula_is_too_deep(&"\\( ".repeat(200)), "escaped brackets are characters");
    }

    #[test]
    fn every_way_of_nesting_is_seen() {
        for deep in ["(", "sqrt(", "[{", "x^", "x_", "a/", "√", "a^(b_"] {
            assert!(formula_is_too_deep(&deep.repeat(DEEPEST_FORMULA + 1)), "{deep}");
        }
        assert!(formula_is_too_deep(&"!".repeat(1000)));
    }
}

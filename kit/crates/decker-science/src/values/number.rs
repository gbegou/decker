//! A number as a formula prints it: its significant figures, its decimal mark, its power of ten.

use super::For;

/// From this power of ten on, a number is written with it: 1.2 × 10⁶.
const LARGE: i32 = 6;

/// Down from this one too: 1.2 × 10⁻⁵.
const SMALL: i32 = -5;

/// The formula that prints a number, with so many significant figures or all it has.
pub(super) fn formula(number: f64, digits: Option<u8>, form: For) -> String {
    // `{:e}` gives the shortest digits that are this number and no other, "2.5e-1"; `{:.2e}` rounds.
    let written = match digits {
        Some(count) => format!("{:.*e}", usize::from(count.saturating_sub(1)), number.abs()),
        None => format!("{:e}", number.abs()),
    };
    let (mantissa, power) = written.split_once('e').unwrap_or((&written, "0"));
    let power: i32 = power.parse().unwrap_or(0);
    let figures = mantissa.replace('.', "");
    let count = i32::try_from(figures.len()).unwrap_or(i32::MAX);
    // 1234567 typed in full is printed in full.
    let in_full = digits.is_none() && count > power && power < 15;
    let sign = if number < 0.0 && figures.contains(|figure| figure != '0') { "-" } else { "" };
    if (power >= LARGE && !in_full) || power <= SMALL {
        return format!("{sign}{} times 10^({power})", marked(mantissa, form));
    }
    format!("{sign}{}", marked(&in_place(&figures, power), form))
}

/// The digits of a number with its decimal point where the power of ten puts it.
fn in_place(figures: &str, power: i32) -> String {
    let Ok(whole) = usize::try_from(power + 1) else {
        return format!("0.{}{figures}", "0".repeat(power.unsigned_abs() as usize - 1));
    };
    if whole == 0 {
        format!("0.{figures}")
    } else if whole >= figures.len() {
        format!("{figures}{}", "0".repeat(whole - figures.len()))
    } else {
        format!("{}.{}", &figures[..whole], &figures[whole..])
    }
}

/// A number with the decimal mark of the language.
fn marked(number: &str, form: For) -> String {
    let with_comma = number.replace('.', ",");
    match form {
        For::Pages { comma: true } if number.contains('.') => format!("decker.decimal(\"{with_comma}\")"),
        For::Files { comma: true } if number.contains('.') => format!("\"{with_comma}\""),
        _ => number.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_has_the_figures_asked_and_no_other() {
        let shown = |number, digits| formula(number, digits, For::Files { comma: false });
        for (number, digits, expected) in [
            (0.25, None, "0.25"),
            (0.25, Some(3), "0.250"),
            (0.1 + 0.2, Some(2), "0.30"),
            (12.0, None, "12"),
            (12.0, Some(3), "12.0"),
            (12345.0, Some(3), "12300"),
            (0.0123, Some(2), "0.012"),
            (0.00012, None, "0.00012"),
            (0.000012, None, "1.2 times 10^(-5)"),
            (1.2e6, Some(2), "1.2 times 10^(6)"),
            (1234567.0, None, "1234567"),
            (2e6, None, "2 times 10^(6)"),
            (999.6, Some(3), "1000"),
            (-3.5, None, "-3.5"),
            (0.0, None, "0"),
            (-0.0, Some(2), "0.0"),
        ] {
            assert_eq!(shown(number, digits), expected, "{number} {digits:?}");
        }
    }

    #[test]
    fn a_decimal_comma_is_written_as_the_formula_needs_it() {
        assert_eq!(formula(-0.5, None, For::Pages { comma: true }), "-decker.decimal(\"0,5\")");
        assert_eq!(formula(5.0, None, For::Pages { comma: true }), "5");
        assert_eq!(formula(1.5e9, None, For::Files { comma: true }), "\"1,5\" times 10^(9)");
    }
}

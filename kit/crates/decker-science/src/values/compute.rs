//! Values computed from the others: `compute = "pi * D1^2 / 4 * U1"`.
//!
//! This is arithmetic and nothing more: numbers, the names of values, `+ - * / ^`, brackets, `pi`, and the few
//! functions in [`FUNCTIONS`]. Units are not followed: the author says the unit of the result. Anything beyond this
//! belongs in a Python program, which writes its results in the same file.

use super::{Amount, Value, Values, Wrong};

/// A function of one number, with its name.
type Function = (&'static str, fn(f64) -> f64);

/// The functions a computation can call. Angles are in radians.
const FUNCTIONS: [Function; 6] =
    [("sqrt", f64::sqrt), ("exp", f64::exp), ("ln", f64::ln), ("sin", f64::sin), ("cos", f64::cos), ("tan", f64::tan)];

/// How many brackets and signs can be inside each other: a file from elsewhere is not to exhaust the stack.
const DEEPEST: usize = 100;

/// Why a computation has no result.
#[derive(Debug, PartialEq)]
enum Stop {
    /// It uses a value that is not computed yet.
    Later,
    /// It is wrong: a sentence without its first capital and its period.
    Wrong(String),
}

/// A computation being read, from left to right.
struct Reader<'a> {
    /// What is left to read.
    rest: &'a str,
    /// What a name is worth.
    find: &'a dyn Fn(&str) -> Result<f64, Stop>,
    /// How deep the brackets are.
    depth: usize,
}

impl Values {
    /// Works out the values that are computed, whatever their order in the file. One that cannot be is taken out, and
    /// `wrong` says why.
    pub(super) fn compute(&mut self, wrong: &mut Vec<Wrong>) {
        let mut waiting: Vec<String> =
            self.list.iter().filter(|value| value.is_computed()).map(|value| value.name.clone()).collect();
        while !waiting.is_empty() {
            let before = waiting.len();
            for name in std::mem::take(&mut waiting) {
                let Some(value) = self.get(&name) else { continue };
                match result(&value.compute, &|used| self.number(used, &name)) {
                    Ok(number) => {
                        for value in self.list.iter_mut().filter(|value| value.name == name) {
                            value.value = Amount::Number(number);
                        }
                    }
                    Err(Stop::Later) => waiting.push(name),
                    Err(Stop::Wrong(message)) => {
                        self.list.retain(|value| value.name != name);
                        wrong.push(Wrong { name, message, is_unknown_field: false });
                    }
                }
            }
            if waiting.len() == before {
                for name in waiting.drain(..) {
                    self.list.retain(|value| value.name != name);
                    let message = "it is computed from itself".to_string();
                    wrong.push(Wrong { name, message, is_unknown_field: false });
                }
            }
        }
    }

    /// The number of a value that `of` is computed from.
    fn number(&self, name: &str, of: &str) -> Result<f64, Stop> {
        match self.get(name) {
            _ if name == of => Err(Stop::Wrong("it is computed from itself".into())),
            Some(Value { value: Amount::Number(number), .. }) if !number.is_nan() => Ok(*number),
            Some(Value { value: Amount::Number(_), .. }) => Err(Stop::Later),
            Some(_) => Err(Stop::Wrong(format!("{name} is a word, not a number"))),
            None if name == "pi" => Ok(std::f64::consts::PI),
            None => Err(Stop::Wrong(format!("no value is named {name}"))),
        }
    }
}

/// The result of a computation.
fn result(text: &str, find: &dyn Fn(&str) -> Result<f64, Stop>) -> Result<f64, Stop> {
    let mut reader = Reader { rest: text, find, depth: 0 };
    let number = reader.sum()?;
    if let Some(sign) = reader.peek() {
        return Err(Stop::Wrong(format!("could not read “{sign}” in its computation")));
    }
    if number.is_finite() {
        Ok(number)
    } else {
        Err(Stop::Wrong("its computation has no result, such as a division by zero".into()))
    }
}

impl<'a> Reader<'a> {
    /// The next sign that is not a space.
    fn peek(&mut self) -> Option<char> {
        self.rest = self.rest.trim_start();
        self.rest.chars().next()
    }

    /// Reads a sign if it is the next one.
    fn takes(&mut self, sign: char) -> bool {
        let is_next = self.peek() == Some(sign);
        if is_next {
            self.rest = &self.rest[sign.len_utf8()..];
        }
        is_next
    }

    /// Terms added and subtracted.
    fn sum(&mut self) -> Result<f64, Stop> {
        let mut total = self.product()?;
        loop {
            if self.takes('+') {
                total += self.product()?;
            } else if self.takes('-') {
                total -= self.product()?;
            } else {
                return Ok(total);
            }
        }
    }

    /// Factors multiplied and divided, from left to right.
    fn product(&mut self) -> Result<f64, Stop> {
        let mut total = self.signed()?;
        loop {
            if self.takes('*') {
                total *= self.signed()?;
            } else if self.takes('/') {
                total /= self.signed()?;
            } else {
                return Ok(total);
            }
        }
    }

    /// A factor with its sign: `-2^2` is −4.
    fn signed(&mut self) -> Result<f64, Stop> {
        self.depth += 1;
        if self.depth > DEEPEST {
            return Err(Stop::Wrong("its computation has too many brackets".into()));
        }
        let number = if self.takes('-') { -self.signed()? } else { self.power()? };
        self.depth -= 1;
        Ok(number)
    }

    /// A number, raised or not: `2^3^2` is 2^9.
    fn power(&mut self) -> Result<f64, Stop> {
        let base = self.piece()?;
        if self.takes('^') {
            Ok(base.powf(self.signed()?))
        } else {
            Ok(base)
        }
    }

    /// A number, a name, a function of something, or what is between brackets.
    fn piece(&mut self) -> Result<f64, Stop> {
        if self.takes('(') {
            let number = self.sum()?;
            return if self.takes(')') { Ok(number) } else { Err(Stop::Wrong("a bracket is not closed".into())) };
        }
        match self.peek() {
            Some(sign) if sign.is_ascii_digit() || sign == '.' => self.number(),
            Some(sign) if sign.is_ascii_alphabetic() => {
                let word = self.word(|sign| sign.is_ascii_alphanumeric());
                match FUNCTIONS.iter().find(|(name, _)| *name == word) {
                    Some((_, function)) if self.peek() == Some('(') => Ok(function(self.piece()?)),
                    _ => (self.find)(word),
                }
            }
            Some(sign) => Err(Stop::Wrong(format!("could not read “{sign}” in its computation"))),
            None => Err(Stop::Wrong("its computation is not finished".into())),
        }
    }

    /// The letters that come next, as long as they are of the word.
    fn word(&mut self, is_of_it: impl Fn(char) -> bool) -> &'a str {
        let end = self.rest.find(|sign| !is_of_it(sign)).unwrap_or(self.rest.len());
        let (word, rest) = self.rest.split_at(end);
        self.rest = rest;
        word
    }

    /// A number: `0.25`, `1.5e-3`.
    fn number(&mut self) -> Result<f64, Stop> {
        let whole = self.rest;
        let digits = self.word(|sign| sign.is_ascii_digit() || sign == '.').len();
        let mut end = digits;
        if let Some(power) = self.rest.strip_prefix(['e', 'E']) {
            let sign = usize::from(power.starts_with(['+', '-']));
            let count = power[sign..].bytes().take_while(u8::is_ascii_digit).count();
            if count > 0 {
                end += 1 + sign + count;
            }
        }
        self.rest = &whole[end..];
        whole[..end].parse().map_err(|_| Stop::Wrong(format!("{} is not a number", &whole[..end])))
    }
}

/// A computation where the value `from` is named `to`.
///
/// ```
/// assert_eq!(decker_science::values::renamed_in_compute("D * D1 / sqrt(D)", "D", "d2"), "d2 * D1 / sqrt(d2)");
/// ```
#[must_use]
pub fn renamed_in_compute(compute: &str, from: &str, to: &str) -> String {
    let mut out = String::new();
    let mut rest = compute;
    while !rest.is_empty() {
        let is_word = rest.starts_with(|sign: char| sign.is_ascii_alphanumeric());
        let end = rest.find(|sign: char| sign.is_ascii_alphanumeric() != is_word).unwrap_or(rest.len());
        let (piece, after) = rest.split_at(end);
        out.push_str(if piece == from { to } else { piece });
        rest = after;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The result of a computation without values.
    fn alone(text: &str) -> Result<f64, String> {
        result(text, &|name| Values::default().number(name, "")).map_err(|stop| match stop {
            Stop::Wrong(why) => why,
            Stop::Later => "later".into(),
        })
    }

    #[test]
    fn arithmetic_is_read_as_it_is_written_by_hand() {
        for (text, wanted) in [
            ("1 + 2 * 3 - 4 / 2", 5.0),
            ("2^3^2", 512.0),
            ("-2^2 + (1 - 3)", -6.0),
            ("8 / 4 / 2", 1.0),
            ("1.5e3 * 2E-3 + .5", 3.5),
            ("sqrt(9) + ln(exp(2)) + cos(0) * 2^-1", 5.5),
        ] {
            assert!((alone(text).expect(text) - wanted).abs() < 1e-12, "{text}");
        }
        for (text, why) in [
            ("1 +", "its computation is not finished"),
            ("(1", "a bracket is not closed"),
            ("1 2", "could not read “2” in its computation"),
            ("1 / 0", "its computation has no result, such as a division by zero"),
            ("rho", "no value is named rho"),
            ("1.2.3", "1.2.3 is not a number"),
            ("2 × 3", "could not read “×” in its computation"),
        ] {
            assert_eq!(alone(text), Err(why.to_string()), "{text}");
        }
        assert!(alone(&"(".repeat(100_000)).is_err() && alone(&"-".repeat(100_000)).is_err());
    }

    #[test]
    fn values_are_computed_whatever_their_order() {
        let text =
            "[values.P]\ncompute = \"rho * g * Q * H\"\nunit = \"W\"\n[values.Q]\ncompute = \"pi * D^2 / 4 * U\"\n\
                    [values]\nD = 2\nU = 3\nH = 1\nrho = 1000\ng = 10\n";
        // TOML takes `[values]` once only, and before its tables.
        let (tables, short) = text.split_once("[values]\n").expect("both");
        let (values, wrong) = Values::parse(&format!("[values]\n{short}{tables}")).expect("TOML");
        assert_eq!(wrong, []);
        let Some(Amount::Number(power)) = values.get("P").map(|value| value.value.clone()) else { panic!("no power") };
        assert!((power - 30_000.0 * std::f64::consts::PI).abs() < 1e-6);
        assert_eq!(
            values.get("Q").map(|value| value.formula(super::super::For::Files { comma: false }, true)).as_deref(),
            Some("9.42")
        );
    }

    #[test]
    fn a_circle_and_a_word_are_said() {
        let text = "[values]\nfluid = \"water\"\n[values.a]\ncompute = \"b\"\n[values.b]\ncompute = \"a + 1\"\n\
                    [values.c]\ncompute = \"2 * fluid\"\n[values.d]\ncompute = \"d\"\n[values.e]\nvalue = 1\ncompute = \"2\"\n";
        let (values, wrong) = Values::parse(text).expect("TOML");
        assert_eq!(values.list.len(), 1);
        let said = |name: &str| wrong.iter().find(|one| one.name == name).map(|one| one.message.as_str());
        assert_eq!((said("a"), said("b")), (Some("it is computed from itself"), Some("it is computed from itself")));
        assert_eq!((said("c"), said("d")), (Some("fluid is a word, not a number"), Some("it is computed from itself")));
        assert_eq!(said("e"), Some("it has a `value` and a `compute`: keep one"));
    }
}

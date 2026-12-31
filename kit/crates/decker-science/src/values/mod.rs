//! Named values: the numbers of a document, kept beside its text in `values.toml`.
//!
//! ```toml
//! [values.D1]
//! value = 0.25
//! unit = "m"
//! digits = 3                       # significant figures; left out, the number as it is typed
//! description = "inlet diameter"   # for whoever writes; never printed
//! ```
//!
//! A formula uses a value by its name: `val.D1` prints "0.250 m", and `num.D1` the number without its unit. The
//! number is written as the language of the document has it (0,250 in French), and the unit as those of the
//! notations are ([`units_formula`]). A value can also be a word, `value = "water"`.
//!
//! A value can be worked out from others: `compute = "pi * D1^2 / 4 * U1"` (`compute.rs`).
//!
//! The same document with another file of values is another paper: an exam and its variants. Such a file has only the
//! numbers that are its own; the units, the words and what is computed are those of `values.toml`
//! ([`Values::variant`]).
//!
//! No file has the names, only the numbers: they take the place of the names as a file is written
//! ([`Values::in_formula`]), so what a paper does not print, such as an answer, is in none of its files.

mod compute;
mod number;
mod source;
mod uses;

use std::borrow::Cow;

use serde::{Deserialize, Serialize};
use toml::Table;
use ts_rs::TS;

use crate::notations::units_formula;
pub use compute::renamed_in_compute;
pub use source::{merge, renamed, with_value};
pub use uses::{rename_value_in_formula, uses, ValueUse};

/// The file of the values, beside the document.
pub const VALUES_FILE: &str = "values.toml";

/// What a value is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(untagged)]
pub enum Amount {
    /// A number.
    Number(f64),
    /// A word: the name of a fluid, a grade of steel.
    Word(String),
}

/// A value and its name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Value {
    /// Its name, letters and digits: `D1`.
    pub name: String,
    /// The number, or the word.
    pub value: Amount,
    /// Its unit, `kg m^-3`; empty for none.
    #[serde(default)]
    pub unit: String,
    /// How many significant figures are printed; `None` for the number as it is typed.
    #[serde(default)]
    pub digits: Option<u8>,
    /// What it is, for whoever writes. It is never printed.
    #[serde(default)]
    pub description: String,
    /// How it is computed from others, `pi * D1^2 / 4`; empty when it is given. `value` is then the result.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    #[ts(as = "Option<String>", optional)]
    pub compute: String,
}

/// What is wrong in a file of values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wrong {
    /// The value, as the file names it; empty for the file itself.
    pub name: String,
    /// What is wrong, in words that follow a colon.
    pub message: String,
    /// Whether it is only a field decker does not know, which changes nothing.
    pub is_unknown_field: bool,
}

/// The values of a document, in the order of the file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Values {
    /// The values.
    pub list: Vec<Value>,
    /// What is not values: what drew them (`[draw]`), or a table decker does not know.
    pub others: Table,
}

/// How the numbers are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum For {
    /// For the pages: a decimal comma is a call of the template.
    Pages {
        /// Whether one half is written 0,5.
        comma: bool,
    },
    /// For a formula that another program is given: a number with a decimal comma is in quotes.
    Files {
        /// Whether one half is written 0,5.
        comma: bool,
    },
}

/// Whether a value can have this name: a letter, then letters and digits.
///
/// ```
/// use decker_science::values::valid_name;
///
/// assert!(valid_name("D1") && valid_name("L"));
/// assert!(!valid_name("1D") && !valid_name("D_1") && !valid_name("rho-w") && !valid_name(""));
/// ```
pub fn valid_name(name: &str) -> bool {
    name.starts_with(|first: char| first.is_ascii_alphabetic()) && name.chars().all(|c| c.is_ascii_alphanumeric())
}

/// The value that has the points of an exam, added up: `$val.points$` prints them. No file needs to say it.
pub const POINTS: &str = "points";
/// The same for the exercise it is written in: `$val.exercisePoints$` is another number in each.
pub const EXERCISE_POINTS: &str = "exercisePoints";

impl Value {
    /// Whether it is worked out from others.
    pub fn is_computed(&self) -> bool {
        !self.compute.is_empty()
    }

    /// What a formula has in the place of `val.D1` or, without its unit, of `num.D1`.
    ///
    /// ```
    /// use decker_science::values::{For, Values};
    ///
    /// let (values, _) = Values::parse("[values.D1]\nvalue = 0.25\nunit = \"m\"\ndigits = 3\n")?;
    /// let shown = |form| values.list[0].formula(form, true);
    /// assert_eq!(shown(For::Files { comma: false }), r#"0.250 thin "m""#);
    /// assert_eq!(shown(For::Files { comma: true }), r#""0,250" thin "m""#);
    /// assert_eq!(values.list[0].formula(For::Files { comma: false }, false), "0.250");
    /// # Ok::<(), String>(())
    /// ```
    pub fn formula(&self, form: For, with_unit: bool) -> String {
        let number = match &self.value {
            Amount::Number(number) => {
                /// How many figures a result has when nobody says: nobody typed it, so it could have sixteen.
                const OF_A_RESULT: u8 = 3;
                number::formula(*number, self.digits.or(self.is_computed().then_some(OF_A_RESULT)), form)
            }
            Amount::Word(word) => quoted(word),
        };
        let unit = self.unit.trim();
        if unit.is_empty() || !with_unit {
            return number;
        }
        let printed = units_formula(unit).unwrap_or_else(|| quoted(unit));
        // An angle has nothing before its sign; nor has a percentage, in English.
        let (For::Pages { comma } | For::Files { comma }) = form;
        let touches = unit.starts_with(['°', '′']) && !unit.starts_with("°C") && !unit.starts_with("°F");
        if touches || (unit == "%" && !comma) {
            format!("{number}{printed}")
        } else {
            format!("{number} thin {printed}")
        }
    }
}

/// What a formula has, as words in a list.
fn plain(formula: &str) -> String {
    formula.replace(" times ", " × ").replace(" thin ", " ").replace('"', "")
}

/// Words between quotes, as a formula has them.
fn quoted(words: &str) -> String {
    format!("\"{}\"", words.replace('\\', "\\\\").replace('"', "\\\""))
}

impl Values {
    /// Reads the text of a file, with what is wrong in it: the values that can be read are there all the same.
    ///
    /// ```
    /// use decker_science::values::Values;
    ///
    /// let (values, wrong) = Values::parse("[values]\nflow = 3\n[values.D-1]\nvalue = 2\n[values.L]\nunit = \"m\"\n")?;
    /// assert_eq!(values.list.len(), 1);
    /// let said: Vec<_> = wrong.iter().map(|one| (one.name.as_str(), one.message.as_str())).collect();
    /// assert_eq!(said, [("D-1", "a name has only letters and digits, and starts with a letter"), ("L", "it has no value")]);
    /// # Ok::<(), String>(())
    /// ```
    ///
    /// # Errors
    ///
    /// A sentence, when the text is not TOML.
    pub fn parse(text: &str) -> Result<(Values, Vec<Wrong>), String> {
        let (mut values, mut wrong) = Values::given(text)?;
        values.compute(&mut wrong);
        Ok((values, wrong))
    }

    /// Reads the text of a file that has other numbers for the same names. What it does not say of a value (its unit,
    /// its figures, what it is) is as in these values, and what these compute is computed again.
    ///
    /// ```
    /// use decker_science::values::{Amount, Values};
    ///
    /// let main = "[values.D]\nvalue = 2\nunit = \"m\"\n[values.area]\ncompute = \"D^2\"\nunit = \"m^2\"\n";
    /// let (main, _) = Values::parse(main)?;
    /// let (other, wrong) = main.variant("[values]\nD = 3\n")?;
    /// assert_eq!((other.list[0].unit.as_str(), wrong.len()), ("m", 0));
    /// assert_eq!(other.get("area").map(|area| area.value.clone()), Some(Amount::Number(9.0)));
    /// # Ok::<(), String>(())
    /// ```
    ///
    /// # Errors
    ///
    /// The same as [`Values::parse`].
    pub fn variant(&self, text: &str) -> Result<(Values, Vec<Wrong>), String> {
        let (given, mut wrong) = Values::given(text)?;
        let mut values = Values { list: self.list.clone(), others: given.others };
        for value in values.list.iter_mut().filter(|value| value.is_computed()) {
            value.value = Amount::Number(f64::NAN);
        }
        for own in given.list {
            let Some(value) = values.list.iter_mut().find(|value| value.name == own.name) else {
                // Without a first file, this one is all there is.
                if self.list.is_empty() {
                    values.list.push(own);
                } else {
                    let message = format!("{VALUES_FILE} has no such value");
                    wrong.push(Wrong { name: own.name, message, is_unknown_field: false });
                }
                continue;
            };
            (value.value, value.compute) = (own.value, own.compute);
            value.digits = own.digits.or(value.digits);
            for (word, own) in [(&mut value.unit, own.unit), (&mut value.description, own.description)] {
                if !own.is_empty() {
                    *word = own;
                }
            }
        }
        values.compute(&mut wrong);
        Ok((values, wrong))
    }

    /// Reads the text of a file; what is computed is still to be (a number that is none).
    fn given(text: &str) -> Result<(Values, Vec<Wrong>), String> {
        let mut others: Table = toml::from_str(text).map_err(|error: toml::de::Error| error.message().to_string())?;
        let mut wrong = Vec::new();
        let mut list = Vec::new();
        match others.remove("values") {
            Some(toml::Value::Table(table)) => {
                for (name, entry) in table {
                    match read(&name, entry, &mut wrong) {
                        Ok(value) => list.push(value),
                        Err(message) => wrong.push(Wrong { name, message, is_unknown_field: false }),
                    }
                }
            }
            Some(_) => wrong.push(Wrong {
                name: String::new(),
                message: "`values` holds a table for each value, such as [values.D1]".into(),
                is_unknown_field: false,
            }),
            None => {}
        }
        for name in others.keys().filter(|name| *name != DRAWN) {
            wrong.push(Wrong { name: String::new(), message: name.clone(), is_unknown_field: true });
        }
        Ok((Values { list, others }, wrong))
    }

    /// These values and a number that decker works out from the document; as they are when the file has that name.
    #[must_use]
    pub fn with_number(&self, name: &str, number: f64) -> Values {
        let mut values = self.clone();
        if self.get(name).is_none() {
            values.list.push(Value {
                name: name.into(),
                value: Amount::Number(number),
                unit: String::new(),
                digits: None,
                description: String::new(),
                compute: String::new(),
            });
        }
        values
    }

    /// The value with a name.
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.list.iter().find(|value| value.name == name)
    }

    /// A formula with the numbers in the place of the names; one that uses none of the values is as it was.
    ///
    /// ```
    /// use decker_science::values::{For, Values};
    ///
    /// let (values, _) = Values::parse("[values.D1]\nvalue = 0.25\nunit = \"m\"\n[values.T]\nvalue = -3\n")?;
    /// let shown = |formula| values.in_formula(formula, For::Files { comma: false }).into_owned();
    /// assert_eq!(shown("D_1 = val.D1"), r#"D_1 = 0.25 thin "m""#);
    /// // Brackets where the number would else be taken apart: Typst prints none around a fraction.
    /// assert_eq!(shown("val.D1 / 2 + num.D1^2 + val.T^2"), r#"(0.25 thin "m") / 2 + 0.25^2 + (-3)^2"#);
    /// assert_eq!(shown("val.D2"), "val.D2", "no such value");
    /// # Ok::<(), String>(())
    /// ```
    pub fn in_formula<'a>(&self, formula: &'a str, form: For) -> Cow<'a, str> {
        let mut out = String::new();
        let mut last = 0;
        for used in uses(formula) {
            let Some(value) = self.get(&used.name) else { continue };
            let written = value.formula(form, used.has_unit);
            let (before, after) = (&formula[..used.start], &formula[used.end..]);
            out.push_str(&formula[last..used.start]);
            if used.is_joined(before, after) && !is_one_piece(&written) {
                out.push_str(&format!("({written})"));
            } else {
                out.push_str(&written);
            }
            last = used.end;
        }
        if last == 0 {
            return Cow::Borrowed(formula);
        }
        out.push_str(&formula[last..]);
        Cow::Owned(out)
    }
}

impl Values {
    /// The numbers in the place of the names of the values in a line of words, for a list of questions.
    ///
    /// ```
    /// use decker_science::values::Values;
    ///
    /// let (values, _) = Values::parse("[values.rho]\nvalue = 0.25\nunit = \"kg m^-3\"\n")?;
    /// assert_eq!(values.in_words("Take val.rho, num.rho or val.h.", true), "Take 0,25 kg m^-3, 0,25 or val.h.");
    /// # Ok::<(), String>(())
    /// ```
    pub fn in_words(&self, words: &str, comma: bool) -> String {
        let (mut out, mut last) = (String::new(), 0);
        for used in uses(words) {
            let Some(value) = self.get(&used.name) else { continue };
            out.push_str(&words[last..used.start]);
            out.push_str(&plain(&value.formula(For::Files { comma }, false)));
            let unit = value.unit.trim();
            if used.has_unit && !unit.is_empty() {
                out.push_str(if unit.starts_with('°') { "" } else { " " });
                out.push_str(unit);
            }
            last = used.end;
        }
        out + &words[last..]
    }
}

impl Values {
    /// The word a formula prints, when it is only the name of a value that is one: `val.variant`.
    pub fn word_of(&self, formula: &str) -> Option<&str> {
        let name = formula.trim().strip_prefix("val.").filter(|name| valid_name(name))?;
        match self.get(name)? {
            Value { value: Amount::Word(word), unit, .. } if unit.trim().is_empty() => Some(word),
            _ => None,
        }
    }
}

/// Whether Typst takes a formula as one piece, to raise or to divide: a number, a word, a call.
fn is_one_piece(formula: &str) -> bool {
    let is_number = formula.bytes().all(|byte| byte.is_ascii_digit() || byte == b'.');
    let is_word = formula.starts_with('"') && formula.matches('"').count() == 2 && formula.ends_with('"');
    let is_call = formula.starts_with("decker.") && formula.ends_with(')') && !formula.contains(' ');
    is_number || is_word || is_call
}

/// The table that says what drew the values: a seed, the letter of a variant.
const DRAWN: &str = "draw";

/// Reads one value.
fn read(name: &str, entry: toml::Value, wrong: &mut Vec<Wrong>) -> Result<Value, String> {
    if !valid_name(name) {
        return Err("a name has only letters and digits, and starts with a letter".into());
    }
    let mut value = Value {
        name: name.into(),
        value: Amount::Number(0.0),
        unit: String::new(),
        digits: None,
        description: String::new(),
        compute: String::new(),
    };
    let mut table = match entry {
        toml::Value::Table(table) => table,
        // `D1 = 0.25`, in short.
        amount => {
            value.value = amount_of(amount)?;
            return Ok(value);
        }
    };
    value.value = match (table.remove("value"), table.remove("compute")) {
        (Some(amount), None) => amount_of(amount)?,
        (None, Some(toml::Value::String(compute))) if !compute.trim().is_empty() => {
            value.compute = compute;
            Amount::Number(f64::NAN)
        }
        (None, Some(_)) => return Err("`compute` is a computation between quotes, such as \"2 * D1\"".into()),
        (Some(_), Some(_)) => return Err("it has a `value` and a `compute`: keep one".into()),
        (None, None) => return Err("it has no value".into()),
    };
    let mut words = |field: &str| match table.remove(field) {
        None => Ok(String::new()),
        Some(toml::Value::String(words)) => Ok(words),
        Some(_) => Err(format!("`{field}` is words between quotes")),
    };
    (value.unit, value.description) = (words("unit")?, words("description")?);
    if let Some(digits) = table.remove("digits") {
        let count =
            digits.as_integer().and_then(|count| u8::try_from(count).ok()).filter(|count| (1..=15).contains(count));
        value.digits = Some(count.ok_or("`digits` is a number of significant figures, from 1 to 15")?);
    }
    for field in table.keys() {
        wrong.push(Wrong { name: name.into(), message: field.clone(), is_unknown_field: true });
    }
    Ok(value)
}

/// Reads what a value is.
fn amount_of(value: toml::Value) -> Result<Amount, String> {
    match value {
        toml::Value::Integer(number) => Ok(Amount::Number(number as f64)),
        toml::Value::Float(number) if number.is_finite() => Ok(Amount::Number(number)),
        toml::Value::String(word) if !word.trim().is_empty() => Ok(Amount::Word(word)),
        _ => Err("its value is a number, or a word between quotes".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The values of a text that has nothing wrong.
    fn values(text: &str) -> Values {
        let (values, wrong) = Values::parse(text).expect("TOML");
        assert_eq!(wrong, []);
        values
    }

    #[test]
    fn a_unit_is_written_as_those_of_the_notations_are() {
        let shown = |unit: &str, comma: bool| {
            let values = values(&format!("[values.a]\nvalue = 1.5\nunit = \"{unit}\"\n"));
            values.list[0].formula(For::Files { comma }, true)
        };
        assert_eq!(shown("kg m^-3", false), r#"1.5 thin "kg" thin "m"^(-3)"#);
        assert_eq!(shown("°", false), r#"1.5"°""#);
        assert_eq!(shown("°C", false), r#"1.5 thin "°C""#);
        assert_eq!((shown("%", false), shown("%", true)), (r#"1.5"%""#.into(), r#""1,5" thin "%""#.into()));
        assert_eq!(shown("students", false), r#"1.5 thin "students""#);
    }

    #[test]
    fn a_word_is_a_value() {
        let values = values("[values]\nfluid = \"water\"\n");
        assert_eq!(values.list[0].formula(For::Pages { comma: true }, true), "\"water\"");
    }

    #[test]
    fn a_number_that_is_divided_or_raised_stays_whole() {
        let values = values("[values.a]\nvalue = 0.5\n[values.big]\nvalue = 2e7\nunit = \"Pa\"\n");
        let shown = |formula: &str, form| values.in_formula(formula, form).into_owned();
        assert_eq!(
            shown("1/val.a + x^(val.a)", For::Pages { comma: true }),
            "1/decker.decimal(\"0,5\") + x^(decker.decimal(\"0,5\"))"
        );
        assert_eq!(shown("p / num.big", For::Files { comma: false }), "p / (2 times 10^(7))");
        assert_eq!(
            shown("vec(num.a, val.big)", For::Files { comma: true }),
            "vec(\"0,5\", 2 times 10^(7) thin \"Pa\")"
        );
    }

    #[test]
    fn what_decker_does_not_know_is_said_and_costs_nothing() {
        let (values, wrong) =
            Values::parse("[draw]\nseed = 4\n[more]\n[values.a]\nvalue = 1\ncolour = 2\n").expect("TOML");
        assert_eq!(values.list.len(), 1);
        let said: Vec<_> = wrong.iter().map(|one| (one.name.as_str(), one.message.as_str())).collect();
        assert_eq!(said, [("a", "colour"), ("", "more")]);
        assert!(wrong.iter().all(|one| one.is_unknown_field));
        for bad in
            ["a = true", "a = \"\"", "a = nan", "[values.a]\nvalue = 1\ndigits = 0", "[values.a]\nvalue = 1\nunit = 3"]
        {
            let text = if bad.starts_with('[') { bad.to_string() } else { format!("[values]\n{bad}\n") };
            assert_eq!(Values::parse(&text).expect("TOML").1.len(), 1, "{bad}");
        }
    }
}

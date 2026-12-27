//! Values and calls: what is written where Typst expects code.
//!
//! Typst has two languages: markup, which prints, and code, which computes. This file is the
//! code side: numbers, lengths, strings, lists, calls of functions. [`Value`] knows how each is
//! written and what must be escaped in it; `content.rs` is the markup side. Each may hold the
//! other.

use typst::layout::Abs;

use super::content::{Content, Piece, Sink};
use super::escape;

/// A value in Typst code.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// `none`.
    None,
    /// `auto`.
    Auto,
    /// `true` or `false`.
    Bool(bool),
    /// A whole number.
    Int(i64),
    /// A number.
    Float(f64),
    /// A length in points: `12pt`.
    Pt(f64),
    /// A length in the size of the font: `1.5em`.
    Em(f64),
    /// A share of what is available: `60%`.
    Percent(f64),
    /// A share of what is left: `1fr`.
    Fr(f64),
    /// A string. It is written with its quotes and escaped.
    Str(String),
    /// Something that has a name: a function, a variable, a named value (`center`,
    /// `decker.figure`). A name that is not one is written as `none`.
    Name(String),
    /// A label: `<fig:tank>`. A label Typst could not read is written as `none`.
    Label(String),
    /// A list of values: `(1, 2)`.
    Array(Vec<Value>),
    /// Named values: `(top: 1pt, bottom: 2pt)`.
    Dict(Vec<(String, Value)>),
    /// A call of a function.
    Call(Call),
    /// Content: `[text]`.
    Content(Content),
}

/// A call of a function: `figure(image("tank.png"), caption: [A tank])`.
#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    /// The name of the function.
    pub function: String,
    /// What it is called with, in order.
    pub args: Vec<Arg>,
}

/// One argument of a call.
#[derive(Debug, Clone, PartialEq)]
pub struct Arg {
    /// Its name, for a named argument (`caption: …`).
    pub name: Option<String>,
    /// What is given for it.
    pub value: Value,
}

impl Call {
    /// A call of the function named, without arguments yet.
    pub fn new(function: &str) -> Call {
        Call { function: function.to_string(), args: Vec::new() }
    }

    /// Adds an argument.
    ///
    /// `impl Into<Value>` accepts anything that can be turned into a value: a number, a
    /// `&str`, a [`Content`], another [`Call`]. It gives the call back so that calls
    /// chain: `Call::new("f").arg(1).named("x", true)`.
    #[must_use]
    pub fn arg(mut self, value: impl Into<Value>) -> Call {
        self.args.push(Arg { name: None, value: value.into() });
        self
    }

    /// Adds a named argument.
    #[must_use]
    pub fn named(mut self, name: &str, value: impl Into<Value>) -> Call {
        self.args.push(Arg { name: Some(name.to_string()), value: value.into() });
        self
    }
}

impl Value {
    /// A string value.
    pub fn string(text: &str) -> Value {
        Value::Str(text.to_string())
    }

    /// A named thing.
    pub fn name(name: &str) -> Value {
        Value::Name(name.to_string())
    }

    /// A dictionary from pairs.
    ///
    /// `IntoIterator` is anything that can be gone through: an array of pairs, a `Vec`.
    pub fn dict<'a>(pairs: impl IntoIterator<Item = (&'a str, Value)>) -> Value {
        Value::Dict(pairs.into_iter().map(|(key, value)| (key.to_string(), value)).collect())
    }

    /// Shows the pieces of the contents in the value to `look` ([`Content::visit`]). A label given
    /// as a value (that of a panel of a figure) is shown as a piece.
    pub(super) fn visit(&self, look: &mut dyn FnMut(&Piece)) {
        match self {
            Value::Array(values) => values.iter().for_each(|value| value.visit(look)),
            Value::Dict(pairs) => {
                for (_, value) in pairs {
                    if matches!(value, Value::Label(_)) {
                        look(&Piece::Value(value.clone()));
                    }
                    value.visit(look);
                }
            }
            Value::Call(call) => call.args.iter().for_each(|arg| arg.value.visit(look)),
            Value::Content(content) => content.visit(look),
            _ => {}
        }
    }

    /// Writes the value as code. Texts inside it note their place with `sink`.
    pub(super) fn write(&self, out: &mut String, sink: &mut Sink) {
        match self {
            Value::None => out.push_str("none"),
            Value::Auto => out.push_str("auto"),
            Value::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
            Value::Int(value) => out.push_str(&value.to_string()),
            Value::Float(value) => number(*value, "", out),
            Value::Pt(value) => length(*value, out),
            Value::Em(value) => number(*value, "em", out),
            Value::Percent(value) => number(*value, "%", out),
            Value::Fr(value) => number(*value, "fr", out),
            Value::Str(text) => escape::string(text, out),
            Value::Name(name) if escape::is_name(name) => out.push_str(name),
            Value::Label(label) if escape::is_label(label) => {
                out.push('<');
                out.push_str(label);
                out.push('>');
            }
            // A label of other characters (the key of an entry written `doi:10.1/x`, a
            // space) cannot be written `<…>`; `label("…")` makes the same label.
            Value::Label(label) if !label.is_empty() => {
                out.push_str("label(");
                escape::string(label, out);
                out.push(')');
            }
            Value::Name(_) | Value::Label(_) => out.push_str("none"),
            Value::Array(values) => array(values, out, sink),
            Value::Dict(pairs) => dict(pairs, out, sink),
            Value::Call(call) => call.write(out, sink),
            Value::Content(content) => {
                out.push('[');
                content.write(out, sink);
                out.push(']');
            }
        }
    }
}

/// Writes a number and its unit. What is not a number (the result of a division by
/// zero) is written as zero rather than as something Typst cannot read.
fn number(value: f64, unit: &str, out: &mut String) {
    let value = if value.is_finite() { value } else { 0.0 };
    // A negative number is put in brackets: after a name, `-1` would be a subtraction.
    if value < 0.0 {
        out.push_str(&format!("({value}{unit})"));
    } else {
        out.push_str(&format!("{value}{unit}"));
    }
}

/// Writes a length in points, or in millimeters when it was given so: `210mm` rather than
/// `595.2755905511812pt`. Only when Typst reads both as one length: the unit is for whoever reads
/// the source, and nothing moves on the page.
fn length(points: f64, out: &mut String) {
    let is_long = |value: f64| (value * 1000.0).round() / 1000.0 != value;
    let millimeters = (Abs::pt(points).to_mm() * 100.0).round() / 100.0;
    // What is left between the two is the last figure of the computer's own numbers.
    let apart = (Abs::mm(millimeters) - Abs::pt(points)).to_raw().abs();
    if points.is_finite() && is_long(points) && apart < 1e-9 {
        number(millimeters, "mm", out);
    } else {
        number(points, "pt", out);
    }
}

/// Writes a list of values. A list of one takes a comma, without which the brackets
/// would only group.
fn array(values: &[Value], out: &mut String, sink: &mut Sink) {
    out.push('(');
    for (index, value) in values.iter().enumerate() {
        if index > 0 {
            out.push_str(", ");
        }
        value.write(out, sink);
    }
    if values.len() == 1 {
        out.push(',');
    }
    out.push(')');
}

/// Writes named values. The empty one is `(:)`; keys are written as strings, which
/// allows any key.
fn dict(pairs: &[(String, Value)], out: &mut String, sink: &mut Sink) {
    if pairs.is_empty() {
        out.push_str("(:)");
        return;
    }
    out.push('(');
    for (index, (key, value)) in pairs.iter().enumerate() {
        if index > 0 {
            out.push_str(", ");
        }
        escape::string(key, out);
        out.push_str(": ");
        value.write(out, sink);
    }
    out.push(')');
}

impl Call {
    /// Writes the call as code.
    pub(super) fn write(&self, out: &mut String, sink: &mut Sink) {
        if !escape::is_name(&self.function) {
            out.push_str("none");
            return;
        }
        out.push_str(&self.function);
        out.push('(');
        for (index, arg) in self.args.iter().enumerate() {
            if index > 0 {
                out.push_str(", ");
            }
            // A name that is not one would break the call: the argument is then passed
            // without its name.
            if let Some(name) = arg.name.as_deref().filter(|name| escape::is_name(name) && !name.contains('.')) {
                out.push_str(name);
                out.push_str(": ");
            }
            arg.value.write(out, sink);
        }
        out.push(')');
    }
}

// `From` is the trait behind `.into()`: these let a call be given a number, a text or a
// content where it expects a `Value`.

impl From<bool> for Value {
    fn from(value: bool) -> Value {
        Value::Bool(value)
    }
}

impl From<i64> for Value {
    fn from(value: i64) -> Value {
        Value::Int(value)
    }
}

impl From<i32> for Value {
    fn from(value: i32) -> Value {
        Value::Int(i64::from(value))
    }
}

impl From<u8> for Value {
    fn from(value: u8) -> Value {
        Value::Int(i64::from(value))
    }
}

impl From<usize> for Value {
    fn from(value: usize) -> Value {
        // A count too large for Typst's integers does not happen; `MAX` rather than a
        // wrong sign if it did.
        Value::Int(i64::try_from(value).unwrap_or(i64::MAX))
    }
}

impl From<f64> for Value {
    fn from(value: f64) -> Value {
        Value::Float(value)
    }
}

impl From<&str> for Value {
    fn from(text: &str) -> Value {
        Value::Str(text.to_string())
    }
}

impl From<String> for Value {
    fn from(text: String) -> Value {
        Value::Str(text)
    }
}

impl From<Call> for Value {
    fn from(call: Call) -> Value {
        Value::Call(call)
    }
}

impl From<Content> for Value {
    fn from(content: Content) -> Value {
        Value::Content(content)
    }
}

impl From<Vec<Value>> for Value {
    fn from(values: Vec<Value>) -> Value {
        Value::Array(values)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_length_is_written_in_the_unit_it_was_given_in_when_nothing_moves() {
        let written = |points: f64| {
            let mut out = String::new();
            Value::Pt(points).write(&mut out, &mut Sink::default());
            out
        };
        let mm = 72.0 / 25.4;
        for (points, wanted) in [
            (210.0 * mm, "210mm"),
            (297.0 * mm, "297mm"),
            (12.5 * mm, "12.5mm"),
            (-10.0 * mm, "(-10mm)"),
            (612.0, "612pt"),
            (25.2, "25.2pt"),
            // Near a millimeter, and not one.
            (28.3465, "28.3465pt"),
            (100.0 / 3.0, "33.333333333333336pt"),
        ] {
            assert_eq!(written(points), wanted);
        }
    }
}

//! What an export leaves out of a content: all that is only there for decker.
//!
//! What decker typesets says more than what is printed: labels by which a click on the page is led
//! back to the document, boxes that carry them, and every setting of a call, also those that are
//! the template's own. [`plain`] takes these out, before [`super::readable`] writes what is left.

use std::collections::BTreeSet;

use super::content::{Content, Piece};
use super::places::{self, Pieces};
use super::value::{Arg, Call, Value};

/// How the labels start that decker puts for itself: on places in a text, on empty texts, on
/// blocks, on the elements of a slide.
const OWN_LABELS: [&str; 4] = ["decker-a-", "decker-t-", "decker-b-", "decker-e-"];

/// What an argument is when it is not written: the function, the argument, and the value the
/// template gives it.
fn defaults() -> Vec<(&'static str, &'static str, Value)> {
    vec![
        ("decker.picture", "width", Value::Auto),
        ("decker.figure-block", "caption", Value::None),
        ("decker.figure-block", "width", Value::Auto),
        ("decker.figure-block", "panels", Value::Array(Vec::new())),
        ("decker.figure-block", "widths", Value::Array(Vec::new())),
        ("decker.figure-block", "wide", Value::Bool(false)),
        ("decker.figure-block", "one-column", Value::Bool(false)),
        ("decker.figure-block", "place", Value::None),
        ("decker.table-block", "widths", Value::Array(Vec::new())),
        ("decker.table-block", "header", Value::Int(0)),
        ("decker.table-block", "caption", Value::None),
        ("decker.table-block", "wide", Value::Bool(false)),
        ("decker.table-block", "one-column", Value::Bool(false)),
        ("decker.table-block", "place", Value::None),
        ("decker.table-block", "grid-lines", Value::Bool(false)),
        ("decker.table-block", "long", Value::Bool(false)),
        ("decker.code-block", "language", Value::None),
        ("decker.code-block", "caption", Value::None),
        ("decker.code-block", "captioned", Value::Bool(false)),
        ("decker.code-block", "long", Value::Bool(false)),
        ("decker.theorem-block", "name", Value::None),
        ("decker.acronym", "form", Value::Str(String::from("auto"))),
        ("slides.element", "rotation", Value::Float(0.0)),
        ("slides.paragraph", "align", Value::name("left")),
        ("slides.paragraph", "bullet", Value::None),
        ("slides.paragraph", "displayed", Value::Bool(false)),
        ("slides.text-box", "fill", Value::None),
        ("slides.text-box", "stroke", Value::None),
        ("slides.text-box", "vertical", Value::name("top")),
        ("slides.text-box", "shrink", Value::Bool(false)),
        ("slides.text-box", "past", Value::None),
        ("slides.text-box", "bold", Value::Bool(false)),
        ("slides.shape", "fill", Value::None),
        ("slides.shape", "stroke", Value::None),
        ("slides.picture", "crop", Value::None),
        ("slides.picture", "flip-x", Value::Bool(false)),
        ("slides.picture", "flip-y", Value::Bool(false)),
        ("slides.captioned", "caption", Value::None),
    ]
}

/// A content without what is only there for decker. What is left in a [`Piece::Atom`] is a
/// cross-reference or a citation, which a rule of the source puts in a box ([`super::readable`]).
/// Also gives which of its pieces are of each block or slide. With `marked`, the regions leave a
/// mark at each end ([`places::START`]).
pub(super) fn plain(content: &Content, marked: bool) -> (Content, Vec<Pieces>) {
    let mut labels = BTreeSet::new();
    content.visit(&mut |piece| {
        if let Piece::Label(label) | Piece::Value(Value::Label(label)) = piece {
            labels.insert(label.clone());
        }
    });
    let plain = Plain { labels, defaults: defaults(), marked };
    let (mut out, mut parts) = (Content::new(), Vec::new());
    for piece in &content.pieces {
        let start = out.pieces.len();
        plain.piece(piece, &mut out);
        parts.extend(places::tags(piece).map(|tags| (start..out.pieces.len(), tags)));
    }
    (out, parts)
}

/// What is known while a content is gone through.
struct Plain {
    /// The labels in the content. An entry of the bibliography of the same name cannot be cited
    /// `@name`, which would lead to what has the label.
    labels: BTreeSet<String>,
    /// The settings that go without saying.
    defaults: Vec<(&'static str, &'static str, Value)>,
    /// Whether the regions leave marks.
    marked: bool,
}

impl Plain {
    /// The content without decker's own.
    fn content(&self, content: &Content) -> Content {
        let mut out = Content::new();
        content.pieces.iter().for_each(|piece| self.piece(piece, &mut out));
        out
    }

    /// Adds a piece without decker's own to `out`.
    fn piece(&self, piece: &Piece, out: &mut Content) {
        match piece {
            Piece::Region { content, .. } if self.marked => {
                out.pieces.push(places::mark(places::START));
                out.append(self.content(content));
                out.pieces.push(places::mark(places::END));
            }
            Piece::Region { content, .. } => out.append(self.content(content)),
            Piece::Mark => {}
            Piece::Label(label) if OWN_LABELS.iter().any(|own| label.starts_with(own)) => {}
            Piece::Atom { content, origin } => {
                let inner = self.content(content);
                match self.boxed_reference(&inner) {
                    Some(call) => {
                        let mut reference = Content::new();
                        reference.value(call);
                        out.atom(reference, *origin);
                    }
                    None => out.append(inner),
                }
            }
            Piece::Value(value) => out.value(self.value(value)),
            Piece::Rule(call) => out.rule(self.call(call)),
            other => out.pieces.push(other.clone()),
        }
    }

    /// The cross-reference or the citation that is all a box holds. Entries cited together stay
    /// in their box, which keeps them on one line, one citation.
    fn boxed_reference(&self, content: &Content) -> Option<Call> {
        let [Piece::Value(Value::Call(outer))] = content.pieces.as_slice() else { return None };
        let [Arg { name: None, value: Value::Content(inner) }] = outer.args.as_slice() else { return None };
        let [Piece::Value(Value::Call(call))] = inner.pieces.as_slice() else { return None };
        let cited = match (call.function.as_str(), call.args.as_slice()) {
            ("cite", [Arg { value: Value::Label(key), .. }]) => !self.labels.contains(key),
            ("cite", [Arg { value: Value::Label(key), .. }, Arg { name: Some(name), .. }]) => {
                name == "supplement" && !self.labels.contains(key)
            }
            _ => false,
        };
        (outer.function == "box" && (cited || call.function == "ref")).then(|| call.clone())
    }

    /// A value without decker's own in it.
    fn value(&self, value: &Value) -> Value {
        match value {
            Value::Array(values) => Value::Array(values.iter().map(|value| self.value(value)).collect()),
            Value::Dict(pairs) => {
                Value::Dict(pairs.iter().map(|(name, value)| (name.clone(), self.value(value))).collect())
            }
            Value::Call(call) => Value::Call(self.call(call)),
            Value::Content(content) => Value::Content(self.content(content)),
            other => other.clone(),
        }
    }

    /// A call without the settings that go without saying.
    fn call(&self, call: &Call) -> Call {
        let said = |arg: &&Arg| {
            !self.defaults.iter().any(|(function, name, value)| {
                call.function == *function && arg.name.as_deref() == Some(name) && arg.value == *value
            })
        };
        let args = call.args.iter().filter(said);
        let mut args: Vec<Arg> =
            args.map(|arg| Arg { name: arg.name.clone(), value: self.value(&arg.value) }).collect();
        if let ("decker.table-block", Some(Arg { value: Value::Array(cells), .. })) =
            (call.function.as_str(), args.first_mut())
        {
            *cells = rows(cells);
        }
        Call { function: call.function.clone(), args }
    }
}

/// The cells of a table row by row, as the template also takes them: `([Run], [Depth])`, with
/// only a merged cell saying how many it covers.
fn rows(cells: &[Value]) -> Vec<Value> {
    let mut rows: Vec<Vec<Value>> = Vec::new();
    for cell in cells {
        let Value::Dict(pairs) = cell else { return cells.to_vec() };
        let named = |wanted: &str| pairs.iter().find(|(name, _)| name == wanted).map(|(_, value)| value);
        let (Some(Value::Int(row)), Some(body)) = (named("row"), named("body")) else { return cells.to_vec() };
        let covers = ["colspan", "rowspan"].into_iter().filter_map(|name| Some((name, named(name)?.clone())));
        let mut merged: Vec<(&str, Value)> = covers.filter(|(_, count)| *count != Value::Int(1)).collect();
        // A row whose cells are all under merged ones is there, empty.
        rows.resize(rows.len().max(usize::try_from(*row).unwrap_or(0) + 1), Vec::new());
        let Some(last) = rows.last_mut() else { continue };
        last.push(if merged.is_empty() {
            body.clone()
        } else {
            merged.push(("body", body.clone()));
            Value::dict(merged)
        });
    }
    rows.into_iter().map(Value::Array).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_left_out_is_what_the_template_says_itself() {
        for (function, name, value) in defaults() {
            let (module, function) = function.split_once('.').expect("a function of a template");
            let template = if module == "decker" { crate::template() } else { crate::slides_template() };
            let start = template.find(&format!("#let {function}(")).expect("the function is in the template");
            let head = &template[start..start + template[start..].find(") = ").expect("its head ends")];
            let mut call = Content::new();
            call.value(value);
            let written = call.render().text;
            let wanted = format!("{name}: {}", written.trim_start_matches('#').trim_end_matches(';'));
            assert!(head.contains(&wanted), "{function}: {wanted} in {head}");
        }
    }
}

//! Office Math Markup (OMML, the formulas of Word) read as Typst math: the way back of
//! [`crate::math::omml`].
//!
//! An `m:oMath` element is a row of elements, each of which has its Typst form:
//!
//! | OMML | Typst |
//! |------|-------|
//! | `m:r` (a run of characters) | the characters, letters spaced (`x y`), words quoted |
//! | `m:f` | `frac(a, b)`, `binom(n, k)` without its bar |
//! | `m:sSub`, `m:sSup`, `m:sSubSup` | `x_i`, `x^2`, `x_i^2` |
//! | `m:sPre` | `attach(x, tl: a, bl: b)` |
//! | `m:rad` | `sqrt(x)`, `root(3, x)` |
//! | `m:d` | `(a + b)`, `abs(x)`, `lr(⟨x⟩)`, `mat(…)` around a matrix, `cases(…)` |
//! | `m:nary` | `sum_(i = 1)^n i`, `integral_0^1 f` |
//! | `m:func`, `m:limLow`, `m:limUpp` | `sin x`, `lim_(x → 0) f`, `limits(x)_n` |
//! | `m:acc`, `m:bar`, `m:groupChr` | `hat(u)`, `overline(x)`, `underbrace(a + b)` |
//! | `m:m`, `m:eqArr` | a matrix, lines aligned at `&` |
//! | `m:borderBox` struck through | `cancel(x)` |
//!
//! The text of a run is its characters: Typst reads most symbols as they are (`α`, `≤`).
//! The letters of a word are spaced (`x y`, two variables, not the name `xy`) unless the
//! word is an operator (`sin`) or set upright, and then quoted (`"flow"`). A run in bold
//! (`m:sty`) or another alphabet (`m:scr`) is put inside `bold(…)`, `bb(…)` and the like.
//!
//! Reading never fails: what has no Typst form is read as its content. Whether the result
//! is valid Typst is for the caller to check (the Word importer does, with Typst's own
//! parser).
//!
//! | file | holds |
//! |------|-------|
//! | `mod.rs` | the interface (`formula`) and the walk of the elements |
//! | `structures.rs` | the elements that hold others: scripts, delimiters, matrices |
//! | `text.rs` | the characters of a run, and how pieces are joined |

mod structures;
mod text;

#[cfg(test)]
mod tests;

use decker_text::Color;
use roxmltree::Node;

pub(crate) use text::{as_argument, in_each_cell};

/// The namespace of Office Math (`m:`).
pub(crate) const MATH: &str = "http://schemas.openxmlformats.org/officeDocument/2006/math";

/// The namespace of Word's text (`w:`), whose runs a formula may hold.
pub(crate) const WORD: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

/// The Typst of a formula: an `m:oMath`, or a whole `m:oMathPara`, whose formulas are
/// written one per line.
///
/// `Node<'a, 'input>` is a node of a tree read by `roxmltree`; its two lifetimes are those
/// of the tree and of the text it was read from, which the node borrows.
#[cfg(test)]
pub(crate) fn formula(node: Node<'_, '_>) -> String {
    colored(node, &|_| None, None)
}

/// The color of the characters of a formula when all have the same, as `color` says it of a run (`m:r`).
pub(crate) fn one_color(node: Node<'_, '_>, color: &dyn Fn(Node<'_, '_>) -> Option<Color>) -> Option<Color> {
    let mut colors = node.descendants().filter(|run| is(*run, "r") && has_words(*run)).map(color);
    let first = colors.next()??;
    colors.all(|other| other == Some(first)).then_some(first)
}

/// Whether a run shows something.
fn has_words(run: Node<'_, '_>) -> bool {
    run.descendants().filter(Node::is_text).any(|text| text.text().is_some_and(|text| !text.trim().is_empty()))
}

/// `formula`, with the colors `color` says its runs have, but for those that have the color `around`.
pub(crate) fn colored(
    node: Node<'_, '_>,
    color: &dyn Fn(Node<'_, '_>) -> Option<Color>,
    around: Option<Color>,
) -> String {
    if is_too_deep(node) {
        let characters = node.descendants().filter(Node::is_text).filter_map(|text| text.text());
        return format!("\"{}\"", characters.collect::<String>().replace('\\', "\\\\").replace('"', "\\\""));
    }
    let mut reader = Reader { aligning: false, color, around };
    let written = if is(node, "oMathPara") {
        let lines: Vec<String> = node.children().filter(|child| is(*child, "oMath")).map(|n| reader.row(n)).collect();
        lines.join(" \\\n")
    } else {
        reader.row(node)
    };
    text::tidy(&written)
}

/// Whether a formula has more elements inside one another than are safe to read: its
/// characters alone are then kept. A fraction or a root takes three elements a level.
fn is_too_deep(node: Node<'_, '_>) -> bool {
    // The elements still to look at, with how deep each is.
    let mut left = vec![(node, 0)];
    while let Some((node, depth)) = left.pop() {
        if depth > 3 * decker_text::nesting::DEEPEST_FORMULA {
            return true;
        }
        left.extend(node.children().map(|child| (child, depth + 1)));
    }
    false
}

/// Whether a node is the OMML element of this name.
pub(crate) fn is(node: Node<'_, '_>, name: &str) -> bool {
    node.is_element() && node.tag_name().namespace() == Some(MATH) && node.tag_name().name() == name
}

/// The first child of a node that is the OMML element of this name.
fn child<'a, 'input>(node: Node<'a, 'input>, name: &str) -> Option<Node<'a, 'input>> {
    node.children().find(|candidate| is(*candidate, name))
}

/// The value (`m:val`) of a property inside the properties `properties`: `m:chr m:val="∑"`
/// gives `∑`. A property given without a value gives an empty text; one not given, `None`.
fn value<'a>(properties: Option<Node<'a, '_>>, name: &str) -> Option<&'a str> {
    let property = child(properties?, name)?;
    // The attribute is `m:val`; some writers leave out its namespace.
    Some(property.attributes().find(|attribute| attribute.name() == "val").map_or("", |attribute| attribute.value()))
}

/// Whether a property that switches something on is on: given, and not `0`, `off` or
/// `false`.
fn switched(properties: Option<Node<'_, '_>>, name: &str) -> bool {
    value(properties, name).is_some_and(|value| !matches!(value, "0" | "off" | "false"))
}

/// Reads the elements of a formula, keeping what the elements around change.
struct Reader<'c> {
    /// Inside lines aligned one under the other (`m:eqArr`): a `&` is an alignment point,
    /// not a character.
    aligning: bool,
    /// The color of a run, when it has one.
    color: &'c dyn Fn(Node<'_, '_>) -> Option<Color>,
    /// The color of what is around the element being read.
    around: Option<Color>,
}

impl Reader<'_> {
    /// The elements under a node, in a row.
    fn row(&mut self, node: Node<'_, '_>) -> String {
        let elements: Vec<Node> = node.children().filter(Node::is_element).collect();
        let mut out = String::new();
        let mut left = elements.as_slice();
        while let [first, ..] = left {
            let color = one_color(*first, self.color).filter(|_| self.around.is_none());
            // Those of the same color go together.
            let same = |other: &&Node| color.is_some() && one_color(**other, self.color) == color;
            let count = left.iter().take_while(same).count().max(1);
            let (now, after) = left.split_at(count);
            left = after;
            let before = self.around;
            self.around = color.or(before);
            let mut written = String::new();
            for element in now {
                let piece = self.element(*element);
                text::join(&mut written, &piece);
            }
            self.around = before;
            if let Some(color) = color {
                written = super::looks::painted(&written, color);
            }
            text::join(&mut out, &written);
        }
        out
    }

    /// An argument (`m:e`, `m:num`, `m:sub`…) as one piece of Typst; empty when it is
    /// not there.
    fn argument(&mut self, node: Option<Node<'_, '_>>) -> String {
        node.map(|node| self.row(node)).unwrap_or_default().trim().to_string()
    }

    /// One element.
    fn element(&mut self, node: Node<'_, '_>) -> String {
        if node.tag_name().namespace() == Some(WORD) {
            return word_run(node);
        }
        if node.tag_name().namespace() != Some(MATH) {
            return String::new();
        }
        match node.tag_name().name() {
            "r" => self.run(node),
            "f" => self.fraction(node),
            "sSup" | "sSub" | "sSubSup" => self.scripts(node),
            "sPre" => self.prescripts(node),
            "rad" => self.radical(node),
            "d" => self.delimited(node),
            "nary" => self.nary(node),
            "acc" => self.accent(node),
            "bar" => {
                let body = text::or_empty(&self.argument(child(node, "e")));
                match value(child(node, "barPr"), "pos") {
                    Some("top") => format!("overline({body})"),
                    _ => format!("underline({body})"),
                }
            }
            "groupChr" => self.group_character(node, None),
            "limLow" | "limUpp" => self.limits(node),
            "func" => {
                let name = self.argument(child(node, "fName"));
                let operand = self.argument(child(node, "e"));
                if operand.is_empty() {
                    name
                } else {
                    format!("{name} {operand}")
                }
            }
            "m" => self.aligned(node).unwrap_or_else(|| format!("mat(delim: #none, {})", self.matrix(node))),
            "eqArr" => self.lines(node),
            "borderBox" => self.border_box(node),
            "box" | "phant" | "e" | "oMath" => self.row(child(node, "e").unwrap_or(node)),
            // The properties of an element are read by the element itself.
            name if name.ends_with("Pr") => String::new(),
            _ => self.row(node),
        }
    }

    /// Lines one under the other (`m:eqArr`), aligned at their `&`.
    fn lines(&mut self, node: Node<'_, '_>) -> String {
        // `std::mem::replace` puts the new value in and gives back the old one, to put
        // back after.
        let before = std::mem::replace(&mut self.aligning, true);
        let rows: Vec<String> =
            node.children().filter(|line| is(*line, "e")).map(|line| self.row(line).trim().to_string()).collect();
        self.aligning = before;
        rows.join(" \\\n")
    }

    /// A box: struck through from corner to corner, it is `cancel`; otherwise its content.
    fn border_box(&mut self, node: Node<'_, '_>) -> String {
        let body = self.argument(child(node, "e"));
        if switched(child(node, "borderBoxPr"), "strikeBLTR") {
            format!("cancel({})", text::or_empty(&body))
        } else {
            body
        }
    }
}

/// A run of Word's text inside a formula (not a math run): its words, quoted.
fn word_run(node: Node<'_, '_>) -> String {
    if node.tag_name().name() != "r" {
        return String::new();
    }
    let words: String = node
        .descendants()
        .filter(|text| text.is_element() && text.tag_name().namespace() == Some(WORD) && text.tag_name().name() == "t")
        .filter_map(|text| text.text())
        .collect();
    if words.trim().is_empty() {
        String::new()
    } else {
        format!("\"{}\"", text::quote(&words))
    }
}

//! The walk through a list of nodes: text, groups, scripts, the infix fractions
//! (`{a \over b}`), and the pairs `\left…\right`. The commands are in `commands.rs`, the
//! environments in `environments.rs`.
//!
//! The tree of decker-tex keeps a script apart from its base: `x^2` is the text `x`
//! followed by a superscript node holding `2`. So the walk builds a list of
//! [`Item`]s, and a script is attached to the last item built.

use std::collections::BTreeSet;
use std::rc::Rc;

use decker_tex::{Command, Node, NodeKind, Span};
use decker_text::nesting::DEEPEST_FORMULA;

use super::items::{argument, is_operand, is_single, join, quoted, Item, Kind};
use super::symbols::{delimiter_character, delimiter_command, symbol};
use super::{Problem, APPROXIMATED};

/// What the conversion of one formula keeps as it goes.
#[derive(Debug, Default)]
pub(super) struct Converter {
    /// What could not be converted exactly.
    pub(super) problems: Vec<Problem>,
    /// The keys of the `\label`s met, taken out of the formula.
    pub(super) labels: Vec<String>,
    /// The text of the `\tag` met, if any.
    pub(super) tag: Option<String>,
    /// Whether the line being converted holds `\nonumber` or `\notag`.
    pub(super) unnumbered: bool,
    /// The commands that are notations of the document: written by their name.
    pub(super) notations: Rc<BTreeSet<String>>,
}

/// The commands that put two halves of a group over each other, as `{a \over b}`, and
/// the Typst function they become.
const INFIX: &[(&str, &str)] = &[("over", "frac"), ("choose", "binom"), ("atop", "binom"), ("above", "frac")];

impl Converter {
    /// The Typst of a list of nodes.
    pub(super) fn convert(&mut self, nodes: &[Node]) -> String {
        let items = self.items(nodes);
        join(&items)
    }

    /// The items of a list of nodes.
    pub(super) fn items(&mut self, nodes: &[Node]) -> Vec<Item> {
        // `{a \over b}`: the group's two halves are the fraction's.
        let infix = nodes.iter().enumerate().find_map(|(index, node)| {
            let command = node.as_command()?;
            INFIX.iter().find(|(name, _)| *name == command.name).map(|(_, function)| (index, *function))
        });
        if let Some((index, function)) = infix {
            let (upper, lower) = (self.convert(&nodes[..index]), self.convert(&nodes[index + 1..]));
            let item = match function {
                "frac" => fraction(&upper, &lower),
                _ => Item::atom(format!("binom({}, {})", argument(&upper), argument(&lower))),
            };
            return vec![item];
        }
        let mut items = Vec::new();
        let mut index = 0;
        while index < nodes.len() {
            index = self.node(nodes, index, &mut items);
            differential(&mut items);
        }
        items
    }

    /// Converts the node at `index`, perhaps with some of those after it, and gives the
    /// index of the next node to convert.
    fn node(&mut self, nodes: &[Node], index: usize, items: &mut Vec<Item>) -> usize {
        let node = &nodes[index];
        match &node.kind {
            NodeKind::Text(text) => text_items(text, items),
            NodeKind::Group(inner) => self.group(inner, is_script(nodes.get(index + 1)), items),
            NodeKind::Command(_) => return self.command(nodes, index, items),
            NodeKind::Environment(environment) => {
                let item = self.environment(environment, node.span);
                items.push(item);
            }
            // A formula inside a formula (`$` in `\text{…}` read as math) is part of it.
            NodeKind::Math(math) => items.extend(self.items(&math.body)),
            NodeKind::ParagraphBreak => {}
            NodeKind::AlignmentTab => items.push(Item::atom("&")),
            NodeKind::Superscript(script) => self.script('^', script, items),
            NodeKind::Subscript(script) => self.script('_', script, items),
            NodeKind::Verbatim(text) => items.push(Item::atom(quoted(text))),
        }
        index + 1
    }

    /// A group in braces, which LaTeX does not show. Its items join the list, but when a
    /// script follows, they are one item, which the script follows as a whole.
    fn group(&mut self, nodes: &[Node], scripted: bool, items: &mut Vec<Item>) {
        let mut inner = self.items(nodes);
        if !scripted {
            items.extend(inner);
        } else if inner.len() == 1 {
            items.append(&mut inner);
        } else {
            // An empty group (`{}^{14}C`) is an empty item: the script hangs on nothing.
            items.push(Item::atom(join(&inner)));
        }
    }

    /// A script, attached to the last item.
    fn script(&mut self, sign: char, nodes: &[Node], items: &mut Vec<Item>) {
        let text = self.convert(nodes);
        if text.is_empty() {
            // `x^{}` raises nothing.
            return;
        }
        let script = if is_single(&text) { text } else { format!("({})", argument(&text)) };
        if items.last().is_none_or(|item| item.kind == Kind::LineBreak) {
            items.push(Item::atom(""));
        }
        if let Some(last) = items.last_mut() {
            last.attach(&format!("{sign}{script}"));
        }
    }

    /// `\left(` and what follows up to its `\right)`, as `lr(…)`. A `\left` without its
    /// `\right` is its delimiter alone.
    pub(super) fn left_right(&mut self, nodes: &[Node], index: usize, items: &mut Vec<Item>) -> usize {
        let mut depth = 0usize;
        let mut close = None;
        for (at, node) in nodes.iter().enumerate().skip(index + 1) {
            if node.is_command("left") {
                depth += 1;
                if depth > DEEPEST_FORMULA {
                    // Nested without end: this one is read as its delimiter alone.
                    break;
                }
            } else if node.is_command("right") {
                if depth == 0 {
                    close = Some(at);
                    break;
                }
                depth -= 1;
            }
        }
        let left = nodes[index].as_command();
        let Some((close, left)) = close.zip(left) else {
            self.delimiter(&nodes[index], items);
            return index + 1;
        };
        let right = nodes[close].as_command();
        let open = left.mandatory(0).and_then(|delimiter| self.delimiter_of(delimiter, nodes[index].span));
        let shut = right
            .and_then(|right| right.mandatory(0))
            .and_then(|delimiter| self.delimiter_of(delimiter, nodes[close].span));
        let body = self.convert(&nodes[index + 1..close]);
        items.push(Item::atom(lr(open.unwrap_or(""), &body, shut.unwrap_or(""))));
        close + 1
    }

    /// A delimiter given to `\big`, `\right` or `\left` alone: written as itself, with
    /// the spaces of a bracket.
    pub(super) fn delimiter(&mut self, node: &Node, items: &mut Vec<Item>) {
        let Some(command) = node.as_command() else { return };
        let Some(nodes) = command.mandatory(0) else { return };
        let Some(typst) = self.delimiter_of(nodes, node.span) else { return };
        let kind = match typst {
            "(" | "[" | "{" => Kind::Opening,
            ")" | "]" | "}" => Kind::Closing,
            _ => Kind::Atom,
        };
        items.push(Item::new(typst, kind));
    }

    /// The Typst of the delimiter an argument holds (`(`, `\langle`, `.`), or `None`,
    /// reported, when it holds none.
    pub(super) fn delimiter_of(&mut self, nodes: &[Node], span: Span) -> Option<&'static str> {
        let found = match nodes {
            [node] => match &node.kind {
                NodeKind::Text(text) => {
                    let mut characters = text.chars();
                    characters.next().filter(|_| characters.next().is_none()).and_then(delimiter_character)
                }
                NodeKind::Command(command) => delimiter_command(&command.name).or_else(|| symbol(&command.name)),
                _ => None,
            },
            _ => None,
        };
        if found.is_none() {
            let message = "A delimiter that LaTeX cannot scale was left out.";
            self.problems.push(Problem::new(APPROXIMATED, None, message, span));
        }
        found
    }

    /// `\limits` or `\nolimits` after an operator: the operator in `limits(…)` or
    /// `scripts(…)`, which place its scripts.
    pub(super) fn limits(&mut self, command: &Command, items: &mut [Item]) {
        let function = if command.name == "limits" { "limits" } else { "scripts" };
        if let Some(last) = items.last_mut().filter(|item| item.kind == Kind::Atom && !item.text.is_empty()) {
            last.text = format!("{function}({})", argument(&last.text));
            last.base = None;
        }
    }
}

/// Whether a node is a script, which applies to what is before it.
fn is_script(node: Option<&Node>) -> bool {
    node.is_some_and(|node| matches!(node.kind, NodeKind::Superscript(_) | NodeKind::Subscript(_)))
}

/// `\,\mathrm{d}` at the end of the items, as the `dif` of Typst: a thin space and an upright
/// d, which is how the `d` of an integral is typed in LaTeX and how decker writes `dif` there.
fn differential(items: &mut Vec<Item>) {
    let name = match items.as_slice() {
        [.., thin, letter] if thin.text == "thin" && letter.text == "upright(d)" => "dif",
        [.., thin, letter] if thin.text == "thin" && letter.text == "upright(D)" => "Dif",
        _ => return,
    };
    items.pop();
    if let Some(last) = items.last_mut() {
        *last = Item::atom(name);
    }
}

/// `lr(…)` around a body. The brackets are written as themselves when Typst can pair
/// them; otherwise (an empty side, `\left]`), by name, so that Typst pairs nothing.
pub(super) fn lr(open: &str, body: &str, close: &str) -> String {
    let pairs = [("(", ")"), ("[", "]"), ("{", "}"), ("|", "|"), ("||", "||")].contains(&(open, close));
    let (open, close) = if pairs { (open, close) } else { (by_name(open), by_name(close)) };
    let before = if open.ends_with(|c: char| c.is_ascii_alphabetic()) { " " } else { "" };
    let after = if close.starts_with(|c: char| c.is_ascii_alphabetic()) { " " } else { "" };
    // The brackets go through `argument` with the body, so that a comma between them
    // is seen inside them.
    let inside = format!("{open}{before}{body}{after}{close}");
    format!("lr({})", argument(inside.trim()))
}

/// A bracket by its name: `paren.l` for `(`.
fn by_name(delimiter: &str) -> &str {
    match delimiter {
        "(" => "paren.l",
        ")" => "paren.r",
        "[" => "bracket.l",
        "]" => "bracket.r",
        "{" => "brace.l",
        "}" => "brace.r",
        "|" => "bar.v",
        "||" => "bar.v.double",
        other => other,
    }
}

/// `a/b`, which takes scripts as `frac(a, b)`. A numerator or a denominator of more than
/// one unit is put in parentheses, which Typst drops.
pub(super) fn fraction(upper: &str, lower: &str) -> Item {
    let operand = |text: &str| if is_operand(text) { text.to_string() } else { format!("({})", argument(text)) };
    let mut item = Item::atom(format!("{}/{}", operand(upper), operand(lower)));
    item.base = Some(format!("frac({}, {})", argument(upper), argument(lower)));
    item
}

/// The items of a text of a formula: numbers whole, letters one by one (`ab` is the
/// letters `a b` in Typst, not a name), the signs that need it escaped.
fn text_items(text: &str, items: &mut Vec<Item>) {
    let characters: Vec<char> = text.chars().collect();
    let mut index = 0;
    while index < characters.len() {
        let c = characters[index];
        if c.is_ascii_digit() {
            let mut end = index + 1;
            while end < characters.len()
                && (characters[end].is_ascii_digit()
                    || (characters[end] == '.' && characters.get(end + 1).is_some_and(char::is_ascii_digit)))
            {
                end += 1;
            }
            items.push(Item::atom(characters[index..end].iter().collect::<String>()));
            index = end;
            continue;
        }
        index += 1;
        match c {
            '\'' => match items.last_mut() {
                Some(last) if last.kind != Kind::LineBreak => last.text.push('\''),
                _ => items.push(Item::atom("prime")),
            },
            c if c.is_whitespace() && c != '\u{a0}' => {}
            // `||x||` is how many write a norm.
            '|' if characters.get(index) == Some(&'|') => {
                items.push(Item::atom("||"));
                index += 1;
            }
            c => items.push(character(c)),
        }
    }
}

/// The item of one character of a formula's text, but a digit or a prime.
fn character(c: char) -> Item {
    match c {
        '(' | '[' => Item::new(c.to_string(), Kind::Opening),
        ')' | ']' => Item::new(c.to_string(), Kind::Closing),
        ',' | ';' | '!' => Item::new(c.to_string(), Kind::Punctuation),
        '.' => Item::new(".", Kind::Period),
        '/' => Item::atom("slash"),
        '\u{a0}' => Item::atom("space.nobreak"),
        '"' | '#' | '$' | '@' | '`' | '\\' | '_' | '^' | '&' | '{' | '}' => Item::atom(format!("\\{c}")),
        c => Item::atom(c.to_string()),
    }
}

/// The item of a command that stands for a symbol, a delimiter or a space; `None` when
/// it is none of them.
pub(super) fn symbol_item(name: &str) -> Option<Item> {
    if let Some(typst) = delimiter_command(name) {
        let kind = match typst {
            "{" | "[" => Kind::Opening,
            "}" | "]" => Kind::Closing,
            _ => Kind::Atom,
        };
        return Some(Item::new(typst, kind));
    }
    symbol(name).map(Item::atom)
}

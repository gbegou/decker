//! The commands of a formula: those that mark the formula (`\label`, `\tag`), those left
//! out (`\displaystyle`), symbols and spaces, fractions, roots, operators, arrows and
//! braces, and the fallback for a command nobody knows. The styles of letters, the
//! texts and the accents are in `styles.rs`.

use decker_tex::{Command, Node, NodeKind};

use super::items::{argument, is_single, quoted, Item, Kind};
use super::sequence::{fraction, symbol_item, Converter};
use super::symbols::{symbol, OPERATORS, SPACES};
use super::{Problem, APPROXIMATED, REFERENCE, UNKNOWN_COMMAND};
use crate::math::symbols::resolve;

/// The commands that change nothing Typst shows, or nothing it can show, and are left
/// out with their arguments: sizes, styles of display, breaks, colors, struts.
const DROPPED: &[&str] = &[
    "displaystyle",
    "textstyle",
    "scriptstyle",
    "scriptscriptstyle",
    "tiny",
    "scriptsize",
    "footnotesize",
    "small",
    "normalsize",
    "large",
    "Large",
    "LARGE",
    "huge",
    "Huge",
    "allowbreak",
    "nobreak",
    "displaybreak",
    "hline",
    "cline",
    "protect",
    "relax",
    "qedhere",
    "mathstrut",
    "strut",
    "hspace",
    "vspace",
    "color",
    "boldmath",
    "unboldmath",
    "xspace",
    "nonumber",
    "notag",
];

/// The commands that give a symbol its class (its spacing), and the class in Typst.
const CLASSES: &[(&str, &str)] = &[
    ("mathrel", "relation"),
    ("mathbin", "binary"),
    ("mathord", "normal"),
    ("mathopen", "opening"),
    ("mathclose", "closing"),
    ("mathpunct", "punctuation"),
];

/// The commands whose argument is shown as it is: they only place it or protect it.
const TRANSPARENT: &[&str] =
    &["ensuremath", "mathinner", "mathllap", "mathrlap", "mathclap", "smash", "textcolor", "multicolumn"];

impl Converter {
    /// Converts the command at `index`, perhaps with some of the nodes after it, and
    /// gives the index of the next node to convert.
    pub(super) fn command(&mut self, nodes: &[Node], index: usize, items: &mut Vec<Item>) -> usize {
        let node = &nodes[index];
        let Some(command) = node.as_command() else { return index + 1 };
        if self.notations.contains(&command.name) {
            let arguments: Vec<&[Node]> =
                command.arguments.iter().map(|argument| argument.value.as_deref().unwrap_or_default()).collect();
            let named = if arguments.is_empty() {
                Item::atom(command.name.clone())
            } else {
                self.call(&command.name, &arguments)
            };
            items.push(named);
            return index + 1;
        }
        match command.name.as_str() {
            "left" => return self.left_right(nodes, index, items),
            "overbrace" | "underbrace" => return self.brace(nodes, index, items),
            name if Self::is_switch(name) => {
                let rest = self.switch(name, &nodes[index + 1..]);
                items.extend(rest);
                return nodes.len();
            }
            "limits" | "nolimits" => self.limits(command, items),
            _ => {
                if let Some(next) = self.package(nodes, index, items) {
                    return next;
                }
                let handled = self.mark(command)
                    || self.plain(command, items)
                    || self.structure(node, command, items)
                    || self.style(command, items);
                if !handled {
                    return self.unknown(nodes, index, items);
                }
            }
        }
        index + 1
    }

    /// The commands that mark the formula rather than show something: `\label`,
    /// `\tag`, `\nonumber`, and those left out. Gives whether the command was one.
    fn mark(&mut self, command: &Command) -> bool {
        match command.name.as_str() {
            "label" => self.labels.extend(command.mandatory(0).map(|key| written_name(key).trim().to_string())),
            "tag" => self.tag = command.mandatory_text(0),
            "nonumber" | "notag" => self.unnumbered = true,
            name => return DROPPED.contains(&name),
        }
        true
    }

    /// The commands that are one item: a space, a symbol, a delimiter, an operator, a
    /// line break. Gives whether the command was one.
    fn plain(&mut self, command: &Command, items: &mut Vec<Item>) -> bool {
        let name = command.name.as_str();
        if let Some((_, space)) = SPACES.iter().find(|(command, _)| *command == name) {
            items.push(Item::atom(*space));
        } else if let Some(item) = symbol_item(name) {
            items.push(item);
        } else if OPERATORS.contains(&name) {
            items.push(Item::atom(name));
        } else if matches!(name, "bmod" | "mod") {
            items.push(Item::atom("mod"));
        } else if matches!(name, "\\" | "cr" | "crcr" | "newline" | "tabularnewline") {
            items.push(Item::new("\\", Kind::LineBreak));
        } else {
            return false;
        }
        true
    }

    /// The commands that build something from their arguments. Gives whether the
    /// command was one.
    fn structure(&mut self, node: &Node, command: &Command, items: &mut Vec<Item>) -> bool {
        let argument_of = |index| command.mandatory(index).unwrap_or(&[]);
        let item = match command.name.as_str() {
            "frac" | "dfrac" | "tfrac" | "cfrac" => {
                let (upper, lower) = (self.convert(argument_of(0)), self.convert(argument_of(1)));
                fraction(&upper, &lower)
            }
            "binom" | "dbinom" | "tbinom" => self.call("binom", &[argument_of(0), argument_of(1)]),
            "sqrt" => match command.optional(0) {
                Some(index) => self.call("root", &[index, argument_of(0)]),
                None => self.call("sqrt", &[argument_of(0)]),
            },
            "pmod" | "pod" => Item::atom(format!("(mod {})", argument(&self.convert(argument_of(0))))),
            "operatorname" => self.operator(argument_of(0), command.star),
            "mathop" => self.operator(argument_of(0), false),
            "overline" | "underline" | "cancel" => self.call(&command.name, &[argument_of(0)]),
            "bcancel" => Item::atom(format!("cancel({}, inverted: #true)", argument(&self.convert(argument_of(0))))),
            "xcancel" => Item::atom(format!("cancel({}, cross: #true)", argument(&self.convert(argument_of(0))))),
            "overset" | "stackrel" => self.stacked(argument_of(1), '^', argument_of(0)),
            "underset" => self.stacked(argument_of(1), '_', argument_of(0)),
            "xrightarrow" | "xleftarrow" => self.extensible(command),
            "not" => self.negated(argument_of(0)),
            "substack" => {
                let lines = self.convert(argument_of(0)).replace("\\\n", "\\ ");
                Item::atom(lines)
            }
            name => return self.delimiting(node, name, items) || self.other(node, command, items),
        };
        items.push(item);
        true
    }

    /// `\right`, `\middle` and the sized delimiters (`\big(`). Gives whether the
    /// command was one.
    fn delimiting(&mut self, node: &Node, name: &str, items: &mut Vec<Item>) -> bool {
        let sized = ["big", "Big", "bigg", "Bigg"]
            .iter()
            .any(|size| name.strip_prefix(size).is_some_and(|rest| matches!(rest, "" | "l" | "r" | "m")));
        if name == "middle" {
            let command = node.as_command();
            let delimiter = command.and_then(|command| command.mandatory(0));
            if let Some(typst) = delimiter.and_then(|nodes| self.delimiter_of(nodes, node.span)) {
                items.push(Item::atom(format!("mid({typst})")));
            }
        } else if sized || name == "right" {
            // Typst sizes delimiters to their content: the size asked is not kept.
            self.delimiter(node, items);
        } else {
            return false;
        }
        true
    }

    /// The commands of the classes, those shown as they are, and those that cannot be
    /// said in Typst math (`\boxed`, `\phantom`, `\ref`). Gives whether the command was
    /// one.
    fn other(&mut self, node: &Node, command: &Command, items: &mut Vec<Item>) -> bool {
        let name = command.name.as_str();
        let first = command.mandatory(if name == "textcolor" || name == "multicolumn" { 1 } else { 0 });
        let first = if name == "multicolumn" { command.mandatory(2) } else { first };
        if let Some((_, class)) = CLASSES.iter().find(|(command, _)| *command == name) {
            let body = self.convert(first.unwrap_or(&[]));
            items.push(Item::atom(format!("class(\"{class}\", {})", argument(&body))));
        } else if TRANSPARENT.contains(&name) {
            items.extend(self.items(first.unwrap_or(&[])));
        } else if name == "boxed" {
            items.extend(self.items(first.unwrap_or(&[])));
            self.approximated(node, "`\\boxed` has no Typst form: its content is shown without a frame.");
        } else if matches!(name, "phantom" | "hphantom" | "vphantom") {
            self.approximated(node, "`\\phantom` has no Typst form: its space was left out.");
        } else if matches!(name, "ref" | "eqref" | "autoref" | "cref" | "Cref" | "pageref") {
            let key = command.mandatory_text(0).unwrap_or_default();
            items.push(Item::atom(quoted(&key)));
            let message = format!("A cross-reference in a formula is written as its label, `{key}`.");
            self.problems.push(Problem::new(REFERENCE, Some(name), message, node.span));
        } else if name == "intertext" {
            items.push(Item::atom(quoted(&command.mandatory_text(0).unwrap_or_default())));
        } else {
            return false;
        }
        true
    }

    /// Reports a command that is converted only roughly.
    pub(super) fn approximated(&mut self, node: &Node, message: &str) {
        let name = node.as_command().map(|command| command.name.as_str());
        self.problems.push(Problem::new(APPROXIMATED, name, message, node.span));
    }

    /// A call of a Typst function on converted arguments: `binom(n, k)`. An empty
    /// argument is an empty text, since Typst would count no argument at all.
    pub(super) fn call(&mut self, function: &str, arguments: &[&[Node]]) -> Item {
        let mut written = Vec::new();
        for nodes in arguments {
            let text = self.convert(nodes);
            written.push(if text.is_empty() { "\"\"".to_string() } else { argument(&text) });
        }
        let arguments = written;
        Item::atom(format!("{function}({})", arguments.join(", ")))
    }

    /// `\overset{a}{=}`: the base with a script placed over or under it, as an operator
    /// takes its limits.
    fn stacked(&mut self, base: &[Node], sign: char, script: &[Node]) -> Item {
        let mut item = self.call("limits", &[base]);
        item.attach(&format!("{sign}{}", script_text(&self.convert(script))));
        item
    }

    /// `\xrightarrow[below]{above}`: a long arrow with its words over and under it.
    fn extensible(&mut self, command: &Command) -> Item {
        let arrow = if command.name == "xrightarrow" { "arrow.r.long" } else { "arrow.l.long" };
        let mut item = Item::atom(format!("limits({arrow})"));
        if let Some(below) = command.optional(0) {
            item.attach(&format!("_{}", script_text(&self.convert(below))));
        }
        if let Some(above) = command.mandatory(0).filter(|above| !above.is_empty()) {
            item.attach(&format!("^{}", script_text(&self.convert(above))));
        }
        item
    }

    /// `\not` before a symbol: the symbol's negated form when Typst has one (`\not\in` is
    /// `in.not`, `\not=` is `!=`), else the symbol struck through.
    fn negated(&mut self, nodes: &[Node]) -> Item {
        let name = match nodes {
            [node] => match &node.kind {
                NodeKind::Text(text) if text == "=" => Some("eq"),
                NodeKind::Text(text) if text == "<" => Some("lt"),
                NodeKind::Text(text) if text == ">" => Some("gt"),
                NodeKind::Command(command) => symbol(&command.name),
                _ => None,
            },
            _ => None,
        };
        match name.map(|name| format!("{name}.not")).filter(|negated| resolve(negated).is_some()) {
            Some(negated) => Item::atom(negated),
            None => self.call("cancel", &[nodes]),
        }
    }

    /// `\operatorname{arg\,max}` and `\mathop{\rm sup}`: an operator in upright letters,
    /// by its Typst name when Typst has it (`sin`), else as `op("arg max")`. The star
    /// asks for limits under and over it.
    fn operator(&mut self, nodes: &[Node], limits: bool) -> Item {
        let Some(word) = operator_word(nodes) else {
            return self.call("op", &[nodes]);
        };
        if !limits && OPERATORS.contains(&word.as_str()) {
            return Item::atom(word);
        }
        let limits = if limits { ", limits: #true" } else { "" };
        Item::atom(format!("op({}{limits})", quoted(&word)))
    }

    /// `\overbrace{…}^{…}` and `\underbrace{…}_{…}`, with the annotation that follows
    /// them as their second argument.
    fn brace(&mut self, nodes: &[Node], index: usize, items: &mut Vec<Item>) -> usize {
        let Some(command) = nodes[index].as_command() else { return index + 1 };
        let body = self.convert(command.mandatory(0).unwrap_or(&[]));
        let annotation = match (command.name.as_str(), nodes.get(index + 1).map(|node| &node.kind)) {
            ("overbrace", Some(NodeKind::Superscript(script))) | ("underbrace", Some(NodeKind::Subscript(script))) => {
                Some(self.convert(script))
            }
            _ => None,
        };
        let next = index + 1 + usize::from(annotation.is_some());
        let text = match annotation {
            Some(annotation) => format!("{}({}, {})", command.name, argument(&body), argument(&annotation)),
            None => format!("{}({})", command.name, argument(&body)),
        };
        items.push(Item::atom(text));
        next
    }

    /// A command nobody knows: written as its source in quotes, so that it shows and
    /// the formula is still valid Typst, with the groups that follow it as its
    /// arguments; and reported.
    fn unknown(&mut self, nodes: &[Node], index: usize, items: &mut Vec<Item>) -> usize {
        let node = &nodes[index];
        let Some(command) = node.as_command() else { return index + 1 };
        let star = if command.star { "*" } else { "" };
        let source = format!("\\{}{star}", command.name);
        let message = format!("The math command `{source}` is not supported: it is shown as is.");
        self.problems.push(Problem::new(UNKNOWN_COMMAND, Some(&command.name), message, node.span));
        let mut next = index + 1;
        let mut text = source;
        // The arguments it was given are the groups right after it.
        while let Some(NodeKind::Group(group)) = nodes.get(next).map(|node| &node.kind) {
            items.push(Item::atom(quoted(&format!("{text}{{"))));
            items.extend(self.items(group));
            text = "}".to_string();
            next += 1;
        }
        items.push(Item::atom(quoted(&text)));
        next
    }
}

/// A name written in a formula (the key of a `\label`), as it is written: inside a
/// formula `_` and `^` are read as scripts, but in a name they are its characters
/// (`eq_one`).
fn written_name(nodes: &[Node]) -> String {
    let mut name = String::new();
    for node in nodes {
        match &node.kind {
            NodeKind::Subscript(inside) => {
                name.push('_');
                name.push_str(&written_name(inside));
            }
            NodeKind::Superscript(inside) => {
                name.push('^');
                name.push_str(&written_name(inside));
            }
            NodeKind::Group(inside) => name.push_str(&written_name(inside)),
            _ => name.push_str(&node.text()),
        }
    }
    name
}

/// A script as Typst writes it after its sign: alone, or in parentheses.
fn script_text(text: &str) -> String {
    if is_single(text) {
        text.to_string()
    } else {
        format!("({})", argument(text))
    }
}

/// The word of an operator written with letters only (`\operatorname{arg\,max}`,
/// `\mathop{\rm sup}`, `\operatorname*{\arg\!\min}`), its spaces as single spaces;
/// `None` when it holds something else.
fn operator_word(nodes: &[Node]) -> Option<String> {
    let mut word = String::new();
    for node in nodes {
        match &node.kind {
            NodeKind::Text(text) => word.push_str(text),
            NodeKind::Group(inner) => word.push_str(&operator_word(inner)?),
            NodeKind::Command(command) => match command.name.as_str() {
                "," | ":" | ";" | " " | "quad" => word.push(' '),
                "!" | "rm" | "mathrm" | "textrm" | "text" | "operatorname" if command.arguments.is_empty() => {}
                "mathrm" | "textrm" | "text" => word.push_str(&operator_word(command.mandatory(0)?)?),
                name if OPERATORS.contains(&name) => {
                    word.push(' ');
                    word.push_str(name);
                    word.push(' ');
                }
                _ => return None,
            },
            _ => return None,
        }
    }
    let word = word.split_whitespace().collect::<Vec<_>>().join(" ");
    let letters = word.chars().all(|c| c.is_alphabetic() || c == ' ' || c == '-' || c == '*');
    (letters && !word.is_empty()).then_some(word)
}

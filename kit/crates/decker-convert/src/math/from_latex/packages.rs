//! The commands of a few packages papers use in their formulas: physics and braket
//! (`\abs`, `\ket`, `\braket`, `\comm`, `\qty`), nicefrac, and the units of siunitx
//! (`\SI{3}{\meter\per\second}`).

use decker_tex::{Node, NodeKind};

use super::items::{quoted, Item, Kind};
use super::sequence::{lr, Converter};

/// The units and prefixes of siunitx, and how they are written.
const UNITS: &[(&str, &str)] = &[
    ("metre", "m"),
    ("meter", "m"),
    ("second", "s"),
    ("kilogram", "kg"),
    ("gram", "g"),
    ("kelvin", "K"),
    ("ampere", "A"),
    ("mole", "mol"),
    ("hertz", "Hz"),
    ("newton", "N"),
    ("pascal", "Pa"),
    ("joule", "J"),
    ("watt", "W"),
    ("volt", "V"),
    ("radian", "rad"),
    ("degree", "°"),
    ("celsius", "°C"),
    ("litre", "L"),
    ("liter", "L"),
    ("percent", "%"),
    ("hour", "h"),
    ("minute", "min"),
    ("kilo", "k"),
    ("milli", "m"),
    ("micro", "µ"),
    ("nano", "n"),
    ("centi", "c"),
    ("mega", "M"),
    ("giga", "G"),
    ("per", "/"),
    ("squared", "²"),
    ("cubed", "³"),
];

impl Converter {
    /// A command of these packages at `index`, with the group after it when it takes
    /// one (`\braket{a}{b}`); gives the index of the next node, or `None` when the
    /// command is not one of them.
    pub(super) fn package(&mut self, nodes: &[Node], index: usize, items: &mut Vec<Item>) -> Option<usize> {
        let command = nodes[index].as_command()?;
        let argument = |index: usize| command.mandatory(index).unwrap_or(&[]);
        let group = match nodes.get(index + 1).map(|node| &node.kind) {
            Some(NodeKind::Group(group)) => Some(group.as_slice()),
            _ => None,
        };
        let mut next = index + 1;
        let item = match command.name.as_str() {
            "abs" | "norm" => self.call(&command.name, &[argument(0)]),
            "ket" => Item::atom(lr("|", &self.convert(argument(0)), "chevron.r")),
            "bra" => Item::atom(lr("chevron.l", &self.convert(argument(0)), "|")),
            "ketbra" => {
                // `\ketbra{a}` is `\ketbra{a}{a}`.
                let second = if argument(1).is_empty() { argument(0) } else { argument(1) };
                let (ket, bra) = (self.convert(argument(0)), self.convert(second));
                Item::atom(format!("{} {}", lr("|", &ket, "chevron.r"), lr("chevron.l", &bra, "|")))
            }
            "braket" | "expval" | "ev" => {
                next += usize::from(group.is_some());
                Item::atom(self.bracket(&command.name, argument(0), group))
            }
            "comm" | "acomm" => {
                let (a, b) = (self.convert(argument(0)), self.convert(argument(1)));
                let (open, close) = if command.name == "comm" { ("[", "]") } else { ("{", "}") };
                Item::atom(lr(open, &format!("{a}, {b}"), close))
            }
            "nicefrac" => {
                let (upper, lower) = (self.convert(argument(0)), self.convert(argument(1)));
                Item::atom(format!("{upper} slash {lower}"))
            }
            "si" | "unit" => Item::atom(quoted(&units(argument(0)))),
            "SI" => {
                items.extend(self.items(argument(0)));
                items.push(Item::atom("thin"));
                Item::atom(quoted(&units(argument(1))))
            }
            // `\qty(x)` is a pair of brackets sized to their content, as Typst sizes
            // every pair: the command alone is nothing.
            "qty" => match group {
                Some(group) => {
                    next += 1;
                    Item::atom(lr("{", &self.convert(group), "}"))
                }
                None => Item::new("", Kind::Atom),
            },
            _ => return None,
        };
        items.push(item);
        Some(next)
    }

    /// `\braket{a}{b}` (or `\braket{a|b}`) and `\expval{A}{ψ}` (or `\expval{A}`), the
    /// second argument being the group after the command, if any.
    fn bracket(&mut self, name: &str, first: &[Node], second: Option<&[Node]>) -> String {
        let first = self.convert(first);
        let second = second.map(|second| self.convert(second));
        let body = match (name, second) {
            ("braket", Some(second)) => format!("{first} mid(|) {second}"),
            ("braket", None) => first.replacen('|', " mid(|) ", 1),
            (_, Some(state)) => format!("{state} mid(|) {first} mid(|) {state}"),
            (_, None) => first,
        };
        lr("chevron.l", &body, "chevron.r")
    }
}

/// A unit of siunitx as text: `\meter\per\second` is `m/s`, `m.s^{-1}` is `m·s-1`.
fn units(nodes: &[Node]) -> String {
    let mut text = String::new();
    for node in nodes {
        match &node.kind {
            NodeKind::Text(own) => text.push_str(&own.replace('.', "·").replace('\u{a0}', " ")),
            NodeKind::Group(inner) | NodeKind::Superscript(inner) | NodeKind::Subscript(inner) => {
                text.push_str(&units(inner));
            }
            NodeKind::Command(command) => match UNITS.iter().find(|(name, _)| *name == command.name) {
                Some((_, unit)) => text.push_str(unit),
                None => text.push_str(&command.name),
            },
            _ => {}
        }
    }
    text.trim().to_string()
}

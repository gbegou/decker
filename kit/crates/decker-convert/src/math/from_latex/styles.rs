//! The styles of letters (`\mathbf`, `\mathbb`, `{\rm …}`), the texts in a formula
//! (`\text{if $x > 0$}`) and the accents (`\hat`, `\vec`).

use decker_tex::ArgumentKind::Mandatory;
use decker_tex::{Command, Node, NodeKind};

use super::items::{argument, join, quoted, Item};
use super::sequence::{symbol_item, Converter};

/// The commands of styles of letters, and the Typst functions they become, the outer
/// one first: LaTeX's bold letters are upright, Typst's `bold` alone is not.
const STYLES: &[(&str, &[&str])] = &[
    ("mathbf", &["upright", "bold"]),
    ("textbf", &["upright", "bold"]),
    ("boldsymbol", &["bold"]),
    ("bm", &["bold"]),
    ("pmb", &["bold"]),
    ("mathbfit", &["bold"]),
    ("mathrm", &["upright"]),
    ("mathit", &["italic"]),
    ("textit", &["italic"]),
    ("emph", &["italic"]),
    ("mathsf", &["sans"]),
    ("textsf", &["sans"]),
    ("mathtt", &["mono"]),
    ("texttt", &["mono"]),
    ("mathcal", &["cal"]),
    ("mathscr", &["scr"]),
    ("mathfrak", &["frak"]),
    ("mathbb", &["bb"]),
    ("mathds", &["bb"]),
    ("mathbbm", &["bb"]),
    ("Bbb", &["bb"]),
];

/// The switches of plain TeX, which style the rest of their group (`{\bf x}`), and the
/// command of LaTeX they stand for.
const SWITCHES: &[(&str, &str)] =
    &[("rm", "mathrm"), ("bf", "mathbf"), ("it", "mathit"), ("cal", "mathcal"), ("sf", "mathsf"), ("tt", "mathtt")];

/// The commands whose argument is a text.
const TEXTS: &[&str] = &["text", "textrm", "textup", "textnormal", "textmd", "textsc", "mbox", "hbox"];

/// The accents of LaTeX and the Typst accents they become.
const ACCENTS: &[(&str, &str)] = &[
    ("hat", "hat"),
    ("widehat", "hat"),
    ("tilde", "tilde"),
    ("widetilde", "tilde"),
    ("bar", "macron"),
    ("vec", "arrow"),
    ("overrightarrow", "arrow"),
    ("overleftarrow", "arrow.l"),
    ("overleftrightarrow", "arrow.l.r"),
    ("dot", "dot"),
    ("ddot", "dot.double"),
    ("dddot", "dot.triple"),
    ("ddddot", "dot.quad"),
    ("acute", "acute"),
    ("grave", "grave"),
    ("breve", "breve"),
    ("check", "caron"),
    ("mathring", "circle"),
];

impl Converter {
    /// Whether the command is a switch of plain TeX (`\bf`).
    pub(super) fn is_switch(name: &str) -> bool {
        SWITCHES.iter().any(|(switch, _)| *switch == name)
    }

    /// A switch and the rest of its group, styled.
    pub(super) fn switch(&mut self, name: &str, rest: &[Node]) -> Vec<Item> {
        let style = SWITCHES.iter().find(|(switch, _)| *switch == name).map(|(_, style)| *style);
        let functions = STYLES.iter().find(|(command, _)| Some(*command) == style).map(|(_, functions)| *functions);
        match functions {
            Some(functions) if !rest.is_empty() => vec![self.styled(functions, rest)],
            _ => Vec::new(),
        }
    }

    /// The commands of styles, of texts and of accents. Gives whether the command was
    /// one of them.
    pub(super) fn style(&mut self, command: &Command, items: &mut Vec<Item>) -> bool {
        let name = command.name.as_str();
        let body = command.mandatory(0).unwrap_or(&[]);
        if let Some((_, functions)) = STYLES.iter().find(|(style, _)| *style == name) {
            // `\textsf{AOCR-THR}` is a text, whose hyphen is not a minus; a letter alone is
            // the same either way.
            let words = body.iter().any(|node| node.as_text().is_some_and(|text| text.chars().count() > 1));
            if name.starts_with("text") && words {
                let text = join(&self.text(body));
                items.push(wrapped(functions, text));
            } else if !body.is_empty() {
                items.push(self.styled(functions, body));
            }
        } else if TEXTS.contains(&name) {
            items.extend(self.text(body));
        } else if let Some((_, accent)) = ACCENTS.iter().find(|(command, _)| *command == name) {
            let item = self.call(accent, &[body]);
            items.push(item);
        } else {
            return false;
        }
        true
    }

    /// Nodes in Typst's functions of styles, the outer first. A word (`\mathrm{max}`) is
    /// a text in quotes, which Typst does not take for letters one by one; a capital
    /// in `\mathbb` is Typst's double letter (`RR`).
    fn styled(&mut self, functions: &[&str], nodes: &[Node]) -> Item {
        let word = match nodes {
            [node] => node.as_text().filter(|text| text.chars().all(|c| c.is_ascii_alphabetic())),
            _ => None,
        };
        let text = match word {
            Some(capital) if functions == ["bb"] && capital.len() == 1 && capital.chars().all(|c| c.is_uppercase()) => {
                return Item::atom(capital.repeat(2));
            }
            Some(word) if word.len() > 1 => quoted(word),
            _ => self.convert(nodes),
        };
        if text.is_empty() {
            // `{\rm{ }}`: a style of nothing is nothing.
            return Item::atom("");
        }
        wrapped(functions, text)
    }

    /// A text of a formula (`\text{if $x > 0$}`): texts in quotes, and the formulas in it
    /// converted between them.
    pub(super) fn text(&mut self, nodes: &[Node]) -> Vec<Item> {
        let mut items = Vec::new();
        let mut text = String::new();
        self.text_into(nodes, &mut text, &mut items);
        if !text.is_empty() {
            items.push(Item::atom(quoted(&text)));
        }
        items
    }

    /// Adds the text of nodes to `text`; a formula among them ends the text so far, which
    /// goes to `items` before the formula.
    fn text_into(&mut self, nodes: &[Node], text: &mut String, items: &mut Vec<Item>) {
        for node in nodes {
            match &node.kind {
                NodeKind::Text(own) => text.push_str(&own.replace('\u{a0}', " ")),
                NodeKind::Group(inner) => self.text_into(inner, text, items),
                NodeKind::Math(math) => {
                    if !text.is_empty() {
                        items.push(Item::atom(quoted(&std::mem::take(text))));
                    }
                    items.extend(self.items(&math.body));
                }
                NodeKind::Command(command) if command.name == "ensuremath" || is_symbol(command) => {
                    if !text.is_empty() {
                        items.push(Item::atom(quoted(&std::mem::take(text))));
                    }
                    items.extend(self.items(std::slice::from_ref(node)));
                }
                NodeKind::Command(command) => match command.name.as_str() {
                    "," | " " | ";" | ":" | "quad" | "qquad" | "\\" => text.push(' '),
                    "%" | "&" | "$" | "#" | "_" | "{" | "}" => text.push_str(&command.name),
                    // `\textbf{a}`, `\textcolor{red}{a}`: the text is the last argument.
                    _ => {
                        let mandatory = command.arguments.iter().filter(|argument| argument.kind == Mandatory);
                        if let Some(last) = mandatory.filter_map(|argument| argument.value.as_ref()).next_back() {
                            self.text_into(last, text, items);
                        }
                    }
                },
                _ => text.push_str(&node.text()),
            }
        }
    }
}

/// Typst in calls of functions, the outer first: `upright(bold(x))`.
fn wrapped(functions: &[&str], mut text: String) -> Item {
    for function in functions.iter().rev() {
        text = format!("{function}({})", argument(&text));
    }
    Item::atom(text)
}

/// Whether a command in a text stands for a symbol (`\bullet`), rather than for a character
/// LaTeX needs written so (`\%`) or for something done to its argument.
fn is_symbol(command: &Command) -> bool {
    let letters = command.name.chars().all(|c| c.is_ascii_alphabetic());
    letters && command.arguments.is_empty() && symbol_item(&command.name).is_some()
}

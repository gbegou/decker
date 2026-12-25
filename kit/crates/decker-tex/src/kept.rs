//! Macros kept in formulas: used there by their name, not replaced by their body.
//!
//! An importer may have a place for an author's `\velocity` (a notation), and then wants the
//! formula to say so. It names such macros in [`Reader::kept`](crate::Reader::kept). In a text
//! they are expanded all the same: a formula is the only place where a notation can stand.
//!
//! So the expansion has to know whether it is in a formula. It follows the tokens as they go
//! out: `$`, `\(`, `\[` and the environments of formulas open one, and `\text{…}` inside a
//! formula is a text again.

use std::collections::BTreeMap;

use crate::signatures::Signatures;
use crate::token::{Token, TokenKind};

/// The macros to keep, by name. The value says whether the macro is a formula wherever it is
/// used (its body is in `\ensuremath`): in a text its use is then written as
/// `\ensuremath{\name}`.
pub type Kept = BTreeMap<String, bool>;

/// The commands whose argument is a text, or something else that is no formula, inside a
/// formula: a macro in it is expanded.
const TEXTS: [&str; 24] = [
    "text",
    "textrm",
    "textit",
    "textbf",
    "textsf",
    "texttt",
    "textnormal",
    "textup",
    "mbox",
    "hbox",
    "fbox",
    "intertext",
    "shortintertext",
    "label",
    "tag",
    "ref",
    "eqref",
    "cite",
    "operatorname",
    "SI",
    "si",
    "qty",
    "unit",
    "num",
];

/// What a place of the source is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Opened {
    /// A `$`, closed by another.
    Dollar,
    /// A `$$`, closed by another.
    DoubleDollar,
    /// `\(` or `\[`.
    Bracket,
    /// `\begin{…}`.
    Environment,
    /// A `{`.
    Group,
}

/// Follows the tokens that go out, to know whether the next one is in a formula.
#[derive(Debug, Default)]
pub(crate) struct Modes {
    /// What is open, the innermost last, and whether its inside is a formula.
    open: Vec<(Opened, bool)>,
    /// What the next group is, when the command before it says so.
    next_group: Option<bool>,
}

impl Modes {
    /// Whether the next token is in a formula.
    pub(crate) fn in_formula(&self) -> bool {
        self.open.last().is_some_and(|(_, formula)| *formula)
    }

    /// Opens something, or closes it when it is the innermost open.
    fn toggle(&mut self, what: Opened) {
        if self.open.last().is_some_and(|(open, _)| *open == what) {
            self.open.pop();
        } else {
            self.open.push((what, true));
        }
    }

    /// Closes the innermost `what`, with what was left open inside it; nothing when there is none.
    fn close(&mut self, what: Opened) {
        if let Some(at) = self.open.iter().rposition(|(open, _)| *open == what) {
            self.open.truncate(at);
        }
    }

    /// Takes note of `\begin{name}` or `\end{name}`.
    pub(crate) fn environment(&mut self, begin: bool, name: &str, signatures: &Signatures) {
        if begin {
            let formula = self.in_formula() || signatures.math_environment(name).is_some();
            self.open.push((Opened::Environment, formula));
        } else {
            self.close(Opened::Environment);
        }
    }

    /// Takes note of a token that goes out.
    pub(crate) fn note(&mut self, token: &Token) {
        let next_group = self.next_group.take();
        match &token.kind {
            TokenKind::MathShift => self.toggle(Opened::Dollar),
            TokenKind::DisplayMathShift => self.toggle(Opened::DoubleDollar),
            TokenKind::BeginGroup => {
                let formula = next_group.unwrap_or(self.in_formula());
                self.open.push((Opened::Group, formula));
            }
            TokenKind::EndGroup => self.close(Opened::Group),
            // No formula runs over a blank line: a `$` was forgotten before it.
            TokenKind::ParagraphBreak => {
                if let Some(at) = self.open.iter().position(|(open, _)| *open == Opened::Dollar) {
                    self.open.truncate(at);
                }
            }
            // Spaces, and the star of `\operatorname*`, may stand before the group.
            TokenKind::Space => self.next_group = next_group,
            TokenKind::Text(text) if text == "*" => self.next_group = next_group,
            TokenKind::Command(name) => match name.as_str() {
                "(" | "[" => self.open.push((Opened::Bracket, true)),
                ")" | "]" => self.close(Opened::Bracket),
                "ensuremath" => self.next_group = Some(true),
                name if TEXTS.contains(&name) => self.next_group = Some(false),
                _ => {}
            },
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{find_all, text_of, Reader};

    /// The names of the kept macros still in a source once read.
    fn left(source: &str) -> Vec<String> {
        let mut reader = Reader::new();
        reader.macros.define("speed", 0, "u_0");
        reader.macros.define("bold", 1, "\\mathbf{#1}");
        reader.macros.define("Rey", 0, "\\ensuremath{R}");
        for (name, anywhere) in [("speed", false), ("bold", false), ("Rey", true)] {
            reader.kept.insert(name.to_string(), anywhere);
        }
        let nodes = reader.read(source).nodes;
        let kept = find_all(&nodes, &|node| ["speed", "bold", "Rey"].iter().any(|name| node.is_command(name)));
        kept.iter().filter_map(|node| node.as_command()).map(|command| command.name.clone()).collect()
    }

    #[test]
    fn a_kept_macro_stays_in_each_kind_of_formula() {
        for formula in [
            "$\\speed$",
            "$$\\speed$$",
            "\\(\\speed\\)",
            "\\[\\speed\\]",
            "\\begin{align*}x&=\\speed\\end{align*}",
            "\\begin{equation}\\begin{split}a\\end{split}\\speed\\end{equation}",
            "$\\text{at $\\speed$}$",
            "\\ensuremath{\\speed}",
        ] {
            assert_eq!(left(formula), ["speed"], "{formula}");
        }
    }

    #[test]
    fn it_is_expanded_in_a_text() {
        for text in ["\\speed", "$a$ \\speed", "$\\text{\\speed}$", "$\\operatorname* {\\speed}$", "$a\n\n\\speed"] {
            assert_eq!(left(text), Vec::<String>::new(), "{text}");
        }
    }

    #[test]
    fn its_arguments_are_read_and_a_macro_of_formulas_is_kept_in_a_text() {
        assert_eq!(left("$\\bold{\\speed}$"), ["bold", "speed"]);
        assert_eq!(left("At \\Rey, $\\Rey$."), ["Rey", "Rey"]);
        let mut reader = Reader::new();
        reader.macros.define("bold", 1, "\\mathbf{#1}");
        reader.kept.insert("bold".into(), false);
        let nodes = reader.read("$\\bold xy$").nodes;
        let bold = find_all(&nodes, &|node| node.is_command("bold"));
        assert_eq!(bold[0].as_command().unwrap().mandatory(0).map(text_of).as_deref(), Some("x"));
    }
}

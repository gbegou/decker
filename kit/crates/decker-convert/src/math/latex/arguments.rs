//! The arguments of a call in Typst math, sorted into positional ones, rows and named
//! ones, with the checks every function makes on them.

use typst_syntax::{SyntaxKind, SyntaxNode};

use super::MathError;

/// The arguments of a call.
///
/// The `'a` (a lifetime) says that the arguments are borrowed from the syntax tree:
/// they are references into it, not copies, and cannot outlive it.
#[derive(Default)]
pub(super) struct Arguments<'a> {
    /// The positional ones, outside of rows.
    pub(super) positional: Vec<&'a SyntaxNode>,
    /// The rows (`a, b; c, d`), with their cells, possibly empty (`mat(1, ; , 1)`).
    pub(super) rows: Vec<Vec<Option<&'a SyntaxNode>>>,
    /// The named ones, with their value.
    pub(super) named: Vec<(String, &'a SyntaxNode)>,
}

impl<'a> Arguments<'a> {
    /// The arguments of the call of `function`, read from the node in parentheses.
    pub(super) fn read(function: &str, node: &'a SyntaxNode) -> Result<Self, MathError> {
        let mut arguments = Arguments::default();
        for child in node.children() {
            match child.kind() {
                SyntaxKind::LeftParen
                | SyntaxKind::RightParen
                | SyntaxKind::Space
                | SyntaxKind::Comma
                | SyntaxKind::Semicolon => {}
                SyntaxKind::Array => arguments.rows.push(row(child)),
                SyntaxKind::Named => {
                    let name = child.children().next().map(|name| name.text().to_string()).unwrap_or_default();
                    let value = child.children().last().unwrap_or(child);
                    arguments.named.push((name, value));
                }
                SyntaxKind::Spread => {
                    return Err(MathError::Formula(format!("{function}: a spread argument (..) cannot be converted")))
                }
                _ => arguments.positional.push(child),
            }
        }
        Ok(arguments)
    }

    /// Refuses the named arguments that would change the result and that LaTeX cannot
    /// follow; the `allowed` ones are those that change nothing LaTeX can show.
    pub(super) fn allow(&self, function: &str, allowed: &[&str]) -> Result<(), MathError> {
        match self.named.iter().find(|(name, _)| !allowed.contains(&name.as_str())) {
            Some((name, _)) => {
                Err(MathError::Formula(format!("{function}: the argument `{name}` cannot be converted")))
            }
            None => Ok(()),
        }
    }

    /// The positional arguments, which must be `count`, and no rows.
    pub(super) fn exactly(&self, function: &str, count: usize) -> Result<&[&'a SyntaxNode], MathError> {
        if self.positional.len() != count || !self.rows.is_empty() {
            return Err(MathError::Formula(format!("{function} takes {count} argument(s)")));
        }
        Ok(&self.positional)
    }

    /// The one positional argument.
    pub(super) fn one(&self, function: &str) -> Result<&'a SyntaxNode, MathError> {
        // `[only]` matches a list of exactly one element, and names it.
        match self.exactly(function, 1)? {
            [only] => Ok(only),
            _ => Err(MathError::Formula(format!("{function} takes 1 argument(s)"))),
        }
    }

    /// The two positional arguments.
    pub(super) fn two(&self, function: &str) -> Result<(&'a SyntaxNode, &'a SyntaxNode), MathError> {
        match self.exactly(function, 2)? {
            [first, second] => Ok((first, second)),
            _ => Err(MathError::Formula(format!("{function} takes 2 argument(s)"))),
        }
    }

    /// The value of a named argument.
    pub(super) fn named(&self, name: &str) -> Option<&'a SyntaxNode> {
        self.named.iter().find(|(key, _)| key == name).map(|(_, value)| *value)
    }

    /// Whether a named argument is `#true`.
    pub(super) fn flag(&self, name: &str) -> bool {
        self.named(name).is_some_and(|value| value.kind() == SyntaxKind::Bool && value.text() == "true")
    }
}

/// The cells of one row, an empty cell being `None`.
fn row(node: &SyntaxNode) -> Vec<Option<&SyntaxNode>> {
    let mut cells = vec![None];
    for cell in node.children() {
        match cell.kind() {
            SyntaxKind::Space => {}
            SyntaxKind::Comma => cells.push(None),
            _ => {
                if let Some(last) = cells.last_mut() {
                    *last = Some(cell);
                }
            }
        }
    }
    // The comma that ends a row (`a, b;`) opens no cell.
    if cells.len() > 1 && cells.last() == Some(&None) {
        cells.pop();
    }
    cells
}

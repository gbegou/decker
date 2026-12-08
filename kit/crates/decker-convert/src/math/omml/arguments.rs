//! The arguments of a call in a formula, as `frac(a, b)` or `mat(1, 2; 3, 4)`, sorted
//! into positional ones, rows and named ones.
//!
//! The LaTeX conversion has its own copy of this, in `math/latex`: the two modules are
//! written apart and share nothing.

use typst_syntax::{SyntaxKind, SyntaxNode};

use super::OmmlError;

/// The arguments of a call.
///
/// `'a` is a *lifetime*: the name of how long the syntax tree lives. The arguments are
/// references into that tree, not copies, and the compiler checks that they are not
/// used after the tree is gone.
#[derive(Default)]
pub(super) struct Arguments<'a> {
    /// The positional ones, outside of rows.
    pub(super) positional: Vec<&'a SyntaxNode>,
    /// The rows (`a, b; c, d`), with their cells, possibly empty (`None`).
    pub(super) rows: Vec<Vec<Option<&'a SyntaxNode>>>,
    /// The named ones (`delim: "["`), with their value.
    pub(super) named: Vec<(String, &'a SyntaxNode)>,
}

impl<'a> Arguments<'a> {
    /// Reads the arguments of a call to `function` from the node of its parentheses.
    pub(super) fn read(function: &str, node: &'a SyntaxNode) -> Result<Self, OmmlError> {
        let mut arguments = Arguments::default();
        for child in node.children() {
            match child.kind() {
                SyntaxKind::LeftParen
                | SyntaxKind::RightParen
                | SyntaxKind::Space
                | SyntaxKind::Comma
                | SyntaxKind::Semicolon => {}
                SyntaxKind::Array => arguments.rows.push(cells(child)),
                SyntaxKind::Named => {
                    let name = child.children().next().map(|name| name.text().to_string()).unwrap_or_default();
                    let value = child.children().last().unwrap_or(child);
                    arguments.named.push((name, value));
                }
                SyntaxKind::Spread => {
                    return Err(OmmlError::Unconvertible(format!(
                        "{function}: a spread argument (..) cannot be converted"
                    )))
                }
                _ => arguments.positional.push(child),
            }
        }
        Ok(arguments)
    }

    /// The positional arguments, which must be `count`.
    pub(super) fn exactly(&self, function: &str, count: usize) -> Result<&[&'a SyntaxNode], OmmlError> {
        if self.positional.len() != count || !self.rows.is_empty() {
            return Err(OmmlError::Unconvertible(format!("{function} takes {count} argument(s)")));
        }
        Ok(&self.positional)
    }

    /// The only positional argument.
    pub(super) fn one(&self, function: &str) -> Result<&'a SyntaxNode, OmmlError> {
        match self.exactly(function, 1)? {
            [only] => Ok(only),
            _ => Err(OmmlError::Unconvertible(format!("{function} takes 1 argument(s)"))),
        }
    }

    /// The two positional arguments, which must be two.
    pub(super) fn two(&self, function: &str) -> Result<(&'a SyntaxNode, &'a SyntaxNode), OmmlError> {
        match self.exactly(function, 2)? {
            [first, second] => Ok((first, second)),
            _ => Err(OmmlError::Unconvertible(format!("{function} takes 2 argument(s)"))),
        }
    }

    /// The value of a named argument.
    pub(super) fn named(&self, name: &str) -> Option<&'a SyntaxNode> {
        self.named.iter().find(|(key, _)| key == name).map(|(_, value)| *value)
    }
}

/// The cells of one row (`a, b` of `mat(a, b; c, d)`); a cell left empty is `None`.
fn cells(row: &SyntaxNode) -> Vec<Option<&SyntaxNode>> {
    let mut cells = vec![None];
    for cell in row.children() {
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
    // A comma at the end of a row closes it rather than opening an empty cell.
    if cells.len() > 1 && cells.last() == Some(&None) {
        cells.pop();
    }
    cells
}

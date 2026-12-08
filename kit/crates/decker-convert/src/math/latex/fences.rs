//! What is written between delimiters by a call: `lr(…)`, the matrices, vectors and
//! cases of amsmath, and the arguments of what is not a function (`sin(x)`).

use typst_syntax::ast;
use typst_syntax::{SyntaxKind, SyntaxNode};

use super::arguments::Arguments;
use super::converter::Converter;
use super::output::{is_delimiter, Out};
use super::MathError;

/// The cells of a table, row by row; an empty cell is `None`.
type Rows<'a> = Vec<Vec<Option<&'a SyntaxNode>>>;

impl Converter<'_> {
    /// The arguments of what is not a function, in parentheses, as Typst shows them.
    pub(super) fn parenthesized(&mut self, name: &str, arguments: &Arguments, out: &mut Out) -> Result<(), MathError> {
        arguments.allow(name, &[])?;
        let mut body = Out::default();
        for (index, row) in arguments.rows.iter().enumerate() {
            if index > 0 {
                body.tex.push_str("; ");
            }
            // `flatten` skips the empty cells.
            let row = self.joined(row.iter().flatten().copied(), ", ")?;
            body.append(row);
        }
        if !arguments.positional.is_empty() {
            if !arguments.rows.is_empty() {
                body.tex.push_str("; ");
            }
            let rest = self.joined(arguments.positional.iter().copied(), ", ")?;
            body.append(rest);
        }
        self.fence("(", body, ")", false, out);
        Ok(())
    }

    /// `lr(…)`: the delimiters at both ends of the body scale, whatever the body.
    pub(super) fn lr(&mut self, arguments: &Arguments, out: &mut Out) -> Result<(), MathError> {
        if !arguments.rows.is_empty() {
            return Err(MathError::Formula("lr takes 1 argument".to_string()));
        }
        // A matched pair is one node; other delimiters are the first and last of a
        // sequence.
        let pieces: Vec<&SyntaxNode> = match arguments.positional.as_slice() {
            [body] if matches!(body.kind(), SyntaxKind::Math | SyntaxKind::MathDelimited) => {
                body.children().filter(|child| child.kind() != SyntaxKind::Space).collect()
            }
            _ => Vec::new(),
        };
        if let [open, body @ .., close] = pieces.as_slice() {
            let (open, close) = (self.group(open)?, self.group(close)?);
            if is_delimiter(&open.tex) && is_delimiter(&close.tex) {
                let body = self.joined(body.iter().copied(), " ")?;
                self.fence(&open.tex, body, &close.tex, true, out);
                return Ok(());
            }
        }
        // Nothing to scale: the body as it is, without the `\middle` that would need
        // scaled delimiters.
        let mut body = self.joined(arguments.positional.iter().copied(), ", ")?;
        if body.mid {
            body.tex = body.tex.replace("\\middle", "");
            body.mid = false;
        }
        out.append(body);
        Ok(())
    }

    /// `mat`, `vec` and `cases`: the environments of amsmath.
    pub(super) fn table(&mut self, name: &str, arguments: &Arguments, out: &mut Out) -> Result<(), MathError> {
        let rows = table_rows(name, arguments)?;
        let environment = if name == "cases" {
            arguments.allow(name, &["gap"])?;
            "cases".to_string()
        } else {
            arguments.allow(name, &["delim", "gap", "row-gap", "column-gap", "align"])?;
            format!("{}matrix", self.matrix_letter(name, arguments)?)
        };
        let mut lines = Vec::new();
        for row in rows {
            let mut cells = Vec::new();
            for cell in row {
                cells.push(match cell {
                    Some(cell) => self.group(cell)?.tex,
                    None => String::new(),
                });
            }
            lines.push(cells.join(" & "));
        }
        out.push(&format!("\\begin{{{environment}}} {} \\end{{{environment}}}", lines.join(" \\\\ ")));
        out.tall = true;
        Ok(())
    }

    /// The letter of amsmath's matrix for the delimiter of a `mat` or a `vec`:
    /// `pmatrix` for parentheses, `bmatrix` for brackets, and so on.
    fn matrix_letter(&mut self, name: &str, arguments: &Arguments) -> Result<&'static str, MathError> {
        let delimiter = match arguments.named("delim") {
            None => "(".to_string(),
            Some(value) if value.kind() == SyntaxKind::None => String::new(),
            Some(value) => match value.cast::<ast::Str>() {
                Some(text) => text.get().to_string(),
                None => self.group(value)?.tex,
            },
        };
        Ok(match delimiter.as_str() {
            "" => "",
            "(" => "p",
            "[" => "b",
            "{" | "\\{" => "B",
            "|" => "v",
            "||" | "‖" | "\\|" => "V",
            other => return Err(MathError::Formula(format!("{name}: the delimiter {other} cannot be converted"))),
        })
    }
}

/// The rows of a table: those of `mat` as written, one per element for `vec` and
/// `cases`, which take no rows.
fn table_rows<'a>(name: &str, arguments: &Arguments<'a>) -> Result<Rows<'a>, MathError> {
    let line = || arguments.positional.iter().map(|cell| Some(*cell)).collect::<Vec<_>>();
    Ok(match name {
        "mat" if arguments.rows.is_empty() => vec![line()],
        "mat" => {
            let mut rows = arguments.rows.clone();
            // The cells after the last `;` are a row too.
            if !arguments.positional.is_empty() {
                rows.push(line());
            }
            rows
        }
        _ if !arguments.rows.is_empty() => return Err(MathError::Formula(format!("{name} takes no rows (;)"))),
        _ => arguments.positional.iter().map(|cell| vec![Some(*cell)]).collect(),
    })
}

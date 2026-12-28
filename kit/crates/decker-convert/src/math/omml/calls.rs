//! The calls of a formula: notations with arguments (`dd(f, x)`), the functions of
//! Typst's math (`frac`, `sqrt`, `mat`, `bold`, `hat`…), and symbols or operators
//! applied to arguments in parentheses (`f(x)`, `sin(x)`).

use typst_syntax::ast;
use typst_syntax::{SyntaxKind, SyntaxNode};

use super::arguments::Arguments;
use super::elements::{accented, bar, cancelled, fence, fraction, function, grouped, prescripts, radical, scripts};
use super::symbols::{accent, OPERATORS};
use super::write::{refusal, takes, Style, Writer};
use super::OmmlError;
use crate::math::looks;
use crate::math::symbols::resolve;

/// The style a function of Typst sets on its letters, given the style around: `bold`
/// inside `upright` is upright bold, `bb` resets everything.
fn letter_style(name: &str, current: Style) -> Option<Style> {
    let bold = current.form == Some("b");
    Some(match name {
        "upright" => Style { form: Some(if bold { "b" } else { "p" }), ..current },
        "italic" => Style { form: Some(if bold { "bi" } else { "i" }), ..current },
        "bold" => Style { form: Some(if current.form == Some("p") { "b" } else { "bi" }), ..current },
        "bb" => Style { form: None, alphabet: Some("double-struck"), ..current },
        "cal" | "scr" => Style { form: None, alphabet: Some("script"), ..current },
        "frak" => Style { form: None, alphabet: Some("fraktur"), ..current },
        "sans" => Style { alphabet: Some("sans-serif"), ..current },
        "mono" => Style { alphabet: Some("monospace"), ..current },
        "serif" => Style { alphabet: None, ..current },
        _ => return None,
    })
}

/// The delimiters of a function that puts its argument between two: `abs(x)` is `|x|`.
fn fenced(name: &str) -> Option<(&'static str, &'static str)> {
    Some(match name {
        "abs" => ("|", "|"),
        "norm" => ("‖", "‖"),
        "floor" => ("⌊", "⌋"),
        "ceil" => ("⌈", "⌉"),
        "round" => ("⌊", "⌉"),
        _ => return None,
    })
}

/// The closing delimiter that goes with an opening one, for the `delim` of a matrix.
fn closing(open: &str) -> Option<&'static str> {
    Some(match open {
        "(" => ")",
        "[" => "]",
        "{" => "}",
        "|" => "|",
        "‖" => "‖",
        "⟨" => "⟩",
        _ => return None,
    })
}

// More methods of the writer (see `write.rs`): Rust lets a type's methods be spread over
// several files of its crate.
impl Writer<'_> {
    /// A call: `frac(a, b)`, `dd(f, x)`, `sin(x)`, `hat(x)`, `f(x)`.
    pub(super) fn call(&mut self, node: &SyntaxNode) -> Result<String, OmmlError> {
        let mut children = node.children();
        let (Some(callee), Some(arguments)) = (children.next(), children.next()) else {
            return Err(refusal("a call without arguments"));
        };
        let name = callee.clone().into_text().to_string();
        let arguments = Arguments::read(&name, arguments)?;
        if self.is_notation(&name) {
            return self.notation_call(&name, &arguments);
        }
        if let Some(style) = letter_style(&name, self.style) {
            return self.styled(style, arguments.one(&name)?);
        }
        if let Some((open, close)) = fenced(&name) {
            return Ok(fence(open, &[self.group(arguments.one(&name)?)?], close, ""));
        }
        if let Some(written) = self.layout_call(&name, &arguments)? {
            return Ok(written);
        }
        self.applied_symbol(&name, &arguments)
    }

    /// A call of a notation of the document, its arguments written first.
    fn notation_call(&mut self, name: &str, arguments: &Arguments) -> Result<String, OmmlError> {
        let Some(definition) = (self.notation)(name) else { return Err(refusal("a notation was expected")) };
        // A notation without arguments, followed by parentheses: `velocity(t)`.
        if definition.arguments == 0 {
            return Ok(self.expand(name, &definition, vec![])? + &self.applied(arguments)?);
        }
        if definition.arguments != arguments.positional.len() || !arguments.rows.is_empty() {
            return Err(takes(name, definition.arguments));
        }
        let mut values = vec![];
        for argument in &arguments.positional {
            values.push(self.group(argument)?);
        }
        self.expand(name, &definition, values)
    }

    /// The functions of Typst's math that build a structure, or `None` if `name` is not
    /// one of them.
    fn layout_call(&mut self, name: &str, arguments: &Arguments) -> Result<Option<String>, OmmlError> {
        Ok(Some(match name {
            "frac" | "binom" => self.fraction_call(name, arguments)?,
            "sqrt" => radical(None, &self.group(arguments.one(name)?)?),
            "root" => {
                let (index, radicand) = arguments.two(name)?;
                let (index, radicand) = (self.group(index)?, self.group(radicand)?);
                radical(Some(&index), &radicand)
            }
            // What only changes the size or spacing in Typst: Word sizes by itself.
            "lr" | "stretch" | "display" | "inline" | "script" | "sscript" | "mid" => {
                let mut out = String::new();
                for argument in &arguments.positional {
                    out += &self.group(argument)?;
                }
                out
            }
            "class" => match arguments.positional.as_slice() {
                [_, body] => self.group(body)?,
                _ => return Err(refusal("class takes 2 arguments")),
            },
            "mat" | "vec" | "cases" => self.table(name, arguments)?,
            "op" => {
                let body = arguments.one(name)?;
                match body.cast::<ast::Str>() {
                    Some(text) => self.upright(&text.get()),
                    None => self.styled(Style { form: Some("p"), alphabet: None, ..self.style }, body)?,
                }
            }
            "text" => {
                let color = arguments.named("fill").and_then(looks::color).or(self.style.color);
                self.styled(Style { color, ..self.style }, arguments.one(name)?)?
            }
            "limits" | "scripts" => self.group(arguments.one(name)?)?,
            "overline" | "underline" => bar(name == "overline", &self.group(arguments.one(name)?)?),
            "overbrace" | "underbrace" | "overbracket" | "underbracket" | "overparen" | "underparen" | "overshell"
            | "undershell" => self.grouped_call(name, arguments)?,
            "cancel" => cancelled(&self.group(arguments.one(name)?)?),
            "accent" => {
                let (base, mark) = arguments.two(name)?;
                let mark = self
                    .symbol_of(mark)
                    .and_then(|mark| accent(&mark))
                    .ok_or_else(|| refusal("accent: an accent Word does not have"))?;
                accented(mark, &self.group(base)?)
            }
            "attach" => self.attach_call(name, arguments)?,
            _ => return Ok(None),
        }))
    }

    /// `frac(a, b)`, and `binom(n, k)` or `binom(n, k_1, k_2)` with its lower parts parted
    /// by commas.
    fn fraction_call(&mut self, name: &str, arguments: &Arguments) -> Result<String, OmmlError> {
        let (upper, lower) = match arguments.positional.as_slice() {
            [upper, lower @ ..] if !lower.is_empty() && (name == "binom" || lower.len() == 1) => (upper, lower),
            _ => return Err(OmmlError::Unconvertible(format!("{name} takes 2 arguments"))),
        };
        let upper = self.group(upper)?;
        let mut parts = vec![];
        for part in lower {
            parts.push(self.group(part)?);
        }
        let lower = parts.join(&self.run(","));
        if name == "frac" {
            Ok(fraction(&upper, &lower, true))
        } else {
            Ok(fence("(", &[fraction(&upper, &lower, false)], ")", ""))
        }
    }

    /// `overbrace(a + b)`, `underbrace(a + b, "note")` and the like.
    fn grouped_call(&mut self, name: &str, arguments: &Arguments) -> Result<String, OmmlError> {
        let (body, note) = match arguments.positional.as_slice() {
            [body] => (self.group(body)?, None),
            [body, note] => (self.group(body)?, Some(self.group(note)?)),
            _ => return Err(OmmlError::Unconvertible(format!("{name} takes 1 or 2 arguments"))),
        };
        let over = name.starts_with("over");
        let kind = name.trim_start_matches("over").trim_start_matches("under");
        Ok(grouped(kind, over, &body, note.as_deref()))
    }

    /// `attach(x, t: a, b: b, tl: c, bl: d)`: scripts after the base and before it.
    fn attach_call(&mut self, name: &str, arguments: &Arguments) -> Result<String, OmmlError> {
        let base = self.group(arguments.one(name)?)?;
        let mut part = |key: &str| arguments.named(key).map(|node| self.group(node)).transpose();
        // `t` and `tr` are the same place (as `b` and `br`); `t` wins if both are given.
        let (top, bottom) = (part("t")?.or(part("tr")?), part("b")?.or(part("br")?));
        let (top_left, bottom_left) = (part("tl")?, part("bl")?);
        let out = scripts(&base, bottom.as_deref(), top.as_deref());
        if top_left.is_none() && bottom_left.is_none() {
            return Ok(out);
        }
        Ok(prescripts(&out, bottom_left.as_deref(), top_left.as_deref()))
    }

    /// A symbol or an operator applied to arguments: `sin(x)`, `Gamma(z)`, `hat(x)`.
    fn applied_symbol(&mut self, name: &str, arguments: &Arguments) -> Result<String, OmmlError> {
        if OPERATORS.contains(&name) {
            let name = self.function_name(&SyntaxNode::default(), name)?;
            let operand = self.applied(arguments)?;
            return Ok(function(&name, &operand));
        }
        let Some(value) = resolve(name) else {
            self.unknown(name);
            return Ok(self.run(name) + &self.applied(arguments)?);
        };
        match (accent(value), arguments.positional.as_slice()) {
            (Some(mark), [base]) if arguments.rows.is_empty() => Ok(accented(mark, &self.group(base)?)),
            _ => Ok(self.run(value) + &self.applied(arguments)?),
        }
    }

    /// The arguments of a call in parentheses, after what is called: the `(x, y)` of
    /// `f(x, y)`.
    fn applied(&mut self, arguments: &Arguments) -> Result<String, OmmlError> {
        let mut cells = vec![];
        for argument in &arguments.positional {
            cells.push(self.group(argument)?);
        }
        for row in &arguments.rows {
            for cell in row.iter().flatten() {
                cells.push(self.group(cell)?);
            }
        }
        Ok(fence("(", &cells, ")", ","))
    }

    /// `mat`, `vec` and `cases`: a matrix (`m:m`) between its delimiters.
    fn table(&mut self, name: &str, arguments: &Arguments) -> Result<String, OmmlError> {
        let rows = self.table_rows(name, arguments)?;
        let columns = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
        let align = if name == "cases" { "left" } else { "center" };
        let mut matrix = format!(
            "<m:m><m:mPr><m:mcs><m:mc><m:mcPr><m:count m:val=\"{columns}\"/><m:mcJc m:val=\"{align}\"/></m:mcPr>\
             </m:mc></m:mcs></m:mPr>"
        );
        for row in &rows {
            matrix += "<m:mr>";
            for column in 0..columns {
                matrix += &format!("<m:e>{}</m:e>", row.get(column).map(String::as_str).unwrap_or(""));
            }
            matrix += "</m:mr>";
        }
        matrix += "</m:m>";
        // Cases have a brace on the left only; a matrix has parentheses unless its
        // `delim` says otherwise, and none if `delim` is not a known pair.
        let (open, close) = if name == "cases" {
            ("{".to_string(), "")
        } else {
            match arguments.named("delim").map(|delim| self.delimiter(delim)) {
                Some(open) => match closing(&open) {
                    Some(close) => (open, close),
                    None => return Ok(matrix),
                },
                None => ("(".to_string(), ")"),
            }
        };
        Ok(fence(&open, &[matrix], close, ""))
    }

    /// The cells of a table, written, row by row.
    ///
    /// Without semicolons, `mat(a, b)` is one row, while `vec(a, b)` and `cases(…)`
    /// have one row per argument; an alignment point (`&`) parts the cells of a case.
    fn table_rows(&mut self, name: &str, arguments: &Arguments) -> Result<Vec<Vec<String>>, OmmlError> {
        let mut rows: Vec<Vec<String>> = vec![];
        if !arguments.rows.is_empty() {
            for cells in &arguments.rows {
                let mut row = vec![];
                for cell in cells {
                    row.push(match cell {
                        Some(cell) => self.group(cell)?,
                        None => String::new(),
                    });
                }
                rows.push(row);
            }
        } else if name == "mat" {
            let mut row = vec![];
            for cell in &arguments.positional {
                row.push(self.group(cell)?);
            }
            rows.push(row);
        } else {
            for cell in &arguments.positional {
                let children: Vec<&SyntaxNode> = match cell.kind() {
                    SyntaxKind::Math => cell.children().collect(),
                    _ => vec![cell],
                };
                let mut row = vec![];
                for part in children.split(|node| node.kind() == SyntaxKind::MathAlignPoint) {
                    row.push(self.sequence(part)?);
                }
                rows.push(row);
            }
        }
        Ok(rows)
    }
}

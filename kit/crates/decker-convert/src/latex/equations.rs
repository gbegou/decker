//! Displayed formulas as LaTeX: `equation`, or `align` for those that are lined up with one another.

use decker_doc::{Block, BlockKind, Equation};

use super::blocks::{label, removed};
use super::formula::formula;
use super::Writer;

/// The signs a formula can be lined up at, as they are typed in Typst.
const RELATIONS: [&str; 13] = [":=", "<=", ">=", "!=", "==", "=", "<", ">", "≤", "≥", "≈", "≠", "≡"];

/// Whether a block is an equation that starts a row with letters.
pub(super) fn starts_lettered(block: &Block) -> bool {
    matches!(&block.kind, BlockKind::Equation(equation) if equation.lettered)
}

impl Writer<'_> {
    /// A formula on a line of its own.
    pub(super) fn equation(&mut self, block: &Block, equation: &Equation) -> String {
        let written = match formula(&equation.source, &self.language, self.notations) {
            Ok(written) => written,
            Err(why) => {
                self.unwritten_formula(block.id, &why);
                return format!("\\begin{{verbatim}}\n{}\n\\end{{verbatim}}", equation.source);
            }
        };
        self.packages.extend(written.packages);
        let environment = if equation.numbered { "equation" } else { "equation*" };
        // Several lines go in an environment of their own: one number for all.
        let inside = match written.inside {
            Some(lines) => format!("\\begin{{{lines}}}\n{}\n\\end{{{lines}}}", written.latex),
            None => written.latex,
        };
        format!("\\begin{{{environment}}}{}\n{inside}\n\\end{{{environment}}}", label(&block.attrs))
    }

    /// The equations of a row (`decker_doc::EquationRows`), each with its number: an `align`, inside `subequations`
    /// when they have letters. One of several lines has no place in an `align`: each is then an `equation`.
    pub(super) fn equations(&mut self, blocks: &[Block]) -> String {
        let shown: Vec<&Block> = blocks.iter().filter(|block| !removed(&block.attrs)).collect();
        let Some(first) = shown.first() else { return String::new() };
        let shares =
            starts_lettered(&blocks[0]) || shown.iter().any(|block| self.numbers.ranks.contains_key(&block.id));
        // The letters already given, when a part counted apart cuts the row.
        let given = shown.iter().find_map(|block| self.numbers.ranks.get(&block.id)).copied().unwrap_or_default();
        let written = self.counted(first, |writer| {
            let lines = writer.in_block_language(first, |writer| writer.lines_of_row(&shown));
            match given {
                _ if !shares => lines,
                0 => format!("\\begin{{subequations}}\n{lines}\n\\end{{subequations}}"),
                _ => format!(
                    "\\addtocounter{{equation}}{{-1}}\n\\begin{{subequations}}\n\\setcounter{{equation}}{{{given}}}\n\
                     {lines}\n\\end{{subequations}}"
                ),
            }
        });
        format!("{written}\n\n")
    }

    /// The equations of a row, without what gives them letters.
    fn lines_of_row(&mut self, shown: &[&Block]) -> String {
        self.aligned(shown).unwrap_or_else(|| {
            let mut out = Vec::new();
            for block in shown {
                if let BlockKind::Equation(equation) = &block.kind {
                    out.push(self.placed(block, |writer| writer.equation(block, equation)));
                }
            }
            out.join("\n\n")
        })
    }

    /// The lines of a row in an `align`; `None` for a row that cannot be in one.
    fn aligned(&mut self, blocks: &[&Block]) -> Option<String> {
        let mut lines = Vec::new();
        let mut packages = Vec::new();
        for block in blocks {
            let BlockKind::Equation(equation) = &block.kind else { return None };
            let source = with_place(&equation.source);
            let written = formula(&source, &self.language, self.notations).ok()?;
            if blocks.len() < 2 || written.inside == Some("gathered") || written.latex.contains("\\\\") {
                return None;
            }
            packages.extend(written.packages);
            let number = if equation.numbered { label(&block.attrs) } else { String::from("\\nonumber") };
            lines.push((*block, format!("{} {number}", written.latex).trim_end().to_string()));
        }
        self.packages.extend(packages);
        let lines: Vec<String> = lines.into_iter().map(|(block, line)| self.placed(block, |_| line)).collect();
        Some(format!("\\begin{{align}}\n{}\n\\end{{align}}", lines.join(" \\\\\n")))
    }
}

/// A formula with an `&` before the first sign of [`RELATIONS`] that is in no bracket and no quotes, unless it has
/// one already.
fn with_place(source: &str) -> String {
    if source.contains('&') {
        return source.to_string();
    }
    let (mut depth, mut quoted, mut escaped) = (0usize, false, false);
    for (at, sign) in source.char_indices() {
        if std::mem::take(&mut escaped) {
            continue;
        }
        match sign {
            '\\' => escaped = true,
            '"' => quoted = !quoted,
            _ if quoted => {}
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            // An arrow, `=>` or `->`, is no relation.
            '-' if source[at..].starts_with("->") => escaped = true,
            '=' if source[at..].starts_with("=>") => escaped = true,
            _ if depth == 0 && RELATIONS.iter().any(|one| source[at..].starts_with(one)) => {
                return format!("{}& {}", &source[..at], &source[at..]);
            }
            _ => {}
        }
    }
    source.to_string()
}

#[cfg(test)]
mod tests {
    use super::with_place;

    #[test]
    fn a_formula_is_lined_up_at_its_first_relation() {
        assert_eq!(with_place("f(x = 1) = 2 = 3"), "f(x = 1) & = 2 = 3");
        assert_eq!(with_place("a &= b"), "a &= b");
        assert_eq!(with_place("a -> b <= \"=\""), "a -> b & <= \"=\"");
        assert_eq!(with_place("a + b"), "a + b");
    }
}

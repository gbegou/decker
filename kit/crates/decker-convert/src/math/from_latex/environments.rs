//! The environments inside a formula, made of rows and cells (`&` between cells, `\\`
//! between rows): the matrices and `array` become `mat(…)`, the cases `cases(…)`, the
//! alignments (`aligned`, `split`, `gathered`…) lines of Typst, and the lines of a whole
//! formula (`align`) are written the same way.

use decker_tex::{Environment, Node, NodeKind, Span};

use super::items::{argument, quoted, Item};
use super::sequence::Converter;
use super::{Problem, APPROXIMATED, UNKNOWN_ENVIRONMENT};

/// The cells of a body, row by row, each a slice of its nodes.
///
/// The `'a` (a lifetime) says that the slices are borrowed from the body: they are views
/// into it, not copies.
pub(super) type Rows<'a> = Vec<Vec<&'a [Node]>>;

/// The matrices of amsmath and the delimiter Typst's `mat` takes for each; `None` for
/// none.
const MATRICES: &[(&str, Option<&str>)] = &[
    ("matrix", None),
    ("smallmatrix", None),
    ("array", None),
    ("pmatrix", Some("(")),
    ("bmatrix", Some("[")),
    ("Bmatrix", Some("{")),
    ("vmatrix", Some("|")),
    ("Vmatrix", Some("||")),
];

/// The environments whose rows are lines of a formula, aligned at their `&`.
const ALIGNMENTS: &[&str] = &[
    "aligned",
    "split",
    "gathered",
    "alignedat",
    "multlined",
    "align",
    "gather",
    "multline",
    "flalign",
    "alignat",
    "eqnarray",
    "subarray",
];

/// Cuts a body into rows at `\\` (and plain TeX's `\cr`), and the rows into cells at `&`.
/// A last row left empty by a final `\\` is not a row.
pub(super) fn rows(nodes: &[Node]) -> Rows<'_> {
    let mut rows = Vec::new();
    let mut cells = Vec::new();
    let mut start = 0;
    for (index, node) in nodes.iter().enumerate() {
        let row_end = ["\\", "cr", "tabularnewline"].iter().any(|name| node.is_command(name));
        if row_end || node.kind == NodeKind::AlignmentTab {
            cells.push(&nodes[start..index]);
            start = index + 1;
        }
        if row_end {
            rows.push(std::mem::take(&mut cells));
        }
    }
    cells.push(&nodes[start..]);
    let blank = |cells: &Vec<&[Node]>| cells.iter().all(|cell| cell.iter().all(is_blank));
    if !(blank(&cells) && !rows.is_empty()) {
        rows.push(cells);
    }
    rows
}

/// Whether a node shows nothing: a space, or a rule between rows.
fn is_blank(node: &Node) -> bool {
    match &node.kind {
        NodeKind::Text(text) => text.trim().is_empty(),
        NodeKind::Command(command) => matches!(command.name.as_str(), "hline" | "cline" | "nonumber" | "notag"),
        _ => false,
    }
}

impl Converter {
    /// An environment inside a formula, as one item.
    pub(super) fn environment(&mut self, environment: &Environment, span: Span) -> Item {
        let name = environment.name.trim_end_matches('*');
        let rows = rows(&environment.body);
        if let Some((_, delimiter)) = MATRICES.iter().find(|(matrix, _)| *matrix == name) {
            return Item::atom(self.matrix(*delimiter, &rows));
        }
        match name {
            "cases" | "dcases" | "rcases" => {
                if name == "rcases" {
                    let message = "The brace of `rcases` is on the left in Typst.";
                    self.problems.push(Problem::new(APPROXIMATED, Some(&environment.name), message, span));
                }
                Item::atom(self.cases(&rows))
            }
            _ if ALIGNMENTS.contains(&name) => Item::atom(self.lines(&rows).join(" \\\n")),
            _ => {
                let message = format!(
                    "The environment `{}` is not one of LaTeX's mathematics known here: it is shown as it is.",
                    environment.name
                );
                self.problems.push(Problem::new(UNKNOWN_ENVIRONMENT, Some(&environment.name), message, span));
                let begin = quoted(&format!("\\begin{{{}}}", environment.name));
                let end = quoted(&format!("\\end{{{}}}", environment.name));
                Item::atom(format!("{begin} {} {end}", self.lines(&rows).join(" \\\n")))
            }
        }
    }

    /// The lines of rows (see [`Converter::line`]).
    fn lines(&mut self, rows: &Rows) -> Vec<String> {
        rows.iter().map(|row| self.line(row)).collect()
    }

    /// One row as a line, its cells joined by `&`, Typst's alignment points. A line with
    /// `\nonumber` sets [`Converter::unnumbered`].
    pub(super) fn line(&mut self, row: &[&[Node]]) -> String {
        let cells: Vec<String> = row.iter().map(|cell| self.convert(cell)).collect();
        cells.join(" & ").trim().to_string()
    }

    /// `mat(…)`: the cells as arguments, `,` between cells and `;` between rows; an empty
    /// cell is an empty text.
    fn matrix(&mut self, delimiter: Option<&str>, rows: &Rows) -> String {
        let mut written = Vec::new();
        for row in rows {
            let cells: Vec<String> = row.iter().map(|cell| self.cell(cell)).collect();
            written.push(cells.join(", "));
        }
        let delimiter = match delimiter {
            None => "delim: #none, ".to_string(),
            Some("(") => String::new(),
            Some(delimiter) => format!("delim: {}, ", quoted(delimiter)),
        };
        format!("mat({delimiter}{})", written.join("; "))
    }

    /// `cases(…)`: one argument per row, its cells joined by `&`.
    fn cases(&mut self, rows: &Rows) -> String {
        let mut written = Vec::new();
        for row in rows {
            let cells: Vec<String> = row.iter().map(|cell| argument(&self.convert(cell))).collect();
            written.push(cells.join(" & ").trim().to_string());
        }
        format!("cases({})", written.join(", "))
    }

    /// One cell of a matrix, ready to be an argument.
    fn cell(&mut self, nodes: &[Node]) -> String {
        let text = self.convert(nodes);
        if text.is_empty() {
            "\"\"".to_string()
        } else {
            argument(&text)
        }
    }
}

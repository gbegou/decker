//! A written document (a paper, a technical report): structure, not
//! markup. Blocks (headings, paragraphs, list items, equations, figures,
//! tables) hold styled text like a slide's text boxes. Typst typesets them
//! into pages for the screen and the PDF (`deck_typst::paper`); other
//! writers read the same structure: Markdown, its save format
//! ([`markdown`]), and LaTeX with a journal class
//! (`deck_convert::paper_latex`).
//!
//! In a block's text, as on slides: `$…$` is inline maths in Typst
//! syntax, `@key` cites the bibliography or prints an acronym of the
//! notations, and `@label` refers to a labelled block (`@eq:dispersion`,
//! `@fig:tank`, `@sec:method`).

pub mod clip;
pub mod count;
pub mod drawing;
pub mod edit;
pub mod layout;
pub mod markdown;

use serde::{Deserialize, Serialize};

pub use layout::{presets, roman, LatexClass, Layout, Margins, Running};

use crate::cite::Bibliography;
use crate::model::{Paragraph, Run};
use crate::notations::NotationUse;

/// Version of the document schema.
pub const PAPER_VERSION: u32 = 1;
/// The document's file in its folder.
pub const PAPER_FILE: &str = "paper.md";

/// An author of the document.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Author {
    pub name: String,
    /// Indices into [`Meta::affiliations`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub affiliations: Vec<usize>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub email: String,
    /// The corresponding author.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub corresponding: bool,
}

/// The title block.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Meta {
    #[serde(default)]
    pub title: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub authors: Vec<Author>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub affiliations: Vec<String>,
    /// The abstract: text as in a paragraph (inline maths, citations).
    #[serde(default, rename = "abstract", skip_serializing_if = "String::is_empty")]
    pub abstract_text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keywords: Vec<String>,
    /// The date as written; empty for none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub date: String,
    /// The language of the text (`en`, `fr`): hyphenation, and the
    /// language of the notations.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub language: String,
    /// Edits are recorded as tracked changes (as Word keeps it in the
    /// document).
    #[serde(default, skip_serializing_if = "crate::model::is_default")]
    pub track_changes: bool,
}

/// What a block is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BlockKind {
    /// A section title: level 1 is a section, 2 a subsection…
    Heading {
        level: u8,
        runs: Vec<Run>,
        /// Unnumbered when false (Acknowledgements, References).
        #[serde(default = "yes")]
        numbered: bool,
        /// What `@label` refers to it by (`sec:method`); empty for none.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        label: String,
        /// The appendices start here: this section and the next ones are
        /// lettered (Appendix A, B…).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        appendix: bool,
    },
    /// A paragraph. (Its `bullet` is not used: see `ListItem`.)
    Paragraph(Paragraph),
    /// An item of a list; consecutive items make the list. `level` 0 is
    /// the outermost.
    ListItem {
        #[serde(default)]
        level: u8,
        /// Numbered (1., 2.…) instead of bulleted.
        #[serde(default)]
        ordered: bool,
        runs: Vec<Run>,
        /// A numbered item's own number, when it does not follow the
        /// item before (a list that starts at 4); the next ones count on.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        start: Option<u32>,
    },
    /// A display equation, in Typst math syntax.
    Equation {
        source: String,
        #[serde(default = "yes")]
        numbered: bool,
        /// `eq:dispersion`; empty for none.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        label: String,
    },
    /// A figure: a file of the document's folder (a picture in `assets/`,
    /// a decker drawing `figures/x.fig.json`, a Typst source
    /// `figures/x.typ`), with its caption.
    Figure {
        src: String,
        #[serde(default)]
        caption: Vec<Run>,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        label: String,
        /// Its width as a fraction of the text width (0 to 1); the
        /// layout's default when `None`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        width: Option<f64>,
        /// Panels side by side, (a), (b)…, each with its own caption and
        /// label, instead of `src`; the caption is the whole figure's.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        panels: Vec<Panel>,
        /// What the picture shows, for those who cannot see it: read out
        /// by screen readers, kept in tagged PDFs, Word and HTML.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        alt: String,
        /// On a page of its own turned sideways, for a wide picture.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        landscape: bool,
        /// Across the columns of a two-column page, at its top.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        wide: bool,
        /// What is cut off the picture, in points from its left, bottom,
        /// right and top edges (LaTeX's `trim`); the rest is shown.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        crop: Option<[f64; 4]>,
    },
    /// A simple table: rows of cells of text; the first row is the header
    /// when `header`.
    Table {
        rows: Vec<Vec<Vec<Run>>>,
        #[serde(default = "yes")]
        header: bool,
        /// How each column is aligned: left where not given.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        align: Vec<crate::model::Align>,
        /// Cells merged into one, across columns or rows.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        spans: Vec<Span>,
        /// The width of each column, a fraction of the text's width; 0
        /// (or none given) for a column as wide as its text.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        widths: Vec<f32>,
        #[serde(default)]
        caption: Vec<Run>,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        label: String,
        /// On a page of its own turned sideways, for a wide table.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        landscape: bool,
        /// Across the columns of a two-column page, at its top.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        wide: bool,
    },
    /// A listing of code, shown as it is in a monospace font: a program,
    /// an algorithm, a configuration file, with its caption ("Listing 1").
    Code {
        source: String,
        /// Its language (`python`, `rust`, `c++`…) for the colours of its
        /// syntax; empty for plain text.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        language: String,
        #[serde(default)]
        caption: Vec<Run>,
        /// `lst:solver`; empty for none.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        label: String,
    },
    /// A quotation set off from the text, indented (`> …` in Markdown, the
    /// `quote` environment in LaTeX, the *Quote* style in Word).
    Quote { runs: Vec<Run> },
    /// A paragraph in a style of the document's own: `style` is a function
    /// of its Typst definitions that takes the text (`#let note(body) =
    /// block(fill: luma(240), inset: 8pt, body)`), the text is set as
    /// `#note[…]`; an environment in LaTeX, a paragraph style in Word,
    /// `::: {custom-style="note"}` in Markdown.
    Styled { style: String, runs: Vec<Run> },
    /// A statement of mathematics, typed as text: a theorem, a lemma, a
    /// definition…, numbered with one counter for them all (Theorem 1,
    /// Lemma 2), or a proof, not numbered.
    Theorem {
        /// `theorem`, `lemma`, `proposition`, `corollary`, `definition`,
        /// `remark`, `example` or `proof` (see [`THEOREMS`]).
        kind: String,
        /// Its name in parentheses after its number (`Stokes`); empty for none.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        name: String,
        runs: Vec<Run>,
        /// `thm:stokes`; empty for none.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        label: String,
    },
    /// Markup the structure does not describe, given per format: `typst`
    /// is typeset as it is; `latex`, when not empty, is what the LaTeX
    /// export writes (else the block is left out, with a warning).
    Raw {
        typst: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        latex: String,
    },
}

fn yes() -> bool {
    true
}

/// The kinds of theorem-like blocks, with their English words. All but the
/// proof share one counter.
pub const THEOREMS: [(&str, &str); 8] = [
    ("theorem", "Theorem"),
    ("lemma", "Lemma"),
    ("proposition", "Proposition"),
    ("corollary", "Corollary"),
    ("definition", "Definition"),
    ("remark", "Remark"),
    ("example", "Example"),
    ("proof", "Proof"),
];

/// The word of a theorem-like block's kind, in the document's language.
pub fn theorem_word(kind: &str, language: &str) -> String {
    let french = language.starts_with("fr");
    let word = match (kind, french) {
        ("theorem", true) => "Théorème",
        ("lemma", true) => "Lemme",
        ("corollary", true) => "Corollaire",
        ("definition", true) => "Définition",
        ("remark", true) => "Remarque",
        ("example", true) => "Exemple",
        ("proof", true) => "Démonstration",
        _ => {
            return THEOREMS.iter().find(|(k, _)| *k == kind).map(|(_, w)| w.to_string()).unwrap_or_else(|| {
                let mut chars = kind.chars();
                chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
            })
        }
    };
    word.to_string()
}

/// Cells of a table merged into one: the cell at `row` and `column`
/// spans `rows` rows and `columns` columns; the cells it covers are not
/// shown (their text is kept, empty as a rule).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    pub row: usize,
    pub column: usize,
    pub rows: usize,
    pub columns: usize,
}

impl Span {
    /// Whether the cell at `row` and `column` is in it.
    pub fn contains(&self, row: usize, column: usize) -> bool {
        (self.row..self.row + self.rows).contains(&row) && (self.column..self.column + self.columns).contains(&column)
    }

    /// Whether it hides the cell at `row` and `column`: one of its cells
    /// but the first.
    pub fn covers(&self, row: usize, column: usize) -> bool {
        self.contains(row, column) && (row, column) != (self.row, self.column)
    }

    /// As a spreadsheet writes a range: `A1:B2`.
    pub fn range(&self) -> String {
        let name = |row: usize, column: usize| format!("{}{}", column_name(column), row + 1);
        format!("{}:{}", name(self.row, self.column), name(self.row + self.rows - 1, self.column + self.columns - 1))
    }

    /// A range `A1:B2` (or `B2:A1`).
    pub fn parse(range: &str) -> Option<Span> {
        let cell = |s: &str| -> Option<(usize, usize)> {
            let letters = s.chars().take_while(char::is_ascii_alphabetic).count();
            let column =
                s[..letters].chars().try_fold(0usize, |n, c| Some(n * 26 + (c.to_ascii_uppercase() as usize - 64)))?;
            let row: usize = s[letters..].parse().ok()?;
            (letters > 0 && row > 0).then(|| (row - 1, column - 1))
        };
        let (a, b) = range.trim().split_once(':')?;
        let ((r1, c1), (r2, c2)) = (cell(a.trim())?, cell(b.trim())?);
        let (row, column) = (r1.min(r2), c1.min(c2));
        Some(Span { row, column, rows: r1.max(r2) - row + 1, columns: c1.max(c2) - column + 1 })
    }
}

/// The name of a column as a spreadsheet names it: A, B… Z, AA…
pub fn column_name(column: usize) -> String {
    let mut n = column + 1;
    let mut name = String::new();
    while n > 0 {
        name.insert(0, char::from(b'A' + ((n - 1) % 26) as u8));
        n = (n - 1) / 26;
    }
    name
}

/// The merged cells of a table that stand in it: inside the table, more
/// than one cell, not over one another (the first kept), in reading order.
pub fn tidy_spans(spans: &[Span], rows: usize, columns: usize) -> Vec<Span> {
    let mut out: Vec<Span> = vec![];
    for span in spans {
        let inside = span.rows >= 1
            && span.columns >= 1
            && span.row + span.rows <= rows
            && span.column + span.columns <= columns
            && span.rows * span.columns > 1;
        let free = !out.iter().any(|o| {
            o.row < span.row + span.rows
                && span.row < o.row + o.rows
                && o.column < span.column + span.columns
                && span.column < o.column + o.columns
        });
        if inside && free {
            out.push(*span);
        }
    }
    out.sort_by_key(|s| (s.row, s.column));
    out
}

/// The merged cells of a table that has been made `rows` by `columns`:
/// each cut to the table, then tidied.
pub fn fit_spans(spans: &[Span], rows: usize, columns: usize) -> Vec<Span> {
    let cut: Vec<Span> = spans
        .iter()
        .filter(|s| s.row < rows && s.column < columns)
        .map(|s| Span { rows: s.rows.min(rows - s.row), columns: s.columns.min(columns - s.column), ..*s })
        .collect();
    tidy_spans(&cut, rows, columns)
}

/// The widths of a table's columns kept: each between 0 (as wide as
/// its text) and 1 (the text's width), none after the last one set.
pub fn tidy_widths(widths: &[f32], columns: usize) -> Vec<f32> {
    let mut out: Vec<f32> = widths
        .iter()
        .take(columns)
        .map(|w| if w.is_finite() && *w > 0.0 { (w.min(1.0) * 1000.0).round() / 1000.0 } else { 0.0 })
        .collect();
    while out.last() == Some(&0.0) {
        out.pop();
    }
    out
}

/// Merges the cells of `merge`: those it covers give their text to its
/// first cell, separated by spaces, and are left empty; the merges it
/// overlaps are undone. Nothing when it is a single cell or outside.
pub fn merge_cells(rows: &mut [Vec<Vec<Run>>], spans: &mut Vec<Span>, merge: Span) -> bool {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    if merge.rows * merge.columns < 2 || merge.row + merge.rows > rows.len() || merge.column + merge.columns > columns {
        return false;
    }
    let overlaps = |o: &Span| {
        o.row < merge.row + merge.rows
            && merge.row < o.row + o.rows
            && o.column < merge.column + merge.columns
            && merge.column < o.column + o.columns
    };
    // It grows over the merges it overlaps.
    let mut merge = merge;
    while let Some(o) = spans
        .iter()
        .find(|o| overlaps(o) && !(0..o.rows).all(|r| (0..o.columns).all(|c| merge.contains(o.row + r, o.column + c))))
    {
        let (row, column) = (merge.row.min(o.row), merge.column.min(o.column));
        let bottom = (merge.row + merge.rows).max(o.row + o.rows);
        let right = (merge.column + merge.columns).max(o.column + o.columns);
        merge = Span { row, column, rows: bottom - row, columns: right - column };
    }
    spans.retain(|o| !overlaps(o));
    let mut moved = vec![];
    for r in merge.row..merge.row + merge.rows {
        for c in merge.column..merge.column + merge.columns {
            if (r, c) == (merge.row, merge.column) {
                continue;
            }
            if let Some(cell) = rows.get_mut(r).and_then(|row| row.get_mut(c)) {
                let runs = std::mem::take(cell);
                if runs.iter().any(|run| !run.text.trim().is_empty()) {
                    moved.push(runs);
                }
            }
        }
    }
    if let Some(first) = rows.get_mut(merge.row).and_then(|row| row.get_mut(merge.column)) {
        for runs in moved {
            if first.iter().any(|run| !run.text.trim().is_empty()) {
                first.push(Run::plain(" "));
            }
            first.extend(runs);
        }
    }
    spans.push(merge);
    *spans = tidy_spans(spans, rows.len(), columns);
    true
}

/// Inserts an empty row (or a column, for `column`) at index `at` of a
/// table: the merges after it move, those across it grow over it.
pub fn insert_line(rows: &mut Vec<Vec<Vec<Run>>>, spans: &mut [Span], at: usize, column: bool) {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    if column {
        for row in rows.iter_mut() {
            row.resize(columns, vec![]);
            row.insert(at.min(columns), vec![]);
        }
    } else {
        rows.insert(at.min(rows.len()), vec![vec![]; columns.max(1)]);
    }
    for s in spans.iter_mut() {
        let (start, len) = if column { (&mut s.column, &mut s.columns) } else { (&mut s.row, &mut s.rows) };
        if *start >= at {
            *start += 1;
        } else if at < *start + *len {
            *len += 1;
        }
    }
}

/// Removes row (or column, for `column`) `at` of a table, when it has
/// another: the merges after it move, those across it shrink.
pub fn remove_line(rows: &mut Vec<Vec<Vec<Run>>>, spans: &mut Vec<Span>, at: usize, column: bool) -> bool {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let count = if column { columns } else { rows.len() };
    if at >= count || count < 2 {
        return false;
    }
    if column {
        for row in rows.iter_mut() {
            if at < row.len() {
                row.remove(at);
            }
        }
    } else {
        rows.remove(at);
    }
    for s in spans.iter_mut() {
        let (start, len) = if column { (&mut s.column, &mut s.columns) } else { (&mut s.row, &mut s.rows) };
        if *start > at {
            *start -= 1;
        } else if at < *start + *len {
            *len -= 1;
        }
    }
    spans.retain(|s| s.rows > 0 && s.columns > 0);
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    *spans = tidy_spans(spans, rows.len(), columns);
    true
}

/// Splits the merge that holds the cell at `row` and `column`, if one does.
pub fn split_cells(spans: &mut Vec<Span>, row: usize, column: usize) -> bool {
    let before = spans.len();
    spans.retain(|s| !s.contains(row, column));
    spans.len() != before
}

/// A panel of a figure: (a), (b)…
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Panel {
    /// A file of the document's folder, as a figure's `src`.
    pub src: String,
    #[serde(default)]
    pub caption: Vec<Run>,
    /// `fig:waves-a`; empty for none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
}

/// One block, with an identity that survives edits around it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Block {
    pub id: u64,
    #[serde(flatten)]
    pub kind: BlockKind,
}

/// The list of the notations (symbol, description, units), as the raw
/// block that holds it: Typst on the page, nomencl in LaTeX, a table in
/// Word.
pub const NOMENCLATURE_TYPST: &str = "#notation-nomenclature()";
pub const NOMENCLATURE_LATEX: &str = "\\notationnomenclature\\printnomenclature";
/// The list of the acronyms and abbreviations, likewise (acro in LaTeX).
pub const ACRONYMS_TYPST: &str = "#notation-acronyms()";
pub const ACRONYMS_LATEX: &str = "\\notationacronyms";

/// The index, as the raw block that holds it: the terms marked in the
/// text (`[waves]{index}`), in alphabetical order with their pages
/// (`\printindex` of makeidx in LaTeX, an `INDEX` field in Word).
pub const INDEX_TYPST: &str = "#decker-index()";
pub const INDEX_LATEX: &str = "\\printindex";

/// Whether a raw block's Typst is the index (`#decker-index(…)`).
pub fn is_index(typst: &str) -> bool {
    typst.trim().starts_with("#decker-index(")
}

/// The term a run is an entry of the index under: the one given, or its
/// own text without footnotes; `None` when it is not one.
pub fn index_term(run: &crate::model::Run) -> Option<String> {
    // Deleted text (a tracked change) is not in the index.
    if run.revision.as_ref().is_some_and(|r| r.kind == crate::model::RevisionKind::Deletion) {
        return None;
    }
    let given = run.index.as_deref()?.trim();
    if !given.is_empty() {
        return Some(given.to_string());
    }
    let own: String = notes(&run.text).into_iter().filter(|(note, _)| !note).map(|(_, t)| t).collect();
    let own = own.split_whitespace().collect::<Vec<_>>().join(" ");
    (!own.is_empty()).then_some(own)
}

/// Marks the word at the end of the runs as an index entry (the word
/// before `\index{…}` in LaTeX, before an `XE` field in Word): the term is the
/// word's own text when they match.
pub fn mark_last_word(out: &mut Vec<crate::model::Run>, term: &str) {
    if term.is_empty() {
        return;
    }
    let Some(last) = out.last_mut() else { return };
    if last.index.is_some() {
        return;
    }
    let body = last.text.trim_end();
    let tail = last.text[body.len()..].to_string();
    let word_start = body
        .char_indices()
        .rev()
        .take_while(|(_, c)| c.is_alphanumeric() || matches!(c, '-' | '\''))
        .last()
        .map(|(i, _)| i);
    let Some(start) = word_start else { return };
    let word = body[start..].to_string();
    let index = Some(if word == term { String::new() } else { term.to_string() });
    let head = body[..start].to_string();
    let style = crate::model::Run { text: String::new(), index: None, ..last.clone() };
    if head.is_empty() && tail.is_empty() {
        last.index = index;
        return;
    }
    last.text = head;
    let marked = crate::model::Run { text: word, index, ..style.clone() };
    let empty = last.text.is_empty();
    if empty {
        *last = marked;
    } else {
        out.push(marked);
    }
    if !tail.is_empty() {
        out.push(crate::model::Run { text: tail, ..style });
    }
}

/// The colour of the tracked changes of an author: one of a few that
/// read well on white, the same for the same name.
pub fn author_color(author: &str) -> &'static str {
    const COLORS: [&str; 6] = ["#1f5fbf", "#b3261e", "#1e7d32", "#7b1fa2", "#c25e00", "#00796b"];
    let sum = author.bytes().fold(0usize, |h, b| h.wrapping_mul(31).wrapping_add(b as usize));
    COLORS[sum % COLORS.len()]
}

/// A page break, as the raw block that holds it: the text after it starts
/// a new page (`\clearpage` in LaTeX, a page break in Word).
pub const PAGE_BREAK_TYPST: &str = "#pagebreak()";
pub const PAGE_BREAK_LATEX: &str = "\\clearpage";

/// Whether a raw block's Typst is a page break.
pub fn is_page_break(typst: &str) -> bool {
    let t: String = typst.chars().filter(|c| !c.is_whitespace()).collect();
    t == "#pagebreak()" || t == "#pagebreak(weak:true)"
}

/// The raw block of a page break.
pub fn page_break() -> BlockKind {
    BlockKind::Raw { typst: PAGE_BREAK_TYPST.into(), latex: PAGE_BREAK_LATEX.into() }
}

/// Which list of the notations a raw block holds: `Some(true)` for the
/// notations, `Some(false)` for the acronyms, with the title given to
/// it (`title: [Symbols]`, `title: none`) as Typst markup when there is one.
pub fn notation_list(typst: &str) -> Option<(bool, Option<String>)> {
    let source = typst.trim();
    let (notations, arguments) = match source.strip_prefix("#notation-nomenclature(") {
        Some(rest) => (true, rest),
        None => (false, source.strip_prefix("#notation-acronyms(")?),
    };
    let arguments = arguments.strip_suffix(')')?.trim();
    if arguments.is_empty() {
        return Some((notations, None));
    }
    let title = arguments.strip_prefix("title:")?.trim();
    if title == "none" {
        return Some((notations, Some(String::new())));
    }
    let title = title.strip_prefix('[')?.strip_suffix(']')?;
    (!title.contains(['[', ']'])).then(|| (notations, Some(title.to_string())))
}

/// What a table of contents lists: the sections, the figures or the
/// tables. It is a raw block too: `#outline(…)` on the page,
/// `\tableofcontents`, `\listoffigures` or `\listoftables` in LaTeX, a
/// `TOC` field in Word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Contents {
    Sections,
    Figures,
    Tables,
}

impl Contents {
    /// The raw block of the list, under `title` (Typst markup; the
    /// default title of the language when `None`).
    pub fn block(self, title: Option<&str>, language: &str) -> BlockKind {
        let title = match (self, title) {
            (_, Some(title)) => Some(title.to_string()),
            (Contents::Sections, None) => None,
            (_, None) => Some(self.title(language).to_string()),
        };
        let mut arguments = vec![];
        if let Some(title) = title {
            arguments.push(if title.trim().is_empty() {
                "title: none".to_string()
            } else {
                format!("title: [{title}]")
            });
        }
        match self {
            Contents::Sections => {}
            Contents::Figures => arguments.push("target: figure.where(kind: image)".into()),
            Contents::Tables => arguments.push("target: figure.where(kind: table)".into()),
        }
        BlockKind::Raw { typst: format!("#outline({})", arguments.join(", ")), latex: self.latex().into() }
    }

    pub fn latex(self) -> &'static str {
        match self {
            Contents::Sections => "\\tableofcontents",
            Contents::Figures => "\\listoffigures",
            Contents::Tables => "\\listoftables",
        }
    }

    /// The title of the list in the text's language.
    pub fn title(self, language: &str) -> &'static str {
        let language = language.split(['-', '_']).next().unwrap_or("");
        match (self, language) {
            (Contents::Sections, "fr") => "Table des matières",
            (Contents::Sections, "de") => "Inhaltsverzeichnis",
            (Contents::Sections, "es") => "Índice",
            (Contents::Sections, "it") => "Indice",
            (Contents::Sections, "pt") => "Sumário",
            (Contents::Sections, _) => "Contents",
            (Contents::Figures, "fr") => "Liste des figures",
            (Contents::Figures, "de") => "Abbildungsverzeichnis",
            (Contents::Figures, "es") => "Índice de figuras",
            (Contents::Figures, "it") => "Elenco delle figure",
            (Contents::Figures, "pt") => "Lista de figuras",
            (Contents::Figures, _) => "List of Figures",
            (Contents::Tables, "fr") => "Liste des tableaux",
            (Contents::Tables, "de") => "Tabellenverzeichnis",
            (Contents::Tables, "es") => "Índice de tablas",
            (Contents::Tables, "it") => "Elenco delle tabelle",
            (Contents::Tables, "pt") => "Lista de tabelas",
            (Contents::Tables, _) => "List of Tables",
        }
    }
}

/// Which table of contents a raw block holds, with its title as Typst
/// markup when one is given (empty for `title: none`).
pub fn contents_list(typst: &str) -> Option<(Contents, Option<String>)> {
    let arguments = typst.trim().strip_prefix("#outline(")?.strip_suffix(')')?;
    let mut kind = Contents::Sections;
    let mut title = None;
    let mut rest = arguments.trim();
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("title:") {
            let after = after.trim_start();
            if let Some(after) = after.strip_prefix("none") {
                title = Some(String::new());
                rest = after;
            } else {
                let after = after.strip_prefix('[')?;
                let end = after.find(']')?;
                if after[..end].contains('[') {
                    return None;
                }
                title = Some(after[..end].to_string());
                rest = &after[end + 1..];
            }
        } else {
            let after = rest.strip_prefix("target:")?.trim_start();
            if let Some(after) = after.strip_prefix("figure.where(kind: image)") {
                kind = Contents::Figures;
                rest = after;
            } else {
                kind = Contents::Tables;
                rest = after.strip_prefix("figure.where(kind: table)")?;
            }
        }
        rest = rest.trim_start();
        rest = rest.strip_prefix(',').unwrap_or(rest).trim_start();
    }
    Some((kind, title))
}

/// The mark of the `n`th appendix, from 1: A, B… Z, AA, AB…
pub fn appendix_letter(n: usize) -> String {
    let mut n = n;
    let mut out = vec![];
    while n > 0 {
        n -= 1;
        out.push((b'A' + (n % 26) as u8) as char);
        n /= 26;
    }
    out.iter().rev().collect()
}

/// What a reference calls an appendix, in the text's language.
/// What a chapter is called in a language (`Chapter`, `Chapitre`).
pub fn chapter_word(language: &str) -> &'static str {
    match language.split(['-', '_']).next().unwrap_or("") {
        "fr" => "Chapitre",
        "de" => "Kapitel",
        "es" | "pt" => "Capítulo",
        "it" => "Capitolo",
        "nl" => "Hoofdstuk",
        _ => "Chapter",
    }
}

pub fn appendix_word(language: &str) -> &'static str {
    match language.split(['-', '_']).next().unwrap_or("") {
        "fr" => "Annexe",
        "de" => "Anhang",
        "es" => "Apéndice",
        "it" => "Appendice",
        _ => "Appendix",
    }
}

/// Splits text at its footnotes, `^[…]` outside formulas: whether a part
/// is one (its `^[` and `]` included), and the part.
pub fn notes(text: &str) -> Vec<(bool, &str)> {
    let mut out = vec![];
    let (mut start, mut math) = (0, false);
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if c == '$' {
            math = !math;
        } else if c == '^' && !math && text[i + 1..].starts_with('[') {
            // The bracket that closes it, brackets inside counted.
            let (mut depth, mut formula) = (0, false);
            let close = text[i + 1..].char_indices().find_map(|(k, c)| {
                formula ^= c == '$';
                if !formula {
                    depth += i32::from(c == '[') - i32::from(c == ']');
                }
                (depth == 0 && !formula).then_some(i + 1 + k)
            });
            if let Some(close) = close {
                if start < i {
                    out.push((false, &text[start..i]));
                }
                out.push((true, &text[i..=close]));
                start = close + 1;
                while chars.next_if(|(k, _)| *k <= close).is_some() {}
            }
        }
    }
    if start < text.len() {
        out.push((false, &text[start..]));
    }
    out
}

/// A piece of text: plain, or a link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Linked<'a> {
    Text(&'a str),
    /// `[label](url)`, or an address written as it is (`label` is `None`).
    Link {
        source: &'a str,
        label: Option<&'a str>,
        url: &'a str,
    },
}

/// Whether `url` is an address a link can go to: `https://…`,
/// `mailto:…`, `www.…`, or another scheme followed by `//`.
pub fn is_url(url: &str) -> bool {
    if url.is_empty() || url.chars().any(char::is_whitespace) {
        return false;
    }
    if url.starts_with("www.") || url.starts_with("mailto:") || url.starts_with("doi:") {
        return true;
    }
    url.split_once("://").is_some_and(|(scheme, rest)| {
        !rest.is_empty()
            && scheme.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
            && scheme.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    })
}

/// Where a link's address goes in a document: `www.` gets its `https://`.
pub fn link_target(url: &str) -> String {
    if url.starts_with("www.") {
        format!("https://{url}")
    } else {
        url.to_string()
    }
}

/// Splits text (outside formulas: one part of [`notes`] and of the
/// formulas) at its links: `[label](url)`, and addresses written as they
/// are (`https://…`, `www.…`), without the punctuation that ends a
/// sentence.
pub fn links(text: &str) -> Vec<Linked<'_>> {
    let mut out = vec![];
    let mut start = 0;
    let mut i = 0;
    while i < text.len() {
        if !text.is_char_boundary(i) {
            i += 1;
            continue;
        }
        let rest = &text[i..];
        let found = if let Some(inner) = rest.strip_prefix('[') {
            // `[label](url)`: the label on one line, the address whole.
            inner.find(']').and_then(|close| {
                let label = &inner[..close];
                let after = &inner[close + 1..];
                let url = after.strip_prefix('(')?.split(')').next()?;
                let ok = !label.trim().is_empty() && !label.contains(['\n', '[']) && is_url(url.trim());
                let len = 1 + close + 1 + 1 + url.len() + 1;
                (ok && after.len() > url.len() + 1).then(|| Linked::Link {
                    source: &text[i..i + len],
                    label: Some(label),
                    url: url.trim(),
                })
            })
        } else if (rest.starts_with("https://") || rest.starts_with("http://") || rest.starts_with("www."))
            && !text[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric() || matches!(c, '/' | '.' | '@'))
        {
            let mut end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            // Not the punctuation after it, nor a closing bracket it does not open.
            while end > 0 {
                let last = rest[..end].chars().next_back().unwrap_or(' ');
                let unopened = rest[..end].matches(')').count() > rest[..end].matches('(').count();
                let trailing = matches!(last, '.' | ',' | ';' | ':' | '!' | '?' | '"' | '\'' | ']' | '}')
                    || (last == ')' && unopened);
                if !trailing {
                    break;
                }
                end -= last.len_utf8();
            }
            let url = &rest[..end];
            (is_url(url) && (!url.starts_with("www.") || url[4..].contains('.'))).then_some(Linked::Link {
                source: url,
                label: None,
                url,
            })
        } else {
            None
        };
        match found {
            Some(link) => {
                let Linked::Link { source, .. } = link else { unreachable!() };
                if start < i {
                    out.push(Linked::Text(&text[start..i]));
                }
                out.push(link);
                i += source.len();
                start = i;
            }
            None => i += 1,
        }
    }
    if start < text.len() {
        out.push(Linked::Text(&text[start..]));
    }
    out
}

fn runs_text(runs: &[Run]) -> String {
    runs.iter().map(|r| r.text.as_str()).collect()
}

impl Block {
    /// The text a caret moves in: the runs' text for headings, paragraphs
    /// and list items, the source of an equation or of raw markup, the
    /// caption of a figure (then each of its panels', a line break before
    /// each) or of a listing. A table's is its caption, then its cells row
    /// by row: a line break before each row, a tab between two cells (see
    /// [`Block::pieces`]).
    pub fn text(&self) -> String {
        match &self.kind {
            BlockKind::Heading { runs, .. }
            | BlockKind::ListItem { runs, .. }
            | BlockKind::Theorem { runs, .. }
            | BlockKind::Quote { runs }
            | BlockKind::Styled { runs, .. } => runs_text(runs),
            BlockKind::Paragraph(p) => p.text(),
            BlockKind::Equation { source, .. } => source.clone(),
            BlockKind::Figure { caption, panels, .. } => {
                let mut text = runs_text(caption);
                for panel in panels {
                    text.push('\n');
                    text.push_str(&runs_text(&panel.caption));
                }
                text
            }
            BlockKind::Code { caption, .. } => runs_text(caption),
            BlockKind::Table { rows, caption, .. } => {
                let mut text = runs_text(caption);
                for row in rows {
                    for (c, cell) in row.iter().enumerate() {
                        text.push(if c == 0 { '\n' } else { '\t' });
                        cell.iter().for_each(|r| text.push_str(&r.text));
                    }
                }
                text
            }
            BlockKind::Raw { typst, .. } => typst.clone(),
        }
    }

    /// The pieces of the block's text, each as where it starts in
    /// [`Block::text`] and its length in characters: one for most blocks;
    /// for a table its caption, then each cell. Between two pieces stands
    /// one character that belongs to none: text is never typed across it.
    pub fn pieces(&self) -> Vec<(usize, usize)> {
        let len = |runs: &[Run]| runs.iter().map(|r| r.text.chars().count()).sum::<usize>();
        match &self.kind {
            BlockKind::Table { rows, caption, .. } => {
                let mut out = vec![(0, len(caption))];
                let mut at = out[0].1;
                for cell in rows.iter().flatten() {
                    out.push((at + 1, len(cell)));
                    at += 1 + len(cell);
                }
                out
            }
            BlockKind::Figure { caption, panels, .. } => {
                let mut out = vec![(0, len(caption))];
                let mut at = out[0].1;
                for panel in panels {
                    out.push((at + 1, len(&panel.caption)));
                    at += 1 + len(&panel.caption);
                }
                out
            }
            _ => vec![(0, self.text().chars().count())],
        }
    }

    /// For a place in the caption of a figure's panel: the panel.
    pub fn panel_at(&self, offset: usize) -> Option<usize> {
        let BlockKind::Figure { panels, .. } = &self.kind else { return None };
        self.piece_at(offset).0.checked_sub(1).filter(|k| *k < panels.len())
    }

    /// The labels of the block: its own, then its panels'.
    pub fn labels(&self) -> Vec<&str> {
        let mut out = vec![self.label()];
        if let BlockKind::Figure { panels, .. } = &self.kind {
            out.extend(panels.iter().map(|p| p.label.as_str()));
        }
        out.retain(|l| !l.is_empty());
        out
    }

    /// The piece of [`Block::pieces`] that holds `offset`: its index, its
    /// start and its length.
    pub fn piece_at(&self, offset: usize) -> (usize, usize, usize) {
        let pieces = self.pieces();
        let k = pieces.iter().rposition(|(start, _)| *start <= offset).unwrap_or(0);
        (k, pieces[k].0, pieces[k].1)
    }

    /// For a place in a cell of a table: its row and its column.
    pub fn cell_at(&self, offset: usize) -> Option<(usize, usize)> {
        let BlockKind::Table { rows, .. } = &self.kind else { return None };
        let mut k = self.piece_at(offset).0.checked_sub(1)?;
        for (r, row) in rows.iter().enumerate() {
            if k < row.len() {
                return Some((r, k));
            }
            k -= row.len();
        }
        None
    }

    /// Where the text of a table's cell starts, and its length.
    pub fn cell_piece(&self, row: usize, column: usize) -> Option<(usize, usize)> {
        let BlockKind::Table { rows, .. } = &self.kind else { return None };
        if column >= rows.get(row)?.len() {
            return None;
        }
        let k = rows[..row].iter().map(Vec::len).sum::<usize>() + column;
        self.pieces().get(k + 1).copied()
    }

    /// Whether the block is on a page of its own turned sideways.
    pub fn landscape(&self) -> bool {
        matches!(self.kind, BlockKind::Figure { landscape: true, .. } | BlockKind::Table { landscape: true, .. })
    }

    /// Whether the block goes across the columns of a two-column page.
    pub fn wide(&self) -> bool {
        matches!(self.kind, BlockKind::Figure { wide: true, .. } | BlockKind::Table { wide: true, .. })
    }

    /// The runs of that text, when the block has styled text.
    pub fn runs(&self) -> Option<&[Run]> {
        match &self.kind {
            BlockKind::Heading { runs, .. }
            | BlockKind::ListItem { runs, .. }
            | BlockKind::Theorem { runs, .. }
            | BlockKind::Quote { runs }
            | BlockKind::Styled { runs, .. } => Some(runs),
            BlockKind::Paragraph(p) => Some(&p.runs),
            BlockKind::Figure { caption, .. } | BlockKind::Table { caption, .. } | BlockKind::Code { caption, .. } => {
                Some(caption)
            }
            BlockKind::Equation { .. } | BlockKind::Raw { .. } => None,
        }
    }

    /// What `@label` refers to the block by; empty for none.
    pub fn label(&self) -> &str {
        match &self.kind {
            BlockKind::Heading { label, .. }
            | BlockKind::Equation { label, .. }
            | BlockKind::Figure { label, .. }
            | BlockKind::Table { label, .. }
            | BlockKind::Code { label, .. }
            | BlockKind::Theorem { label, .. } => label,
            _ => "",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Paper {
    #[serde(default = "version")]
    pub version: u32,
    #[serde(default)]
    pub meta: Meta,
    #[serde(default)]
    pub layout: Layout,
    /// Typst code every formula starts with (the document's own notations).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub math_preamble: String,
    /// The bibliography `@key` cites from (a file of the folder's `typst/`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bibliography: Option<Bibliography>,
    /// How the document uses its notation file (`notations.toml`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notations: Option<NotationUse>,
    #[serde(default)]
    pub blocks: Vec<Block>,
    /// Comments on passages of the text: notes of review, not printed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<Comment>,
    /// The next block's id.
    #[serde(default)]
    pub next_id: u64,
}

/// A comment on a passage of the text, as a reviewer writes in the margin:
/// never printed, kept in the title block of `paper.md`, exchanged with
/// Word as its comments. The passage is found by its text (`quote`, the
/// `occurrence`th time it occurs, from 0), so edits elsewhere leave it in
/// place; when its own words change, the comment is kept, detached.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Comment {
    pub quote: String,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub occurrence: usize,
    #[serde(default)]
    pub text: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub author: String,
    /// When it was written, as ISO 8601 (`2026-12-06T09:30:00Z`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub date: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub replies: Vec<Reply>,
    /// Done with: shown apart.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub resolved: bool,
}

/// An answer to a comment.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Reply {
    #[serde(default)]
    pub text: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub author: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub date: String,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

fn version() -> u32 {
    PAPER_VERSION
}

impl Default for Paper {
    fn default() -> Self {
        Self {
            version: PAPER_VERSION,
            meta: Meta::default(),
            layout: Layout::default(),
            math_preamble: String::new(),
            bibliography: None,
            notations: None,
            blocks: vec![],
            comments: vec![],
            next_id: 1,
        }
    }
}

impl Paper {
    /// The numbers of the numbered list items, read from a file as their
    /// `start`, kept only where they do not follow the item before: the
    /// next number at their level, the levels counted as `paper.md` does.
    pub fn tidy_list_starts(&mut self) {
        let mut numbers: Vec<u32> = vec![];
        for block in &mut self.blocks {
            let BlockKind::ListItem { level, ordered, start, .. } = &mut block.kind else {
                numbers.clear();
                continue;
            };
            let level = usize::from(*level);
            numbers.resize(level + 1, 0);
            let next = numbers[level] + 1;
            numbers[level] = match (*ordered, *start) {
                (false, _) => 0,
                (true, Some(n)) if n > 0 && n != next => n,
                (true, _) => {
                    *start = None;
                    next
                }
            };
            if !*ordered {
                *start = None;
            }
        }
    }

    /// Adds a block at the end; returns its id.
    pub fn push(&mut self, kind: BlockKind) -> u64 {
        let id = self.next_id.max(self.blocks.iter().map(|b| b.id + 1).max().unwrap_or(1));
        self.next_id = id + 1;
        self.blocks.push(Block { id, kind });
        id
    }

    pub fn heading(&mut self, level: u8, text: &str) -> u64 {
        self.push(BlockKind::Heading {
            level,
            runs: vec![Run::plain(text)],
            numbered: true,
            label: String::new(),
            appendix: false,
        })
    }

    pub fn paragraph(&mut self, text: &str) -> u64 {
        self.push(BlockKind::Paragraph(Paragraph::plain(text)))
    }

    pub fn equation(&mut self, source: &str, label: &str) -> u64 {
        self.push(BlockKind::Equation { source: source.into(), numbered: true, label: label.into() })
    }

    /// The index of the block where the appendices start: the first
    /// section marked so. The sections from there on are lettered.
    pub fn appendix_start(&self) -> Option<usize> {
        self.blocks.iter().position(|b| matches!(b.kind, BlockKind::Heading { level: 1, appendix: true, .. }))
    }

    /// The index of the block where the main matter starts when the front
    /// matter is numbered in roman numerals: the first level 1 heading that
    /// is numbered (and is not an appendix).
    pub fn main_matter_start(&self) -> Option<usize> {
        if !self.layout.roman_front_matter {
            return None;
        }
        self.blocks
            .iter()
            .position(|b| matches!(b.kind, BlockKind::Heading { level: 1, numbered: true, appendix: false, .. }))
    }

    /// The paragraph styles of the document's own: the functions of its
    /// Typst definitions that take one argument, the text.
    pub fn paragraph_styles(&self) -> Vec<String> {
        paragraph_styles(&self.math_preamble)
    }

    /// The labels of the document's blocks, in order.
    pub fn labels(&self) -> Vec<&str> {
        self.blocks.iter().flat_map(Block::labels).collect()
    }

    /// A document to try things on: a title block, sections, lists, maths,
    /// an equation with a reference to it, a table; `sections` sections of
    /// a few paragraphs each (about one page for two sections).
    pub fn sample(sections: usize) -> Paper {
        let meta = Meta {
            title: "Waves in a tank".into(),
            authors: vec![
                Author { name: "Ada Lovelace".into(), affiliations: vec![0], email: "ada@example.org".into(), corresponding: true },
                Author { name: "Joseph Fourier".into(), affiliations: vec![0, 1], ..Default::default() },
            ],
            affiliations: vec!["Department of Waves, University of Somewhere".into(), "Institute of Heat".into()],
            abstract_text: "We measure how fast waves travel in a tank, from shallow to deep water, and compare with the dispersion relation $omega^2 = g k tanh(k h)$.".into(),
            keywords: vec!["surface waves".into(), "dispersion".into()],
            language: "en".into(),
            ..Default::default()
        };
        let mut p = Paper { meta, ..Default::default() };
        let text = "In shallow water the speed depends on depth only, $c = sqrt(g h)$, while in deep water it depends on the wavelength. Long waves feel the bottom first, and a tank of finite depth shows both regimes as the frequency of the wavemaker is raised. ";
        for s in 0..sections {
            p.heading(1, &format!("Section {}", s + 1));
            p.paragraph(&text.repeat(3));
            p.heading(2, "Method");
            p.paragraph(&text.repeat(2));
            p.push(BlockKind::ListItem {
                level: 0,
                ordered: false,
                runs: vec![Run::plain("a wavemaker at one end;")],
                start: None,
            });
            p.push(BlockKind::ListItem {
                level: 0,
                ordered: false,
                runs: vec![Run::plain("probes every metre, see @eq:dispersion.")],
                start: None,
            });
            if s == 0 {
                p.equation("omega^2 = g k tanh(k h)", "eq:dispersion");
                p.push(BlockKind::Table {
                    align: vec![],
                    rows: vec![
                        vec![vec![Run::plain("Depth (cm)")], vec![Run::plain("Speed (m/s)")]],
                        vec![vec![Run::plain("2")], vec![Run::plain("0.44")]],
                        vec![vec![Run::plain("10")], vec![Run::plain("0.99")]],
                    ],
                    header: true,
                    caption: vec![Run::plain("Measured speeds.")],
                    label: "tab:speeds".into(),
                    spans: vec![],
                    widths: vec![],
                    landscape: false,
                    wide: false,
                });
            } else {
                p.equation("c = sqrt(g h)", "");
            }
            p.paragraph(&text.repeat(4));
        }
        p
    }
}

/// The functions of Typst definitions that take one positional argument
/// (`#let note(body) = …`): the paragraph styles they define.
pub fn paragraph_styles(definitions: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for line in definitions.lines() {
        let line = line.trim_start();
        let Some(rest) = line.strip_prefix("#let ").or_else(|| line.strip_prefix("let ")) else { continue };
        let rest = rest.trim_start();
        let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '-').collect();
        let Some(params) = rest[name.len()..].strip_prefix('(').and_then(|r| r.split_once(')')).map(|(p, _)| p) else {
            continue;
        };
        let one = !params.trim().is_empty() && !params.contains([',', ':', '.']);
        if is_style_name(&name) && one && !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

/// Gives the paragraph styles a document read from elsewhere uses a
/// definition when they have none: a block, plain, to be given a look.
/// A style that more paragraphs are in than in no style is the text's
/// own: its paragraphs are plain. Character styles get a function giving
/// the text as it is. Returns the styles defined.
pub fn define_styles(paper: &mut Paper) -> Vec<String> {
    let plain = paper.blocks.iter().filter(|b| matches!(b.kind, BlockKind::Paragraph(_))).count();
    let mut counts: Vec<(String, usize)> = vec![];
    for block in &paper.blocks {
        if let BlockKind::Styled { style, .. } = &block.kind {
            match counts.iter_mut().find(|(s, _)| s == style) {
                Some((_, n)) => *n += 1,
                None => counts.push((style.clone(), 1)),
            }
        }
    }
    for block in &mut paper.blocks {
        if let BlockKind::Styled { style, runs } = &mut block.kind {
            if counts.iter().any(|(s, n)| s == style && *n > plain) {
                block.kind = BlockKind::Paragraph(Paragraph { runs: std::mem::take(runs), ..Default::default() });
            }
        }
    }
    let defined = paper.paragraph_styles();
    let mut added = vec![];
    for (style, n) in counts {
        if n <= plain && !defined.contains(&style) {
            if !paper.math_preamble.is_empty() && !paper.math_preamble.ends_with('\n') {
                paper.math_preamble.push('\n');
            }
            paper.math_preamble.push_str(&format!("#let {style}(body) = block(body)\n"));
            added.push(style);
        }
    }
    // Character styles: the text as it is, until defined.
    let mut chars: Vec<String> = vec![];
    for run in paper.blocks.iter().filter_map(Block::runs).flatten() {
        if let Some(style) = &run.style {
            if !chars.contains(style) {
                chars.push(style.clone());
            }
        }
    }
    let defined = paper.paragraph_styles();
    for style in chars {
        if !defined.contains(&style) {
            if !paper.math_preamble.is_empty() && !paper.math_preamble.ends_with('\n') {
                paper.math_preamble.push('\n');
            }
            paper.math_preamble.push_str(&format!("#let {style}(it) = it\n"));
            added.push(style);
        }
    }
    added
}

/// Whether a name can be a paragraph style: a Typst identifier, which
/// LaTeX takes as an environment and Word as a style.
pub fn is_style_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic()) && chars.all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// A name from elsewhere (a Word style, `Intense Note`) as a paragraph
/// style's (`intense-note`); empty when nothing is left.
pub fn style_name(name: &str) -> String {
    let mut out = String::new();
    for c in name.trim().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-').trim_start_matches(|c: char| c.is_ascii_digit() || c == '-');
    out.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_and_columns_are_inserted_and_removed_around_merges() {
        let cell = |t: &str| vec![Run::plain(t)];
        let mut rows = vec![vec![cell("a"), cell("b"), cell("c")], vec![cell("d"), cell("e"), cell("f")]];
        let mut spans = vec![Span::parse("A1:B1").unwrap(), Span::parse("C1:C2").unwrap()];
        insert_line(&mut rows, &mut spans, 1, true);
        assert_eq!(spans, [Span::parse("A1:C1").unwrap(), Span::parse("D1:D2").unwrap()]);
        assert_eq!(rows[1].len(), 4);
        insert_line(&mut rows, &mut spans, 0, false);
        assert_eq!(spans, [Span::parse("A2:C2").unwrap(), Span::parse("D2:D3").unwrap()]);
        assert!(remove_line(&mut rows, &mut spans, 2, false));
        assert_eq!(spans, [Span::parse("A2:C2").unwrap()]);
        assert!(remove_line(&mut rows, &mut spans, 0, true));
        assert_eq!(spans, [Span::parse("A2:B2").unwrap()]);
        let text = |r: usize, c: usize| rows[r][c].iter().map(|r| r.text.as_str()).collect::<String>();
        assert_eq!((rows.len(), text(1, 0), text(1, 2)), (2, String::new(), "c".to_string()));
        assert!(!remove_line(&mut rows, &mut spans, 5, false));
    }

    #[test]
    fn cells_are_merged_and_split() {
        let cell = |t: &str| vec![Run::plain(t)];
        let mut rows = vec![vec![cell("a"), cell("b"), cell("c")], vec![cell("d"), cell(""), cell("f")]];
        let mut spans = vec![Span::parse("C1:C2").unwrap()];
        assert!(!merge_cells(&mut rows, &mut spans, Span::parse("A1:A1").unwrap()));
        assert!(merge_cells(&mut rows, &mut spans, Span::parse("A1:B2").unwrap()));
        assert_eq!(spans, [Span::parse("A1:B2").unwrap(), Span::parse("C1:C2").unwrap()]);
        let text = |r: usize, c: usize| rows[r][c].iter().map(|r| r.text.as_str()).collect::<String>();
        assert_eq!((text(0, 0), text(0, 1), text(1, 0)), ("a b d".into(), String::new(), String::new()));
        // A merge over another takes it in.
        assert!(merge_cells(&mut rows, &mut spans, Span::parse("B2:C2").unwrap()));
        assert_eq!(spans, [Span::parse("A1:C2").unwrap()]);
        assert!(split_cells(&mut spans, 1, 2));
        assert!(spans.is_empty());
        // A table made smaller cuts its merges.
        let fitted = fit_spans(&[Span::parse("A1:C3").unwrap(), Span::parse("D1:D2").unwrap()], 2, 3);
        assert_eq!(fitted, [Span::parse("A1:C2").unwrap()]);
    }

    #[test]
    fn spans_are_ranges_and_stand_in_their_table() {
        let span = Span { row: 1, column: 0, rows: 2, columns: 27 };
        assert_eq!(span.range(), "A2:AA3");
        assert_eq!(Span::parse("AA3:a2"), Some(span));
        assert_eq!(Span::parse("A0:B1"), None);
        assert!(span.covers(2, 26) && !span.covers(1, 0) && span.contains(1, 0) && !span.contains(3, 0));
        let one = Span { row: 0, column: 0, rows: 1, columns: 1 };
        let wide = Span { row: 0, column: 0, rows: 1, columns: 2 };
        let over = Span { row: 0, column: 1, rows: 2, columns: 1 };
        let out = Span { row: 2, column: 0, rows: 2, columns: 1 };
        let low = Span { row: 1, column: 1, rows: 2, columns: 1 };
        assert_eq!(tidy_spans(&[low, one, wide, over, out], 3, 2), [wide, low]);
    }

    #[test]
    fn links_in_the_text() {
        use super::Linked::{Link, Text};
        assert_eq!(
            links("See [the site](https://x.org/a_(b)) and https://y.org/p?q=1. Or (www.z.com), me@w.org."),
            [
                Text("See "),
                Link { source: "[the site](https://x.org/a_(b)", label: Some("the site"), url: "https://x.org/a_(b" },
                Text(") and "),
                Link { source: "https://y.org/p?q=1", label: None, url: "https://y.org/p?q=1" },
                Text(". Or ("),
                Link { source: "www.z.com", label: None, url: "www.z.com" },
                Text("), me@w.org."),
            ]
        );
        // Not links: brackets of text, an address of nothing.
        assert_eq!(links("[a] (b) [c](not a url) http://"), [Text("[a] (b) [c](not a url) http://")]);
        assert_eq!(
            links("[mail](mailto:a@b.org)")[0],
            Link { source: "[mail](mailto:a@b.org)", label: Some("mail"), url: "mailto:a@b.org" }
        );
        assert_eq!(link_target("www.z.com"), "https://www.z.com");
        assert!(is_url("doi:10.1/x") && !is_url("x y://z") && !is_url("1a://b"));
    }

    #[test]
    fn the_lists_of_notations_are_recognised() {
        assert_eq!(notation_list(NOMENCLATURE_TYPST), Some((true, None)));
        assert_eq!(notation_list(" #notation-acronyms(title: none) "), Some((false, Some(String::new()))));
        assert_eq!(notation_list("#notation-nomenclature(title: [Symbols])"), Some((true, Some("Symbols".into()))));
        for other in ["#notation-nomenclature(columns: 2)", "#rect()", "#notation-acronyms(title: [a [b]])"] {
            assert_eq!(notation_list(other), None, "{other}");
        }
    }

    #[test]
    fn tables_of_contents_are_recognised() {
        for kind in [Contents::Sections, Contents::Figures, Contents::Tables] {
            for title in [None, Some(""), Some("Inhalt")] {
                let BlockKind::Raw { typst, latex } = kind.block(title, "fr") else { panic!() };
                let expected = match (kind, title) {
                    (Contents::Sections, None) => None,
                    (_, None) => Some(kind.title("fr").to_string()),
                    (_, Some(t)) => Some(t.to_string()),
                };
                assert_eq!(contents_list(&typst), Some((kind, expected)), "{typst}");
                assert_eq!(latex, kind.latex());
            }
        }
        assert_eq!(contents_list("#outline()"), Some((Contents::Sections, None)));
        assert_eq!(contents_list("#outline(depth: 2)"), None);
        assert_eq!(contents_list("#outline(target: heading.where(level: 1))"), None);
        assert_eq!(Contents::Figures.title("de-CH"), "Abbildungsverzeichnis");
    }

    #[test]
    fn footnotes_are_found_outside_formulas() {
        assert_eq!(
            notes("a^[one [x] $]$] b $^[$ c^[two]"),
            [(false, "a"), (true, "^[one [x] $]$]"), (false, " b $^[$ c"), (true, "^[two]")]
        );
        assert_eq!(notes("no ^[end"), [(false, "no ^[end")]);
        assert_eq!(notes(""), []);
    }

    #[test]
    fn a_paper_round_trips_as_json() {
        let paper = Paper::sample(2);
        assert_eq!(paper.labels(), ["eq:dispersion", "tab:speeds"]);
        let json = serde_json::to_string_pretty(&paper).unwrap();
        assert!(json.contains(r#""type": "heading""#) && json.contains(r#""type": "equation""#), "{json}");
        assert_eq!(serde_json::from_str::<Paper>(&json).unwrap(), paper);
        assert_eq!(
            paper.blocks.iter().find(|b| b.label() == "eq:dispersion").unwrap().text(),
            "omega^2 = g k tanh(k h)"
        );
    }
}

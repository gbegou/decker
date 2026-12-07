//! The document as Markdown: its save format, `paper.md`.
//!
//! Readable and diff-friendly, in Markdown's clothes rather than
//! rule-abiding Markdown: maths is in Typst syntax.
//!
//! The file starts with a front matter in TOML between two `+++` lines
//! (the title block, the layout where it differs from the default one,
//! the maths preamble, the bibliography, the notations), then holds the
//! blocks, separated by blank lines:
//!
//! - `## Title {- #sec:label}`: a heading, `{-}` when unnumbered,
//!   `{.appendix}` where the appendices start;
//! - a line of text: a paragraph, after a line `{align=center}` when it
//!   has properties of its own;
//! - `- text`, `1. text`: list items, two spaces deeper per level;
//! - `$$ source $$ {#eq:label}`: a display equation, its source on lines
//!   of its own between two `$$` lines when it has several;
//! - `![caption](file){#fig:label width=60%}`: a figure;
//! - a pipe table, then `Table: caption {#tab:label}`;
//! - `::: {.theorem #thm:label name="Stokes"}`, the text, then `:::`: a
//!   theorem-like block (`.lemma`, `.definition`, `.proof`…);
//! - a fenced block ```` ```typst ````, then maybe its ```` ```latex ````
//!   counterpart: raw markup;
//! - a fenced block of another language (```` ```python ````, ```` ```text ````
//!   for plain text, ```` ```{.latex} ```` for a listing of LaTeX), then maybe
//!   `Listing: caption {#lst:label}`: a listing.
//!
//! In a text, `**bold**`, `*italic*`, and `[text]{color=#FF0000 size=14
//! font="Fira Sans"}` for the other styles (also `underline`, `strike`,
//! `sup`, `sub`, `smallcaps` and pandoc's `.mark`, highlighted); `$…$` is maths and is left as
//! it is; elsewhere a backslash makes the next character plain text.
//!
//! Block ids are not saved: reading numbers the blocks from 1.

use serde::Serialize;
use toml::{Table, Value};

use super::{BlockKind, Layout, Meta, Panel, Paper, Span};
use crate::model::{Align, Color, Paragraph, Revision, RevisionKind, Run, Script};

/// The line that opens and closes the front matter.
const FRONT: &str = "+++";
/// The schema version of a file that does not give one.
const UNVERSIONED: u32 = 1;
/// The keys of the title block in the order they are written; the others
/// follow.
const META_ORDER: [&str; 6] = ["title", "date", "language", "keywords", "affiliations", "abstract"];
/// The characters a backslash is written before in quoted attribute
/// values and file names, so that no reader of a line takes them for
/// markup.
const QUOTED: &str = "\"\\$|*{}[]()";

// ---------------------------------------------------------------- writing

/// The document's Markdown text.
pub fn to_markdown(paper: &Paper) -> String {
    let mut out = format!("{FRONT}\n{}{FRONT}\n", front_matter(paper));
    let blocks = &paper.blocks;
    // The indent per level and the numbers of the list being written.
    let mut unit = 2;
    let mut numbers: Vec<usize> = vec![];
    for (i, block) in blocks.iter().enumerate() {
        let level_of = |k: &BlockKind| match k {
            BlockKind::ListItem { level, .. } => Some(*level as usize),
            _ => None,
        };
        let in_list = i > 0 && level_of(&blocks[i - 1].kind).is_some();
        match &block.kind {
            BlockKind::ListItem { level, ordered, runs, start } => {
                if !in_list {
                    out.push('\n');
                    numbers.clear();
                    // Levels that are all even would read as a list
                    // indented by four spaces: write it so.
                    let levels: Vec<usize> = blocks[i..].iter().map_while(|b| level_of(&b.kind)).collect();
                    unit = if levels.iter().all(|l| l % 2 == 0) && levels.iter().any(|l| *l > 0) { 4 } else { 2 };
                }
                let level = *level as usize;
                numbers.resize(level + 1, 0);
                numbers[level] = match (ordered, start) {
                    (false, _) => 0,
                    (true, Some(n)) => *n as usize,
                    (true, None) => numbers[level] + 1,
                };
                let marker = if *ordered { format!("{}.", numbers[level]) } else { "-".to_string() };
                out.push_str(&" ".repeat(unit * level));
                out.push_str(&marker);
                push_after_space(&mut out, &line_text(runs));
                out.push('\n');
            }
            kind => {
                out.push('\n');
                write_block(&mut out, kind);
            }
        }
    }
    out
}

fn push_after_space(out: &mut String, text: &str) {
    if !text.is_empty() {
        out.push(' ');
        out.push_str(text);
    }
}

fn write_block(out: &mut String, kind: &BlockKind) {
    match kind {
        BlockKind::Heading { level, runs, numbered, label, appendix } => {
            let plain = (1..=6).contains(level);
            out.push_str(&"#".repeat(if plain { *level as usize } else { 1 }));
            push_after_space(out, &inline(runs, ""));
            let mut attrs = numbering_attrs(*numbered, label);
            if *appendix {
                attrs.push(".appendix".into());
            }
            if !plain {
                attrs.push(format!("level={level}"));
            }
            push_attrs(out, &attrs);
            out.push('\n');
        }
        BlockKind::Paragraph(p) => {
            let mut attrs = vec![];
            if p.align != Align::default() {
                attrs.push(format!("align={}", align_name(p.align)));
            }
            if let Some(bullet) = p.bullet {
                attrs.push(format!("bullet={bullet}"));
            }
            if !attrs.is_empty() || p.runs.is_empty() {
                out.push_str(&format!("{{{}}}\n", attrs.join(" ")));
            }
            if !p.runs.is_empty() {
                out.push_str(&guard_line(line_text(&p.runs)));
                out.push('\n');
            }
        }
        BlockKind::ListItem { .. } => {}
        BlockKind::Equation { source, numbered, label } => {
            let mut attrs = numbering_attrs(*numbered, label);
            let lines = source.contains('\n');
            if source.contains('\r') || (lines && source.split('\n').any(|l| l.contains("$$"))) {
                // Nothing the `$$` lines can hold as it is.
                out.push_str("$$ $$");
                attrs.push(attr("source", source));
            } else if lines {
                out.push_str(&format!("$$\n{source}\n$$"));
            } else {
                out.push_str(&format!("$$ {source} $$"));
            }
            push_attrs(out, &attrs);
            out.push('\n');
        }
        BlockKind::Figure { src, caption, label, width, panels, alt, landscape, wide, crop } => {
            let mut attrs = numbering_attrs(true, label);
            if let Some(crop) = crop {
                let points: Vec<String> = crop.iter().map(|v| format!("{v}")).collect();
                attrs.push(attr("trim", &points.join(" ")));
            }
            if *landscape {
                attrs.push("landscape".into());
            }
            if *wide {
                attrs.push("wide".into());
            }
            if !alt.is_empty() {
                attrs.push(attr("fig-alt", alt));
            }
            if let Some(width) = width {
                let percent = format!("{}", width * 100.0);
                if percent.parse::<f64>().map(|p| p / 100.0) == Ok(*width) {
                    attrs.push(format!("width={percent}%"));
                } else {
                    attrs.push(format!("width={width}"));
                }
            }
            if !panels.is_empty() {
                // Panels: a div of pictures, then the caption of the whole
                // (as pandoc-crossref reads subfigures).
                attrs.insert(0, ".subfigures".into());
                out.push_str(&format!("::: {{{}}}\n", attrs.join(" ")));
                for panel in panels {
                    out.push_str(&format!("![{}]({})", inline(&panel.caption, "[]"), quoted(&panel.src)));
                    let attrs = numbering_attrs(true, &panel.label);
                    if !attrs.is_empty() {
                        out.push_str(&format!("{{{}}}", attrs.join(" ")));
                    }
                    out.push('\n');
                }
                if !caption.is_empty() {
                    out.push('\n');
                    out.push_str(&guard_line(line_text(caption)));
                    out.push('\n');
                }
                out.push_str(":::\n");
                return;
            }
            out.push_str(&format!("![{}]({})", inline(caption, "[]"), quoted(src)));
            if !attrs.is_empty() {
                out.push_str(&format!("{{{}}}", attrs.join(" ")));
            }
            out.push('\n');
        }
        BlockKind::Table { rows, header, align, spans, widths, caption, label, landscape, wide } => {
            write_rows(out, rows, *header, align);
            let mut attrs = numbering_attrs(true, label);
            if *landscape {
                attrs.push("landscape".into());
            }
            if *wide {
                attrs.push("wide".into());
            }
            if rows.is_empty() && !header {
                attrs.push("noheader".into());
            }
            // Without a header, no rule says how the columns are aligned.
            if !align.is_empty() && (!header || rows.is_empty()) {
                attrs.push(format!("align={}", align.iter().map(|a| align_letter(*a)).collect::<String>()));
            }
            // Merged cells, as ranges: `span=A1:B1,C2:C3`.
            if !spans.is_empty() {
                attrs.push(format!("span={}", spans.iter().map(Span::range).collect::<Vec<_>>().join(",")));
            }
            // The widths of the columns: `widths=30%,auto,20%`.
            if !widths.is_empty() {
                let each: Vec<String> = widths
                    .iter()
                    .map(|w| if *w > 0.0 { format!("{}%", (w * 1000.0).round() / 10.0) } else { "auto".into() })
                    .collect();
                attrs.push(format!("widths={}", each.join(",")));
            }
            if rows.is_empty() || !caption.is_empty() || !attrs.is_empty() {
                out.push_str("Table:");
                push_after_space(out, &inline(caption, ""));
                push_attrs(out, &attrs);
                out.push('\n');
            }
        }
        BlockKind::Code { source, language, caption, label } => {
            // A fence of these languages holds raw markup: a listing of them is `{.latex}`.
            let info = match language.as_str() {
                "" => "text".to_string(),
                "typst" | "latex" | "tex" | "text" => format!("{{.{language}}}"),
                _ => language.clone(),
            };
            write_fence(out, &info, source);
            let attrs = numbering_attrs(true, label);
            if !caption.is_empty() || !attrs.is_empty() {
                out.push_str("Listing:");
                push_after_space(out, &inline(caption, ""));
                push_attrs(out, &attrs);
                out.push('\n');
            }
        }
        // Each line after `> `, as Markdown quotes.
        BlockKind::Quote { runs } => {
            out.push_str("> ");
            out.push_str(&line_text(runs));
            out.push('\n');
        }
        // Its text in a div of the style, as pandoc writes Word's styles.
        BlockKind::Styled { style, runs } => {
            out.push_str(&format!("::: {{{}}}\n", attr("custom-style", style)));
            if !runs.is_empty() {
                out.push_str(&guard_line(line_text(runs)));
                out.push('\n');
            }
            out.push_str(":::\n");
        }
        BlockKind::Theorem { kind, name, runs, label } => {
            let mut attrs = vec![format!(".{kind}")];
            attrs.extend(numbering_attrs(true, label));
            if !name.is_empty() {
                attrs.push(attr("name", name));
            }
            out.push_str(&format!("::: {{{}}}\n", attrs.join(" ")));
            if !runs.is_empty() {
                out.push_str(&guard_line(line_text(runs)));
                out.push('\n');
            }
            out.push_str(":::\n");
        }
        BlockKind::Raw { typst, latex } => {
            write_fence(out, "typst", typst);
            if !latex.is_empty() {
                write_fence(out, "latex", latex);
            }
        }
    }
}

/// `-` when unnumbered, and the label.
fn numbering_attrs(numbered: bool, label: &str) -> Vec<String> {
    let mut attrs = vec![];
    if !numbered {
        attrs.push("-".to_string());
    }
    if bare(label) {
        attrs.push(format!("#{label}"));
    } else if !label.is_empty() {
        attrs.push(attr("label", label));
    }
    attrs
}

fn push_attrs(out: &mut String, attrs: &[String]) {
    if !attrs.is_empty() {
        out.push_str(&format!(" {{{}}}", attrs.join(" ")));
    }
}

/// Whether an attribute value can be written without quotes.
fn bare(value: &str) -> bool {
    !value.is_empty()
        && value.chars().all(|c| !c.is_whitespace() && !c.is_control() && c != '=' && c != '`' && !QUOTED.contains(c))
}

fn attr(key: &str, value: &str) -> String {
    if bare(value) {
        format!("{key}={value}")
    } else {
        format!("{key}=\"{}\"", quoted(value))
    }
}

/// A value with a backslash before what would end it or read as markup.
fn quoted(value: &str) -> String {
    let mut out = String::new();
    for c in value.chars() {
        match c {
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => {
                if QUOTED.contains(c) {
                    out.push('\\');
                }
                out.push(c);
            }
        }
    }
    out
}

fn align_name(align: Align) -> &'static str {
    match align {
        Align::Left => "left",
        Align::Center => "center",
        Align::Right => "right",
        Align::Justify => "justify",
    }
}

/// A column's alignment as a letter: `l`, `c`, `r`.
fn align_letter(align: Align) -> char {
    match align {
        Align::Center => 'c',
        Align::Right => 'r',
        _ => 'l',
    }
}

fn write_rows(out: &mut String, rows: &[Vec<Vec<Run>>], header: bool, align: &[Align]) {
    let mut cells: Vec<Vec<String>> = rows.iter().map(|r| r.iter().map(|c| inline(c, "|")).collect()).collect();
    // A second row of dashes would read as the rule under a header.
    if !header && cells.len() > 1 && !cells[1].is_empty() && cells[1].iter().all(|c| is_rule(c)) {
        cells[1][0].insert(0, '\\');
    }
    let columns = cells.iter().map(Vec::len).max().unwrap_or(0);
    let width = |c: usize| cells.iter().filter_map(|r| r.get(c)).map(|t| t.chars().count()).max().unwrap_or(0).max(1);
    let widths: Vec<usize> = (0..columns).map(width).collect();
    for (r, row) in cells.iter().enumerate() {
        out.push('|');
        for (c, text) in row.iter().enumerate() {
            let pad = widths[c] - text.chars().count();
            out.push_str(&format!(" {text}{} |", " ".repeat(pad)));
        }
        out.push('\n');
        if r == 0 && header {
            out.push('|');
            for (c, w) in if widths.is_empty() { &[1][..] } else { &widths[..] }.iter().enumerate() {
                let dashes = "-".repeat(w + 2);
                out.push_str(&match align.get(c) {
                    Some(Align::Center) => format!(":{}:|", &dashes[2..]),
                    Some(Align::Right) => format!("{}:|", &dashes[1..]),
                    _ => format!("{dashes}|"),
                });
            }
            out.push('\n');
        }
    }
}

/// Whether a cell is one of the rule under a table's header (`---`, `:-:`).
fn is_rule(cell: &str) -> bool {
    let dashes = cell.strip_prefix(':').unwrap_or(cell);
    let dashes = dashes.strip_suffix(':').unwrap_or(dashes);
    !dashes.is_empty() && dashes.chars().all(|c| c == '-')
}

fn write_fence(out: &mut String, language: &str, content: &str) {
    let ticks = |l: &str| l.trim_start_matches([' ', '\t']).chars().take_while(|c| *c == '`').count();
    let fence = "`".repeat(content.split('\n').map(ticks).max().unwrap_or(0).max(2) + 1);
    out.push_str(&format!("{fence}{language}\n"));
    if !content.is_empty() {
        out.push_str(content);
        out.push('\n');
    }
    out.push_str(&fence);
    out.push('\n');
}

/// A paragraph's line, with a backslash where its start would read as
/// another kind of block.
fn guard_line(mut line: String) -> String {
    let bytes = line.as_bytes();
    let ends_word = |i: usize| bytes.get(i).is_none_or(|b| *b == b' ');
    let digits = bytes.iter().take_while(|b| b.is_ascii_digit()).count();
    let bullet = (line.starts_with('-') || line.starts_with('+')) && ends_word(1);
    let at = if bullet || ["#", "|", "![", "```", ":::", ">", FRONT].iter().any(|p| line.starts_with(p)) {
        Some(0)
    } else if line.starts_with("* ") {
        Some(1)
    } else if line.starts_with("Table:") {
        Some(5)
    } else if line.starts_with("Listing:") {
        Some(7)
    } else if digits > 0 && matches!(bytes.get(digits), Some(b'.' | b')')) && ends_word(digits + 1) {
        Some(digits)
    } else {
        None
    };
    if let Some(at) = at {
        line.insert(at, '\\');
    }
    line
}

/// The text of a paragraph or of a list item, which ends its line: a
/// lone backslash stands for an empty run, what an empty paragraph has
/// when it is being typed.
fn line_text(runs: &[Run]) -> String {
    if matches!(runs, [run] if *run == Run::default()) {
        "\\".into()
    } else {
        inline(runs, "")
    }
}

/// Styled text on one line. `extra` holds the characters to escape
/// besides the usual ones, where the text is written (`|` in a table).
fn inline(runs: &[Run], extra: &str) -> String {
    let mut out = String::new();
    let (mut bold, mut italic) = (false, false);
    // The weight and slant of the previous run, when it was written
    // without brackets: the same again needs brackets to stay apart.
    let mut open = None;
    for run in runs {
        if run.bold != bold {
            out.push_str("**");
            bold = run.bold;
        }
        if run.italic != italic {
            out.push('*');
            italic = run.italic;
        }
        let mut attrs = vec![];
        if let Some(color) = run.color {
            attrs.push(format!("color={}", color.to_hex()));
        }
        if let Some(size) = run.size {
            attrs.push(format!("size={size}"));
        }
        if let Some(font) = &run.font {
            attrs.push(attr("font", font));
        }
        if let Some(style) = &run.style {
            attrs.push(attr("custom-style", style));
        }
        match run.index.as_deref() {
            Some("") => attrs.push("index".into()),
            Some(term) => attrs.push(attr("index", term)),
            None => {}
        }
        if let Some(revision) = &run.revision {
            attrs.push(match revision.kind {
                RevisionKind::Insertion => "insertion".into(),
                RevisionKind::Deletion => "deletion".into(),
            });
            if !revision.author.is_empty() {
                attrs.push(attr("author", &revision.author));
            }
            if !revision.date.is_empty() {
                attrs.push(attr("date", &revision.date));
            }
        }
        for (on, name) in [
            (run.underline, "underline"),
            (run.strike, "strike"),
            (run.script == Script::Super, "sup"),
            (run.script == Script::Sub, "sub"),
            (run.smallcaps, "smallcaps"),
            (run.highlight, ".mark"),
        ] {
            if on {
                attrs.push(name.into());
            }
        }
        let style = Some((bold, italic));
        if attrs.is_empty() && !run.math && !run.text.is_empty() && open != style {
            escape(&mut out, &run.text, extra, true);
            open = style;
            continue;
        }
        open = None;
        out.push('[');
        let dollars = format!("${}$", run.text);
        if !run.math {
            escape(&mut out, &run.text, &format!("{extra}[]"), true);
        } else if math_end(&dollars, 0) == Some(dollars.len()) {
            out.push_str(&dollars);
            attrs.push("math".into());
        } else {
            escape(&mut out, &run.text, &format!("{extra}[]"), false);
            attrs.push("math=raw".into());
        }
        out.push_str(&format!("]{{{}}}", attrs.join(" ")));
    }
    if bold {
        out.push_str("**");
    }
    if italic {
        out.push('*');
    }
    // Spaces at the ends would be trimmed with the line's.
    if out.starts_with(' ') {
        out.insert(0, '\\');
    }
    if out.ends_with(' ') {
        let before = &out[..out.len() - 1];
        if before.bytes().rev().take_while(|b| *b == b'\\').count() % 2 == 0 {
            out.insert(before.len(), '\\');
        }
    }
    out
}

/// A run's text, with a backslash before what would read as markup;
/// `$…$` is copied as it is when `maths`.
fn escape(out: &mut String, text: &str, extra: &str, maths: bool) {
    let mut i = 0;
    while let Some(c) = text[i..].chars().next() {
        match c {
            '$' if maths && math_end(text, i).is_some() => {
                let end = math_end(text, i).unwrap_or(i + 1);
                out.push_str(&text[i..end]);
                i = end;
                continue;
            }
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => {
                if matches!(c, '\\' | '*' | '{' | '$') || extra.contains(c) {
                    out.push('\\');
                }
                out.push(c);
            }
        }
        i += c.len_utf8();
    }
}

/// Where the maths opened by the `$` at `start` ends: after its closing
/// `$`. `None` when the `$` opens none: nothing closes it on the line, or
/// at once.
fn math_end(s: &str, start: usize) -> Option<usize> {
    if !s[start..].starts_with('$') {
        return None;
    }
    let mut chars = s[start + 1..].char_indices();
    let mut empty = true;
    while let Some((i, c)) = chars.next() {
        match c {
            '$' if empty => return None,
            '$' => return Some(start + 1 + i + 1),
            '\n' | '\r' => return None,
            '\\' => match chars.next() {
                Some((_, c)) if c != '\n' && c != '\r' => {}
                _ => return None,
            },
            _ => {}
        }
        empty = false;
    }
    None
}

// ----------------------------------------------------- the front matter

fn table_of<T: Serialize>(value: &T) -> Table {
    match Value::try_from(value) {
        Ok(Value::Table(table)) => table,
        _ => Table::new(),
    }
}

/// The front matter in TOML, without its `+++` lines.
fn front_matter(paper: &Paper) -> String {
    let mut top = Table::new();
    if paper.version != UNVERSIONED {
        top.insert("version".into(), Value::Integer(paper.version.into()));
    }
    let mut meta = table_of(&paper.meta);
    let authors = meta.remove("authors");
    for key in META_ORDER {
        if let Some(value) = meta.remove(key) {
            top.insert(key.into(), value);
        }
    }
    top.extend(meta);
    if !paper.math_preamble.is_empty() {
        top.insert("math_preamble".into(), Value::String(paper.math_preamble.clone()));
    }
    if let Some(authors) = authors {
        top.insert("authors".into(), authors);
    }
    let layout = table_of(&paper.layout);
    match difference(&layout, &table_of(&Layout::default())) {
        Some(changed) if changed.is_empty() => {}
        Some(changed) => {
            top.insert("layout".into(), Value::Table(changed));
        }
        // It lacks a field the default layout has: written whole.
        None => {
            let mut whole = Table::new();
            whole.insert("defaults".into(), Value::Boolean(false));
            whole.extend(layout);
            top.insert("layout".into(), Value::Table(whole));
        }
    }
    if let Some(bibliography) = &paper.bibliography {
        top.insert("bibliography".into(), Value::Table(table_of(bibliography)));
    }
    if let Some(notations) = &paper.notations {
        top.insert("notations".into(), Value::Table(table_of(notations)));
    }
    if !paper.comments.is_empty() {
        let comments = paper.comments.iter().map(|c| Value::Table(table_of(c))).collect();
        top.insert("comments".into(), Value::Array(comments));
    }
    let mut out = String::new();
    write_table(&mut out, "", &top);
    out
}

/// The entries of `table` that differ from `base`'s; `None` when `table`
/// lacks one of `base`'s, which no entry can say.
fn difference(table: &Table, base: &Table) -> Option<Table> {
    if base.keys().any(|k| !table.contains_key(k)) {
        return None;
    }
    let mut out = Table::new();
    for (key, value) in table {
        match (value, base.get(key)) {
            (Value::Table(value), Some(Value::Table(base))) => {
                let changed = difference(value, base)?;
                if !changed.is_empty() {
                    out.insert(key.clone(), Value::Table(changed));
                }
            }
            (value, Some(base)) if value == base => {}
            _ => {
                out.insert(key.clone(), value.clone());
            }
        }
    }
    Some(out)
}

/// `base` with the entries of `over` in place of its own.
fn overlay(mut base: Table, over: Table) -> Table {
    for (key, value) in over {
        let merged = match (base.remove(&key), value) {
            (Some(Value::Table(base)), Value::Table(over)) => Value::Table(overlay(base, over)),
            (_, value) => value,
        };
        base.insert(key, merged);
    }
    base
}

fn is_tables(value: &Value) -> bool {
    matches!(value, Value::Array(a) if !a.is_empty() && a.iter().all(Value::is_table))
}

/// A table in TOML: its values, then its tables under `[path.key]`
/// headers.
fn write_table(out: &mut String, path: &str, table: &Table) {
    for (key, value) in table {
        if !value.is_table() && !is_tables(value) {
            out.push_str(&format!("{} = {}\n", toml_key(key), toml_value(value, false)));
        }
    }
    for (key, value) in table {
        let path = if path.is_empty() { toml_key(key) } else { format!("{path}.{}", toml_key(key)) };
        match value {
            Value::Table(inner) => {
                out.push_str(&format!("\n[{path}]\n"));
                write_table(out, &path, inner);
            }
            Value::Array(items) if is_tables(value) => {
                for inner in items.iter().filter_map(Value::as_table) {
                    out.push_str(&format!("\n[[{path}]]\n"));
                    write_table(out, &path, inner);
                }
            }
            _ => {}
        }
    }
}

fn toml_key(key: &str) -> String {
    if !key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        key.to_string()
    } else {
        toml_string(key, true)
    }
}

fn toml_value(value: &Value, one_line: bool) -> String {
    match value {
        Value::String(s) => toml_string(s, one_line),
        Value::Array(items) => {
            let items: Vec<String> = items.iter().map(|v| toml_value(v, true)).collect();
            let line = format!("[{}]", items.join(", "));
            if one_line || items.len() < 2 || line.chars().count() <= 80 {
                line
            } else {
                format!("[\n  {},\n]", items.join(",\n  "))
            }
        }
        Value::Table(table) => {
            let entries: Vec<String> =
                table.iter().map(|(k, v)| format!("{} = {}", toml_key(k), toml_value(v, true))).collect();
            format!("{{ {} }}", entries.join(", "))
        }
        other => other.to_string(),
    }
}

/// A TOML string: on lines of its own when it has several, and literal
/// (`'…'`) when that spares backslashes.
fn toml_string(s: &str, one_line: bool) -> String {
    let controls = |keep: &[char]| s.chars().any(|c| c.is_control() && !keep.contains(&c));
    let basic = |s: &str, lines: bool| {
        let mut out = String::new();
        for c in s.chars() {
            match c {
                '\\' => out.push_str("\\\\"),
                '"' => out.push_str("\\\""),
                '\n' if lines => out.push('\n'),
                '\n' => out.push_str("\\n"),
                '\t' => out.push_str("\\t"),
                c if c.is_control() => out.push_str(&format!("\\u{:04X}", c as u32)),
                c => out.push(c),
            }
        }
        out
    };
    // A line `+++` would close the front matter.
    if s.contains('\n') && !one_line && s.split('\n').all(|l| trim(l) != FRONT) {
        if !s.contains("'''") && !s.ends_with('\'') && !controls(&['\n', '\t']) {
            format!("'''\n{s}'''")
        } else {
            format!("\"\"\"\n{}\"\"\"", basic(s, true))
        }
    } else if (s.contains('\\') || s.contains('"')) && !s.contains('\'') && !controls(&['\t']) {
        format!("'{s}'")
    } else {
        format!("\"{}\"", basic(s, false))
    }
}

fn read_front(text: &str, paper: &mut Paper) -> Result<(), String> {
    let wrong = |what: &str, e: toml::de::Error| format!("front matter, {what}: {}", e.message());
    let mut top: Table = text.parse().map_err(|e: toml::de::Error| format!("front matter: {e}"))?;
    if let Some(version) = top.remove("version") {
        paper.version = version
            .as_integer()
            .and_then(|v| u32::try_from(v).ok())
            .ok_or("front matter: `version` is not a version number")?;
    }
    if let Some(layout) = top.remove("layout") {
        let Value::Table(mut layout) = layout else {
            return Err("front matter: `layout` is not a table".into());
        };
        let whole = layout.remove("defaults") == Some(Value::Boolean(false));
        let layout = if whole { layout } else { overlay(table_of(&Layout::default()), layout) };
        paper.layout = Value::Table(layout).try_into().map_err(|e| wrong("layout", e))?;
    }
    if let Some(preamble) = top.remove("math_preamble") {
        paper.math_preamble = preamble.try_into().map_err(|e| wrong("math_preamble", e))?;
    }
    if let Some(bibliography) = top.remove("bibliography") {
        paper.bibliography = Some(bibliography.try_into().map_err(|e| wrong("bibliography", e))?);
    }
    if let Some(notations) = top.remove("notations") {
        paper.notations = Some(notations.try_into().map_err(|e| wrong("notations", e))?);
    }
    if let Some(comments) = top.remove("comments") {
        paper.comments = comments.try_into().map_err(|e| wrong("comments", e))?;
    }
    paper.meta = Value::Table(top).try_into::<Meta>().map_err(|e| wrong("title block", e))?;
    Ok(())
}

// ---------------------------------------------------------------- reading

/// Reads a document from its Markdown text.
///
/// Forgiving of what a hand leaves in a file: no front matter, blank
/// lines in numbers, paragraphs over several lines, `*` and `+` bullets,
/// lists indented by four spaces, attributes it does not know. Only a
/// front matter that is not TOML, or not closed, is an error.
pub fn from_markdown(text: &str) -> Result<Paper, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text).replace("\r\n", "\n");
    let lines: Vec<&str> = text.split('\n').collect();
    let mut paper = Paper { version: UNVERSIONED, ..Default::default() };
    let mut start = 0;
    let first = lines.iter().position(|l| !trim(l).is_empty()).unwrap_or(0);
    if lines.get(first).map(|l| trim(l)) == Some(FRONT) {
        let close = (first + 1..lines.len())
            .find(|i| trim(lines[*i]) == FRONT)
            .ok_or("the front matter is not closed: a line `+++` is missing")?;
        read_front(&lines[first + 1..close].join("\n"), &mut paper)?;
        start = close + 1;
    }
    for kind in read_blocks(&lines[start..]) {
        paper.push(kind);
    }
    Ok(paper)
}

/// A line without the spaces around it; a space after a backslash stays.
fn trim(s: &str) -> &str {
    let start = s.trim_start_matches([' ', '\t']);
    let end = start.trim_end_matches([' ', '\t']);
    let slashes = end.bytes().rev().take_while(|b| *b == b'\\').count();
    if slashes % 2 == 1 && end.len() < start.len() {
        &start[..end.len() + 1]
    } else {
        end
    }
}

/// The attributes between braces: `-`, `#label`, `key`, `key=value`,
/// `key="a value"`.
#[derive(Debug, Default)]
struct Attrs(Vec<(String, Option<String>)>);

impl Attrs {
    fn has(&self, key: &str) -> bool {
        self.0.iter().any(|(k, _)| k == key)
    }

    fn get(&self, key: &str) -> Option<&str> {
        self.0.iter().find(|(k, _)| k == key).and_then(|(_, v)| v.as_deref())
    }

    fn label(&self) -> String {
        let short = self.0.iter().find_map(|(k, v)| k.strip_prefix('#').filter(|_| v.is_none()));
        short.or(self.get("label")).unwrap_or("").to_string()
    }

    fn numbered(&self) -> bool {
        !self.has("-") && !self.has(".unnumbered")
    }
}

/// The attributes `s` starts with, and the length of their `{…}`.
fn parse_attrs(s: &str) -> Option<(Attrs, usize)> {
    let mut chars = s.char_indices().peekable();
    if chars.next()?.1 != '{' {
        return None;
    }
    let mut out = vec![];
    loop {
        while chars.next_if(|(_, c)| c.is_whitespace()).is_some() {}
        let (i, c) = chars.next()?;
        if c == '}' {
            return Some((Attrs(out), i + 1));
        }
        let mut key = String::from(c);
        while let Some((_, c)) = chars.next_if(|(_, c)| !c.is_whitespace() && *c != '=' && *c != '}') {
            key.push(c);
        }
        let mut value = None;
        if chars.next_if(|(_, c)| *c == '=').is_some() {
            let mut text = String::new();
            if chars.next_if(|(_, c)| *c == '"').is_some() {
                loop {
                    match chars.next()?.1 {
                        '"' => break,
                        '\\' => text.push(unquoted(chars.next()?.1)),
                        c => text.push(c),
                    }
                }
            } else {
                while let Some((_, c)) = chars.next_if(|(_, c)| !c.is_whitespace() && *c != '}') {
                    text.push(c);
                }
            }
            value = Some(text);
        }
        out.push((key, value));
    }
}

/// The character a backslash and `c` stand for in a quoted value.
fn unquoted(c: char) -> char {
    match c {
        'n' => '\n',
        'r' => '\r',
        't' => '\t',
        c => c,
    }
}

/// The attributes of the whole line, when it is nothing else.
/// `::: {.theorem #thm:name name="…"}`: the kind of the theorem-like block
/// it opens, and its attributes.
fn theorem_open(line: &str) -> Option<(String, Attrs)> {
    let attrs = whole_attrs(trim(line.strip_prefix(":::")?))?;
    let kind = attrs.0.iter().find_map(|(key, value)| {
        let kind = key.strip_prefix('.').filter(|k| value.is_none() && !k.is_empty())?;
        kind.chars().all(|c| c.is_alphanumeric() || c == '-').then(|| kind.to_string())
    })?;
    Some((kind, attrs))
}

/// `::: {custom-style="note"}`: the paragraph style of the div it opens.
fn styled_open(line: &str) -> Option<String> {
    let attrs = whole_attrs(trim(line.strip_prefix(":::")?))?;
    attrs.get("custom-style").filter(|s| super::is_style_name(s)).map(str::to_string)
}

fn whole_attrs(line: &str) -> Option<Attrs> {
    parse_attrs(line).filter(|(_, len)| *len == line.len()).map(|(attrs, _)| attrs)
}

/// What a walk along a line of text meets: escapes and maths are skipped.
/// Calls `at` with the place and the character of each of the others, and
/// whether a space comes before it, until it returns something.
fn walk<T>(s: &str, mut at: impl FnMut(usize, char, bool) -> Option<T>) -> Option<T> {
    let mut i = 0;
    let mut spaced = true;
    while let Some(c) = s[i..].chars().next() {
        let mut next = i + c.len_utf8();
        if c == '\\' {
            next += s[next..].chars().next().map_or(0, char::len_utf8);
        } else if let Some(end) = (c == '$').then(|| math_end(s, i)).flatten() {
            next = end;
        } else if let Some(found) = at(i, c, spaced) {
            return Some(found);
        }
        spaced = c == ' ' || c == '\t';
        i = next;
    }
    None
}

/// The text of a line and the attributes that end it (`Title {#sec:a}`).
fn split_attrs(s: &str) -> (&str, Attrs) {
    if !s.ends_with('}') {
        return (s, Attrs::default());
    }
    let found = walk(s, |i, c, spaced| {
        let attrs = if c == '{' && spaced { parse_attrs(&s[i..]) } else { None };
        attrs.filter(|(_, len)| i + len == s.len()).map(|(attrs, _)| (i, attrs))
    });
    match found {
        Some((i, attrs)) => (trim(&s[..i]), attrs),
        None => (s, Attrs::default()),
    }
}

/// The number of `#` of a heading's line.
fn heading(line: &str) -> Option<usize> {
    let hashes = line.bytes().take_while(|b| *b == b'#').count();
    let rest = &line[hashes..];
    (hashes > 0 && (rest.is_empty() || rest.starts_with([' ', '\t']))).then_some(hashes)
}

/// Whether a list item's line is numbered, and its text.
fn item(line: &str) -> Option<(bool, Option<u32>, &str)> {
    fn text(rest: &str) -> Option<&str> {
        (rest.is_empty() || rest.starts_with([' ', '\t'])).then(|| trim(rest))
    }
    if let Some(rest) = line.strip_prefix(['-', '*', '+']) {
        return text(rest).map(|t| (false, None, t));
    }
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    let rest = line[digits..].strip_prefix(['.', ')']).filter(|_| digits > 0 && digits < 10)?;
    text(rest).map(|t| (true, line[..digits].parse().ok(), t))
}

/// The number of backticks of a fence's line, and what follows them.
fn fence(line: &str) -> Option<(usize, &str)> {
    let ticks = line.bytes().take_while(|b| *b == b'`').count();
    let info = trim(&line[ticks..]);
    (ticks >= 3 && !info.contains('`')).then_some((ticks, info))
}

/// Where the `$$` that closes an equation is on `line`, at `from` or
/// after, and the attributes that follow it.
fn equation_end(line: &str, from: usize) -> Option<(usize, Attrs)> {
    let mut end = line.len();
    while let Some(at) = line.get(from..end).and_then(|s| s.rfind("$$")).map(|at| at + from) {
        let tail = trim(&line[at + 2..]);
        if tail.is_empty() {
            return Some((at, Attrs::default()));
        }
        if let Some(attrs) = whole_attrs(tail) {
            return Some((at, attrs));
        }
        end = at + 1;
    }
    None
}

fn figure(line: &str) -> Option<BlockKind> {
    let body = line.strip_prefix("![")?;
    let mut depth = 0;
    let close = walk(body, |i, c, _| {
        match c {
            '[' => depth += 1,
            ']' if depth == 0 => return Some(i),
            ']' => depth -= 1,
            _ => {}
        }
        None
    })?;
    let rest = body[close + 1..].strip_prefix('(')?;
    let mut src = String::new();
    let mut chars = rest.char_indices();
    let end = loop {
        match chars.next()? {
            (i, ')') => break i + 1,
            (_, '\\') => src.push(unquoted(chars.next()?.1)),
            (_, c) => src.push(c),
        }
    };
    let tail = trim(&rest[end..]);
    let attrs = if tail.is_empty() { Attrs::default() } else { whole_attrs(tail)? };
    let width = attrs.get("width").and_then(|w| match w.strip_suffix('%') {
        Some(percent) => percent.parse::<f64>().ok().map(|p| p / 100.0),
        None => w.parse().ok(),
    });
    let alt = attrs.get("fig-alt").unwrap_or("").to_string();
    let crop = attrs.get("trim").and_then(|t| {
        let points: Vec<f64> = t.split_whitespace().filter_map(|v| v.parse().ok()).collect();
        <[f64; 4]>::try_from(points).ok()
    });
    Some(BlockKind::Figure {
        src,
        caption: parse_inline(&body[..close]),
        label: attrs.label(),
        width,
        panels: vec![],
        alt,
        landscape: attrs.has("landscape"),
        wide: attrs.has("wide"),
        crop,
    })
}

/// The cells of a table's row.
fn split_row(line: &str) -> Vec<&str> {
    let rest = line.strip_prefix('|').unwrap_or(line);
    if rest.is_empty() {
        return vec![];
    }
    let mut cells = vec![];
    let mut start = 0;
    walk::<()>(rest, |i, c, _| {
        if c == '|' {
            cells.push(&rest[start..i]);
            start = i + 1;
        }
        None
    });
    if !trim(&rest[start..]).is_empty() {
        cells.push(&rest[start..]);
    }
    cells
}

/// Whether a line starts something else than a paragraph.
fn starts_block(line: &str) -> bool {
    line.starts_with('>')
        || fence(line).is_some()
        || theorem_open(line).is_some()
        || styled_open(line).is_some()
        || line.starts_with("$$")
        || line.starts_with('|')
        || line.starts_with("Table:")
        || heading(line).is_some()
        || item(line).is_some()
        || whole_attrs(line).is_some()
        || figure(line).is_some()
}

fn read_blocks(lines: &[&str]) -> Vec<BlockKind> {
    let mut blocks: Vec<BlockKind> = vec![];
    // The indents of the items of the list being read, the first of them
    // at `blocks[list]`.
    let mut indents: Vec<usize> = vec![];
    let mut list = 0;
    let mut i = 0;
    while i < lines.len() {
        let line = trim(lines[i]);
        if line.is_empty() {
            i += 1;
            continue;
        }
        if let Some((ordered, number, text)) = item(line) {
            if indents.is_empty() {
                list = blocks.len();
            }
            let indent = lines[i].chars().take_while(|c| *c == ' ' || *c == '\t');
            indents.push(indent.map(|c| if c == '\t' { 4 } else { 1 }).sum());
            // The number typed, made a start below where it is one.
            blocks.push(BlockKind::ListItem { level: 0, ordered, runs: parse_inline(text), start: number });
            i += 1;
            continue;
        }
        set_levels(&mut blocks[list..], &indents);
        indents.clear();
        if let Some((ticks, info)) = fence(line) {
            let (content, next) = read_fence(lines, i + 1, ticks);
            i = next;
            // The first word of the line names the language.
            let info = info.split_whitespace().next().unwrap_or("");
            if matches!(info, "latex" | "tex") {
                blocks.push(BlockKind::Raw { typst: String::new(), latex: content });
                continue;
            }
            if !matches!(info, "" | "typst") {
                // A listing, and its caption on the line after it.
                let language = match info.strip_prefix("{.").and_then(|l| l.strip_suffix('}')) {
                    Some(language) => language,
                    None if info == "text" => "",
                    None => info,
                }
                .to_string();
                let (mut caption, mut label) = (vec![], String::new());
                if let Some(rest) = lines.get(i).and_then(|l| trim(l).strip_prefix("Listing:")) {
                    let (text, attrs) = split_attrs(trim(rest));
                    caption = parse_inline(text);
                    label = attrs.label();
                    i += 1;
                }
                blocks.push(BlockKind::Code { source: content, language, caption, label });
                continue;
            }
            // Its LaTeX counterpart, when one follows.
            let after = (i..lines.len()).find(|j| !trim(lines[*j]).is_empty());
            let latex =
                after.and_then(|j| fence(trim(lines[j])).filter(|(_, info)| *info == "latex").map(|f| (j, f.0)));
            let latex = latex.map_or(String::new(), |(j, ticks)| {
                let (content, next) = read_fence(lines, j + 1, ticks);
                i = next;
                content
            });
            blocks.push(BlockKind::Raw { typst: content, latex });
        } else if let Some(rest) = line.strip_prefix("$$") {
            let (mut source, attrs) = match equation_end(line, 2) {
                Some((at, attrs)) => {
                    i += 1;
                    let source = &line[2..at];
                    let source = source.strip_prefix(' ').unwrap_or(source);
                    (source.strip_suffix(' ').unwrap_or(source).to_string(), attrs)
                }
                None => {
                    let mut source: Vec<&str> = if trim(rest).is_empty() { vec![] } else { vec![trim(rest)] };
                    let mut attrs = Attrs::default();
                    i += 1;
                    while i < lines.len() {
                        let line = lines[i];
                        i += 1;
                        match equation_end(line, 0) {
                            Some((at, found)) => {
                                if !trim(&line[..at]).is_empty() {
                                    source.push(line[..at].trim_end_matches([' ', '\t']));
                                }
                                attrs = found;
                                break;
                            }
                            None => source.push(line),
                        }
                    }
                    (source.join("\n"), attrs)
                }
            };
            if let Some(whole) = attrs.get("source") {
                source = whole.to_string();
            }
            blocks.push(BlockKind::Equation { source, numbered: attrs.numbered(), label: attrs.label() });
        } else if let Some(hashes) = heading(line) {
            let (text, attrs) = split_attrs(trim(&line[hashes..]));
            let level = attrs.get("level").and_then(|l| l.parse().ok()).unwrap_or(hashes.min(255) as u8);
            let (numbered, label) = (attrs.numbered(), attrs.label());
            let appendix = attrs.has(".appendix");
            blocks.push(BlockKind::Heading { level, runs: parse_inline(text), numbered, label, appendix });
            i += 1;
        } else if line.starts_with('|') || line.starts_with("Table:") {
            let mut rows = vec![];
            let mut header = false;
            let mut align = vec![];
            let first = i;
            while i < lines.len() && trim(lines[i]).starts_with('|') {
                let cells = split_row(trim(lines[i]));
                if i == first + 1 && !cells.is_empty() && cells.iter().all(|c| is_rule(trim(c))) {
                    header = true;
                    let colons = |c: &str| (trim(c).starts_with(':'), trim(c).ends_with(':'));
                    if cells.iter().any(|c| colons(c) != (false, false)) {
                        align = cells
                            .iter()
                            .map(|c| match colons(c) {
                                (true, true) => Align::Center,
                                (false, true) => Align::Right,
                                _ => Align::Left,
                            })
                            .collect();
                    }
                } else {
                    rows.push(cells.into_iter().map(parse_inline).collect());
                }
                i += 1;
            }
            let (mut caption, mut label) = (vec![], String::new());
            let mut spans = vec![];
            let mut widths = vec![];
            let mut landscape = false;
            let mut wide = false;
            if let Some(rest) = lines.get(i).and_then(|l| trim(l).strip_prefix("Table:")) {
                let (text, attrs) = split_attrs(trim(rest));
                landscape = attrs.has("landscape");
                wide = attrs.has("wide");
                caption = parse_inline(text);
                label = attrs.label();
                if rows.is_empty() {
                    header = !attrs.has("noheader");
                }
                if let Some(ranges) = attrs.get("span") {
                    spans = ranges.split(',').filter_map(Span::parse).collect();
                }
                if let Some(each) = attrs.get("widths") {
                    widths = each
                        .split(',')
                        .map(|w| {
                            w.trim().strip_suffix('%').and_then(|n| n.trim().parse::<f32>().ok()).unwrap_or(0.0) / 100.0
                        })
                        .collect();
                }
                if let Some(letters) = attrs.get("align") {
                    align = letters
                        .chars()
                        .map(|c| match c {
                            'c' => Align::Center,
                            'r' => Align::Right,
                            _ => Align::Left,
                        })
                        .collect();
                }
                i += 1;
            }
            // Left is the default: only the columns up to the last one aligned otherwise.
            while align.last() == Some(&Align::Left) {
                align.pop();
            }
            let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
            let spans = super::tidy_spans(&spans, rows.len(), columns);
            let widths = super::tidy_widths(&widths, columns);
            blocks.push(BlockKind::Table { align, rows, header, caption, label, spans, widths, landscape, wide });
        } else if let Some((_, attrs)) = theorem_open(line).filter(|(kind, _)| kind == "subfigures") {
            // A figure of panels: their pictures, then its caption, to the line `:::`.
            let mut panels = vec![];
            let mut text = String::new();
            i += 1;
            while i < lines.len() && trim(lines[i]) != ":::" {
                let line = trim(lines[i]);
                if let Some(BlockKind::Figure { src, caption, label, .. }) = figure(line) {
                    panels.push(Panel { src, caption, label });
                } else if !line.is_empty() {
                    if !text.is_empty() {
                        text.push(' ');
                    }
                    text.push_str(line);
                }
                i += 1;
            }
            i += 1;
            let width = attrs.get("width").and_then(|w| match w.strip_suffix('%') {
                Some(percent) => percent.parse::<f64>().ok().map(|p| p / 100.0),
                None => w.parse().ok(),
            });
            let caption = parse_inline(&text);
            let label = attrs.label();
            let alt = attrs.get("fig-alt").unwrap_or("").to_string();
            let landscape = attrs.has("landscape");
            let wide = attrs.has("wide");
            blocks.push(BlockKind::Figure {
                src: String::new(),
                caption,
                label,
                width,
                panels,
                alt,
                landscape,
                wide,
                crop: None,
            });
        } else if line.starts_with('>') {
            // A quotation: its lines after `>`.
            let mut text = String::new();
            while i < lines.len() && trim(lines[i]).starts_with('>') {
                let rest = trim(lines[i])[1..].strip_prefix(' ').unwrap_or(&trim(lines[i])[1..]);
                if !text.is_empty() && !rest.is_empty() {
                    text.push(' ');
                }
                text.push_str(rest);
                i += 1;
            }
            let text = if text.trim() == "\\" { String::new() } else { text };
            blocks.push(BlockKind::Quote { runs: parse_inline(&text) });
        } else if let Some(style) = styled_open(line) {
            // Its text, to the line `:::`.
            let mut text = String::new();
            i += 1;
            while i < lines.len() && trim(lines[i]) != ":::" {
                if !trim(lines[i]).is_empty() {
                    if !text.is_empty() {
                        text.push(' ');
                    }
                    text.push_str(trim(lines[i]));
                }
                i += 1;
            }
            i += 1;
            blocks.push(BlockKind::Styled { style, runs: parse_inline(&text) });
        } else if let Some((kind, attrs)) = theorem_open(line) {
            // Its text, to the line `:::`.
            let mut text = String::new();
            i += 1;
            while i < lines.len() && trim(lines[i]) != ":::" {
                if !trim(lines[i]).is_empty() {
                    if !text.is_empty() {
                        text.push(' ');
                    }
                    text.push_str(trim(lines[i]));
                }
                i += 1;
            }
            i += 1;
            let name = attrs.get("name").unwrap_or("").to_string();
            blocks.push(BlockKind::Theorem { kind, name, runs: parse_inline(&text), label: attrs.label() });
        } else if let Some(figure) = figure(line) {
            blocks.push(figure);
            i += 1;
        } else {
            let mut paragraph = Paragraph::default();
            let mut text = String::new();
            match whole_attrs(line) {
                Some(attrs) => {
                    paragraph.align = match attrs.get("align") {
                        Some("center") => Align::Center,
                        Some("right") => Align::Right,
                        Some("justify") => Align::Justify,
                        _ => Align::Left,
                    };
                    paragraph.bullet = attrs.get("bullet").and_then(|b| b.parse().ok());
                }
                None => text.push_str(line),
            }
            i += 1;
            // The lines of a paragraph a hand has wrapped are one text.
            while i < lines.len() && !trim(lines[i]).is_empty() && !starts_block(trim(lines[i])) {
                if !text.is_empty() {
                    text.push(' ');
                }
                text.push_str(trim(lines[i]));
                i += 1;
            }
            paragraph.runs = parse_inline(&text);
            blocks.push(BlockKind::Paragraph(paragraph));
        }
        list = blocks.len();
    }
    set_levels(&mut blocks[list..], &indents);
    blocks
}

/// The lines of a fenced block from `start` to its closing fence, and the
/// line after it.
fn read_fence(lines: &[&str], start: usize, ticks: usize) -> (String, usize) {
    let closes = |l: &str| l.len() >= ticks && l.bytes().all(|b| b == b'`');
    let end = (start..lines.len()).find(|i| closes(trim(lines[*i]))).unwrap_or(lines.len());
    (lines[start..end].join("\n"), (end + 1).min(lines.len()))
}

/// Gives the items of a list their levels, from the indents of their
/// lines: four spaces per level when every indent is a multiple of four,
/// two otherwise.
fn set_levels(items: &mut [BlockKind], indents: &[usize]) {
    let unit = if indents.iter().all(|i| i % 4 == 0) { 4 } else { 2 };
    for (item, indent) in items.iter_mut().zip(indents) {
        if let BlockKind::ListItem { level, .. } = item {
            *level = (indent / unit).min(255) as u8;
        }
    }
    // As Markdown has it, the number of the first item of a list is its
    // start, and the others follow it: `1.` again and again counts on. A
    // number further on that is neither the next nor 1 starts again there.
    let mut numbers: Vec<u32> = vec![];
    for item in items.iter_mut() {
        if let BlockKind::ListItem { level, ordered, start, .. } = item {
            let level = *level as usize;
            numbers.resize(level + 1, 0);
            let next = numbers[level] + 1;
            let typed = start.take();
            numbers[level] = match (*ordered, typed) {
                (false, _) => 0,
                (true, Some(n)) if n != next && n != 1 => {
                    *start = Some(n);
                    n
                }
                (true, _) => next,
            };
        }
    }
}

/// The character at the start of `s` and its length, with what a
/// backslash stands for: itself before a letter, a space at the end of
/// the text.
fn unescape(s: &str) -> (char, usize) {
    let mut chars = s.chars();
    match (chars.next(), chars.next()) {
        (Some('\\'), Some(c)) if c == ' ' || c.is_ascii_punctuation() => (c, 2),
        (Some('\\'), Some(c @ ('n' | 'r' | 't'))) => (unquoted(c), 2),
        (Some('\\'), None) => (' ', 1),
        (Some(c), _) => (c, c.len_utf8()),
        (None, _) => (' ', 0),
    }
}

/// The text between a span's brackets: escapes and maths, no styles.
fn plain_text(s: &str) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < s.len() {
        match math_end(s, i).filter(|_| s[i..].starts_with('$')) {
            Some(end) => {
                out.push_str(&s[i..end]);
                i = end;
            }
            None => {
                let (c, len) = unescape(&s[i..]);
                out.push(c);
                i += len;
            }
        }
    }
    out
}

/// The run of a span `[text]{attributes}` at the start of `s`, and the
/// span's length.
fn span(s: &str) -> Option<(Run, usize)> {
    let content = s.strip_prefix('[')?;
    let close = walk(content, |i, c, _| match c {
        '[' => Some(None),
        ']' => Some(Some(i)),
        _ => None,
    })??;
    let (attrs, len) = parse_attrs(&content[close + 1..])?;
    let mut run = Run::plain(plain_text(&content[..close]));
    run.bold = attrs.has("bold");
    run.italic = attrs.has("italic");
    run.size = attrs.get("size").and_then(|s| s.parse().ok());
    run.color = attrs.get("color").and_then(|c| Color::from_hex(c).ok());
    run.font = attrs.get("font").map(str::to_string);
    run.underline = attrs.has("underline");
    run.strike = attrs.has("strike");
    run.smallcaps = attrs.has("smallcaps");
    // pandoc's highlighted text.
    run.highlight = attrs.has(".mark") || attrs.has("mark");
    run.index = attrs.get("index").map(str::to_string).or_else(|| attrs.has("index").then(String::new));
    run.style = attrs.get("custom-style").filter(|s| super::is_style_name(s)).map(str::to_string);
    let kind = if attrs.has("insertion") {
        Some(RevisionKind::Insertion)
    } else if attrs.has("deletion") {
        Some(RevisionKind::Deletion)
    } else {
        None
    };
    run.revision = kind.map(|kind| Revision {
        kind,
        author: attrs.get("author").unwrap_or("").to_string(),
        date: attrs.get("date").unwrap_or("").to_string(),
    });
    run.script = if attrs.has("sup") {
        Script::Super
    } else if attrs.has("sub") {
        Script::Sub
    } else {
        Script::Normal
    };
    run.math = attrs.has("math");
    if run.math && attrs.get("math").is_none() {
        let inner = run.text.strip_prefix('$').and_then(|t| t.strip_suffix('$')).map(str::to_string);
        run.text = inner.unwrap_or(run.text);
    }
    Some((run, 1 + close + 1 + len))
}

/// The runs of a line of styled text.
fn parse_inline(s: &str) -> Vec<Run> {
    let s = trim(s);
    if s == "\\" {
        return vec![Run::default()];
    }
    let mut runs: Vec<Run> = vec![];
    let mut text = String::new();
    let (mut bold, mut italic) = (false, false);
    let mut i = 0;
    while i < s.len() {
        let rest = &s[i..];
        let styled = rest.starts_with('*').then_some(None).or_else(|| span(rest).map(Some));
        if let Some(found) = styled {
            if !text.is_empty() {
                runs.push(Run { text: std::mem::take(&mut text), bold, italic, ..Default::default() });
            }
            match found {
                Some((mut run, len)) => {
                    run.bold |= bold;
                    run.italic |= italic;
                    runs.push(run);
                    i += len;
                }
                None if rest.starts_with("**") => {
                    bold = !bold;
                    i += 2;
                }
                None => {
                    italic = !italic;
                    i += 1;
                }
            }
        } else if let Some(end) = math_end(s, i).filter(|_| rest.starts_with('$')) {
            text.push_str(&s[i..end]);
            i = end;
        } else {
            let (c, len) = unescape(rest);
            text.push(c);
            i += len;
        }
    }
    if !text.is_empty() {
        runs.push(Run { text, bold, italic, ..Default::default() });
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::super::{Author, LatexClass, Margins};
    use super::*;
    use crate::cite::Bibliography;
    use crate::notations::NotationUse;

    /// A list starts at its first number; a number further on that is
    /// neither the next nor 1 starts it again; it is written so.
    #[test]
    fn numbered_lists_keep_their_starts() {
        let paper = from_markdown("4. Four\n1. Five\n10. Ten\n1. Eleven\n    3. Inner\n").unwrap();
        let starts: Vec<Option<u32>> = paper
            .blocks
            .iter()
            .map(|b| match b.kind {
                BlockKind::ListItem { start, .. } => start,
                _ => None,
            })
            .collect();
        assert_eq!(starts, [Some(4), None, Some(10), None, Some(3)]);
        let md = to_markdown(&paper);
        assert!(md.contains("4. Four\n5. Five\n10. Ten\n11. Eleven\n  3. Inner\n"), "{md}");
        assert_eq!(from_markdown(&md).unwrap().blocks, paper.blocks);
    }

    /// The document read back from its Markdown, which must be itself with
    /// its blocks numbered from 1.
    fn round_trip(paper: &Paper) -> String {
        let md = to_markdown(paper);
        let read = from_markdown(&md).unwrap_or_else(|e| panic!("{e}\n{md}"));
        let mut expected = paper.clone();
        for (i, block) in expected.blocks.iter_mut().enumerate() {
            block.id = i as u64 + 1;
        }
        expected.next_id = expected.blocks.len() as u64 + 1;
        for (read, expected) in read.blocks.iter().zip(&expected.blocks) {
            assert_eq!(read, expected, "\n{}", to_markdown(&of(vec![expected.kind.clone()])));
        }
        assert_eq!(read.blocks.len(), expected.blocks.len());
        let front = md.split_inclusive("+++\n").take(2).collect::<String>();
        assert_eq!(Paper { blocks: vec![], ..read }, Paper { blocks: vec![], ..expected }, "\n{front}");
        md
    }

    fn of(kinds: Vec<BlockKind>) -> Paper {
        let mut paper = Paper::default();
        for kind in kinds {
            paper.push(kind);
        }
        paper
    }

    fn body(md: &str) -> &str {
        md.split_once("+++\n\n").map_or("", |(_, body)| body)
    }

    fn styled(text: &str, bold: bool, italic: bool) -> Run {
        Run { text: text.into(), bold, italic, ..Default::default() }
    }

    fn item(level: u8, ordered: bool, text: &str) -> BlockKind {
        BlockKind::ListItem { level, ordered, runs: vec![Run::plain(text)], start: None }
    }

    fn paragraph(runs: Vec<Run>) -> BlockKind {
        BlockKind::Paragraph(Paragraph { runs, ..Default::default() })
    }

    #[test]
    fn the_format_is_pinned() {
        let meta = Meta {
            title: "Waves in a tank".into(),
            authors: vec![
                Author {
                    name: "Ada Lovelace".into(),
                    affiliations: vec![0],
                    email: "ada@example.org".into(),
                    corresponding: true,
                },
                Author { name: "Joseph Fourier".into(), ..Default::default() },
            ],
            affiliations: vec!["University of Somewhere".into()],
            abstract_text: "How fast waves travel, $c = sqrt(g h)$.".into(),
            keywords: vec!["waves".into(), "dispersion".into()],
            date: "May 2026".into(),
            language: "en".into(),
            track_changes: false,
        };
        let mut paper = Paper { meta, ..Default::default() };
        paper.layout.columns = 2;
        paper.layout.margins.top = 50.0;
        paper.math_preamble = "#let vb(x) = $bold(#x)$\n#let dd = $upright(d)$".into();
        paper.bibliography = Some(Bibliography { file: "refs.bib".into(), style: "ieee".into() });
        paper.notations = Some(NotationUse { language: "en".into(), tags: vec!["waves".into()] });
        paper.push(BlockKind::Heading {
            level: 1,
            runs: vec![Run::plain("Method")],
            numbered: true,
            label: "sec:method".into(),
            appendix: false,
        });
        paper.push(paragraph(vec![
            Run::plain("Speed is $c = sqrt(g h)$ [@lamb1932], "),
            styled("not", true, false),
            Run::plain(" 2 * 3; see "),
            styled("the tank", false, true),
            Run::plain(" in "),
            Run { text: "red".into(), color: Some(Color::rgb(255, 0, 0)), size: Some(14.0), ..Default::default() },
            Run::plain("."),
        ]));
        paper.push(BlockKind::Paragraph(Paragraph {
            runs: vec![Run::plain("Centred.")],
            align: Align::Center,
            bullet: None,
        }));
        paper.push(item(0, false, "a wavemaker;"));
        paper.push(item(1, true, "probes, see @eq:dispersion;"));
        paper.push(item(1, true, "a camera."));
        paper.equation("omega^2 = g k tanh(k h)", "eq:dispersion");
        paper.push(BlockKind::Equation { source: "a &= b \\\n  &= c".into(), numbered: false, label: String::new() });
        paper.push(BlockKind::Figure {
            src: "figures/tank.png".into(),
            caption: vec![Run::plain("The tank.")],
            label: "fig:tank".into(),
            width: Some(0.6),
            panels: vec![],
            alt: String::new(),
            landscape: false,
            wide: false,
            crop: None,
        });
        paper.push(BlockKind::Table {
            align: vec![],
            rows: vec![
                vec![vec![Run::plain("Depth (cm)")], vec![Run::plain("Speed")]],
                vec![vec![Run::plain("2")], vec![Run::plain("$|c|$ = 0.44")]],
            ],
            header: true,
            caption: vec![Run::plain("Measured speeds.")],
            label: "tab:speeds".into(),
            spans: vec![],
            widths: vec![],
            landscape: false,
            wide: false,
        });
        paper.push(BlockKind::Raw { typst: "#pagebreak()".into(), latex: "\\newpage".into() });
        paper.push(BlockKind::Heading {
            level: 2,
            runs: vec![Run::plain("Thanks")],
            numbered: false,
            label: "sec:thanks".into(),
            appendix: false,
        });
        let expected = r#"+++
title = "Waves in a tank"
date = "May 2026"
language = "en"
keywords = ["waves", "dispersion"]
affiliations = ["University of Somewhere"]
abstract = "How fast waves travel, $c = sqrt(g h)$."
math_preamble = '''
#let vb(x) = $bold(#x)$
#let dd = $upright(d)$'''

[[authors]]
name = "Ada Lovelace"
affiliations = [0]
email = "ada@example.org"
corresponding = true

[[authors]]
name = "Joseph Fourier"

[layout]
columns = 2

[layout.margins]
top = 50.0

[bibliography]
file = "refs.bib"
style = "ieee"

[notations]
language = "en"
tags = ["waves"]
+++

# Method {#sec:method}

Speed is $c = sqrt(g h)$ [@lamb1932], **not** 2 \* 3; see *the tank* in [red]{color=#FF0000 size=14}.

{align=center}
Centred.

- a wavemaker;
  1. probes, see @eq:dispersion;
  2. a camera.

$$ omega^2 = g k tanh(k h) $$ {#eq:dispersion}

$$
a &= b \
  &= c
$$ {-}

![The tank.](figures/tank.png){#fig:tank width=60%}

| Depth (cm) | Speed        |
|------------|--------------|
| 2          | $|c|$ = 0.44 |
Table: Measured speeds. {#tab:speeds}

```typst
#pagebreak()
```
```latex
\newpage
```

## Thanks {- #sec:thanks}
"#;
        assert_eq!(to_markdown(&paper), expected);
        round_trip(&paper);
    }

    #[test]
    fn a_default_paper_has_a_tiny_front_matter() {
        assert_eq!(to_markdown(&Paper::default()), "+++\ntitle = \"\"\n+++\n");
        round_trip(&Paper::default());
        assert_eq!(from_markdown("").unwrap(), Paper::default());
    }

    #[test]
    fn the_sample_round_trips() {
        let md = round_trip(&Paper::sample(2));
        assert!(md.contains("\n$$ omega^2 = g k tanh(k h) $$ {#eq:dispersion}\n"), "{md}");
        assert!(md.contains("\nTable: Measured speeds. {#tab:speeds}\n"), "{md}");
        // One paragraph, one line.
        assert!(body(&md).lines().all(|l| !l.ends_with(' ') || l.ends_with("\\ ")), "{md}");
    }

    #[test]
    fn every_block_and_style_round_trips() {
        let fancy = Run {
            text: "fancy".into(),
            bold: true,
            italic: true,
            size: Some(13.5),
            color: Some(Color::rgb(0, 128, 255)),
            font: Some("Fira Sans".into()),
            math: false,
            underline: true,
            strike: true,
            script: crate::model::Script::Super,
            smallcaps: true,
            highlight: true,
            index: None,
            revision: None,
            style: None,
        };
        let runs = vec![
            Run::plain("Plain, "),
            styled("bold", true, false),
            styled("both", true, true),
            styled("italic", false, true),
            styled(" spaced ", true, false),
            Run::plain("next"),
            Run::plain("same style"),
            Run::plain(""),
            fancy.clone(),
            Run { text: "x^2 + [a, b]".into(), math: true, ..Default::default() },
            Run { text: "\"$\" in a string".into(), math: true, ..Default::default() },
            Run { text: String::new(), math: true, italic: true, ..Default::default() },
            Run { font: Some("a\"b}c $ | d".into()), ..Run::plain("odd font") },
            Run { size: Some(0.1 + 0.2), ..Run::plain("") },
            Run::plain(" end "),
        ];
        let mut paper = Paper::sample(1);
        paper.version = 7;
        paper.meta.date = "5 \"December\" 2026, C:\\tmp".into();
        paper.meta.abstract_text = "Two lines\nof 'abstract'.\n".into();
        paper.meta.keywords = (0..12).map(|i| format!("a rather long keyword {i}")).collect();
        paper.math_preamble = "#let s = \"'''\"\n\t#let t = '\\'\r".into();
        paper.layout = Layout {
            name: "JFM".into(),
            width: 500.0,
            margins: Margins { top: 10.0, bottom: 20.5, left: 30.0, right: 40.0 },
            columns: 2,
            font: Some("Libertinus Serif".into()),
            justify: false,
            heading_sizes: [15.0, 13.0, 11.5],
            latex_class: Some(LatexClass {
                name: "jfm".into(),
                options: vec!["12pt".into()],
                preamble: "\\usepackage{amsmath}\n\\newcommand{\\dd}{\\mathrm{d}}".into(),
            }),
            typst_template: Some("template.typ".into()),
            ..Default::default()
        };
        paper.bibliography = Some(Bibliography { file: "refs.bib".into(), style: "apa".into() });
        paper.notations = Some(NotationUse::default());
        let heading = |level, numbered, label: &str| BlockKind::Heading {
            level,
            runs: runs.clone(),
            numbered,
            label: label.into(),
            appendix: false,
        };
        paper.push(heading(1, true, ""));
        paper.push(heading(3, false, "sec:x"));
        paper.push(heading(6, false, "a label with spaces, {braces} and $"));
        paper.push(heading(0, true, ""));
        paper.push(heading(9, true, "sec:deep"));
        paper.push(BlockKind::Heading {
            level: 2,
            runs: vec![],
            numbered: true,
            label: "sec:empty".into(),
            appendix: false,
        });
        paper.push(BlockKind::Heading {
            level: 2,
            runs: vec![],
            numbered: true,
            label: String::new(),
            appendix: false,
        });
        paper.push(paragraph(runs.clone()));
        for align in [Align::Left, Align::Center, Align::Right, Align::Justify] {
            for bullet in [None, Some(0), Some(3)] {
                paper.push(BlockKind::Paragraph(Paragraph { runs: runs.clone(), align, bullet }));
                paper.push(BlockKind::Paragraph(Paragraph { runs: vec![], align, bullet }));
            }
        }
        // Empty paragraphs: without a run, with an empty one, with two.
        paper.push(paragraph(vec![]));
        paper.push(paragraph(vec![Run::plain("")]));
        paper.push(paragraph(vec![Run::plain("")]));
        paper.push(paragraph(vec![Run::plain(""), Run::plain("")]));
        paper.push(paragraph(vec![styled("", true, false)]));
        paper.push(paragraph(vec![Run::plain(" ")]));
        paper.push(paragraph(vec![Run::plain("  ")]));
        paper.push(BlockKind::ListItem { level: 0, ordered: false, runs: runs.clone(), start: None });
        paper.push(BlockKind::ListItem { level: 1, ordered: true, runs: runs.clone(), start: None });
        paper.push(BlockKind::ListItem { level: 2, ordered: true, runs: vec![], start: None });
        paper.push(BlockKind::ListItem { level: 0, ordered: true, runs: vec![Run::plain("")], start: None });
        paper.push(paragraph(vec![Run::plain("between two lists")]));
        paper.push(item(2, false, "a list that starts deep"));
        paper.push(item(4, true, "and goes deeper"));
        paper.push(heading(1, true, ""));
        paper.push(item(3, false, "deep and odd"));
        for source in [
            "",
            " ",
            "a",
            " padded ",
            "a $$ b",
            "$$",
            "$",
            "x $",
            "a $$ {-}",
            "a\nb",
            "a &= b \\\n  &= c\n",
            "\n",
            "\n\na\n\n",
            "a\n$$\nb",
            "a\nb $$ c",
            "a\rb",
            "  indented\n    more  ",
        ] {
            for (numbered, label) in [(true, ""), (false, ""), (true, "eq:a"), (false, "eq with \"quotes\" $$")] {
                paper.push(BlockKind::Equation { source: source.into(), numbered, label: label.into() });
            }
        }
        for width in [None, Some(0.6), Some(1.0), Some(0.0), Some(1.0 / 3.0), Some(0.07), Some(0.57)] {
            paper.push(BlockKind::Figure {
                src: "figures/tank.png".into(),
                caption: runs.clone(),
                label: "fig:tank".into(),
                width,
                panels: vec![],
                alt: String::new(),
                landscape: false,
                wide: false,
                crop: None,
            });
        }
        paper.push(BlockKind::Figure {
            src: String::new(),
            caption: vec![],
            label: String::new(),
            width: None,
            panels: vec![],
            alt: String::new(),
            landscape: false,
            wide: false,
            crop: None,
        });
        paper.push(BlockKind::Figure {
            src: " odd (name) [1] \\ $x$ {a}.png ".into(),
            caption: vec![Run::plain("See [1](2) and ![this](that){#x}")],
            label: "odd label".into(),
            width: None,
            panels: vec![],
            alt: String::new(),
            landscape: false,
            wide: false,
            crop: None,
        });
        for header in [true, false] {
            for (caption, label) in [(vec![], ""), (runs.clone(), ""), (vec![], "tab:a"), (runs.clone(), "tab:b")] {
                let cell = |text: &str| vec![Run::plain(text)];
                paper.push(BlockKind::Table {
                    align: vec![],
                    rows: vec![
                        vec![cell("a | b"), runs.clone(), vec![]],
                        vec![cell("---"), cell(":-:"), cell("-")],
                        vec![cell("$|x|$ and |"), cell(""), cell(" "), cell("more cells")],
                        vec![],
                        vec![cell("lone")],
                        vec![vec![]],
                    ],
                    header,
                    caption: caption.clone(),
                    label: label.into(),
                    spans: vec![],
                    widths: vec![],
                    landscape: false,
                    wide: false,
                });
                paper.push(BlockKind::Table {
                    align: vec![],
                    rows: vec![],
                    header,
                    caption,
                    label: label.into(),
                    spans: vec![],
                    widths: vec![],
                    landscape: false,
                    wide: false,
                });
                paper.push(BlockKind::Table {
                    align: vec![],
                    rows: vec![vec![], vec![cell("-")]],
                    header,
                    caption: vec![],
                    label: String::new(),
                    spans: vec![],
                    widths: vec![],
                    landscape: false,
                    wide: false,
                });
                paper.push(BlockKind::Table {
                    align: vec![],
                    rows: vec![vec![cell("--")]],
                    header,
                    caption: vec![],
                    label: String::new(),
                    spans: vec![],
                    widths: vec![],
                    landscape: false,
                    wide: false,
                });
            }
        }
        for typst in ["", "#pagebreak()", "a\n\nb\n", "\n", "```\ncode\n```", "  ````x\n", "$$\n+++\n# no heading"] {
            for latex in ["", "\\newpage", "\\begin{x}\n\n```\n\\end{x}\n"] {
                paper.push(BlockKind::Raw { typst: typst.into(), latex: latex.into() });
            }
        }
        for source in ["", "def f(x):\n    return x\n", "```\nfenced\n```", "Listing: no\n\n\n"] {
            for language in ["", "python", "c++", "latex", "typst", "text"] {
                for (caption, label) in
                    [(vec![], ""), (vec![Run::plain("The *solver*.")], "lst:solver"), (vec![], "lst x")]
                {
                    paper.push(BlockKind::Code {
                        source: source.into(),
                        language: language.into(),
                        caption,
                        label: label.into(),
                    });
                }
            }
        }
        paper.push(BlockKind::Paragraph(Paragraph {
            runs: vec![Run::plain("Listing: a paragraph")],
            ..Default::default()
        }));
        for kind in ["theorem", "proof", "my-axiom"] {
            for (name, label) in [("", ""), ("Stokes", "thm:stokes"), ("A \"quoted\" {name}", "thm x")] {
                let bold = Run { text: "Bold".into(), bold: true, ..Run::default() };
                for runs in [vec![], vec![Run::plain("::: not a fence")], vec![bold, Run::plain(" and ")]] {
                    paper.push(BlockKind::Theorem { kind: kind.into(), name: name.into(), runs, label: label.into() });
                }
            }
        }
        for header in [true, false] {
            for align in [vec![Align::Left, Align::Center, Align::Right], vec![Align::Right]] {
                let cell = |t: &str| vec![Run::plain(t)];
                let rows = vec![vec![cell("a"), cell("b"), cell("c")], vec![cell("1"), cell("2"), cell("3")]];
                paper.push(BlockKind::Table {
                    rows,
                    header,
                    align: align.clone(),
                    caption: vec![],
                    label: String::new(),
                    spans: vec![],
                    widths: vec![],
                    landscape: false,
                    wide: false,
                });
                paper.push(BlockKind::Table {
                    rows: vec![],
                    header,
                    align,
                    caption: vec![],
                    label: String::new(),
                    spans: vec![],
                    widths: vec![],
                    landscape: false,
                    wide: false,
                });
            }
        }
        for caption in [vec![], vec![Run::plain("::: Both *waves*.")], vec![Run::default()]] {
            let panels = vec![
                Panel { src: "assets/a b.png".into(), caption: vec![Run::plain("Before.")], label: "fig:a".into() },
                Panel { src: "figures/b.fig.json".into(), caption: vec![], label: String::new() },
                Panel { src: "c.typ".into(), caption: vec![Run::plain("![x](y)")], label: "fig c".into() },
            ];
            paper.push(BlockKind::Figure {
                src: String::new(),
                caption,
                label: "fig:ab".into(),
                width: Some(0.9),
                panels,
                alt: String::new(),
                landscape: false,
                wide: false,
                crop: None,
            });
        }
        let cell = |t: &str| vec![Run::plain(t)];
        paper.push(BlockKind::Table {
            rows: vec![
                vec![cell("Run"), cell("Speed"), vec![]],
                vec![cell("a"), cell("1"), cell("2")],
                vec![vec![], cell("3"), cell("4")],
            ],
            header: true,
            align: vec![],
            spans: vec![
                Span { row: 0, column: 1, rows: 1, columns: 2 },
                Span { row: 1, column: 0, rows: 2, columns: 1 },
            ],
            caption: vec![],
            label: String::new(),
            widths: vec![0.0, 0.25, 0.125],
            landscape: false,
            wide: false,
        });
        let md = round_trip(&paper);
        assert!(md.contains("Table: {span=B1:C1,A2:A3 widths=auto,25%,12.5%}\n"), "{md}");
        assert!(md.contains("\n::: {.subfigures #fig:ab width=90%}\n![Before.](assets/a b.png){#fig:a}\n"), "{md}");
        assert!(md.contains("| a | b | c |\n|---|:-:|--:|\n| 1 | 2 | 3 |\n"), "{md}");
        assert!(md.contains("| a | b | c |\n| 1 | 2 | 3 |\nTable: {align=r}\n"), "{md}");
        assert!(md.contains("\n::: {.theorem #thm:stokes name=Stokes}\n**Bold** and\\ \n:::\n"), "{md}");
        assert!(
            md.contains("```python\ndef f(x):\n    return x\n\n```\nListing: The \\*solver\\*. {#lst:solver}\n"),
            "{md}"
        );
        assert!(
            md.contains("[fancy]{color=#0080FF size=13.5 font=\"Fira Sans\" underline strike sup smallcaps .mark}"),
            "{md}"
        );
        assert!(md.contains("[$x^2 + [a, b]$]{math}"), "{md}");
        assert!(md.contains("\n{align=right bullet=3}\n"), "{md}");
        assert!(md.contains("\n# Plain, **bold*both**italic*** spaced **next[same style]{}[]{}***["), "{md}");
    }

    #[test]
    fn paragraphs_of_a_style_are_divs_of_it() {
        let mut paper = Paper {
            math_preamble: "#let note(body) = block(fill: luma(240), body)\n#let vb(x, y) = x\n#let aside(it) = it"
                .into(),
            ..Default::default()
        };

        paper.push(BlockKind::Styled {
            style: "note".into(),
            runs: vec![Run::plain("Mind the "), Run { text: "gap".into(), bold: true, ..Run::default() }],
        });
        paper.push(BlockKind::Styled { style: "aside".into(), runs: vec![] });
        paper.paragraph("After.");
        let md = round_trip(&paper);
        assert!(md.contains("\n::: {custom-style=note}\nMind the **gap**\n:::\n"), "{md}");
        assert_eq!(paper.paragraph_styles(), ["note", "aside"]);
        // pandoc's own, quoted and with other attributes, reads so too.
        let read = from_markdown("::: {custom-style=\"aside\"}\nOne\ntwo.\n:::\n").unwrap();
        assert_eq!(
            read.blocks[0].kind,
            BlockKind::Styled { style: "aside".into(), runs: vec![Run::plain("One two.")] }
        );
        assert_eq!(crate::paper::style_name("Intense Note 2"), "intense-note-2");
        assert_eq!(crate::paper::style_name("1st"), "st");
    }

    #[test]
    fn figures_and_tables_across_the_columns_say_so() {
        let md = "![A wide tank.](tank.png){#fig:wide wide}\n\n| a | b |\n|---|---|\n| 1 | 2 |\nTable: Wide. {wide}\n";
        let paper = from_markdown(md).unwrap();
        assert!(paper.blocks.iter().all(|b| b.wide() && !b.landscape()), "{:?}", paper.blocks);
        let written = round_trip(&paper);
        assert!(written.contains("{#fig:wide wide}"), "{written}");
        assert!(written.contains("Table: Wide. {wide}"), "{written}");
    }

    #[test]
    fn figures_and_tables_on_landscape_pages_say_so() {
        let md = "![A wide tank.](tank.png){#fig:wide landscape}\n\n| a | b |\n|---|---|\n| 1 | 2 |\nTable: Wide. {landscape}\n";
        let paper = from_markdown(md).unwrap();
        assert!(paper.blocks.iter().all(|b| b.landscape()), "{:?}", paper.blocks);
        let written = round_trip(&paper);
        assert!(written.contains("{#fig:wide landscape}"), "{written}");
        assert!(written.contains("Table: Wide. {landscape}"), "{written}");
    }

    #[test]
    fn a_cropped_picture_says_what_is_cut() {
        let paper = from_markdown("![Tank.](tank.png){#fig:tank trim=\"28.35 0 0 3\"}\n").unwrap();
        assert!(matches!(paper.blocks[0].kind, BlockKind::Figure { crop: Some([28.35, 0.0, 0.0, 3.0]), .. }));
        let written = round_trip(&paper);
        assert!(written.contains("{#fig:tank trim=\"28.35 0 0 3\"}"), "{written}");
    }

    #[test]
    fn passages_of_a_style_are_spans_of_it() {
        let mut paper = Paper { math_preamble: "#let term(it) = text(fill: blue, it)".into(), ..Default::default() };
        paper.push(BlockKind::Paragraph(Paragraph {
            runs: vec![
                Run::plain("A "),
                Run { text: "soliton".into(), style: Some("term".into()), ..Run::default() },
                Run::plain(" travels."),
            ],
            ..Paragraph::default()
        }));
        let md = round_trip(&paper);
        assert!(md.contains("A [soliton]{custom-style=term} travels."), "{md}");
        let read = from_markdown("A [word]{custom-style=\"term\" index} here.").unwrap();
        let BlockKind::Paragraph(p) = &read.blocks[0].kind else { panic!() };
        let runs = &p.runs;
        assert_eq!(runs[1].style.as_deref(), Some("term"));
        assert_eq!(runs[1].index.as_deref(), Some(""));
    }

    #[test]
    fn quotations_are_markdown_quotes() {
        let mut paper = Paper::default();
        paper.push(BlockKind::Quote {
            runs: vec![Run::plain("To be, or not "), Run { text: "to be".into(), italic: true, ..Run::default() }],
        });
        paper.push(BlockKind::Quote { runs: vec![Run::plain("Line one\nline two")] });
        paper.paragraph("> not a quote");
        let md = round_trip(&paper);
        assert!(md.contains("> To be, or not *to be*\n\n"), "{md}");
        assert!(md.contains("\\> not a quote"), "{md}");
        // Lines a hand wrapped are one text.
        let read = from_markdown("> Wrapped\n> by hand.\n\nAfter.\n").unwrap();
        assert_eq!(read.blocks[0].kind, BlockKind::Quote { runs: vec![Run::plain("Wrapped by hand.")] });
        assert_eq!(read.blocks.len(), 2);
    }

    #[test]
    fn tracked_changes_are_spans() {
        let mut paper = Paper::default();
        let revision = |kind| Some(Revision { kind, author: "Ana Ruiz".into(), date: "2026-12-01T10:00:00Z".into() });
        paper.push(BlockKind::Paragraph(Paragraph {
            runs: vec![
                Run::plain("Deep "),
                Run { text: "cold ".into(), revision: revision(RevisionKind::Insertion), ..Run::default() },
                Run { text: "warm ".into(), revision: revision(RevisionKind::Deletion), ..Run::default() },
                Run::plain("water."),
            ],
            ..Paragraph::default()
        }));
        let md = round_trip(&paper);
        assert!(
            md.contains("Deep [cold ]{insertion author=\"Ana Ruiz\" date=2026-12-01T10:00:00Z}[warm ]{deletion author=\"Ana Ruiz\" date=2026-12-01T10:00:00Z}water."),
            "{md}"
        );
    }

    #[test]
    fn index_entries_are_spans() {
        let mut paper = Paper::default();
        paper.push(BlockKind::Paragraph(Paragraph {
            runs: vec![
                Run::plain("Of "),
                Run { text: "internal waves".into(), index: Some(String::new()), ..Run::default() },
                Run::plain(" and "),
                Run { text: "tanks".into(), index: Some("Tanks, stratified".into()), ..Run::default() },
                Run::plain("."),
            ],
            ..Paragraph::default()
        }));
        let md = round_trip(&paper);
        assert!(md.contains("Of [internal waves]{index} and [tanks]{index=\"Tanks, stratified\"}."), "{md}");
    }

    #[test]
    fn text_that_looks_like_markup_is_escaped() {
        let texts = [
            "# not a heading",
            "#hashtag",
            "- not an item",
            "-",
            "+ plus",
            "+++",
            "* star",
            "*",
            "**",
            "1. not numbered",
            "12) neither",
            "3.",
            "3.14 is a number",
            "| not | a table |",
            "![not](a figure)",
            "![not](a figure){#fig:x}",
            "```typst",
            "$$ x $$",
            "$$",
            "$",
            "costs $5 and $6",
            "costs \\$5 and $6$ more",
            "$a$$b$",
            "$ unclosed",
            "$x$ {#eq:a}",
            "Table: not a caption",
            "{align=center}",
            "{}",
            "{-}",
            "ends with {#sec:x}",
            "ends with a brace }",
            "[not a span]{color=#FF0000}",
            "[brackets] (and) [more]{",
            "]{x}",
            "back\\slash \\* \\\\ \\",
            "\\",
            "a * b ** c *** d",
            "under_score_d and `code` and <tag> & ~x~ ^y^",
            " leading space",
            "trailing space ",
            "  two each  ",
            " ",
            "tab\there",
            "\ttab first",
            "line\nbreak",
            "carriage\rreturn",
            "\u{a0}no-break spaces\u{a0}",
            "@lamb1932 and @eq:dispersion, e-mail a@b.org",
            "été — ünïcödé 数学 🙂",
            "$x^(*)$ then * and $y_[1]$ then [",
            "maths $a | b$ and a pipe |",
            "$a \\$ b$ and $\"\\\\\"$",
            "\\n is not a line break",
            "+++\n+++",
        ];
        let mut paper = Paper::default();
        for text in texts {
            let runs = vec![Run::plain(text)];
            paper.paragraph(text);
            paper.heading(2, text);
            paper.push(item(0, false, text));
            paper.push(item(1, true, text));
            paper.push(paragraph(vec![styled(text, false, true)]));
            paper.push(paragraph(vec![styled(text, true, false), Run::plain(text)]));
            paper.push(paragraph(vec![Run { size: Some(9.0), ..Run::plain(text) }, styled(text, true, true)]));
            paper.push(paragraph(vec![Run { text: text.into(), math: true, ..Default::default() }]));
            paper.push(BlockKind::Figure {
                src: text.into(),
                caption: runs.clone(),
                label: text.into(),
                width: None,
                panels: vec![],
                alt: String::new(),
                landscape: false,
                wide: false,
                crop: None,
            });
            paper.push(BlockKind::Table {
                align: vec![],
                rows: vec![vec![runs.clone(), runs.clone()], vec![runs.clone()]],
                header: false,
                caption: runs.clone(),
                label: text.into(),
                spans: vec![],
                widths: vec![],
                landscape: false,
                wide: false,
            });
            paper.push(BlockKind::Heading {
                level: 1,
                runs: runs.clone(),
                numbered: false,
                label: text.into(),
                appendix: false,
            });
            paper.push(BlockKind::Equation { source: text.into(), numbered: true, label: text.into() });
            paper.push(BlockKind::Raw { typst: text.into(), latex: text.into() });
            paper.meta.title = text.into();
            paper.meta.abstract_text = text.into();
            paper.meta.keywords.push(text.into());
            paper.math_preamble = text.into();
        }
        round_trip(&paper);
        // Each text alone, first in the file.
        for text in texts {
            let mut paper = Paper::default();
            paper.paragraph(text);
            paper.meta.title = text.into();
            paper.math_preamble = text.into();
            round_trip(&paper);
        }
    }

    /// Texts drawn from the characters that mean something, in every
    /// place a text goes.
    #[test]
    fn random_texts_round_trip() {
        let alphabet: Vec<char> = "ab 1.-+*#$\\[]{}()|!`\"'=:%@_\n\t~é".chars().collect();
        let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
        let mut next = |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % n as u64) as usize
        };
        for _ in 0..400 {
            let mut text = |max: usize| -> String { (0..next(max)).map(|_| alphabet[next(alphabet.len())]).collect() };
            let mut runs = vec![];
            for _ in 0..4 {
                let style = text(2).len() + 2 * text(2).len() + 4 * text(3).len();
                runs.push(Run {
                    text: text(9),
                    bold: style & 1 > 0,
                    italic: style & 2 > 0,
                    size: (style == 8).then_some(12.5),
                    color: (style == 9).then_some(Color::rgb(1, 2, 3)),
                    font: (style == 10).then(|| text(6)),
                    math: style == 11,
                    underline: style == 5,
                    strike: style == 6,
                    script: match style {
                        7 => crate::model::Script::Super,
                        3 => crate::model::Script::Sub,
                        _ => crate::model::Script::Normal,
                    },
                    smallcaps: style == 4,
                    index: None,
                    revision: None,
                    style: None,
                    highlight: false,
                });
            }
            let single = text(12).replace(['\n', '\t'], " ");
            let paper = of(vec![
                paragraph(runs.clone()),
                BlockKind::Heading { level: 2, runs: runs.clone(), numbered: true, label: text(6), appendix: false },
                BlockKind::ListItem { level: 1, ordered: true, runs: runs.clone(), start: None },
                BlockKind::Figure {
                    src: text(8),
                    caption: runs.clone(),
                    label: text(6),
                    width: None,
                    panels: vec![],
                    alt: String::new(),
                    landscape: false,
                    wide: false,
                    crop: None,
                },
                BlockKind::Figure {
                    src: String::new(),
                    caption: runs.clone(),
                    label: text(6),
                    width: None,
                    panels: vec![Panel { src: text(8), caption: runs.clone(), label: text(6) }],
                    alt: String::new(),
                    landscape: false,
                    wide: false,
                    crop: None,
                },
                BlockKind::Table {
                    align: vec![],
                    rows: vec![vec![runs.clone(), vec![Run::plain(text(9))]], vec![runs.clone()]],
                    header: true,
                    caption: runs.clone(),
                    label: text(6),
                    spans: vec![],
                    widths: vec![],
                    landscape: false,
                    wide: false,
                },
                BlockKind::Equation { source: text(14), numbered: false, label: text(6) },
                BlockKind::Raw { typst: text(14), latex: text(14) },
                paragraph(vec![Run::plain(single)]),
            ]);
            round_trip(&paper);
        }
    }

    /// Whatever a file holds, it is read without a failure, and what was
    /// read is written and read back the same.
    #[test]
    fn random_files_are_read() {
        let pieces = [
            "a",
            "b ",
            " ",
            "  ",
            "\n",
            "\n\n",
            "# ",
            "## ",
            "- ",
            "* ",
            "+ ",
            "1. ",
            "2) ",
            "$$",
            "$",
            "|",
            "---",
            ":-:",
            "```",
            "```typst",
            "```latex",
            "![",
            "](",
            ")",
            "[",
            "]",
            "{",
            "}",
            "{-}",
            "{#a:b}",
            "{align=center}",
            "Table:",
            "**",
            "*",
            "\\",
            "=",
            "\"",
            "+++",
            "\t",
            "é",
            "width=50%",
            "\r\n",
            "{math}",
            "{size=x color=y}",
        ];
        let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
        let mut next = |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % n as u64) as usize
        };
        for _ in 0..3000 {
            let md: String = (0..next(40)).map(|_| pieces[next(pieces.len())]).collect();
            if let Ok(paper) = from_markdown(&md) {
                round_trip(&paper);
            }
        }
    }

    #[test]
    fn lists_keep_their_levels_and_number_themselves() {
        let paper = of(vec![
            item(0, true, "one"),
            item(0, true, "two"),
            item(1, false, "a bullet"),
            item(1, true, "a first"),
            item(1, true, "a second"),
            item(2, true, "deeper"),
            item(0, true, "three"),
            item(1, true, "again from one"),
            item(0, false, "a bullet"),
            item(0, true, "from one"),
        ]);
        let md = round_trip(&paper);
        let expected = "1. one\n2. two\n  - a bullet\n  1. a first\n  2. a second\n    1. deeper\n3. three\n  1. again from one\n- a bullet\n1. from one\n";
        assert_eq!(body(&md), expected);
        // Levels that skip: four spaces per level, as it would be read.
        let md = round_trip(&of(vec![item(0, false, "a"), item(2, false, "b"), item(4, false, "c")]));
        assert_eq!(body(&md), "- a\n        - b\n                - c\n");
        round_trip(&of(vec![item(1, false, "a"), item(255, true, "b")]));
        round_trip(&of(vec![item(2, false, "a")]));
        round_trip(&of(vec![item(0, false, "a"), paragraph(vec![Run::plain("b")]), item(2, false, "c")]));
    }

    #[test]
    fn only_what_differs_from_the_default_layout_is_written() {
        let mut paper = Paper::default();
        paper.layout.size = 10.0;
        paper.layout.margins.left = 60.0;
        paper.layout.heading_font = Some("Fira Sans".into());
        let md = round_trip(&paper);
        let expected = "+++\ntitle = \"\"\n\n[layout]\nsize = 10.0\nheading_font = \"Fira Sans\"\n\n[layout.margins]\nleft = 60.0\n+++\n";
        assert_eq!(md, expected);
        // A hand may write whole numbers, and leave the rest out.
        let read = from_markdown("+++\n[layout]\nsize = 12\ncolumns = 2\nmargins = { top = 30 }\n+++\n").unwrap();
        let mut layout = Layout { size: 12.0, columns: 2, ..Default::default() };
        layout.margins.top = 30.0;
        assert_eq!(read.layout, layout);
        // A layout written whole stands without the default one.
        let whole = "+++\n[layout]\ndefaults = false\nname = \"\"\nwidth = 100.0\nheight = 200.0\nsize = 9.0\nmargins = { top = 1.0, bottom = 2.0, left = 3.0, right = 4.0 }\n+++\n";
        let read = from_markdown(whole).unwrap().layout;
        assert_eq!((read.width, read.size, read.margins.right, read.name.as_str()), (100.0, 9.0, 4.0, ""));
        assert_eq!(difference(&table_of(&Margins::all(1.0)), &table_of(&Layout::default())), None);
    }

    #[test]
    fn a_file_edited_by_hand_is_read() {
        let md =
            "\u{feff}\r\n\r\n+++\r\ntitle = \"By hand\"\r\nunknown = 3\r\n\r\n[[authors]]\r\nname = \"Ada\"\r\n+++\r\n\
# Intro   {#sec:intro .class key=value}\n\
A paragraph\n  wrapped by hand,\non three lines.\n\n\n\n\
Another with *italic*, **bold** and ***both***, a [span]{bold color=#00ff00 what=ever} and [a link](http://x.org).\n\
####### Deep {.unnumbered}\n\
#NoSpace is text\n\
* a star\n\
+ a plus\n\
\x20   - four spaces\n\
\t- a tab\n\
\x20       1) deeper\n\n\
- after a blank line\n\
$$ a = b $$\n\
$$ c = d\n   + e $$ {#eq:two}\n\
$$\nf\n$${- #eq:three}\n\
![A figure](assets/a.png)\n\
![Half](assets/b.png) {width=0.5 #fig:b}\n\
| a | b\n\
|:--|--:|\n\
| 1 | 2 | 3 |\n\n\
Table: Too far to be its caption\n\n\
|x|\n\
Table: Close {#tab:x}\n\
```\nno language\n```\n\n\
```latex\nits counterpart\n```\n\
# Raw\n\
```latex\nalone\n```\n\
~~~\nnot a fence\n~~~\n\
{align=right unknown}\n\
Right.\n\
{align=sideways}\n\n\
Last, with a trailing backslash\\\n\
$$\nnot closed";
        let paper = from_markdown(md).unwrap();
        assert_eq!(paper.meta.title, "By hand");
        assert_eq!(paper.meta.authors, [Author { name: "Ada".into(), ..Default::default() }]);
        assert_eq!(paper.layout, Layout::default());
        let plain = |text: &str| vec![Run::plain(text)];
        let cells = |texts: &[&str]| texts.iter().map(|t| plain(t)).collect::<Vec<_>>();
        let expected = of(vec![
            BlockKind::Heading {
                level: 1,
                runs: plain("Intro"),
                numbered: true,
                label: "sec:intro".into(),
                appendix: false,
            },
            paragraph(plain("A paragraph wrapped by hand, on three lines.")),
            paragraph(vec![
                Run::plain("Another with "),
                styled("italic", false, true),
                Run::plain(", "),
                styled("bold", true, false),
                Run::plain(" and "),
                styled("both", true, true),
                Run::plain(", a "),
                Run { text: "span".into(), bold: true, color: Some(Color::rgb(0, 255, 0)), ..Default::default() },
                Run::plain(" and [a link](http://x.org)."),
            ]),
            BlockKind::Heading {
                level: 7,
                runs: plain("Deep"),
                numbered: false,
                label: String::new(),
                appendix: false,
            },
            paragraph(plain("#NoSpace is text")),
            item(0, false, "a star"),
            item(0, false, "a plus"),
            item(1, false, "four spaces"),
            item(1, false, "a tab"),
            item(2, true, "deeper"),
            item(0, false, "after a blank line"),
            BlockKind::Equation { source: "a = b".into(), numbered: true, label: String::new() },
            BlockKind::Equation { source: "c = d\n   + e".into(), numbered: true, label: "eq:two".into() },
            BlockKind::Equation { source: "f".into(), numbered: false, label: "eq:three".into() },
            BlockKind::Figure {
                src: "assets/a.png".into(),
                caption: plain("A figure"),
                label: String::new(),
                width: None,
                panels: vec![],
                alt: String::new(),
                landscape: false,
                wide: false,
                crop: None,
            },
            BlockKind::Figure {
                src: "assets/b.png".into(),
                caption: plain("Half"),
                label: "fig:b".into(),
                width: Some(0.5),
                panels: vec![],
                alt: String::new(),
                landscape: false,
                wide: false,
                crop: None,
            },
            BlockKind::Table {
                align: vec![Align::Left, Align::Right],
                rows: vec![cells(&["a", "b"]), cells(&["1", "2", "3"])],
                header: true,
                caption: vec![],
                label: String::new(),
                spans: vec![],
                widths: vec![],
                landscape: false,
                wide: false,
            },
            BlockKind::Table {
                align: vec![],
                rows: vec![],
                header: true,
                caption: plain("Too far to be its caption"),
                label: String::new(),
                spans: vec![],
                widths: vec![],
                landscape: false,
                wide: false,
            },
            BlockKind::Table {
                align: vec![],
                rows: vec![cells(&["x"])],
                header: false,
                caption: plain("Close"),
                label: "tab:x".into(),
                spans: vec![],
                widths: vec![],
                landscape: false,
                wide: false,
            },
            BlockKind::Raw { typst: "no language".into(), latex: "its counterpart".into() },
            BlockKind::Heading { level: 1, runs: plain("Raw"), numbered: true, label: String::new(), appendix: false },
            BlockKind::Raw { typst: String::new(), latex: "alone".into() },
            paragraph(plain("~~~ not a fence ~~~")),
            BlockKind::Paragraph(Paragraph { runs: plain("Right."), align: Align::Right, bullet: None }),
            paragraph(vec![]),
            paragraph(plain("Last, with a trailing backslash ")),
            BlockKind::Equation { source: "not closed".into(), numbered: true, label: String::new() },
        ]);
        for (read, expected) in paper.blocks.iter().zip(&expected.blocks) {
            assert_eq!(read, expected);
        }
        assert_eq!(paper.blocks.len(), expected.blocks.len());
        assert_eq!(paper.next_id, paper.blocks.len() as u64 + 1);
        assert_eq!(paper.blocks.iter().map(|b| b.id).collect::<Vec<_>>(), (1..=27).collect::<Vec<_>>());
        // What was read is written in the format's own hand, and stays.
        round_trip(&paper);
    }

    #[test]
    fn a_file_without_front_matter_is_its_text() {
        let paper = from_markdown("# Title\n\nSome text.\n").unwrap();
        assert_eq!(paper.meta, Meta::default());
        assert_eq!(paper.blocks.len(), 2);
        assert_eq!(paper.blocks[1].text(), "Some text.");
        assert_eq!(paper.version, 1);
    }

    #[test]
    fn a_broken_front_matter_is_an_error() {
        let unclosed = from_markdown("+++\ntitle = \"a\"\n\n# Text\n").unwrap_err();
        assert!(unclosed.contains("not closed"), "{unclosed}");
        let toml = from_markdown("+++\ntitle = \n+++\n").unwrap_err();
        assert!(toml.starts_with("front matter: "), "{toml}");
        let layout = from_markdown("+++\n[layout]\ncolumns = \"two\"\n+++\n").unwrap_err();
        assert!(layout.starts_with("front matter, layout: "), "{layout}");
        let version = from_markdown("+++\nversion = \"one\"\n+++\n").unwrap_err();
        assert!(version.contains("version"), "{version}");
        let authors = from_markdown("+++\nauthors = \"Ada\"\n+++\n").unwrap_err();
        assert!(authors.starts_with("front matter, title block: "), "{authors}");
    }

    #[test]
    fn the_version_is_written_when_it_is_not_the_first() {
        let paper = Paper { version: 2, ..Default::default() };
        assert_eq!(round_trip(&paper), "+++\nversion = 2\ntitle = \"\"\n+++\n");
    }
}

#[cfg(test)]
mod comment_tests {
    use super::*;
    use crate::paper::{Comment, Reply};

    #[test]
    fn comments_are_kept_in_the_title_block() {
        let mut paper = from_markdown("# Waves\n\nWaves in a tank. A tank of water.\n").unwrap();
        let tank = paper.find("tank", true)[1];
        let (quote, occurrence) = paper.anchor(tank).unwrap();
        assert_eq!((quote.as_str(), occurrence), ("tank", 1));
        paper.comments.push(Comment {
            quote,
            occurrence,
            text: "Which \"tank\"?\nThe big one.".into(),
            author: "Ada".into(),
            date: "2026-12-06T09:30:00Z".into(),
            replies: vec![Reply { text: "Yes.".into(), author: "Joseph".into(), date: String::new() }],
            resolved: false,
        });
        let md = to_markdown(&paper);
        assert!(md.contains("[[comments]]") && md.contains("[[comments.replies]]"), "{md}");
        let back = from_markdown(&md).unwrap();
        assert_eq!(back.comments, paper.comments);
        assert_eq!(back.comment_place(&back.comments[0]), Some(tank));
        // Its words changed: the comment has no place, and is kept.
        let mut edited = from_markdown(&md.replace("A tank of", "A basin of")).unwrap();
        assert_eq!(edited.comment_place(&edited.comments[0]), None);
        edited.comments[0].occurrence = 0;
        assert!(edited.comment_place(&edited.comments[0]).is_some());
    }
}

#[cfg(test)]
mod link_tests {
    use super::*;

    #[test]
    fn links_are_kept_as_they_are_written() {
        let text = "Read [the guide](https://x.org/a_b?c=1&d=*2*), www.y.org and <https://z.org>.";
        let mut paper = Paper::default();
        paper.paragraph(text);
        let markdown = to_markdown(&paper);
        let back = from_markdown(&markdown).unwrap();
        assert_eq!(back.blocks[0].text(), text, "{markdown}");
        // As typed in the file.
        let typed = from_markdown("A [link](https://x.org) here.\n").unwrap();
        assert_eq!(typed.blocks[0].text(), "A [link](https://x.org) here.");
    }
}

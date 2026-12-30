//! Displayed formulas, written and read: `$$ a = b $$ {#eq:name}`.
//!
//! What is between the `$$` is Typst's math syntax and is kept to the letter: whether it makes sense
//! is for the typesetting to say, not for the file.

use decker_text::markdown::Attrs;

use crate::block::{BlockAttrs, BlockKind, Equation, Paragraph};

use super::blocks::{Draft, Reader};
use super::syntax::{join_attrs, read_common, split_attrs, write_common};

/// The sign that opens and closes a displayed formula.
const FENCE: &str = "$$";

/// Writes a formula: `$$ source $$ {#eq:name}` on one line, or its lines between two `$$`
/// lines.
pub(super) fn write(equation: &Equation, block: &BlockAttrs) -> Vec<String> {
    let mut attrs = Attrs::default();
    write_common(block, &mut attrs);
    if !equation.numbered {
        attrs.class("unnumbered");
    }
    if equation.aligned {
        attrs.class("aligned");
    }
    if equation.lettered {
        attrs.class("lettered");
    }
    if !equation.alt.is_empty() {
        attrs.pair("alt", &equation.alt);
    }
    let source = equation.source.trim();
    if !source.contains('\n') {
        return vec![join_attrs(&format!("{FENCE} {source} {FENCE}"), &attrs)];
    }
    let mut lines = vec![FENCE.to_string()];
    lines.extend(source.lines().map(str::to_string));
    lines.push(join_attrs(FENCE, &attrs));
    lines
}

/// Reads the formula that starts at line `at`, and gives the line after it. Words after the closing
/// `$$` that are no attributes are the paragraph that follows: a file written by hand has them, and
/// none may be lost.
pub(super) fn read(reader: &Reader, lines: &[&str], at: usize, drafts: &mut Vec<Draft>) -> usize {
    let opening = lines[at].trim_start()[FENCE.len()..].to_string();
    // On one line: `$$ source $$ {attributes}`.
    if let Some(close) = opening.find(FENCE) {
        add(reader, opening[..close].trim(), &opening[close + FENCE.len()..], drafts);
        return at + 1;
    }
    // On several: everything up to the line that starts with `$$`, or to the end.
    let inside = lines[at + 1..].iter().take_while(|line| !line.trim_start().starts_with(FENCE)).count();
    let mut source: Vec<&str> = vec![opening.trim()];
    source.extend(&lines[at + 1..at + 1 + inside]);
    let closing = lines.get(at + 1 + inside).map_or("", |line| &line.trim_start()[FENCE.len()..]);
    add(reader, source.join("\n").trim(), closing, drafts);
    (at + 2 + inside).min(lines.len())
}

/// Adds a formula, from its source and what follows the closing `$$`.
fn add(reader: &Reader, source: &str, after: &str, drafts: &mut Vec<Draft>) {
    let (words, attrs) = split_attrs(after);
    let attrs = attrs.unwrap_or_default();
    let mut block = BlockAttrs::default();
    read_common(&attrs, &["unnumbered", "-", "alt", "aligned", "lettered"], &mut block);
    let numbered = !(attrs.has("unnumbered") || attrs.has("-"));
    let alt = attrs.get("alt").unwrap_or_default().to_string();
    let (aligned, lettered) = (attrs.has("aligned"), attrs.has("lettered"));
    let equation = Equation { source: source.to_string(), numbered, alt, aligned, lettered };
    drafts.push((block, BlockKind::Equation(equation)));
    if !words.trim().is_empty() {
        let text = reader.text(words.trim());
        drafts.push((BlockAttrs::default(), BlockKind::Paragraph(Paragraph { text })));
    }
}

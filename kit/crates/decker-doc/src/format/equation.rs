//! Displayed formulas, written and read.

use decker_text::markdown::Attrs;

use crate::block::{BlockAttrs, BlockKind, Equation};

use super::blocks::Draft;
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

/// Reads the formula that starts at line `at`, and gives the line after it.
pub(super) fn read(lines: &[&str], at: usize, drafts: &mut Vec<Draft>) -> usize {
    let opening = lines[at].trim_start()[FENCE.len()..].to_string();
    // On one line: `$$ source $$ {attributes}`.
    if let Some(close) = opening.find(FENCE) {
        drafts.push(draft(opening[..close].trim(), &opening[close + FENCE.len()..]));
        return at + 1;
    }
    // On several: everything up to the line that starts with `$$`, or to the end.
    let inside = lines[at + 1..].iter().take_while(|line| !line.trim_start().starts_with(FENCE)).count();
    let mut source: Vec<&str> = vec![opening.trim()];
    source.extend(&lines[at + 1..at + 1 + inside]);
    let closing = lines.get(at + 1 + inside).map_or("", |line| &line.trim_start()[FENCE.len()..]);
    drafts.push(draft(source.join("\n").trim(), closing));
    (at + 2 + inside).min(lines.len())
}

/// A formula from its source and what follows the closing `$$`.
fn draft(source: &str, after: &str) -> Draft {
    let attrs = split_attrs(after).1.unwrap_or_default();
    let mut block = BlockAttrs::default();
    read_common(&attrs, &mut block);
    let numbered = !(attrs.has("unnumbered") || attrs.has("-"));
    let alt = attrs.get("alt").unwrap_or_default().to_string();
    (block, BlockKind::Equation(Equation { source: source.to_string(), numbered, alt }))
}

//! Numbers written in the source as fixed text, instead of asked of Typst.
//!
//! Typst counts by looking through the document it has just laid out, and lays out again what
//! read a count that changed. Here the numbers are worked out beforehand ([`Numbers::count`]) and
//! [`fixed`] writes them in the source: Typst has nothing left to look up for them. The same
//! function serves three trials, which differ only by the numbers it is given: those of the last
//! whole build (numbering on demand), those of the document as it is, or, for a chapter alone,
//! those of the things outside it.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::ops::Range;

use decker_doc::{Block, BlockId, BlockKind, Document};
use decker_text::{InlineKind, Text};
use decker_typeset::Written;

/// What a thing without a number shows where its number would be.
pub const PROVISIONAL: &str = "•";

/// What everything numbered prints.
#[derive(Debug, Clone, Default)]
pub struct Numbers {
    /// The number of a block: `3.2`, `(14)`, `Figure 5`.
    blocks: HashMap<BlockId, String>,
    /// What a reference to a label prints: `Section 3.2`.
    references: HashMap<String, String>,
    /// The rank of a cited work in the list of entries.
    entries: HashMap<String, usize>,
    /// The entries cited, in the order of the list.
    cited: Vec<String>,
}

/// The entries a text cites and how many notes it has, those inside its notes included.
fn cited_in(text: &Text, entries: &mut Vec<String>, notes: &mut usize) {
    for inline in text.inlines() {
        match &inline.kind {
            InlineKind::Citation(citation) => entries.extend(citation.items.iter().map(|item| item.key.clone())),
            InlineKind::Note(note) => {
                *notes += 1;
                cited_in(&note.content, entries, notes);
            }
            _ => {}
        }
    }
}

/// The entries some blocks cite, in order, and how many notes they have.
pub fn cited(blocks: &[Block]) -> (Vec<String>, usize) {
    let (mut entries, mut notes) = (Vec::new(), 0);
    for block in blocks {
        for text in block.kind.parts().iter().filter_map(|part| block.kind.text(part)) {
            cited_in(text, &mut entries, &mut notes);
        }
    }
    (entries, notes)
}

impl Numbers {
    /// Numbers a document as its layout asks: through the document, or by chapter.
    pub fn count(document: &Document) -> Numbers {
        let by_section = document.layout.numbering.equations_by_section;
        let mut numbers = Numbers::default();
        let (mut headings, mut equations, mut figures, mut tables) = (Vec::new(), 0, 0, 0);
        for block in document.blocks() {
            let section = headings.first().copied().unwrap_or(0);
            let within = |count: usize| if by_section { format!("{section}.{count}") } else { count.to_string() };
            let (own, named) = match &block.kind {
                BlockKind::Heading(heading) if heading.numbered => {
                    let level = usize::from(heading.level.max(1));
                    headings.resize(level, 0);
                    headings[level - 1] += 1;
                    if level == 1 && by_section {
                        (equations, figures, tables) = (0, 0, 0);
                    }
                    let number = headings.iter().map(usize::to_string).collect::<Vec<_>>().join(".");
                    (number.clone(), format!("Section~{number}"))
                }
                BlockKind::Equation(equation) if equation.numbered => {
                    equations += 1;
                    let number = within(equations);
                    // Typst drops the brackets in a reference when the number is a pattern, not
                    // when a function makes it, as it does by section.
                    let named = if by_section { format!("({number})") } else { number.clone() };
                    (format!("({number})"), format!("Equation~{named}"))
                }
                BlockKind::Figure(_) => {
                    figures += 1;
                    (format!("Figure~{}", within(figures)), format!("Figure~{}", within(figures)))
                }
                BlockKind::Table(_) => {
                    tables += 1;
                    (format!("Table~{}", within(tables)), format!("Table~{}", within(tables)))
                }
                _ => continue,
            };
            numbers.blocks.insert(block.id, own);
            if let Some(label) = &block.attrs.label {
                numbers.references.insert(label.clone(), named);
            }
        }
        numbers.list(&cited(document.blocks()).0);
        numbers
    }

    /// Adds entries to the end of the list, each once.
    fn list(&mut self, entries: &[String]) {
        for entry in entries {
            if !self.entries.contains_key(entry) {
                self.cited.push(entry.clone());
                self.entries.insert(entry.clone(), self.cited.len());
            }
        }
    }
}

/// What is fixed in a source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// Every number.
    Everything,
    /// The numbers of the things outside these blocks: Typst counts the others.
    Outside,
}

/// The template with functions that take their number as text.
///
/// The pieces replaced are those that ask Typst for a count. A piece that is no longer in the
/// template stops the trial: what it would measure is not decker's.
pub fn template() -> Result<String, String> {
    let mut text = decker_typeset::template().to_string();
    let changes = [
        ("#counter(heading).display(it.numbering)]))", "#((it.numbering)())]))"),
        ("[#counter(heading).display(it.numbering)#h(0.6em)]", "[#((it.numbering)())#h(0.6em)]"),
        ("#let figure-block(pictures,", "#let figure-block(number: none, pictures,"),
        ("    caption: caption,\n    kind: image,", "    caption: numbered-caption(number, caption),\n    numbering: none,\n    kind: image,"),
        ("#let table-block(\n", "#let table-block(\n  number: none,\n"),
        ("    caption: caption,\n    kind: table,", "    caption: numbered-caption(number, caption),\n    numbering: none,\n    kind: table,"),
        ("  show figure.where(kind: table): set figure(\n    supplement: layout.captions.table,\n    numbering: if numbers.figures-by-section { by-section(table-pattern) } else { table-pattern },\n  )\n", ""),
    ];
    for (from, to) in changes {
        if text.matches(from).count() != 1 {
            return Err(format!("the template changed: {from:?} is not in it once"));
        }
        text = text.replace(from, to);
    }
    text.push_str(
        "\n#let fixed-equation(number, body) = block(width: 100%, above: 1.2em, below: 1em, {\n\
           set math.equation(numbering: none)\n  place(end + horizon, number)\n  body\n})\n\
         #let bare(body) = body\n",
    );
    // Typst reads a file from top to bottom: what the blocks call must come before them.
    let (head, tail) = text.split_once("// A figure. `pictures`").ok_or("the template changed: no figures")?;
    let caption = "#let numbered-caption(number, body) = if number == none { body } else { [#number: #body] }\n";
    Ok(format!("{head}{caption}// A figure. `pictures`{tail}"))
}

/// Writes numbers in a source, for the blocks of a range of the document.
pub fn fixed(document: &Document, written: &Written, range: &Range<usize>, numbers: &Numbers, scope: Scope) -> String {
    let inside = &document.blocks()[range.clone()];
    let ids: HashMap<BlockId, &Block> = inside.iter().map(|block| (block.id, block)).collect();
    let own: HashSet<&str> = inside.iter().filter_map(|block| block.attrs.label.as_deref()).collect();
    let mut out = String::with_capacity(written.source.len());
    let mut at = None;
    for (place, id) in &written.blocks {
        let Some(block) = ids.get(id) else { continue };
        // What is between two blocks (blank lines, rules) stays as it is.
        if let Some(at) = at.filter(|at| *at < place.start) {
            out.push_str(&written.source[at..place.start]);
        }
        at = Some(place.end);
        let source = &written.source[place.clone()];
        let source = references(source, numbers, if scope == Scope::Outside { &own } else { &NONE });
        match scope {
            Scope::Everything => out.push_str(&numbered(&source, block, numbers)),
            Scope::Outside => out.push_str(&source),
        }
    }
    out.push_str("\n\n");
    out
}

/// No label is left to Typst.
static NONE: std::sync::LazyLock<HashSet<&'static str>> = std::sync::LazyLock::new(HashSet::new);

/// Writes what references and citations print, but for the references to `own` labels.
fn references(source: &str, numbers: &Numbers, own: &HashSet<&str>) -> String {
    let mut out = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(at) = rest.find("[#ref(<").into_iter().chain(rest.find("[#cite(<")).min() {
        let (before, call) = rest.split_at(at + 1);
        out.push_str(before);
        let end = call.find(">);").map_or(call.len(), |end| end + 3);
        let name = call[..end].split_once('<').and_then(|(_, name)| name.strip_suffix(">);")).unwrap_or_default();
        if call.starts_with("#cite") {
            let rank = numbers.entries.get(name).map_or_else(|| PROVISIONAL.to_string(), usize::to_string);
            let _ = write!(out, "\\[{rank}\\]");
        } else if own.contains(name) {
            out.push_str(&call[..end]);
        } else {
            out.push_str(numbers.references.get(name).map_or(PROVISIONAL, String::as_str));
        }
        rest = &call[end..];
    }
    out.push_str(rest);
    out
}

/// Writes the number of a block in its call.
fn numbered(source: &str, block: &Block, numbers: &Numbers) -> String {
    let number = numbers.blocks.get(&block.id).map_or(PROVISIONAL, String::as_str);
    match &block.kind {
        BlockKind::Heading(heading) if heading.numbered => {
            source.replacen("#heading(", &format!("#heading(numbering: (..n) => {number:?}, "), 1)
        }
        BlockKind::Equation(equation) if equation.numbered => {
            let end = source.rfind('$').map_or(source.len(), |end| end + 1);
            format!("#decker.fixed-equation({number:?}, {}){}", &source[..end], &source[end..])
        }
        BlockKind::Figure(_) => source.replacen("-block(", &format!("-block(number: [{number}], "), 1),
        BlockKind::Table(_) => source.replacen("-block(", &format!("-block(number: [{number}], "), 1),
        _ => source.to_string(),
    }
}

/// The citations of a document in the order of its list, unseen: the list needs them, and the
/// text prints their numbers without them.
pub fn unseen_citations(numbers: &Numbers) -> String {
    let mut out = String::from("#place(hide[");
    for entry in &numbers.cited {
        let _ = write!(out, "#cite(<{entry}>) ");
    }
    out.push_str("])\n\n");
    out
}

//! Code listings and raw markup, written and read.
//!
//! Both are between two lines of backticks. Code names its language after the first; raw
//! markup names the output it is for, `{=typst}` or `{=latex}`:
//!
//! ````text
//! ```python
//! print("tide")
//! ```
//!
//! : How the tide is printed. {#lst:tide}
//!
//! ```{=typst}
//! #v(1cm)
//! ```
//! ```{=latex}
//! \vspace{1cm}
//! ```
//! ````
//!
//! The two raw blocks above are one block of the document, given for both outputs,
//! because the second follows the first with no empty line between them.
//!
//! `{=typst .from-here}` is Typst whose rules also hold for what follows the block.

use decker_text::markdown::Attrs;

use crate::block::{BlockAttrs, BlockKind, Code, Raw};

use super::blocks::{Draft, Reader};
use super::scan::{backticks, indent_of, strip_indent};
use super::syntax::{caption_line, read_caption, read_common, write_common};

/// What follows the backticks of raw markup for Typst.
const TYPST: &str = "{=typst}";
/// The same, for rules that hold from there on.
const TYPST_FROM_HERE: &str = "{=typst .from-here}";
/// What follows the backticks of raw markup for LaTeX.
const LATEX: &str = "{=latex}";

/// Writes text between two lines of backticks, longer than any that starts a line of the text.
fn fence(info: &str, source: &str) -> Vec<String> {
    let longest = source.split('\n').map(backticks).max();
    let ticks = "`".repeat(longest.unwrap_or(0).max(2) + 1);
    let mut lines = vec![format!("{ticks}{info}")];
    // `split` and not `lines`: a last empty line of the source is kept.
    lines.extend(source.split('\n').map(str::to_string));
    lines.push(ticks);
    lines
}

/// Writes a code listing.
pub(super) fn write(code: &Code, block: &BlockAttrs) -> Vec<String> {
    let mut lines = fence(&code.language, &code.source);
    let mut attrs = Attrs::default();
    write_common(block, &mut attrs);
    if let Some(caption) = caption_line(&code.caption, &attrs) {
        lines.extend([String::new(), caption]);
    }
    lines
}

/// Writes raw markup: what is for Typst, then what is for LaTeX when there is some.
pub(super) fn write_raw(raw: &Raw) -> Vec<String> {
    let mut lines = Vec::new();
    if !raw.typst.is_empty() || raw.latex.is_empty() || raw.from_here {
        lines.extend(fence(if raw.from_here { TYPST_FROM_HERE } else { TYPST }, &raw.typst));
    }
    if !raw.latex.is_empty() {
        lines.extend(fence(LATEX, &raw.latex));
    }
    lines
}

/// Reads what is between the backticks that open at line `at`: gives what follows the
/// opening backticks, the text, and the line after the closing ones.
fn read_fence<'a>(lines: &[&'a str], at: usize) -> (&'a str, String, usize) {
    let ticks = backticks(lines[at]);
    // The code may be indented as a whole, with its fences.
    let depth = indent_of(lines[at]);
    let info = lines[at].trim()[ticks..].trim();
    let closes = |line: &&str| backticks(line) >= ticks && line.trim().chars().all(|c| c == '`');
    let inside = lines[at + 1..].iter().take_while(|line| !closes(line)).count();
    let source: Vec<&str> = lines[at + 1..at + 1 + inside].iter().map(|line| strip_indent(line, depth)).collect();
    // Without closing backticks, the code goes to the end.
    (info, source.join("\n"), (at + 2 + inside).min(lines.len()))
}

/// Reads the code or the raw markup that starts at line `at`, and gives the line after
/// it.
pub(super) fn read(reader: &Reader, lines: &[&str], at: usize, drafts: &mut Vec<Draft>) -> usize {
    let (info, source, mut next) = read_fence(lines, at);
    let mut block = BlockAttrs::default();
    let kind = match info {
        TYPST | TYPST_FROM_HERE => {
            let mut raw = Raw { typst: source, latex: String::new(), from_here: info == TYPST_FROM_HERE };
            // What is for LaTeX follows on the very next line.
            if lines.get(next).is_some_and(|line| backticks(line) > 0) {
                let (info, latex, after) = read_fence(lines, next);
                if info == LATEX {
                    raw.latex = latex;
                    next = after;
                }
            }
            BlockKind::Raw(raw)
        }
        LATEX => BlockKind::Raw(Raw { latex: source, ..Raw::default() }),
        language => {
            let mut code = Code { source, language: language.to_string(), ..Code::default() };
            if let Some((caption, attrs, after)) = read_caption(lines, next) {
                code.caption = reader.text(caption);
                read_common(&attrs, &[], &mut block);
                next = after;
            }
            BlockKind::Code(code)
        }
    };
    drafts.push((block, kind));
    next
}

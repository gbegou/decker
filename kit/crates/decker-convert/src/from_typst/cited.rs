//! The citations of a source decker exported.
//!
//! Typst's `cite` cannot say all that a citation of decker says, so decker writes the rest around it, in the
//! box that keeps the whole on one line (`decker-typeset/src/write/citations.rs`):
//!
//! | In the source | In decker |
//! |---|---|
//! | `#box[#cite(<a>)#cite(<b>)]` | `[@a; @b]` |
//! | `#box[Smith et al.~#cite(<a>)]` | `@a` |
//! | `#box[#cite(<a>) (p. 3), also #cite(<b>)]` | `[@a, p. 3; also @b]` |
//! | `#box[(#cite(<a>, form: "year"), p. 3)]` | `[-@a, p. 3]` |
//!
//! The words before the first entry are outside the box and stay words of the sentence. In a style of
//! numbers, a citation by its year alone is printed as any other, and comes back as one.

use typst_syntax::ast::{self, AstNode};

use super::{arguments, callee, named, string};

/// An entry read, and what is said of it.
#[derive(Default)]
struct Entry {
    /// Its key.
    key: String,
    /// The words before it.
    prefix: String,
    /// The place in the work.
    locator: String,
    /// `prose`, `year`, or nothing.
    form: String,
}

impl Entry {
    /// As it is between the brackets of a citation.
    fn written(&self) -> String {
        let prefix = if self.prefix.is_empty() { String::new() } else { format!("{} ", self.prefix) };
        let minus = if self.form == "year" { "-" } else { "" };
        let locator = if self.locator.is_empty() { String::new() } else { format!(", {}", self.locator) };
        format!("{prefix}{minus}@{}{locator}", self.key)
    }
}

/// The citation a box holds, in decker's Markdown; `None` when it holds anything else.
pub(super) fn citation_in(positional: &[ast::Expr]) -> Option<String> {
    let [ast::Expr::ContentBlock(block)] = positional else { return None };
    let mut entries: Vec<Entry> = Vec::new();
    let mut words = String::new();
    for expr in block.body().exprs() {
        match expr {
            ast::Expr::Text(text) => words.push_str(text.get()),
            ast::Expr::Space(_) => words.push(' '),
            ast::Expr::Escape(escape) => words.push(escape.get()),
            ast::Expr::Shorthand(shorthand) => words.push(shorthand.get()),
            ast::Expr::FuncCall(call) if callee(call) == "cite" => {
                let mut entry = entry(call)?;
                let before = after(entries.last_mut(), &std::mem::take(&mut words))?;
                begin(&mut entry, &before);
                entries.push(entry);
            }
            _ => return None,
        }
    }
    // Nothing is left when all was understood.
    if !after(entries.last_mut(), &words)?.is_empty() {
        return None;
    }
    match entries.as_slice() {
        [] => None,
        [one] if one.form == "prose" && one.prefix.is_empty() => Some(match one.locator.as_str() {
            "" => format!("@{}", one.key),
            locator => format!("@{} [{locator}]", one.key),
        }),
        several => Some(format!("[{}]", several.iter().map(Entry::written).collect::<Vec<_>>().join("; "))),
    }
}

/// `#cite(<key>, supplement: [p. 3], form: "prose")`.
fn entry(call: ast::FuncCall) -> Option<Entry> {
    let (positional, args) = arguments(call);
    let Some(ast::Expr::Label(label)) = positional.first() else { return None };
    let locator = match named(&args, "supplement") {
        Some(ast::Expr::ContentBlock(block)) => super::source_of(block.body().to_untyped()).trim().to_string(),
        _ => String::new(),
    };
    let form = named(&args, "form").and_then(string).unwrap_or_default();
    Some(Entry { key: label.get().to_string(), locator, form, prefix: String::new() })
}

/// Gives the entry before some words the place that is said there, `(p. 3)` or, after a year, `, p. 3)`.
/// What follows it is given back, without the sign between two entries.
fn after(entry: Option<&mut Entry>, words: &str) -> Option<String> {
    let Some(entry) = entry else { return Some(words.to_string()) };
    let is_year = entry.form == "year";
    let opened = if is_year { Some(words) } else { words.strip_prefix(" (") };
    let rest = match opened {
        Some(opened) => {
            // The bracket that ends the place is the one a sign or the end follows: `(p. 3 (top))`.
            let ends = |at: &usize| {
                ["", "; ", ", "].iter().any(|sign| match *sign {
                    "" => opened[at + 1..].is_empty(),
                    sign => opened[at + 1..].starts_with(sign),
                })
            };
            let end = opened.match_indices(')').map(|(at, _)| at).find(ends)?;
            let place = opened[..end].trim_start_matches(", ");
            if !place.is_empty() {
                entry.locator = place.to_string();
            }
            &opened[end + 1..]
        }
        None => words,
    };
    Some(rest.strip_prefix("; ").or_else(|| rest.strip_prefix(", ")).unwrap_or(rest).to_string())
}

/// Reads the words just before an entry: its authors, which a space that does not break ties to it, or
/// words of the person.
fn begin(entry: &mut Entry, before: &str) {
    let before = if entry.form == "year" { before.strip_suffix('(').unwrap_or(before) } else { before };
    if before.ends_with('\u{a0}') {
        entry.form = "prose".to_string();
    } else {
        entry.prefix = before.trim().to_string();
    }
}

#[cfg(test)]
mod tests {
    use crate::from_typst::read;

    /// The text of a source that starts as decker's do.
    fn back(text: &str) -> String {
        let source = format!("#import \"decker.typ\"\n#show: decker.document.with(title: [T])\n\n{text}\n");
        let document = read(&source, "main.typ").document;
        let written = decker_doc::format::write(&document).expect("written");
        written.rsplit("+++\n").next().unwrap_or_default().trim().to_string()
    }

    #[test]
    fn what_is_written_around_an_entry_goes_back_in_its_citation() {
        for (typst, markdown) in [
            ("#box[#cite(<a>)#cite(<b>)]", "[@a; @b]"),
            ("#box[Smith et al.~#cite(<a>)]", "@a"),
            ("#box[Smith~#cite(<a>) (p. 3)]", "@a [p. 3]"),
            ("#box[#cite(<a>) (p. 3), also #cite(<b>)]", "[@a, p. 3; also @b]"),
            ("#box[#cite(<a>, supplement: [p. 3]);; also #cite(<b>)]", "[@a, p. 3; also @b]"),
            ("#box[(#cite(<a>, form: \"year\"), p. 3)]", "[-@a, p. 3]"),
            ("#box[(#cite(<a>, form: \"year\"))]", "[-@a]"),
        ] {
            assert_eq!(back(&format!("See {typst} here.")), format!("See {markdown} here."), "{typst}");
        }
    }
}

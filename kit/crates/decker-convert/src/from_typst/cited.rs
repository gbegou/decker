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
//! | `(see #box[#decker.bare[#cite(<a>)];; also #decker.bare[#cite(<b>)])]` | `[see @a; also @b]` |
//!
//! The last is for a style whose brackets are around the whole: the one that opens is before the box, with the
//! first words. In the other styles nothing tells the words before the first entry from those of the sentence,
//! and they stay there. In a style of numbers, a citation by its year alone is printed as any other, and comes back as one.

use decker_text::markdown::surely_cited;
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

/// The citation of a box.
pub(super) struct Cited {
    /// It in decker's Markdown, complete unless `opened` says otherwise.
    written: String,
    /// The bracket that opens it, which is before the box with its first words.
    opened: Option<char>,
    /// The key of its entry when there is one only.
    key: String,
}

impl Cited {
    /// The citation as it goes after `out`, from which its first words are taken.
    pub(super) fn after(self, out: &mut String) -> String {
        let Some(at) = self.opened.and_then(|open| out.rfind(open)) else {
            return surely_cited(self.written, &self.key);
        };
        let words = out[at + 1..].trim().to_string();
        out.truncate(at);
        // A bracket is escaped in Markdown.
        if out.ends_with('\\') {
            out.pop();
        }
        match words.as_str() {
            "" => surely_cited(self.written, &self.key),
            words => self.written.replacen('[', &format!("[{words} "), 1),
        }
    }
}

/// The citation a box holds; `None` when it holds anything else.
pub(super) fn citation_in(positional: &[ast::Expr]) -> Option<Cited> {
    let [ast::Expr::ContentBlock(block)] = positional else { return None };
    if let Some(entries) = words_inside(block.body().exprs()) {
        let (entries, opened) = entries;
        return Some(Cited { written: in_brackets(&entries), opened: Some(opened), key: only_key(&entries) });
    }
    let (written, key) = with_own_brackets(block)?;
    Some(Cited { written, opened: None, key })
}

/// The key of the entry when there is one; nothing for several, which no label can be taken for.
fn only_key(entries: &[Entry]) -> String {
    if let [one] = entries {
        one.key.clone()
    } else {
        String::new()
    }
}

/// Several entries as one citation.
fn in_brackets(entries: &[Entry]) -> String {
    format!("[{}]", entries.iter().map(Entry::written).collect::<Vec<_>>().join("; "))
}

/// The characters an element of markup prints, when it is only that.
fn characters(expr: ast::Expr) -> Option<String> {
    Some(match expr {
        ast::Expr::Text(text) => text.get().to_string(),
        ast::Expr::Space(_) => String::from(" "),
        ast::Expr::Escape(escape) => escape.get().to_string(),
        ast::Expr::Shorthand(shorthand) => shorthand.get().to_string(),
        _ => return None,
    })
}

/// The entries of a box that ends with a bracket opened before it, and that bracket.
fn words_inside<'a>(exprs: impl Iterator<Item = ast::Expr<'a>>) -> Option<(Vec<Entry>, char)> {
    let mut entries: Vec<Entry> = Vec::new();
    let mut words = String::new();
    // Gives the words since the last entry to it (its place) and to the next (its words).
    let share_out = |entries: &mut Vec<Entry>, words: &str| -> Option<String> {
        let Some(last) = entries.last_mut() else { return words.is_empty().then(String::new) };
        let (place, prefix) = words.rsplit_once("; ").or_else(|| words.rsplit_once(", "))?;
        if !place.is_empty() {
            last.locator = place.strip_prefix(", ")?.to_string();
        }
        Some(prefix.trim().to_string())
    };
    for expr in exprs {
        if let Some(characters) = characters(expr) {
            words.push_str(&characters);
            continue;
        }
        let ast::Expr::FuncCall(call) = expr else { return None };
        let prefix = share_out(&mut entries, &std::mem::take(&mut words))?;
        let first = entries.len();
        match callee(call).as_str() {
            "cite" => entries.push(entry(call)?),
            "decker.bare" => {
                let (positional, _) = arguments(call);
                // One entry alone is written without brackets.
                let inside: Vec<ast::Expr> = match positional.as_slice() {
                    [ast::Expr::ContentBlock(block)] => block.body().exprs().collect(),
                    [one] => vec![*one],
                    _ => return None,
                };
                for expr in inside {
                    let ast::Expr::FuncCall(call) = expr else { return None };
                    entries.push(entry(call)?);
                }
            }
            _ => return None,
        }
        entries.get_mut(first)?.prefix = prefix;
    }
    let (rest, open) = match words.strip_suffix(')') {
        Some(rest) => (rest, '('),
        None => (words.strip_suffix(']')?, '['),
    };
    if !rest.is_empty() {
        entries.last_mut()?.locator = rest.strip_prefix(", ")?.to_string();
    }
    Some((entries, open)).filter(|(entries, _)| !entries.is_empty())
}

/// The citation of a box in which each entry has the brackets of its own, and the key when there is one entry.
fn with_own_brackets(block: &ast::ContentBlock) -> Option<(String, String)> {
    let mut entries: Vec<Entry> = Vec::new();
    let mut words = String::new();
    for expr in block.body().exprs() {
        if let Some(characters) = characters(expr) {
            words.push_str(&characters);
            continue;
        }
        match unjoined(expr) {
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
    let written = match entries.as_slice() {
        [] => return None,
        [one] if one.form == "prose" && one.prefix.is_empty() => match one.locator.as_str() {
            "" => format!("@{}", one.key),
            locator => format!("@{} [{locator}]", one.key),
        },
        several => in_brackets(several),
    };
    Some((written, only_key(&entries)))
}

/// The citation in `decker.joined-by("and", cite(<a>, form: "prose"))`, which only says how two authors are joined.
fn unjoined(expr: ast::Expr) -> ast::Expr {
    let ast::Expr::FuncCall(call) = expr else { return expr };
    if callee(call) != "decker.joined-by" {
        return expr;
    }
    arguments(call).0.get(1).copied().unwrap_or(expr)
}

/// `#cite(<key>, supplement: [p. 3], form: "prose")`.
fn entry(call: ast::FuncCall) -> Option<Entry> {
    let (positional, args) = arguments(call);
    let Some(ast::Expr::Label(label)) = positional.first() else { return None };
    let locator = match named(&args, "supplement") {
        Some(ast::Expr::ContentBlock(block)) => {
            super::source_of(block.body().to_untyped()).trim().replace('\u{2060}', "")
        }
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
            ("#box[#decker.joined-by(\"et\", cite(<a>, form: \"prose\"))]", "@a"),
            ("#box[Smith~#cite(<a>) (p. 3)]", "@a [p. 3]"),
            ("#box[#cite(<a>) (p. 3), also #cite(<b>)]", "[@a, p. 3; also @b]"),
            ("#box[#cite(<a>, supplement: [p. 3]);; also #cite(<b>)]", "[@a, p. 3; also @b]"),
            ("#box[(#cite(<a>, form: \"year\"), p. 3)]", "[-@a, p. 3]"),
            ("#box[(#cite(<a>, form: \"year\"))]", "[-@a]"),
            ("(see #box[#decker.bare[#cite(<a>)];; also #decker.bare[#cite(<b>)#cite(<c>)])]", "[see @a; also @b; @c]"),
            ("(see #box[#decker.bare[#cite(<a>)], p. 3, also #decker.bare[#cite(<b>)])]", "[see @a, p. 3; also @b]"),
            ("(#box[#decker.bare[#cite(<a>)];; see #decker.bare[#cite(<b>)])]", "[@a; see @b]"),
            (
                "(see #box[#decker.bare(cite(<a>, supplement: [p. 3 (top)\u{2060}]));; also #decker.bare(cite(<b>)))]",
                "[see @a, p. 3 (top); also @b]",
            ),
            ("(see #box[#cite(<a>, form: \"year\"), p. 3)]", "[see -@a, p. 3]"),
            ("\\[see #box[#decker.bare[#cite(<a>, supplement: [p. 3])]\\]]", "[see @a, p. 3]"),
        ] {
            assert_eq!(back(&format!("See {typst} here.")), format!("See {markdown} here."), "{typst}");
        }
    }
}

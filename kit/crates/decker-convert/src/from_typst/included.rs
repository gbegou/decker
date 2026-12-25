//! `#include "tank.typ"` replaced by what the file holds, before the source is read.
//!
//! The files a file names (its pictures, what it imports) are named from its own folder in Typst, and
//! from that of the main source once it is in it: their names are written again as it goes in. What it
//! imports and the main source has already is left out.
//!
//! An `#include` inside something else (a function, a box) is left as it is: it is no part of the text
//! by itself.

use std::collections::BTreeSet;
use std::ops::Range;

use typst_syntax::ast::{self, AstNode};
use typst_syntax::{Source, SyntaxNode};

use crate::chapters::Put;

/// How deep files may include others: one that includes itself would never end.
const DEEPEST: usize = 20;

/// How many bytes the files put in may make, all together.
const LARGEST: usize = 32 * 1024 * 1024;

/// The functions whose first argument names files, seen from the file that calls them.
const READERS: [&str; 10] = ["image", "bibliography", "read", "csv", "json", "yaml", "toml", "xml", "cbor", "plugin"];

/// Puts the files a source includes in their places. Gives the text, and where each file is in it, with
/// its name without its ending. `read` gives the text of a file from its name, seen from the folder of
/// the main source; one it does not have stays named as it is.
pub(super) fn put_in(source: &str, read: &dyn Fn(&str) -> Option<String>) -> (String, Vec<Put>) {
    let mut room = LARGEST;
    put_in_within(source, &BTreeSet::new(), read, DEEPEST, &mut room)
}

/// As [`put_in`], for a file whose names are seen from the main source already. `known` is what the
/// sources around it import; `depth` levels and `room` bytes are still allowed.
fn put_in_within(
    text: &str,
    known: &BTreeSet<String>,
    read: &dyn Fn(&str) -> Option<String>,
    depth: usize,
    room: &mut usize,
) -> (String, Vec<Put>) {
    let source = Source::detached(text);
    let Some(markup) = source.root().cast::<ast::Markup>() else { return (text.to_string(), Vec::new()) };
    let known: BTreeSet<String> = known.iter().cloned().chain(imports(markup).map(super::source_of)).collect();
    let (mut out, mut placed, mut copied) = (String::new(), Vec::new(), 0);
    for expr in markup.exprs() {
        let ast::Expr::ModuleInclude(include) = expr else { continue };
        let (Some(name), Some(range)) = (super::string(include.source()), source.range(expr.span())) else { continue };
        let fits = |content: &String| depth > 0 && content.len() < *room && !super::is_too_deep(content);
        let Some(content) = read(&name).filter(fits) else { continue };
        *room -= content.len() + 1;
        let content = moved(&content, name.rfind('/').map_or("", |end| &name[..=end]), &known);
        let (content, inside) = put_in_within(&content, &known, read, depth - 1, room);
        // The mark `#` is before the words of the call.
        out.push_str(text[copied..range.start].trim_end_matches('#'));
        let at = |place: &Range<usize>| place.start + out.len()..place.end + out.len();
        placed.push((name.strip_suffix(".typ").unwrap_or(&name).to_string(), at(&(0..content.len()))));
        placed.extend(inside.iter().map(|(name, place)| (name.clone(), at(place))));
        out.push_str(&content);
        copied = range.end;
    }
    out.push_str(&text[copied..]);
    (out, placed)
}

/// The imports at the top level of a source.
fn imports(markup: ast::Markup<'_>) -> impl Iterator<Item = &SyntaxNode> {
    markup.exprs().filter(|expr| matches!(expr, ast::Expr::ModuleImport(_))).map(ast::Expr::to_untyped)
}

/// The text of a file of the folder `folder` (empty, or ending with `/`) as it is in the main source:
/// the files it names are named from there, and what is `known` is not imported again.
fn moved(text: &str, folder: &str, known: &BTreeSet<String>) -> String {
    let source = Source::detached(text);
    let mut named = Vec::new();
    names(source.root(), &mut named);
    let mut out = text.to_string();
    // From the last to the first, so that the places of those before still hold.
    for node in named.into_iter().rev() {
        let (Some(range), Some(name)) = (source.range(node.span()), node.cast().and_then(super::string)) else {
            continue;
        };
        out.replace_range(
            range,
            &format!("\"{}\"", seen_from_main(folder, &name).replace('\\', "\\\\").replace('"', "\\\"")),
        );
    }
    let source = Source::detached(&*out);
    let Some(markup) = source.root().cast::<ast::Markup>() else { return out };
    let again: Vec<Range<usize>> = imports(markup)
        .filter(|import| known.contains(&super::source_of(import)))
        .filter_map(|import| source.range(import.span()))
        .collect();
    for range in again.into_iter().rev() {
        let start = out[..range.start].trim_end_matches('#').len();
        out.replace_range(start..range.end, "");
    }
    out
}

/// The strings of a tree that name files seen from the file they are in, in their order.
fn names<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    let named = if let Some(import) = node.cast::<ast::ModuleImport>() {
        Some(import.source())
    } else if let Some(include) = node.cast::<ast::ModuleInclude>() {
        Some(include.source())
    } else if let Some(call) = node.cast::<ast::FuncCall>() {
        READERS.contains(&super::callee(call).as_str()).then(|| super::arguments(call).0.first().copied()).flatten()
    } else {
        None
    };
    match named {
        Some(ast::Expr::Str(name)) => found.push(name.to_untyped()),
        Some(ast::Expr::Array(several)) => found.extend(several.items().filter_map(|item| match item {
            ast::ArrayItem::Pos(ast::Expr::Str(name)) => Some(name.to_untyped()),
            _ => None,
        })),
        _ => {}
    }
    for child in node.children() {
        names(child, found);
    }
}

/// The name of a file as the main source has it, from the one a file of the folder `folder` has it by.
/// One that starts with `/` is seen from the folder of the project, that of the main source; one with
/// `@` is a package.
fn seen_from_main(folder: &str, name: &str) -> String {
    if name.starts_with('@') {
        return name.to_string();
    }
    let whole = if name.starts_with('/') { name.to_string() } else { format!("{folder}{name}") };
    let mut parts: Vec<&str> = Vec::new();
    for part in whole.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => drop(parts.pop()),
            part => parts.push(part),
        }
    }
    parts.join("/")
}

#[cfg(test)]
mod tests {
    use super::put_in;

    /// Reads what a few files of a project hold.
    fn read(name: &str) -> Option<String> {
        let text = match name {
            "parts/tank.typ" => {
                "#import \"../own.typ\": note\n#import \"@preview/a:1.0.0\"\n= Tank\n#image(\"tank.png\")\n#include \"deep/more.typ\""
            }
            "parts/deep/more.typ" => "#figure(image(\"/a.png\"))\n#bibliography((\"../b.bib\", \"../../../c.bib\"))",
            "loop.typ" => "x\n#include \"loop.typ\"",
            _ => return None,
        };
        Some(text.to_string())
    }

    #[test]
    fn a_file_is_put_in_with_the_names_the_main_source_would_use() {
        let source = "#import \"own.typ\": note\nBefore.\n#include \"parts/tank.typ\"\nAfter.\n#include \"none.typ\"\n";
        let (text, placed) = put_in(source, &read);
        assert_eq!(
            text,
            "#import \"own.typ\": note\nBefore.\n\n#import \"@preview/a:1.0.0\"\n= Tank\n#image(\"parts/tank.png\")\n\
             #figure(image(\"a.png\"))\n#bibliography((\"parts/b.bib\", \"../c.bib\"))\nAfter.\n#include \"none.typ\"\n"
        );
        let found: Vec<(&str, &str)> =
            placed.iter().map(|(name, at)| (name.as_str(), &text[at.clone()][..9])).collect();
        assert_eq!(found, [("parts/tank", "\n#import "), ("parts/deep/more", "#figure(i")]);
    }

    #[test]
    fn a_file_that_includes_itself_ends() {
        let (text, placed) = put_in("#include \"loop.typ\"", &read);
        assert!(text.ends_with("#include \"loop.typ\"") && placed.len() == super::DEEPEST);
    }
}

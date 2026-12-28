//! Typst a person writes in a block: what it sets ends with the block, unless they ask for more.
//!
//! In Typst, `#set text(size: 7pt)` holds to the end of what it is written in, and a block of a
//! document is written in nothing: the whole rest of the document would be small. Between `#[` and `]`
//! the rule ends there. Only the Typst that sets or names something is put between them, so that an
//! export shows the rest as it was typed.

use decker_doc::Raw;
use typst::syntax::{parse, SyntaxKind};

/// How a block whose rules stay inside starts. Whoever reads an exported project sees why, and decker knows
/// its own when it reads that project back.
const OPENS: &str = "#[ // Rules for this block only\n";

/// The markup of a block, with what keeps its rules inside when they are not to go further.
pub(super) fn in_its_block(raw: &Raw) -> String {
    if raw.from_here || !kinds(&raw.typst).iter().any(|kind| is_rule(*kind)) {
        return raw.typst.clone();
    }
    format!("{OPENS}{}\n]", raw.typst)
}

/// What a block of an exported document held, when its rules were kept inside: the contrary of
/// `in_its_block`.
#[must_use]
pub fn raw_as_typed(typst: &str) -> Option<&str> {
    typst.strip_prefix(OPENS)?.strip_suffix("\n]")
}

/// Whether some markup only sets or names things, so that a block of it does nothing when all of it ends with
/// the block.
#[must_use]
pub fn only_sets(typst: &str) -> bool {
    let kinds = kinds(typst);
    !kinds.is_empty() && kinds.iter().all(|kind| is_rule(*kind))
}

/// What some markup is made of, without its spaces and its comments.
fn kinds(typst: &str) -> Vec<SyntaxKind> {
    let nothing = |kind: &SyntaxKind| {
        kind.is_trivia() || matches!(kind, SyntaxKind::Hash | SyntaxKind::Semicolon | SyntaxKind::Parbreak)
    };
    parse(typst).children().map(|node| node.kind()).filter(|kind| !nothing(kind)).collect()
}

/// Whether it acts on what comes after it.
fn is_rule(kind: SyntaxKind) -> bool {
    matches!(kind, SyntaxKind::SetRule | SyntaxKind::ShowRule | SyntaxKind::LetBinding | SyntaxKind::ModuleImport)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(typst: &str, from_here: bool) -> String {
        in_its_block(&Raw { typst: typst.into(), from_here, ..Raw::default() })
    }

    #[test]
    fn only_what_sets_something_is_kept_in_its_block() {
        assert_eq!(
            written("#set text(size: 7pt)\nSmall.", false),
            "#[ // Rules for this block only\n#set text(size: 7pt)\nSmall.\n]"
        );
        assert_eq!(written("#set text(size: 7pt)", true), "#set text(size: 7pt)");
        assert_eq!(written("#rect[#set text(red); Red.]", false), "#rect[#set text(red); Red.]");
    }

    #[test]
    fn an_export_is_read_as_it_was_typed() {
        let typed = "#let a = 2\n#a";
        assert_eq!(raw_as_typed(&written(typed, false)), Some(typed));
        assert_eq!(raw_as_typed("#[\n#set text(red)\nWords.\n]"), None);
    }

    #[test]
    fn rules_alone_print_nothing() {
        assert!(only_sets("// Small.\n#set text(size: 7pt)\n\n#let a = 2;\n"));
        assert!(!only_sets("#set text(size: 7pt)\nSmall."));
        assert!(!only_sets("#pagebreak()"));
        assert!(!only_sets(""));
    }
}

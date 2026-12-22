//! Notations written out inside LaTeX formulas.
//!
//! A formula converted to LaTeX names a notation by its command (`\velocity`), which the
//! LaTeX export defines in `notations.tex` with a switch of language. Two outputs cannot
//! rely on that:
//!
//! - the clipboard's HTML, read by programs that know no command of decker's: every
//!   notation and style is written out ([`written_out`]);
//! - pandoc Markdown, whose commands are defined once at the top for the document's
//!   language: in a passage in another language, the notations whose symbol differs there
//!   are written out with that language's symbol ([`in_language`]).
//!
//! Both use the LaTeX reader's own expansion of macros (`decker_tex::expand`), so that
//! arguments, styles and references between notations are put in place as LaTeX would.

use decker_science::notations::{flat_name, Notation, NotationSet};
use decker_tex::{expand, tokenize, untokenize, Limits, MacroTable};

/// The number of arguments of a notation, as the formula converter asks it: `None` for a
/// name that is not a notation of `set`.
pub(crate) fn arguments_in(set: Option<&NotationSet>, name: &str) -> Option<usize> {
    let found = set?.notations.iter().find(|notation| notation.name == name)?;
    Some(usize::from(found.arguments))
}

/// `latex` with the commands of `notations` replaced by their symbols in `language`.
fn replaced(set: &NotationSet, latex: &str, language: &str, notations: &[&Notation], styles: bool) -> String {
    let mut table = MacroTable::new();
    for notation in notations {
        table.define(
            &flat_name(&notation.name),
            usize::from(notation.arguments),
            &set.latex_symbol(notation, language),
        );
    }
    if styles {
        for style in &set.styles {
            table.define(&flat_name(&style.name), 1, &style.template.latex);
        }
    }
    let mut problems = Vec::new();
    let tokens = expand(tokenize(latex, &mut problems), &mut table, &Limits::default(), &mut problems);
    untokenize(&tokens)
}

/// A formula's LaTeX with every notation and style written out, in `language` (one of the
/// set's): plain LaTeX any program can read.
pub(crate) fn written_out(set: &NotationSet, latex: &str, language: &str) -> String {
    let all: Vec<&Notation> = set.notations.iter().collect();
    replaced(set, latex, language, &all, true)
}

/// A formula's LaTeX for a place in `place` of a document in `document` (both languages
/// of the set): the notations whose symbol differs between the two are written out with
/// the place's symbol; the others keep their commands.
pub(crate) fn in_language(set: &NotationSet, latex: &str, place: &str, document: &str) -> String {
    let differing = set.differing(place, document);
    if differing.is_empty() {
        return latex.to_string();
    }
    replaced(set, latex, place, &differing, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Notations in English and French: a style, a symbol that differs, one that does not,
    /// and one of an argument that differs.
    fn set() -> NotationSet {
        NotationSet::from_toml(
            "languages = ['en', 'fr']\n\
             [styles.vect]\ntemplate = { latex = '\\boldsymbol{#1}', typst = 'bold(#1)' }\n\
             [notations.mach]\nsymbol = { en = 'Ma', fr = 'M' }\n\
             [notations.velocity]\nstyle = 'vect'\nsymbol = 'u'\n\
             [notations.mean]\nsymbol = { en = '\\overline{#1}', fr = '\\langle #1 \\rangle' }\n",
        )
        .expect("a valid set")
    }

    #[test]
    fn every_notation_is_written_out_for_the_clipboard() {
        let set = set();
        assert_eq!(written_out(&set, r"{\mach} + {\velocity}", "fr"), r"{M} + {\boldsymbol{u}}");
        assert_eq!(written_out(&set, r"\mean{x}", "en"), r"\overline{x}");
    }

    #[test]
    fn only_what_differs_is_written_out_for_another_language() {
        let set = set();
        assert_eq!(
            in_language(&set, r"{\mach} + {\velocity} + \mean{x}", "fr", "en"),
            r"{M} + {\velocity} + \langle x \rangle"
        );
        assert_eq!(in_language(&set, r"{\mach}", "en", "en"), r"{\mach}");
    }
}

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

use std::collections::BTreeSet;

use decker_science::notations::{
    flat_name, text_pieces, units_formula, Notation, NotationSet, Rendered, TextPiece, Translated,
};
use decker_tex::{expand, tokenize, untokenize, Limits, MacroTable, TokenKind};

/// The number of arguments of a notation, as the formula converter asks it: `None` for a
/// name that is not a notation of `set`.
pub(crate) fn arguments_in(set: Option<&NotationSet>, name: &str) -> Option<usize> {
    let found = set?.notations.iter().find(|notation| notation.name == name)?;
    Some(usize::from(found.arguments))
}

/// The names that stand for the arguments of a symbol while it is converted, `#1` first. Names of
/// letters only, which no one gives a notation.
const ARGUMENTS: [&str; 4] = ["deckerarga", "deckerargb", "deckerargc", "deckerargd"];

/// A set whose every symbol has a LaTeX form, and what could not be given one.
pub(crate) struct Spelled {
    /// The set.
    pub set: NotationSet,
    /// The packages the forms made here need.
    pub packages: BTreeSet<&'static str>,
    /// The symbols that LaTeX cannot be told, each with the reason.
    pub problems: Vec<String>,
}

/// The packages of commands an author's own LaTeX form may use, besides those of `amsmath` and
/// `amssymb`: an imported paper loaded them itself, and the export writes its own preamble.
const PACKAGES: [(&str, &str); 14] = [
    ("bm", "bm"),
    ("mathscr", "mathrsfs"),
    ("mathds", "dsfont"),
    ("mathbbm", "bbm"),
    ("slashed", "slashed"),
    ("cancel", "cancel"),
    ("bcancel", "cancel"),
    ("xcancel", "cancel"),
    ("nicefrac", "nicefrac"),
    ("textcolor", "xcolor"),
    ("color", "xcolor"),
    ("coloneqq", "mathtools"),
    ("prescript", "mathtools"),
    ("llbracket", "stmaryrd"),
];

/// The packages that a LaTeX form needs, by the commands in it.
fn needed(latex: &str) -> impl Iterator<Item = &'static str> {
    let tokens = tokenize(latex, &mut Vec::new());
    let names: BTreeSet<String> = tokens
        .into_iter()
        .filter_map(|token| if let TokenKind::Command(name) = token.kind { Some(name) } else { None })
        .collect();
    PACKAGES.into_iter().filter(move |(command, _)| names.contains(*command)).map(|(_, package)| package)
}

/// Gives a LaTeX form to each symbol and style written once for both formats. A file may say only
/// `symbol = 'lr(|| #1 ||)'`: that is a formula of decker, so Typst, and LaTeX would print it letter for
/// letter. A text with a backslash is LaTeX already, and is left as it is.
pub(crate) fn spelled(set: &NotationSet) -> Spelled {
    let mut out = Spelled { set: set.clone(), packages: BTreeSet::new(), problems: Vec::new() };
    let mut told = |name: &str, form: &mut Rendered| {
        let given = !form.latex.trim().is_empty() && form.latex != form.typst;
        out.packages.extend(needed(&form.latex));
        if given || form.typst.trim().is_empty() || form.typst.contains('\\') {
            return;
        }
        match converted(set, &form.typst, false) {
            Ok((latex, packages)) => {
                form.latex = latex;
                out.packages.extend(packages);
            }
            Err(why) => out.problems.push(format!("Could not convert the symbol of {name} to LaTeX: {why}.")),
        }
    };
    for style in &mut out.set.styles {
        told(&style.name, &mut style.template);
    }
    for notation in &mut out.set.notations {
        for (_, form) in &mut notation.symbol.0 {
            told(&notation.name, form);
        }
    }
    spell_texts(set, &mut out);
    out
}

/// Gives a LaTeX form to the descriptions, units, titles and long forms written once for both formats:
/// their formulas are Typst, and their words may hold signs that LaTeX reads as commands.
fn spell_texts(set: &NotationSet, out: &mut Spelled) {
    let Spelled { set: told, packages, problems } = out;
    let mut words = |name: &str, texts: &mut Translated, are_units: bool| {
        for (_, form) in &mut texts.0 {
            packages.extend(needed(&form.latex));
            if form.latex != form.typst || form.typst.contains('\\') {
                continue;
            }
            let units = if are_units { units_formula(&form.typst) } else { None };
            let pieces = units.map_or_else(|| text_pieces(&form.typst), |units| vec![TextPiece::Formula(units)]);
            let mut latex = String::new();
            for piece in pieces {
                match piece {
                    TextPiece::Words(words) => latex.push_str(&escaped(&words)),
                    TextPiece::Formula(formula) => match converted(set, &formula, true) {
                        Ok((formula, needs)) => {
                            latex.push_str(&format!("${formula}$"));
                            packages.extend(needs);
                        }
                        Err(why) => {
                            latex.push_str(&escaped(&formula));
                            problems.push(format!("Could not convert a formula in the entry {name} to LaTeX: {why}."));
                        }
                    },
                }
            }
            form.latex = latex;
        }
    };
    for group in &mut told.groups {
        words(&group.key, &mut group.title, false);
    }
    for notation in &mut told.notations {
        words(&notation.name, &mut notation.description, false);
        words(&notation.name, &mut notation.units, true);
    }
    for acronym in &mut told.acronyms {
        for texts in [&mut acronym.short, &mut acronym.long, &mut acronym.description] {
            words(&acronym.name, texts, false);
        }
    }
}

/// Words with a backslash before the signs LaTeX gives a meaning to. The braces stay: those of a
/// reference to another entry, `@{delta}`, are read later.
fn escaped(words: &str) -> String {
    let mut out = String::new();
    for sign in words.chars() {
        if "%&#_$".contains(sign) {
            out.push('\\');
        }
        out.push(sign);
    }
    out.replace('^', "\\textasciicircum{}")
}

/// A symbol written in Typst as LaTeX, with the packages it needs. Its arguments (`#1`) and the
/// notations it names (`@{delta}`) take the place of plain names while the formula is converted. With
/// `is_text` it is a formula of a text, where a notation goes by its bare name as in the document. In a
/// symbol a bare name is Typst's own: the notation `alpha` may well have the symbol `alpha`.
fn converted(set: &NotationSet, typst: &str, is_text: bool) -> Result<(String, Vec<&'static str>), String> {
    let mut source = typst.to_string();
    for (rank, name) in ARGUMENTS.iter().enumerate() {
        source = source.replace(&format!("#{}", rank + 1), &format!(" {name} "));
    }
    let mut named: Vec<(String, String)> = Vec::new();
    while let Some((start, length)) = source.find("@{").and_then(|at| Some((at, source[at..].find('}')?))) {
        let name = source[start + 2..start + length].to_string();
        // One more letter for each: names of letters only.
        let stand_in = format!("deckername{}", "x".repeat(named.len() + 1));
        source.replace_range(start..=start + length, &format!(" {stand_in} "));
        named.push((stand_in, name));
    }
    // The space put after a name would part a call from it.
    for name in ARGUMENTS.iter().copied().chain(named.iter().map(|(stand_in, _)| stand_in.as_str())) {
        source = source.replace(&format!("{name} ("), &format!("{name}("));
    }
    let arity = |name: &str| {
        if ARGUMENTS.contains(&name) {
            return Some(0);
        }
        let Some((_, name)) = named.iter().find(|(stand_in, _)| stand_in == name) else {
            return if is_text { arguments_in(Some(set), name) } else { None };
        };
        Some(arguments_in(Some(set), name).unwrap_or(0))
    };
    let done = crate::math::latex::convert(&source, &arity).map_err(|error| error.to_string())?;
    let mut latex = done.latex;
    // The longest first: each is the start of the next.
    for (stand_in, name) in named.iter().rev() {
        latex = latex.replace(&format!("{{\\{stand_in}}}"), &format!("@{{{name}}}"));
        latex = latex.replace(&format!("\\{stand_in}"), &format!("@{{{name}}}"));
    }
    for (rank, name) in ARGUMENTS.iter().enumerate() {
        latex = latex.replace(&format!("\\{name}"), &format!("#{}", rank + 1));
    }
    Ok((latex, done.packages))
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

    #[test]
    fn the_packages_of_an_authors_own_latex_are_asked_for() {
        assert_eq!(needed("\\bm{u} + \\mathscr{L} + \\bmod").collect::<Vec<_>>(), ["bm", "mathrsfs"]);
    }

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
    fn a_symbol_written_once_is_given_a_latex_form() {
        let set = NotationSet::from_toml(
            "[styles.vect]\ntemplate = 'bold(#1)'\n\
             [notations.norm]\nsymbol = 'lr(|| #1 ||)'\n\
             [notations.depth]\nsymbol = 'h_0'\n\
             [notations.ratio]\nsymbol = '@{norm}(x) / @{depth}'\n\
             [notations.own]\nsymbol = '\\hat{x}'\n\
             [notations.wrong]\nsymbol = 'nosuchname'\n",
        )
        .expect("a valid set");
        let done = spelled(&set);
        let latex = |name: &str| done.set.latex_symbol(&notation(&done.set, name), "en");
        assert_eq!(done.set.styles[0].template.latex, r"\bm{#1}");
        assert_eq!(latex("norm"), r"\left\| #1 \right\|");
        assert_eq!(latex("ratio"), r"\frac{\norm{x}}{\depth}");
        assert_eq!(latex("own"), r"\hat{x}");
        assert_eq!(done.problems.len(), 1, "{:?}", done.problems);
        assert!(done.problems[0].contains("wrong"), "{:?}", done.problems);
    }

    #[test]
    fn the_formulas_of_a_description_and_the_units_are_converted() {
        let set = NotationSet::from_toml(
            "[notations.depth]\nsymbol = 'h_0'\n\
             [notations.ratio]\nsymbol = 'r'\ndescription = '50 % of $sqrt(depth) / 2$, see @{depth}'\nunits = 'm^-1'\n\
             [notations.own]\nsymbol = 'q'\ndescription = 'Uses $\\hat{x}$'\nunits = 'Pa'\n",
        )
        .expect("a valid set");
        let done = spelled(&set);
        let ratio = notation(&done.set, "ratio");
        assert_eq!(ratio.description.0[0].1.latex, r"50 \% of $\frac{\sqrt{\depth}}{2}$, see @{depth}");
        assert_eq!(ratio.units.0[0].1.latex, r"$\text{m}^{-1}$");
        let own = notation(&done.set, "own");
        assert_eq!(own.description.0[0].1.latex, r"Uses $\hat{x}$");
        assert_eq!(own.units.0[0].1.latex, r"$\text{Pa}$");
        assert_eq!(done.problems, [""; 0]);
    }

    /// A notation of a set, by name.
    fn notation(set: &NotationSet, name: &str) -> Notation {
        set.notations.iter().find(|notation| notation.name == name).expect("there").clone()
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

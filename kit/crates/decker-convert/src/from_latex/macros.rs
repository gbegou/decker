//! The macros and acronyms of a LaTeX preamble, read for the notation manager.
//!
//! The importer of documents expands every macro it meets. A person who imports a
//! preamble wants the opposite: each `\newcommand` of a formula as a notation of its own.
//! The definitions are read by the same reader as the documents (`decker-tex`:
//! `\newcommand`, `\renewcommand`, `\providecommand`, `\def`, `\DeclareMathOperator`), and
//! the body of each is converted as a formula, with the arguments (`#1`) kept.

use decker_tex::{expand, read, Limits, Macro, MacroTable, Token};

use crate::math::from_latex::to_typst;

/// One definition read from a preamble.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadMacro {
    /// The name, without its backslash.
    pub name: String,
    /// How many arguments it takes.
    pub parameters: usize,
    /// The body as LaTeX, with `#1`, `#2`… for the arguments.
    pub latex: String,
    /// The body as Typst math, with the arguments kept as `#1`, `#2`…; empty when it could
    /// not be converted.
    pub typst: String,
    /// Why it cannot be a notation, as a sentence; `None` when it can.
    pub problem: Option<String>,
}

/// One acronym read from a preamble (`\newacronym{dns}{DNS}{direct numerical simulation}`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadAcronym {
    /// The key it is used by.
    pub name: String,
    /// The short form.
    pub short: String,
    /// The long form.
    pub long: String,
}

/// How far the body of a macro is expanded: no symbol an author names takes more.
const BODY: Limits = Limits { expansions: 1_000, tokens: 10_000, given: 200_000, nesting: 100 };

/// The body of a macro with the macros of `table` it uses expanded, so that it stands by itself;
/// `None` when that has no end, or a macro in it lacks an argument.
pub(super) fn expanded(body: &[Token], table: &MacroTable) -> Option<Vec<Token>> {
    let mut problems = Vec::new();
    let tokens = expand(body.to_vec(), &mut table.clone(), &BODY, &mut problems);
    problems.is_empty().then_some(tokens)
}

/// The LaTeX text of a body made of tokens.
pub(super) fn latex_of(tokens: &[Token]) -> String {
    decker_tex::untokenize(tokens).trim().to_string()
}

/// The letters that stand for the arguments while the body is converted: a letter that
/// the body does not have, so that it can be told from the body's own.
fn stand_ins(latex: &str, count: usize) -> Vec<char> {
    "QWXYZJKVUH".chars().filter(|letter| !latex.contains(*letter)).take(count).collect()
}

/// The Typst math of a macro body, with its arguments kept as `#1`…, or why it cannot be
/// had.
pub(super) fn typst_of(latex: &str, parameters: usize) -> Result<String, String> {
    let letters = stand_ins(latex, parameters);
    if letters.len() < parameters {
        return Err("The body uses too many letters to tell the arguments apart.".to_string());
    }
    let mut body = latex.to_string();
    for (index, letter) in letters.iter().enumerate() {
        body = body.replace(&format!("#{}", index + 1), &format!(" {letter} "));
    }
    let converted = to_typst(&body);
    if let Some(problem) = converted.problems.first() {
        return Err(problem.message.clone());
    }
    let mut typst = converted.typst;
    for (index, letter) in letters.iter().enumerate() {
        typst = replace_letter(&typst, *letter, &format!("#{}", index + 1))?;
    }
    Ok(typst)
}

/// `text` with each `letter` that stands alone (not inside a word) replaced by `with`;
/// an error when there is none: the argument was lost in the conversion.
fn replace_letter(text: &str, letter: char, with: &str) -> Result<String, String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut found = false;
    for (index, character) in chars.iter().enumerate() {
        let before = index.checked_sub(1).and_then(|at| chars.get(at)).is_some_and(|c| c.is_alphanumeric());
        let after = chars.get(index + 1).is_some_and(|c| c.is_alphanumeric());
        if *character == letter && !before && !after {
            out.push_str(with);
            found = true;
        } else {
            out.push(*character);
        }
    }
    if found {
        Ok(out)
    } else {
        Err("An argument is lost when the body is converted.".to_string())
    }
}

/// The macros defined in `source`, in the order they are defined, each with its body
/// converted. `source` may be a whole preamble, a `.sty` file, or a pasted fragment.
///
/// ```
/// use decker_convert::from_latex::read_macros;
///
/// let found = read_macros("\\newcommand{\\norm}[1]{\\lVert #1 \\rVert}\n\\DeclareMathOperator{\\tr}{tr}");
/// assert_eq!(found[0].name, "norm");
/// assert_eq!(found[0].typst, "||#1||");
/// assert_eq!(found[1].typst, "op(\"tr\")");
/// ```
pub fn read_macros(source: &str) -> Vec<ReadMacro> {
    let parsed = read(source);
    let mut macros: Vec<&decker_tex::Macro> = parsed.macros.macros();
    macros.sort_by_key(|definition| definition.span.start);
    let mut found = Vec::new();
    for definition in macros {
        // One macro often uses another (`\\vect` in `\\velocity`): alone, it would mean nothing.
        let alone = |one: &Macro| expanded(&one.body, &parsed.macros).unwrap_or_else(|| one.body.clone());
        let latex = latex_of(&if definition.rescan { alone(definition) } else { definition.body.clone() });
        let mut item = ReadMacro {
            name: definition.name.clone(),
            parameters: definition.parameters,
            latex: latex.clone(),
            typst: String::new(),
            problem: None,
        };
        if !definition.delimiters.is_empty() {
            item.problem = Some("The arguments are delimited (a \\def with more than #1#2).".to_string());
        } else if definition.default.is_some() {
            item.problem = Some("The first argument is optional, which notations do not support.".to_string());
        } else if !definition.rescan {
            item.problem = Some("The macro only renames a command (\\let).".to_string());
        } else {
            match typst_of(&latex, definition.parameters) {
                Ok(typst) => item.typst = typst,
                Err(message) => item.problem = Some(message),
            }
        }
        found.push(item);
    }
    found
}

/// The text of the group that starts at `from` (a `{`), and the place after its `}`.
pub(super) fn group(text: &str, from: usize) -> Option<(String, usize)> {
    let bytes = text.as_bytes();
    if bytes.get(from) != Some(&b'{') {
        return None;
    }
    let mut depth = 0;
    for (index, byte) in bytes.iter().enumerate().skip(from) {
        match byte {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some((text[from + 1..index].to_string(), index + 1));
                }
            }
            _ => {}
        }
    }
    None
}

/// The acronyms defined with `\newacronym[options]{key}{short}{long}`, in the order they
/// are defined.
///
/// ```
/// use decker_convert::from_latex::read_acronyms;
///
/// let found = read_acronyms("\\newacronym{dns}{DNS}{direct numerical simulation}");
/// assert_eq!((found[0].name.as_str(), found[0].short.as_str()), ("dns", "DNS"));
/// ```
pub fn read_acronyms(source: &str) -> Vec<ReadAcronym> {
    let mut found = Vec::new();
    let mut rest = 0;
    while let Some(at) = source[rest..].find("\\newacronym") {
        let mut place = rest + at + "\\newacronym".len();
        rest = place;
        // The options between brackets, which decker has no use for.
        if source[place..].trim_start().starts_with('[') {
            let Some(close) = source[place..].find(']') else { break };
            place += close + 1;
        }
        let mut parts = Vec::new();
        for _ in 0..3 {
            place += source[place..].len() - source[place..].trim_start().len();
            let Some((text, next)) = group(source, place) else { break };
            parts.push(text);
            place = next;
        }
        if let [name, short, long] = parts.as_slice() {
            found.push(ReadAcronym { name: name.clone(), short: short.clone(), long: long.clone() });
            rest = place;
        }
    }
    found
}

#[cfg(test)]
mod tests {
    //! The definitions of a preamble are read with their arguments and their conversion.

    use super::*;

    #[test]
    fn commands_with_arguments_keep_them_as_numbers() {
        let found = read_macros("\\newcommand{\\vect}[1]{\\mathbf{#1}}\n\\newcommand{\\ratio}[2]{\\frac{#1}{#2}}");
        assert_eq!((found[0].parameters, found[0].typst.as_str()), (1, "upright(bold(#1))"));
        assert_eq!(found[1].typst, "#1/#2");
        assert_eq!(found[1].latex, "\\frac{#1}{#2}");
    }

    #[test]
    fn a_macro_made_of_others_stands_by_itself() {
        let found = read_macros("\\newcommand{\\vect}[1]{\\mathbf{#1}}\\newcommand{\\speed}{\\vect{u}_0}");
        assert_eq!((found[1].latex.as_str(), found[1].typst.as_str()), ("\\mathbf{u}_0", "upright(bold(u))_0"));
        let endless = read_macros("\\def\\loop{\\loop x}");
        assert!(endless[0].problem.is_some(), "{endless:?}");
    }

    #[test]
    fn what_cannot_be_a_notation_says_why() {
        let found =
            read_macros("\\newcommand{\\a}[2][x]{#1_#2}\n\\def\\pair#1.#2{(#1,#2)}\n\\newcommand{\\odd}{\\foo{x}}");
        assert!(found.iter().all(|one| one.problem.is_some()), "{found:?}");
    }

    #[test]
    fn definitions_come_in_the_order_of_the_file() {
        let names: Vec<String> =
            read_macros("\\newcommand{\\zeta}{1}\\newcommand{\\alphab}{2}").into_iter().map(|m| m.name).collect();
        assert_eq!(names, ["zeta", "alphab"]);
    }

    #[test]
    fn acronyms_are_read_with_their_options() {
        let found = read_acronyms(
            "\\newacronym[plural=x]{dns}{DNS}{direct {numerical} simulation}\n\\newacronym{les}{LES}{large eddy}",
        );
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].long, "direct {numerical} simulation");
    }
}

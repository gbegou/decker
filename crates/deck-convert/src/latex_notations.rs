//! Import of the notations and acronyms of a LaTeX file into a notation
//! set (see `deck_core::notations`).
//!
//! The import reads, in a LaTeX text (a preamble, a `.sty`, a whole
//! document):
//!
//! - the commands: `\newcommand`, `\renewcommand`, `\providecommand`,
//!   `\DeclareRobustCommand`, `\def` and `\DeclareMathOperator`, which
//!   become notations (or styles, for the names given as `styles`);
//! - the nomenclature entries, `\nomenclature{$\velocity$}{Velocity\nomunit{…}}`,
//!   which give the notations their description and units;
//! - the acronyms: `\DeclareAcronym` (acro), `\newacronym` and
//!   `\newabbreviation` (glossaries).
//!
//! The Typst side of each text is written from the LaTeX one. A command
//! that uses another imported command refers to it (`@{name}`). What is
//! not imported, and what is to review, is reported.

use deck_core::notations::{Acronym, Entry, Group, Notation, NotationSet, Rendered, Style, Translated};

/// What an import did.
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct ImportResult {
    /// The names of the entries and styles imported, in order.
    pub imported: Vec<String>,
    /// What to check by hand, one message each.
    pub review: Vec<String>,
    /// What was not imported, and why, one message each.
    pub skipped: Vec<String>,
}

/// How to import.
#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct ImportOptions {
    /// The language of the LaTeX text's descriptions and acronyms (the
    /// set's default when empty).
    #[serde(default)]
    pub language: String,
    /// The commands of one argument to import as styles (`vect` for
    /// `\newcommand{\vect}[1]{\boldsymbol{#1}}`): the commands written
    /// `\vect{u}` then take the style.
    #[serde(default)]
    pub styles: Vec<String>,
    /// The groups of the imported notations, and of the acronyms, created
    /// if they do not exist; none when empty.
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub acronym_group: String,
    /// When given, the only commands to import; the others are left
    /// without a word. (Acronyms are all imported.)
    #[serde(default)]
    pub only: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default)]
struct Macro {
    name: String,
    arguments: u8,
    body: String,
    description: String,
    units: String,
}

#[derive(Debug, Clone, Default)]
struct Acro {
    name: String,
    short: String,
    long: String,
    abbreviation: bool,
    description: String,
}

#[derive(Default)]
struct Parsed {
    macros: Vec<Macro>,
    acronyms: Vec<Acro>,
    nomenclature: Vec<(String, String)>,
    skipped: Vec<String>,
}

/// Reads the arguments that follow a command.
pub(crate) struct Scanner<'a> {
    pub(crate) text: &'a str,
    pub(crate) at: usize,
}

impl<'a> Scanner<'a> {
    pub(crate) fn skip_spaces(&mut self) {
        while self.text[self.at..].starts_with(char::is_whitespace) {
            self.at += self.text[self.at..].chars().next().map(char::len_utf8).unwrap_or(1);
        }
    }

    /// `open … close` (braces balanced inside); `None` if it is not next.
    pub(crate) fn balanced(&mut self, open: char, close: char) -> Option<&'a str> {
        self.skip_spaces();
        if !self.text[self.at..].starts_with(open) {
            return None;
        }
        let start = self.at + open.len_utf8();
        let mut depth = 0i32;
        let mut chars = self.text[start..].char_indices();
        while let Some((i, c)) = chars.next() {
            match c {
                '\\' => {
                    chars.next();
                }
                '{' => depth += 1,
                '}' if close == '}' && depth == 0 => {
                    self.at = start + i + 1;
                    return Some(&self.text[start..start + i]);
                }
                '}' => depth -= 1,
                c if c == close && depth == 0 => {
                    self.at = start + i + c.len_utf8();
                    return Some(&self.text[start..start + i]);
                }
                _ => {}
            }
        }
        None
    }

    pub(crate) fn group(&mut self) -> Option<&'a str> {
        self.balanced('{', '}')
    }

    pub(crate) fn optional(&mut self) -> Option<&'a str> {
        self.balanced('[', ']')
    }

    /// A command name, written `{\name}` or `\name`.
    fn name(&mut self) -> Option<String> {
        self.skip_spaces();
        let inner = if self.text[self.at..].starts_with('{') { self.group()?.trim() } else { "" };
        if !inner.is_empty() {
            let name = inner.strip_prefix('\\')?;
            return name.chars().all(|c| c.is_ascii_alphabetic() || c == '@').then(|| name.to_string());
        }
        let rest = self.text[self.at..].strip_prefix('\\')?;
        let len = rest.find(|c: char| !(c.is_ascii_alphabetic() || c == '@')).unwrap_or(rest.len());
        if len == 0 {
            return None;
        }
        self.at += 1 + len;
        Some(rest[..len].to_string())
    }
}

/// `key = value, key = {value, with commas}`.
pub(crate) fn key_values(text: &str) -> Vec<(String, String)> {
    let mut out = vec![];
    let (mut depth, mut start) = (0i32, 0usize);
    let bytes: Vec<(usize, char)> = text.char_indices().chain([(text.len(), ',')]).collect();
    for (i, c) in bytes {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            ',' if depth == 0 => {
                if let Some((key, value)) = text[start..i].split_once('=') {
                    let value = value.trim();
                    let value = value.strip_prefix('{').and_then(|v| v.strip_suffix('}')).unwrap_or(value);
                    if !key.trim().is_empty() {
                        out.push((key.trim().to_string(), value.trim().to_string()));
                    }
                }
                start = i + 1;
            }
            _ => {}
        }
    }
    out
}

pub(crate) fn value<'a>(pairs: &'a [(String, String)], key: &str) -> Option<&'a str> {
    pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

/// The text without its comments (`%` to the end of the line, unless escaped).
pub(crate) fn strip_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let mut escaped = false;
        let mut end = line.len();
        for (i, c) in line.char_indices() {
            if c == '%' && !escaped {
                end = i;
                break;
            }
            escaped = c == '\\' && !escaped;
        }
        out.push_str(&line[..end]);
        out.push('\n');
    }
    out
}

/// The symbol of a command body: without `\ensuremath` and `\xspace`.
/// The arguments of font commands braced (`\mathcal R` is
/// `\mathcal{R}`), and the words of operators written as words
/// (`\operatorname*{\arg\!\min}` is `\operatorname*{arg min}`), as the
/// converter reads them.
#[cfg(test)]
pub(crate) fn braced_arguments(latex: &str) -> String {
    braced_arguments_but(latex, &[])
}

/// [`braced_arguments`], the commands `own` (defined by the document)
/// left to their definitions.
fn braced_arguments_but(latex: &str, own: &[&str]) -> String {
    brace(&math_fonts(&package_commands(&plain_tex(latex), own)))
}

/// The commands of the physics and braket packages, and nicefrac's, as
/// the LaTeX the converter reads: `\ket{x}` is `\left| x \right\rangle`,
/// `\braket{a}{b}` (or `\braket{a|b}`) `\left\langle a | b
/// \right\rangle`, `\qty(x)` `\left( x \right)`, `\nicefrac{a}{b}`
/// `a/b`, plain TeX's `\cr` a new row.
fn package_commands(latex: &str, own: &[&str]) -> String {
    const NAMES: [&str; 18] = [
        "ket",
        "bra",
        "braket",
        "ketbra",
        "expval",
        "ev",
        "qty",
        "abs",
        "norm",
        "nicefrac",
        "cr",
        "xrightarrow",
        "xleftarrow",
        "comm",
        "acomm",
        "unit",
        "si",
        "SI",
    ];
    let mut out = String::with_capacity(latex.len() + 16);
    let mut rest = latex;
    while let Some(at) = rest.find('\\') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let name_len = after.chars().take_while(char::is_ascii_alphabetic).count();
        let name = &after[..name_len];
        if name_len == 0 || !NAMES.contains(&name) || own.contains(&name) {
            let len = 1 + name_len.max(after.chars().next().map_or(0, char::len_utf8));
            out.push_str(&rest[at..(at + len).min(rest.len())]);
            rest = &rest[(at + len).min(rest.len())..];
            continue;
        }
        let tail = &after[name_len..];
        // A starred form (`\qty*`, `\abs*`) is the same here.
        let tail = tail.strip_prefix('*').unwrap_or(tail);
        if name == "cr" {
            out.push_str("\\\\ ");
            rest = tail;
            continue;
        }
        let blank = tail.len() - tail.trim_start().len();
        let body = &tail[blank..];
        let mut s = Scanner { text: body, at: 0 };
        // `\qty(x)`, `\qty[x]`, `\qty{x}`, `\qty|x|`.
        if name == "qty" {
            let delimited = match body.chars().next() {
                Some('(') => s.balanced('(', ')').map(|x| ("(", x, ")")),
                Some('[') => s.balanced('[', ']').map(|x| ("[", x, "]")),
                Some('{') => s.group().map(|x| ("\\{", x, "\\}")),
                Some('|') => body[1..].find('|').map(|end| {
                    s.at = end + 2;
                    ("|", &body[1..end + 1], "|")
                }),
                _ => None,
            };
            match delimited {
                Some((open, inner, close)) => {
                    out.push_str(&format!("\\left{open} {} \\right{close}", package_commands(inner, own)));
                    rest = &body[s.at..];
                }
                None => rest = tail,
            }
            continue;
        }
        // `\xrightarrow[below]{above}`: the arrow with words over it.
        let below = if name.starts_with('x') { s.optional() } else { None };
        let Some(first) = s.group() else {
            out.push_str(&rest[at..at + 1 + name_len]);
            rest = &after[name_len..];
            continue;
        };
        let first = package_commands(first, own);
        // A second argument, for the commands that take one.
        let mut second = || -> Option<String> {
            let save = s.at;
            let next = body[s.at..].trim_start();
            if !next.starts_with('{') {
                return None;
            }
            s.at = body.len() - next.len();
            match s.group() {
                Some(g) => Some(package_commands(g, own)),
                None => {
                    s.at = save;
                    None
                }
            }
        };
        let written = match name {
            "ket" => format!("\\left| {first} \\right\\rangle"),
            "bra" => format!("\\left\\langle {first} \\right|"),
            "braket" => match second() {
                Some(b) => format!("\\left\\langle {first} \\middle| {b} \\right\\rangle"),
                None => format!("\\left\\langle {} \\right\\rangle", first.replace('|', " \\middle| ")),
            },
            "ketbra" => match second() {
                Some(b) => format!("\\left| {first} \\right\\rangle\\left\\langle {b} \\right|"),
                None => format!("\\left| {first} \\right\\rangle"),
            },
            "expval" | "ev" => match second() {
                Some(b) => format!("\\left\\langle {b} \\middle| {first} \\middle| {b} \\right\\rangle"),
                None => format!("\\left\\langle {first} \\right\\rangle"),
            },
            "abs" => format!("\\left| {first} \\right|"),
            "xrightarrow" | "xleftarrow" => {
                let arrow = if name == "xrightarrow" { "\\longrightarrow" } else { "\\longleftarrow" };
                match below {
                    Some(b) => format!("\\overset{{{first}}}{{\\underset{{{}}}{{{arrow}}}}}", package_commands(b, own)),
                    None => format!("\\overset{{{first}}}{{{arrow}}}"),
                }
            }
            "comm" => match second() {
                Some(b) => format!("\\left[ {first}, {b} \\right]"),
                None => format!("\\left[ {first} \\right]"),
            },
            "acomm" => match second() {
                Some(b) => format!("\\left\\{{ {first}, {b} \\right\\}}"),
                None => format!("\\left\\{{ {first} \\right\\}}"),
            },
            // siunitx: a unit is upright text, `\SI{3}{m}` a number and its unit.
            "unit" | "si" => format!("\\text{{{}}}", units(&first)),
            "SI" => match second() {
                Some(u) => format!("{first}\\,\\text{{{}}}", units(&u)),
                None => first,
            },
            "norm" => format!("\\left\\| {first} \\right\\|"),
            // nicefrac
            _ => match second() {
                Some(b) => format!("{{{first}}}/{{{b}}}"),
                None => first,
            },
        };
        out.push_str(&written);
        rest = &body[s.at..];
    }
    out.push_str(rest);
    out
}

/// The arguments of [`braced_arguments`]'s commands braced, inside groups
/// too.
fn brace(latex: &str) -> String {
    // The commands and their number of arguments.
    const COMMANDS: [(&str, usize); 32] = [
        ("grave", 1),
        ("mathring", 1),
        ("mathcal", 1),
        ("mathbb", 1),
        ("mathbf", 1),
        ("mathrm", 1),
        ("mathit", 1),
        ("mathsf", 1),
        ("mathtt", 1),
        ("mathfrak", 1),
        ("mathscr", 1),
        ("boldsymbol", 1),
        ("bm", 1),
        ("operatorname", 1),
        ("frac", 2),
        ("dfrac", 2),
        ("tfrac", 2),
        ("binom", 2),
        ("sqrt", 1),
        ("hat", 1),
        ("widehat", 1),
        ("tilde", 1),
        ("widetilde", 1),
        ("bar", 1),
        ("overline", 1),
        ("underline", 1),
        ("vec", 1),
        ("dot", 1),
        ("ddot", 1),
        ("check", 1),
        ("breve", 1),
        ("acute", 1),
    ];
    let mut out = String::with_capacity(latex.len() + 8);
    let mut rest = latex;
    while let Some(at) = rest.find('\\') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let name_len = after.chars().take_while(char::is_ascii_alphabetic).count();
        let name = &after[..name_len];
        let Some(&(_, arity)) = COMMANDS.iter().find(|(n, _)| *n == name) else {
            // Another command, or an escaped character: as it is.
            let len = 1 + name_len.max(after.chars().next().map_or(0, char::len_utf8));
            out.push_str(&rest[at..(at + len).min(rest.len())]);
            rest = &rest[(at + len).min(rest.len())..];
            continue;
        };
        let star = name == "operatorname" && after[name_len..].starts_with('*');
        let head_len = 1 + name_len + usize::from(star);
        rest = &rest[at + head_len..];
        // The accents the converter does not know travel as a marked hat.
        if ACCENTS.iter().any(|(n, _)| *n == name) {
            let (taken, next) = argument(rest, false);
            let inner = taken.strip_prefix('{').and_then(|t| t.strip_suffix('}')).unwrap_or(&taken);
            out.push_str(&format!("\\hat{{\\text{{YY{name}}}{inner}}}"));
            rest = next;
            continue;
        }
        out.push_str(&latex[latex.len() - rest.len() - head_len..latex.len() - rest.len()]);
        // `\sqrt[3]{x}`: the optional argument as it is.
        if name == "sqrt" && rest.trim_start().starts_with('[') {
            let blank = rest.len() - rest.trim_start().len();
            let mut s = Scanner { text: &rest[blank..], at: 0 };
            if s.optional().is_some() {
                out.push_str(&rest[blank..blank + s.at]);
                rest = &rest[blank + s.at..];
            }
        }
        for _ in 0..arity {
            let (taken, next) = argument(rest, name == "operatorname");
            out.push_str(&taken);
            rest = next;
        }
    }
    out.push_str(rest);
    out
}

/// A unit of siunitx as text: `\meter\per\second` is `m/s`, `m.s^{-1}`
/// stays as it is written.
fn units(latex: &str) -> String {
    const NAMES: [(&str, &str); 20] = [
        ("meter", "m"),
        ("metre", "m"),
        ("second", "s"),
        ("kilogram", "kg"),
        ("gram", "g"),
        ("kelvin", "K"),
        ("ampere", "A"),
        ("mole", "mol"),
        ("hertz", "Hz"),
        ("newton", "N"),
        ("pascal", "Pa"),
        ("joule", "J"),
        ("watt", "W"),
        ("volt", "V"),
        ("kilo", "k"),
        ("milli", "m"),
        ("micro", "µ"),
        ("nano", "n"),
        ("mega", "M"),
        ("giga", "G"),
    ];
    let mut out = latex.replace("\\per", "/").replace("\\squared", "²").replace("\\cubed", "³");
    for (name, symbol) in NAMES {
        out = out.replace(&format!("\\{name}"), symbol);
    }
    out.replace(['{', '}'], "").replace('~', " ").replace('.', "·").trim().to_string()
}

/// Typst math with its references to notations (`@{name}`) as their names
/// and its arguments (`#1`) as a letter, as the converter checks it.
fn without_references(typst: &str) -> String {
    let mut out = String::with_capacity(typst.len());
    let mut rest = typst;
    while let Some(at) = rest.find("@{") {
        out.push_str(&rest[..at]);
        let after = &rest[at + 2..];
        match after.find('}') {
            Some(end) => {
                out.push_str(&after[..end]);
                rest = &after[end + 1..];
            }
            None => rest = after,
        }
    }
    out.push_str(rest);
    let mut probe = String::with_capacity(out.len());
    let mut chars = out.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '#' && chars.peek().is_some_and(char::is_ascii_digit) {
            chars.next();
            probe.push('x');
        } else {
            probe.push(c);
        }
    }
    probe
}

/// A symbol of a dotted name (`arrow.r`, `tilde.op`) followed by a
/// bracket, apart from it: `arrow.r (0, 1)` is not a call of the symbol.
fn symbols_apart(typst: &str) -> String {
    let mut out = String::with_capacity(typst.len() + 4);
    let mut word = String::new();
    let mut string = false;
    for c in typst.chars() {
        if c == '"' {
            string = !string;
        }
        if c == '(' && !string && word.contains('.') && word.starts_with(|c: char| c.is_ascii_alphabetic()) {
            out.push(' ');
        }
        if !string && (c.is_ascii_alphanumeric() || c == '.') {
            word.push(c);
        } else {
            word.clear();
        }
        out.push(c);
    }
    out
}

/// Typst math with its unmatched brackets escaped: a half-open interval
/// `(0, 1]` is two characters, not a group Typst finds unclosed. A
/// bracket after a name (`f(x)`, `sqrt(x)`) is a call, closed only by its
/// own.
fn unmatched_delimiters(typst: &str) -> String {
    let chars: Vec<char> = typst.chars().collect();
    let mut escaped = vec![false; chars.len()];
    // The open brackets: their index, and whether they open a call.
    let mut open: Vec<(usize, bool)> = vec![];
    let mut string = false;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '\\' => i += 1,
            '"' => string = !string,
            _ if string => {}
            '(' | '[' | '{' => {
                let call = i > 0 && (chars[i - 1].is_alphanumeric() || chars[i - 1] == '.' || chars[i - 1] == ')');
                open.push((i, call));
            }
            ')' | ']' | '}' => {
                let pair = match c {
                    ')' => '(',
                    ']' => '[',
                    _ => '{',
                };
                match open.last().copied() {
                    Some((at, _)) if chars[at] == pair => {
                        open.pop();
                    }
                    Some((at, false)) => {
                        escaped[at] = true;
                        escaped[i] = true;
                        open.pop();
                    }
                    _ => escaped[i] = true,
                }
            }
            _ => {}
        }
        i += 1;
    }
    for (at, _) in open {
        escaped[at] = true;
    }
    let mut out = String::with_capacity(typst.len() + 4);
    for (c, escape) in chars.into_iter().zip(escaped) {
        if escape {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// The accents [`braced_arguments`] marks, and their Typst names.
const ACCENTS: [(&str, &str); 5] =
    [("check", "caron"), ("breve", "breve"), ("acute", "acute"), ("grave", "grave"), ("mathring", "circle")];

/// The next argument of a command in `rest`, braced: `{x}` as it is,
/// `12` gives `{1}`, `\alpha` gives `{\alpha}`; with what follows it.
fn argument(rest: &str, operator: bool) -> (String, &str) {
    let tail = rest;
    let blank = tail.len() - tail.trim_start().len();
    let tail_trimmed = &tail[blank..];
    {
        if tail_trimmed.starts_with('{') {
            let mut s = Scanner { text: tail_trimmed, at: 0 };
            match s.group() {
                Some(inner) if operator && inner.contains('\\') => {
                    // The words of the operator, its spacing commands left out.
                    let mut words = String::new();
                    let mut chars = inner.chars().peekable();
                    while let Some(c) = chars.next() {
                        if c != '\\' {
                            words.push(c);
                            continue;
                        }
                        let command: String = std::iter::from_fn(|| chars.next_if(char::is_ascii_alphabetic)).collect();
                        if command.is_empty() {
                            chars.next();
                        } else {
                            if !words.is_empty() && !words.ends_with(' ') {
                                words.push(' ');
                            }
                            words.push_str(&command);
                        }
                    }
                    return (format!("{{{}}}", words.trim()), &tail_trimmed[s.at..]);
                }
                Some(inner) => return (format!("{{{}}}", brace(inner)), &tail_trimmed[s.at..]),
                None => return (String::new(), tail),
            }
        }
        // One token: a command or a character.
        let token_len = if let Some(command) = tail_trimmed.strip_prefix('\\') {
            1 + command.chars().take_while(char::is_ascii_alphabetic).count().max(1)
        } else {
            tail_trimmed.chars().next().map_or(0, char::len_utf8)
        };
        if token_len == 0 {
            return (String::new(), tail);
        }
        (format!("{{{}}}", &tail_trimmed[..token_len]), &tail_trimmed[token_len..])
    }
}

/// Plain TeX and spacing habits inside a formula, as LaTeX the converter
/// reads: `\!` and `~` are spaces, `\big(` is `(` (Typst sizes the
/// delimiters), size switches (`\tiny`, `\textstyle`) and overlaps
/// (`\mathrlap{x}`) are left out, `{a \choose b}` is `\binom{a}{b}` and
/// `{a \over b}` is `\frac{a}{b}`.
pub(crate) fn plain_tex(latex: &str) -> String {
    const DROPPED: [&str; 40] = [
        "mathopen",
        "mathclose",
        "mathrel",
        "mathbin",
        "mathord",
        "mathpunct",
        "mathinner",
        "protect",
        "qedhere",
        "big",
        "Big",
        "bigg",
        "Bigg",
        "bigl",
        "bigr",
        "Bigl",
        "Bigr",
        "biggl",
        "biggr",
        "Biggl",
        "Biggr",
        "bigm",
        "Bigm",
        "tiny",
        "scriptsize",
        "footnotesize",
        "small",
        "normalsize",
        "large",
        "Large",
        "textstyle",
        "displaystyle",
        "scriptstyle",
        "scriptscriptstyle",
        "mathrlap",
        "mathllap",
        "mathclap",
        "rlap",
        "llap",
        "nonumber",
    ];
    let mut out = String::with_capacity(latex.len());
    let mut rest = latex;
    while let Some(at) = rest.find(['\\', '~']) {
        out.push_str(&rest[..at]);
        if rest[at..].starts_with('~') {
            out.push_str("\\ ");
            rest = &rest[at + 1..];
            continue;
        }
        let after = &rest[at + 1..];
        let name_len = after.chars().take_while(char::is_ascii_alphabetic).count();
        let name = &after[..name_len];
        if name_len == 0 {
            let len = after.chars().next().map_or(0, char::len_utf8);
            if after.starts_with('!') {
                out.push(' ');
            } else {
                out.push_str(&rest[at..at + 1 + len]);
            }
            rest = &after[len..];
            continue;
        }
        if DROPPED.contains(&name) {
            out.push(' ');
        } else if let Some(to) = [
            ("stackrel", "overset"),
            ("textsc", "text"),
            ("textup", "text"),
            ("textnormal", "text"),
            ("mbox", "text"),
            ("hbox", "text"),
            ("varpropto", "propto"),
            ("dag", "dagger"),
            ("ddag", "ddagger"),
            ("mathds", "mathbb"),
            ("mathbbm", "mathbb"),
            ("shortrightarrow", "to"),
            ("crcr", "\\"),
            ("thinspace", ","),
            ("negthinspace", "!"),
            ("medspace", ":"),
            ("thickspace", ";"),
        ]
        .iter()
        .find_map(|(from, to)| (*from == name).then_some(to))
        {
            out.push_str(&format!("\\{to}"));
        } else if matches!(name, "color" | "mathchoice") {
            // `\color{red}`: the colour left out; `\mathchoice{a}{b}{c}{d}`: its first.
            let rest_after = &after[name_len..];
            let mut s = Scanner { text: rest_after, at: 0 };
            let first = s.group().map(str::to_string);
            if name == "mathchoice" {
                for _ in 0..3 {
                    let _ = s.group();
                }
                out.push_str(&format!("{{{}}}", first.unwrap_or_default()));
            }
            rest = &rest_after[s.at..];
            continue;
        } else if matches!(name, "phantom" | "hphantom" | "vphantom") {
            // Room for something not shown: a space.
            let rest_after = &after[name_len..];
            let mut s = Scanner { text: rest_after, at: 0 };
            out.push_str("\\ ");
            rest = if s.group().is_some() { &rest_after[s.at..] } else { rest_after };
            continue;
        } else if name == "mathop" {
            // `\mathop{\rm sup}`, `\mathop{\mathrm{sup}}`: an operator's word.
            let rest_after = &after[name_len..];
            let mut s = Scanner { text: rest_after, at: 0 };
            let word = s
                .group()
                .map(|g| g.replace("\\mathrm", "").replace("\\rm", "").replace(['{', '}'], "").trim().to_string());
            match word.filter(|w| !w.is_empty() && w.chars().all(|c| c.is_ascii_alphabetic())) {
                Some(word) => {
                    out.push_str(&format!("\\operatorname{{{word}}}"));
                    rest = &rest_after[s.at..];
                    continue;
                }
                None => out.push(' '),
            }
        } else {
            out.push_str(&rest[at..at + 1 + name_len]);
        }
        rest = &after[name_len..];
    }
    out.push_str(rest);
    // Quotes of the text: ``a" (`''` stays two primes).
    let out = if out.contains("``") { out.replace("``", "\\text{“}").replace('"', "\\text{”}") } else { out };
    infix_fractions(&out)
}

/// `{a \choose b}`, `{a \over b}` and `{a \atop b}` as commands of two
/// arguments.
fn infix_fractions(latex: &str) -> String {
    let mut text = latex.to_string();
    for (infix, command) in [("choose", "binom"), ("over", "frac"), ("atop", "binom")] {
        let pattern = format!("\\{infix}");
        let mut from = 0;
        while let Some(found) = text[from..].find(&pattern) {
            let at = from + found;
            let end = at + pattern.len();
            from = end;
            if text[end..].starts_with(|c: char| c.is_ascii_alphabetic()) {
                continue;
            }
            // The group around it: the last `{` open before it.
            let mut depth = 0usize;
            let open = text[..at].char_indices().rev().find(|&(_, c)| {
                match c {
                    '}' => depth += 1,
                    '{' if depth == 0 => return true,
                    '{' => depth -= 1,
                    _ => {}
                }
                false
            });
            let open = open.map(|(i, _)| i);
            let mut depth = 0usize;
            let close = text[end..].char_indices().find(|&(_, c)| {
                match c {
                    '{' => depth += 1,
                    '}' if depth == 0 => return true,
                    '}' => depth -= 1,
                    _ => {}
                }
                false
            });
            let (start, stop) = match (open, close) {
                (Some(open), Some((close, _))) => (open + 1, end + close),
                (None, None) => (0, text.len()),
                _ => continue,
            };
            let replaced = format!("\\{command}{{{}}}{{{}}}", text[start..at].trim(), text[end..stop].trim());
            text.replace_range(start..stop, &replaced);
            from = start + replaced.len().min(text.len() - start);
            from = from.min(text.len());
        }
    }
    text
}

/// The fonts of text and of plain TeX inside a formula as those of math:
/// `\textbf{y}` and `\bf{y}` are `\mathbf{y}`, `{\cal R}` is
/// `\mathcal{R}`; words stay words (`\textbf{max}` is
/// `\mathbf{\text{max}}`).
fn math_fonts(latex: &str) -> String {
    const SWITCHES: [(&str, &str); 6] =
        [("bf", "mathbf"), ("rm", "mathrm"), ("it", "mathit"), ("cal", "mathcal"), ("sf", "mathsf"), ("tt", "mathtt")];
    const TEXT: [(&str, &str); 4] =
        [("textbf", "mathbf"), ("textit", "mathit"), ("texttt", "mathtt"), ("textsf", "mathsf")];
    let word = |inner: &str| {
        let inner = inner.trim();
        let one = inner.chars().count() == 1
            || (inner.starts_with('\\') && inner[1..].chars().all(|c| c.is_ascii_alphabetic()))
            || !inner.chars().any(char::is_alphabetic);
        if one || inner.contains('\\') || inner.contains('$') {
            inner.to_string()
        } else {
            format!("\\text{{{inner}}}")
        }
    };
    let mut out = String::with_capacity(latex.len() + 8);
    let mut rest = latex;
    // The next `{\bf …}`, `\bf{…}` or `\textbf{…}`.
    while let Some(at) = rest.find(['{', '\\']) {
        out.push_str(&rest[..at]);
        let here = &rest[at..];
        // `{\bf x}`: the switch for the group.
        if let Some(inside) = here.strip_prefix('{') {
            let trimmed = inside.trim_start();
            let found = SWITCHES.iter().find(|(name, _)| {
                trimmed
                    .strip_prefix('\\')
                    .and_then(|t| t.strip_prefix(name))
                    .is_some_and(|t| !t.starts_with(|c: char| c.is_ascii_alphabetic()))
            });
            if let Some((name, math)) = found {
                let mut s = Scanner { text: here, at: 0 };
                if let Some(group) = s.group() {
                    let body = group.trim_start()[1 + name.len()..].trim();
                    // `{\rm{x}}`: the braces of the switch's argument.
                    let body = match (Scanner { text: body, at: 0 }).group() {
                        Some(inner) if body.ends_with('}') && inner.len() + 2 == body.len() => inner.trim(),
                        _ => body,
                    };
                    if body.is_empty() {
                        out.push(' ');
                    } else {
                        out.push_str(&format!("\\{math}{{{}}}", word(body)));
                    }
                    rest = &here[s.at..];
                    continue;
                }
            }
            out.push('{');
            rest = &here[1..];
            continue;
        }
        let name_len = here[1..].chars().take_while(char::is_ascii_alphabetic).count();
        let name = &here[1..1 + name_len];
        let math = SWITCHES.iter().chain(TEXT.iter()).find(|(n, _)| *n == name).map(|(_, m)| *m);
        let after = &here[1 + name_len..];
        // `\mbox{if $x>0$}`: text, then math again.
        if matches!(name, "mbox" | "hbox" | "text" | "textrm" | "textnormal") && after.starts_with('{') {
            let mut s = Scanner { text: after, at: 0 };
            if let Some(group) = s.group().filter(|g| g.contains('$')) {
                for (rank, piece) in group.split('$').enumerate() {
                    if rank % 2 == 1 {
                        out.push_str(&format!(" {piece} "));
                    } else if !piece.is_empty() {
                        out.push_str(&format!("\\text{{{piece}}}"));
                    }
                }
                rest = &after[s.at..];
                continue;
            }
        }
        if let (Some(math), true) = (math, after.trim_start().starts_with('{')) {
            let blank = after.len() - after.trim_start().len();
            let mut s = Scanner { text: &after[blank..], at: 0 };
            if let Some(group) = s.group() {
                if group.trim().is_empty() {
                    out.push(' ');
                } else {
                    out.push_str(&format!("\\{math}{{{}}}", word(group)));
                }
                rest = &after[blank + s.at..];
                continue;
            }
        }
        // `\rm v_{x}`: the switch for the rest of the group.
        if let Some((_, math)) = SWITCHES.iter().find(|(n, _)| *n == name) {
            let mut depth = 0usize;
            let end = after
                .char_indices()
                .find(|&(_, c)| {
                    match c {
                        '{' => depth += 1,
                        '}' if depth == 0 => return true,
                        '}' => depth -= 1,
                        _ => {}
                    }
                    false
                })
                .map_or(after.len(), |(i, _)| i);
            let body = after[..end].trim();
            if !body.is_empty() {
                out.push_str(&format!("\\{math}{{{}}}", math_fonts(body)));
            }
            rest = &after[end..];
            continue;
        }
        // Another command, or an escaped character, as it is.
        let len = 1 + name_len.max(here[1..].chars().next().map_or(0, char::len_utf8));
        out.push_str(&here[..len.min(here.len())]);
        rest = &here[len.min(here.len())..];
    }
    out.push_str(rest);
    out
}

fn clean_body(body: &str) -> String {
    let body = body.replace("\\xspace", "");
    let body = body.trim();
    if let Some(rest) = body.strip_prefix("\\ensuremath") {
        let mut s = Scanner { text: rest, at: 0 };
        if let Some(inner) = s.group() {
            if rest[s.at..].trim().is_empty() {
                return inner.trim().to_string();
            }
        }
    }
    body.to_string()
}

const COMMANDS: [&str; 10] = [
    "newcommand",
    "renewcommand",
    "providecommand",
    "DeclareRobustCommand",
    "DeclareMathOperator",
    "def",
    "nomenclature",
    "DeclareAcronym",
    "newacronym",
    "newabbreviation",
];

fn parse(text: &str) -> Parsed {
    let text = strip_comments(text);
    let text = text.as_str();
    let mut parsed = Parsed::default();
    let mut from = 0;
    while let Some(i) = text[from..].find('\\') {
        let start = from + i + 1;
        let len = text[start..].find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(text.len() - start);
        let command = &text[start..start + len];
        from = start + len.max(1).min(text.len() - start);
        if !COMMANDS.contains(&command) {
            // An escaped character: skip it too.
            if len == 0 {
                from = (start + text[start..].chars().next().map(char::len_utf8).unwrap_or(1)).min(text.len());
            }
            continue;
        }
        let star = text[start + len..].starts_with('*');
        let mut s = Scanner { text, at: start + len + usize::from(star) };
        match command {
            "nomenclature" => {
                let _ = s.optional();
                if let (Some(symbol), Some(description)) = (s.group(), s.group()) {
                    parsed.nomenclature.push((symbol.trim().to_string(), description.trim().to_string()));
                }
            }
            "DeclareAcronym" => {
                let (Some(name), Some(options)) = (s.group(), s.group()) else { continue };
                let values = key_values(options);
                let (Some(short), Some(long)) = (value(&values, "short"), value(&values, "long")) else {
                    parsed.skipped.push(format!("acronym {name:?}: no short or long form"));
                    continue;
                };
                parsed.acronyms.retain(|a| a.name != name);
                parsed.acronyms.push(Acro {
                    name: name.trim().to_string(),
                    short: short.replace("\\acdot", "."),
                    long: long.to_string(),
                    abbreviation: value(&values, "first-style") == Some("short"),
                    description: value(&values, "extra").unwrap_or("").to_string(),
                });
            }
            "newacronym" | "newabbreviation" => {
                let options = key_values(s.optional().unwrap_or(""));
                let (Some(name), Some(short), Some(long)) = (s.group(), s.group(), s.group()) else { continue };
                parsed.acronyms.retain(|a| a.name != name);
                parsed.acronyms.push(Acro {
                    name: name.trim().to_string(),
                    short: short.to_string(),
                    long: long.to_string(),
                    abbreviation: command == "newabbreviation" && value(&options, "category") != Some("acronym"),
                    description: value(&options, "description").unwrap_or("").to_string(),
                });
            }
            _ => {
                let Some(name) = s.name() else { continue };
                let mut arguments = 0u8;
                if command == "def" {
                    // \def\name#1#2{…}
                    loop {
                        s.skip_spaces();
                        let rest = &text[s.at..];
                        if rest.starts_with('#') && rest[1..].starts_with(|c: char| c.is_ascii_digit()) {
                            arguments += 1;
                            s.at += 2;
                        } else {
                            break;
                        }
                    }
                } else if command != "DeclareMathOperator" {
                    if let Some(count) = s.optional() {
                        match count.trim().parse::<u8>() {
                            Ok(n) => arguments = n,
                            Err(_) => continue,
                        }
                    }
                    if s.optional().is_some() {
                        parsed
                            .skipped
                            .push(format!("command \\{name}: it has an optional argument, which notations lack"));
                        continue;
                    }
                }
                let Some(body) = s.group() else { continue };
                let body = if command == "DeclareMathOperator" {
                    format!("\\operatorname{}{{{}}}", if star { "*" } else { "" }, body.trim())
                } else {
                    body.to_string()
                };
                parsed.macros.retain(|m| m.name != name);
                parsed.macros.push(Macro { name, arguments, body: clean_body(&body), ..Default::default() });
            }
        }
        from = from.max(s.at.min(text.len())).min(text.len());
        // Definitions inside a body (a command defining commands) are not read again.
    }
    parsed
}

/// Gives the commands the description and units of their nomenclature entry.
fn attach_nomenclature(parsed: &mut Parsed) {
    for (symbol, description) in std::mem::take(&mut parsed.nomenclature) {
        let math = symbol.trim().trim_start_matches('$').trim_end_matches('$').trim();
        // The command itself (with dots for its arguments), or its definition.
        let by_name = math.strip_prefix('\\').and_then(|rest| {
            let len = rest.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(rest.len());
            let tail = rest[len..].replace("\\cdot", "");
            tail.chars().all(|c| c.is_whitespace() || c == '{' || c == '}').then(|| rest[..len].to_string())
        });
        let index = by_name
            .and_then(|n| parsed.macros.iter().position(|m| m.name == n))
            .or_else(|| parsed.macros.iter().position(|m| m.body == math));
        let Some(i) = index else {
            parsed.skipped.push(format!(
                "nomenclature entry {symbol}: it is not a command (define a command for it, or add it by hand)"
            ));
            continue;
        };
        let (mut text, mut units) = (description.clone(), String::new());
        if let Some(at) = description.find("\\nomunit") {
            let mut s = Scanner { text: &description, at: at + "\\nomunit".len() };
            if let Some(u) = s.group() {
                units = u.trim().to_string();
                text = format!("{}{}", &description[..at], &description[s.at..]);
            }
        }
        parsed.macros[i].description = text.trim().to_string();
        parsed.macros[i].units = units;
    }
}

/// Replaces `\name` (not followed by a letter) with what `with` gives for
/// the name; `braced` also takes `{\name}`.
fn replace_commands(text: &str, names: &[&str], braced: bool, with: &dyn Fn(&str) -> String) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    'outer: while !rest.is_empty() {
        for name in names {
            for (pattern, skip_spaces) in [(format!("{{\\{name}}}"), false), (format!("\\{name}"), true)] {
                if !braced && pattern.starts_with('{') {
                    continue;
                }
                if let Some(after) = rest.strip_prefix(pattern.as_str()) {
                    if pattern.starts_with('\\') && after.starts_with(|c: char| c.is_ascii_alphabetic()) {
                        continue;
                    }
                    out.push_str(&with(name));
                    rest = if skip_spaces && braced { after.trim_start() } else { after };
                    continue 'outer;
                }
            }
        }
        let c = rest.chars().next().unwrap_or(' ');
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    out
}

/// What converts the LaTeX texts: it knows the imported names.
struct Converter {
    /// Names without arguments, then names with arguments, longest first.
    plain: Vec<String>,
    functions: Vec<(String, u8)>,
}

/// siunitx units, as plain text.
const UNITS: [(&str, &str); 28] = [
    ("\\kilogram", "kg"),
    ("\\metre", "m"),
    ("\\meter", "m"),
    ("\\second", "s"),
    ("\\kelvin", "K"),
    ("\\pascal", "Pa"),
    ("\\newton", "N"),
    ("\\joule", "J"),
    ("\\watt", "W"),
    ("\\hertz", "Hz"),
    ("\\mole", "mol"),
    ("\\ampere", "A"),
    ("\\volt", "V"),
    ("\\radian", "rad"),
    ("\\degree", "°"),
    ("\\celsius", "°C"),
    ("\\litre", "L"),
    ("\\gram", "g"),
    ("\\percent", "%"),
    ("\\kilo", "k"),
    ("\\milli", "m"),
    ("\\micro", "µ"),
    ("\\centi", "c"),
    ("\\mega", "M"),
    ("\\giga", "G"),
    ("\\nano", "n"),
    ("\\hour", "h"),
    ("\\minute", "min"),
];

/// `\si{\metre\per\second\squared}` as Typst text (`m/s#super[2]`);
/// `None` when it holds something unknown.
pub(crate) fn siunitx(text: &str) -> Option<String> {
    let t = text.trim();
    let inner = ["\\si", "\\unit", "\\SI"].iter().find_map(|c| {
        let rest = t.strip_prefix(c)?;
        let mut s = Scanner { text: rest, at: 0 };
        let inner = s.group()?;
        rest[s.at..].trim().is_empty().then_some(inner)
    })?;
    let (mut top, mut bottom): (Vec<String>, Vec<String>) = (vec![], vec![]);
    let mut per = false;
    let mut prefix = String::new();
    let mut rest = inner.trim();
    let power = |list: &mut Vec<String>, p: &str| {
        if let Some(last) = list.last_mut() {
            last.push_str(&format!("#super[{p}]"));
        }
    };
    while !rest.is_empty() {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '.' || c == '~');
        if rest.is_empty() {
            break;
        }
        let step = |name: &str| rest.strip_prefix(name).filter(|r| !r.starts_with(|c: char| c.is_ascii_alphabetic()));
        if let Some(r) = step("\\per") {
            per = true;
            rest = r;
        } else if let Some(r) = step("\\squared") {
            power(if per { &mut bottom } else { &mut top }, "2");
            rest = r;
        } else if let Some(r) = step("\\cubed") {
            power(if per { &mut bottom } else { &mut top }, "3");
            rest = r;
        } else if let Some(r) = step("\\square") {
            prefix.push_str("\u{1}2");
            rest = r;
        } else if let Some(r) = step("\\cubic") {
            prefix.push_str("\u{1}3");
            rest = r;
        } else if let Some((name, unit)) = UNITS.iter().find(|(n, _)| step(n).is_some()) {
            rest = step(name).unwrap_or("");
            if matches!(*name, "\\kilo" | "\\milli" | "\\micro" | "\\centi" | "\\mega" | "\\giga" | "\\nano") {
                prefix.push_str(unit);
                continue;
            }
            // A `\square` or `\cubic` before the unit is its power.
            let (pre, pow) = match prefix.split_once('\u{1}') {
                Some((p, n)) => (p.to_string(), Some(n.to_string())),
                None => (prefix.clone(), None),
            };
            let mut unit = format!("{pre}{unit}");
            if let Some(n) = pow {
                unit.push_str(&format!("#super[{n}]"));
            }
            prefix.clear();
            if per {
                bottom.push(unit)
            } else {
                top.push(unit)
            }
        } else {
            return None;
        }
    }
    let join = |l: &[String]| l.join(" ");
    Some(match (top.is_empty(), bottom.is_empty()) {
        (_, true) => join(&top),
        (true, false) => format!("1/{}", join(&bottom)),
        (false, false) if bottom.len() == 1 => format!("{}/{}", join(&top), bottom[0]),
        (false, false) => format!("{}/({})", join(&top), join(&bottom)),
    })
}

impl Converter {
    fn names(&self, own: &str) -> Vec<&str> {
        self.plain.iter().map(String::as_str).filter(|n| *n != own).collect()
    }

    /// The LaTeX text with its uses of imported commands as references.
    fn latex(&self, text: &str, own: &str) -> String {
        let mut all: Vec<&str> = self.names(own);
        all.extend(self.functions.iter().map(|(n, _)| n.as_str()).filter(|n| *n != own));
        all.sort_by_key(|n| std::cmp::Reverse(n.len()));
        replace_commands(text, &all, true, &|n| format!("@{{{n}}}"))
    }

    /// LaTeX math as Typst math; `None` when it cannot be written.
    fn math(&self, latex: &str, own: &str) -> Option<String> {
        let mut defined: Vec<&str> = self.names("");
        defined.extend(self.functions.iter().map(|(n, _)| n.as_str()));
        let latex = &braced_arguments_but(latex, &defined);
        // Arguments and imported commands travel as quoted words.
        let mut text = String::new();
        let mut chars = latex.chars().peekable();
        while let Some(c) = chars.next() {
            match (c, chars.peek()) {
                ('#', Some(d)) if d.is_ascii_digit() => {
                    text.push_str(&format!("\\text{{ZZARG{d}}}"));
                    chars.next();
                }
                _ => text.push(c),
            }
        }
        // A call of an imported command with arguments: name(a, b).
        for (name, arity) in self.functions.iter().filter(|(n, _)| n != own) {
            let pattern = format!("\\{name}");
            let mut out = String::new();
            let mut rest = text.as_str();
            while let Some(i) = rest.find(&pattern) {
                let after = &rest[i + pattern.len()..];
                if after.starts_with(|c: char| c.is_ascii_alphabetic()) {
                    out.push_str(&rest[..i + pattern.len()]);
                    rest = after;
                    continue;
                }
                let mut s = Scanner { text: after, at: 0 };
                let args: Option<Vec<&str>> = (0..*arity).map(|_| s.group()).collect();
                out.push_str(&rest[..i]);
                match args {
                    Some(args) => {
                        out.push_str(&format!(
                            "\\text{{ZZREF{name}}}\\left( {} \\right)",
                            args.join(" \\text{ZZSEP} ")
                        ));
                        rest = &after[s.at..];
                    }
                    None => {
                        out.push_str(&format!("\\text{{ZZREF{name}}}"));
                        rest = after;
                    }
                }
            }
            out.push_str(rest);
            text = out;
        }
        let plain = self.names(own);
        let text = replace_commands(&text, &plain, false, &|n| format!("\\text{{ZZREF{n}}}"));
        // What the converter does not know.
        let mut text = text
            .replace("\\left\\lVert", "\\text{ZZNORML}")
            .replace("\\right\\rVert", "\\text{ZZNORMR}")
            .replace("\\left\\|", "\\text{ZZNORML}")
            .replace("\\right\\|", "\\text{ZZNORMR}")
            .replace("\\lVert", "\\|")
            .replace("\\rVert", "\\|")
            .replace("\\middle|", "\\text{ZZMID}")
            .replace("\\middle\\|", "\\text{ZZMIDD}")
            .replace("\\dfrac", "\\frac")
            .replace("\\tfrac", "\\frac");
        // A word in \mathit, \mathrm or \operatorname is one upright or italic word.
        for (command, open, close) in
            [("\\mathit", "ZZITA", "ZZITB"), ("\\mathrm", "ZZRMA", "ZZRMB"), ("\\textrm", "ZZRMA", "ZZRMB")]
        {
            let mut out = String::new();
            let mut rest = text.as_str();
            while let Some(i) = rest.find(command) {
                let after = &rest[i + command.len()..];
                let mut s = Scanner { text: after, at: 0 };
                match s.group() {
                    Some(word) if word.len() > 1 && word.chars().all(|c| c.is_ascii_alphanumeric()) => {
                        out.push_str(&rest[..i]);
                        out.push_str(&format!("\\text{{{open}{word}{close}}}"));
                        rest = &after[s.at..];
                    }
                    _ => {
                        out.push_str(&rest[..i + command.len()]);
                        rest = after;
                    }
                }
            }
            out.push_str(rest);
            text = out;
        }
        let typst = tex2typst_rs::tex2typst(&text).ok()?;
        let mut typst = typst
            .replace("\"ZZNORML\"", "lr(||")
            .replace("\"ZZNORMR\"", "||)")
            .replace("\"ZZITA", "italic(\"")
            .replace("ZZITB\"", "\")")
            .replace("\"ZZRMA", "upright(\"")
            .replace("ZZRMB\"", "\")")
            .replace("angle.l", "chevron.l")
            .replace("angle.r", "chevron.r")
            .replace("circle.small", "compose")
            .replace("\"ZZMIDD\"", "mid(||)")
            .replace("\"ZZMID\"", "mid(|)")
            .replace(" \"ZZSEP\" ", ", ")
            .replace("\"ZZSEP\"", ",");
        for (name, accent) in ACCENTS {
            typst = typst
                .replace(&format!("hat(\"YY{name}\" "), &format!("{accent}("))
                .replace(&format!("hat(\"YY{name}\")"), &format!("{accent}(\" \")"));
        }
        for d in '1'..='9' {
            typst = typst.replace(&format!("\"ZZARG{d}\""), &format!("#{d}"));
        }
        let mut out = String::new();
        let mut rest = typst.as_str();
        while let Some(i) = rest.find("\"ZZREF") {
            let after = &rest[i + 6..];
            let end = after.find('"')?;
            out.push_str(&rest[..i]);
            out.push_str(&format!("@{{{}}}", &after[..end]));
            rest = &after[end + 1..];
        }
        out.push_str(rest);
        // A marker left means something was not converted (`ZZ` alone is
        // the double-struck Z).
        if out.contains("\"ZZ") || out.contains("\"YY") {
            return None;
        }
        Some(unmatched_delimiters(&symbols_apart(out.trim())))
    }

    /// Whether Typst math names only what Typst or the notations know (a
    /// LaTeX command the converter passed on as a word does not).
    fn knows_names(&self, typst: &str) -> bool {
        let arity = |name: &str| {
            if self.plain.iter().any(|n| n == name) {
                Some(0)
            } else {
                self.functions.iter().find(|(n, _)| n == name).map(|(_, a)| usize::from(*a))
            }
        };
        crate::typst_math::unknown_names(&without_references(typst), &arity).is_some_and(|names| names.is_empty())
    }

    /// LaTeX text (a description, an acronym's form) as Typst markup;
    /// `None` when it holds a command that cannot be written.
    fn text(&self, latex: &str, own: &str) -> Option<String> {
        if let Some(units) = siunitx(latex) {
            return Some(units);
        }
        let mut out = String::new();
        for (i, part) in latex.split('$').enumerate() {
            if i % 2 == 1 {
                out.push_str(&format!("${}$", self.math(part, own)?));
                continue;
            }
            let mut all: Vec<&str> = self.names(own);
            all.sort_by_key(|n| std::cmp::Reverse(n.len()));
            let part = replace_commands(part, &all, true, &|n| format!("\u{2}{n}\u{3}"));
            let mut part = part
                .replace("\\%", "%")
                .replace("\\&", "&")
                .replace("\\_", "\u{4}")
                .replace("\\,", " ")
                .replace("\\ ", " ");
            for (command, mark) in [("\\emph", "_"), ("\\textit", "_"), ("\\textbf", "*")] {
                while let Some(at) = part.find(command) {
                    let mut s = Scanner { text: &part, at: at + command.len() };
                    let inner = s.group()?.to_string();
                    part = format!("{}\u{5}{mark}{inner}\u{5}{mark}{}", &part[..at], &part[s.at..]);
                }
            }
            if part.contains('\\') {
                return None;
            }
            // Typst's special characters, then our marks back.
            let mut escaped = String::new();
            let mut chars = part.chars();
            while let Some(c) = chars.next() {
                match c {
                    '\u{5}' => escaped.extend(chars.next()),
                    '\u{4}' => escaped.push_str("\\_"),
                    '\u{2}' => escaped.push_str("@{"),
                    '\u{3}' => escaped.push('}'),
                    '{' | '}' => {}
                    '#' | '*' | '_' | '@' | '<' | '`' => {
                        escaped.push('\\');
                        escaped.push(c);
                    }
                    c => escaped.push(c),
                }
            }
            out.push_str(&escaped);
        }
        Some(out)
    }
}

/// The commands a LaTeX text defines (`\\newcommand`, `\\def`,
/// `\\DeclareMathOperator`…): their name, their number of arguments and
/// their definition, the last of each name.
pub(crate) fn definitions(text: &str) -> Vec<(String, u8, String)> {
    parse(text).macros.into_iter().map(|m| (m.name, m.arguments, m.body)).collect()
}

/// Reads the formulas of a LaTeX text written with the commands of a
/// set of notations: a command of the set becomes the notation's name.
pub struct Formulas(Converter);

impl Formulas {
    pub fn new(set: Option<&NotationSet>) -> Self {
        let Some(set) = set else { return Self(Converter { plain: vec![], functions: vec![] }) };
        let mut plain: Vec<String> =
            set.notations.iter().filter(|n| n.arguments == 0).map(|n| n.name.clone()).collect();
        plain.sort_by_key(|n| std::cmp::Reverse(n.len()));
        let mut functions: Vec<(String, u8)> = set.styles.iter().map(|s| (s.name.clone(), 1)).collect();
        functions.extend(set.notations.iter().filter(|n| n.arguments > 0).map(|n| (n.name.clone(), n.arguments)));
        functions.sort_by_key(|(n, _)| std::cmp::Reverse(n.len()));
        Self(Converter { plain, functions })
    }

    /// Whether `name` is a command of the set, and its number of arguments.
    pub fn arguments(&self, name: &str) -> Option<u8> {
        if self.0.plain.iter().any(|n| n == name) {
            return Some(0);
        }
        self.0.functions.iter().find(|(n, _)| n == name).map(|(_, a)| *a)
    }

    /// LaTeX math as the Typst math of a document; `None` when it cannot
    /// be written.
    pub fn typst(&self, latex: &str) -> Option<String> {
        let typst = self.0.math(latex, "")?;
        // A notation is called by its name in a document.
        let mut out = String::new();
        let mut rest = typst.as_str();
        while let Some(i) = rest.find("@{") {
            let after = &rest[i + 2..];
            let end = after.find('}')?;
            out.push_str(&rest[..i]);
            if out.ends_with(|c: char| c.is_alphanumeric()) {
                out.push(' ');
            }
            out.push_str(&after[..end]);
            rest = &after[end + 1..];
            if rest.starts_with(|c: char| c.is_alphanumeric()) {
                out.push(' ');
            }
        }
        out.push_str(rest);
        Some(out)
    }
}

/// Adds to `result.review` the imported notations and styles whose Typst
/// side does not typeset: `typesets` says whether a formula does, with the
/// set's Typst module in scope.
pub fn review_typst(set: &NotationSet, result: &mut ImportResult, typesets: &dyn Fn(&str) -> bool) {
    for name in &result.imported {
        let arguments =
            match (set.styles.iter().find(|s| s.name == *name), set.notations.iter().find(|n| n.name == *name)) {
                (Some(_), _) => 1,
                (_, Some(n)) => n.arguments,
                _ => continue,
            };
        let call =
            if arguments > 0 { format!("{name}({})", vec!["x"; arguments as usize].join(", ")) } else { name.clone() };
        if !typesets(&call) && !result.review.iter().any(|r| r.starts_with(&format!("{name}: the Typst"))) {
            result.review.push(format!("{name}: its Typst side does not typeset, to correct"));
        }
    }
}

/// `\style{argument}` when `body` is that for one of `styles`.
fn style_argument(body: &str, styles: &[String]) -> Option<(String, String)> {
    styles.iter().find_map(|style| {
        let rest = body.strip_prefix(&format!("\\{style}"))?;
        if rest.starts_with(|c: char| c.is_ascii_alphabetic()) {
            return None;
        }
        let mut s = Scanner { text: rest, at: 0 };
        let argument = s.group()?;
        rest[s.at..].trim().is_empty().then(|| (style.clone(), argument.trim().to_string()))
    })
}

/// Imports the commands, nomenclature entries and acronyms of LaTeX `text`
/// into `set`: each is added if it leaves the set valid. Returns what was
/// imported, what is to review and what was skipped.
pub fn import_latex(text: &str, set: &mut NotationSet, options: &ImportOptions) -> Result<ImportResult, String> {
    let language =
        if options.language.is_empty() { set.default_language().to_string() } else { options.language.clone() };
    if !set.languages.contains(&language) {
        return Err(format!("{language} is not a language of the notations"));
    }
    for key in [&options.group, &options.acronym_group] {
        let mut path = String::new();
        for part in key.split('.').filter(|p| !p.is_empty()) {
            path = if path.is_empty() { part.to_string() } else { format!("{path}.{part}") };
            if !set.groups.iter().any(|g| g.key == path) {
                let mut title = part.to_string();
                if let Some(first) = title.get_mut(..1) {
                    first.make_ascii_uppercase();
                }
                let title = Translated(vec![(set.default_language().to_string(), Rendered::both(title))]);
                set.put_group(None, Group { key: path.clone(), title })?;
            }
        }
    }
    let mut parsed = parse(text);
    attach_nomenclature(&mut parsed);
    let mut result = ImportResult { skipped: std::mem::take(&mut parsed.skipped), ..Default::default() };
    let styles: Vec<String> =
        options.styles.iter().filter(|s| parsed.macros.iter().any(|m| m.name == **s)).cloned().collect();
    let existing: Vec<String> = set
        .styles
        .iter()
        .map(|s| s.name.clone())
        .chain(set.notations.iter().map(|n| n.name.clone()))
        .chain(set.acronyms.iter().map(|a| a.name.clone()))
        .collect();

    // What to import.
    let not_a_symbol = |body: &str| {
        body.is_empty()
            || body.contains('@')
            || ["\\if", "\\else", "\\fi", "\\def", "\\newcommand", "\\expandafter", "\\csname"].iter().any(|c| {
                body.match_indices(c)
                    .any(|(i, _)| *c == "\\if" || !body[i + c.len()..].starts_with(|ch: char| ch.is_ascii_alphabetic()))
            })
    };
    let mut macros: Vec<Macro> = vec![];
    for m in &parsed.macros {
        if options.only.as_ref().is_some_and(|only| !only.contains(&m.name)) {
            continue;
        }
        let owner = format!("command \\{}", m.name);
        if !deck_core::notations::valid_name(&m.name) {
            result.skipped.push(format!("{owner}: its name must be two letters or more, letters only"));
        } else if existing.contains(&m.name) {
            result.skipped.push(format!("{owner}: {:?} is already defined", m.name));
        } else if not_a_symbol(&m.body) {
            result.skipped.push(format!("{owner}: its definition is not a symbol"));
        } else if styles.contains(&m.name) && m.arguments != 1 {
            result.skipped.push(format!("{owner}: a style takes one argument"));
        } else {
            macros.push(m.clone());
        }
    }
    let mut acronyms: Vec<Acro> = vec![];
    for a in &parsed.acronyms {
        let owner = format!("acronym {:?}", a.name);
        if !deck_core::notations::valid_name(&a.name) {
            result.skipped.push(format!("{owner}: its name must be two letters or more, letters only"));
        } else if existing.contains(&a.name) || macros.iter().any(|m| m.name == a.name) {
            result.skipped.push(format!("{owner}: {:?} is already defined", a.name));
        } else {
            acronyms.push(a.clone());
        }
    }

    let mut plain: Vec<String> = macros.iter().filter(|m| m.arguments == 0).map(|m| m.name.clone()).collect();
    plain.extend(set.notations.iter().filter(|n| n.arguments == 0).map(|n| n.name.clone()));
    plain.sort_by_key(|n| std::cmp::Reverse(n.len()));
    let mut functions: Vec<(String, u8)> =
        macros.iter().filter(|m| m.arguments > 0).map(|m| (m.name.clone(), m.arguments)).collect();
    functions.extend(set.styles.iter().map(|s| (s.name.clone(), 1)));
    functions.extend(set.notations.iter().filter(|n| n.arguments > 0).map(|n| (n.name.clone(), n.arguments)));
    functions.sort_by_key(|(n, _)| std::cmp::Reverse(n.len()));
    let converter = Converter { plain, functions };

    let review: std::cell::RefCell<Vec<String>> = Default::default();
    let rendered = |name: &str, part: &str, latex: &str, math: bool| -> Rendered {
        if latex.is_empty() {
            return Rendered::default();
        }
        let typst = if math {
            converter.math(latex, name).filter(|typst| converter.knows_names(typst))
        } else {
            converter.text(latex, name)
        };
        let typst = typst.unwrap_or_else(|| {
            review.borrow_mut().push(format!("{name}: the Typst {part} is to write (it could not be converted)"));
            // The LaTeX text as a Typst string: wrong, visibly, but it compiles.
            let quoted = format!("\"{}\"", latex.replace('\\', "\\\\").replace('"', "\\\""));
            if math {
                quoted
            } else {
                format!("#{quoted}")
            }
        });
        Rendered { latex: converter.latex(latex, name), typst }
    };

    let mut entries: Vec<Entry> = vec![];
    for m in &macros {
        if styles.contains(&m.name) {
            entries.push(Entry::Style(Style {
                name: m.name.clone(),
                template: rendered(&m.name, "template", &m.body, true),
                description: Translated::default(),
            }));
            continue;
        }
        let (style, body) = style_argument(&m.body, &styles).unwrap_or((String::new(), m.body.clone()));
        let mut description = rendered(&m.name, "description", &m.description, false);
        if description.is_empty() {
            description = Rendered::both(m.name.clone());
            review.borrow_mut().push(format!("{}: no nomenclature entry, the description is to write", m.name));
        }
        entries.push(Entry::Notation(Notation {
            name: m.name.clone(),
            group: options.group.clone(),
            style,
            arguments: m.arguments,
            symbol: rendered(&m.name, "symbol", &body, true),
            description: Translated(vec![(language.clone(), description)]),
            units: rendered(&m.name, "units", &m.units, false),
            ..Default::default()
        }));
    }
    for a in &acronyms {
        let description = rendered(&a.name, "description", &a.description, false);
        let one = |r: Rendered| Translated(vec![(language.clone(), r)]);
        entries.push(Entry::Acronym(Acronym {
            name: a.name.clone(),
            group: options.acronym_group.clone(),
            short: one(rendered(&a.name, "short", &a.short, false)),
            long: one(rendered(&a.name, "long", &a.long, false)),
            description: if description.is_empty() { Translated::default() } else { one(description) },
            abbreviation: a.abbreviation,
            ..Default::default()
        }));
    }

    // Each is added once what it uses is in: several rounds, until none can.
    let mut pending = entries;
    loop {
        let before = pending.len();
        let mut later = vec![];
        for entry in pending {
            let name = entry.name().to_string();
            match set.put(None, entry.clone()) {
                Ok(()) => result.imported.push(name),
                Err(_) => later.push(entry),
            }
        }
        pending = later;
        if pending.is_empty() || pending.len() == before {
            break;
        }
    }
    for entry in pending {
        let why = set.clone().put(None, entry.clone()).err().unwrap_or_default();
        result.skipped.push(format!("{}: {why}", entry.name()));
    }
    // In the order of the file.
    let order: Vec<&str> =
        macros.iter().map(|m| m.name.as_str()).chain(acronyms.iter().map(|a| a.name.as_str())).collect();
    result.imported.sort_by_key(|n| order.iter().position(|o| o == n));
    result.review = review
        .into_inner()
        .into_iter()
        .filter(|r| result.imported.iter().any(|n| r.starts_with(&format!("{n}:"))))
        .collect();
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PREAMBLE: &str = r#"
% A preamble with notations.
\usepackage{nomencl} % \newcommand{\commented}{x}
\newcommand{\vect}[1]{\boldsymbol{#1}}
\newcommand{\velocity}{\ensuremath{\vect{u}}\xspace}
\newcommand*{\density}{\rho}
\renewcommand{\Re}{\mathit{Re}}
\newcommand{\blthickness}{\delta}
\providecommand{\redelta}{\mathit{Re}_{\blthickness}}
\newcommand{\norm}[1]{\left\lVert #1 \right\rVert}
\DeclareMathOperator{\diverg}{div}
\def\mean#1{\overline{#1}}
\newcommand{\opt}[2][x]{#1 #2}
\newcommand{\x}{x}
\newcommand{\internal}{\@ifnextchar[{a}{b}}
\nomenclature{$\velocity$}{Velocity\nomunit{\si{\metre\per\second}}}
\nomenclature[B]{$\rho$}{Density of the \emph{fluid}, 100\% \nomunit{\si{\kilogram\per\cubic\metre}}}
\nomenclature{$\redelta$}{Reynolds number based on $\blthickness$}
\nomenclature{$q$}{Not a command}
\DeclareAcronym{cfd}{short = CFD, long = {computational fluid dynamics}, extra = {numerics, mostly}}
\DeclareAcronym{wrt}{short = w.r.t\acdot, long = with respect to, first-style = short}
\newacronym[description={a scale-resolving method}]{les}{LES}{large-eddy simulation}
\newabbreviation{eg}{e.g.}{for example}
"#;

    /// Font commands with an argument not braced, and operators made of
    /// commands, as real preambles write them.
    #[test]
    fn unbraced_arguments_and_operator_words_are_converted() {
        assert_eq!(braced_arguments(r"{\mathcal R} + \mathbb E x"), r"{\mathcal{R}} + \mathbb{E} x");
        assert_eq!(braced_arguments(r"\mathbf \alpha \cdot \bm{u}"), r"\mathbf{\alpha} \cdot \bm{u}");
        assert_eq!(braced_arguments(r"\operatorname*{\arg\!\min}"), r"\operatorname*{arg min}");
        assert_eq!(braced_arguments(r"a \\ b \, \bmatrix"), r"a \\ b \, \bmatrix");
        assert_eq!(
            braced_arguments(r"\textbf{y} = {\cal R} + \bf{\dot{y}}"),
            r"\mathbf{y} = \mathcal{R} + \mathbf{\dot{y}}"
        );
        assert_eq!(braced_arguments(r"\frac12 + \hat S + \sqrt[3]2"), r"\frac{1}{2} + \hat{S} + \sqrt[3]{2}");
        assert_eq!(braced_arguments(r"\sin\!x =~ \big\{ a \Big)"), r"\sin x =\   \{ a  )");
        assert_eq!(braced_arguments(r"{n \choose k} + {1 \over 2}"), r"{\binom{n}{k}} + {\frac{1}{2}}");
        assert_eq!(braced_arguments(r"\tiny\pm 1"), r" \pm 1");
        assert_eq!(braced_arguments(r"\mu\rm cos(\delta)"), r"\mu\mathrm{cos(\delta)}");
        assert_eq!(
            braced_arguments(r#"x_{\rm th} + \phantom{x} ``A""#),
            "x_\\mathrm{\\text{th}} + \\  \\text{“}A\\text{”}"
        );
        assert_eq!(braced_arguments(r"f''(x) \varpropto \mathds{1}"), r"f''(x) \propto \mathbb{1}");
        assert_eq!(
            braced_arguments(r"\xrightarrow{d} \comm{A}{B}"),
            r"\overset{d}{\longrightarrow} \left[ A, B \right]"
        );
        assert_eq!(braced_arguments(r"\SI{3}{\meter\per\second} \unit{km}"), r"3\,\text{m/s} \text{km}");
        assert_eq!(braced_arguments(r"\ket{\psi}"), r"\left| \psi \right\rangle");
        assert_eq!(braced_arguments(r"\braket{a}{b}"), r"\left\langle a \middle| b \right\rangle");
        assert_eq!(braced_arguments(r"\braket{a|b}"), r"\left\langle a \middle| b \right\rangle");
        assert_eq!(
            braced_arguments(r"\qty(\ket{x}) \nicefrac{1}{2}"),
            r"\left( \left| x \right\rangle \right) {1}/{2}"
        );
        assert_eq!(
            braced_arguments(r"\check\theta \stackrel{d}{=} \mathop{\rm sup}"),
            r"\hat{\text{YYcheck}\theta} \overset{d}{=} \operatorname{sup}"
        );
        assert_eq!(
            symbols_apart("x tilde.op(a) arrow.r(0, 1) f(x) \"a.b(\""),
            "x tilde.op (a) arrow.r (0, 1) f(x) \"a.b(\""
        );
        assert_eq!(unmatched_delimiters("q in (0, 1] union [2, 3)"), r"q in \(0, 1\] union \[2, 3\)");
        assert_eq!(
            unmatched_delimiters("sqrt([0, 1)) + f(x) + \"(\""),
            r"sqrt(\[0, 1\)) + f(x) + ".to_string() + "\"(\""
        );
        assert_eq!(braced_arguments(r"{\rm{ }}a {\rm{d}}x"), r" a \mathrm{d}x");
        assert_eq!(braced_arguments(r"\frac1{{\hat s}}"), r"\frac{1}{{\hat{s}}}");
        assert_eq!(braced_arguments(r"\mbox{if $x>0$ and}"), r"\text{if } x>0 \text{ and}");
        assert_eq!(braced_arguments(r"\textbf{max} {\bf x} \textrm{s}"), r"\mathbf{\text{max}} \mathbf{x} \textrm{s}");
        let mut set = NotationSet::default();
        let preamble = "\\newcommand{\\mcR}{{\\mathcal R}}\n\\DeclareMathOperator*{\\argmin}{\\arg\\!\\min}\n";
        import_latex(preamble, &mut set, &ImportOptions::default()).unwrap();
        let get = |n: &str| set.notations.iter().find(|x| x.name == n).unwrap().symbol.typst.clone();
        assert_eq!(get("mcR"), "cal(R)");
        assert!(get("argmin").contains("\"arg min\""), "{}", get("argmin"));
    }

    #[test]
    fn a_preamble_becomes_notations() {
        let mut set = NotationSet::default();
        let options = ImportOptions {
            styles: vec!["vect".into()],
            group: "symbols".into(),
            acronym_group: "terms".into(),
            ..Default::default()
        };
        let result = import_latex(PREAMBLE, &mut set, &options).unwrap();
        assert_eq!(
            result.imported,
            [
                "vect",
                "velocity",
                "density",
                "Re",
                "blthickness",
                "redelta",
                "norm",
                "diverg",
                "mean",
                "cfd",
                "wrt",
                "les",
                "eg"
            ],
            "{result:?}"
        );
        let skipped = |s: &str| result.skipped.iter().any(|m| m.contains(s));
        assert!(skipped("\\opt: it has an optional argument"), "{:?}", result.skipped);
        assert!(skipped("\\x: its name must be two letters") && skipped("\\internal: its definition is not a symbol"));
        assert!(skipped("nomenclature entry $q$"));
        assert!(!result.imported.contains(&"commented".to_string()), "comments are not read");

        assert_eq!(set.styles[0].template, Rendered { latex: r"\boldsymbol{#1}".into(), typst: "bold(#1)".into() });
        let get = |n: &str| set.notations.iter().find(|x| x.name == n).unwrap();
        let v = get("velocity");
        assert_eq!((v.style.as_str(), v.symbol.typst.as_str(), v.group.as_str()), ("vect", "u", "symbols"));
        assert_eq!(v.description.0[0].1.typst, "Velocity");
        assert_eq!(v.units, Rendered { latex: r"\si{\metre\per\second}".into(), typst: "m/s".into() });
        let rho = get("density");
        assert_eq!(rho.symbol.typst, "rho");
        assert_eq!(rho.description.0[0].1.typst, "Density of the _fluid_, 100%");
        assert_eq!(rho.units.typst, "kg/m#super[3]");
        let re = get("redelta");
        assert_eq!(
            re.symbol,
            Rendered { latex: r"\mathit{Re}_@{blthickness}".into(), typst: r#"italic("Re")_@{blthickness}"#.into() }
        );
        assert_eq!(
            re.description.0[0].1,
            Rendered {
                latex: "Reynolds number based on $@{blthickness}$".into(),
                typst: "Reynolds number based on $@{blthickness}$".into()
            }
        );
        assert_eq!((get("norm").arguments, get("norm").symbol.typst.as_str()), (1, "lr(|| #1 ||)"));
        assert_eq!(get("diverg").symbol.typst, r#"op("div")"#);
        assert_eq!((get("mean").arguments, get("mean").symbol.typst.as_str()), (1, "overline(#1)"));
        assert!(result.review.iter().any(|r| r.starts_with("blthickness: no nomenclature entry")));

        let acr = |n: &str| set.acronyms.iter().find(|x| x.name == n).unwrap();
        assert_eq!(acr("cfd").long.0[0].1.typst, "computational fluid dynamics");
        assert_eq!(acr("cfd").description.0[0].1.typst, "numerics, mostly");
        assert!(acr("wrt").abbreviation && acr("wrt").short.0[0].1.typst == "w.r.t.");
        assert!(!acr("les").abbreviation && acr("eg").abbreviation);
        assert_eq!(set.groups.iter().map(|g| g.key.as_str()).collect::<Vec<_>>(), ["symbols", "terms"]);

        // What was imported is exported again as it was.
        let tex = set.to_latex("", deck_core::notations::LatexTarget::NomenclAcro, "").unwrap();
        assert!(tex.contains(r"\newcommand{\velocity}{\ensuremath{\vect{u}}}"), "{tex}");
        assert!(tex.contains(r"\newcommand{\redelta}{\ensuremath{\mathit{Re}_{\blthickness}}}"));
        // A second import skips what is there.
        let again = import_latex(PREAMBLE, &mut set, &options).unwrap();
        assert!(again.imported.is_empty() && again.skipped.iter().any(|s| s.contains("already defined")));
    }

    #[test]
    fn units_of_siunitx() {
        assert_eq!(siunitx(r"\si{\metre\per\second\squared}").as_deref(), Some("m/s#super[2]"));
        assert_eq!(siunitx(r"\si{\kilo\gram\per\square\metre\per\second}").as_deref(), Some("kg/(m#super[2] s)"));
        assert_eq!(siunitx(r"\unit{\pascal\second}").as_deref(), Some("Pa s"));
        assert_eq!(siunitx(r"\si{\per\second}").as_deref(), Some("1/s"));
        assert_eq!(siunitx(r"\si{\furlong}"), None);
        assert_eq!(siunitx("m/s"), None);
    }
}

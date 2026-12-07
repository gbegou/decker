//! The text of a LaTeX document: its commands found, cut and replaced,
//! and its running text read into styled runs.

use deck_core::model::{Revision, RevisionKind, Run, Script};
use unicode_normalization::UnicodeNormalization;

use super::Reader;
use crate::latex_notations::{siunitx, Scanner};

/// The command at the start of `s` (a backslash): its name, when it is
/// made of letters, and its length with the backslash. A symbol (`\%`)
/// has no name and the length of both characters.
pub(super) fn command(s: &str) -> (&str, usize) {
    let rest = &s[1..];
    let len = rest.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(rest.len());
    if len == 0 {
        return ("", 1 + rest.chars().next().map_or(0, char::len_utf8));
    }
    (&rest[..len], 1 + len)
}

/// Where the command `\name` is used in `text`: the positions after its
/// name.
pub(super) fn occurrences(text: &str, name: &str) -> std::vec::IntoIter<usize> {
    let pattern = format!("\\{name}");
    let mut out = vec![];
    let mut from = 0;
    while let Some(found) = text[from..].find(&pattern) {
        let at = from + found;
        let after = at + pattern.len();
        from = after;
        let escaped = text[..at].bytes().rev().take_while(|b| *b == b'\\').count() % 2 == 1;
        if !escaped && !text[after..].starts_with(|c: char| c.is_ascii_alphabetic()) {
            out.push(after);
        }
    }
    out.into_iter()
}

/// The text without the commands named, each with its star, its
/// optional arguments and its number of arguments.
pub(super) fn without(text: &str, commands: &[(&str, usize)]) -> String {
    let mut cuts: Vec<(usize, usize)> = vec![];
    for (name, arguments) in commands {
        for after in occurrences(text, name) {
            let mut s = Scanner { text, at: after };
            if text[s.at..].starts_with('*') {
                s.at += 1;
            }
            let mut end = s.at;
            if text[s.at..].starts_with(['[', '(']) || *arguments > 0 {
                while s.optional().is_some() || s.balanced('(', ')').is_some() {
                    end = s.at;
                }
                s.at = end;
            }
            for _ in 0..*arguments {
                if s.group().is_none() {
                    break;
                }
                end = s.at;
            }
            cuts.push((after - name.len() - 1, end));
        }
    }
    cuts.sort();
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    for (start, end) in cuts {
        if start < from {
            continue;
        }
        out.push_str(&text[from..start]);
        from = end;
    }
    out.push_str(&text[from..]);
    out
}

/// The text after `count` groups in braces at its start.
pub(super) fn after_groups(text: &str, count: usize) -> &str {
    let mut s = Scanner { text, at: 0 };
    for _ in 0..count {
        if s.group().is_none() {
            break;
        }
    }
    &text[s.at..]
}

/// Where the environment `env`, opened before `from`, ends: the start of
/// its `\end` and what follows it.
pub(super) fn env_end(text: &str, from: usize, env: &str) -> Option<(usize, usize)> {
    let (open, close) = (format!("\\begin{{{env}}}"), format!("\\end{{{env}}}"));
    let (mut depth, mut at) = (0usize, from);
    loop {
        let end = at + text[at..].find(&close)?;
        match text[at..end].find(&open) {
            Some(inner) => {
                depth += 1;
                at += inner + open.len();
            }
            None if depth == 0 => return Some((end, end + close.len())),
            None => {
                depth -= 1;
                at = end + close.len();
            }
        }
    }
}

/// A label as the document writes it: `@name` reads letters, digits and
/// `_ - : . /`.
pub(super) fn label(name: &str) -> String {
    let name: String =
        name.trim().chars().map(|c| if c.is_alphanumeric() || "_-:./".contains(c) { c } else { '-' }).collect();
    name.trim_end_matches(['.', ':', '/', '-']).to_string()
}

/// The text without its `\label` commands, and their labels.
pub(super) fn take_labels(text: &str) -> (String, Vec<String>) {
    let labels = occurrences(text, "label")
        .filter_map(|at| Scanner { text, at }.group().map(label))
        .filter(|l| !l.is_empty())
        .collect();
    (without(text, &[("label", 1)]), labels)
}

/// Cuts at `separator` outside braces; an escaped one (`\&`) is text.
pub(super) fn split_top(text: &str, separator: char) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut depth = 0usize;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        let part = parts.len() - 1;
        match c {
            '\\' => {
                parts[part].push(c);
                parts[part].extend(chars.next());
                continue;
            }
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            c if c == separator && depth == 0 => {
                parts.push(String::new());
                continue;
            }
            _ => {}
        }
        parts[part].push(c);
    }
    parts
}

/// Cuts at `\\` outside braces (with its star and its `[length]`).
pub(super) fn split_rows(text: &str) -> Vec<String> {
    let mut rows = vec![String::new()];
    let mut depth = 0usize;
    let mut i = 0;
    while i < text.len() {
        let rest = &text[i..];
        let row = rows.len() - 1;
        if rest.starts_with("\\\\") && depth == 0 {
            let mut s = Scanner { text, at: i + 2 };
            if text[s.at..].starts_with('*') {
                s.at += 1;
            }
            if text[s.at..].starts_with('[') {
                let _ = s.optional();
            }
            i = s.at;
            rows.push(String::new());
            continue;
        }
        let c = rest.chars().next().unwrap_or(' ');
        if c == '\\' {
            let n = 1 + rest[1..].chars().next().map_or(0, char::len_utf8);
            rows[row].push_str(&rest[..n]);
            i += n;
            continue;
        }
        match c {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        rows[row].push(c);
        i += c.len_utf8();
    }
    rows
}

/// Runs ready for a block: spaces merged, none at the ends, runs of one
/// style joined.
pub(super) fn tidy(runs: Vec<Run>) -> Vec<Run> {
    let mut out: Vec<Run> = vec![];
    let mut space = true;
    for run in runs {
        let mut text = String::with_capacity(run.text.len());
        for c in run.text.chars() {
            let c = if matches!(c, '\n' | '\t' | '\r') { ' ' } else { c };
            if c == ' ' {
                if space {
                    continue;
                }
                space = true;
            } else {
                space = false;
            }
            text.push(c);
        }
        if text.is_empty() {
            continue;
        }
        match out.last_mut() {
            Some(last) if Run { text: String::new(), ..last.clone() } == Run { text: String::new(), ..run.clone() } => {
                last.text.push_str(&text)
            }
            _ => out.push(Run { text, ..run }),
        }
    }
    while let Some(last) = out.last_mut() {
        let kept = last.text.trim_end_matches(' ').len();
        last.text.truncate(kept);
        if !last.text.is_empty() {
            break;
        }
        out.pop();
    }
    out
}

fn key_char(c: char) -> bool {
    c.is_alphanumeric() || "_-:./".contains(c)
}

/// `@from` as `@to` in a text.
pub(super) fn rename_reference(text: &str, from: &str, to: &str) -> String {
    let pattern = format!("@{from}");
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(&pattern) {
        let after = &rest[at + pattern.len()..];
        out.push_str(&rest[..at]);
        // The whole name, not the start of a longer one.
        let longer = after.chars().next().is_some_and(|c| c.is_alphanumeric() || c == '_');
        out.push_str(if longer { &pattern } else { "@" });
        if !longer {
            out.push_str(to);
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

/// The commands that define commands: their argument is a name, not a use.
const DEFINERS: [&str; 7] = [
    "\\newcommand",
    "\\renewcommand",
    "\\providecommand",
    "\\DeclareRobustCommand",
    "\\DeclareMathOperator",
    "\\def",
    "\\let",
];

/// An argument of a command: a group, a command, or a character.
fn argument<'t>(s: &mut Scanner<'t>) -> Option<&'t str> {
    s.skip_spaces();
    let rest = &s.text[s.at..];
    if rest.starts_with('{') {
        return s.group();
    }
    let len = if rest.starts_with('\\') { command(rest).1 } else { rest.chars().next()?.len_utf8() };
    s.at += len;
    Some(&rest[..len])
}

/// The text with the commands of `macros` (name, number of arguments,
/// definition) replaced by what they stand for.
pub(super) fn expand(source: &str, macros: &[(String, u8, String)]) -> String {
    let mut text = source.to_string();
    if macros.is_empty() {
        return text;
    }
    for _ in 0..6 {
        let mut out = String::with_capacity(text.len());
        let mut changed = false;
        let mut i = 0;
        while let Some(found) = text[i..].find('\\') {
            let at = i + found;
            out.push_str(&text[i..at]);
            let (name, len) = command(&text[at..]);
            i = at + len;
            let defining = {
                let before = out.trim_end().trim_end_matches('{').trim_end().trim_end_matches('*');
                DEFINERS.iter().any(|d| before.ends_with(d))
            };
            let Some((_, arguments, body)) = macros.iter().find(|(n, _, _)| n == name).filter(|_| !defining) else {
                out.push_str(&text[at..i]);
                continue;
            };
            let mut s = Scanner { text: &text, at: i };
            let values: Option<Vec<&str>> = (0..*arguments).map(|_| argument(&mut s)).collect();
            let Some(values) = values else {
                out.push_str(&text[at..i]);
                continue;
            };
            let mut replaced = body.clone();
            // `\ ` at the end of a definition lost its space when it was read.
            if replaced.bytes().rev().take_while(|b| *b == b'\\').count() % 2 == 1 {
                replaced.push(' ');
            }
            for (k, value) in values.iter().enumerate().rev() {
                replaced = replaced.replace(&format!("#{}", k + 1), value);
            }
            // A command that opens an environment or starts a section is not a group.
            let structural =
                ["\\begin", "\\end", "\\item", "\\section", "\\subsection", "\\par"].iter().any(|c| body.contains(c));
            if structural {
                out.push_str(&replaced);
            } else {
                out.push('{');
                out.push_str(&replaced);
                out.push('}');
            }
            i = s.at;
            if *arguments == 0 {
                // TeX skips the spaces after a name.
                i += text[i..].len() - text[i..].trim_start_matches([' ', '\t']).len();
                if text[i..].starts_with('\n') && !text[i + 1..].trim_start_matches([' ', '\t']).starts_with('\n') {
                    i += 1;
                }
            }
            changed = true;
        }
        out.push_str(&text[i..]);
        // Commands that call each other without end: the text is left as it was.
        if out.len() > 8 * source.len() + 100_000 {
            return source.to_string();
        }
        text = out;
        if !changed {
            break;
        }
    }
    text
}

/// Commands that print nothing in the text, with their number of
/// arguments.
const SILENT: [(&str, usize); 86] = [
    ("maketitle", 0),
    ("tableofcontents", 0),
    ("listoffigures", 0),
    ("listoftables", 0),
    ("newpage", 0),
    ("clearpage", 0),
    ("cleardoublepage", 0),
    ("pagebreak", 0),
    ("nopagebreak", 0),
    ("noindent", 0),
    ("indent", 0),
    ("centering", 0),
    ("raggedright", 0),
    ("raggedleft", 0),
    ("bigskip", 0),
    ("medskip", 0),
    ("smallskip", 0),
    ("vfill", 0),
    ("hfill", 0),
    ("vspace", 1),
    ("hspace", 1),
    ("pagestyle", 1),
    ("thispagestyle", 1),
    ("pagenumbering", 1),
    ("setcounter", 2),
    ("addtocounter", 2),
    ("setlength", 2),
    ("addtolength", 2),
    ("addcontentsline", 3),
    ("FloatBarrier", 0),
    ("printnomenclature", 0),
    ("printglossary", 0),
    ("printglossaries", 0),
    ("printacronyms", 0),
    ("printbibliography", 0),
    ("makenomenclature", 0),
    ("makeglossaries", 0),
    ("nomenclature", 2),
    ("label", 1),
    ("caption", 1),
    ("nocite", 1),
    ("thanks", 1),
    ("footnotemark", 0),
    ("footnotetext", 1),
    ("tiny", 0),
    ("scriptsize", 0),
    ("footnotesize", 0),
    ("small", 0),
    ("normalsize", 0),
    ("large", 0),
    ("Large", 0),
    ("LARGE", 0),
    ("huge", 0),
    ("Huge", 0),
    ("rmfamily", 0),
    ("sffamily", 0),
    ("ttfamily", 0),
    ("normalfont", 0),
    ("upshape", 0),
    ("mdseries", 0),
    ("rm", 0),
    ("sf", 0),
    ("tt", 0),
    ("sc", 0),
    ("scshape", 0),
    ("color", 1),
    ("xspace", 0),
    ("protect", 0),
    ("relax", 0),
    ("sloppy", 0),
    ("null", 0),
    ("phantom", 1),
    ("pdfbookmark", 2),
    ("qedhere", 0),
    ("onecolumngrid", 0),
    ("twocolumngrid", 0),
    ("boldmath", 0),
    ("unboldmath", 0),
    ("flushbottom", 0),
    ("raggedbottom", 0),
    ("preprint", 1),
    ("vskip", 0),
    ("bgroup", 0),
    ("egroup", 0),
    ("IEEEpeerreviewmaketitle", 0),
    ("IEEEoverridecommandlockouts", 0),
];

/// Whether the reader gives `name` a meaning of its own: a definition of
/// that name in the document sets up LaTeX, and is not a shorthand.
pub(super) fn known(name: &str) -> bool {
    const STRUCTURE: [&str; 47] = [
        "part",
        "chapter",
        "section",
        "subsection",
        "subsubsection",
        "paragraph",
        "subparagraph",
        "item",
        "begin",
        "end",
        "par",
        "ref",
        "eqref",
        "cite",
        "citep",
        "citet",
        "footnote",
        "endnote",
        "includegraphics",
        "bibliography",
        "bibliographystyle",
        "appendix",
        "title",
        "author",
        "date",
        "affil",
        "affiliation",
        "address",
        "institute",
        "email",
        "keywords",
        "abstract",
        "textbf",
        "textit",
        "emph",
        "bf",
        "it",
        "em",
        "href",
        "input",
        "include",
        "index",
        "printindex",
        "makeindex",
        "added",
        "deleted",
        "replaced",
    ];
    STRUCTURE.contains(&name)
        || name.starts_with("the")
        || SILENT.iter().any(|(n, _)| *n == name)
        || PLAIN.contains(&name)
        || SIGNS.iter().any(|(n, _)| *n == name)
}

/// Commands that print their argument as it is.
const PLAIN: [&str; 22] = [
    "textrm",
    "textsf",
    "texttt",
    "textsc",
    "textnormal",
    "textup",
    "textmd",
    "mbox",
    "hbox",
    "text",
    "underline",
    "uline",
    "centerline",
    "fbox",
    "MakeUppercase",
    "MakeLowercase",
    "uppercase",
    "lowercase",
    "mathrm",
    "url",
    "nolinkurl",
    "path",
];

/// Commands that print a character.
const SIGNS: [(&str, &str); 59] = [
    ("LaTeX", "LaTeX"),
    ("TeX", "TeX"),
    ("ldots", "…"),
    ("dots", "…"),
    ("textellipsis", "…"),
    ("textdegree", "°"),
    ("degree", "°"),
    ("copyright", "©"),
    ("textcopyright", "©"),
    ("S", "§"),
    ("P", "¶"),
    ("pounds", "£"),
    ("euro", "€"),
    ("texteuro", "€"),
    ("textregistered", "®"),
    ("texttrademark", "™"),
    ("textbackslash", "\\"),
    ("textasciitilde", "~"),
    ("textasciicircum", "^"),
    ("textless", "<"),
    ("textgreater", ">"),
    ("textbar", "|"),
    ("textmu", "µ"),
    ("textperiodcentered", "·"),
    ("textquoteright", "’"),
    ("textquoteleft", "‘"),
    ("textquotedblleft", "“"),
    ("textquotedblright", "”"),
    ("textendash", "–"),
    ("textemdash", "—"),
    ("textbullet", "•"),
    ("textdagger", "†"),
    ("textdaggerdbl", "‡"),
    ("textsection", "§"),
    ("textparagraph", "¶"),
    ("textonehalf", "½"),
    ("ss", "ß"),
    ("o", "ø"),
    ("O", "Ø"),
    ("ae", "æ"),
    ("AE", "Æ"),
    ("oe", "œ"),
    ("OE", "Œ"),
    ("aa", "å"),
    ("AA", "Å"),
    ("l", "ł"),
    ("L", "Ł"),
    ("i", "ı"),
    ("j", "ȷ"),
    ("quad", " "),
    ("qquad", " "),
    ("newline", " "),
    ("linebreak", " "),
    ("today", ""),
    ("dag", "†"),
    ("ddag", "‡"),
    ("slash", "/"),
    ("og", "« "),
    ("fg", " »"),
];

/// The combining mark of an accent command.
fn accent(command: char) -> Option<char> {
    Some(match command {
        '\'' => '\u{301}',
        '`' => '\u{300}',
        '^' => '\u{302}',
        '"' => '\u{308}',
        '~' => '\u{303}',
        '=' => '\u{304}',
        '.' => '\u{307}',
        'c' => '\u{327}',
        'v' => '\u{30C}',
        'H' => '\u{30B}',
        'r' => '\u{30A}',
        'u' => '\u{306}',
        'k' => '\u{328}',
        'd' => '\u{323}',
        _ => return None,
    })
}

/// Digits and signs raised or lowered, when Unicode has them.
fn script(text: &str, raised: bool) -> Option<String> {
    let (digits, signs) = if raised {
        (['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'], [('-', '⁻'), ('+', '⁺'), ('−', '⁻')])
    } else {
        (['₀', '₁', '₂', '₃', '₄', '₅', '₆', '₇', '₈', '₉'], [('-', '₋'), ('+', '₊'), ('−', '₋')])
    };
    text.chars()
        .map(|c| match c.to_digit(10) {
            Some(d) => Some(digits[d as usize]),
            None => signs.iter().find(|(from, _)| *from == c).map(|(_, to)| *to),
        })
        .collect()
}

/// The words before a reference that the reference prints itself.
const REFERRED: &[&str] = &[
    "fig",
    "figs",
    "figure",
    "figures",
    "tab",
    "tabs",
    "table",
    "tables",
    "eq",
    "eqs",
    "eqn",
    "eqns",
    "equation",
    "equations",
    "sec",
    "secs",
    "sect",
    "section",
    "sections",
    "chapter",
    "chap",
    "appendix",
    "listing",
    "listings",
    "lst",
    "theorem",
    "theorems",
    "thm",
    "lemma",
    "lemmas",
    "proposition",
    "prop",
    "corollary",
    "definition",
    "def",
    "remark",
    "example",
    "§",
    "§§",
];

/// Removes the word a reference follows (`Fig.~`, `equation (`), which
/// the reference prints; whether a parenthesis was removed with it.
/// Takes off the word *page* (or *p.*) the text ends with, before a
/// page reference.
fn drop_page_word(out: &mut [Run]) {
    let Some(last) = out.last_mut() else { return };
    let text = last.text.trim_end_matches([' ', '\u{a0}']);
    let word_at = text.rfind(|c: char| c.is_whitespace() || c == '(').map_or(0, |at| at + 1);
    let word = text[word_at..].trim_end_matches('.').to_lowercase();
    let pages = ["page", "p", "pp", "seite", "s", "página", "pagina", "sida", "side", "strona", "страница", "стр"];
    if pages.contains(&word.as_str()) {
        last.text.truncate(word_at);
    }
}

fn drop_referred(out: &mut [Run], closes: bool) -> bool {
    let Some(last) = out.last_mut() else { return false };
    let text = last.text.trim_end_matches([' ', '\u{a0}']);
    let (text, paren) = match text.strip_suffix('(') {
        Some(before) if closes => (before.trim_end_matches([' ', '\u{a0}']), true),
        _ => (text, false),
    };
    let word_at = text
        .rfind(|c: char| c.is_whitespace() || c == '(' || c == '\u{a0}')
        .map_or(0, |at| at + text[at..].chars().next().map_or(1, char::len_utf8));
    let word = text[word_at..].trim_end_matches('.').to_lowercase();
    if !REFERRED.contains(&word.as_str()) {
        return false;
    }
    last.text.truncate(word_at);
    paren
}

/// The address of `\url` or `\href` without its escapes (`\%`, `\#`…).
fn unescape_url(url: &str) -> String {
    let mut out = String::new();
    let mut chars = url.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, chars.peek()) {
            ('\\', Some(&next)) if "%#_&~$".contains(next) => {
                out.push(next);
                chars.next();
            }
            _ => out.push(c),
        }
    }
    out
}

fn put(out: &mut Vec<Run>, text: &str, bold: bool, italic: bool) {
    if text.is_empty() {
        return;
    }
    let plain = |r: &Run| {
        !r.underline
            && !r.strike
            && r.script == Script::Normal
            && !r.smallcaps
            && !r.highlight
            && r.index.is_none()
            && r.style.is_none()
            && r.revision.is_none()
    };
    match out.last_mut() {
        Some(last) if last.bold == bold && last.italic == italic && plain(last) => last.text.push_str(text),
        _ => out.push(Run { text: text.to_string(), bold, italic, ..Default::default() }),
    }
}

/// The authors of the changes package's tracked changes, by id:
/// `\definechangesauthor[name={Ana Ruiz}, color=…]{a1}`.
pub(super) fn change_authors(source: &str) -> std::collections::HashMap<String, String> {
    let mut out = std::collections::HashMap::new();
    let mut rest = source;
    while let Some(at) = rest.find("\\definechangesauthor") {
        let mut s = Scanner { text: rest, at: at + "\\definechangesauthor".len() };
        let options = s.optional().unwrap_or("").to_string();
        if let Some(id) = s.group() {
            let name = options
                .split(',')
                .filter_map(|o| o.split_once('='))
                .find(|(k, _)| k.trim() == "name")
                .map(|(_, v)| v.trim().trim_matches(['{', '}']).to_string());
            out.insert(id.trim().to_string(), name.unwrap_or_else(|| id.trim().to_string()));
        }
        rest = &rest[at + 1..];
    }
    out
}

/// The term of `\index{…}`: the shown form of `sort@shown`, without
/// `|see` parts or quotes, and `!` subentries joined by a comma.
fn latex_index_term(entry: &str) -> String {
    let mut parts = vec![];
    for part in entry.split('|').next().unwrap_or("").split('!') {
        let shown = part.rsplit('@').next().unwrap_or(part);
        parts.push(shown.replace('"', "").trim().to_string());
    }
    parts.retain(|p| !p.is_empty());
    parts.join(", ")
}

/// Adds a run, joined to the last one when they have the same style.
fn append(out: &mut Vec<Run>, run: Run) {
    let style = |r: &Run| Run { text: String::new(), ..r.clone() };
    match out.last_mut() {
        Some(last) if style(last) == style(&run) => last.text.push_str(&run.text),
        _ => out.push(run),
    }
}

/// A space before a name if the text ends with a letter: `@` inside a
/// word is not a reference.
fn before_name(out: &mut Vec<Run>, bold: bool, italic: bool) {
    if out.last().and_then(|r| r.text.chars().last()).is_some_and(char::is_alphanumeric) {
        put(out, " ", bold, italic);
    }
}

impl Reader<'_> {
    /// Running LaTeX text as styled runs.
    pub(super) fn inline(&mut self, latex: &str) -> Vec<Run> {
        let mut out = vec![];
        self.inline_into(latex, false, false, &mut out);
        out
    }

    /// Running LaTeX text as text without styles.
    pub(super) fn plain(&mut self, latex: &str) -> String {
        let runs = self.inline(&latex.replace("\\\\", ", "));
        let text: String = tidy(runs).iter().map(|r| r.text.as_str()).collect();
        text.replace(" ,", ",").trim_matches([',', ' ']).to_string()
    }

    fn math_inline(&mut self, latex: &str) -> String {
        let typst = self.math(latex);
        if typst.is_empty() {
            String::new()
        } else {
            format!("${}$", typst.replace('\n', " "))
        }
    }

    pub(super) fn inline_into(&mut self, text: &str, mut bold: bool, mut italic: bool, out: &mut Vec<Run>) {
        let mut i = 0;
        while i < text.len() {
            let rest = &text[i..];
            let c = rest.chars().next().unwrap_or(' ');
            match c {
                '{' => {
                    let mut s = Scanner { text, at: i };
                    match s.group() {
                        Some(inner) => {
                            self.inline_into(inner, bold, italic, out);
                            i = s.at;
                        }
                        None => i += 1,
                    }
                }
                '}' => i += 1,
                '$' => {
                    let open = if rest.starts_with("$$") { 2 } else { 1 };
                    let inner = &rest[open..];
                    let mut end = None;
                    let mut chars = inner.char_indices();
                    // A `$` inside braces (`\mbox{if $x>0$}`) is the formula's.
                    let mut depth = 0usize;
                    while let Some((k, c)) = chars.next() {
                        match c {
                            '\\' => {
                                chars.next();
                            }
                            '{' => depth += 1,
                            '}' => depth = depth.saturating_sub(1),
                            '$' if depth == 0 => {
                                end = Some(k);
                                break;
                            }
                            _ => {}
                        }
                    }
                    match end {
                        Some(end) => {
                            let math = self.math_inline(&inner[..end]);
                            put(out, &math, bold, italic);
                            i += open + end + if inner[end..].starts_with("$$") { 2 } else { 1 };
                        }
                        None => i += 1,
                    }
                }
                '~' => {
                    put(out, "\u{a0}", bold, italic);
                    i += 1;
                }
                '-' if rest.starts_with("---") => {
                    put(out, "—", bold, italic);
                    i += 3;
                }
                '-' if rest.starts_with("--") => {
                    put(out, "–", bold, italic);
                    i += 2;
                }
                '`' => {
                    let double = rest.starts_with("``");
                    put(out, if double { "“" } else { "‘" }, bold, italic);
                    i += if double { 2 } else { 1 };
                }
                '\'' if rest.starts_with("''") => {
                    put(out, "”", bold, italic);
                    i += 2;
                }
                '\\' => i = self.inline_command(text, i, &mut bold, &mut italic, out),
                _ => {
                    let mut buffer = [0u8; 4];
                    put(out, c.encode_utf8(&mut buffer), bold, italic);
                    i += c.len_utf8();
                }
            }
        }
    }

    /// The letter an accent command is given, with its mark.
    fn accented(&mut self, text: &str, at: usize, mark: char) -> (String, usize) {
        let mut s = Scanner { text, at };
        s.skip_spaces();
        let rest = &text[s.at..];
        let (base, next) = if rest.starts_with('{') {
            match s.group() {
                Some(group) => (group, s.at),
                None => ("", s.at + 1),
            }
        } else if rest.starts_with('\\') {
            let (_, len) = command(rest);
            (&rest[..len], s.at + len)
        } else {
            let len = rest.chars().next().map_or(0, char::len_utf8);
            (&rest[..len], s.at + len)
        };
        let base = match base.trim() {
            "\\i" => "i",
            "\\j" => "j",
            other => other,
        };
        let mut letters = base.chars();
        let composed: String = match letters.next() {
            Some(first) => [first, mark].into_iter().nfc().chain(letters).collect(),
            None => String::new(),
        };
        (composed, next)
    }

    /// The command at `i` of `text`: what it prints is added to `out`;
    /// where the text goes on.
    fn inline_command(
        &mut self,
        text: &str,
        i: usize,
        bold: &mut bool,
        italic: &mut bool,
        out: &mut Vec<Run>,
    ) -> usize {
        let rest = &text[i..];
        let (name, len) = command(rest);
        let after = i + len;
        let (b, it) = (*bold, *italic);
        if name.is_empty() {
            let Some(c) = rest[1..].chars().next() else { return text.len() };
            match c {
                '%' | '&' | '_' | '#' | '{' | '}' => {
                    let mut buffer = [0u8; 4];
                    put(out, c.encode_utf8(&mut buffer), b, it);
                }
                // A dollar in a text would open a formula: the symbol, as a formula.
                '$' => put(out, "$dollar$", b, it),
                ',' => put(out, "\u{2009}", b, it),
                ' ' | ';' | ':' | '\n' => put(out, " ", b, it),
                '\\' => {
                    put(out, " ", b, it);
                    let mut s = Scanner { text, at: after };
                    if text[s.at..].starts_with('*') {
                        s.at += 1;
                    }
                    if text[s.at..].starts_with('[') {
                        let _ = s.optional();
                    }
                    return s.at;
                }
                '(' | '[' => {
                    let close = if c == '(' { "\\)" } else { "\\]" };
                    if let Some(end) = text[after..].find(close) {
                        let math = self.math_inline(&text[after..after + end]);
                        put(out, &math, b, it);
                        return after + end + 2;
                    }
                }
                c => {
                    if let Some(mark) = accent(c).filter(|_| !c.is_ascii_alphabetic()) {
                        let (letter, next) = self.accented(text, after, mark);
                        put(out, &letter, b, it);
                        return next;
                    }
                }
            }
            return after;
        }
        let mut s = Scanner { text, at: after };
        if text[s.at..].starts_with('*') {
            s.at += 1;
        }
        // TeX skips the spaces after a name.
        let spaces = |at: usize| at + (text[at..].len() - text[at..].trim_start_matches([' ', '\t', '\n']).len());
        if let Some((_, arguments)) = SILENT.iter().find(|(n, _)| *n == name) {
            while text[s.at..].trim_start().starts_with('[') && s.optional().is_some() {}
            for _ in 0..*arguments {
                if s.group().is_none() {
                    break;
                }
            }
            return if *arguments == 0 { spaces(s.at) } else { s.at };
        }
        if let Some((_, sign)) = SIGNS.iter().find(|(n, _)| *n == name) {
            put(out, sign, b, it);
            return spaces(s.at);
        }
        // Underlined, struck, raised, lowered, in small capitals: the text
        // of the argument with that style.
        let decoration: Option<fn(&mut Run)> = match name {
            "underline" | "uline" | "ul" => Some(|r| r.underline = true),
            "sout" | "st" => Some(|r| r.strike = true),
            "textsc" => Some(|r| r.smallcaps = true),
            // soul's and lua-ul's highlighting.
            "hl" | "highLight" => Some(|r| r.highlight = true),
            "textsuperscript" => Some(|r| r.script = Script::Super),
            "textsubscript" => Some(|r| r.script = Script::Sub),
            _ => None,
        };
        if let Some(decorate) = decoration {
            let Some(inner) = s.group() else { return after };
            let mut runs = vec![];
            self.inline_into(inner, b, it, &mut runs);
            for mut run in runs {
                decorate(&mut run);
                append(out, run);
            }
            return s.at;
        }
        if PLAIN.contains(&name) {
            return match s.group() {
                Some(inner) if name == "url" => {
                    // An address decker links to by itself, or a link to it.
                    let url = unescape_url(inner.trim());
                    let bare = matches!(deck_core::paper::links(&url)[..], [deck_core::paper::Linked::Link { source, .. }] if source == url);
                    match (bare, deck_core::paper::is_url(&url)) {
                        (true, _) => put(out, &url, b, it),
                        (false, true) => put(out, &format!("[{url}]({url})"), b, it),
                        (false, false) => put(out, &url, b, it),
                    }
                    s.at
                }
                Some(inner) if matches!(name, "nolinkurl" | "path") => {
                    put(out, &unescape_url(inner.trim()), b, it);
                    s.at
                }
                Some(inner) => {
                    self.inline_into(inner, b, it, out);
                    s.at
                }
                None => after,
            };
        }
        let cites = name.to_lowercase().starts_with("cite")
            || matches!(
                name,
                "parencite"
                    | "newcite"
                    | "shortcite"
                    | "textcite"
                    | "autocite"
                    | "footcite"
                    | "fullcite"
                    | "supercite"
                    | "Parencite"
                    | "Textcite"
            );
        if cites {
            // `\cite[p.~3]{key}`, `\citep[see][p.~3]{key}`: the last
            // optional argument is the locator, `@key[p. 3]`.
            let mut locator = None;
            while text[s.at..].trim_start().starts_with('[') {
                let Some(o) = s.optional() else { break };
                locator = Some(o);
            }
            let Some(keys) = s.group() else { return s.at };
            let mut names: Vec<String> =
                keys.split(',').map(str::trim).filter(|k| !k.is_empty()).map(|k| format!("@{k}")).collect();
            let locator = locator
                .map(|l| l.replace('~', " ").replace(['{', '}'], "").replace("\\,", " ").trim().to_string())
                .filter(|l| !l.is_empty() && !l.contains(['[', ']', '\\']));
            if let (Some(locator), Some(last)) = (locator, names.last_mut()) {
                last.push_str(&format!("[{locator}]"));
            }
            before_name(out, b, it);
            put(out, &names.join(" "), b, it);
            return s.at;
        }
        match name {
            "textbf" | "textit" | "emph" | "textsl" | "mathbf" | "mathit" => {
                let Some(inner) = s.group() else { return after };
                let (bold, italic) = match name {
                    "textbf" | "mathbf" => (true, it),
                    "emph" => (b, !it),
                    _ => (b, true),
                };
                self.inline_into(inner, bold, italic, out);
                s.at
            }
            "bf" | "bfseries" => {
                *bold = true;
                spaces(s.at)
            }
            "it" | "itshape" | "em" | "sl" | "slshape" => {
                *italic = true;
                spaces(s.at)
            }
            // `page~\pageref{fig:a}`: the page of the block, `@fig:a[page]`.
            "pageref" => {
                let Some(labels) = s.group() else { return after };
                drop_page_word(out);
                let names: Vec<String> = labels
                    .split(',')
                    .map(super::text::label)
                    .filter(|l| !l.is_empty())
                    .map(|l| format!("@{l}[page]"))
                    .collect();
                before_name(out, b, it);
                put(out, &names.join(", "), b, it);
                s.at
            }
            "ref" | "eqref" | "autoref" | "cref" | "Cref" | "subref" | "vref" | "nameref" => {
                let Some(labels) = s.group() else { return after };
                let closes = text[s.at..].starts_with(')');
                let paren = drop_referred(out, closes);
                let names: Vec<String> = labels
                    .split(',')
                    .map(super::text::label)
                    .filter(|l| !l.is_empty())
                    .map(|l| format!("@{l}"))
                    .collect();
                before_name(out, b, it);
                put(out, &names.join(", "), b, it);
                let next = s.at + usize::from(paren);
                // A letter right after the name would be read as part of it.
                if text[next..].starts_with(|c: char| key_char(c) && !matches!(c, '.' | ':' | '/' | '-')) {
                    put(out, "\u{200b}", b, it);
                }
                next
            }
            // Tracked changes of the changes package.
            "added" | "deleted" | "replaced" => {
                let options = s.optional().unwrap_or("");
                let id = options
                    .split(',')
                    .filter_map(|o| o.split_once('='))
                    .find(|(k, _)| k.trim() == "id")
                    .map_or("", |(_, v)| v.trim().trim_matches(['{', '}']));
                let author = self.change_authors.get(id).cloned().unwrap_or_else(|| id.to_string());
                let Some(first) = s.group() else { return after };
                let parts = if name == "replaced" {
                    let Some(old) = s.group() else { return after };
                    vec![(RevisionKind::Deletion, old), (RevisionKind::Insertion, first)]
                } else {
                    let kind = if name == "added" { RevisionKind::Insertion } else { RevisionKind::Deletion };
                    vec![(kind, first)]
                };
                for (kind, latex) in parts {
                    let mut inner = vec![];
                    self.inline_into(latex, b, it, &mut inner);
                    for mut run in inner {
                        run.revision = Some(Revision { kind, author: author.clone(), date: String::new() });
                        append(out, run);
                    }
                }
                s.at
            }
            "index" => {
                let Some(inner) = s.group() else { return after };
                let term = latex_index_term(&self.plain(inner));
                deck_core::paper::mark_last_word(out, &term);
                s.at
            }
            // A note: the endnotes package's too.
            "footnote" | "endnote" => {
                let _ = s.optional();
                let Some(inner) = s.group() else { return after };
                let mut note = self.plain(inner);
                if note.matches('[').count() != note.matches(']').count() {
                    note = note.replace('[', "(").replace(']', ")");
                }
                put(out, &format!("^[{note}]"), b, it);
                s.at
            }
            "href" => {
                let (Some(address), Some(shown)) = (s.group(), s.group()) else { return after };
                let url = unescape_url(address.trim()).replace(' ', "%20").replace(')', "%29");
                if !deck_core::paper::is_url(&url) {
                    // A path or a place: its text.
                    self.inline_into(shown, b, it, out);
                    return s.at;
                }
                let mut inner = vec![];
                self.inline_into(shown, b, it, &mut inner);
                let label: String = inner.iter().map(|r| r.text.as_str()).collect();
                let label = label.trim().replace('[', "(").replace(']', ")").replace('\n', " ");
                if label.is_empty() || label == url {
                    put(out, &url, b, it);
                } else {
                    put(out, &format!("[{label}]({url})"), b, it);
                }
                s.at
            }
            "email" | "doi" => {
                let Some(inner) = s.group() else { return after };
                put(out, inner.trim(), b, it);
                s.at
            }
            "textcolor" | "colorbox" => {
                let _ = s.optional();
                let (Some(_), Some(inner)) = (s.group(), s.group()) else { return after };
                self.inline_into(inner, b, it, out);
                s.at
            }
            "makebox" | "parbox" | "raisebox" | "resizebox" | "scalebox" => {
                while text[s.at..].trim_start().starts_with('[') && s.optional().is_some() {}
                let skipped = match name {
                    "makebox" => 0,
                    "resizebox" => 2,
                    _ => 1,
                };
                for _ in 0..skipped {
                    let _ = s.group();
                }
                while text[s.at..].trim_start().starts_with('[') && s.optional().is_some() {}
                let Some(inner) = s.group() else { return s.at };
                self.inline_into(inner, b, it, out);
                s.at
            }
            // pifont's symbols: the check marks, crosses and stars papers use.
            "ding" => {
                let Some(number) = s.group() else { return after };
                let sign = match number.trim() {
                    "51" => "✓",
                    "52" => "✔",
                    "55" => "✗",
                    "56" => "✘",
                    "72" => "★",
                    "73" => "☆",
                    "108" => "●",
                    "109" => "❍",
                    "110" => "■",
                    "113" => "❑",
                    "117" => "◆",
                    _ => "•",
                };
                put(out, sign, b, it);
                s.at
            }
            // Overlaps: what they hold.
            "rlap" | "llap" | "clap" => {
                let Some(inner) = s.group() else { return after };
                self.inline_into(inner, b, it, out);
                s.at
            }
            // hyperref: the text for the page, not the bookmark's.
            "texorpdfstring" => {
                let Some(inner) = s.group() else { return after };
                let _ = s.group();
                self.inline_into(inner, b, it, out);
                s.at
            }
            "ensuremath" => {
                let Some(inner) = s.group() else { return after };
                let math = self.math_inline(inner);
                put(out, &math, b, it);
                s.at
            }
            "si" | "unit" | "SI" | "qty" | "num" => {
                let _ = s.optional();
                let Some(first) = s.group() else { return after };
                let mut number = String::new();
                let mut unit = first;
                if matches!(name, "SI" | "qty") {
                    number = first.trim().to_string();
                    unit = s.group().unwrap_or("");
                }
                if name == "num" {
                    put(out, first.trim(), b, it);
                    return s.at;
                }
                let unit = match siunitx(&format!("\\si{{{unit}}}")) {
                    Some(typst) => {
                        // `m/s#super[2]`: Typst markup, written here with raised digits.
                        let mut plain = String::new();
                        let mut rest = typst.as_str();
                        while let Some(at) = rest.find("#super[") {
                            let inner = &rest[at + 7..];
                            let end = inner.find(']').unwrap_or(inner.len());
                            plain.push_str(&rest[..at]);
                            plain.push_str(
                                &script(&inner[..end], true).unwrap_or_else(|| format!("^{}", &inner[..end])),
                            );
                            rest = inner.get(end + 1..).unwrap_or("");
                        }
                        plain.push_str(rest);
                        plain
                    }
                    None => unit.replace('\\', " ").split_whitespace().collect::<Vec<_>>().join(" "),
                };
                if !number.is_empty() {
                    put(out, &format!("{number}\u{a0}"), b, it);
                }
                put(out, &unit, b, it);
                s.at
            }
            "gls" | "Gls" | "glspl" | "Glspl" | "ac" | "Ac" | "acs" | "acl" | "acf" | "acp" | "Acp" | "acrshort"
            | "acrlong" | "acrfull" => {
                let _ = s.optional();
                let Some(key) = s.group() else { return after };
                let key = key.trim();
                if self.acronyms.iter().any(|a| a == key) {
                    before_name(out, b, it);
                    put(out, &format!("@{key}"), b, it);
                } else {
                    self.warn(format!("acronym {key}: it is not defined in the document: its name is written"));
                    put(out, key, b, it);
                }
                s.at
            }
            _ => {
                // A letter accent (`\c{c}`, `\v s`), a notation typed in the text, or a command not known.
                let mut letters = name.chars();
                if let (Some(letter), None) = (letters.next(), letters.next()) {
                    if let Some(mark) = accent(letter) {
                        let (composed, next) = self.accented(text, s.at, mark);
                        put(out, &composed, b, it);
                        return next;
                    }
                }
                if let Some((_, of)) = self.char_styles.iter().find(|(n, _)| n == name).cloned() {
                    let Some(inner) = s.group() else { return after };
                    let mut runs = vec![];
                    self.inline_into(&of.replace("#1", inner), b, it, &mut runs);
                    for mut run in runs {
                        run.style = Some(name.to_string());
                        append(out, run);
                    }
                    return s.at;
                }
                if let Some(arguments) = self.formulas.arguments(name) {
                    let mut latex = format!("\\{name}");
                    for _ in 0..arguments {
                        match s.group() {
                            Some(value) => latex.push_str(&format!("{{{value}}}")),
                            None => break,
                        }
                    }
                    let math = self.math_inline(&latex);
                    put(out, &math, b, it);
                    return if arguments == 0 { spaces(s.at) } else { s.at };
                }
                self.warn(format!("command \\{name} is not known: it is left out, what it holds is kept as text"));
                spaces(s.at)
            }
        }
    }
}

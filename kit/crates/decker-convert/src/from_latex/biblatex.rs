//! The entries of a `.bbl` file made by biblatex, written back as a `.bib` file.
//!
//! BibTeX writes its `.bbl` as LaTeX (`\bibitem{key} text`, read in `listed.rs`);
//! biblatex writes data instead, one `\entry` for each entry, with its fields:
//!
//! ```text
//! \entry{stokes1847}{article}{}
//!   \name{author}{1}{}{%
//!     {{hash=SG}{family={Stokes}, given={George},}}%
//!   }
//!   \field{title}{On waves}
//!   \verb{doi}
//!   \verb 10.1/x
//!   \endverb
//! \endentry
//! ```
//!
//! The data is not LaTeX to typeset (`\verb` lines do not even close), so it is read
//! here as text, and each entry becomes an entry of a `.bib` file with the same
//! fields: the entries are then cited as the paper cites them, with their authors and
//! titles, not as a note.

/// The fields of biblatex's own bookkeeping, which are not part of the entry.
const BOOKKEEPING: &[&str] = &[
    "labelnamesource",
    "labeltitlesource",
    "labeldatesource",
    "labelalpha",
    "extraalpha",
    "sortinit",
    "sortinithash",
    "extradate",
    "extraname",
];

/// Whether a `.bbl` file was made by biblatex.
pub(super) fn is_biblatex(bbl: &str) -> bool {
    bbl.contains("\\entry{") && bbl.contains("\\endentry")
}

/// The entries of a `.bbl` file made by biblatex, as the text of a `.bib` file, with
/// the key of each.
pub(super) fn bib_entries(bbl: &str) -> Vec<(String, String)> {
    let mut entries = Vec::new();
    let mut rest = bbl;
    // `find` gives where the next entry starts; `split_once` cuts at its end.
    while let Some(start) = rest.find("\\entry{") {
        let after = &rest[start + "\\entry".len()..];
        let (entry, next) = after.split_once("\\endentry").unwrap_or((after, ""));
        if let Some(written) = bib_entry(entry) {
            entries.push(written);
        }
        rest = next;
    }
    entries
}

/// One entry: `{key}{type}{options}` and then its data.
fn bib_entry(entry: &str) -> Option<(String, String)> {
    let (key, rest) = group(entry)?;
    let (kind, rest) = group(rest)?;
    let (_, mut rest) = group(rest)?;
    let mut fields: Vec<(String, String)> = Vec::new();
    while let Some(at) = rest.find('\\') {
        rest = &rest[at + 1..];
        let command: String = rest.chars().take_while(char::is_ascii_alphabetic).collect();
        rest = &rest[command.len()..];
        let read = match command.as_str() {
            "name" => name_field(rest),
            "field" | "range" => plain_field(rest),
            "list" => list_field(rest),
            "verb" => verb_field(rest),
            _ => None,
        };
        if let Some((field, value, after)) = read {
            if !BOOKKEEPING.contains(&field.as_str()) && !value.trim().is_empty() {
                fields.push((field, value));
            }
            rest = after;
        }
    }
    Some((key.trim().to_string(), written(key.trim(), kind.trim(), &fields)))
}

/// `\name{author}{2}{}{{{hash=…}{family={A}, given={B},}}…}`: the people, as
/// `.bib` writes them (`A, B and C, D`).
fn name_field(text: &str) -> Option<(String, String, &str)> {
    let (role, rest) = group(text)?;
    let (_, rest) = group(rest)?;
    let (_, rest) = group(rest)?;
    let (people, rest) = group(rest)?;
    let mut names = Vec::new();
    let mut inside = people;
    // Each person is a group `{{hash=…}{parts}}`.
    while let Some((person, after)) = group(inside) {
        names.extend(person_name(person));
        inside = after;
    }
    Some((role.to_string(), names.join(" and "), rest))
}

/// The name of one person as `.bib` writes it: `von Last, Jr., First`. `None` for a
/// person with no family name.
fn person_name(person: &str) -> Option<String> {
    let part = |name: &str| part_of(person, name);
    let family = part("family")?;
    let family = match part("prefix") {
        Some(prefix) => format!("{prefix} {family}"),
        None => family,
    };
    Some(match (part("given"), part("suffix")) {
        (Some(given), Some(suffix)) => format!("{family}, {suffix}, {given}"),
        (Some(given), None) => format!("{family}, {given}"),
        (None, _) => family,
    })
}

/// The value of `name={…}` inside the group of a person, without biblatex's commands
/// of spacing.
fn part_of(person: &str, name: &str) -> Option<String> {
    let pattern = format!("{name}=");
    let mut rest = person;
    // A name such as `family=` must not be found inside `familyi=`: the character
    // before it is not a letter.
    while let Some(at) = rest.find(&pattern) {
        let before = rest[..at].chars().last();
        let after = &rest[at + pattern.len()..];
        if before.is_none_or(|character| !character.is_ascii_alphabetic()) {
            return group(after).map(|(value, _)| cleaned(value));
        }
        rest = after;
    }
    None
}

/// `\field{title}{value}` (and `\range{pages}{value}`).
fn plain_field(text: &str) -> Option<(String, String, &str)> {
    let (field, rest) = group(text)?;
    let (value, rest) = group(rest)?;
    Some((bib_name(field), cleaned(value), rest))
}

/// `\list{publisher}{2}{{A}{B}}`: the items joined by `and`, as `.bib` lists them.
fn list_field(text: &str) -> Option<(String, String, &str)> {
    let (field, rest) = group(text)?;
    let (_, rest) = group(rest)?;
    let (items, rest) = group(rest)?;
    let mut values = Vec::new();
    let mut inside = items;
    while let Some((item, after)) = group(inside) {
        values.push(cleaned(item));
        inside = after;
    }
    Some((field.to_string(), values.join(" and "), rest))
}

/// `\verb{doi}`, then a line `\verb value`, then `\endverb`.
fn verb_field(text: &str) -> Option<(String, String, &str)> {
    let (field, rest) = group(text)?;
    let (body, rest) = rest.split_once("\\endverb")?;
    let value: Vec<&str> =
        body.lines().map(str::trim).filter_map(|line| line.strip_prefix("\\verb")).map(str::trim).collect();
    Some((field.to_string(), value.join(""), rest))
}

/// The name `.bib` files give a field biblatex names otherwise.
fn bib_name(field: &str) -> String {
    match field {
        "journaltitle" => "journal".to_string(),
        other => other.to_string(),
    }
}

/// A value without biblatex's commands of spacing and punctuation, which only a
/// biblatex style knows.
fn cleaned(value: &str) -> String {
    let commands = [
        ("bibrangedash", "--"),
        ("bibinitperiod", "."),
        ("bibnamedelima", " "),
        ("bibnamedelimb", " "),
        ("bibnamedelimi", " "),
        ("bibinitdelim", " "),
        ("bibinithyphendelim", ".-"),
    ];
    let mut replaced = value.replace('%', "");
    for (command, by) in commands {
        // TeX takes the space after a command as the end of its name: it goes too.
        replaced = replaced.replace(&format!("\\{command} "), by).replace(&format!("\\{command}"), by);
    }
    replaced.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The first group in braces of a text, after any spaces and `%`: what is inside it,
/// and the text after it. `None` when the text does not start with a group.
fn group(text: &str) -> Option<(&str, &str)> {
    let start = text.find(|character: char| !character.is_whitespace() && character != '%')?;
    let text = &text[start..];
    if !text.starts_with('{') {
        return None;
    }
    let mut depth = 0_usize;
    for (at, character) in text.char_indices() {
        match character {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some((&text[1..at], &text[at + 1..]));
                }
            }
            _ => {}
        }
    }
    None
}

/// An entry as a `.bib` file writes it.
fn written(key: &str, kind: &str, fields: &[(String, String)]) -> String {
    let mut text = format!("@{kind}{{{key},\n");
    for (field, value) in fields {
        text.push_str(&format!("  {field} = {{{value}}},\n"));
    }
    text.push_str("}\n\n");
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_of_biblatex_becomes_an_entry_of_a_bib_file() {
        let bbl = "\\datalist[entry]{none}\n  \\entry{stokes:1847}{article}{}\n    \\name{author}{2}{}{%\n      \
                   {{hash=SG}{%\n         family={Stokes},\n         familyi={S\\bibinitperiod},\n         \
                   given={George\\bibnamedelima G.},\n      }}%\n      {{hash=AG}{family={Airy}, given={G.},}}%\n    }\n    \
                   \\strng{namehash}{SG1}\n    \\field{labelnamesource}{author}\n    \\field{title}{{On} waves}\n    \
                   \\field{journaltitle}{Trans. Camb.}\n    \\field{pages}{1\\bibrangedash 9}\n    \\verb{doi}\n    \
                   \\verb 10.1/x_y\n    \\endverb\n  \\endentry\n";
        assert!(is_biblatex(bbl));
        let entries = bib_entries(bbl);
        assert_eq!(entries.len(), 1);
        let (key, text) = &entries[0];
        assert_eq!(key, "stokes:1847");
        assert_eq!(
            text,
            "@article{stokes:1847,\n  author = {Stokes, George G. and Airy, G.},\n  title = {{On} waves},\n  \
             journal = {Trans. Camb.},\n  pages = {1--9},\n  doi = {10.1/x_y},\n}\n\n"
        );
    }
}

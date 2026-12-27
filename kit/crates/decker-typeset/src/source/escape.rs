//! What must be escaped, in markup and in strings.
//!
//! It is what keeps the words of a person words: nothing typed in a text, a caption or a name can
//! become a command of Typst. Only `source/` calls it; the rest of the crate gives texts and never
//! writes a backslash.

/// The characters that always mean something in Typst markup.
const ALWAYS: &str = "\\#*_`$<>@[]~";

/// Whether the character `c` of a text must take a backslash in markup, given the
/// characters before and after it (`None` at an end of the text).
///
/// Some characters only mean something next to others: two hyphens are a dash, three
/// dots an ellipsis, two slashes start a comment. They are escaped only there, so that
/// ordinary text stays readable in the source.
pub(super) fn needs_backslash(before: Option<char>, c: char, after: Option<char>) -> bool {
    if ALWAYS.contains(c) {
        return true;
    }
    match c {
        // `--` and `---` are dashes, `-?` a soft hyphen; at the start, `- ` is a list item.
        '-' => before.is_none_or(|b| b == '-') || matches!(after, Some('-' | '?')),
        // `...` is an ellipsis; `1.` at the start of a line is a numbered item.
        '.' => before == Some('.') || after == Some('.') || before.is_some_and(|b| b.is_ascii_digit()),
        // `//` and `/*` start comments; at the start, `/ ` is a term of a term list.
        '/' => before.is_none_or(|b| b == '/') || matches!(after, Some('/' | '*')),
        // At the start of a line, a heading and a numbered item.
        '=' | '+' => before.is_none(),
        _ => false,
    }
}

/// Writes a text as a Typst string, with its quotes: `"a \"b\""`.
pub(super) fn string(text: &str, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(c),
        }
    }
    out.push('"');
}

/// Whether a name can be written as it is in code: letters, digits, `-` and `_`, not
/// starting with a digit, in parts joined by dots (`decker.figure`).
pub(super) fn is_name(name: &str) -> bool {
    let part = |part: &str| {
        let mut chars = part.chars();
        chars.next().is_some_and(|first| first.is_alphabetic() || first == '_')
            && chars.all(|c| c.is_alphanumeric() || c == '_' || c == '-')
    };
    !name.is_empty() && name.split('.').all(part)
}

/// Whether a label can be written as `<label>`: letters, digits and `_ - . :`.
pub(super) fn is_label(label: &str) -> bool {
    !label.is_empty() && label.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | ':'))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A text as markup, each character escaped as [`needs_backslash`] says.
    fn markup(text: &str) -> String {
        let chars: Vec<char> = text.chars().collect();
        let mut out = String::new();
        for (index, &c) in chars.iter().enumerate() {
            let before = index.checked_sub(1).map(|at| chars[at]);
            if needs_backslash(before, c, chars.get(index + 1).copied()) {
                out.push('\\');
            }
            out.push(c);
        }
        out
    }

    #[test]
    fn signs_of_markup_take_a_backslash() {
        assert_eq!(
            markup("a*b_c #d $e @f <g> [h] ~ `i` \\"),
            "a\\*b\\_c \\#d \\$e \\@f \\<g\\> \\[h\\] \\~ \\`i\\` \\\\"
        );
    }

    #[test]
    fn signs_that_need_company_are_escaped_only_with_it() {
        assert_eq!(markup("well-known, 3.5 m/s, a = b + c."), "well-known, 3\\.5 m/s, a = b + c.");
        assert_eq!(markup("a -- b... c // d /* e"), "a \\-\\- b\\.\\.\\. c \\/\\/ d \\/\\* e");
        assert_eq!(markup("- item"), "\\- item");
        assert_eq!(markup("= title"), "\\= title");
        assert_eq!(markup("+ item"), "\\+ item");
        assert_eq!(markup("/ term"), "\\/ term");
        assert_eq!(markup("1. item"), "1\\. item");
    }

    #[test]
    fn strings_escape_quotes_and_backslashes() {
        let mut out = String::new();
        string("a \"b\" \\ c\nd", &mut out);
        assert_eq!(out, "\"a \\\"b\\\" \\\\ c\\nd\"");
    }

    #[test]
    fn names_and_labels_are_checked() {
        assert!(is_name("decker.figure") && is_name("list-item") && is_name("_x1"));
        assert!(!is_name("") && !is_name("1x") && !is_name("a..b") && !is_name("a b") && !is_name("f(x)"));
        assert!(is_label("fig:tank") && is_label("eq:1.2"));
        assert!(!is_label("") && !is_label("a b") && !is_label("a>b"));
    }
}

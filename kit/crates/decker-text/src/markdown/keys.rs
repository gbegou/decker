//! The names that follow an `@`: citation keys, labels, acronym keys.
//!
//! The writer and the reader share these rules, so that a name written bare is read back whole. A
//! name they cannot hold is written in braces instead.

/// Whether a character can stand anywhere in a name written bare, as in `@knuth1984`.
pub(super) fn is_name_end(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Whether a character can stand inside a bare name: letters, digits, and the punctuation
/// usual in keys and labels (`fig:tank`, `smith-jones.2020`).
pub(super) fn is_name_inside(c: char) -> bool {
    is_name_end(c) || matches!(c, ':' | '.' | '+' | '/' | '-')
}

/// Whether a name can be written bare after `@`: it starts and ends with a letter, a digit
/// or an underscore, and holds only name characters. Other names are written in braces,
/// `@{…}`.
pub(super) fn is_bare(name: &str) -> bool {
    let ends = name.chars().next().is_some_and(is_name_end) && name.chars().last().is_some_and(is_name_end);
    ends && name.chars().all(is_name_inside)
}

/// Writes a name after its `@`, bare when it can be: `@knuth1984`, `@{a key}`.
pub(super) fn write_name(name: &str) -> String {
    if is_bare(name) {
        format!("@{name}")
    } else {
        format!("@{{{name}}}")
    }
}

/// Reads a name that starts at `at`, the place after an `@`. Gives the name and the place
/// after it, or `None` when no name starts there.
///
/// A bare name stops before the punctuation that ends it: in `@knuth1984.` the full stop
/// belongs to the sentence.
pub(super) fn read_name(chars: &[char], at: usize, end: usize) -> Option<(String, usize)> {
    if chars.get(at) == Some(&'{') {
        // `position` finds the first closing brace; its index counts from `at + 1`.
        let close = chars[at + 1..end].iter().position(|c| *c == '}')? + at + 1;
        return Some((chars[at + 1..close].iter().collect(), close + 1));
    }
    let mut stop = at;
    while stop < end && is_name_inside(chars[stop]) {
        stop += 1;
    }
    while stop > at && !is_name_end(chars[stop - 1]) {
        stop -= 1;
    }
    (stop > at).then(|| (chars[at..stop].iter().collect(), stop))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads a name at the start of a text.
    fn read(text: &str) -> Option<(String, usize)> {
        let chars: Vec<char> = text.chars().collect();
        read_name(&chars, 0, chars.len())
    }

    #[test]
    fn a_bare_name_stops_before_the_punctuation_of_the_sentence() {
        assert_eq!(read("knuth1984. Then"), Some(("knuth1984".into(), 9)));
        assert_eq!(read("fig:tank-2)"), Some(("fig:tank-2".into(), 10)));
        assert_eq!(read("a.b.c..."), Some(("a.b.c".into(), 5)));
        assert_eq!(read(". no"), None);
    }

    #[test]
    fn other_names_go_in_braces() {
        assert_eq!(write_name("knuth1984"), "@knuth1984");
        assert_eq!(write_name("a key"), "@{a key}");
        assert_eq!(write_name("trailing."), "@{trailing.}");
        assert_eq!(read("{a key} x"), Some(("a key".into(), 7)));
        assert_eq!(read("{open"), None);
    }
}

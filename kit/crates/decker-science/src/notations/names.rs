//! The names of entries and styles: what a name may be, and its two spellings.
//!
//! A name is made of letters only, because it becomes a LaTeX command (`\velocity`), and
//! LaTeX commands hold no digit and no sign. A name may have one prefix, set apart by a
//! dot (`blq.thickness`): in Typst the prefix is a module, so that the notation is written
//! `blq.thickness`; LaTeX has no such thing and gets the name in one word, `\blqthickness`.

/// Whether `name` can be the name of an entry or of a style: two ASCII letters or more,
/// with at most one prefix of the same shape before a dot.
///
/// ```
/// use decker_science::notations::valid_name;
///
/// assert!(valid_name("velocity"));
/// assert!(valid_name("blq.thickness"));
/// assert!(!valid_name("x"), "one letter is a variable, not a name");
/// assert!(!valid_name("x1"), "no digits: LaTeX commands have none");
/// assert!(!valid_name("a.b.c"), "one prefix at most");
/// ```
pub fn valid_name(name: &str) -> bool {
    // A closure: a small function written in place, here kept in the variable `part` and
    // called twice below. The `|p: &str|` between bars is its parameter.
    let part = |p: &str| p.len() >= 2 && p.chars().all(|c| c.is_ascii_alphabetic());
    // `split_once` cuts at the first dot and gives `None` when there is none.
    match name.split_once('.') {
        Some((prefix, rest)) => part(prefix) && part(rest),
        None => part(name),
    }
}

/// The name in one word, its prefix joined to it (`blqthickness` for `blq.thickness`): the
/// LaTeX command, and what the Typst definitions are called behind their module.
///
/// ```
/// use decker_science::notations::flat_name;
///
/// assert_eq!(flat_name("blq.thickness"), "blqthickness");
/// assert_eq!(flat_name("velocity"), "velocity");
/// ```
pub fn flat_name(name: &str) -> String {
    name.replace('.', "")
}

/// The prefix of a name (`blq` for `blq.thickness`), if it has one.
///
/// ```
/// use decker_science::notations::namespace_of;
///
/// assert_eq!(namespace_of("blq.thickness"), Some("blq"));
/// assert_eq!(namespace_of("velocity"), None);
/// ```
pub fn namespace_of(name: &str) -> Option<&str> {
    name.split_once('.').map(|(prefix, _)| prefix)
}

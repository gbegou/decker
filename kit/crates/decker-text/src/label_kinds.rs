//! What a label says by its first letters: `fig:tank` is that of a figure.
//!
//! decker proposes labels that start this way, and people coming from LaTeX write the same. A reference can be
//! written before the thing it points to, and is then known by these letters alone.

/// How labels start, and what has them.
const KINDS: [(&str, &str); 7] = [
    ("sec", "section"),
    ("fig", "figure"),
    ("tab", "table"),
    ("tbl", "table"),
    ("eq", "equation"),
    ("lst", "listing"),
    ("thm", "theorem"),
];

/// What a name is the label of, by its first letters: "figure" for `fig:tank`. `None` for a name that doesn't say,
/// which may be the key of an entry of the bibliography.
///
/// ```
/// use decker_text::kind_of_label;
///
/// assert_eq!(kind_of_label("sec:tides"), Some("section"));
/// assert_eq!(kind_of_label("knuth1984"), None);
/// assert_eq!(kind_of_label("fig:"), None);
/// ```
pub fn kind_of_label(name: &str) -> Option<&'static str> {
    let (start, rest) = name.split_once(':')?;
    KINDS.iter().find(|(prefix, _)| *prefix == start && !rest.is_empty()).map(|(_, kind)| *kind)
}

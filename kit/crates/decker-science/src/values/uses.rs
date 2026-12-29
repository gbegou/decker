//! Where a formula uses a value: `val.D1`, `num.D1`.

/// A use of a value in a formula.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueUse {
    /// Where it starts in the formula, in bytes.
    pub start: usize,
    /// Where it ends.
    pub end: usize,
    /// The name of the value.
    pub name: String,
    /// Whether the unit is printed too: `val.D1`, not `num.D1`.
    pub has_unit: bool,
}

impl ValueUse {
    /// Whether what stands `before` or `after` it takes only the piece it touches: a fraction, a power, an index,
    /// a root.
    pub(super) fn is_joined(&self, before: &str, after: &str) -> bool {
        before.trim_end().ends_with(['/', '^', '_', '√', '∛', '∜'])
            || after.trim_start().starts_with(['/', '^', '_'])
            || after.starts_with(['!', '\''])
    }
}

/// The uses of values in a formula, in order. What is between quotes is words, and what follows `#` is code.
///
/// ```
/// use decker_science::values::uses;
///
/// let names: Vec<_> = uses("val.D1 / num.L + \"val.x\" + interval.a + val.").into_iter().map(|one| one.name).collect();
/// assert_eq!(names, ["D1", "L"]);
/// ```
pub fn uses(formula: &str) -> Vec<ValueUse> {
    let mut found = Vec::new();
    // Most formulas have none.
    if !formula.contains("val.") && !formula.contains("num.") {
        return found;
    }
    let mut in_words = false;
    let mut before = ' ';
    let mut signs = formula.char_indices().peekable();
    while let Some((start, sign)) = signs.next() {
        if sign == '\\' {
            signs.next();
        } else if sign == '"' {
            in_words = !in_words;
        } else if !in_words && !before.is_alphanumeric() && !matches!(before, '.' | '#') {
            if let Some(used) = use_at(formula, start) {
                while signs.next_if(|(at, _)| *at < used.end).is_some() {}
                found.push(used);
                before = 'x';
                continue;
            }
        }
        before = sign;
    }
    found
}

/// The formula with the value `from` named `to`; `None` when it does not use it.
///
/// ```
/// use decker_science::values::rename_value_in_formula;
///
/// assert_eq!(rename_value_in_formula("val.D1 / num.D1 + D1", "D1", "D").as_deref(), Some("val.D / num.D + D1"));
/// assert_eq!(rename_value_in_formula("val.D12", "D1", "D"), None);
/// ```
pub fn rename_value_in_formula(formula: &str, from: &str, to: &str) -> Option<String> {
    let found: Vec<ValueUse> = uses(formula).into_iter().filter(|used| used.name == from).collect();
    let mut renamed = formula.to_string();
    // From the last to the first, so that what is replaced moves none of the others.
    for used in found.iter().rev() {
        renamed.replace_range(used.end - from.len()..used.end, to);
    }
    (!found.is_empty()).then_some(renamed)
}

/// The use that starts at a place of a formula.
fn use_at(formula: &str, start: usize) -> Option<ValueUse> {
    let rest = &formula[start..];
    let has_unit = rest.starts_with("val.");
    let name = rest.strip_prefix(if has_unit { "val." } else { "num." })?;
    let length = name.find(|sign: char| !sign.is_alphanumeric()).unwrap_or(name.len());
    let name = &name[..length];
    super::valid_name(name).then(|| {
        let end = start + "val.".len() + length;
        ValueUse { start, end, name: name.to_string(), has_unit }
    })
}

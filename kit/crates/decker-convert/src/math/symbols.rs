//! Typst's symbols by name (`alpha`, `arrow.r.long`), shared by the conversions of
//! formulas.
//!
//! The table is Typst's own, from the crate `codex`, so a formula means here what it
//! means when Typst typesets it.

/// The character of a symbol of Typst (`alpha.alt`, `arrow.r.long`, `sym.alpha`), its
/// modifiers in any order; `None` if Typst has no such symbol.
///
/// As in Typst, the variant chosen is the one with all the modifiers asked and the
/// fewest others: `arrow` alone is `→`. The variation selector some symbols end with
/// (which asks for a text or an emoji style) is left out, since a formula has its own
/// font. (`&'static str` is text that lives as long as the program, here in codex's
/// table, so the result does not borrow `name`.)
pub(crate) fn resolve(name: &str) -> Option<&'static str> {
    let name = name.strip_prefix("sym.").unwrap_or(name);
    let (base, modifiers) = name.split_once('.').unwrap_or((name, ""));
    // `let … else` names what the pattern matches, or leaves the function when it does
    // not: here when the name is a module of symbols rather than a symbol.
    let codex::Def::Symbol(symbol) = codex::SYM.get(base)?.def else { return None };
    // A name with an empty modifier (`arrow..r`) is taken without modifiers, as before.
    let modifiers = if modifiers.is_empty() || modifiers.split('.').any(str::is_empty) {
        codex::ModifierSet::default()
    } else {
        codex::ModifierSet::from_raw_dotted(modifiers)
    };
    symbol.get(modifiers).map(|(value, _)| value.trim_end_matches(['\u{fe0e}', '\u{fe0f}']))
}

/// The character of a formula that is one symbol and nothing else, by its name (`alpha`) or by the signs
/// Typst has for it (`<=`); `None` for any other formula, letters and digits among them.
pub(crate) fn sign(formula: &str) -> Option<&'static str> {
    /// The signs typed with the keys of a keyboard.
    const TYPED: [(&str, &str); 9] = [
        ("-", "−"),
        ("<=", "≤"),
        (">=", "≥"),
        ("!=", "≠"),
        ("->", "→"),
        ("<-", "←"),
        ("=>", "⇒"),
        ("'", "′"),
        ("''", "″"),
    ];
    let formula = formula.trim();
    let typed = TYPED.iter().find(|(typed, _)| *typed == formula).map(|(_, sign)| *sign);
    typed.or_else(|| resolve(formula).filter(|sign| !sign.is_ascii()))
}

#[cfg(test)]
mod tests {
    use super::resolve;

    #[test]
    fn symbols_are_found_with_their_modifiers_in_any_order() {
        assert_eq!(resolve("arrow.r.long"), Some("⟶"));
        assert_eq!(resolve("arrow.long.r"), Some("⟶"));
        assert_eq!(resolve("arrow"), Some("→"));
        assert_eq!(resolve("sym.alpha"), Some("α"));
        assert_eq!(resolve("velocity"), None);
    }
}

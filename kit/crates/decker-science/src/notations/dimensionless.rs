//! The numbers without dimension named by two letters: Re, Pr, Ma, Nu.
//!
//! For Typst, `Re` is the sign of the real part (ℜ), `Nu` a Greek letter, and `Ma` and `Pr` are nothing. Who names a
//! notation `Re` and types `Re` for its symbol wants the two letters upright.

use super::model::Translated;

/// Their names.
const NAMES: [&str; 4] = ["Re", "Pr", "Ma", "Nu"];

/// The symbol of the notation `name`, with the two letters upright where only they were typed.
///
/// ```
/// use decker_science::NotationSet;
///
/// let set = NotationSet::from_toml("[notations.Re]\nsymbol = 'Re'\n[notations.real]\nsymbol = 'Re'\n")?;
/// let typst = |rank: usize| set.notations[rank].symbol.0[0].1.typst.as_str();
/// assert_eq!((typst(0), typst(1)), ("\"Re\"", "Re"));
/// # Ok::<(), decker_science::NotationError>(())
/// ```
pub(super) fn upright(name: &str, mut symbol: Translated) -> Translated {
    if !NAMES.contains(&name) {
        return symbol;
    }
    for (_, one) in symbol.0.iter_mut().filter(|(_, one)| one.typst.trim() == name) {
        one.typst = format!("\"{name}\"");
        // One made from the Typst symbol is that of the real part.
        if !one.latex.contains(&format!("{{{name}}}")) {
            one.latex = format!("\\mathrm{{{name}}}");
        }
    }
    symbol
}

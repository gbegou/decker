//! BibTeX text made readable: braces and accent commands turned into plain characters.
//!
//! This is for showing a title or a name in a list. The file keeps the text as written.

use unicode_normalization::UnicodeNormalization;

/// The accent commands, with the mark each puts on the letter that follows, as Unicode writes a mark
/// after its letter: `\v` is the caron, so `\v{r}` is `r` and U+030C, which compose to "ř".
const ACCENTS: [(&str, char); 15] = [
    ("\"", '\u{308}'),
    ("'", '\u{301}'),
    ("`", '\u{300}'),
    ("^", '\u{302}'),
    ("~", '\u{303}'),
    ("=", '\u{304}'),
    (".", '\u{307}'),
    ("u", '\u{306}'),
    ("v", '\u{30c}'),
    ("H", '\u{30b}'),
    ("c", '\u{327}'),
    ("k", '\u{328}'),
    ("d", '\u{323}'),
    ("b", '\u{331}'),
    ("r", '\u{30a}'),
];

/// The commands that are a letter by themselves: `\ss` is "ß".
pub(super) const LETTERS: [(&str, &str); 23] = [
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
    ("dh", "ð"),
    ("DH", "Ð"),
    ("dj", "đ"),
    ("DJ", "Đ"),
    ("th", "þ"),
    ("TH", "Þ"),
    ("textendash", "–"),
    ("textemdash", "—"),
    ("textquoteleft", "‘"),
    ("textquoteright", "’"),
];

/// The Greek letters, and the signs titles hold most: `$\alpha$` in a title is "α" in a list.
const SYMBOLS: [(&str, &str); 59] = [
    ("alpha", "α"),
    ("beta", "β"),
    ("gamma", "γ"),
    ("delta", "δ"),
    ("epsilon", "ϵ"),
    ("varepsilon", "ε"),
    ("zeta", "ζ"),
    ("eta", "η"),
    ("theta", "θ"),
    ("iota", "ι"),
    ("kappa", "κ"),
    ("lambda", "λ"),
    ("mu", "μ"),
    ("nu", "ν"),
    ("xi", "ξ"),
    ("pi", "π"),
    ("rho", "ρ"),
    ("sigma", "σ"),
    ("tau", "τ"),
    ("phi", "ϕ"),
    ("varphi", "φ"),
    ("chi", "χ"),
    ("psi", "ψ"),
    ("omega", "ω"),
    ("Gamma", "Γ"),
    ("Delta", "Δ"),
    ("Theta", "Θ"),
    ("Lambda", "Λ"),
    ("Xi", "Ξ"),
    ("Pi", "Π"),
    ("Sigma", "Σ"),
    ("Phi", "Φ"),
    ("Psi", "Ψ"),
    ("Omega", "Ω"),
    ("times", "×"),
    ("pm", "±"),
    ("approx", "≈"),
    ("sim", "∼"),
    ("leq", "≤"),
    ("geq", "≥"),
    ("infty", "∞"),
    ("rightarrow", "→"),
    ("to", "→"),
    ("vartheta", "ϑ"),
    ("Upsilon", "Υ"),
    ("upsilon", "υ"),
    ("cdot", "⋅"),
    ("nabla", "∇"),
    ("partial", "∂"),
    ("simeq", "≃"),
    ("le", "≤"),
    ("ge", "≥"),
    ("ll", "≪"),
    ("gg", "≫"),
    ("propto", "∝"),
    ("odot", "⊙"),
    ("ell", "ℓ"),
    ("hbar", "ℏ"),
    ("prime", "′"),
];

/// The sign a command stands for, in a title or in a formula of one.
pub(super) fn sign(name: &str) -> Option<&'static str> {
    SYMBOLS.iter().find(|(own, _)| *own == name).map(|(_, sign)| *sign)
}

/// The commands that are a name: `\TeX` is "TeX".
pub(super) const NAMES: [(&str, &str); 4] =
    [("TeX", "TeX"), ("LaTeX", "LaTeX"), ("LaTeXe", "LaTeX2ε"), ("BibTeX", "BibTeX")];

/// The letter an accent command gives on the letter at `at`, which may stand after spaces and in
/// braces (`\v{r}`, `\'\i`, `\c c`), and the place after it. `None` when no letter stands there.
pub(super) fn accented(accent: &str, chars: &[char], at: usize) -> Option<(String, usize)> {
    let (_, mark) = ACCENTS.iter().find(|(name, _)| *name == accent)?;
    let mut at = at;
    while chars.get(at) == Some(&' ') {
        at += 1;
    }
    let braced = chars.get(at) == Some(&'{');
    at += usize::from(braced);
    // `\'{\i}` is an accent on an i without its dot: the plain i, to which the mark is added.
    at += usize::from(chars.get(at) == Some(&'\\') && matches!(chars.get(at + 1), Some('i' | 'j')));
    let letter = chars.get(at).filter(|letter| letter.is_alphabetic())?;
    at += 1;
    at += usize::from(braced && chars.get(at) == Some(&'}'));
    // `nfc` puts a letter and its mark together in one character, when there is one.
    Some(([*letter, *mark].into_iter().nfc().collect(), at))
}

/// The text without its braces, with the accents, letters and signs of LaTeX (`{\"o}`, `\ss`,
/// `$\alpha$`) as the characters they stand for. A command it does not know is dropped and its
/// argument kept.
///
/// ```
/// use decker_science::bib::plain;
///
/// assert_eq!(plain("Schr{\\\"o}dinger and {M}ax {Planck}"), "Schrödinger and Max Planck");
/// assert_eq!(plain("Dvo\\v{r}\\'ak"), "Dvořák");
/// assert_eq!(plain("Decay of $\\alpha$"), "Decay of α");
/// ```
pub fn plain(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        at += 1;
        if c == '\\' {
            at = command(&chars, at, &mut out);
            continue;
        }
        match c {
            '{' | '}' => {}
            // The delimiters of a formula; `\$`, a price, comes by the way of the commands.
            '$' => {}
            // A space that does not break is a space in a list.
            '~' => out.push(' '),
            // `--` is an en dash, `---` an em dash.
            '-' if out.ends_with('–') && chars.get(at.wrapping_sub(2)) == Some(&'-') => {
                out.pop();
                out.push('—');
            }
            '-' if chars.get(at) == Some(&'-') => {
                out.push('–');
                at += 1;
            }
            other => out.push(other),
        }
    }
    out
}

/// Writes what the command after a backslash stands for; `at` is the place after the backslash.
/// Gives the place after the command.
fn command(chars: &[char], at: usize, out: &mut String) -> usize {
    let Some(&next) = chars.get(at) else { return at };
    if !next.is_ascii_alphabetic() {
        return match accented(&next.to_string(), chars, at + 1) {
            Some((letter, end)) => {
                out.push_str(&letter);
                end
            }
            // Not an accent: `\&` is `&`, `\%` is `%`.
            None => {
                out.push(next);
                at + 1
            }
        };
    }
    let end = chars[at..].iter().position(|ch| !ch.is_ascii_alphabetic()).map_or(chars.len(), |n| at + n);
    let word: String = chars[at..end].iter().collect();
    if let Some((letter, end)) = accented(&word, chars, end) {
        out.push_str(&letter);
        return end;
    }
    if let Some((_, letter)) = LETTERS.iter().chain(&NAMES).chain(&SYMBOLS).find(|(name, _)| *name == word) {
        out.push_str(letter);
    }
    // A space after a command only ends it.
    end + usize::from(chars.get(end) == Some(&' '))
}

#[cfg(test)]
mod tests {
    use super::plain;

    #[test]
    fn accents_and_braces_become_plain_characters() {
        assert_eq!(plain("{\\\"o}"), "ö");
        assert_eq!(plain("\\'{e}cole {\\c c}a"), "école ça");
        assert_eq!(plain("Fran\\c{c}ois \\& {S}on"), "François & Son");
        assert_eq!(plain("Dvo{\\v{r}}{\\'a}k, {\\'\\i}, \\'{\\i}, \\H{o} \\k a \\r{u}"), "Dvořák, í, í, ő ą ů");
        assert_eq!(plain("$\\alpha$ and H\\textsubscript{2}O for 5\\$"), "α and H2O for 5$");
        assert_eq!(plain("\\emph{Deep} water"), "Deep water");
        assert_eq!(plain("The {\\TeX}book and {\\LaTeX}"), "The TeXbook and LaTeX");
        assert_eq!(plain("Tides--waves~I---on well-known seas"), "Tides–waves I—on well-known seas");
    }
}

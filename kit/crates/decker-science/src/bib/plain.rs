//! BibTeX text made readable: braces and accent commands turned into plain characters.
//!
//! This is for showing a title or a name in a list. The file keeps the text as written.

/// The letters an accent command can sit on, with what they become: `("\"", 'o', 'ö')`.
const ACCENTED: [(char, &str, &str); 6] = [
    ('"', "aeiouyAEIOU", "äëïöüÿÄËÏÖÜ"),
    ('\'', "aeiouyAEIOUcnsz", "áéíóúýÁÉÍÓÚćńśź"),
    ('`', "aeiouAEIOU", "àèìòùÀÈÌÒÙ"),
    ('^', "aeiouAEIOU", "âêîôûÂÊÎÔÛ"),
    ('~', "anoANO", "ãñõÃÑÕ"),
    ('c', "cCsS", "çÇşŞ"),
];

/// The commands that are a letter by themselves: `\ss` is "ß".
const LETTERS: [(&str, &str); 9] =
    [("ss", "ß"), ("o", "ø"), ("O", "Ø"), ("ae", "æ"), ("AE", "Æ"), ("aa", "å"), ("AA", "Å"), ("l", "ł"), ("L", "Ł")];

/// The commands that are a name: `\TeX` is "TeX".
const NAMES: [(&str, &str); 4] = [("TeX", "TeX"), ("LaTeX", "LaTeX"), ("LaTeXe", "LaTeX2ε"), ("BibTeX", "BibTeX")];

/// The letter an accent gives on a base letter, if the table knows it.
fn accented(accent: char, letter: char) -> Option<char> {
    let (_, bases, results) = ACCENTED.iter().find(|(mark, _, _)| *mark == accent)?;
    let at = bases.chars().position(|base| base == letter)?;
    results.chars().nth(at)
}

/// The text without its braces, with the accents and letters of LaTeX (`{\"o}`, `\ss`)
/// as the characters they stand for. A command it does not know is dropped and its
/// argument kept.
///
/// ```
/// use decker_science::bib::plain;
///
/// assert_eq!(plain("Schr{\\\"o}dinger and {M}ax {Planck}"), "Schrödinger and Max Planck");
/// assert_eq!(plain("Stra\\ss e"), "Straße");
/// ```
pub fn plain(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        at += 1;
        if c != '\\' {
            match c {
                '{' | '}' => {}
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
            continue;
        }
        // A backslash: an accent and its letter (`\"o`, `\"{o}`), or a command word.
        let Some(&next) = chars.get(at) else { break };
        if !next.is_ascii_alphabetic() {
            at += 1;
            let braced = chars.get(at) == Some(&'{');
            let letter_at = at + usize::from(braced);
            match chars.get(letter_at).and_then(|letter| accented(next, *letter)) {
                Some(found) => {
                    out.push(found);
                    at = letter_at + 1;
                }
                // Not an accent: `\&` is `&`, `\%` is `%`.
                None => out.push(next),
            }
            continue;
        }
        let end = chars[at..].iter().position(|ch| !ch.is_ascii_alphabetic()).map_or(chars.len(), |n| at + n);
        let word: String = chars[at..end].iter().collect();
        at = end;
        if let Some((_, letter)) = LETTERS.iter().chain(&NAMES).find(|(name, _)| *name == word) {
            out.push_str(letter);
        } else if word == "c" {
            // `\c c` and `\c{c}`: a cedilla on the letter after the space or the brace.
            let letter_at = at + 1;
            if let Some(found) = chars.get(letter_at).and_then(|letter| accented('c', *letter)) {
                out.push(found);
                at = letter_at + 1;
                if chars.get(at) == Some(&'}') && chars.get(letter_at - 1) == Some(&'{') {
                    at += 1;
                }
            }
        }
        // A space after a command only ends it.
        if chars.get(at) == Some(&' ') && !word.is_empty() {
            at += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::plain;

    #[test]
    fn accents_and_braces_become_plain_characters() {
        assert_eq!(plain("{\\\"o}"), "ö");
        assert_eq!(plain("\\'{e}cole {\\c c}a"), "école ça");
        assert_eq!(plain("Fran\\c{c}ois \\& {S}on"), "François & Son");
        assert_eq!(plain("\\emph{Deep} water"), "Deep water");
        assert_eq!(plain("The {\\TeX}book and {\\LaTeX}"), "The TeXbook and LaTeX");
        assert_eq!(plain("Tides--waves~I---on well-known seas"), "Tides–waves I—on well-known seas");
    }
}

//! The characters LaTeX writes as commands or as several characters.

/// The character of a command that prints one (`\%`, `\ss`, `\ldots`); `None` for a
/// command that is not one of these.
pub(super) fn symbol(name: &str) -> Option<&'static str> {
    let character = match name {
        "%" => "%",
        "&" => "&",
        "_" => "_",
        "#" => "#",
        "$" => "$",
        "{" => "{",
        "}" => "}",
        " " | "space" => " ",
        "," | "thinspace" | ";" | ":" => "\u{202f}",
        "!" | "/" | "-" | "noindent" | "indent" | "par" => "",
        "quad" | "qquad" | "enspace" => " ",
        "ldots" | "dots" | "textellipsis" => "…",
        "textbackslash" => "\\",
        "textasciitilde" => "~",
        "textasciicircum" => "^",
        "textbar" => "|",
        "textless" => "<",
        "textgreater" => ">",
        "textendash" => "–",
        "textemdash" => "—",
        "textquoteleft" => "‘",
        "textquoteright" => "’",
        "textquotedblleft" => "“",
        "textquotedblright" => "”",
        "textdegree" | "degree" => "°",
        "textregistered" => "®",
        "texttrademark" => "™",
        "copyright" | "textcopyright" => "©",
        "pounds" | "textsterling" => "£",
        "euro" | "texteuro" => "€",
        "S" => "§",
        "P" => "¶",
        "dag" | "textdagger" => "†",
        "ddag" | "textdaggerdbl" => "‡",
        "ss" => "ß",
        "ae" => "æ",
        "AE" => "Æ",
        "oe" => "œ",
        "OE" => "Œ",
        "o" => "ø",
        "O" => "Ø",
        "aa" => "å",
        "AA" => "Å",
        "l" => "ł",
        "L" => "Ł",
        "i" => "ı",
        "j" => "ȷ",
        "LaTeX" => "LaTeX",
        "TeX" => "TeX",
        "today" => "",
        "arcsec" => "″",
        "arcmin" => "′",
        "textmu" => "µ",
        "textperthousand" => "‰",
        name => return journal(name),
    };
    Some(character)
}

/// The abbreviation of a journal of astronomy that the classes of the American
/// Astronomical Society and of the MNRAS write as a command (`\apj`), for the lists of
/// entries; `None` for another command.
fn journal(name: &str) -> Option<&'static str> {
    let abbreviation = match name {
        "aj" => "AJ",
        "apj" => "ApJ",
        "apjl" => "ApJL",
        "apjs" => "ApJS",
        "aap" | "astap" => "A&A",
        "aaps" => "A&AS",
        "aapr" => "A&A Rev.",
        "araa" => "ARA&A",
        "mnras" => "MNRAS",
        "pasp" => "PASP",
        "pasa" => "PASA",
        "pasj" => "PASJ",
        "nat" => "Nature",
        "prd" => "Phys. Rev. D",
        "prl" => "Phys. Rev. Lett.",
        "jcap" => "JCAP",
        "icarus" => "Icarus",
        "ssr" => "Space Sci. Rev.",
        "apss" => "Ap&SS",
        _ => return None,
    };
    Some(abbreviation)
}

/// The combining mark of an accent command (`\'`, `\"`, `\c`): the Unicode character
/// that, put after a letter, draws the accent on it. `None` for another command.
pub(super) fn accent(name: &str) -> Option<char> {
    let mark = match name {
        "'" => '\u{301}',
        "`" => '\u{300}',
        "^" => '\u{302}',
        "\"" => '\u{308}',
        "~" => '\u{303}',
        "=" => '\u{304}',
        "." => '\u{307}',
        "u" => '\u{306}',
        "v" => '\u{30c}',
        "H" => '\u{30b}',
        "c" => '\u{327}',
        "k" => '\u{328}',
        "r" => '\u{30a}',
        "d" => '\u{323}',
        "b" => '\u{331}',
        _ => return None,
    };
    Some(mark)
}

/// A letter with an accent, as one character when Unicode has one (`é`), and as the
/// letter followed by the combining mark otherwise.
pub(super) fn accented(letter: char, mark: char) -> String {
    // For each accent, the letters that have a character of their own with it, and
    // those characters in the same order.
    let (plain, composed) = match mark {
        '\u{301}' => ("aeiouyAEIOUYcnszCNSZ", "áéíóúýÁÉÍÓÚÝćńśźĆŃŚŹ"),
        '\u{300}' => ("aeiouAEIOU", "àèìòùÀÈÌÒÙ"),
        '\u{302}' => ("aeiouAEIOU", "âêîôûÂÊÎÔÛ"),
        '\u{308}' => ("aeiouyAEIOU", "äëïöüÿÄËÏÖÜ"),
        '\u{303}' => ("anoANO", "ãñõÃÑÕ"),
        '\u{327}' => ("cCsS", "çÇşŞ"),
        '\u{30c}' => ("cdenrstzCDENRSTZ", "čďěňřšťžČĎĚŇŘŠŤŽ"),
        '\u{30a}' => ("aAu", "åÅů"),
        _ => ("", ""),
    };
    // `zip` walks the two lists together.
    match plain.chars().zip(composed.chars()).find(|(from, _)| *from == letter) {
        Some((_, composed)) => composed.to_string(),
        None => format!("{letter}{mark}"),
    }
}

/// A text with what TeX joins into one character written as that character: `---` is
/// a long dash, ` `` ` and `''` are quotation marks.
pub(super) fn ligatures(text: &str) -> String {
    text.replace("---", "—").replace("--", "–").replace("``", "“").replace("''", "”").replace('`', "‘")
}

/// The character `\ding{number}` of `pifont` prints, `✓` for 51: the numbers are the places
/// of the font Zapf Dingbats, which Unicode follows but for the signs it had already. A
/// number without a sign is given back as it is.
pub(super) fn dingbat(number: &str) -> String {
    let code = number.parse::<u32>().unwrap_or_default();
    let point = match code {
        37 => 0x260E,
        42 => 0x261B,
        43 => 0x261E,
        72 => 0x2605,
        108 => 0x25CF,
        110 => 0x25A0,
        115 => 0x25B2,
        116 => 0x25BC,
        117 => 0x25C6,
        119 => 0x25D7,
        168 => 0x2663,
        169 => 0x2666,
        170 => 0x2665,
        171 => 0x2660,
        172..=181 => 0x2460 + (code - 172),
        213 => 0x2192,
        214 => 0x2194,
        215 => 0x2195,
        33..=126 => 0x2700 + (code - 32),
        161..=254 => 0x2761 + (code - 161),
        _ => 0,
    };
    char::from_u32(point).filter(|_| point > 0).map_or_else(|| number.to_string(), String::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_accent_gives_the_character_of_the_keyboard_when_there_is_one() {
        assert_eq!(accented('e', '\u{301}'), "é");
        assert_eq!(accented('U', '\u{308}'), "Ü");
        assert_eq!(accented('c', '\u{327}'), "ç");
        assert_eq!(accented('Y', '\u{301}'), "Ý");
        // No single character for this one: the mark follows the letter.
        assert_eq!(accented('x', '\u{301}'), "x\u{301}");
    }

    #[test]
    fn dashes_and_quotes_are_joined() {
        assert_eq!(ligatures("pp. 3--4 --- ``so''"), "pp. 3–4 — “so”");
    }
}

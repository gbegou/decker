//! Letters, and the LaTeX that has them.
//!
//! pdfLaTeX, which journals ask for, has fonts for the languages of Europe written with Latin letters. A
//! character it does not know stops it. So a text goes through three sieves:
//!
//! 1. a sign that LaTeX has a command for is written as that command: `≤` is `\ensuremath{\leq}`,
//!    `H₂O` is `H\textsubscript{2}O` ([`known`]);
//! 2. what pdfLaTeX knows stays as it is ([`in_pdflatex`]);
//! 3. for the rest (Japanese, Arabic, Cyrillic, emoji) the file is written for LuaLaTeX, which uses the
//!    fonts of the computer ([`Engine::Lua`], [`FALLBACK`]), and the export says so.

use std::collections::BTreeSet;

use unicode_normalization::UnicodeNormalization;

/// The program the file is written for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    /// pdfLaTeX, whenever its fonts have every character of the document.
    Pdf,
    /// LuaLaTeX, for the others.
    Lua,
}

/// What pdfLaTeX knows besides ASCII with the encodings the preamble loads (`T1`, and the text
/// symbols), as first and last characters of ranges, in order. From the files `t1enc.dfu`, `ts1enc.dfu` and
/// `ot1enc.dfu` of LaTeX, 2023.
const RANGES: [(char, char); 57] = [
    ('\u{a0}', 'ĥ'),
    ('Ĩ', 'ķ'),
    ('Ĺ', 'ľ'),
    ('Ł', 'ň'),
    ('Ŋ', 'ť'),
    ('Ũ', 'ž'),
    ('ƒ', 'ƒ'),
    ('Ǎ', 'ǔ'),
    ('Ǣ', 'ǣ'),
    ('Ǧ', 'ǫ'),
    ('ǰ', 'ǰ'),
    ('Ǵ', 'ǵ'),
    ('Ș', 'ț'),
    ('Ȳ', 'ȳ'),
    ('ȷ', 'ȷ'),
    ('ˇ', 'ˇ'),
    ('˘', '˙'),
    ('˛', '˛'),
    ('˝', '˝'),
    ('฿', '฿'),
    ('Ḃ', 'ḃ'),
    ('ḍ', 'ḍ'),
    ('Ḟ', 'ḡ'),
    ('ḥ', 'ḥ'),
    ('Ḱ', 'ḱ'),
    ('ḷ', 'ḷ'),
    ('ṃ', 'ṃ'),
    ('ṅ', 'ṅ'),
    ('ṇ', 'ṇ'),
    ('ṛ', 'ṛ'),
    ('ṣ', 'ṣ'),
    ('ṭ', 'ṭ'),
    ('Ẏ', 'ẑ'),
    ('ẞ', 'ẞ'),
    ('Ỳ', 'ỳ'),
    ('\u{200c}', '\u{200c}'),
    ('\u{2010}', '‖'),
    ('‘', '‚'),
    ('“', '„'),
    ('†', '•'),
    ('…', '…'),
    ('‰', '‱'),
    ('‹', '※'),
    ('‽', '‽'),
    ('⁄', '⁄'),
    ('₡', '₡'),
    ('₤', '₤'),
    ('₦', '₦'),
    ('₩', '₩'),
    ('₫', '€'),
    ('₱', '₱'),
    ('℃', '℃'),
    ('№', '℗'),
    ('℠', '℠'),
    ('™', '™'),
    ('←', '↓'),
    ('ﬀ', 'ﬆ'),
];

/// Whether pdfLaTeX prints a character with the preamble decker writes.
pub(super) fn in_pdflatex(character: char) -> bool {
    character.is_ascii() || RANGES.iter().any(|(first, last)| (*first..=*last).contains(&character))
}

/// The characters of a LaTeX source that pdfLaTeX has no font for. What stands in a listing is not
/// looked at: `code` (`floats.rs`) answers for it.
pub(super) fn beyond_pdflatex(tex: &str) -> BTreeSet<char> {
    let mut out = BTreeSet::new();
    for (rank, piece) in tex.split("\\begin{lstlisting}").enumerate() {
        // After each `\begin`, the listing itself up to its `\end`, then the text again.
        let text = if rank == 0 { piece } else { piece.split_once("\\end{lstlisting}").map_or("", |(_, rest)| rest) };
        out.extend(text.chars().filter(|character| !in_pdflatex(*character)));
    }
    out
}

/// Characters written alone: digits above and below the line, and spaces of other widths.
const ALONE: [(char, &str); 16] = [
    ('\u{2002}', r"\enspace{}"),
    ('\u{2003}', r"\quad{}"),
    ('\u{2009}', r"\,"),
    ('\u{202f}', r"\,"),
    ('\u{200b}', ""),
    ('\u{2060}', ""),
    ('\u{feff}', ""),
    ('−', r"\ensuremath{-}"),
    ('⁺', r"\textsuperscript{+}"),
    ('⁻', r"\textsuperscript{\textendash}"),
    ('ⁿ', r"\textsuperscript{n}"),
    ('₊', r"\textsubscript{+}"),
    ('₋', r"\textsubscript{\textendash}"),
    ('′', r"\ensuremath{'}"),
    ('″', r"\ensuremath{''}"),
    // The Greek mu, typed for the sign micro, which text fonts have.
    ('μ', "µ"),
];

/// Whether a character is a Greek letter.
fn is_greek(character: char) -> bool {
    matches!(character, '\u{370}'..='\u{3ff}' | '\u{1f00}'..='\u{1fff}')
}

/// The LaTeX of a character pdfLaTeX has no letter for but LaTeX has a command for; `None` for the others,
/// which stay as they are.
fn command(character: char) -> Option<String> {
    if let Some((_, written)) = ALONE.iter().find(|(alone, _)| *alone == character) {
        return Some((*written).to_string());
    }
    let digit = |zero: char| u32::from(character).checked_sub(u32::from(zero)).filter(|digit| *digit < 10);
    if let Some(digit) = digit('₀') {
        return Some(format!("\\textsubscript{{{digit}}}"));
    }
    // ¹, ² and ³ are older characters, which pdfLaTeX knows.
    if let Some(digit) = digit('⁰') {
        return Some(format!("\\textsuperscript{{{digit}}}"));
    }
    if character.is_alphabetic() && !is_greek(character) {
        return None;
    }
    // The converter of formulas knows the command of each sign of mathematics.
    let done = crate::math::latex::convert(&character.to_string(), &|_| None).ok()?;
    let usual = done.packages.iter().all(|package| matches!(*package, "amsmath" | "amssymb" | "bm"));
    (usual && done.latex.is_ascii()).then(|| format!("\\ensuremath{{{}}}", done.latex))
}

/// A text with the signs LaTeX has a command for written as that command. A Greek letter alone is a
/// sign (`α`); in a word it is a letter, for a font that has it. `written` puts what comes out in place (in
/// braces, in a bibliography).
pub(super) fn known(text: &str, written: impl Fn(String) -> String) -> String {
    if text.is_ascii() {
        return text.to_string();
    }
    // `nfc` puts an accent typed after its letter in one character with it.
    let characters: Vec<char> = text.nfc().collect();
    let mut out = String::with_capacity(text.len());
    for (at, character) in characters.iter().enumerate() {
        let greek = |at: Option<usize>| at.and_then(|at| characters.get(at)).is_some_and(|other| is_greek(*other));
        let in_word = is_greek(*character) && (greek(at.checked_sub(1)) || greek(Some(at + 1)));
        match command(*character).filter(|_| !in_word && (!in_pdflatex(*character))) {
            Some(command) => out.push_str(&written(command)),
            None => out.push(*character),
        }
    }
    out
}

/// The option `literate` for a listing with characters outside ASCII, which the package `listings` would
/// otherwise print in the wrong place or stop at; empty when there is none. Gives also the characters
/// pdfLaTeX cannot print.
pub(super) fn literate(code: &str, engine: Engine) -> (String, BTreeSet<char>) {
    let mut beyond = BTreeSet::new();
    let mut pairs = String::new();
    for character in code.chars().filter(|character| !character.is_ascii()).collect::<BTreeSet<char>>() {
        let written = match engine {
            Engine::Lua => Some(format!("\\char\"{:X}", u32::from(character))),
            Engine::Pdf => in_code(character),
        };
        match written {
            Some(written) => pairs.push_str(&format!(" {{{character}}}{{{{{written}}}}}1")),
            None => {
                beyond.insert(character);
            }
        }
    }
    let option = if pairs.is_empty() { String::new() } else { format!("literate={}", pairs.trim_start()) };
    (option, beyond)
}

/// The letters and signs without a mark to take off, for a listing: their commands in ASCII.
const IN_CODE: [(char, &str); 24] = [
    ('\u{a0}', r"\ "),
    ('ß', r"\ss"),
    ('æ', r"\ae"),
    ('Æ', r"\AE"),
    ('œ', r"\oe"),
    ('Œ', r"\OE"),
    ('ø', r"\o"),
    ('Ø', r"\O"),
    ('ł', r"\l"),
    ('Ł', r"\L"),
    ('°', r"\textdegree"),
    ('µ', r"\textmu"),
    ('×', r"\texttimes"),
    ('±', r"\textpm"),
    ('–', r"\textendash"),
    ('—', r"\textemdash"),
    ('‘', r"\textquoteleft"),
    ('’', r"\textquoteright"),
    ('“', r"\textquotedblleft"),
    ('”', r"\textquotedblright"),
    ('«', r"\guillemotleft"),
    ('»', r"\guillemotright"),
    ('…', r"\textellipsis"),
    ('€', r"\texteuro"),
];

/// A character of code as commands of ASCII letters for pdfLaTeX: `é` is `\'e`. (The character itself
/// would send `listings` round in circles.) `None` for one it has no font for.
fn in_code(character: char) -> Option<String> {
    if let Some((_, written)) = IN_CODE.iter().find(|(known, _)| *known == character) {
        return Some((*written).to_string());
    }
    let parts: Vec<char> = character.to_string().nfd().collect();
    if let [letter, mark] = parts.as_slice() {
        let accent = match mark {
            '\u{300}' => '`',
            '\u{301}' => '\'',
            '\u{302}' => '^',
            '\u{303}' => '~',
            '\u{304}' => '=',
            '\u{306}' => 'u',
            '\u{307}' => '.',
            '\u{308}' => '"',
            '\u{30a}' => 'r',
            '\u{30b}' => 'H',
            '\u{30c}' => 'v',
            '\u{327}' => 'c',
            '\u{328}' => 'k',
            _ => return None,
        };
        return letter.is_ascii().then(|| format!("\\{accent}{{{letter}}}"));
    }
    command(character)
}

/// The lines of the preamble that make LuaLaTeX look for a character its first font does not have in
/// other fonts. A font that is not on the computer is passed over (`\IfFontExistsTF`), so the list
/// names, for each script, one that comes with TeX Live and those Windows and macOS have. That of Arabic
/// is decker's own, a file beside the source ([`font_files`]).
pub(super) const FALLBACK: &str = r##"\usepackage{fontspec}
% The fonts tried in turn for the characters Latin Modern does not have. Put yours first.
\directlua{deckerfonts = {}}
\newcommand{\fallbackfont}[2][]{\IfFontExistsTF{#2}{\directlua{table.insert(deckerfonts, "#2:mode=harf;#1")}}{}}
\fallbackfont{CMU Serif}
\fallbackfont{Harano Aji Mincho}
\fallbackfont{Yu Mincho}
\fallbackfont{Hiragino Mincho ProN}
\fallbackfont{FandolSong}
\fallbackfont{Noto Serif CJK SC}
\fallbackfont{SimSun}
\fallbackfont{Songti SC}
\fallbackfont{UnBatang}
\fallbackfont{Batang}
\fallbackfont[script=arab;]{NotoNaskhArabic-Regular.ttf}
\fallbackfont[script=arab;]{Amiri}
\fallbackfont[script=arab;]{Arabic Typesetting}
\fallbackfont[script=arab;]{Geeza Pro}
\fallbackfont{DejaVu Sans}
\fallbackfont{Segoe UI Symbol}
\fallbackfont{Noto Color Emoji}
\fallbackfont{Segoe UI Emoji}
\fallbackfont{Apple Color Emoji}
\fallbackfont{Arial Unicode MS}
\directlua{luaotfload.add_fallback("decker", deckerfonts)}
\setmainfont{Latin Modern Roman}[RawFeature={fallback=decker}]
\setsansfont{Latin Modern Sans}[RawFeature={fallback=decker}]
\setmonofont{Latin Modern Mono}[RawFeature={fallback=decker}]
"##;

/// The files of the font of Arabic, which go beside a source with Arabic that is written for LuaLaTeX.
pub(super) fn font_files(engine: Engine, tex: &str) -> Vec<(&'static str, &'static [u8])> {
    let wanted = engine == Engine::Lua && tex.chars().any(decker_typeset::is_arabic);
    let files = decker_typeset::font_files(decker_typeset::ARABIC_FONT).filter(|(name, _)| !name.contains("Bold"));
    files.filter(|_| wanted).collect()
}

/// Whether a character is Chinese or Japanese writing, whose lines break between any two characters.
pub(super) fn breaks_anywhere(character: char) -> bool {
    matches!(character, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{3ffff}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signs_become_commands_and_letters_stay() {
        let text = |text: &str| known(text, |command| command);
        assert_eq!(
            text("CO₂ ≤ 10⁻⁵ α"),
            r"CO\textsubscript{2} \ensuremath{\leq} 10\textsuperscript{\textendash}\textsuperscript{5} \ensuremath{\alpha}"
        );
        assert_eq!(text("Ελλάδα, été, 5 μm, 日本"), "Ελλάδα, été, 5 µm, 日本");
        // An accent typed after its letter.
        assert_eq!(text("e\u{301}"), "é");
    }

    #[test]
    fn the_font_of_arabic_goes_with_a_source_that_has_some() {
        assert!(FALLBACK.contains(decker_typeset::ARABIC_REGULAR));
        let names = |engine, tex| font_files(engine, tex).into_iter().map(|(name, _)| name).collect::<Vec<_>>();
        assert_eq!(names(Engine::Lua, "م"), [decker_typeset::ARABIC_REGULAR, "NotoNaskhArabic-OFL.txt"]);
        assert!(names(Engine::Lua, "日").is_empty() && names(Engine::Pdf, "م").is_empty());
    }

    #[test]
    fn what_pdflatex_has_no_font_for_is_found_outside_the_listings() {
        let tex = "é – “ł” Ж\n\\begin{lstlisting}\n日\n\\end{lstlisting}\nم";
        assert_eq!(beyond_pdflatex(tex), BTreeSet::from(['Ж', 'م']));
        assert!(RANGES.windows(2).all(|pair| pair[0].1 < pair[1].0), "in order");
    }

    #[test]
    fn code_keeps_its_letters() {
        let (option, beyond) = literate("é = 1 # ≤ ×", Engine::Pdf);
        assert_eq!(option, r"literate={×}{{\texttimes}}1 {é}{{\'{e}}}1 {≤}{{\ensuremath{\leq}}}1");
        assert!(beyond.is_empty());
        assert_eq!(literate("日", Engine::Pdf), (String::new(), BTreeSet::from(['日'])));
        assert_eq!(literate("日", Engine::Lua).0, "literate={日}{{\\char\"65E5}}1");
        assert_eq!(literate("plain", Engine::Pdf).0, "");
    }
}

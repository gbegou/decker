//! The fonts of signs of Office (Symbol, Wingdings), whose letters show something else.
//!
//! In a text set in Wingdings, the letter `à` shows an arrow: the file has the code of the sign in the
//! font, not the sign. Read as it is, the text of the slide or the document would have stray letters. This module says
//! which Unicode character each code shows, so that the sign stays when the font is gone.
//!
//! Office writes the code as it is (`0x61`) or in the private area of Unicode (`U+F061`). Where Unicode
//! has the exact arrow or square of the font but few fonts draw it, the usual one is given (`→`).
//!
//! The correspondence is the one of `dingbat-to-unicode` (BSD-2-Clause, see `docs/dev/third-party.md`), which has
//! that of the Unicode Consortium.

/// The signs of a font: seven rows of 32, for the codes from `0x20` to `0xFF`; `U+FFFD` where the font has
/// nothing.
type Shown = [&'static str; 7];

/// The signs of the font Symbol: the Greek letters and the signs of formulas.
const SYMBOL: Shown = [
    " !∀#∃%&∍()*+,−./0123456789:;<=>?",
    "≅ΑΒΧΔΕΦΓΗΙϑΚΛΜΝΟΠΘΡΣΤΥςΩΞΨΖ[∴]⊥_",
    "‾αβχδεφγηιϕκλμνοπθρστυϖωξψζ{|}~�",
    "��������������������������������",
    "€ϒ′≤⁄∞ƒ♣♦♥♠↔←↑→↓°±″≥×∝∂•÷≠≡≈…⏐⎯↵",
    "ℵℑℜ℘⊗⊕∅∩∪⊃⊇⊄⊂⊆∈∉∠∇®©™∏√⋅¬∧∨⇔⇐⇑⇒⇓",
    "◊⟨®©™∑⎛⎜⎝⎡⎢⎣⎧⎨⎩⎪⟩∫⌠⎮⌡⎞⎟⎠⎤⎥⎦⎫⎬⎭�",
];

/// The signs of the font Wingdings: arrows, check marks, bullets, pictures.
const WINGDINGS: Shown = [
    " 🖉✂✁👓🕭🕮🕯🕿✆🖂🖃📪📫📬📭🗀🗁🗎🗏🗐🗄⌛🖮🖰🖲🖳🖴🖫🖬✇✍",
    "🖎✌🖏👍👎☜☞☝☟🖐☺😐☹💣🕱🏳🏱✈☼🌢❄🕆✞🕈✠✡☪☯🕉☸♈♉",
    "♊♋♌♍♎♏♐♑♒♓🙰🙵●❍■□❐❑❒⬧⧫◆❖⬩⌧⮹⌘🏵🏶🙶🙷▯",
    "⓪➀➁➂➃➄➅➆➇➈➉⓿➊➋➌➍➎➏➐➑➒➓🙢🙠🙡🙣🙞🙜🙝🙟∙•",
    "⬝○◯🞈◉◎🔿▪◻🟁🟅★🟋🟏🟓🟑⯐⌖⯎⯏⯑✪✰🕐🕑🕒🕓🕔🕕🕖🕗🕘",
    "🕙🕚🕛⮰⮱⮲⮳⮴⮵⮶⮷🙪🙫🙕🙔🙗🙖🙐🙑🙒🙓⌫⌦⮘⮚⮙⮛⮈⮊⮉⮋←",
    "→↑↓↖↗↙↘⬅➔⬆⬇⬉⬈⬋⬊⇦⇨⇧⇩⬄⇳⬁⬀⬃⬂▭▫✗✓☒☑�",
];

/// The signs of the font Wingdings 2: crosses, check marks, numbers in circles, stars.
const WINGDINGS_2: Shown = [
    " 🖊🖋🖌🖍✄✀🕾🕽🗅🗆🗇🗈🗉🗊🗋🗌🗍📋🗑🗔🖵🖶🖷🖸🖭🖯🖱🖒🖓🖘🖙",
    "🖚🖛👈👉🖜🖝🖞🖟🖠🖡👆👇🖢🖣🖑✗✓☒☑⮽☒⮾⮿🛇⦸🙱🙴🙲🙳‽🙹🙺",
    "🙻🙦🙤🙥🙧🙚🙘🙙🙛⓪①②③④⑤⑥⑦⑧⑨⑩⓿❶❷❸❹❺❻❼❽❾❿�",
    "☉🌕☽☾⸿✝🕇🕜🕝🕞🕟🕠🕡🕢🕣🕤🕥🕦🕧🙨🙩⋅•⦁●○◯🞇🞉⊙⊙🞌",
    "🞍◾■□□🞒🞓🞔▣🞕🞖🞗🞘⬩⬥◇🞚◈🞛🞜🞝🞞⬪⬧◊🞠◖◗⯊⯋⯀⯁",
    "⬟⯂⬣⬢⯃⯄🞡🞢🞣🞤🞥🞦🞧🞨🞩🞪🞫🞬🞭🞮🞯🞰🞱🞲🞳🞴🞵🞶🞷🞸🞹🞺",
    "🞻🞼🞽🞾🞿🟀🟂🟄🟆🟉🟊✶🟌🟎🟐🟒✹🟃🟇✯🟍🟔⯌⯍※⁂������",
];

/// The signs of the font Wingdings 3: arrows and triangles.
const WINGDINGS_3: Shown = [
    " ⭠⭢⭡⭣⭦⭧⭩⭨⭰⭲⭱⭳⭶⭸⭻⭽⭤⭥⭪⭬⭫⭭⭍⮠⮡⮢⮣⮤⮥⮦⮧",
    "⮐⮑⮒⮓⮀⮃⭾⭿⮄⮆⮅⮇⮏⮍⮎⮌⭮⭯⎋⌤⌃⌥␣⍽⇪⮸🢠🢡🢢🢣🢤🢥",
    "🢦🢧🢨🢩🢪🢫←→↑↓↖↗↙↘↔↕▲▼△▽◀▶◁▷◣◢◤◥◂▸▴�",
    "▾⯅⯆⯇⯈⮜⮞⮝⮟🠐🠒🠑🠓🠔🠖🠕🠗🠘🠚🠙🠛🠜🠞🠝🠟🠀🠂🠁🠃🠄🠆🠅",
    "🠇🠈🠊🠉🠋🠠🠢🠤🠦🠨🠪🠬🢜🢝🢞🢟🠮🠰🠲🠴🠶🠸🠺🠹🠻🢘🢚🢙🢛🠼🠾🠽",
    "🠿🡀🡂🡁🡃🡄🡆🡅🡇⮨⮩⮪⮫⮬⮭⮮⮯🡠🡢🡡🡣🡤🡥🡧🡦🡰🡲🡱🡳🡴🡵🡷",
    "🡶🢀🢂🢁🢃🢄🢅🢇🢆🢐🢒🢑🢓🢔🢖🢕🢗���������������",
];

/// The signs of a font, by its name.
fn signs(font: &str) -> Option<&'static Shown> {
    match font.to_ascii_lowercase().as_str() {
        "symbol" => Some(&SYMBOL),
        "wingdings" => Some(&WINGDINGS),
        "wingdings 2" => Some(&WINGDINGS_2),
        "wingdings 3" => Some(&WINGDINGS_3),
        _ => None,
    }
}

/// Whether a font is one of signs: what is written in it shows something else.
pub(crate) fn is_of_signs(font: &str) -> bool {
    signs(font).is_some()
}

/// A code of the private area, as Office writes the letters of a font of signs, without that offset.
fn private(character: char) -> Option<u32> {
    let code = u32::from(character);
    (0xF020..=0xF0FF).contains(&code).then(|| code - 0xF000)
}

/// The character a code shows in a font.
fn sign(signs: &Shown, code: u32) -> Option<char> {
    let at = usize::try_from(code).ok()?.checked_sub(0x20)?;
    signs.get(at / 32)?.chars().nth(at % 32).filter(|found| *found != char::REPLACEMENT_CHARACTER)
}

/// What a text shows in a font of signs; the text itself in any other font.
pub(crate) fn shown(font: &str, text: &str) -> String {
    let Some(signs) = signs(font) else { return text.to_string() };
    text.chars().map(|c| sign(signs, private(c).unwrap_or(u32::from(c))).unwrap_or(c)).collect()
}

/// As [`shown`], for a font that a text has only for its signs (`a:sym` in PowerPoint): only the codes of the
/// private area are signs, the other letters are plain text.
pub(crate) fn private_shown(font: &str, text: &str) -> String {
    let Some(signs) = signs(font) else { return text.to_string() };
    text.chars().map(|c| private(c).and_then(|code| sign(signs, code)).unwrap_or(c)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_has_its_32_signs() {
        for font in ["Symbol", "Wingdings", "Wingdings 2", "Wingdings 3"] {
            for row in signs(font).expect("a font of signs") {
                assert_eq!(row.chars().count(), 32, "{font}: {row}");
            }
        }
    }

    #[test]
    fn letters_become_the_signs_they_show() {
        assert_eq!(shown("Symbol", "a \u{f0ae} b"), "α → β");
        assert_eq!(shown("wingdings", "à\u{f0fc}J"), "→✓☺");
        assert_eq!(shown("Wingdings 2", "P"), "✓");
        assert_eq!(shown("Wingdings 3", "g"), "→");
        // No sign has this code, and no table this font.
        assert_eq!(shown("Symbol", "\u{ff}"), "\u{ff}");
        assert_eq!(shown("Calibri", "a\u{f0fc}"), "a\u{f0fc}");
    }

    #[test]
    fn a_font_only_for_signs_leaves_the_words() {
        assert_eq!(private_shown("Wingdings", "à la carte \u{f0e0}"), "à la carte →");
    }
}

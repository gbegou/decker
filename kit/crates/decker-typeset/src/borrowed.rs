//! Letters none of decker's fonts have: Japanese, Hindi, an emoji.
//!
//! Typst prints such a letter as an empty box. decker comes with fonts for the Latin, Greek and
//! Cyrillic scripts, for Arabic and for formulas: one for each script of the world would weigh more than decker
//! itself, while every system has them. So a font of the computer is **borrowed**, for these letters
//! alone: a letter one of decker's fonts has is never printed with it, and a document without such
//! letters is the same everywhere.
//!
//! The fonts of the computer are looked for only when a letter is missing from the pages, once for
//! each letter ([`Borrowed::look_for`]). What is still a box after that, and what was borrowed (another
//! computer may have another font), is told to the person ([`Engine::letters_apart`]).

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::LazyLock;

use fontdb::{Database, FaceInfo, Style};
use typst::foundations::{Bytes, Regex};
use typst::layout::{Frame, FrameItem};
use typst::text::{Coverage, Font, FontBook, FontInfo, TextItem};

use crate::fonts::CODE_FONT;
use crate::source::quoted;
use crate::{Compiled, Engine};

/// The families tried first, whatever else has the letter: those systems come with, made for reading.
/// Noto is Linux's, then those of Windows and of macOS.
const KNOWN: [&str; 22] = [
    "Amiri",
    "Noto Sans Arabic",
    "Noto Serif Hebrew",
    "Noto Sans Hebrew",
    "Noto Serif Devanagari",
    "Noto Serif Thai",
    "Noto Color Emoji",
    "Segoe UI",
    "Segoe UI Emoji",
    "Segoe UI Symbol",
    "Nirmala UI",
    "Leelawadee UI",
    "Apple Color Emoji",
    "Sakkal Majalla",
    "Geeza Pro",
    "Al Nile",
    "Times New Roman",
    "Arial Hebrew",
    "Kohinoor Devanagari",
    "Thonburi",
    "DejaVu Sans",
    "Arial Unicode MS",
];

/// The families for Japanese. Japanese, Korean and Chinese share characters that each draws in its own
/// way: the letters only one of them has say which it is.
const JAPANESE: [&str; 5] = ["Noto Serif CJK JP", "Noto Sans CJK JP", "Yu Mincho", "Yu Gothic", "Hiragino Mincho ProN"];

/// The families for Korean.
const KOREAN: [&str; 5] = ["Noto Serif CJK KR", "Noto Sans CJK KR", "Batang", "Malgun Gothic", "Apple SD Gothic Neo"];

/// The families for Chinese.
const CHINESE: [&str; 6] =
    ["Noto Serif CJK SC", "Noto Sans CJK SC", "SimSun", "Microsoft YaHei", "Songti SC", "PingFang SC"];

/// The fonts borrowed from the computer so far. They stay for the life of the engine.
#[derive(Default)]
pub(crate) struct Borrowed {
    /// The fonts, each with what is said of it to Typst: that it has only the letters decker's do not.
    fonts: Vec<(Font, FontInfo)>,
    /// The letters looked for, found or not.
    asked: BTreeSet<char>,
    /// The letters only decker's font of code has: no font of the computer does.
    spaced: BTreeSet<char>,
    /// The fonts of the computer; `None` until a letter is missing.
    computer: Option<Database>,
}

impl Borrowed {
    /// The fonts, for the list Typst is given.
    pub(crate) fn fonts(&self) -> &[(Font, FontInfo)] {
        &self.fonts
    }

    /// Looks for fonts of the computer with these letters, those that were not asked yet. `own` are
    /// decker's fonts, and `told` what is said of them. Whether a font was found.
    ///
    /// Of its font of code, whose letters are all as wide, decker does not say that it has Georgian
    /// ([`crate::fonts::told`]): it is for a computer without any other.
    pub(crate) fn look_for(&mut self, letters: &BTreeSet<char>, own: &[Font], told: &FontBook) -> bool {
        let mut wanted: BTreeSet<char> =
            letters.difference(&self.asked).copied().filter(|letter| !is_private(*letter)).collect();
        if wanted.is_empty() {
            return false;
        }
        self.asked.extend(&wanted);
        let computer = self.computer.get_or_insert_with(|| {
            let mut computer = Database::new();
            computer.load_system_fonts();
            log::info!("{} fonts on this computer", computer.len());
            computer
        });
        let mut found = fonts_with(computer, &mut wanted);
        for font in own {
            let has: Vec<char> =
                wanted.iter().copied().filter(|one| font.info().coverage.contains(*one as u32)).collect();
            if !has.is_empty() && !crate::fonts::is_for_formulas(&font.info().family) {
                self.spaced.extend(has);
                found.push(font.clone());
            }
        }
        wanted.retain(|letter| !self.spaced.contains(letter));
        log::info!("{} fonts borrowed; letters no font has: {wanted:?}", found.len());
        let known: HashSet<u32> =
            (0..).map_while(|index| told.info(index)).flat_map(|info| info.coverage.iter()).collect();
        let any = !found.is_empty();
        self.fonts.extend(found.into_iter().map(|font| {
            let mut info = font.info().clone();
            info.coverage = Coverage::from_vec(info.coverage.iter().filter(|letter| !known.contains(letter)).collect());
            (font, info)
        }));
        any
    }
}

/// Whether a character is one for private use: each font draws what it wants there, so that of another
/// font would be another sign.
fn is_private(letter: char) -> bool {
    matches!(letter, '\u{e000}'..='\u{f8ff}' | '\u{f0000}'..)
}

/// The families to try first for these letters, in order.
fn preferred(letters: &BTreeSet<char>) -> impl Iterator<Item = &'static str> {
    let any = |from: char, to: char| letters.range(from..=to).next().is_some();
    let (kana, hangul) = (any('\u{3040}', '\u{30ff}'), any('\u{ac00}', '\u{d7a3}') || any('\u{1100}', '\u{11ff}'));
    let mut asian: Vec<&'static str> = Vec::new();
    if kana {
        asian.extend(JAPANESE);
    }
    if hangul {
        asian.extend(KOREAN);
    }
    asian.extend(CHINESE.into_iter().chain(JAPANESE).chain(KOREAN));
    asian.into_iter().chain(KNOWN)
}

/// Fonts of a list that have these letters, as few as possible; those they have are taken out of
/// `wanted`.
fn fonts_with(fonts: &Database, wanted: &mut BTreeSet<char>) -> Vec<Font> {
    let mut found = Vec::new();
    let mut take = |family: &str, wanted: &mut BTreeSet<char>| {
        let Some(regular) = face(fonts, family, 400) else { return };
        let before = wanted.len();
        wanted.retain(|letter| !regular.info().coverage.contains(*letter as u32));
        if wanted.len() < before {
            // The bold, when it is a font of its own: a title in Japanese is bold too.
            found.extend(face(fonts, family, 700).filter(|bold| bold.info().variant != regular.info().variant));
            found.push(regular);
        }
    };
    for family in preferred(&wanted.clone()) {
        if wanted.is_empty() {
            return found;
        }
        take(family, wanted);
    }
    if wanted.is_empty() {
        return found;
    }
    // Any other font, the one with most of the letters first, and at the end Unifont, which has them all
    // in coarse squares. Each is opened, which takes a while:
    // it is done once for a letter.
    let mut others: BTreeMap<&str, usize> = BTreeMap::new();
    for one in fonts.faces().filter(|one| one.style == Style::Normal && !is_placeholder(one)) {
        let Some((family, _)) = one.families.first() else { continue };
        let has = |info: FontInfo| wanted.iter().filter(|letter| info.coverage.contains(**letter as u32)).count();
        let count = fonts.with_face_data(one.id, FontInfo::new).flatten().map_or(0, has);
        let best = others.entry(family).or_default();
        *best = count.max(*best);
    }
    let mut others: Vec<(&str, usize)> = others.into_iter().filter(|(_, count)| *count > 0).collect();
    others.sort_by_key(|(family, count)| (family.starts_with("Unifont"), std::cmp::Reverse(*count), *family));
    for (family, _) in others {
        take(family, wanted);
    }
    found
}

/// Whether a font has a sign for every letter that only says "no font": it is no answer.
fn is_placeholder(face: &FaceInfo) -> bool {
    ["LastResort", "AdobeBlank"].iter().any(|name| face.post_script_name.contains(name))
}

/// The upright font of a family nearest to a weight.
fn face(fonts: &Database, family: &str, weight: u16) -> Option<Font> {
    let of_family = |one: &&FaceInfo| {
        one.style == Style::Normal && one.families.iter().any(|(name, _)| name.eq_ignore_ascii_case(family))
    };
    let one = fonts.faces().filter(of_family).min_by_key(|one| one.weight.0.abs_diff(weight))?;
    fonts.with_face_data(one.id, |data, index| Font::new(Bytes::new(data.to_vec()), index)).flatten()
}

/// The letters of pages that are not in decker's fonts, nor in those of the document.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LettersApart {
    /// Those no font has: they are printed as empty boxes.
    pub missing: BTreeSet<char>,
    /// The first page with one of them, or of those in [`LettersApart::spaced`], counted from 0.
    pub page: Option<usize>,
    /// Those printed with a font of the computer, by the family of that font.
    pub borrowed: BTreeMap<String, BTreeSet<char>>,
    /// Those printed with decker's font of code, whose letters are all as wide, for want of another.
    pub spaced: BTreeSet<char>,
}

impl Engine {
    /// The letters of the pages that decker has no font for: what the person must know before they
    /// send the file.
    pub fn letters_apart(&self, compiled: &Compiled) -> LettersApart {
        let families: HashSet<String> = self.borrowed().fonts.iter().map(|(_, info)| info.family.clone()).collect();
        let spaced = self.borrowed().spaced.clone();
        let mut found = LettersApart::default();
        each_text(compiled, &mut |page, text| {
            // Asked once for a piece of text: a long document has a million letters.
            let family = families.get(text.font.info().family.as_str());
            for (letter, glyph) in letters(text) {
                if is_box(letter, glyph) {
                    found.missing.insert(letter);
                    found.page.get_or_insert(page);
                } else if let Some(family) = family.filter(|_| !self.has_letter(letter)) {
                    if spaced.contains(&letter) {
                        found.spaced.insert(letter);
                        found.page.get_or_insert(page);
                        continue;
                    }
                    found.borrowed.entry(family.clone()).or_default().insert(letter);
                }
            }
        });
        found
    }
}

/// The font of a text that names none, which `typst` alone starts from too.
const TEXT_FONT: &str = "Libertinus Serif";

impl Engine {
    /// The characters of another script than that of [`TEXT_FONT`], by the family of the font they
    /// are printed with: one of the computer, or one of decker's. Typst alone would look for its own. Marks, and what joins characters in one
    /// sign, are left out: they go with what is before them ([`rules`]).
    pub(crate) fn letters_of_others(&self, compiled: &Compiled) -> BTreeMap<String, BTreeSet<char>> {
        let borrowed: HashSet<String> = self.borrowed().fonts.iter().map(|(_, info)| info.family.clone()).collect();
        let mut found: BTreeMap<String, BTreeSet<char>> = BTreeMap::new();
        each_text(compiled, &mut |_, text| {
            let family = text.font.info().family.as_str();
            let is_borrowed = borrowed.contains(family);
            let signs =
                text.glyphs.iter().filter(|glyph| glyph.id != 0).filter_map(|glyph| text.text.get(glyph.range()));
            let own: BTreeSet<char> = signs
                .flat_map(str::chars)
                .filter(|letter| !letter.is_ascii() && !follows(*letter))
                .filter(|letter| match family {
                    // What it has in code, which names it, and is not said to have.
                    CODE_FONT => !self.family_has(family, *letter),
                    // Its figures and its comma too.
                    crate::ARABIC_FONT => crate::is_arabic(*letter),
                    _ if is_borrowed => !self.has_letter(*letter),
                    _ => {
                        is_of_a_script(*letter)
                            && self.family_has(family, *letter)
                            && !self.family_has(TEXT_FONT, *letter)
                    }
                })
                .collect();
            if !own.is_empty() {
                found.entry(family.to_string()).or_default().extend(own);
            }
        });
        found
    }

    /// The letters of the pages, by the family of the font each is printed with, without those no font
    /// has.
    #[cfg(test)]
    pub(crate) fn families_of(&self, compiled: &Compiled) -> BTreeMap<String, BTreeSet<char>> {
        let mut found: BTreeMap<String, BTreeSet<char>> = BTreeMap::new();
        each_text(compiled, &mut |_, text| {
            let printed = letters(text).filter(|(_, glyph)| *glyph != 0).map(|(letter, _)| letter);
            found.entry(text.font.info().family.clone()).or_default().extend(printed);
        });
        found
    }

    /// Whether a font is one of the computer.
    pub(crate) fn is_borrowed(&self, family: &str) -> bool {
        // Decker's font of code can stand for one of them.
        self.book.select_family(&family.to_lowercase()).next().is_none()
            && self.borrowed().fonts.iter().any(|(_, info)| info.family == family)
    }
}

/// Whether a character is a letter of a language, and not one of those made for formulas.
fn is_of_a_script(letter: char) -> bool {
    letter.is_alphabetic() && !matches!(letter, '\u{2100}'..='\u{214f}' | '\u{1d400}'..='\u{1d7ff}')
}

/// The marks on a letter (an accent, the vowels of Arabic) and what joins two emoji, for a regular
/// expression.
const FOLLOWING: &str = r"[\p{M}\u{200d}]";

/// Whether a character is only a mark on what is before it, or joins it to what follows.
fn follows(letter: char) -> bool {
    /// The expression, made once.
    static MARK: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(&format!("^{FOLLOWING}$")).ok());
    MARK.as_ref().is_some_and(|mark| mark.is_match(letter.encode_utf8(&mut [0; 4])))
}

/// The rules of a source that name the fonts borrowed, each for its letters only.
///
/// A rule for the letters rather than one font more in the lists: it holds in titles, in code and on
/// slides, which each have fonts of their own. Letters that the font of code printed in code, and another
/// elsewhere, are left to it there.
pub(crate) fn rules(borrowed: &BTreeMap<String, BTreeSet<char>>) -> String {
    if borrowed.is_empty() {
        return String::new();
    }
    let mut out = String::from("// Other scripts, each with the font decker printed it with.\n");
    let in_code = borrowed.get(CODE_FONT);
    for (family, letters) in borrowed {
        let elsewhere = |letter: &char| borrowed.iter().any(|(other, has)| other != CODE_FONT && has.contains(letter));
        if family == CODE_FONT && letters.iter().all(elsewhere) {
            continue;
        }
        let but_in_code = family != CODE_FONT && in_code.is_some_and(|code| !code.is_disjoint(letters));
        let letters = quoted(&format!("(?:[{}]{FOLLOWING}*)+", ranges(letters)));
        let family = quoted(family);
        out.push_str(&if but_in_code {
            let code = quoted(&CODE_FONT.to_lowercase());
            let is_code = format!("(text.font,).flatten().first() == {code}");
            format!("#show regex({letters}): it => context if {is_code} {{ it }} else {{ text(font: {family}, it) }}\n")
        } else {
            format!("#show regex({letters}): set text(font: {family})\n")
        });
    }
    out.push('\n');
    out
}

/// Letters as the inside of `[…]` in a regular expression: `あ-ん水`.
fn ranges(letters: &BTreeSet<char>) -> String {
    let mut runs: Vec<(char, char)> = Vec::new();
    for &letter in letters {
        match runs.last_mut() {
            Some((_, last)) if *last as u32 + 1 == letter as u32 => *last = letter,
            _ => runs.push((letter, letter)),
        }
    }
    // What is not a letter could be read as a sign of the expression, or not be seen.
    let one = |c: char| if c.is_alphanumeric() { c.to_string() } else { format!("\\u{{{:x}}}", c as u32) };
    let run = |(first, last): (char, char)| match last as u32 - first as u32 {
        0 => one(first),
        1 => one(first) + &one(last),
        _ => format!("{}-{}", one(first), one(last)),
    };
    runs.into_iter().map(run).collect()
}

/// The letters printed as empty boxes.
pub(crate) fn missing_letters(compiled: &Compiled) -> BTreeSet<char> {
    let mut found = BTreeSet::new();
    each_text(compiled, &mut |_, text| {
        found.extend(letters(text).filter(|(letter, glyph)| is_box(*letter, *glyph)).map(|(letter, _)| letter));
    });
    found
}

/// Whether a letter is printed as a box. Number 0 of a font is its box; a space or a sign that
/// commands has none to show.
fn is_box(letter: char, glyph: u16) -> bool {
    glyph == 0 && !letter.is_whitespace() && !letter.is_control()
}

/// The letters of a piece of text, each with the number of its sign in the font.
fn letters(text: &TextItem) -> impl Iterator<Item = (char, u16)> + '_ {
    text.glyphs.iter().filter_map(|glyph| Some((text.text.get(glyph.range())?.chars().next()?, glyph.id)))
}

/// Gives each piece of text of the pages, with the rank of its page.
fn each_text(compiled: &Compiled, tell: &mut dyn FnMut(usize, &TextItem)) {
    for (rank, page) in compiled.document.pages.iter().enumerate() {
        texts_of(&page.frame, &mut |text| tell(rank, text));
    }
}

/// See [`each_text`].
fn texts_of(frame: &Frame, tell: &mut dyn FnMut(&TextItem)) {
    for (_, item) in frame.items() {
        match item {
            FrameItem::Group(group) => texts_of(&group.frame, tell),
            FrameItem::Text(text) => tell(text),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Files;

    /// A list of fonts as a computer's: decker's own, which every computer that runs this test has.
    fn computer() -> Database {
        let mut fonts = Database::new();
        crate::bundled::fonts().for_each(|font| fonts.load_font_data(font.to_vec()));
        fonts
    }

    #[test]
    fn a_letter_is_looked_for_in_the_fonts_of_the_computer_once() {
        // An engine without fonts for formulas, and the letter "𝔸", which only these have.
        let mut borrowed = Borrowed { computer: Some(computer()), ..Borrowed::default() };
        let letters = BTreeSet::from(['𝔸', '\u{10fffd}']);
        assert!(borrowed.look_for(&letters, &[], &FontBook::new()));
        assert!(borrowed.fonts.iter().any(|(_, info)| info.coverage.contains('𝔸' as u32)));
        assert!(!borrowed.look_for(&letters, &[], &FontBook::new()), "asked already");
        // What decker's own fonts have is not said of a borrowed one.
        let mut borrowed = Borrowed { computer: Some(computer()), ..Borrowed::default() };
        let own =
            FontBook::from_fonts(&Font::iter(Bytes::new(typst_assets::fonts().next().unwrap())).collect::<Vec<_>>());
        borrowed.look_for(&letters, &[], &own);
        assert!(borrowed.fonts.iter().all(|(_, info)| !info.coverage.contains('a' as u32)));
    }

    #[test]
    fn a_source_names_a_borrowed_font_for_its_letters_only() {
        let rule = |letters: &str| rules(&BTreeMap::from([(String::from("Some \"font\""), letters.chars().collect())]));
        let line = |letters: &str| rule(letters).lines().nth(1).map(String::from);
        let wanted = |inside: &str| {
            Some(format!(
                "#show regex(\"(?:[{inside}][\\\\p{{M}}\\\\u{{200d}}]*)+\"): set text(font: \"Some \\\"font\\\"\")"
            ))
        };
        assert_eq!(line("水あぃいぅ"), wanted("あ-ぅ水"));
        // A sign that is not a letter is given by its number.
        assert_eq!(line("𓀀⟦⟧"), wanted("\\\\u{27e6}\\\\u{27e7}𓀀"));
        assert_eq!(rules(&BTreeMap::new()), "");
        assert!(follows('\u{64e}') && follows('\u{fe0f}') && !follows('ب'));
    }

    #[test]
    fn a_letter_no_font_has_is_told_and_plain_pages_have_none() {
        let engine = Engine::new();
        // The last character for private use: no font has it.
        let compiled = engine.compile("Water \u{10fffd} and é, α, $x^2$.", &Files::none()).unwrap();
        let apart = engine.letters_apart(&compiled);
        assert_eq!(
            apart,
            LettersApart { missing: BTreeSet::from(['\u{10fffd}']), page: Some(0), ..LettersApart::default() }
        );
    }

    #[test]
    fn georgian_is_printed_with_the_font_of_code_only_when_there_is_no_other() {
        let letters: BTreeSet<char> = "განტოლება".chars().collect();
        // A computer without fonts: decker's font of code lends its own, which is said.
        let engine = Engine::new();
        engine.borrowed().computer = Some(Database::new());
        let compiled = engine.compile("Navier განტოლება", &Files::none()).unwrap();
        let apart = engine.letters_apart(&compiled);
        assert_eq!((apart.spaced, apart.missing), (letters.clone(), BTreeSet::new()));
        assert!(apart.borrowed.is_empty(), "it is no font of the computer: {:?}", apart.borrowed);
        // One with a font for reading Georgian, here decker's font of code under another name.
        let mut computer = computer();
        let faces: Vec<FaceInfo> =
            computer.faces().filter(|one| one.post_script_name == "DejaVuSansMono").cloned().collect();
        for mut face in faces {
            face.families = vec![(String::from("Noto Serif Georgian"), fontdb::Language::English_UnitedStates)];
            computer.remove_face(face.id);
            computer.push_face_info(face);
        }
        let mut borrowed = Borrowed { computer: Some(computer), ..Borrowed::default() };
        assert!(borrowed.look_for(&letters, &engine.fonts, &engine.book));
        assert!(borrowed.spaced.is_empty() && borrowed.fonts.len() == 1);
    }

    #[test]
    fn arabic_has_a_font_of_deckers_and_nothing_else_comes_from_it() {
        let engine = Engine::new();
        let compiled = engine.compile("Navier *معادلات*، ١٢ 12 `رمز`", &Files::none()).unwrap();
        assert_eq!(engine.letters_apart(&compiled), LettersApart::default());
        let families = engine.families_of(&compiled);
        assert!(families[crate::ARABIC_FONT].iter().all(|letter| crate::is_arabic(*letter)), "{families:?}");
        assert!("معادلات،١".chars().all(|letter| families[crate::ARABIC_FONT].contains(&letter)), "{families:?}");
        assert!(families[CODE_FONT].contains(&'ر'), "in code, the font of code: {families:?}");
        // What it says beyond Arabic is not offered.
        assert!(!engine.family_has(crate::ARABIC_FONT, '1'));
    }

    #[test]
    fn the_language_of_shared_characters_is_known_by_the_others() {
        let first = |letters: &str| preferred(&letters.chars().collect()).next();
        assert_eq!(first("水の"), Some(JAPANESE[0]));
        assert_eq!(first("물水"), Some(KOREAN[0]));
        assert_eq!(first("水"), Some(CHINESE[0]));
    }
}

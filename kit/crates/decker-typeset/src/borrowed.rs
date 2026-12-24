//! Letters none of decker's fonts have: Japanese, Arabic, an emoji.
//!
//! Typst prints such a letter as an empty box. decker comes with fonts for the Latin, Greek and
//! Cyrillic scripts and for formulas: one for each script of the world would weigh more than decker
//! itself, while every system has them. So a font of the computer is **borrowed**, for these letters
//! alone: a letter one of decker's fonts has is never printed with it, and a document without such
//! letters is the same everywhere.
//!
//! The fonts of the computer are looked for only when a letter is missing from the pages, once for
//! each letter ([`Borrowed::look_for`]). What is still a box after that, and what was borrowed (another
//! computer may have another font), is told to the person ([`Engine::letters_apart`]).

use std::collections::{BTreeMap, BTreeSet, HashSet};

use fontdb::{Database, FaceInfo, Style};
use typst::foundations::Bytes;
use typst::layout::{Frame, FrameItem};
use typst::text::{Coverage, Font, FontBook, FontInfo, TextItem};

use crate::{Compiled, Engine};

/// The families tried first, whatever else has the letter: those systems come with, made for reading.
/// Noto is Linux's, then those of Windows and of macOS.
const KNOWN: [&str; 18] = [
    "Noto Naskh Arabic",
    "Amiri",
    "Noto Serif Hebrew",
    "Noto Serif Devanagari",
    "Noto Serif Thai",
    "Noto Color Emoji",
    "Segoe UI",
    "Segoe UI Emoji",
    "Segoe UI Symbol",
    "Nirmala UI",
    "Leelawadee UI",
    "Apple Color Emoji",
    "Geeza Pro",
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
    /// The fonts of the computer; `None` until a letter is missing.
    computer: Option<Database>,
}

impl Borrowed {
    /// The fonts, for the list Typst is given.
    pub(crate) fn fonts(&self) -> &[(Font, FontInfo)] {
        &self.fonts
    }

    /// Looks for fonts of the computer with these letters, those that were not asked yet. `own` are
    /// decker's fonts. Whether a font was found.
    pub(crate) fn look_for(&mut self, letters: &BTreeSet<char>, own: &FontBook) -> bool {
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
        let found = fonts_with(computer, &mut wanted);
        log::info!("{} fonts borrowed; letters no font has: {wanted:?}", found.len());
        let known: HashSet<u32> =
            (0..).map_while(|index| own.info(index)).flat_map(|info| info.coverage.iter()).collect();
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
    /// The first page with one of them, counted from 0.
    pub page: Option<usize>,
    /// Those printed with a font of the computer, by the family of that font.
    pub borrowed: BTreeMap<String, BTreeSet<char>>,
}

impl Engine {
    /// The letters of the pages that decker has no font for: what the person must know before they
    /// send the file.
    pub fn letters_apart(&self, compiled: &Compiled) -> LettersApart {
        let families: HashSet<String> = self.borrowed().fonts.iter().map(|(_, info)| info.family.clone()).collect();
        let mut found = LettersApart::default();
        each_text(compiled, &mut |page, text| {
            // Asked once for a piece of text: a long document has a million letters.
            let family = families.get(text.font.info().family.as_str());
            for (letter, glyph) in letters(text) {
                if is_box(letter, glyph) {
                    found.missing.insert(letter);
                    found.page.get_or_insert(page);
                } else if let Some(family) = family.filter(|_| !self.has_letter(letter)) {
                    found.borrowed.entry(family.clone()).or_default().insert(letter);
                }
            }
        });
        found
    }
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
        assert!(borrowed.look_for(&letters, &FontBook::new()));
        assert!(borrowed.fonts.iter().any(|(_, info)| info.coverage.contains('𝔸' as u32)));
        assert!(!borrowed.look_for(&letters, &FontBook::new()), "asked already");
        // What decker's own fonts have is not said of a borrowed one.
        let mut borrowed = Borrowed { computer: Some(computer()), ..Borrowed::default() };
        let own =
            FontBook::from_fonts(&Font::iter(Bytes::new(typst_assets::fonts().next().unwrap())).collect::<Vec<_>>());
        borrowed.look_for(&letters, &own);
        assert!(borrowed.fonts.iter().all(|(_, info)| !info.coverage.contains('a' as u32)));
    }

    #[test]
    fn a_letter_no_font_has_is_told_and_plain_pages_have_none() {
        let engine = Engine::new();
        // The last character for private use: no font has it.
        let compiled = engine.compile("Water \u{10fffd} and é, α, $x^2$.", &Files::none()).unwrap();
        let apart = engine.letters_apart(&compiled);
        assert_eq!(
            apart,
            LettersApart { missing: BTreeSet::from(['\u{10fffd}']), page: Some(0), borrowed: BTreeMap::new() }
        );
    }

    #[test]
    fn the_language_of_shared_characters_is_known_by_the_others() {
        let first = |letters: &str| preferred(&letters.chars().collect()).next();
        assert_eq!(first("水の"), Some(JAPANESE[0]));
        assert_eq!(first("물水"), Some(KOREAN[0]));
        assert_eq!(first("水"), Some(CHINESE[0]));
    }
}

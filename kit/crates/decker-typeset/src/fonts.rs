//! Fonts a layout names that cannot be found.
//!
//! A layout names the fonts of the text and of the headings, in the order they are tried.
//! The fonts that can be used are those decker comes with and those of the `fonts/` folder
//! of the document ([`crate::FONTS_FOLDER`]). A name that is neither is a mistake worth
//! telling: Typst would silently print with another font.

use std::collections::{BTreeSet, HashSet};
use std::sync::LazyLock;

use typst::foundations::Regex;
use typst::text::{Coverage, Font, FontFlags, FontInfo};

use decker_slides::ElementKind;

use crate::bundled::{LIKE_ARIAL, LIKE_CALIBRI};
use crate::{Engine, Files};

/// The font Typst falls back to when none of those named can be found.
pub(crate) const DEFAULT_FONT: &str = "Libertinus Serif";

/// The font of code, whose letters are all as wide.
pub(crate) const CODE_FONT: &str = "DejaVu Sans Mono";

/// The font decker comes with that looks most like one it may not have: Carlito for Calibri, Liberation Sans for
/// Arial, another without serifs for Verdana, one with for Times, one of equal widths for Consolas. `None` for a font decker
/// comes with, which needs no other.
pub fn stand_in(family: &str) -> Option<&'static str> {
    /// The fonts for text decker comes with.
    const OWN: [&str; 8] = [
        crate::SLIDE_FONT,
        crate::ARABIC_FONT,
        LIKE_CALIBRI,
        LIKE_ARIAL,
        DEFAULT_FONT,
        "New Computer Modern",
        "DejaVu Sans",
        CODE_FONT,
    ];
    /// Words in the names of the fonts whose letters are all as wide.
    const EQUALS: [&str; 8] = [" mono", "monospace", "courier", "consol", "menlo", "typewriter", " code", "terminal"];
    /// Words in the names of the fonts with serifs. Most of the others have none.
    const SERIFS: [&str; 25] = [
        "serif",
        "times",
        "roman",
        "georgia",
        "cambria",
        "garamond",
        "palatino",
        "antiqua",
        "bookman",
        "schoolbook",
        "baskerville",
        "didot",
        "bodoni",
        "caslon",
        "minion",
        "charter",
        "constantia",
        "rockwell",
        "perpetua",
        "libertin",
        "pagella",
        "termes",
        "bonum",
        "stix",
        "computer modern",
    ];
    if OWN.iter().any(|own| own.eq_ignore_ascii_case(family)) {
        return None;
    }
    let name = family.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| name.contains(word));
    Some(match () {
        () if name.split(' ').next() == Some("calibri") => LIKE_CALIBRI,
        () if ["arial", "helvetica"].contains(&name.split(' ').next().unwrap_or_default()) => LIKE_ARIAL,
        () if has(&EQUALS) => CODE_FONT,
        () if has(&SERIFS) && !name.contains("sans") => DEFAULT_FONT,
        () => crate::SLIDE_FONT,
    })
}

/// The font of formulas that decker comes with, which the template names too.
const MATH_FONT: &str = "New Computer Modern Math";

/// The free fonts whose letters are as wide as those of a font that comes with Office or Windows: a text set in one
/// ends its lines where it did.
pub fn as_wide(family: &str) -> &'static [&'static str] {
    match family.to_lowercase().as_str() {
        "arial" | "helvetica" => &[LIKE_ARIAL, "Arimo"],
        "arial narrow" => &["Liberation Sans Narrow"],
        "calibri" => &[LIKE_CALIBRI],
        "cambria" => &["Caladea"],
        "courier new" => &["Liberation Mono", "Cousine"],
        "georgia" => &["Gelasio"],
        "times new roman" | "times" => &["Liberation Serif", "Tinos"],
        _ => &[],
    }
}

/// The font decker comes with whose letters are as wide as those of a font of Office, if there is one.
pub fn bundled_as_wide(family: &str) -> Option<&'static str> {
    as_wide(family).iter().copied().find(|other| [LIKE_CALIBRI, LIKE_ARIAL].contains(other))
}

/// The fonts of a document, each followed by those as wide that are tried in its place, and "Calibri Light" by
/// the regular decker has.
pub(crate) fn with_as_wide(fonts: &[String]) -> Vec<String> {
    let mut tried: Vec<String> = Vec::new();
    for font in fonts {
        for one in std::iter::once(font.as_str()).chain(in_place_of(font).map(|other| -> &str { other })) {
            if !tried.iter().any(|other| other == one) {
                tried.push(one.to_string());
            }
        }
    }
    tried
}

/// The fonts tried in the place of one in a document.
fn in_place_of(family: &str) -> impl Iterator<Item = &'static str> {
    let near = stand_in(family).filter(|other| [LIKE_CALIBRI, LIKE_ARIAL].contains(other));
    as_wide(family).iter().copied().chain(near)
}

/// The families a person can choose for text, in alphabetical order: those decker comes with and
/// those of the `fonts/` folder of the document. Fonts of formulas are left out: words set in one
/// have no italic and no bold.
pub fn families_for_text(engine: &Engine, files: &Files) -> Vec<String> {
    families(engine, files, |font| !is_for_formulas(&font.family))
}

/// The families for formulas a document can use as it is, each list in alphabetical order.
#[derive(Debug, PartialEq, Eq)]
pub struct MathFonts {
    /// Those decker comes with.
    pub own: Vec<String>,
    /// Those of the `fonts/` folder of the document that decker does not have.
    pub folder: Vec<String>,
}

/// The families a person can choose for formulas: those made for them, which say so in their
/// file. Typst sets no formula in another. A font for text that can do both, New Computer Modern, is left out for the one
/// that goes with it, New Computer Modern Math.
pub fn families_for_formulas(engine: &Engine, files: &Files) -> MathFonts {
    let made = |font: &FontInfo| font.flags.contains(FontFlags::MATH) || is_for_formulas(&font.family);
    let mut all = families(engine, files, made);
    let beside: Vec<String> = all.iter().map(|family| format!("{family} Math")).collect();
    let paired: Vec<String> = beside.into_iter().filter(|family| all.contains(family)).collect();
    all.retain(|family| !paired.contains(&format!("{family} Math")));
    let (own, folder) =
        all.into_iter().partition(|family| engine.fonts.iter().any(|font| font.info().family == *family));
    MathFonts { own, folder }
}

/// The families of the fonts that are kept, in alphabetical order, each once.
fn families(engine: &Engine, files: &Files, keep: impl Fn(&FontInfo) -> bool) -> Vec<String> {
    let others = files.fonts();
    let infos = engine.fonts.iter().chain(others.iter()).map(Font::info);
    let found: BTreeSet<String> = infos.filter(|font| keep(font)).map(|font| font.family.clone()).collect();
    found.into_iter().collect()
}

/// What is said of a font to Typst, which looks there for a font that has a letter: a font of
/// formulas or of code is said not to have the letters of other scripts than Latin, Greek and Cyrillic.
///
/// New Computer Modern Math has those of Hindi for the few signs formulas take from them, and
/// not all that joins them into words. A font of the computer made for reading is borrowed
/// instead (see `borrowed.rs`). The letters of Arabic made for formulas stay. DejaVu Sans Mono has Arabic, Armenian and
/// Georgian, each letter as wide as the others: it is used in code, which names it, and where there is no other. The
/// font of Arabic is said to have nothing else, so that no figure or mark of another text comes from it. Those that
/// stand in for Calibri and Arial are said to have nothing: they are for the texts that name them.
pub(crate) fn told(font: &FontInfo) -> FontInfo {
    /// The letters of another script, found once for the life of the program.
    static OTHERS: LazyLock<Option<Regex>> = LazyLock::new(|| {
        // Unicode gives the full stop of Hindi to no script: it is told by its place.
        // The comma and the figures of Arabic, neither, as they are of other languages too.
        Regex::new(
            r"[^\p{Latin}\p{Greek}\p{Cyrillic}\p{Common}\p{Inherited}\x{1ee00}-\x{1eeff}]|[\x{530}-\x{1cff}\x{fb13}-\x{fdff}\x{fe70}-\x{fefc}]",
        )
        .ok()
    });
    let mut told = font.clone();
    if [LIKE_CALIBRI, LIKE_ARIAL].contains(&font.family.as_str()) {
        told.coverage = Coverage::from_vec(Vec::new());
        return told;
    }
    if font.family == crate::ARABIC_FONT {
        let is_arabic = |letter: &u32| char::from_u32(*letter).is_some_and(crate::is_arabic);
        told.coverage = Coverage::from_vec(font.coverage.iter().filter(is_arabic).collect());
        return told;
    }
    let Some(others) = OTHERS.as_ref().filter(|_| is_for_formulas(&font.family) || font.family == CODE_FONT) else {
        return told;
    };
    let all: String = font.coverage.iter().filter_map(char::from_u32).collect();
    let others: HashSet<&str> = others.find_iter(&all).map(|one| one.as_str()).collect();
    let is_other =
        |letter: u32| char::from_u32(letter).is_some_and(|c| others.contains(c.encode_utf8(&mut [0; 4]) as &str));
    told.coverage = Coverage::from_vec(font.coverage.iter().filter(|letter| !is_other(*letter)).collect());
    told
}

/// Whether a family is made for formulas, by its name.
pub(crate) fn is_for_formulas(family: &str) -> bool {
    family.ends_with(" Math")
}

/// A font a layout names that is not there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingFont {
    /// The family the layout names.
    pub family: String,
    /// The family used in its place: the next one of the list that is there, or the font
    /// Typst falls back to.
    pub fallback: String,
}

/// The fonts of a list that cannot be used, each once, with the font used in their place.
///
/// ```
/// use decker_typeset::{missing_fonts, Engine, Files};
///
/// let wanted = vec!["Corporate Sans".to_string(), "Libertinus Serif".to_string()];
/// let missing = missing_fonts(&Engine::new(), &Files::none(), &wanted);
/// assert_eq!(missing[0].family, "Corporate Sans");
/// assert_eq!(missing[0].fallback, "Libertinus Serif");
/// ```
pub fn missing_fonts(engine: &Engine, files: &Files, wanted: &[String]) -> Vec<MissingFont> {
    let fallback = wanted
        .iter()
        .find(|family| engine.has_family(family, files))
        .map_or_else(|| DEFAULT_FONT.to_string(), Clone::clone);
    let mut found: Vec<MissingFont> = Vec::new();
    for family in wanted.iter().filter(|family| !engine.has_family(family, files)) {
        if !found.iter().any(|one| &one.family == family) {
            let other = in_place_of(family).find(|other| engine.has_family(other, files));
            let fallback = other.map_or_else(|| fallback.clone(), str::to_string);
            found.push(MissingFont { family: family.clone(), fallback });
        }
    }
    found
}

/// The fonts the layout of a document names for its text and its headings that cannot be
/// used.
pub fn missing_document_fonts(engine: &Engine, files: &Files, document: &decker_doc::Document) -> Vec<MissingFont> {
    let layout = decker_layout::resolve(&document.layout, &document.meta.language);
    let mut wanted = layout.text.fonts;
    wanted.extend(layout.headings.fonts);
    let mut missing = missing_fonts(engine, files, &wanted);
    // Of the fonts of formulas, only one that someone chose: those that go with the text are a bonus.
    let chosen = document.layout.text.math_font.trim();
    if !chosen.is_empty() && !engine.has_family(chosen, files) {
        missing.push(MissingFont { family: chosen.to_string(), fallback: MATH_FONT.to_string() });
    }
    missing
}

/// The fonts named in a presentation: by its themes and layouts, their placeholders, and the paragraphs
/// of its slides.
pub(crate) fn fonts_named(presentation: &decker_slides::Presentation) -> impl Iterator<Item = &String> {
    let themes = presentation.themes().iter().flat_map(|theme| {
        std::iter::once(&theme.style.font).chain(theme.placeholders.iter().map(|place| &place.style.font))
    });
    let layouts = presentation.layouts().iter().flat_map(|layout| {
        std::iter::once(&layout.style.font).chain(layout.placeholders.iter().map(|place| &place.style.font))
    });
    let paragraphs = presentation.slides().iter().flat_map(|slide| &slide.elements).flat_map(paragraph_fonts);
    themes.chain(layouts).chain(paragraphs).flatten()
}

/// The fonts of the paragraphs of an element, and of those inside a group.
fn paragraph_fonts(element: &decker_slides::Element) -> Vec<&Option<String>> {
    match &element.kind {
        ElementKind::Text(text) => text.body.paragraphs.iter().map(|one| &one.font).collect(),
        ElementKind::Shape(shape) => shape.body.paragraphs.iter().map(|one| &one.font).collect(),
        kind => kind.children().iter().flat_map(paragraph_fonts).collect(),
    }
}

/// The fonts a presentation names that cannot be used.
pub fn missing_presentation_fonts(
    engine: &Engine,
    files: &Files,
    presentation: &decker_slides::Presentation,
) -> Vec<MissingFont> {
    let mut missing: Vec<MissingFont> = Vec::new();
    for family in fonts_named(presentation) {
        if engine.has_family(family, files) || missing.iter().any(|one| &one.family == family) {
            continue;
        }
        let same = as_wide(family).iter().find(|other| engine.has_family(other, files));
        let fallback = same.copied().or_else(|| stand_in(family)).unwrap_or(DEFAULT_FONT).to_string();
        missing.push(MissingFont { family: family.clone(), fallback });
    }
    missing
}

impl MissingFont {
    /// What to tell a person: the font, and the one used instead.
    pub fn message(&self) -> String {
        let (family, fallback) = (&self.family, &self.fallback);
        let same = as_wide(family);
        if same.contains(&fallback.as_str()) {
            return format!(
                "The font \"{family}\" is missing: \"{fallback}\" is used instead. Its letters are as wide, so the \
                 lines end at the same words."
            );
        }
        let other = same.first().map(|other| {
            format!(" Or add \"{other}\", which is free: its letters are as wide, and decker takes it by itself.")
        });
        format!(
            "The font \"{family}\" is missing: \"{fallback}\" is used instead. To use it, add the font file to the \
             fonts folder of the document.{}",
            other.unwrap_or_default()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_font_that_is_not_there_is_replaced_by_one_of_its_kind() {
        let kinds = [
            ("Calibri", Some("Carlito")),
            ("Calibri Light", Some("Carlito")),
            ("Arial", Some("Liberation Sans")),
            ("Tahoma", Some("Fira Sans")),
            ("Microsoft Sans Serif", Some("Fira Sans")),
            ("Times New Roman", Some("Libertinus Serif")),
            ("Consolas", Some("DejaVu Sans Mono")),
            ("Lucida Sans Unicode", Some("Fira Sans")),
            ("fira sans", None),
        ];
        for (family, other) in kinds {
            assert_eq!(stand_in(family), other, "{family}");
        }
    }

    #[test]
    fn a_font_as_wide_is_said_when_there_is_one() {
        let of = |family: &str, fallback: &str| {
            MissingFont { family: family.to_string(), fallback: fallback.to_string() }.message()
        };
        assert!(of("Georgia", "Libertinus Serif").contains("Or add \"Gelasio\""));
        assert!(of("Calibri", "Carlito").contains("as wide"));
        assert!(!of("Tahoma", "Fira Sans").contains("as wide"));
    }

    #[test]
    fn a_document_in_calibri_is_printed_in_carlito_and_says_so() {
        let engine = Engine::new();
        let mut document = decker_doc::format::read("# Tide\n\nWater\n", &Default::default()).unwrap();
        document.layout.text.font = "Calibri".into();
        document.layout.headings.font = "Calibri Light".into();
        let done = crate::typeset(&engine, &document, &Files::none(), &crate::Options::default()).unwrap();
        let printed = engine.families_of(&done.compiled);
        assert!("TideWatr".chars().all(|letter| printed["Carlito"].contains(&letter)), "{printed:?}");
        let missing = missing_document_fonts(&engine, &Files::none(), &document);
        let said: Vec<_> = missing.iter().map(|one| (one.family.as_str(), one.fallback.as_str())).collect();
        assert_eq!(said, [("Calibri", "Carlito"), ("Calibri Light", "Carlito")]);
        // A letter Fira Sans lacks still comes from where it came.
        assert!(!engine.family_has("Carlito", 'a') && !engine.family_has("Liberation Sans", 'a'));
    }

    #[test]
    fn the_fonts_offered_are_for_text() {
        let offered = families_for_text(&Engine::new(), &Files::none());
        assert!(offered.iter().any(|family| family == crate::SLIDE_FONT), "{offered:?}");
        assert!(offered.iter().all(|family| !family.contains("Math")), "{offered:?}");
    }

    #[test]
    fn the_fonts_offered_for_formulas_are_made_for_them_those_of_the_folder_included() {
        let engine = Engine::new();
        let own = families_for_formulas(&engine, &Files::none());
        assert_eq!(own.own, ["Fira Math", "New Computer Modern Math"]);
        assert!(own.folder.is_empty());
        // One put in the `fonts` folder, under a name decker does not have.
        let place = tempfile::tempdir().expect("a folder");
        std::fs::create_dir(place.path().join(crate::FONTS_FOLDER)).expect("made");
        let file = engine.fonts.iter().find(|font| font.info().family == "Fira Math").expect("there");
        let mut data = file.data().to_vec();
        // The name is there with one byte for each letter, and with two.
        let wide = |word: &str| word.encode_utf16().flat_map(u16::to_be_bytes).collect::<Vec<u8>>();
        let words = [(b"Fira".to_vec(), b"Tide".to_vec()), (wide("Fira"), wide("Tide"))];
        for (from, to) in &words {
            let places: Vec<usize> = (0..data.len() - from.len()).filter(|at| data[*at..].starts_with(from)).collect();
            for at in places {
                data[at..at + to.len()].copy_from_slice(to);
            }
        }
        std::fs::write(place.path().join(crate::FONTS_FOLDER).join("math.otf"), data).expect("written");
        let files = Files::folder(place.path());
        assert_eq!(families_for_formulas(&engine, &files), MathFonts { folder: vec!["Tide Math".into()], ..own });
        assert!(!families_for_text(&engine, &files).contains(&"Tide Math".to_string()));
    }

    #[test]
    fn a_script_is_never_printed_with_the_font_of_formulas() {
        let engine = Engine::new();
        let of_formulas = |family: &str| engine.family_has(family, 'क') || engine.family_has(family, '।');
        assert!(engine.font_families().iter().all(|family| !of_formulas(family)));
        // What formulas are made of is still found there: a relation, a letter of Arabic drawn for them.
        assert!("⊗𝔸α\u{1ee00}".chars().all(|sign| engine.family_has("New Computer Modern Math", sign)));

        // The words of a text and those in a formula, whatever font this computer has for them.
        let mut document = decker_doc::format::read("प्रवाह।\n\n$$ x = \"प्रवाह\" $$\n", &Default::default()).unwrap();
        document.meta.language = "en".into();
        let done = crate::typeset(&engine, &document, &Files::none(), &crate::Options::default()).unwrap();
        for (family, letters) in engine.families_of(&done.compiled) {
            let hindi = letters.iter().any(|letter| ('\u{900}'..='\u{97f}').contains(letter));
            assert!(!hindi || !is_for_formulas(&family), "{letters:?} are of {family}");
        }
    }
}

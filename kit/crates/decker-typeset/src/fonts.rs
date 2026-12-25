//! Fonts a layout names that cannot be found.
//!
//! A layout names the fonts of the text and of the headings, in the order they are tried.
//! The fonts that can be used are those decker comes with and those of the `fonts/` folder
//! of the document ([`crate::FONTS_FOLDER`]). A name that is neither is a mistake worth
//! telling: Typst would silently print with another font.

use std::collections::HashSet;
use std::sync::LazyLock;

use typst::foundations::Regex;
use typst::text::{Coverage, FontInfo};

use crate::{Engine, Files};

/// The font Typst falls back to when none of those named can be found.
const DEFAULT_FONT: &str = "Libertinus Serif";

/// The families a person can choose for text, in alphabetical order: those decker comes with and
/// those of the `fonts/` folder of the document. Fonts of formulas are left out: words set in one
/// have no italic and no bold.
pub fn families_for_text(engine: &Engine, files: &Files) -> Vec<String> {
    let mut families = engine.font_families();
    families.extend(files.fonts().iter().map(|font| font.info().family.clone()));
    families.retain(|family| !is_for_formulas(family));
    families.sort();
    families.dedup();
    families
}

/// What is said of a font to Typst, which looks there for a font that has a letter: a font of
/// formulas is said not to have the letters of other scripts than Latin, Greek and Cyrillic.
///
/// New Computer Modern Math has those of Hindi for the few signs formulas take from them, and
/// not all that joins them into words. A font of the computer made for reading is borrowed
/// instead (see `borrowed.rs`). The letters of Arabic made for formulas stay.
pub(crate) fn told(font: &FontInfo) -> FontInfo {
    /// The letters of another script, found once for the life of the program.
    static OTHERS: LazyLock<Option<Regex>> = LazyLock::new(|| {
        // Unicode gives the full stop of Hindi to no script: it is told by its place.
        Regex::new(r"[^\p{Latin}\p{Greek}\p{Cyrillic}\p{Common}\p{Inherited}\x{1ee00}-\x{1eeff}]|[\x{900}-\x{97f}]")
            .ok()
    });
    let mut told = font.clone();
    let Some(others) = OTHERS.as_ref().filter(|_| is_for_formulas(&font.family)) else { return told };
    let all: String = font.coverage.iter().filter_map(char::from_u32).collect();
    let others: HashSet<&str> = others.find_iter(&all).map(|one| one.as_str()).collect();
    let is_other =
        |letter: u32| char::from_u32(letter).is_some_and(|c| others.contains(c.encode_utf8(&mut [0; 4]) as &str));
    told.coverage = Coverage::from_vec(font.coverage.iter().filter(|letter| !is_other(*letter)).collect());
    told
}

/// Whether a family is made for formulas, by its name.
fn is_for_formulas(family: &str) -> bool {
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
            found.push(MissingFont { family: family.clone(), fallback: fallback.clone() });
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
    missing_fonts(engine, files, &wanted)
}

/// The fonts the themes of a presentation name that cannot be used.
pub fn missing_presentation_fonts(
    engine: &Engine,
    files: &Files,
    presentation: &decker_slides::Presentation,
) -> Vec<MissingFont> {
    let wanted: Vec<String> = presentation.themes().iter().filter_map(|theme| theme.style.font.clone()).collect();
    missing_fonts(engine, files, &wanted)
}

impl MissingFont {
    /// What to tell a person: the font, and the one used instead.
    pub fn message(&self) -> String {
        format!(
            "The font \"{}\" is missing: \"{}\" is used instead. To use it, add the font file to the fonts folder \
             of the document.",
            self.family, self.fallback
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fonts_offered_are_for_text() {
        let offered = families_for_text(&Engine::new(), &Files::none());
        assert!(offered.iter().any(|family| family == crate::SLIDE_FONT), "{offered:?}");
        assert!(offered.iter().all(|family| !family.contains("Math")), "{offered:?}");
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

//! Fonts a layout names that cannot be found.
//!
//! A layout names the fonts of the text and of the headings, in the order they are tried.
//! The fonts that can be used are those decker comes with and those of the `fonts/` folder
//! of the document ([`crate::FONTS_FOLDER`]). A name that is neither is a mistake worth
//! telling: Typst would silently print with another font.

use crate::{Engine, Files};

/// The font Typst falls back to when none of those named can be found.
const DEFAULT_FONT: &str = "Libertinus Serif";

/// The families a person can choose for text, in alphabetical order: those decker comes with and
/// those of the `fonts/` folder of the document. Fonts of formulas are left out: words set in one
/// have no italic and no bold.
pub fn families_for_text(engine: &Engine, files: &Files) -> Vec<String> {
    let mut families = engine.font_families();
    families.extend(files.fonts().iter().map(|font| font.info().family.clone()));
    families.retain(|family| !family.ends_with(" Math"));
    families.sort();
    families.dedup();
    families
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
}

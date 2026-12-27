//! How far apart the lines of a slide are: as each font wants them.
//!
//! The file of a font says how much room a line needs above and under its letters. PowerPoint and Word put the lines
//! that far apart: 1.15 times the size of the letters in Arial, 1.22 in Calibri. Typst does not look at it: it leaves
//! a space above the capitals ("leading"), the same in all fonts. So the space is worked out here for each font of a
//! presentation, and the source says it beside the font. A talk from PowerPoint then takes the room it had.

use std::collections::BTreeMap;

use decker_slides::Presentation;
use typst::text::{Font, FontVariant};

use crate::engine::Engine;
use crate::files::Files;
use crate::fonts::{as_wide, fonts_named, stand_in, DEFAULT_FONT};

/// The space above the capitals in Fira Sans, times the size of the letters: what the template takes when nothing is
/// said (`usual-leading`).
const USUAL: f64 = 0.511;

/// The least and the most a font can ask for: some files say anything.
const SOUND: std::ops::RangeInclusive<f64> = 0.2..=1.2;

/// The space above the capitals of a line, times the size of the letters, in the fonts of a presentation.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Leadings {
    /// By the name the presentation gives the font; one that is not here has that of Fira Sans.
    named: BTreeMap<String, f64>,
    /// For the texts that name no font; `None` for that of Fira Sans.
    pub(crate) unnamed: Option<f64>,
}

impl Leadings {
    /// The space of a font, when it is not that of Fira Sans.
    pub(crate) fn of(&self, family: &str) -> Option<f64> {
        self.named.get(family).copied()
    }

    /// The space of a font, or of the texts that name none.
    pub(crate) fn whole(&self, family: Option<&String>) -> f64 {
        family.map_or(self.unnamed, |family| self.of(family)).unwrap_or(USUAL)
    }

    /// Whether nothing is said of any font.
    pub(crate) fn is_empty(&self) -> bool {
        self.named.is_empty() && self.unnamed.is_none()
    }
}

/// The spaces of the fonts of a presentation, with the fonts there are. `unnamed` are the fonts of the texts that name
/// none, tried in order.
pub(crate) fn leadings(engine: &Engine, files: &Files, presentation: &Presentation, unnamed: &[String]) -> Leadings {
    let mut named = BTreeMap::new();
    for family in fonts_named(presentation) {
        // The one used in its place, when it is not there: see `slides/page.rs`.
        let same = as_wide(family).iter().copied();
        let tried = std::iter::once(family.as_str()).chain(same).chain(stand_in(family));
        if let Some(leading) = first_there(engine, files, tried) {
            named.insert(family.clone(), leading);
        }
    }
    Leadings { named, unnamed: first_there(engine, files, unnamed.iter().map(String::as_str)) }
}

/// The space of the first of some fonts that is there, else of the one Typst takes, when it is not the usual one.
fn first_there<'a>(engine: &Engine, files: &Files, mut tried: impl Iterator<Item = &'a str>) -> Option<f64> {
    let font = tried.find_map(|family| regular(engine, files, family)).or_else(|| regular(engine, files, DEFAULT_FONT));
    font.and_then(|font| leading(&font)).filter(|leading| (leading - USUAL).abs() > 0.0005)
}

/// The regular face of a family, Typst's own or one of the folder of the document.
fn regular(engine: &Engine, files: &Files, family: &str) -> Option<Font> {
    let wanted = family.to_lowercase();
    if let Some(index) = engine.book.select(&wanted, FontVariant::default()) {
        return engine.fonts.get(index).cloned();
    }
    let others = files.fonts();
    let far = |font: &&Font| font.info().variant.weight.distance(FontVariant::default().weight);
    others.iter().filter(|font| font.info().family.to_lowercase() == wanted).min_by_key(far).cloned()
}

/// The space above the capitals of a line of a font, times the size of its letters, to the thousandth.
fn leading(font: &Font) -> Option<f64> {
    let face = font.ttf();
    let units = |value: i16| font.to_em(value).get();
    let line = units(face.ascender()) - units(face.descender()) + units(face.line_gap());
    let leading = ((line - font.metrics().cap_height.get()) * 1000.0).round() / 1000.0;
    SOUND.contains(&leading).then_some(leading)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_usual_space_is_that_of_the_font_of_new_presentations() {
        let engine = Engine::new();
        let font = regular(&engine, &Files::none(), crate::SLIDE_FONT).expect("Fira Sans");
        assert_eq!(leading(&font), Some(USUAL));
        assert!(crate::slides_template().contains(&format!("#let usual-leading = {USUAL}em")));
    }

    #[test]
    fn a_font_that_is_not_there_has_the_space_of_the_one_in_its_place() {
        let engine = Engine::new();
        let of = |families: &[&str]| first_there(&engine, &Files::none(), families.iter().copied());
        assert_eq!(of(&["Corporate Sans", crate::SLIDE_FONT]), None);
        assert_eq!(of(&["Corporate Serif", DEFAULT_FONT]), of(&[]));
        assert!(of(&[]).is_some());
    }
}

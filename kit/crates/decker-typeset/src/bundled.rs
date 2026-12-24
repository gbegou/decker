//! The fonts decker comes with.
//!
//! Most are those of Typst itself (the crate `typst-assets`): Libertinus Serif for papers,
//! New Computer Modern for formulas, DejaVu Sans Mono for code. decker adds, in `fonts/`, a
//! font for slides, which are read from the back of a room: Fira Sans, and Fira Math for the
//! formulas beside it. They are compiled into the program, so a talk looks the same on every
//! computer, and the PDF carries the letters it uses.
//!
//! *To add a font*: its files and its license in a folder of `fonts/`, a line in [`OWN`],
//! and a line in `docs/dev/third-party.md`.

/// The font of a new presentation. The template knows its name too: it sets the formulas
/// of a text in this font in [`SLIDE_MATH_FONT`] (`template/slides.typ`, `math-faces`).
pub const SLIDE_FONT: &str = "Fira Sans";

/// The font of the formulas beside [`SLIDE_FONT`].
pub const SLIDE_MATH_FONT: &str = "Fira Math";

/// The font files decker adds to those of Typst, unmodified, by name.
///
/// Regular and italic for the words, semibold for the titles (the bold is very black in their
/// size), bold for what is stressed among the words, and the italic of both, for the name of a
/// species in a title.
const OWN: [(&str, &[u8]); 7] = [
    ("FiraSans-Regular.ttf", include_bytes!("../fonts/fira-sans/FiraSans-Regular.ttf")),
    ("FiraSans-Italic.ttf", include_bytes!("../fonts/fira-sans/FiraSans-Italic.ttf")),
    ("FiraSans-SemiBold.ttf", include_bytes!("../fonts/fira-sans/FiraSans-SemiBold.ttf")),
    ("FiraSans-SemiBoldItalic.ttf", include_bytes!("../fonts/fira-sans/FiraSans-SemiBoldItalic.ttf")),
    ("FiraSans-Bold.ttf", include_bytes!("../fonts/fira-sans/FiraSans-Bold.ttf")),
    ("FiraSans-BoldItalic.ttf", include_bytes!("../fonts/fira-sans/FiraSans-BoldItalic.ttf")),
    ("FiraMath-Regular.otf", include_bytes!("../fonts/fira-math/FiraMath-Regular.otf")),
];

/// The licenses of [`OWN`], which must go wherever the files go.
const LICENCES: [(&str, &[u8]); 2] = [
    ("FiraSans-OFL.txt", include_bytes!("../fonts/fira-sans/OFL.txt")),
    ("FiraMath-OFL.txt", include_bytes!("../fonts/fira-math/OFL.txt")),
];

/// The files of [`SLIDE_FONT`] and [`SLIDE_MATH_FONT`] with their licenses, by name: what a
/// presentation written as a Typst project takes along, for a Typst that does not have them.
pub fn slide_font_files() -> impl Iterator<Item = (&'static str, &'static [u8])> {
    OWN.into_iter().chain(LICENCES)
}

/// Every font file decker comes with, those of Typst first: when a letter is in none of the
/// fonts asked for, Typst looks through them in this order.
pub(crate) fn fonts() -> impl Iterator<Item = &'static [u8]> {
    typst_assets::fonts().chain(OWN.map(|(_, content)| content))
}

#[cfg(test)]
mod tests {
    use crate::Engine;

    #[test]
    fn the_fonts_of_slides_are_found_by_their_names() {
        let families = Engine::new().font_families();
        for name in [super::SLIDE_FONT, super::SLIDE_MATH_FONT, "Libertinus Serif", "New Computer Modern Math"] {
            assert!(families.iter().any(|family| family == name), "{name} is not in {families:?}");
        }
        // The weights are styles of one family, not families of their own.
        assert!(!families.iter().any(|family| family.starts_with("Fira Sans ")), "{families:?}");
    }
}

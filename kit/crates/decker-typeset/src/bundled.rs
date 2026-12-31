//! The fonts decker comes with.
//!
//! Most are those of Typst itself (the crate `typst-assets`): Libertinus Serif for papers,
//! New Computer Modern for formulas, DejaVu Sans Mono for code. decker adds, in `fonts/`, a
//! font for slides, which are read from the back of a room: Fira Sans, and Fira Math for the
//! formulas beside it. For Arabic, which none of these has for reading, it adds Noto Naskh Arabic, and for
//! the files of Word and PowerPoint, Carlito and Liberation Sans, as wide as Calibri and Arial. They are compiled into the program, so a talk looks the same on every
//! computer, and the PDF carries the letters it uses.
//!
//! *To add a font*: its files and its license in a folder of `fonts/`, an entry in [`OWN`],
//! and a line in `docs/dev/third-party.md`.

/// The font of a new presentation. The template knows its name too: it sets the formulas
/// of a text in this font in Fira Math (`template/slides.typ`, `math-faces`).
pub const SLIDE_FONT: &str = "Fira Sans";

/// The font of Arabic, wherever the font of the text has no Arabic.
pub const ARABIC_FONT: &str = "Noto Naskh Arabic";

/// Whether a character is one of the Arabic script, its figures and its comma included.
pub fn is_arabic(letter: char) -> bool {
    matches!(
        letter,
        '\u{600}'..='\u{6ff}'
            | '\u{750}'..='\u{77f}'
            | '\u{870}'..='\u{8ff}'
            | '\u{fb50}'..='\u{fdff}'
            | '\u{fe70}'..='\u{fefc}'
            | '\u{10ec0}'..='\u{10eff}'
    )
}

/// The file of the regular of [`ARABIC_FONT`]: the export to LaTeX names it.
pub const ARABIC_REGULAR: &str = "NotoNaskhArabic-Regular.ttf";

/// The font whose letters are as wide as those of Calibri.
pub(crate) const LIKE_CALIBRI: &str = "Carlito";

/// The font whose letters are as wide as those of Arial and Helvetica.
pub(crate) const LIKE_ARIAL: &str = "Liberation Sans";

/// Files, each with its name.
type Named = [(&'static str, &'static [u8])];

/// The families decker adds to those of Typst, each with its files, unmodified, and their licenses, which must go
/// wherever the files go.
///
/// Of Fira Sans, regular and italic for the words, semibold for the titles (the bold is very black in their
/// size), bold for what is stressed among the words, and the italic of both, for the name of a
/// species in a title. Fira Math goes with it.
const OWN: [(&str, &Named); 4] = [
    (
        SLIDE_FONT,
        &[
            ("FiraSans-Regular.ttf", include_bytes!("../fonts/fira-sans/FiraSans-Regular.ttf")),
            ("FiraSans-Italic.ttf", include_bytes!("../fonts/fira-sans/FiraSans-Italic.ttf")),
            ("FiraSans-SemiBold.ttf", include_bytes!("../fonts/fira-sans/FiraSans-SemiBold.ttf")),
            ("FiraSans-SemiBoldItalic.ttf", include_bytes!("../fonts/fira-sans/FiraSans-SemiBoldItalic.ttf")),
            ("FiraSans-Bold.ttf", include_bytes!("../fonts/fira-sans/FiraSans-Bold.ttf")),
            ("FiraSans-BoldItalic.ttf", include_bytes!("../fonts/fira-sans/FiraSans-BoldItalic.ttf")),
            ("FiraMath-Regular.otf", include_bytes!("../fonts/fira-math/FiraMath-Regular.otf")),
            ("FiraSans-OFL.txt", include_bytes!("../fonts/fira-sans/OFL.txt")),
            ("FiraMath-OFL.txt", include_bytes!("../fonts/fira-math/OFL.txt")),
        ],
    ),
    (
        ARABIC_FONT,
        &[
            (ARABIC_REGULAR, include_bytes!("../fonts/noto-naskh-arabic/NotoNaskhArabic-Regular.ttf")),
            ("NotoNaskhArabic-Bold.ttf", include_bytes!("../fonts/noto-naskh-arabic/NotoNaskhArabic-Bold.ttf")),
            ("NotoNaskhArabic-OFL.txt", include_bytes!("../fonts/noto-naskh-arabic/OFL.txt")),
        ],
    ),
    (
        LIKE_CALIBRI,
        &[
            ("Carlito-Regular.ttf", include_bytes!("../fonts/carlito/Carlito-Regular.ttf")),
            ("Carlito-Italic.ttf", include_bytes!("../fonts/carlito/Carlito-Italic.ttf")),
            ("Carlito-Bold.ttf", include_bytes!("../fonts/carlito/Carlito-Bold.ttf")),
            ("Carlito-BoldItalic.ttf", include_bytes!("../fonts/carlito/Carlito-BoldItalic.ttf")),
            ("Carlito-OFL.txt", include_bytes!("../fonts/carlito/OFL.txt")),
        ],
    ),
    (
        LIKE_ARIAL,
        &[
            ("LiberationSans-Regular.ttf", include_bytes!("../fonts/liberation-sans/LiberationSans-Regular.ttf")),
            ("LiberationSans-Italic.ttf", include_bytes!("../fonts/liberation-sans/LiberationSans-Italic.ttf")),
            ("LiberationSans-Bold.ttf", include_bytes!("../fonts/liberation-sans/LiberationSans-Bold.ttf")),
            ("LiberationSans-BoldItalic.ttf", include_bytes!("../fonts/liberation-sans/LiberationSans-BoldItalic.ttf")),
            ("LiberationSans-OFL.txt", include_bytes!("../fonts/liberation-sans/OFL.txt")),
        ],
    ),
];

/// The families decker adds to those of Typst that an export takes along, for a Typst that does not have them.
pub fn added_families() -> impl Iterator<Item = &'static str> {
    OWN.into_iter().map(|(family, _)| family)
}

/// The files of one of [`added_families`] with their licenses, by name; those of Fira Math with [`SLIDE_FONT`].
pub fn font_files(family: &str) -> impl Iterator<Item = (&'static str, &'static [u8])> + '_ {
    OWN.into_iter().filter(move |(own, _)| *own == family).flat_map(|(_, files)| files.iter().copied())
}

/// Every font file decker comes with, those of Typst first: when a letter is in none of the
/// fonts asked for, Typst looks through them in this order.
pub(crate) fn fonts() -> impl Iterator<Item = &'static [u8]> {
    let own = OWN.into_iter().flat_map(|(_, files)| files.iter().copied());
    typst_assets::fonts().chain(own.filter(|(name, _)| !name.ends_with(".txt")).map(|(_, content)| content))
}

#[cfg(test)]
mod tests {
    use crate::Engine;

    #[test]
    fn the_fonts_of_slides_are_found_by_their_names() {
        let families = Engine::new().font_families();
        for name in [
            super::SLIDE_FONT,
            super::ARABIC_FONT,
            "Carlito",
            "Liberation Sans",
            "Fira Math",
            "Libertinus Serif",
            "New Computer Modern Math",
        ] {
            assert!(families.iter().any(|family| family == name), "{name} is not in {families:?}");
        }
        // The weights are styles of one family, not families of their own.
        assert!(!families.iter().any(|family| family.starts_with("Fira Sans ")), "{families:?}");
    }

    #[test]
    fn the_letters_of_carlito_and_liberation_sans_are_as_wide_as_those_of_office() {
        // In 2048ths of the size of the letters, as Calibri and Arial say it.
        for (family, widths) in [("Carlito", [981, 1076, 470, 1019]), ("Liberation Sans", [1139, 1139, 455, 1139])] {
            let engine = Engine::new();
            let font = engine.fonts.iter().find(|font| font.info().family == family).expect("there");
            let face = font.ttf();
            for (letter, width) in "ani0".chars().zip([widths[0], widths[1], widths[2], widths[3]]) {
                let own = face.glyph_index(letter).and_then(|glyph| face.glyph_hor_advance(glyph)).expect("a letter");
                assert_eq!(own, width, "{letter} of {family}");
            }
        }
    }
}

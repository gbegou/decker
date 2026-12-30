//! The fonts for formulas installed on this computer.
//!
//! decker prints nothing with them as they are: the pages would change on a computer without them. They are
//! offered so that the person can choose one, whose file is then copied into the `fonts` folder of the document.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use fontdb::{Database, Source};
use ttf_parser::{RawFace, Tag};
use typst::text::FontInfo;

/// A font for formulas of this computer.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ComputerFont {
    /// Its family, as a layout names it.
    pub family: String,
    /// Its file.
    pub file: PathBuf,
}

/// The fonts of this computer made for formulas, in alphabetical order, each family once.
///
/// Every font file is looked at, which takes a moment: it is done once, and a font installed since then is
/// found when decker starts again.
pub fn computer_math_fonts() -> &'static [ComputerFont] {
    /// The fonts found, for the life of the program.
    static FOUND: LazyLock<Vec<ComputerFont>> = LazyLock::new(|| {
        let mut computer = Database::new();
        computer.load_system_fonts();
        math_fonts(&computer)
    });
    &FOUND
}

/// The fonts for formulas of a list: those with a table of mathematics (`MATH`), without which Typst sets no
/// formula. A text font that has one too is left out for the one that goes with it ("Cambria" for "Cambria Math").
fn math_fonts(fonts: &Database) -> Vec<ComputerFont> {
    let mut found: Vec<ComputerFont> = fonts
        .faces()
        .filter_map(|face| {
            let (Source::File(file) | Source::SharedFile(file, _)) = &face.source else { return None };
            let family = fonts.with_face_data(face.id, math_family)??;
            crate::files::is_font(file).then(|| ComputerFont { family, file: file.clone() })
        })
        .collect();
    found.sort();
    found.dedup_by(|one, before| one.family == before.family);
    let families: Vec<String> = found.iter().map(|font| font.family.clone()).collect();
    found.retain(|font| !families.contains(&format!("{} Math", font.family)));
    found
}

/// The family of a font, if it has a table of mathematics.
fn math_family(data: &[u8], index: u32) -> Option<String> {
    RawFace::parse(data, index).ok()?.table(Tag::from_bytes(b"MATH"))?;
    FontInfo::new(data, index).map(|info| info.family)
}

/// The file of a font for formulas of this computer.
pub fn computer_math_font(family: &str) -> Option<&'static Path> {
    computer_math_fonts().iter().find(|font| font.family == family).map(|font| font.file.as_path())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Engine;

    #[test]
    fn only_the_fonts_with_a_table_of_mathematics_are_found_each_with_its_file() {
        let place = tempfile::tempdir().expect("a folder");
        for font in Engine::new().fonts.iter() {
            let family = &font.info().family;
            if ["Fira Math", "Fira Sans"].contains(&family.as_str()) {
                std::fs::write(place.path().join(format!("{family}.otf")), font.data()).expect("written");
            }
        }
        std::fs::write(place.path().join("broken.otf"), "no font").expect("written");
        let mut fonts = Database::new();
        fonts.load_fonts_dir(place.path());
        let file = place.path().join("Fira Math.otf");
        assert!(fonts.len() > 1, "the text font is there too");
        assert_eq!(math_fonts(&fonts), [ComputerFont { family: "Fira Math".into(), file }]);
    }
}

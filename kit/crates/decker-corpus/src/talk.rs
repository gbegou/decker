//! A long talk made up for measuring, as [`long`](crate::long) makes documents: a course of
//! hundreds of slides, with a title, a text that comes in steps, a formula, a drawing and a
//! footer that names the section and counts the slides.

use std::fmt::Write as _;
use std::path::Path;

use crate::long::{tank, Dice};

/// The presentation file of a talk of so many slides.
pub fn presentation(slides: usize) -> String {
    let mut dice = Dice(7);
    let mut text = String::from(HEAD);
    for slide in 0..slides {
        text.push_str("\n[[slides]]\nlayout = \"Title and content\"\n");
        if slide % 20 == 0 {
            let _ = writeln!(text, "section = \"Part {}\"", slide / 20 + 1);
        }
        let _ = write!(
            text,
            "\n[[slides.elements]]\ntype = \"text\"\nrect = [57.6, 27.0, 844.8, 81.0]\nplaceholder = \"title\"\n\n\
             [[slides.elements.paragraphs]]\ntext = \"{}\"\n",
            dice.sentence(4, "").trim()
        );
        text.push_str(
            "\n[[slides.elements]]\ntype = \"text\"\nrect = [57.6, 129.6, 500.0, 340.0]\nplaceholder = \"body\"\n",
        );
        for bullet in 0..4 {
            let formula = if bullet == 1 { "$c = sqrt(g h)$" } else { "" };
            let _ = write!(
                text,
                "\n[[slides.elements.paragraphs]]\ntext = \"{}\"\nbullet = 0\n",
                dice.sentence(9, formula).trim()
            );
        }
        if slide % 3 == 0 {
            text.push_str(FORMULA);
        }
        if slide % 5 == 1 {
            text.push_str(PICTURE);
        }
    }
    text
}

/// Writes the talk in a folder, with its drawing.
///
/// # Errors
///
/// When a file cannot be written.
pub fn write_to(slides: usize, folder: &Path) -> std::io::Result<()> {
    std::fs::write(folder.join("tank.svg"), tank(0))?;
    std::fs::write(folder.join("presentation.toml"), presentation(slides))
}

/// The title of the talk, its theme and its layout.
const HEAD: &str = r##"title = "Waves in tanks"
width = 960.0
height = 540.0

[[themes]]
name = "Plain"

[themes.style]
color = "#1b2a3a"
accent = "#0b6e99"

[[themes.placeholders]]
name = "title"
rect = [57.6, 27.0, 844.8, 81.0]
size = 36.0
bold = true

[[themes.placeholders]]
name = "body"
rect = [57.6, 129.6, 844.8, 367.2]
size = 22.0

[[themes.elements]]
type = "text"
rect = [600.0, 500.0, 330.0, 30.0]

[[themes.elements.paragraphs]]
text = "{{section}} — {{slide}} / {{slides}}"
align = "Right"
size = 12.0

[[layouts]]
name = "Title and content"
theme = "Plain"
"##;

/// A formula that appears at a click.
const FORMULA: &str = r#"
[[slides.elements]]
type = "formula"
rect = [600.0, 129.6, 300.0, 80.0]
source = "omega^2 = g k tanh(k h)"

[[slides.elements.steps]]
opacity = 0.0

[[slides.elements.steps]]
at = 1
opacity = 1.0
duration = 0.3
"#;

/// A drawing.
const PICTURE: &str = r#"
[[slides.elements]]
type = "picture"
rect = [600.0, 260.0, 300.0, 150.0]
source = "tank.svg"
"#;

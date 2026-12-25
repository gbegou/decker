//! What a thing is painted with: a color of its own, or one of the theme's.
//!
//! A theme gives a few colors a role: its text, its accent, what is said quietly. A word, a
//! shape or a table painted with a role follows the theme when it changes; painted with a color
//! of its own, it keeps it. Only slides have themes: in a document a role means no color.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::style::Color;

/// A color of a theme, by what it is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// The text.
    Text,
    /// The background of the slides.
    Background,
    /// What stands out.
    Accent,
    /// What is said quietly: a foot, a subtitle.
    Quiet,
    /// The first color of the palette.
    Color1,
    /// The second.
    Color2,
    /// The third.
    Color3,
    /// The fourth.
    Color4,
    /// The fifth.
    Color5,
}

impl Role {
    /// Every role, in the order they are offered.
    pub const ALL: [Role; 9] = [
        Role::Text,
        Role::Background,
        Role::Accent,
        Role::Quiet,
        Role::Color1,
        Role::Color2,
        Role::Color3,
        Role::Color4,
        Role::Color5,
    ];

    /// Its name, as files and scripts write it.
    pub fn name(self) -> &'static str {
        match self {
            Role::Text => "text",
            Role::Background => "background",
            Role::Accent => "accent",
            Role::Quiet => "quiet",
            Role::Color1 => "color1",
            Role::Color2 => "color2",
            Role::Color3 => "color3",
            Role::Color4 => "color4",
            Role::Color5 => "color5",
        }
    }

    /// Its rank in the palette, from 0; `None` for a role that is not of the palette.
    pub fn in_palette(self) -> Option<usize> {
        let first = Role::ALL.iter().position(|role| *role == Role::Color1)?;
        Role::ALL.iter().position(|role| *role == self)?.checked_sub(first)
    }
}

/// A color of its own, or one of the theme's.
///
/// ```
/// use decker_text::{Color, Paint, Role};
///
/// assert_eq!(Paint::parse("accent"), Some(Paint::Theme(Role::Accent)));
/// let red = Paint::parse("#c00000").unwrap();
/// assert_eq!(red, Paint::from(Color { red: 0xc0, green: 0, blue: 0 }));
/// assert_eq!(red.to_string(), "#c00000");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, schemars::JsonSchema)]
// Written as the color itself (`{"red": …}`) or as the name of the role (`"accent"`).
#[serde(untagged)]
pub enum Paint {
    /// A color of its own.
    Fixed(Color),
    /// The color the theme gives a role.
    Theme(Role),
}

impl Paint {
    /// Reads `#rrggbb` or the name of a role; `None` for anything else.
    pub fn parse(text: &str) -> Option<Paint> {
        let role = Role::ALL.into_iter().find(|role| role.name() == text);
        role.map(Paint::Theme).or_else(|| Color::from_hex(text).map(Paint::Fixed))
    }

    /// The color, when it is one of its own: all there is where no theme gives the others.
    pub fn fixed(self) -> Option<Color> {
        match self {
            Paint::Fixed(color) => Some(color),
            Paint::Theme(_) => None,
        }
    }
}

impl From<Color> for Paint {
    fn from(color: Color) -> Paint {
        Paint::Fixed(color)
    }
}

/// As [`Paint::parse`] reads it.
impl std::fmt::Display for Paint {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Paint::Fixed(color) => out.write_str(&color.to_hex()),
            Paint::Theme(role) => out.write_str(role.name()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_role_is_written_by_its_name() {
        for role in Role::ALL {
            let paint = Paint::Theme(role);
            assert_eq!(Paint::parse(&paint.to_string()), Some(paint));
            assert_eq!(paint.fixed(), None);
        }
        assert_eq!(Paint::parse("Accent"), None);
        assert_eq!((Role::Color3.in_palette(), Role::Quiet.in_palette()), (Some(2), None));
    }
}

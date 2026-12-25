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

/// A color of the theme made lighter or darker, as PowerPoint offers under each of them.
///
/// ```
/// use decker_text::{Role, Tone};
///
/// let light = Tone::parse("accent+40").unwrap();
/// assert_eq!((light.role, light.light), (Role::Accent, 40));
/// assert_eq!(Tone { role: Role::Text, light: -25 }.to_string(), "text-25");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
// Written as one word: a color takes no more room in a file when it is a tone.
#[serde(into = "String", try_from = "String")]
pub struct Tone {
    /// The color it is made from.
    pub role: Role,
    /// How much lighter, in percent of the way to white; negative for darker, of the way to black.
    pub light: i8,
}

impl Tone {
    /// Reads `accent+40` or `accent-25`: from 1 to 99 percent. `None` for anything else.
    pub fn parse(text: &str) -> Option<Tone> {
        let at = text.find(['+', '-'])?;
        let role = Role::ALL.into_iter().find(|role| role.name() == &text[..at])?;
        let digits = &text[at + 1..];
        let plain = !digits.is_empty() && digits.chars().all(|digit| digit.is_ascii_digit());
        let percent: i8 = digits.parse().ok().filter(|percent| plain && (1..=99).contains(percent))?;
        Some(Tone { role, light: if text[at..].starts_with('-') { -percent } else { percent } })
    }
}

/// As [`Tone::parse`] reads it.
impl std::fmt::Display for Tone {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "{}{:+}", self.role.name(), self.light)
    }
}

impl From<Tone> for String {
    fn from(tone: Tone) -> String {
        tone.to_string()
    }
}

impl TryFrom<String> for Tone {
    type Error = String;

    fn try_from(text: String) -> Result<Tone, String> {
        Tone::parse(&text).ok_or_else(|| format!("{text:?} is not a color of the theme"))
    }
}

/// In JSON a tone is a text of a certain form.
impl schemars::JsonSchema for Tone {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Tone".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({ "type": "string", "pattern": "^[a-z]+[1-5]?[+-][0-9]{1,2}$" })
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
/// assert_eq!(Paint::parse("accent+40").unwrap().role(), Some(Role::Accent));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, schemars::JsonSchema)]
// Written as the color itself (`{"red": …}`) or as the name of the role (`"accent"`, `"accent+40"`).
#[serde(untagged)]
pub enum Paint {
    /// A color of its own.
    Fixed(Color),
    /// The color the theme gives a role.
    Theme(Role),
    /// That color made lighter or darker.
    Toned(#[ts(type = "`${Role}${'+' | '-'}${number}`")] Tone),
}

impl Paint {
    /// Reads `#rrggbb`, the name of a role or a [`Tone`]; `None` for anything else.
    pub fn parse(text: &str) -> Option<Paint> {
        let role = Role::ALL.into_iter().find(|role| role.name() == text);
        let themed = role.map(Paint::Theme).or_else(|| Tone::parse(text).map(Paint::Toned));
        themed.or_else(|| Color::from_hex(text).map(Paint::Fixed))
    }

    /// The color, when it is one of its own: all there is where no theme gives the others.
    pub fn fixed(self) -> Option<Color> {
        match self {
            Paint::Fixed(color) => Some(color),
            Paint::Theme(_) | Paint::Toned(_) => None,
        }
    }

    /// The color of the theme it is or is made from; `None` for a color of its own.
    pub fn role(self) -> Option<Role> {
        match self {
            Paint::Fixed(_) => None,
            Paint::Theme(role) | Paint::Toned(Tone { role, .. }) => Some(role),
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
            Paint::Toned(tone) => tone.fmt(out),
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
        for wrong in ["Accent", "accent+", "accent+0", "accent+100", "accent++4", "blue+40", "+40"] {
            assert_eq!(Paint::parse(wrong), None, "{wrong}");
        }
        let tone = Paint::Toned(Tone { role: Role::Color2, light: -50 });
        assert_eq!((tone.to_string().as_str(), Paint::parse("color2-50")), ("color2-50", Some(tone)));
        assert_eq!((Role::Color3.in_palette(), Role::Quiet.in_palette()), (Some(2), None));
    }
}

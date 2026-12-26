//! What a thing is painted with: a color of its own, one of the theme's, or several of them in a gradient.
//!
//! A theme gives a few colors a role: its text, its accent, what is said quietly. A word, a
//! shape or a table painted with a role follows the theme when it changes; painted with a color
//! of its own, it keeps it. Only slides have themes: in a document a role means no color.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::blend::{Blend, Clear, Shade};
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

/// A color of its own, one of the theme's, one that is seen through, or several in a gradient.
///
/// ```
/// use decker_text::{Color, Paint, Role};
///
/// assert_eq!(Paint::parse("accent"), Some(Paint::Theme(Role::Accent)));
/// let red = Paint::parse("#c00000").unwrap();
/// assert_eq!(red, Paint::from(Color { red: 0xc0, green: 0, blue: 0 }));
/// assert_eq!(red.to_string(), "#c00000");
/// assert_eq!(Paint::parse("accent+40").unwrap().role(), Some(Role::Accent));
/// assert_eq!(red.seen_at(30).to_string(), "#c00000/30");
/// assert!(matches!(Paint::parse("accent to #ffffff at 90"), Some(Paint::Blend(_))));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, schemars::JsonSchema)]
// Written as the color itself (`{"red": …}`) or in words: the name of the role (`"accent"`, `"accent+40"`), how much
// of it is seen (`"accent/40"`), the gradient.
#[serde(untagged)]
pub enum Paint {
    /// A color of its own.
    Fixed(Color),
    /// The color the theme gives a role.
    Theme(Role),
    /// That color made lighter or darker.
    Toned(#[ts(type = "`${Role}${'+' | '-'}${number}`")] Tone),
    /// One of these that is seen through.
    Clear(#[ts(type = "`${string}/${number}`")] Clear),
    /// A gradient from one color to another.
    Blend(#[ts(type = "`${string} to ${string}`")] Blend),
}

impl Paint {
    /// Reads `#rrggbb`, the name of a role, a [`Tone`], a [`Clear`] or a [`Blend`]; `None` for anything else.
    pub fn parse(text: &str) -> Option<Paint> {
        let plain = Paint::parse_shade(text).map(Paint::from);
        plain.or_else(|| Clear::parse(text).map(Paint::Clear)).or_else(|| Blend::parse(text).map(Paint::Blend))
    }

    /// Reads one full color.
    pub(crate) fn parse_shade(text: &str) -> Option<Shade> {
        let role = Role::ALL.into_iter().find(|role| role.name() == text);
        let themed = role.map(Shade::Theme).or_else(|| Tone::parse(text).map(Shade::Toned));
        themed.or_else(|| Color::from_hex(text).map(Shade::Fixed))
    }

    /// The color, when it is one of its own, seen through or not: all there is where no theme gives the others.
    pub fn fixed(self) -> Option<Color> {
        match self {
            Paint::Fixed(color) | Paint::Clear(Clear { shade: Shade::Fixed(color), .. }) => Some(color),
            _ => None,
        }
    }

    /// The color of the theme it is or is made from, the first of a gradient that has one; `None` for a color of
    /// its own.
    pub fn role(self) -> Option<Role> {
        match self {
            Paint::Fixed(_) => None,
            Paint::Theme(role) | Paint::Toned(Tone { role, .. }) => Some(role),
            Paint::Clear(clear) => Paint::from(clear.shade).role(),
            Paint::Blend(blend) => blend.stops().iter().find_map(|stop| Paint::from(stop.shade).role()),
        }
    }

    /// Its full color and how much of it is seen, in percent; of a gradient, those of its first color.
    pub fn parts(self) -> (Shade, u8) {
        match self {
            Paint::Fixed(color) => (Shade::Fixed(color), 100),
            Paint::Theme(role) => (Shade::Theme(role), 100),
            Paint::Toned(tone) => (Shade::Toned(tone), 100),
            Paint::Clear(clear) => (clear.shade, clear.seen),
            Paint::Blend(blend) => blend.stops().first().map_or((Shade::Theme(Role::Text), 100), |s| (s.shade, s.seen)),
        }
    }

    /// The same color of which only a part is seen, in percent; all of it from 100 on. A gradient stays as it is.
    #[must_use]
    pub fn seen_at(self, seen: u8) -> Paint {
        match self {
            Paint::Blend(_) => self,
            one if seen >= 100 => one.parts().0.into(),
            one => Paint::Clear(Clear { shade: one.parts().0, seen }),
        }
    }

    /// Whether most of what is under it is hidden by it.
    pub fn hides(self) -> bool {
        match self {
            Paint::Blend(blend) => blend.stops().iter().all(|stop| stop.seen >= 50),
            one => one.parts().1 >= 50,
        }
    }

    /// The same paint with its colors changed, all those of a gradient; how much of each is seen stays.
    #[must_use]
    pub fn map(self, change: impl Fn(Paint) -> Paint) -> Paint {
        match self {
            Paint::Clear(clear) => change(clear.shade.into()).seen_at(clear.seen),
            Paint::Blend(blend) => Paint::Blend(blend.map(change)),
            one => change(one),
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
            Paint::Clear(clear) => clear.fmt(out),
            Paint::Blend(blend) => blend.fmt(out),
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
        let blend = Paint::parse("#ffffff to accent-25 at 45").expect("a gradient");
        assert_eq!(
            (blend.to_string().as_str(), blend.role(), blend.fixed()),
            ("#ffffff to accent-25 at 45", Some(Role::Accent), None)
        );
        assert_eq!((Role::Color3.in_palette(), Role::Quiet.in_palette()), (Some(2), None));
    }
}

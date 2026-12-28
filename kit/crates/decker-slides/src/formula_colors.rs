//! The colors of the theme in a formula.
//!
//! Part of a formula can be in a color: `text(fill: #rgb("#c0392b"), x)`. With `#theme.accent` in the place of the
//! color it follows the theme, as a shape painted with a role does. Typst knows no `theme` in a formula: whoever
//! draws writes the color in its place, with those of all else ([`Slide::painted`](crate::Slide::painted)).

use std::borrow::Cow;

use decker_text::{Paint, Role};

use crate::colors::Colors;

/// What a color of the theme starts with in a formula.
const THEME: &str = "theme.";

/// Whether a character can be in a name of Typst.
fn in_name(character: char) -> bool {
    character.is_alphanumeric() || character == '_' || character == '-'
}

/// Calls `see` for every color of the theme in a formula, and gives the formula as it is after that; `None` when it
/// has none, or when none changed. What a formula cannot have (a gradient) leaves it as it was.
pub(crate) fn each_paint(source: &str, see: &mut dyn FnMut(&mut Paint)) -> Option<String> {
    let mut out = String::new();
    let mut rest = source;
    let mut changed = false;
    while let Some(at) = rest.find(THEME) {
        let (before, name) = (&rest[..at], &rest[at + THEME.len()..]);
        let length = name.find(|character| !in_name(character)).unwrap_or(name.len());
        let role = Role::ALL.into_iter().find(|role| role.name() == &name[..length]);
        let starts = !before.ends_with(|last| in_name(last) || last == '.');
        out.push_str(before);
        let written = role.filter(|_| starts).and_then(|role| {
            let mut paint = Paint::Theme(role);
            see(&mut paint);
            match paint {
                Paint::Theme(other) if other == role => None,
                Paint::Theme(other) => Some(format!("{THEME}{}", other.name())),
                Paint::Fixed(color) => Some(format!("rgb(\"{}\")", color.to_hex())),
                _ => None,
            }
        });
        changed |= written.is_some();
        match written {
            Some(written) => out.push_str(&written),
            None => out.push_str(&rest[at..at + THEME.len() + length]),
        }
        rest = &name[length..];
    }
    changed.then(|| out + rest)
}

impl Colors {
    /// A formula with the colors in the place of the roles.
    ///
    /// ```
    /// use decker_slides::{Colors, Style};
    ///
    /// let colors = Colors::of(&Style::default(), None);
    /// assert_eq!(colors.in_formula("a + text(fill: #theme.text, b)"), "a + text(fill: #rgb(\"#000000\"), b)");
    /// ```
    pub fn in_formula<'s>(&self, source: &'s str) -> Cow<'s, str> {
        each_paint(source, &mut |paint| *paint = self.settled(*paint)).map_or(Cow::Borrowed(source), Cow::Owned)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_colors_of_the_theme_are_changed() {
        let colors = Colors::of(&crate::Style::default(), None);
        let source = "text(fill: #theme.accent, x) + #text(fill: theme.color1.lighten(20%), $y$)";
        let painted = "text(fill: #rgb(\"#1f4e8c\"), x) + #text(fill: rgb(\"#1f4e8c\").lighten(20%), $y$)";
        assert_eq!(colors.in_formula(source), painted);
        for other in ["x^2", "#mytheme.accent", "#a.theme.accent", "#theme.accents", "#theme.other", "theme."] {
            assert_eq!(colors.in_formula(other), other);
        }
    }
}

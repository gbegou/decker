//! The style of characters: bold, italic, color and the rest.
//!
//! A [`CharStyle`] is what an element of a text has, all of it; a [`StyleChange`] is what a button
//! does to it, one thing at a time, so that making a stretch bold leaves the colors in it alone.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::paint::Paint;

/// A color, as its red, green and blue parts, each from 0 to 255.
///
/// ```
/// use decker_text::Color;
///
/// let red = Color::from_hex("#c00000").unwrap();
/// assert_eq!(red, Color { red: 0xc0, green: 0, blue: 0 });
/// assert_eq!(red.to_hex(), "#c00000");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Color {
    /// The red part.
    pub red: u8,
    /// The green part.
    pub green: u8,
    /// The blue part.
    pub blue: u8,
}

impl Color {
    /// Reads a color written as `#rrggbb` (six hexadecimal digits). Gives `None` for
    /// anything else.
    pub fn from_hex(text: &str) -> Option<Color> {
        let digits = text.strip_prefix('#')?;
        if digits.len() != 6 || !digits.is_ascii() {
            return None;
        }
        // `from_str_radix(…, 16)` reads a number in base 16; `.ok()?` gives up with `None`
        // if the two characters are not hexadecimal digits.
        let part = |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).ok();
        Some(Color { red: part(0)?, green: part(2)?, blue: part(4)? })
    }

    /// Writes the color as `#rrggbb`, in lower case.
    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.red, self.green, self.blue)
    }
}

/// Whether characters sit on the line, above it or below it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum Script {
    /// On the line: ordinary text.
    #[default]
    Normal,
    /// Raised and smaller, as the 2 of m².
    Superscript,
    /// Lowered and smaller, as the 2 of H₂O.
    Subscript,
}

/// The style of the characters of a run of text.
///
/// The default value is plain text: every switch off, no color, no style, no link. A style
/// is built from it by setting what differs; `..CharStyle::default()` means "and the rest
/// as in the default":
///
/// ```
/// use decker_text::CharStyle;
///
/// let bold = CharStyle { bold: true, ..CharStyle::default() };
/// assert!(bold.bold && !bold.italic);
/// assert!(CharStyle::default().is_plain());
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct CharStyle {
    /// Set in the bold face of the font.
    pub bold: bool,
    /// Set in the italic face of the font.
    pub italic: bool,
    /// Underlined.
    pub underline: bool,
    /// Struck through.
    pub strike: bool,
    /// Small capitals.
    pub small_caps: bool,
    /// Code: set in the monospaced font, as the name of a function.
    pub code: bool,
    /// On the line, raised or lowered.
    pub script: Script,
    /// The color of the characters; `None` is the color of the text around.
    pub color: Option<Paint>,
    /// The color behind the characters, as a highlighter's; `None` is no highlight.
    pub highlight: Option<Paint>,
    /// The name of a character style of the document ("Keyword", "Species"), whose style is
    /// defined once in the layout; `None` is no named style.
    pub named: Option<String>,
    /// The address the characters link to; `None` is not a link.
    ///
    /// A link is a property of characters, like bold, and not an element around them: the
    /// caret moves through a link as through any text, and a link can be bold in part.
    pub link: Option<String>,
    /// The language of the characters as a tag (`fr`, `en-GB`), or `zxx` for "no language,
    /// do not check"; `None` is the language of the block, else of the document.
    ///
    /// Like a link it is not a style: clearing the formatting keeps it.
    pub language: Option<String>,
    /// The attributes decker does not know, as they are written: `.pts` for `[2 points]{.pts}`. They change nothing on
    /// the pages. They are kept, for the program or the newer decker that wrote them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub unread: Option<String>,
}

impl CharStyle {
    /// Whether this is plain text: the default style.
    pub fn is_plain(&self) -> bool {
        *self == CharStyle::default()
    }

    /// The style after a change.
    pub fn with(&self, change: &StyleChange) -> CharStyle {
        // `clone()` makes a copy to modify; `self` is only borrowed and stays as it was.
        let mut style = self.clone();
        match change {
            StyleChange::Bold(on) => style.bold = *on,
            StyleChange::Italic(on) => style.italic = *on,
            StyleChange::Underline(on) => style.underline = *on,
            StyleChange::Strike(on) => style.strike = *on,
            StyleChange::SmallCaps(on) => style.small_caps = *on,
            StyleChange::Code(on) => style.code = *on,
            StyleChange::Script(script) => style.script = *script,
            StyleChange::Color(color) => style.color = *color,
            StyleChange::Highlight(color) => style.highlight = *color,
            StyleChange::Named(name) => style.named = name.clone(),
            StyleChange::Link(target) => style.link = target.clone(),
            StyleChange::Language(tag) => style.language = tag.clone(),
            // A link and a language are not styles: clearing the formatting keeps them.
            StyleChange::Clear => {
                style = CharStyle { link: style.link, language: style.language, ..CharStyle::default() }
            }
            StyleChange::Toggle(_) => style = self.with(&change.settled(self)),
        }
        style
    }
}

/// One change to a character style: what a button of the toolbar does to the selection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum StyleChange {
    /// Sets or removes bold.
    Bold(bool),
    /// Sets or removes italic.
    Italic(bool),
    /// Sets or removes the underline.
    Underline(bool),
    /// Sets or removes the strike.
    Strike(bool),
    /// Sets or removes small capitals.
    SmallCaps(bool),
    /// Sets or removes the code style.
    Code(bool),
    /// Puts the characters on the line, above or below.
    Script(Script),
    /// Sets the color, or removes it with `None`.
    Color(Option<Paint>),
    /// Sets the highlight, or removes it with `None`.
    Highlight(Option<Paint>),
    /// Sets the named style, or removes it with `None`.
    Named(Option<String>),
    /// Makes the characters a link to this address, or removes the link with `None`.
    Link(Option<String>),
    /// Sets the language of the characters (a tag such as `fr`), or removes it with `None`.
    Language(Option<String>),
    /// Removes all formatting, keeping a link and the language.
    Clear,
    /// Makes the change, or takes it back where the text has it already: what the button of bold and its key do. A
    /// window need not know the style there: it does not, for the words in the elements chosen on a slide.
    Toggle(Box<StyleChange>),
}

impl StyleChange {
    /// The change this one is on characters of a style: a [`StyleChange::Toggle`] on or off, any other as it is. For a
    /// selection it is asked once, of its first character, so that words bold in part become all bold or all plain.
    #[must_use]
    pub fn settled(&self, style: &CharStyle) -> StyleChange {
        /// The value to set, or none when it is the one there.
        fn other<Value: Clone + PartialEq>(now: &Option<Value>, wanted: &Option<Value>) -> Option<Value> {
            wanted.clone().filter(|_| now != wanted)
        }
        let StyleChange::Toggle(change) = self else { return self.clone() };
        match change.as_ref() {
            StyleChange::Bold(_) => StyleChange::Bold(!style.bold),
            StyleChange::Italic(_) => StyleChange::Italic(!style.italic),
            StyleChange::Underline(_) => StyleChange::Underline(!style.underline),
            StyleChange::Strike(_) => StyleChange::Strike(!style.strike),
            StyleChange::SmallCaps(_) => StyleChange::SmallCaps(!style.small_caps),
            StyleChange::Code(_) => StyleChange::Code(!style.code),
            StyleChange::Script(script) if style.script == *script => StyleChange::Script(Script::Normal),
            // Whatever the color of a highlight, the button takes it away.
            StyleChange::Highlight(color) => StyleChange::Highlight(color.filter(|_| style.highlight.is_none())),
            StyleChange::Color(color) => StyleChange::Color(other(&style.color, color)),
            StyleChange::Named(name) => StyleChange::Named(other(&style.named, name)),
            StyleChange::Link(target) => StyleChange::Link(other(&style.link, target)),
            StyleChange::Language(tag) => StyleChange::Language(other(&style.language, tag)),
            StyleChange::Toggle(_) => change.settled(style),
            StyleChange::Script(_) | StyleChange::Clear => (**change).clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_color_is_read_from_six_hexadecimal_digits_only() {
        assert_eq!(Color::from_hex("#0a1B2c"), Some(Color { red: 10, green: 27, blue: 44 }));
        for wrong in ["0a1b2c", "#abc", "#0a1b2g", "#0a1b2c0", "#é1b2c", ""] {
            assert_eq!(Color::from_hex(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_change_touches_one_property() {
        let style = CharStyle { italic: true, ..CharStyle::default() };
        let bold = style.with(&StyleChange::Bold(true));
        assert!(bold.bold && bold.italic);
        assert_eq!(bold.with(&StyleChange::Bold(false)), style);
    }

    #[test]
    fn a_change_toggled_twice_is_taken_back() {
        let yellow = Some(Paint::Fixed(Color { red: 255, green: 255, blue: 0 }));
        let changes = [
            StyleChange::Bold(true),
            StyleChange::Italic(true),
            StyleChange::Underline(true),
            StyleChange::Strike(true),
            StyleChange::SmallCaps(true),
            StyleChange::Code(true),
            StyleChange::Script(Script::Superscript),
            StyleChange::Color(yellow),
            StyleChange::Highlight(yellow),
            StyleChange::Named(Some("Species".into())),
            StyleChange::Link(Some("https://typst.app".into())),
            StyleChange::Language(Some("fr".into())),
        ];
        for change in changes {
            let toggled = StyleChange::Toggle(Box::new(change.clone()));
            let on = CharStyle::default().with(&toggled);
            assert_eq!(on, CharStyle::default().with(&change), "{change:?} on");
            assert_eq!(on.with(&toggled), CharStyle::default(), "{change:?} off");
        }
        let raised = CharStyle { script: Script::Superscript, ..CharStyle::default() };
        let lowered = StyleChange::Toggle(Box::new(StyleChange::Script(Script::Subscript)));
        assert_eq!(raised.with(&lowered).script, Script::Subscript);
    }

    #[test]
    fn clearing_the_formatting_keeps_the_link() {
        let style = CharStyle { bold: true, link: Some("https://typst.app".into()), ..CharStyle::default() };
        let cleared = style.with(&StyleChange::Clear);
        assert_eq!(cleared, CharStyle { link: Some("https://typst.app".into()), ..CharStyle::default() });
    }

    #[test]
    fn clearing_the_formatting_keeps_the_language() {
        let style = CharStyle { bold: true, ..CharStyle::default() }.with(&StyleChange::Language(Some("fr".into())));
        let cleared = style.with(&StyleChange::Clear);
        assert_eq!(cleared.language.as_deref(), Some("fr"));
        assert!(!cleared.bold);
        assert_eq!(cleared.with(&StyleChange::Language(None)), CharStyle::default());
    }
}

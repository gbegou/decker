//! Attributes: the `{#label .class key="value"}` that follows a bracketed span in a text,
//! and that blocks carry in the file of a document.
//!
//! They are read without judging: an attribute nobody knows is kept in [`Attrs`], and whoever asks
//! decides what to do with it.

/// Attributes in pandoc's syntax: an identifier (`#fig:tank`), classes (`.underline`) and
/// named values (`color="#c00000"`).
///
/// ```
/// use decker_text::markdown::Attrs;
///
/// let attrs = Attrs::parse(r#"#fig:tank .wide width="60%""#);
/// assert_eq!(attrs.id.as_deref(), Some("fig:tank"));
/// assert!(attrs.has("wide"));
/// assert_eq!(attrs.get("width"), Some("60%"));
/// assert_eq!(attrs.write(), r#"{#fig:tank .wide width="60%"}"#);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Attrs {
    /// The identifier, without its `#`: the label of a block.
    pub id: Option<String>,
    /// The classes, without their dot, in the order written.
    pub classes: Vec<String>,
    /// The named values, in the order written.
    pub pairs: Vec<(String, String)>,
}

impl Attrs {
    /// Whether there is no attribute at all.
    pub fn is_empty(&self) -> bool {
        self.id.is_none() && self.classes.is_empty() && self.pairs.is_empty()
    }

    /// Whether a class is present.
    pub fn has(&self, class: &str) -> bool {
        self.classes.iter().any(|own| own == class)
    }

    /// The value of a name, when it is given.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.pairs.iter().find(|(own, _)| own == name).map(|(_, value)| value.as_str())
    }

    /// Adds a class.
    pub fn class(&mut self, class: &str) {
        self.classes.push(class.to_string());
    }

    /// Adds a named value, in the place of the one the name has.
    pub fn pair(&mut self, name: &str, value: &str) {
        self.pairs.retain(|(own, _)| own != name);
        self.pairs.push((name.to_string(), value.to_string()));
    }

    /// Writes the attributes with their braces: `{#fig:tank .wide width="60%"}`.
    pub fn write(&self) -> String {
        format!("{{{}}}", self.inside())
    }

    /// Writes the attributes without their braces.
    pub fn inside(&self) -> String {
        let mut parts: Vec<String> = self.id.iter().map(|id| format!("#{id}")).collect();
        parts.extend(self.classes.iter().map(|class| format!(".{class}")));
        for (name, value) in &self.pairs {
            // Inside the quotes, a quote and a backslash are written with a backslash.
            let quoted = value.replace('\\', "\\\\").replace('"', "\\\"");
            parts.push(format!("{name}=\"{quoted}\""));
        }
        parts.join(" ")
    }

    /// What is left of the attributes without the classes and the names in `known`, as it is written between
    /// braces; `None` when nothing is. The identifier is not looked at.
    ///
    /// ```
    /// use decker_text::markdown::Attrs;
    ///
    /// let attrs = Attrs::parse(r#".underline .pts level="3""#);
    /// assert_eq!(attrs.others(&["underline"]).as_deref(), Some(r#".pts level="3""#));
    /// assert_eq!(attrs.others(&["underline", "pts", "level"]), None);
    /// ```
    pub fn others(&self, known: &[&str]) -> Option<String> {
        let mut others = Attrs { id: None, ..self.clone() };
        others.classes.retain(|class| !known.contains(&class.as_str()));
        others.pairs.retain(|(name, _)| !known.contains(&name.as_str()));
        (!others.is_empty()).then(|| others.inside())
    }

    /// Adds what is written between braces, without what is there already.
    pub fn add(&mut self, inside: &str) {
        let more = Attrs::parse(inside);
        self.id = self.id.take().or(more.id);
        for class in more.classes {
            if !self.has(&class) {
                self.classes.push(class);
            }
        }
        for (name, value) in more.pairs {
            if self.get(&name).is_none() {
                self.pairs.push((name, value));
            }
        }
    }

    /// Reads attributes from the text between the braces.
    pub fn parse(inside: &str) -> Attrs {
        Attrs::read(&inside.chars().collect::<Vec<_>>())
    }

    /// Reads attributes from the characters between the braces.
    ///
    /// Reading is forgiving: a bare word counts as a class (`{underline}` is read as
    /// `{.underline}`, and pandoc's `{-}` as the class `-`), and a value may come without
    /// quotes when it has no space.
    pub fn read(inside: &[char]) -> Attrs {
        let mut attrs = Attrs::default();
        let mut at = 0;
        while at < inside.len() {
            if inside[at].is_whitespace() {
                at += 1;
                continue;
            }
            let (word, after) = read_word(inside, at);
            at = after;
            if inside.get(at) == Some(&'=') {
                let (value, after) = read_value(inside, at + 1);
                at = after;
                attrs.pairs.push((word, value));
            } else if let Some(class) = word.strip_prefix('.') {
                attrs.class(class);
            } else if let Some(id) = word.strip_prefix('#') {
                attrs.id = Some(id.to_string());
            } else if !word.is_empty() {
                attrs.class(&word);
            }
        }
        attrs
    }
}

/// Reads a word: everything up to a space or an equals sign. Gives the word and the place
/// after it. A word is never empty unless it starts at an equals sign, which is then
/// stepped over by the caller's value reading.
fn read_word(inside: &[char], start: usize) -> (String, usize) {
    let mut at = start;
    while at < inside.len() && !inside[at].is_whitespace() && inside[at] != '=' {
        at += 1;
    }
    (inside[start..at].iter().collect(), at)
}

/// Reads a value, in quotes or not. Gives the value and the place after it.
fn read_value(inside: &[char], start: usize) -> (String, usize) {
    if inside.get(start) != Some(&'"') {
        let mut at = start;
        while at < inside.len() && !inside[at].is_whitespace() {
            at += 1;
        }
        // An unquoted value always makes progress, even when empty (`key=`), because the
        // equals sign before it was consumed.
        return (inside[start..at].iter().collect(), at);
    }
    let mut value = String::new();
    let mut at = start + 1;
    while at < inside.len() && inside[at] != '"' {
        // A backslash gives the next character as it is.
        if inside[at] == '\\' && at + 1 < inside.len() {
            at += 1;
        }
        value.push(inside[at]);
        at += 1;
    }
    (value, at + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads attributes from a text.
    fn read(text: &str) -> Attrs {
        Attrs::parse(text)
    }

    #[test]
    fn attributes_are_written_as_they_are_read() {
        let mut attrs = Attrs::default();
        attrs.class("insertion");
        attrs.pair("author", "Ana \"the\" Ruiz\\");
        let written = attrs.write();
        assert_eq!(written, r#"{.insertion author="Ana \"the\" Ruiz\\"}"#);
        assert_eq!(read(&written[1..written.len() - 1]), attrs);
    }

    #[test]
    fn reading_is_forgiving() {
        let attrs = read(r#"underline  #id .mark color=#c00000 empty= last="a b""#);
        assert_eq!(attrs.classes, ["underline", "mark"]);
        assert_eq!(attrs.id.as_deref(), Some("id"));
        assert_eq!(attrs.get("color"), Some("#c00000"));
        assert_eq!(attrs.get("empty"), Some(""));
        assert_eq!(attrs.get("last"), Some("a b"));
        assert!(read("").is_empty() && read("  ").is_empty());
    }

    #[test]
    fn a_quote_left_open_takes_the_rest() {
        assert_eq!(read(r#"a="b c"#).get("a"), Some("b c"));
    }
}

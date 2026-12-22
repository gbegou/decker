//! Which language's text a place of a document takes.
//!
//! A notation is used in a formula, an acronym in a line; the place has a language (that
//! of its run, else of its block, else of the document) written as a tag with its region
//! (`fr-CA`, `en-GB`). The set has texts for its own languages (`en`, `fr`, `pt-BR`).
//! [`NotationSet::language_at`] matches the two: the tag itself, else its language
//! without the region, else the document's language matched the same way, else the
//! default language of the file. Every output asks it, so that a French passage of an
//! English document prints the French symbol whatever the format.

use super::model::{Notation, NotationSet, Rendered, Translated};
use super::names::flat_name;
use super::references::next_reference;

impl NotationSet {
    /// The language of the set a tag matches: the tag itself (case aside), else its
    /// language without the region (`fr` for `fr-CA`). `None` when the set has neither.
    ///
    /// ```
    /// use decker_science::NotationSet;
    ///
    /// let set = NotationSet::from_toml("languages = ['en', 'fr', 'pt-BR']\n")?;
    /// assert_eq!(set.language_of("fr-CA"), Some("fr"));
    /// assert_eq!(set.language_of("pt-br"), Some("pt-BR"));
    /// assert_eq!(set.language_of("pt"), None);
    /// # Ok::<(), decker_science::NotationError>(())
    /// ```
    pub fn language_of(&self, tag: &str) -> Option<&str> {
        let find = |wanted: &str| self.languages.iter().find(|one| one.eq_ignore_ascii_case(wanted));
        let primary = tag.split(['-', '_']).next().unwrap_or(tag);
        find(tag).or_else(|| find(primary)).map(String::as_str)
    }

    /// The language of the set a place takes: that of the place (`place`, `None` when it
    /// has none of its own), else the document's (`document`), else the default language
    /// of the file.
    pub fn language_at<'a>(&'a self, place: Option<&str>, document: &str) -> &'a str {
        place
            .and_then(|tag| self.language_of(tag))
            .or_else(|| self.language_of(document))
            .unwrap_or_else(|| self.default_language())
    }

    /// A translated text in `language` (one of the set's), else in the default one.
    pub fn text_in<'a>(&self, text: &'a Translated, language: &str) -> Option<&'a Rendered> {
        text.resolve(language, self.default_language())
    }

    /// The languages of the set in which `text` reads differently from `language`, each
    /// with its text: what a place in one of them prints instead. Empty when the text is
    /// the same in every language, which is the usual case.
    pub fn other_texts<'a>(&'a self, text: &'a Translated, language: &str) -> Vec<(&'a str, &'a Rendered)> {
        let here = self.text_in(text, language);
        let mut out = Vec::new();
        for other in &self.languages {
            if let Some(found) = self.text_in(text, other) {
                if other != language && Some(found) != here {
                    out.push((other.as_str(), found));
                }
            }
        }
        out
    }

    /// The names of the notations whose symbol differs between two languages of the set:
    /// those a place in `place` cannot take from the definitions written for `document`.
    pub fn differing(&self, place: &str, document: &str) -> Vec<&Notation> {
        if place == document {
            return Vec::new();
        }
        self.notations
            .iter()
            .filter(|notation| self.text_in(&notation.symbol, place) != self.text_in(&notation.symbol, document))
            .collect()
    }

    /// The LaTeX of a notation's symbol in `language`, its style applied (`\vect{u}`) and
    /// its references written as commands (`{\delta}`, `\norm`), as the body of the
    /// command `NotationSet::to_latex` defines for it. `#1`… stay for the arguments.
    pub fn latex_symbol(&self, notation: &Notation, language: &str) -> String {
        let body = self.text_in(&notation.symbol, language).map(|found| found.latex.as_str()).unwrap_or_default();
        let body = latex_references(self, body);
        if notation.style.is_empty() {
            body
        } else {
            format!("\\{}{{{body}}}", flat_name(&notation.style))
        }
    }
}

/// `text` (LaTeX) with its references `@{name}` written as commands: `{\delta}`, or
/// `\norm` for one that takes arguments (they follow it in the text).
pub(super) fn latex_references(set: &NotationSet, text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, name, after)) = next_reference(rest) {
        out.push_str(before);
        rest = after;
        let flat = flat_name(name);
        if set.item(name).is_some_and(|item| item.takes_arguments()) {
            out.push('\\');
            out.push_str(&flat);
        } else {
            out.push_str(&format!("{{\\{flat}}}"));
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use crate::NotationSet;

    /// A set in English and French whose Mach number differs and whose velocity does not.
    fn set() -> NotationSet {
        NotationSet::from_toml(
            "languages = ['en', 'fr']\n[notations.mach]\nsymbol = { en = 'Ma', fr = 'M' }\n[notations.velocity]\nsymbol = 'u'\n",
        )
        .expect("a valid set")
    }

    #[test]
    fn a_place_takes_its_own_language_then_the_document_s_then_the_default() {
        let set = set();
        assert_eq!(set.language_at(Some("fr-CA"), "en-GB"), "fr");
        assert_eq!(set.language_at(None, "fr"), "fr");
        assert_eq!(set.language_at(Some("de"), "fr"), "fr", "a language the set lacks: the document's");
        assert_eq!(set.language_at(Some("de"), "it"), "en", "neither: the default of the file");
    }

    #[test]
    fn only_the_texts_that_differ_are_named() {
        let set = set();
        let names: Vec<&str> = set.differing("fr", "en").iter().map(|n| n.name.as_str()).collect();
        assert_eq!(names, ["mach"]);
        assert!(set.differing("en", "en").is_empty());
        let mach = &set.notations[0];
        let others = set.other_texts(&mach.symbol, "en");
        assert_eq!(others.len(), 1);
        assert_eq!((others[0].0, others[0].1.typst.as_str()), ("fr", "M"));
        assert!(set.other_texts(&set.notations[1].symbol, "en").is_empty());
    }
}

//! How a sentence says its cross-references, in the languages that have a rule for it
//! ([`decker_layout::SaidReferences`]).
//!
//! French writes "la figure 3", with a capital only where a sentence starts, and "l’équation (1)" where the person
//! typed "la" before the reference: they cannot know the word that decker prints there. The text of the document is
//! not changed: whoever prints it asks here what to print, letter for letter.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use decker_layout::{words, SaidReferences};
use decker_text::{InlineKind, Reference, ReferenceForm, Text};

/// What stands for a formula or a citation among the letters before a reference.
const ATOM: char = '\u{fffc}';

/// How one reference is said.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Said {
    /// Whether its word is in small letters.
    pub is_lower: bool,
    /// What is printed before its word: `l’`, or nothing.
    pub article: &'static str,
}

impl Said {
    /// The word of a reference as it is said: `l’équation` for `Équation`.
    pub fn word(&self, word: &str) -> String {
        format!("{}{}", self.article, if self.is_lower { word.to_lowercase() } else { word.to_string() })
    }

    /// The same for a whole reference, `Équation (1)`: the letters of its number stay as they are.
    pub fn reference(&self, printed: &str) -> String {
        // A space that is never cut is between the word and the number. Without one, there is no word.
        match printed.split_once('\u{a0}') {
            Some((word, number)) => format!("{}\u{a0}{number}", self.word(word)),
            None => printed.to_string(),
        }
    }
}

/// What the references of a text change in how it is printed. Places are those of the text.
#[derive(Debug, Clone, Default)]
pub struct InSentence {
    /// How each reference is said, by its place; those that are not here keep the word of their thing.
    references: BTreeMap<usize, Said>,
    /// The places of the vowels that give way to an apostrophe, with the space after them: "la équation".
    elided: BTreeSet<usize>,
}

impl InSentence {
    /// Looks at a text in `language`. `word_of` gives the word that the reference prints in a language, `Équation`.
    pub fn of(text: &Text, language: &str, word_of: impl Fn(&Reference, &str) -> Option<String>) -> InSentence {
        let mut found = InSentence::default();
        let is_full = |kind: &InlineKind| matches!(kind, InlineKind::Reference(one) if one.form == ReferenceForm::Full);
        if !text.inlines().iter().any(|inline| is_full(&inline.kind)) {
            return found;
        }
        // The letters so far, with their places.
        let mut before: Vec<(usize, char)> = Vec::new();
        let mut at = 0;
        for (inline, own) in text.inlines().iter().zip(text.languages()) {
            match &inline.kind {
                InlineKind::Run(run) => before.extend(run.text.chars().enumerate().map(|(rank, c)| (at + rank, c))),
                InlineKind::Reference(reference) if reference.form == ReferenceForm::Full => {
                    let language = own.unwrap_or(language);
                    if let Some(rule) = &words(language).said_references {
                        let word = || word_of(reference, language);
                        found.reference(rule, &before, at, word);
                    }
                    before.push((at, ATOM));
                }
                // A note prints its mark after the full stop, a mark of the index prints nothing.
                InlineKind::Note(_) | InlineKind::IndexMark(_) => {}
                InlineKind::LineBreak => before.push((at, ' ')),
                _ => before.push((at, ATOM)),
            }
            at += inline.len();
        }
        found
    }

    /// Notes how the reference at the place `at` is said after these letters.
    fn reference(
        &mut self,
        rule: &'static SaidReferences,
        before: &[(usize, char)],
        at: usize,
        word: impl Fn() -> Option<String>,
    ) {
        let letters: String = before.iter().map(|(_, letter)| letter).collect();
        let mut said = Said { is_lower: !starts_sentence(&letters, &rule.abbreviations), article: "" };
        // Only after one of these little words does the first letter of the next one matter.
        let little = letters.strip_suffix(' ').and_then(|kept| kept.rsplit([' ', '\u{a0}', '(', '\n']).next());
        let little = little.map(str::to_lowercase).unwrap_or_default();
        let (elided, takes) = (rule.elided.contains(&little), rule.takes_article.contains(&little));
        if (elided || takes) && word().is_some_and(|word| starts_with_vowel(&word)) {
            if elided {
                // The vowel is the letter before the space.
                self.elided.extend(before.len().checked_sub(2).map(|rank| before[rank].0));
            } else {
                said.article = &rule.article;
            }
        }
        self.references.insert(at, said);
    }

    /// How the reference at this place is said; `None` when it says the word of its thing as it is.
    pub fn said(&self, at: usize) -> Option<&Said> {
        self.references.get(&at)
    }

    /// The letters of a run that starts at the place `start`, with the apostrophes. `filler` is put in the place of
    /// the space after one: nothing, or a letter that prints nothing where each place has to keep its letter.
    pub fn letters<'t>(&self, run: &'t str, start: usize, filler: &str) -> Cow<'t, str> {
        if self.elided.is_empty() {
            return Cow::Borrowed(run);
        }
        let mut out = String::with_capacity(run.len() + 4);
        for (place, letter) in (start..).zip(run.chars()) {
            if self.elided.contains(&place) {
                out.push('’');
            } else if place.checked_sub(1).is_some_and(|last| self.elided.contains(&last)) {
                out.push_str(filler);
            } else {
                out.push(letter);
            }
        }
        Cow::Owned(out)
    }
}

/// Whether what comes after these letters starts a sentence. A full stop after one of the `abbreviations`, or after
/// the first letter of a name, ends none.
fn starts_sentence(before: &str, abbreviations: &[String]) -> bool {
    let around = |letter: char| letter.is_whitespace() || "«»“”\"'’()[]".contains(letter);
    let before = before.trim_end_matches(around);
    let Some(last) = before.chars().next_back() else { return true };
    if last != '.' {
        return matches!(last, '!' | '?' | '…');
    }
    let word = before.trim_end_matches('.').rsplit(|c: char| around(c) || c == '.').next().unwrap_or_default();
    let is_initial = word.chars().count() == 1 && word.chars().all(char::is_uppercase);
    !is_initial && !abbreviations.contains(&word.to_lowercase())
}

/// Whether a word starts with a vowel, with an accent or without.
fn starts_with_vowel(word: &str) -> bool {
    word.to_lowercase().starts_with(|letter: char| "aàâäeéèêëiîïoôöuùûüœæ".contains(letter))
}

#[cfg(test)]
mod tests {
    use decker_text::markdown::{self, Names};

    use super::*;

    /// A text as it is printed, with `Équation 1` for `@eq:a` and `Section 2` for `@sec:b`.
    fn printed(source: &str, language: &str) -> String {
        let text = markdown::read(source, &Names::default());
        let word = |reference: &Reference| if reference.label == "eq:a" { "Équation" } else { "Section" };
        let found = InSentence::of(&text, language, |reference, _| Some(word(reference).to_string()));
        let (mut out, mut at) = (String::new(), 0);
        for inline in text.inlines() {
            match &inline.kind {
                InlineKind::Run(run) => out.push_str(&found.letters(&run.text, at, "")),
                InlineKind::Reference(one) => {
                    let whole = format!("{}\u{a0}A", word(one));
                    out.push_str(&found.said(at).map_or(whole.clone(), |said| said.reference(&whole)));
                }
                _ => {}
            }
            at += inline.len();
        }
        out.replace('\u{a0}', " ")
    }

    #[test]
    fn french_has_a_capital_where_a_sentence_starts_only() {
        assert_eq!(printed("La @sec:b suit. @sec:b aussi.", "fr"), "La section A suit. Section A aussi.");
        assert_eq!(printed("(@sec:b) et (voir @sec:b)", "fr-CA"), "(Section A) et (voir section A)");
        assert_eq!(printed("Vrai ? « @sec:b »", "fr"), "Vrai ? « Section A »");
        assert_eq!(printed("Fin.^[Une note.] @sec:b", "fr"), "Fin. Section A");
        assert_eq!(
            printed("Voir cf. @sec:b et J. @sec:b, $x$ @sec:b", "fr"),
            "Voir cf. section A et J. section A,  section A"
        );
    }

    #[test]
    fn french_elides_the_article_before_a_vowel() {
        assert_eq!(printed("la @eq:a, La **la** @eq:a", "fr"), "l’équation A, La l’équation A");
        assert_eq!(printed("de la @eq:a et de @eq:a", "fr"), "de l’équation A et de l’équation A");
        assert_eq!(printed("La @eq:a dit", "fr"), "L’équation A dit");
        // Not before a consonant, nor after a word that only ends so.
        assert_eq!(printed("de @sec:b, voila @eq:a, l'@eq:a", "fr"), "de section A, voila équation A, l'équation A");
    }

    #[test]
    fn other_languages_keep_their_words() {
        assert_eq!(printed("see @sec:b of @eq:a", "en"), "see Section A of Équation A");
        assert_eq!(printed("la @eq:a", "es"), "la Équation A");
    }
}

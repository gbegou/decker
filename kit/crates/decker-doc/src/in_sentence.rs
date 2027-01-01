//! How a sentence says its cross-references, in the languages that have a rule for it
//! ([`decker_layout::Sentence`]).
//!
//! French writes "la figure 3", with a capital only where a sentence starts, and "l’équation (1)" where the person
//! typed "la" before the reference: they cannot know the word that decker prints there. The text of the document is
//! not changed: whoever prints it asks here what to print, letter for letter.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use decker_layout::{ResolvedLayout, Sentence};
use decker_text::{InlineKind, Text};

use crate::reference::{pieces, Piece, TargetOf};

/// What stands for a formula or a citation among the letters before a reference.
const ATOM: char = '\u{fffc}';

/// What the references of a text change in how it is printed. Places are those of the text.
#[derive(Debug, Clone, Default)]
pub struct InSentence {
    /// What each reference prints, by its place.
    references: BTreeMap<usize, Vec<Piece>>,
    /// The places of the vowels that give way to an apostrophe, with the space after them: "la équation".
    elided: BTreeSet<usize>,
}

impl InSentence {
    /// Looks at a text in `language`, in a document that has this layout. `target_of` finds what a label stands for.
    pub fn of<'t>(text: &'t Text, language: &str, target_of: &TargetOf<'t>, layout: &ResolvedLayout) -> InSentence {
        let mut found = InSentence::default();
        if !text.inlines().iter().any(|inline| matches!(inline.kind, InlineKind::Reference(_))) {
            return found;
        }
        // The layout with the words of each language that the references are in.
        let mut layouts: BTreeMap<&str, ResolvedLayout> = BTreeMap::new();
        // The letters so far, with their places.
        let mut before: Vec<(usize, char)> = Vec::new();
        let mut at = 0;
        for (inline, own) in text.inlines().iter().zip(text.languages()) {
            match &inline.kind {
                InlineKind::Run(run) => before.extend(run.text.chars().enumerate().map(|(rank, c)| (at + rank, c))),
                InlineKind::Reference(reference) => {
                    let language = own.unwrap_or(language);
                    let layout = layouts.entry(language).or_insert_with(|| layout.in_language(language));
                    let letters: String = before.iter().map(|(_, letter)| letter).collect();
                    let sentence = &layout.words.sentence;
                    let starts = starts_sentence(&letters, &sentence.abbreviations);
                    let printed = pieces(reference, target_of, layout, starts);
                    // "les équations (1) et (2)" has no article to change.
                    let is_one = reference.more.is_empty();
                    let printed =
                        if is_one { found.with_article(sentence, &before, &letters, printed) } else { printed };
                    found.references.insert(at, printed);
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

    /// Puts before what a reference prints the article that its first letter asks for, or notes the vowel that gives
    /// way to it. `letters` are those of `before`.
    fn with_article(
        &mut self,
        rule: &Sentence,
        before: &[(usize, char)],
        letters: &str,
        mut printed: Vec<Piece>,
    ) -> Vec<Piece> {
        let is_vowel = matches!(printed.first(), Some(Piece::Place { before, .. }) if starts_with_vowel(before));
        if !is_vowel {
            return printed;
        }
        // Only after one of these little words does the first letter of the next one matter.
        let little = letters.strip_suffix(' ').and_then(|kept| kept.rsplit([' ', '\u{a0}', '(', '\n']).next());
        let little = little.map(str::to_lowercase).unwrap_or_default();
        if rule.elided.contains(&little) {
            // The vowel is the letter before the space.
            self.elided.extend(before.len().checked_sub(2).map(|rank| before[rank].0));
        } else if rule.takes_article.contains(&little) {
            printed.insert(0, Piece::Words(rule.article.clone()));
        }
        printed
    }

    /// What the reference at this place prints; nothing where there is none.
    pub fn pieces(&self, at: usize) -> &[Piece] {
        self.references.get(&at).map_or(&[], Vec::as_slice)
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

/// Whether a word starts with a vowel, with an accent or without, or with the "h" that French and Italian do not say:
/// "l’hypothèse".
fn starts_with_vowel(word: &str) -> bool {
    word.to_lowercase().starts_with(|letter: char| "aàâäeéèêëhiîïoôöuùûüœæ".contains(letter))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    /// A text as it is printed, with an equation, a section and a hypothesis to refer to.
    fn printed(sentence: &str, language: &str) -> String {
        let blocks = "$$ x $$ {#eq:a}\n\n# S {#sec:b}\n\n::: {.hypothesis #th:h}\nX.\n:::";
        let source = format!("+++\nlanguage = \"{language}\"\n+++\n\n{blocks}\n\n{sentence}\n");
        let document = crate::format::read(&source, &BTreeSet::new()).expect("a document");
        let layout = decker_layout::resolve(&document.layout, language);
        let numbers = crate::numbers(&document, &layout);
        let last = document.blocks().last().expect("the sentence");
        let text = last.kind.text(&crate::Part::Body).expect("a text");
        let found = InSentence::of(text, language, &|label| numbers.labels.get(label), &layout);
        let (mut out, mut at) = (String::new(), 0);
        for inline in text.inlines() {
            if let InlineKind::Run(run) = &inline.kind {
                out.push_str(&found.letters(&run.text, at, ""));
            }
            out.push_str(&crate::in_words(found.pieces(at), &numbers.labels, |_| String::from("7")));
            at += inline.len();
        }
        out.replace('\u{a0}', " ")
    }

    #[test]
    fn french_has_a_capital_where_a_sentence_starts_only() {
        assert_eq!(printed("La @sec:b suit. @sec:b aussi.", "fr"), "La section 1 suit. Section 1 aussi.");
        assert_eq!(printed("(@sec:b) et (voir @sec:b)", "fr-CA"), "(Section 1) et (voir section 1)");
        assert_eq!(printed("Vrai ? « @sec:b »", "fr"), "Vrai ? « Section 1 »");
        assert_eq!(printed("Fin.^[Une note.] @sec:b", "fr"), "Fin. Section 1");
        assert_eq!(
            printed("Voir cf. @sec:b et J. @sec:b, $x$ @sec:b", "fr"),
            "Voir cf. section 1 et J. section 1,  section 1"
        );
    }

    #[test]
    fn french_elides_the_article_before_a_vowel() {
        assert_eq!(printed("la @eq:a, La **la** @eq:a", "fr"), "l’équation (1), La l’équation (1)");
        assert_eq!(printed("de la @eq:a et de @eq:a", "fr"), "de l’équation (1) et de l’équation (1)");
        assert_eq!(printed("La @eq:a dit", "fr"), "L’équation (1) dit");
        assert_eq!(printed("la @th:h, la [@eq:a]{.short}", "fr"), "l’hypothèse 1, l’éq. (1)");
        // Not before a consonant or a number, nor after a word that only ends so.
        assert_eq!(printed("de @sec:b, voila @eq:a, la -@eq:a", "fr"), "de section 1, voila équation (1), la 1");
    }

    #[test]
    fn each_language_has_its_own_rule() {
        assert_eq!(printed("see @sec:b of @eq:a", "en"), "see Section 1 of Equation (1)");
        assert_eq!(printed("siehe @sec:b", "de"), "siehe Abschnitt 1");
        assert_eq!(printed("la @eq:a. @sec:b", "es"), "la ecuación (1). Sección 1");
        assert_eq!(printed("della @eq:a e la @sec:b", "it"), "dell’equazione (1) e la sezione 1");
        assert_eq!(printed("na @sec:b", "pt"), "na secção 1");
    }
}

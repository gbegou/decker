//! The translations of one language: finds the sentence an English text was made from.
//!
//! The file has the sentences as they are in the code, with holes: `Could not write {1}: {what}.`.
//! What is around the holes tells which one a text is, and what is in them is translated in turn: a
//! reason, a count. `catalog.ts` does the same in the windows.

use std::cmp::Reverse;

use icu_locale_core::Locale;
use icu_plurals::{PluralCategory, PluralRules};

use crate::po;

/// How deep a sentence may be inside another.
const DEEPEST: usize = 4;

/// Whether a hole can hold a value: `{count}` only holds a number, and `{app}` the name of an app of decker.
/// "{count} pages" is not found in "some pages", nor "About {app}" in a title such as "About tides".
fn holds(hole: &str, value: &str) -> bool {
    match hole {
        "count" => !value.is_empty() && value.bytes().all(|sign| sign.is_ascii_digit()),
        "app" => value.starts_with("decker"),
        _ => true,
    }
}

/// A piece of a sentence.
#[derive(Debug)]
enum Piece {
    /// Words.
    Words(String),
    /// A value, by its name.
    Hole(String),
    /// One of these words, chosen by the number that has this name.
    Choice(String, Vec<String>),
}

/// An English sentence cut at its holes, and its translation.
#[derive(Debug)]
struct Pattern {
    /// What is around the holes: one more than there are holes.
    around: Vec<String>,
    /// The names of the holes.
    holes: Vec<String>,
    /// The translation.
    text: Vec<Piece>,
}

/// The translations of one language.
#[derive(Debug)]
pub struct Catalog {
    /// The sentences, those that say most first: the one a text was made from is the most precise.
    patterns: Vec<Pattern>,
    /// The language, which decides the form of a word after a number.
    language: Option<Locale>,
}

impl Catalog {
    /// Reads the file of a language, named by its tag.
    pub fn new(language: &str, file: &str) -> Catalog {
        let mut patterns: Vec<Pattern> = po::read(file).iter().filter_map(pattern).collect();
        patterns
            .sort_by_key(|pattern| Reverse(pattern.around.iter().map(|words| words.chars().count()).sum::<usize>()));
        Catalog { patterns, language: Locale::try_from_str(language).ok() }
    }

    /// How many sentences it has.
    pub fn len(&self) -> usize {
        self.patterns.len()
    }

    /// Whether it has none.
    pub fn is_empty(&self) -> bool {
        self.patterns.is_empty()
    }

    /// The translation of an English sentence; `None` when it is not known.
    ///
    /// ```
    /// let file = "msgid \"Could not read {1}: {2}.\"\nmsgstr \"Impossible de lire {1} : {2}.\"\n\n\
    ///             msgid \"the disk is full\"\nmsgstr \"le disque est plein\"\n";
    /// let french = decker_words::Catalog::new("fr", file);
    /// let said = french.sentence("Could not read tank.dkw: the disk is full.");
    /// assert_eq!(said.as_deref(), Some("Impossible de lire tank.dkw : le disque est plein."));
    /// assert_eq!(french.sentence("tank.dkw"), None);
    /// ```
    pub fn sentence(&self, said: &str) -> Option<String> {
        self.translated(said, 0)
    }

    /// The translation of a text that is `depth` sentences deep.
    fn translated(&self, said: &str, depth: usize) -> Option<String> {
        let has_word = said.split(|letter: char| !letter.is_alphabetic()).any(|word| word.chars().nth(1).is_some());
        if depth > DEEPEST || !has_word {
            return None;
        }
        // One word with a capital inside a sentence is a name: a file called "Copy".
        if depth > 0 && said.starts_with(char::is_uppercase) && !said.contains(char::is_whitespace) {
            return None;
        }
        // A sentence whose stop was added to words that have none ("the disk is full" and "."), or whose own is
        // that of the sentence around it.
        let without_stop = || Some(self.whole(said.strip_suffix('.')?, depth)? + ".");
        let with_stop = || Some(self.whole(&format!("{said}."), depth)?.strip_suffix('.')?.to_string());
        let whole = self.whole(said, depth).or_else(without_stop);
        let whole = if depth > 0 { whole.or_else(with_stop) } else { whole };
        whole.or_else(|| self.in_parts(said, depth))
    }

    /// The translation of a text that is one sentence of the file.
    fn whole(&self, said: &str, depth: usize) -> Option<String> {
        let (pattern, values) = self.patterns.iter().find_map(|pattern| Some((pattern, pattern.values_of(said)?)))?;
        let value = |name: &str| pattern.holes.iter().position(|hole| hole == name).map(|rank| values[rank]);
        let piece = |piece: &Piece| match piece {
            Piece::Words(words) => words.clone(),
            Piece::Hole(name) => {
                let value = value(name).unwrap_or_default();
                self.translated(value, depth + 1).unwrap_or_else(|| value.to_string())
            }
            Piece::Choice(name, words) => self.chosen(value(name).and_then(|value| value.parse().ok()), words),
        };
        Some(pattern.text.iter().map(piece).collect())
    }

    /// Several sentences, one after the other: the longest runs that are known.
    fn in_parts(&self, said: &str, depth: usize) -> Option<String> {
        let cuts = cuts(said);
        cuts.iter().rev().find_map(|&(end, next)| {
            let start = self.whole(&said[..end], depth);
            let rest = self.translated(&said[next..], depth + 1);
            (start.is_some() || (rest.is_some() && cuts.len() == 1)).then(|| {
                let start = start.unwrap_or_else(|| said[..end].to_string());
                format!("{start}{}{}", &said[end..next], rest.as_deref().unwrap_or(&said[next..]))
            })
        })
    }

    /// The word for a number. With two, the first is for one and the second for the rest; with more, they
    /// are in the order of the forms of the language.
    fn chosen(&self, count: Option<usize>, words: &[String]) -> String {
        // The rules cannot be shared between threads, and are seldom wanted: they are made each time.
        let rules = self.language.as_ref().and_then(|language| PluralRules::try_new_cardinal(language.into()).ok());
        let form =
            |rules: PluralRules| (count.map(|count| rules.category_for(count)), rules.categories().collect::<Vec<_>>());
        let (form, all) = rules.map(form).unwrap_or_default();
        let form = form.unwrap_or(PluralCategory::Other);
        let rank = if words.len() == 2 {
            usize::from(form != PluralCategory::One)
        } else {
            ORDER.iter().filter(|one| all.contains(one)).position(|one| *one == form).unwrap_or(words.len())
        };
        words[rank.min(words.len() - 1)].clone()
    }
}

/// The order of the forms in the files.
const ORDER: [PluralCategory; 6] = [
    PluralCategory::Zero,
    PluralCategory::One,
    PluralCategory::Two,
    PluralCategory::Few,
    PluralCategory::Many,
    PluralCategory::Other,
];

impl Pattern {
    /// The values an English text was made with, when it was made from this sentence.
    fn values_of<'t>(&self, said: &'t str) -> Option<Vec<&'t str>> {
        let (last, first) = self.around.split_last()?;
        let Some((first, inside)) = first.split_first() else { return (said == last).then(Vec::new) };
        let mut rest = said.strip_prefix(first.as_str())?.strip_suffix(last.as_str())?;
        let mut values = Vec::new();
        for words in inside {
            let at = if words.is_empty() { None } else { rest.find(words.as_str()) }?;
            values.push(&rest[..at]);
            rest = &rest[at + words.len()..];
        }
        values.push(rest);
        self.holes.iter().zip(&values).all(|(hole, value)| holds(hole, value)).then_some(values)
    }
}

/// An entry of the file, cut; `None` when its translation has a value the English does not have.
fn pattern(entry: &po::Entry) -> Option<Pattern> {
    let (mut around, mut holes) = (vec![String::new()], Vec::new());
    for piece in pieces(&entry.english) {
        match piece {
            Piece::Words(words) => around.last_mut()?.push_str(&words),
            Piece::Hole(name) | Piece::Choice(name, _) => {
                holes.push(name);
                around.push(String::new());
            }
        }
    }
    let text = pieces(&entry.text);
    let known = |piece: &Piece| match piece {
        Piece::Words(_) => true,
        Piece::Hole(name) | Piece::Choice(name, _) => holes.contains(name),
    };
    text.iter().all(known).then_some(Pattern { around, holes, text })
}

/// Cuts a sentence of the file at its holes, `{name}` and `{count|page|pages}`. Other braces are words.
fn pieces(text: &str) -> Vec<Piece> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        let end = rest[start..].find('}').map(|length| start + length);
        let hole = end.and_then(|end| hole(&rest[start + 1..end]));
        let next = if hole.is_some() { end.unwrap_or(start) } else { start } + 1;
        found.push(Piece::Words(rest[..if hole.is_some() { start } else { next }].to_string()));
        found.extend(hole);
        rest = &rest[next..];
    }
    found.push(Piece::Words(rest.to_string()));
    found
}

/// What is between two braces, when it is a hole.
fn hole(inside: &str) -> Option<Piece> {
    let mut parts = inside.split('|');
    let name = parts.next()?.to_string();
    let words: Vec<String> = parts.map(str::to_string).collect();
    if name.is_empty() || !name.chars().all(|letter| letter.is_alphanumeric() || letter == '_') || words.len() == 1 {
        return None;
    }
    Some(if words.is_empty() { Piece::Hole(name) } else { Piece::Choice(name, words) })
}

/// Where a text can be cut into sentences: the end of one, and the start of the next.
fn cuts(said: &str) -> Vec<(usize, usize)> {
    let mut cuts = Vec::new();
    let mut from = 0;
    while let Some(space) = said[from..].find(char::is_whitespace).map(|at| from + at) {
        let next =
            said[space..].find(|letter: char| !letter.is_whitespace()).map_or(said.len(), |length| space + length);
        let starts = |letter: char| letter.is_uppercase() || letter.is_ascii_digit() || "“\"".contains(letter);
        let is_end = said[..space].ends_with(['.', '!', '?']) && said[next..].starts_with(starts);
        if next < said.len() && (is_end || said[space..next].contains('\n')) {
            cuts.push((space, next));
        }
        from = next;
        if from == said.len() {
            break;
        }
    }
    cuts
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A catalog made of pairs.
    fn catalog(language: &str, pairs: &[(&str, &str)]) -> Catalog {
        let entries: Vec<String> =
            pairs.iter().map(|(english, text)| format!("msgid {english:?}\nmsgstr {text:?}")).collect();
        Catalog::new(language, &entries.join("\n\n"))
    }

    #[test]
    fn what_is_in_a_sentence_is_translated_too() {
        let french = catalog(
            "fr",
            &[
                ("{1} to review", "{1} à relire"),
                ("{count} change", "{count} modification"),
                ("{count} changes", "{count} modifications"),
            ],
        );
        assert_eq!(french.sentence("3 changes to review").as_deref(), Some("3 modifications à relire"));
        assert_eq!(french.sentence("some changes"), None, "a count is a number");
    }

    #[test]
    fn a_name_is_not_a_sentence_and_the_last_stop_may_be_outside() {
        let pairs = [
            ("{1} was not found in {2}.", "{1} est introuvable dans {2}."),
            ("Copy", "Copier"),
            ("Look again.", "Regardez encore."),
        ];
        let french = catalog("fr", &pairs);
        assert_eq!(french.sentence("Copy").as_deref(), Some("Copier"));
        let said = french.sentence("Copy was not found in here. Look again.");
        assert_eq!(said.as_deref(), Some("Copy est introuvable dans here. Regardez encore."));
    }

    #[test]
    fn sentences_that_follow_each_other_are_found_one_by_one() {
        let french = catalog("fr", &[("Nothing new.", "Rien de neuf."), ("It is {1}.", "C'est {1}.")]);
        assert_eq!(french.sentence("Nothing new. It is Ana.").as_deref(), Some("Rien de neuf. C'est Ana."));
        assert_eq!(
            french.sentence("Nothing new.\nWhatever this is").as_deref(),
            Some("Rien de neuf.\nWhatever this is")
        );
        assert_eq!(french.sentence("Whatever this is"), None);
    }

    #[test]
    fn a_sentence_not_translated_yet_stays_english() {
        // What `words:update` leaves for a translator has an empty text.
        let french = catalog("fr", &[("Nothing new.", ""), ("Could not save: {1}", "Échec : {1}")]);
        assert_eq!(french.sentence("Nothing new."), None, "and not an empty line");
        assert_eq!(french.sentence("Could not save: Nothing new.").as_deref(), Some("Échec : Nothing new."));
    }

    #[test]
    fn a_word_is_chosen_by_the_rules_of_the_language() {
        let said = |language: &str, text: &str, count: usize| {
            catalog(language, &[("{count} pages", text)]).sentence(&format!("{count} pages")).expect("known")
        };
        assert_eq!(said("fr", "{count} {count|page|pages}", 0), "0 page");
        assert_eq!(said("de", "{count} {count|Seite|Seiten}", 0), "0 Seiten");
        assert_eq!(
            [1, 3, 5].map(|count| said("pl", "{count} {count|strona|strony|stron}", count)),
            ["1 strona", "3 strony", "5 stron"]
        );
    }

    #[test]
    fn a_translation_with_a_value_the_english_has_not_is_left_out() {
        assert_eq!(catalog("fr", &[("Sent to {1}.", "Envoyé à {2}.")]).len(), 0);
    }
}

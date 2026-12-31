//! The sentences of the program in the person's language, where no window translates them: the
//! commands in a terminal, the menu of a Mac, a box shown before any window.
//!
//! The Rust code says English everywhere. The translations are the files the windows use
//! (`apps/ui/src/words/languages/fr.po`), and a sentence is found from its English, as in
//! `apps/ui/src/words/catalog.ts`. How to translate is in `docs/dev/translating.md`.
//!
//! [`speak`] is called once, at the start; [`told`] then gives a sentence to show. Before
//! that, and for what has no translation, it gives the English.

mod catalog;
mod po;

use std::sync::OnceLock;

pub use catalog::Catalog;

/// The languages there are besides English, by their tags, each with its file.
const LANGUAGES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/languages.rs"));

/// The translations of the language that is spoken; `None` for English.
static SPOKEN: OnceLock<Option<Catalog>> = OnceLock::new();

/// Chooses the language, once: the person's choice, or `None` for the language of the system. The variable
/// `DECKER_LANGUAGE` goes before both, for a script that reads what a command prints.
pub fn speak(choice: Option<&str>) {
    let asked = std::env::var("DECKER_LANGUAGE").ok().filter(|asked| !asked.is_empty());
    let choice = asked.as_deref().or(choice);
    let system: Vec<String> = if choice.is_some() { Vec::new() } else { sys_locale::get_locales().collect() };
    let wanted: Vec<&str> = choice.into_iter().chain(system.iter().map(String::as_str)).collect();
    // A second call changes nothing: a program speaks one language.
    let _ = SPOKEN.set(language_for(&wanted).map(|(language, file)| Catalog::new(language, file)));
}

/// A sentence as the person reads it.
pub fn told(sentence: &str) -> String {
    let translated = SPOKEN.get().and_then(Option::as_ref).and_then(|catalog| catalog.sentence(sentence));
    translated.unwrap_or_else(|| sentence.to_string())
}

/// Prints a sentence for the person, in their language. It takes what `println!` does.
#[macro_export]
macro_rules! tell {
    ($($said:tt)*) => { println!("{}", $crate::told(&format!($($said)*))) };
}

/// The first of the languages wanted that decker has, with its file; `None` for English.
fn language_for(wanted: &[&str]) -> Option<(&'static str, &'static str)> {
    let known = |tag: &&str| {
        let tag = tag.split(['.', '@']).next().unwrap_or_default().replace('_', "-");
        let own = tag.split('-').next().unwrap_or_default();
        if own == "en" {
            return Some(None);
        }
        let named = |name: &str| LANGUAGES.iter().find(|(language, _)| language.eq_ignore_ascii_case(name));
        named(&tag).or_else(|| named(own)).map(|found| Some(*found))
    };
    wanted.iter().find_map(known).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_language_wanted_that_there_is_is_spoken() {
        let language = |wanted: &[&str]| language_for(wanted).map(|(language, _)| language);
        assert_eq!(language(&["fr_CA.UTF-8"]), Some("fr"));
        assert_eq!(language(&["xx", "fr"]), Some("fr"));
        assert_eq!(language(&["en-GB", "fr"]), None);
        assert_eq!(language(&["C"]), None);
        assert_eq!(language(&[]), None);
    }

    #[test]
    fn every_file_can_be_read() {
        for (language, file) in LANGUAGES {
            assert!(!Catalog::new(language, file).is_empty(), "{language} has no sentence");
        }
    }
}

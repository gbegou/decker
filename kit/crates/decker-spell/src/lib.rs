//! Spell checking with Hunspell dictionaries.
//!
//! This crate knows nothing of documents, sessions or windows: it takes text and a
//! language tag and says which words are misspelled. What the text holds that is not
//! language (a formula, code) is the caller's to hide before asking, by replacing it with
//! a space.
//!
//! # The parts
//!
//! - [`Folders`] says where dictionaries are looked for (the person's folder, the system's,
//!   then the built-in ones) and which one a language tag gets.
//! - [`Dictionary`] is one loaded Hunspell dictionary: check a word, suggest words.
//! - [`words()`] cuts a text into the words worth checking, leaving out web addresses,
//!   `@references`, words with digits, acronyms and single letters.
//! - [`Speller`] puts them together: it loads a dictionary the first time a language is
//!   used, knows the extra words it is given, and answers [`Speller::check`] and
//!   [`Speller::suggest`].
//! - [`read_words`] and [`append_word`] keep the two word lists, `spelling.txt` of a
//!   document and `words.txt` of the person.
//!
//! ```
//! use decker_spell::{Folders, Speller};
//!
//! let mut speller = Speller::new(Folders::default());
//! let text = "The waves in the tnak.";
//! let wrong = speller.check(text, "en-US");
//! assert_eq!(wrong, [17..21]);
//! assert!(speller.suggest("tnak", "en-US", 5).contains(&"tank".to_string()));
//! // A language with no dictionary, and `zxx`, are not checked.
//! assert!(speller.check(text, "zxx").is_empty());
//! ```

mod builtin;
mod dictionary;
mod error;
mod folders;
mod shelf;
mod speller;
mod wordlist;
mod words;

pub use builtin::BuiltIn;
pub use dictionary::Dictionary;
pub use error::SpellError;
pub use folders::{settings_folder, split_tag, Folders, Source};
pub use speller::Speller;
pub use wordlist::{append_word, read_words};
pub use words::words;

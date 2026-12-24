//! Spell checking of an open document: the questions and actions a window can make.
//!
//! The checking itself is in [`crate::spelling`]; what is here are the calls on
//! [`OpenDocument`]. Those that change something the window shows (ignoring a word, turning
//! checking off) take effect in the next delta: the caller asks for one with
//! `Request::Refresh`.

use std::path::PathBuf;

use decker_doc::edit::{Command, EditError, Span};
use decker_doc::Position;
use decker_doc::{BlockId, Part};
use decker_spell::SpellError;
use decker_text::Text;
use decker_typeset::Spot;
use serde::Serialize;
use ts_rs::TS;

use super::{Done, OpenDocument};
use crate::spelling::{LanguageUse, Suggestion};
use crate::spelling_document::{FoundMisspelt, Spelling};
use crate::Selection;

/// A misspelled word with where it is drawn: one box for each line it runs over.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct Squiggle {
    /// The block the word is in.
    pub block: BlockId,
    /// Which text of the block.
    pub part: Part,
    /// The place the word starts at.
    pub start: usize,
    /// The place after its last letter.
    pub end: usize,
    /// Its boxes on the pages, in points from the top left corner of each page.
    pub boxes: Vec<Spot>,
}

impl OpenDocument {
    /// The boxes of the misspelled words that are drawn on the pages `first` to `last`
    /// (both included). Asked by the window for the pages it shows, a moment after the
    /// pages changed, so that nothing is asked for each key. Empty while the pages are
    /// not typeset.
    pub fn squiggles(&mut self, first: usize, last: usize) -> Vec<Squiggle> {
        // After an echo the words were not looked at yet: they come with the whole.
        if !self.is_settled() {
            self.spelling.look_again(&self.document);
        }
        let Some(geometry) = self.view.geometry() else { return Vec::new() };
        let mut found = Vec::new();
        for (block, part, start, end) in self.spelling.wrong_words() {
            let boxes: Vec<Spot> = geometry.stretch(block, part, start, end);
            if boxes.iter().any(|spot| (first..=last).contains(&spot.page)) {
                found.push(Squiggle { block, part: part.clone(), start, end, boxes });
            }
        }
        found
    }

    /// The spell checking of the document.
    pub fn spelling(&self) -> &Spelling {
        &self.spelling
    }

    /// Takes another settings folder for `words.txt` and the person's dictionaries, and
    /// stops reading the computer's own dictionaries. For tests and for apps that keep
    /// their settings elsewhere.
    pub fn use_settings_folder(&mut self, folder: Option<PathBuf>) {
        self.use_library_settings(folder.clone());
        self.spelling.use_settings_folder(folder);
    }

    /// Has the dictionaries read on a thread of their own from now on, so that no page waits
    /// for them (see [`crate::spelling::Checker::read_aside`]).
    pub(crate) fn read_dictionaries_aside(&mut self) {
        self.spelling.read_aside();
    }

    /// Whether a dictionary is being read.
    pub(crate) fn awaits_dictionaries(&self) -> bool {
        self.spelling.awaits()
    }

    /// Whether a dictionary has come: the next delta then tells the words it finds misspelled.
    pub(crate) fn dictionaries_have_come(&mut self) -> bool {
        self.spelling.has_come()
    }

    /// The folder where the person can put a dictionary; `None` when it is not known.
    pub fn dictionary_folder(&self) -> Option<PathBuf> {
        self.spelling.dictionary_folder()
    }

    /// Turns spell checking on or off for this session. The default is on.
    pub fn set_spelling(&mut self, on: bool) {
        self.spelling.set_on(on);
    }

    /// Makes the next delta tell the misspelled words of the whole document: a window was
    /// opened.
    pub fn forget_misspelt(&mut self) {
        self.spelling.resend();
    }

    /// Makes the next delta carry every page and every misspelled word: a window was
    /// opened and knows nothing yet.
    pub fn forget_reported(&mut self) {
        self.view.forget_reported();
        self.spelling.resend();
    }

    /// The word at a place with its suggestions; `None` when there is no word there.
    pub fn suggestions(&mut self, at: &Position) -> Option<Suggestion> {
        self.spelling.suggest(&self.document, at)
    }

    /// Replaces the word at a place by another, as one ordinary edit that undo takes back.
    /// `before` is where the caret is.
    ///
    /// # Errors
    ///
    /// [`EditError`] when there is no word at the place or the edit does not apply.
    pub fn replace_word(&mut self, at: &Position, with: &str, before: Option<Position>) -> Result<Done, EditError> {
        let Some((start, end)) = self.spelling.range_of_word(&self.document, at) else {
            return Err(EditError::NoText { block: at.block, part: at.part.clone() });
        };
        // The new word looks like the one it replaces (bold, a link).
        let style = self.document.text(at.block, &at.part).map(|text| text.style_at(start)).unwrap_or_default();
        let span = Span { block: at.block, part: at.part.clone(), start, end };
        self.run(Command::Replace { span, text: Text::styled(with, style) }, before)
    }

    /// Accepts a word until the document is closed.
    pub fn ignore_word_once(&mut self, word: &str) {
        self.spelling.ignore_once(word);
    }

    /// Accepts a word in this document: it goes into `spelling.txt` of the folder.
    ///
    /// # Errors
    ///
    /// [`SpellError`] when the file cannot be written.
    pub fn ignore_word_in_document(&mut self, word: &str) -> Result<(), SpellError> {
        self.spelling.ignore_in_document(word)
    }

    /// Accepts a word in every document: it goes into the person's `words.txt`.
    ///
    /// # Errors
    ///
    /// [`SpellError`] when the file cannot be written.
    pub fn add_word_to_dictionary(&mut self, word: &str) -> Result<(), SpellError> {
        self.spelling.add_to_dictionary(word)
    }

    /// The misspelled word after the selection (`forward`) or before it, going round at the
    /// ends of the document: what F7 and Shift+F7 select. The selection is not moved here:
    /// the window selects the word, as any other selection. `None` when nothing is misspelled.
    pub fn next_misspelt(&mut self, forward: bool) -> Option<FoundMisspelt> {
        self.spelling.complete_in(&self.document);
        let places = match &self.selection {
            Selection::Nothing => Vec::new(),
            Selection::Text { anchor, focus } => vec![anchor.clone(), focus.clone()],
            Selection::Block(block) => vec![Position { block: *block, part: Part::Body, offset: 0 }],
        };
        self.spelling.next_after(&self.document, &places, forward)
    }

    /// The languages the document uses, and which have a dictionary.
    pub fn languages_used(&mut self) -> Vec<LanguageUse> {
        self.spelling.languages(&self.document)
    }
}

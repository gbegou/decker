//! Spell checking of an open presentation: which texts are checked, what the window is
//! told, and the questions and actions it can make.
//!
//! The checking is the shared engine of documents ([`crate::spelling`]); this file only
//! says what a presentation's texts are and how they are named. An owner is a slide; a
//! text of it is a [`SlideSite`]: a paragraph, a cell or a caption of an element, or the
//! slide's speaker notes. The language of a text is its run's, else its element's
//! (`ElementAttrs::language`), else the presentation's.
//!
//! Layouts and themes are not checked: they hold the words of a template, not of a talk.

use decker_slides::edit::{Command, EditError, Position, Selection};
use decker_slides::{Container, Element, ElementId, ElementKind, Part, Presentation, SlideId};
use decker_spell::SpellError;
use decker_text::Text;
use decker_typeset::Spot;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::OpenPresentation;
use crate::companions::Companions;
use crate::spelling::{tags_of, Checker, Item, LanguageUse, Passage, Suggestion, Word};
use crate::spelling_text::known_names;

/// The spell checking of one open presentation: the engine, with slides as owners.
pub type SlideSpelling = Checker<SlideId, SlideSite>;

/// Which text of a slide: a text of one of its elements, or its speaker notes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum SlideSite {
    /// A paragraph, a cell or a caption of an element.
    Element {
        /// The element.
        element: ElementId,
        /// Which of its texts.
        part: Part,
    },
    /// The speaker notes of a slide.
    Notes {
        /// The slide.
        slide: SlideId,
    },
}

/// One misspelt word of a slide: a range of places in one of its texts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct SlideMisspelt {
    /// Which text.
    pub site: SlideSite,
    /// The place the word starts at.
    pub start: usize,
    /// The place after its last letter.
    pub end: usize,
}

/// The misspelt words of one slide, all its texts together. No words means the slide is
/// clean now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct MisspeltSlide {
    /// The slide.
    pub slide: SlideId,
    /// Its misspelt words.
    pub words: Vec<SlideMisspelt>,
}

/// What the window is told about misspelt words in a slides delta; the twin of
/// [`crate::Misspellings`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct SlideMisspellings {
    /// Whether `slides` lists every slide that has misspelt words: the window forgets what
    /// it had.
    pub whole: bool,
    /// The slides to replace.
    pub slides: Vec<MisspeltSlide>,
    /// Languages found that have no dictionary, each said once.
    pub no_dictionary: Vec<String>,
}

/// A misspelt word with where it is drawn on the slide shown. The boxes are in points of
/// the page, **as if the element were not turned** (like the caret): the window draws them
/// turned with the element's frame. Words in the notes have no boxes: the notes are a
/// field of the window, which finds the words by their ranges.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct SlideSquiggle {
    /// The slide.
    pub slide: SlideId,
    /// Which text.
    pub site: SlideSite,
    /// The place the word starts at.
    pub start: usize,
    /// The place after its last letter.
    pub end: usize,
    /// One box for each line it runs over.
    pub boxes: Vec<Spot>,
}

/// One element with the language of its box and each of its texts, as the checker takes them.
type Found<'a> = (ElementId, Option<&'a str>, Vec<(Part, &'a Text)>);

/// The elements of a list, groups opened, each with its texts.
fn collect<'a>(elements: &'a [Element], out: &mut Vec<Found<'a>>) {
    for element in elements {
        let texts: Vec<(Part, &Text)> = element
            .kind
            .parts()
            .into_iter()
            .filter_map(|part| Some((part.clone(), element.kind.text(&part)?)))
            .collect();
        if !texts.is_empty() {
            out.push((element.id, element.attrs.language.as_deref(), texts));
        }
        if let ElementKind::Group(group) = &element.kind {
            collect(&group.elements, out);
        }
    }
}

/// The texts of a presentation, for the engine.
fn items(presentation: &Presentation) -> Vec<Item<'_, SlideId, SlideSite>> {
    let mut items = Vec::new();
    for slide in presentation.slides() {
        let mut found = Vec::new();
        collect(&slide.elements, &mut found);
        for (element, language, texts) in found {
            for (part, text) in texts {
                items.push(Item { owner: slide.id, site: SlideSite::Element { element, part }, text, language });
            }
        }
        items.push(Item {
            owner: slide.id,
            site: SlideSite::Notes { slide: slide.id },
            text: &slide.notes,
            language: None,
        });
    }
    items
}

/// A word of the engine's, as the window is told it.
fn misspelt(word: Word<SlideSite>) -> SlideMisspelt {
    SlideMisspelt { site: word.site, start: word.start, end: word.end }
}

/// The text a site names, with the language its element gives it.
fn text_at<'a>(presentation: &'a Presentation, site: &SlideSite) -> Option<(&'a Text, Option<&'a str>)> {
    match site {
        SlideSite::Element { element, part } => {
            let found = presentation.element(*element)?;
            Some((found.kind.text(part)?, found.attrs.language.as_deref()))
        }
        SlideSite::Notes { slide } => Some((&presentation.slide(*slide)?.notes, None)),
    }
}

impl Checker<SlideId, SlideSite> {
    /// Checks the texts of the presentation that changed since the last time, and says what
    /// differs from what the window was told. `None` when nothing differs.
    pub fn report_slides(&mut self, presentation: &Presentation, companions: &Companions) -> Option<SlideMisspellings> {
        let names = known_names(&presentation.meta, companions);
        let report = self.check_items(items(presentation).into_iter(), names, &presentation.meta.language)?;
        let slides = report
            .owners
            .into_iter()
            .map(|(slide, words)| MisspeltSlide { slide, words: words.into_iter().map(misspelt).collect() })
            .collect();
        Some(SlideMisspellings { whole: report.whole, slides, no_dictionary: report.no_dictionary })
    }

    /// The languages the presentation uses, with whether each has a dictionary.
    pub fn languages_of_slides(&mut self, presentation: &Presentation) -> Vec<LanguageUse> {
        let main = &presentation.meta.language;
        let mut tags = Vec::new();
        for item in items(presentation) {
            tags.extend(tags_of(item.text, item.language, main));
        }
        self.languages_of(main, tags)
    }
}

impl OpenPresentation {
    /// The word at a place of a text, with its suggestions; `None` when there is no word
    /// there.
    pub fn suggestions(&mut self, site: &SlideSite, offset: usize) -> Option<Suggestion> {
        let (text, language) = text_at(&self.presentation, site)?;
        let passage = Passage { text, language, main: &self.presentation.meta.language };
        self.spelling.suggest_in(&passage, offset)
    }

    /// Replaces the word at a place by another, as one ordinary edit that undo takes back.
    /// A word in an element is replaced as typing does (the word is selected, the new one
    /// typed over it); a word in the notes as the notes are set.
    ///
    /// # Errors
    ///
    /// [`EditError`] when there is no word at the place or the edit does not apply.
    pub fn replace_word(&mut self, site: &SlideSite, offset: usize, with: &str) -> Result<(), EditError> {
        let (text, language) =
            text_at(&self.presentation, site).ok_or(EditError::Unfit("This text is no longer in the presentation."))?;
        let passage = Passage { text, language, main: &self.presentation.meta.language };
        let (start, end) = self.spelling.range_in(&passage, offset).ok_or(EditError::Unfit(
            "This word is no longer \
         there.",
        ))?;
        // The new word looks like the one it replaces (bold, a link).
        let new = Text::styled(with, text.style_at(start));
        let original = self.selection.clone();
        // A correction is a step of its own, never joined to the typing before it.
        self.typing = None;
        let result = match site {
            SlideSite::Element { element, part } => {
                let at = |offset| Position { element: *element, part: part.clone(), offset };
                self.selection = Selection::Text { from: at(start), to: at(end) };
                self.run(Command::Insert(new))
            }
            SlideSite::Notes { slide } => {
                let mut notes = text.clone();
                notes.replace(start..end, new).map_err(|_| EditError::Unfit("Could not change the speaker notes."))?;
                self.selection = Selection::on(Container::Slide(*slide));
                self.run(Command::SetNotes(notes))
            }
        };
        // What was selected stays, unless the edit moved it on purpose (the caret after the word).
        if matches!(site, SlideSite::Notes { .. }) || result.is_err() {
            self.selection = original.kept(&self.presentation);
        }
        result
    }

    /// The boxes of the misspelt words of the slides of rank `first` to `last` (both
    /// included), for the red wavy lines. Words of the notes are given without boxes.
    pub fn squiggles(&mut self, first: usize, last: usize) -> Vec<SlideSquiggle> {
        let ids: Vec<SlideId> = self.presentation.slides().iter().map(|slide| slide.id).collect();
        let wanted: Vec<SlideId> = ids.into_iter().skip(first).take((last + 1).saturating_sub(first)).collect();
        let words: Vec<_> =
            self.spelling.wrong_words().map(|(slide, site, start, end)| (slide, site.clone(), start, end)).collect();
        let mut found = Vec::new();
        for slide in wanted {
            let Some(letters) = self.view.letters(slide) else { continue };
            for (owner, site, start, end) in words.iter().filter(|word| word.0 == slide) {
                let boxes = match site {
                    SlideSite::Element { element, part } => letters
                        .element(*element)
                        .map(|geometry| geometry.stretch(part, *start, *end))
                        .unwrap_or_default(),
                    SlideSite::Notes { .. } => Vec::new(),
                };
                found.push(SlideSquiggle { slide: *owner, site: site.clone(), start: *start, end: *end, boxes });
            }
        }
        found
    }

    /// Has the dictionaries read on a thread of their own from now on, so that no slide waits
    /// for them (see [`Checker::read_aside`]).
    pub(crate) fn read_dictionaries_aside(&mut self) {
        self.spelling.read_aside();
    }

    /// Whether a dictionary is being read.
    pub(crate) fn awaits_dictionaries(&self) -> bool {
        self.spelling.awaits()
    }

    /// Whether a dictionary has come: the next delta then tells the words it finds misspelt.
    pub(crate) fn dictionaries_have_come(&mut self) -> bool {
        self.spelling.has_come()
    }

    /// The folder where the person can put a dictionary; `None` when it is not known.
    pub fn dictionary_folder(&self) -> Option<std::path::PathBuf> {
        self.spelling.dictionary_folder()
    }

    /// Takes another settings folder for `words.txt` and the person's dictionaries, and
    /// stops reading the computer's own dictionaries. For tests.
    pub fn use_config_folder(&mut self, folder: Option<std::path::PathBuf>) {
        self.library = crate::library::Library::new(crate::settings::Settings::at(folder.clone()));
        self.spelling.use_config_folder(folder);
    }

    /// Turns spell checking on or off for this session. The default is on.
    pub fn set_spelling(&mut self, on: bool) {
        self.spelling.set_on(on);
    }

    /// Accepts a word until the presentation is closed.
    pub fn ignore_word_once(&mut self, word: &str) {
        self.spelling.ignore_once(word);
    }

    /// Accepts a word in this presentation: it goes into `spelling.txt` beside
    /// `presentation.toml`.
    ///
    /// # Errors
    ///
    /// [`SpellError`] when the file cannot be written.
    pub fn ignore_word_in_presentation(&mut self, word: &str) -> Result<(), SpellError> {
        self.spelling.ignore_in_document(word)
    }

    /// Accepts a word in every document and presentation: it goes into the person's
    /// `words.txt`.
    ///
    /// # Errors
    ///
    /// [`SpellError`] when the file cannot be written.
    pub fn add_word_to_dictionary(&mut self, word: &str) -> Result<(), SpellError> {
        self.spelling.add_to_dictionary(word)
    }

    /// The languages the presentation uses, and which have a dictionary.
    pub fn languages_used(&mut self) -> Vec<LanguageUse> {
        self.spelling.languages_of_slides(&self.presentation)
    }

    /// How many texts were checked since the presentation was opened.
    pub fn spelling_checks(&self) -> usize {
        self.spelling.checks()
    }
}

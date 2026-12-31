//! Editions of a presentation: the talk, the handout, and those of its own.
//!
//! The model is that of `decker_doc`, whose `edition` folder states it: a slide has [`Readers`] as a block has. Every
//! presentation has two editions without saying so: the **talk** (what decker Talk and Stage's present mode show, and
//! the PDF of clicks), which shows the tag `talk`, and the **handout** (the PDF of one page a slide), which shows the
//! tag `handout`. A slide without tags is in both; one with the tag `draft`, which no edition shows, stays in the
//! editor.
//!
//! A file has the slides of its edition alone ([`Presentation::printed`], in `printed.rs`): nothing of the others is in
//! it, their notes included.
//!
//! A window does not work any of this out: [`Presentation::shown`] tells it which slides each edition has, and their
//! numbers.
//!
//! # Numbers
//!
//! A slide has one number, the one the audience sees: `{{slide}}` is its rank among the slides of the talk, on the
//! screen and in the handout alike ([`SlideNumbers::Talk`]). A slide that is in the handout only has a number between
//! those of its neighbors: the first after slide 12 is 12.1, so that it can be named and moves no other. A slide of
//! the talk only leaves a gap in the handout. `{{slides}}` is how many slides the talk has.
//!
//! With [`SlideNumbers::Each`], each output counts its own slides, so that a slide may have two numbers. The editor
//! then shows that of the talk, or that of the handout for a slide that is only there. A draft never has one.
//!
//! An edition of the presentation's own counts its own slides, 1, 2, 3, on the screen as on paper.
//!
//! ```
//! use decker_slides::{Presentation, SlideAttrs, SlideNumbers};
//!
//! let mut presentation = Presentation::new();
//! for only in [vec![], vec!["handout".to_string()], vec![]] {
//!     presentation.push_slide(SlideAttrs { only, ..SlideAttrs::default() });
//! }
//!
//! let on_paper = |presentation: &Presentation, rank: usize| presentation.shown().numbers[rank].handout.clone();
//! assert_eq!(on_paper(&presentation, 1).as_deref(), Some("1.1"));
//! assert_eq!(on_paper(&presentation, 2).as_deref(), Some("2"));
//!
//! presentation.settings.slide_numbers = SlideNumbers::Each;
//! assert_eq!(on_paper(&presentation, 2).as_deref(), Some("3"));
//! ```

use decker_doc::{Edition, Readers, EVERYTHING, HANDOUT, TALK};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::presentation::Presentation;
use crate::slide::{Slide, SlideAttrs, SlideId};

/// The tag of the slides that no edition shows, unless one is made for them.
pub const DRAFT: &str = "draft";

/// One of the two editions every presentation has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum Output {
    /// What is presented: decker Talk, present mode, the PDF of clicks.
    Talk,
    /// What is printed: the PDF of one page a slide.
    Handout,
}

impl Output {
    /// Its id, which is also the tag it shows.
    pub fn id(self) -> &'static str {
        match self {
            Output::Talk => TALK,
            Output::Handout => HANDOUT,
        }
    }
}

/// How the slides are numbered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum SlideNumbers {
    /// By the talk, on the screen and on paper.
    #[default]
    Talk,
    /// The talk and the handout count their own slides.
    Each,
}

/// The slides of each edition and their numbers, as a window shows them.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct SlidesShown {
    /// Each edition a person can choose with its slides, in order: the talk and the handout first, everything last.
    pub editions: Vec<EditionSlides>,
    /// The numbers of each slide, in the order of the slides.
    pub numbers: Vec<SlideNumber>,
}

/// An edition and the slides it has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct EditionSlides {
    /// The edition.
    pub edition: Edition,
    /// Its slides, in order.
    pub slides: Vec<SlideId>,
}

/// The numbers of a slide, and what a list of slides calls it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct SlideNumber {
    /// The slide.
    pub slide: SlideId,
    /// Its number in the talk; `None` when it is not in it.
    pub talk: Option<String>,
    /// Its number in the handout; `None` when it is not in it.
    pub handout: Option<String>,
    /// Its title ([`Slide::title`]); empty when it has none.
    pub title: String,
}

impl SlideAttrs {
    /// Who sees the slide.
    pub fn readers(&self) -> Readers<'_> {
        Readers::default().and(&self.only)
    }

    /// Whether a slide is in the talk, or in the handout.
    pub fn is_in(&self, output: Output) -> bool {
        self.readers().are_of(&[output.id().to_string()])
    }
}

impl Presentation {
    /// The editions a person can choose: the talk, the handout, those of the presentation, then every slide. One of the
    /// presentation's own that takes the id of another is not among them.
    pub fn editions(&self) -> Vec<Edition> {
        let built_in = [Output::Talk.id(), Output::Handout.id()].map(|id| Edition::built_in(id, [id]));
        let all = Edition::built_in(EVERYTHING, [] as [&str; 0]);
        let own = self.own_editions().cloned();
        built_in.into_iter().chain(own).chain([all]).collect()
    }

    /// The slides each of these editions has, and the numbers of the slides.
    ///
    /// ```
    /// use decker_slides::{Presentation, SlideAttrs};
    ///
    /// let mut presentation = Presentation::new();
    /// let only = ["", "handout", "draft"].map(|tag| decker_doc::tags_in([tag]));
    /// let ids = only.map(|only| presentation.push_slide(SlideAttrs { only, ..SlideAttrs::default() }));
    /// let shown = presentation.shown();
    /// let of = |rank: usize| (shown.editions[rank].edition.id.as_str(), shown.editions[rank].slides.len());
    /// assert_eq!([of(0), of(1), of(2)], [("talk", 1), ("handout", 2), ("all", 3)]);
    /// assert_eq!((shown.numbers[1].talk.clone(), shown.numbers[1].handout.as_deref()), (None, Some("1.1")));
    /// ```
    pub fn shown(&self) -> SlidesShown {
        let slides = self.slides();
        let editions = self.editions().into_iter().map(|edition| {
            let is_shown = |slide: &&Slide| edition.id == EVERYTHING || slide.attrs.readers().are_of(&edition.shows);
            let slides = slides.iter().filter(is_shown).map(|slide| slide.id).collect();
            EditionSlides { edition, slides }
        });
        let numbers = slides.iter().enumerate().map(|(rank, slide)| SlideNumber {
            slide: slide.id,
            talk: number_in(self, rank, Output::Talk).map(|number| number.label),
            handout: number_in(self, rank, Output::Handout).map(|number| number.label),
            title: slide.title(),
        });
        SlidesShown { editions: editions.collect(), numbers: numbers.collect() }
    }

    /// The edition of its own with this id.
    pub fn own_edition(&self, id: &str) -> Option<&Edition> {
        self.own_editions().find(|edition| edition.id == id)
    }

    /// The editions of its own.
    fn own_editions(&self) -> impl Iterator<Item = &Edition> {
        self.meta.editions.iter().filter(|edition| !is_built_in(&edition.id))
    }
}

/// Whether an id is that of an edition every presentation has.
pub fn is_built_in(id: &str) -> bool {
    [Output::Talk.id(), Output::Handout.id(), EVERYTHING].contains(&id)
}

/// How many of some slides are in an output.
fn slides_in(slides: &[Slide], output: Output) -> usize {
    slides.iter().filter(|slide| slide.attrs.is_in(output)).count()
}

/// The number of a slide, and how many there are: "2 / 12".
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct OfAll {
    /// Its number.
    label: String,
    /// The count beside it.
    count: usize,
}

/// The number of the slide of a rank (from 0) in an output, in the way the presentation chose (see the top of this
/// module); `None` when the slide is not in it.
///
/// A presentation without a slide in its talk is a handout alone: its slides are counted.
pub(crate) fn number_in(presentation: &Presentation, rank: usize, output: Output) -> Option<OfAll> {
    let slides = presentation.slides();
    let attrs = &slides.get(rank)?.attrs;
    if !attrs.is_in(output) {
        return None;
    }
    let by_talk = presentation.settings.slide_numbers == SlideNumbers::Talk;
    let counted = if by_talk && attrs.is_in(Output::Talk) { Output::Talk } else { output };
    let until = &slides[..=rank];
    let talk = slides_in(slides, Output::Talk);
    let count = if by_talk && talk > 0 { talk } else { slides_in(slides, output) };
    if !by_talk || counted == Output::Talk || talk == 0 {
        return Some(OfAll { label: slides_in(until, counted).to_string(), count });
    }
    // After the last slide of the talk before it, the ones that are only on paper.
    let start = until.iter().rposition(|slide| slide.attrs.is_in(Output::Talk)).map_or(0, |at| at + 1);
    let label = format!("{}.{}", slides_in(until, Output::Talk), slides_in(&until[start..], Output::Handout));
    Some(OfAll { label, count })
}

/// The number that the slide of a rank (from 0) shows: in the talk, or in the handout for a slide that is only there.
/// `None` for a draft. A copy made for a file ([`Presentation::printed`]) has the numbers of that file.
pub fn slide_label(presentation: &Presentation, rank: usize) -> Option<String> {
    Some(shown_number(presentation, rank)?.label)
}

/// How many slides there are beside the number of one: those of the talk, or those of the handout where it counts its
/// own.
pub fn slide_count(presentation: &Presentation, rank: usize) -> usize {
    let talk = || slides_in(presentation.slides(), Output::Talk);
    shown_number(presentation, rank).map_or_else(talk, |number| number.count)
}

/// See [`slide_label`] and [`slide_count`].
fn shown_number(presentation: &Presentation, rank: usize) -> Option<OfAll> {
    if let Some(kept) = presentation.kept_numbers.get(&presentation.slides().get(rank)?.id) {
        return Some(kept.clone());
    }
    [Output::Talk, Output::Handout].into_iter().find_map(|output| number_in(presentation, rank, output))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Presentation, SlideAttrs};

    /// The tags of a slide that is in both, only in the talk, only in the handout, a draft.
    const BOTH: &str = "";
    const TALK: &str = "talk";
    const PAPER: &str = "handout";

    /// A presentation whose slides have these tags, in order.
    fn slides(tags: &[&str]) -> Presentation {
        let mut presentation = Presentation::new();
        for tags in tags {
            presentation.push_slide(SlideAttrs { only: decker_doc::tags_in([tags]), ..SlideAttrs::default() });
        }
        presentation
    }

    #[test]
    fn a_slide_is_in_the_editions_that_show_one_of_its_tags() {
        let presentation = slides(&[BOTH, TALK, PAPER, DRAFT, "short", "talk short", "draft secret"]);
        let is = |test: fn(&SlideAttrs) -> bool| -> String {
            presentation.slides().iter().map(|slide| if test(&slide.attrs) { 'x' } else { '-' }).collect()
        };
        assert_eq!(is(|attrs| attrs.is_in(Output::Talk)), "xx---x-");
        assert_eq!(is(|attrs| attrs.is_in(Output::Handout)), "x-x----");
    }

    #[test]
    fn an_edition_of_its_own_has_its_slides_alone_and_says_nothing_of_the_others() {
        let mut talk = slides(&[BOTH, TALK, PAPER, DRAFT, "short", "talk short"]);
        let edition = |id: &str, shows: &str| Edition {
            id: id.into(),
            shows: decker_doc::tags_in([shows]),
            ..Edition::default()
        };
        // The id of the talk is taken.
        talk.meta.editions = vec![edition("short", "short"), edition("talk", "short")];
        let ids: Vec<String> = talk.editions().into_iter().map(|one| one.id).collect();
        assert_eq!(ids, ["talk", "handout", "short", "all"]);
    }

    /// The numbers of all the slides in an output, a hyphen for none.
    fn numbers(presentation: &Presentation, output: Option<Output>) -> String {
        let label = |rank| match output {
            Some(output) => number_in(presentation, rank, output).map(|number| number.label),
            None => slide_label(presentation, rank),
        };
        let of = |rank| label(rank).unwrap_or_else(|| "-".into());
        (0..presentation.slides().len()).map(of).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn the_handout_has_the_numbers_of_the_talk() {
        let presentation = slides(&[PAPER, BOTH, TALK, PAPER, DRAFT, PAPER, BOTH]);
        assert_eq!(numbers(&presentation, Some(Output::Talk)), "- 1 2 - - - 3");
        assert_eq!(numbers(&presentation, Some(Output::Handout)), "0.1 1 - 2.1 - 2.2 3");
        assert_eq!(numbers(&presentation, None), "0.1 1 2 2.1 - 2.2 3");
        assert_eq!((0..7).map(|rank| slide_count(&presentation, rank)).collect::<Vec<_>>(), [3; 7]);
        assert_eq!(slide_label(&presentation, 9), None);
        // With nothing to present, the handout counts its own.
        let paper = slides(&[PAPER, DRAFT, PAPER]);
        assert_eq!(numbers(&paper, Some(Output::Handout)), "1 - 2");
        assert_eq!(slide_count(&paper, 0), 2);
    }

    #[test]
    fn each_output_can_count_its_own_slides() {
        let mut presentation = slides(&[TALK, PAPER, PAPER, DRAFT, BOTH]);
        presentation.settings.slide_numbers = SlideNumbers::Each;
        assert_eq!(numbers(&presentation, Some(Output::Talk)), "1 - - - 2");
        assert_eq!(numbers(&presentation, Some(Output::Handout)), "- 1 2 - 3");
        // The editor: the number in the talk, else that in the handout.
        assert_eq!(numbers(&presentation, None), "1 1 2 - 2");
        assert_eq!(number_in(&presentation, 4, Output::Handout).map(|number| number.count), Some(3));
        assert_eq!((slide_count(&presentation, 4), slide_count(&presentation, 1)), (2, 3));
    }
}

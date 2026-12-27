//! Visibility: whether a slide is in the talk, in the handout, in both, or in neither.
//!
//! A presentation is made into two outputs ([`Output`]): the **talk** (what decker Talk
//! and Stage's present mode show, and the PDF of clicks) and the **handout** (the PDF of
//! one page a slide). A slide's [`Visibility`] says which of them it is in. A draft is in
//! neither: it stays in the editor only.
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
//! ```
//! use decker_slides::{slide_label, Output, Presentation, SlideAttrs, SlideNumbers, Visibility};
//!
//! let mut presentation = Presentation::new();
//! for visibility in [Visibility::Everywhere, Visibility::HandoutOnly, Visibility::Everywhere] {
//!     presentation.push_slide(SlideAttrs { visibility, ..SlideAttrs::default() });
//! }
//!
//! let number = |presentation: &Presentation, rank| slide_label(presentation, rank, Some(Output::Handout));
//! assert_eq!(number(&presentation, 1).as_deref(), Some("1.1"));
//! assert_eq!(number(&presentation, 2).as_deref(), Some("2"));
//!
//! presentation.settings.slide_numbers = SlideNumbers::Each;
//! assert_eq!(number(&presentation, 2).as_deref(), Some("3"));
//! ```

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::presentation::Presentation;
use crate::slide::Slide;

/// Where a slide is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum Visibility {
    /// In the talk and in the handout.
    #[default]
    Everywhere,
    /// In the talk only: left out of the handout.
    TalkOnly,
    /// In the handout only: skipped when presenting.
    HandoutOnly,
    /// In neither: kept in the editor only.
    Draft,
}

/// What a presentation is made into.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum Output {
    /// What is presented: decker Talk, present mode, the PDF of clicks.
    Talk,
    /// What is printed: the PDF of one page a slide.
    Handout,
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

impl Visibility {
    /// Whether a slide of this visibility is in an output.
    pub fn is_in(self, output: Output) -> bool {
        matches!(
            (self, output),
            (Visibility::Everywhere, _)
                | (Visibility::TalkOnly, Output::Talk)
                | (Visibility::HandoutOnly, Output::Handout)
        )
    }
}

/// How many of some slides are in an output.
pub fn slides_in(slides: &[Slide], output: Output) -> usize {
    slides.iter().filter(|slide| slide.attrs.visibility.is_in(output)).count()
}

/// The output whose slides are counted for the number of a slide in `output` (`None` for the editor); `None` for a
/// slide without one: a draft, or a slide that is not in the output.
fn counted(presentation: &Presentation, visibility: Visibility, output: Option<Output>) -> Option<Output> {
    let shown = match output {
        Some(output) => Some(output).filter(|output| visibility.is_in(*output)),
        None => [Output::Talk, Output::Handout].into_iter().find(|output| visibility.is_in(*output)),
    }?;
    let of_talk = presentation.settings.slide_numbers == SlideNumbers::Talk && visibility.is_in(Output::Talk);
    Some(if of_talk { Output::Talk } else { shown })
}

/// The number of the slide of a rank (from 0) in an output, or as the editor shows it (`None`), in the way the
/// presentation chose (see the top of this module); `None` when the slide has none.
///
/// A presentation without a slide in its talk is a handout alone: its slides are counted.
pub fn slide_label(presentation: &Presentation, rank: usize, output: Option<Output>) -> Option<String> {
    let slides = presentation.slides();
    let visibility = slides.get(rank)?.attrs.visibility;
    let counted = counted(presentation, visibility, output)?;
    let until = &slides[..=rank];
    let between = presentation.settings.slide_numbers == SlideNumbers::Talk && counted == Output::Handout;
    if !between || slides_in(slides, Output::Talk) == 0 {
        return Some(slides_in(until, counted).to_string());
    }
    // After the last slide of the talk before it, the ones that are only on paper.
    let start = until.iter().rposition(|slide| slide.attrs.visibility.is_in(Output::Talk)).map_or(0, |at| at + 1);
    Some(format!("{}.{}", slides_in(until, Output::Talk), slides_in(&until[start..], Output::Handout)))
}

/// How many slides there are beside the number of one in an output, or in the editor (`None`): those of the talk, or
/// those of the output where each counts its own.
pub fn slide_count(presentation: &Presentation, rank: usize, output: Option<Output>) -> usize {
    let slides = presentation.slides();
    let talk = slides_in(slides, Output::Talk);
    if presentation.settings.slide_numbers == SlideNumbers::Talk && talk > 0 {
        return talk;
    }
    let visibility = slides.get(rank).map(|slide| slide.attrs.visibility).unwrap_or_default();
    let shown = output.or_else(|| counted(presentation, visibility, None));
    slides_in(slides, shown.unwrap_or(Output::Talk))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Presentation, SlideAttrs};

    /// A presentation whose slides have these visibilities, in order.
    fn slides(visibilities: &[Visibility]) -> Presentation {
        let mut presentation = Presentation::new();
        for visibility in visibilities {
            presentation.push_slide(SlideAttrs { visibility: *visibility, ..SlideAttrs::default() });
        }
        presentation
    }

    #[test]
    fn each_visibility_is_in_its_outputs() {
        let both = |visibility: Visibility| (visibility.is_in(Output::Talk), visibility.is_in(Output::Handout));
        assert_eq!(both(Visibility::Everywhere), (true, true));
        assert_eq!(both(Visibility::TalkOnly), (true, false));
        assert_eq!(both(Visibility::HandoutOnly), (false, true));
        assert_eq!(both(Visibility::Draft), (false, false));
        assert_eq!(Visibility::default(), Visibility::Everywhere);
    }

    /// The numbers of all the slides in an output, a hyphen for none.
    fn numbers(presentation: &Presentation, output: Option<Output>) -> String {
        let of = |rank| slide_label(presentation, rank, output).unwrap_or_else(|| "-".into());
        (0..presentation.slides().len()).map(of).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn the_handout_has_the_numbers_of_the_talk() {
        use Visibility::*;
        let presentation = slides(&[HandoutOnly, Everywhere, TalkOnly, HandoutOnly, Draft, HandoutOnly, Everywhere]);
        assert_eq!(numbers(&presentation, Some(Output::Talk)), "- 1 2 - - - 3");
        assert_eq!(numbers(&presentation, Some(Output::Handout)), "0.1 1 - 2.1 - 2.2 3");
        assert_eq!(numbers(&presentation, None), "0.1 1 2 2.1 - 2.2 3");
        for output in [None, Some(Output::Talk), Some(Output::Handout)] {
            assert_eq!(slide_count(&presentation, 3, output), 3);
        }
        assert_eq!(slide_label(&presentation, 9, None), None);
        // With nothing to present, the handout counts its own.
        let paper = slides(&[HandoutOnly, Draft, HandoutOnly]);
        assert_eq!(numbers(&paper, Some(Output::Handout)), "1 - 2");
        assert_eq!(slide_count(&paper, 0, Some(Output::Handout)), 2);
    }

    #[test]
    fn each_output_can_count_its_own_slides() {
        use Visibility::*;
        let mut presentation = slides(&[TalkOnly, HandoutOnly, HandoutOnly, Draft, Everywhere]);
        presentation.settings.slide_numbers = SlideNumbers::Each;
        assert_eq!(numbers(&presentation, Some(Output::Talk)), "1 - - - 2");
        assert_eq!(numbers(&presentation, Some(Output::Handout)), "- 1 2 - 3");
        // The editor: the number in the talk, else that in the handout.
        assert_eq!(numbers(&presentation, None), "1 1 2 - 2");
        assert_eq!(slide_count(&presentation, 4, Some(Output::Handout)), 3);
        assert_eq!((slide_count(&presentation, 4, None), slide_count(&presentation, 1, None)), (2, 3));
    }
}

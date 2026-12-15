//! Visibility: whether a slide is in the talk, in the handout, in both, or in neither.
//!
//! A presentation is made into two outputs ([`Output`]): the **talk** (what decker Talk
//! and Stage's present mode show, and the PDF of clicks) and the **handout** (the PDF of
//! one page a slide). A slide's [`Visibility`] says which of them it is in. A draft is in
//! neither: it stays in the editor only.
//!
//! The numbers of the slides (`{{slide}}`, `{{slides}}`) count the slides of one
//! output, so a slide may have one number in the talk and another in the handout
//! ([`slide_number`], [`slide_count`]). The editor shows a slide's talk number when it is
//! in the talk, else its handout number, and none for a draft ([`editor_number`]).
//!
//! ```
//! use decker_slides::{slide_number, Output, Presentation, SlideAttrs, Visibility};
//!
//! let mut presentation = Presentation::new();
//! presentation.push_slide(SlideAttrs { visibility: Visibility::HandoutOnly, ..SlideAttrs::default() });
//! presentation.push_slide(SlideAttrs::default());
//!
//! assert_eq!(slide_number(presentation.slides(), 1, Output::Talk), Some(1));
//! assert_eq!(slide_number(presentation.slides(), 1, Output::Handout), Some(2));
//! ```

use serde::{Deserialize, Serialize};
use ts_rs::TS;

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

/// The number of the slide of a rank (from 0) in an output, from 1; `None` when the
/// slide is not in it.
pub fn slide_number(slides: &[Slide], index: usize, output: Output) -> Option<usize> {
    let slide = slides.get(index)?;
    if !slide.attrs.visibility.is_in(output) {
        return None;
    }
    Some(slides.iter().take(index + 1).filter(|slide| slide.attrs.visibility.is_in(output)).count())
}

/// How many slides an output has.
pub fn slide_count(slides: &[Slide], output: Output) -> usize {
    slides.iter().filter(|slide| slide.attrs.visibility.is_in(output)).count()
}

/// The output whose numbers the editor shows for a slide: the talk when the slide is in
/// it, else the handout; `None` for a draft.
pub fn editor_output(visibility: Visibility) -> Option<Output> {
    [Output::Talk, Output::Handout].into_iter().find(|output| visibility.is_in(*output))
}

/// The number the editor shows for the slide of a rank: its talk number, else its
/// handout number; `None` for a draft.
pub fn editor_number(slides: &[Slide], index: usize) -> Option<usize> {
    let output = editor_output(slides.get(index)?.attrs.visibility)?;
    slide_number(slides, index, output)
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

    #[test]
    fn numbers_count_the_slides_of_each_output() {
        use Visibility::*;
        let presentation = slides(&[TalkOnly, HandoutOnly, Draft, Everywhere]);
        let all = presentation.slides();
        let talk: Vec<_> = (0..4).map(|index| slide_number(all, index, Output::Talk)).collect();
        let handout: Vec<_> = (0..4).map(|index| slide_number(all, index, Output::Handout)).collect();
        assert_eq!(talk, [Some(1), None, None, Some(2)]);
        assert_eq!(handout, [None, Some(1), None, Some(2)]);
        assert_eq!((slide_count(all, Output::Talk), slide_count(all, Output::Handout)), (2, 2));
        let editor: Vec<_> = (0..4).map(|index| editor_number(all, index)).collect();
        assert_eq!(editor, [Some(1), Some(1), None, Some(2)]);
        assert_eq!(slide_number(all, 9, Output::Talk), None);
    }
}

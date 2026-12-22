// What the review panel of a presentation says of its comments and of the changes that wait
// for a decision (`SlidesReview`, kept beside the slides on the Rust side: review.rs of
// decker-slides).

import type { CommentOn } from "../wire/CommentOn";
import type { Presentation } from "../wire/Presentation";
import type { Proposal } from "../wire/Proposal";
import type { SlideId } from "../wire/SlideId";
import type { SlideSelection } from "../wire/SlideSelection";
import { say } from "../words/words";
import { chosenElements, onSlide } from "./selection";

/** The slide a proposal is about: one of the presentation, or the one it would add. */
export function slideOf(proposal: Proposal): SlideId {
  const { what } = proposal;
  return what.type === "Add" || what.type === "Change" ? what.value.slide.id : what.value.slide;
}

/** The rank of a slide from 1; 0 when it is not in the presentation. */
export function rankOf(model: Presentation, slide: SlideId | null): number {
  return model.slides.findIndex((one) => one.id === slide) + 1;
}

/** What a proposal would do, in a few words: "Slide 3 changes". */
export function headline(model: Presentation, proposal: Proposal): string {
  const number = rankOf(model, slideOf(proposal));
  switch (proposal.what.type) {
    case "Add": {
      const after = rankOf(model, proposal.what.value.after);
      return after === 0 ? say("review.newSlide") : say("review.newSlideAfter", { number: after });
    }
    case "Remove":
      return say("review.slideRemoved", { number });
    case "Change":
      return say("review.slideChanged", { number });
    case "Move": {
      const after = rankOf(model, proposal.what.value.after);
      return after === 0 ? say("review.slideMovedFirst", { number }) : say("review.slideMoved", { number, after });
    }
  }
}

/** What a new comment is about: the one element chosen, else the slide shown. */
export function commentedNow(selection: SlideSelection | null | undefined, slide: SlideId | null): CommentOn {
  const chosen = chosenElements(selection);
  return { slide, element: slide !== null && chosen.length === 1 ? chosen[0]! : null };
}

/** What a comment is about, in words. */
export function aboutInWords(model: Presentation, on: CommentOn): string {
  if (on.slide === null) return say("review.onAll");
  const number = rankOf(model, on.slide);
  if (number === 0) return say("review.slideGone");
  return say(on.element === null ? "review.onSlide" : "review.onElement", { number });
}

/** What to select to show what a comment is about; `null` when it is gone, or is about everything. */
export function selectionOn(model: Presentation, on: CommentOn): SlideSelection | null {
  if (on.slide === null) return null;
  const slide = model.slides.find((one) => one.id === on.slide);
  if (!slide) return null;
  // One inside a group is shown by its slide: the group is opened by a double click.
  if (!slide.elements.some((element) => element.id === on.element)) return onSlide(slide.id);
  return { type: "Elements", value: { container: { type: "Slide", value: slide.id }, elements: [on.element!] } };
}

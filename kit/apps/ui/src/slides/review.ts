// What the review panel of a presentation says of its comments and of the changes that wait
// for a decision (`SlidesReview`, kept beside the slides on the Rust side: review.rs of
// decker-slides).

import type { CommentOn } from "../wire/CommentOn";
import type { ElementFrame } from "../wire/ElementFrame";
import type { ElementId } from "../wire/ElementId";
import type { Point } from "../wire/Point";
import type { Presentation } from "../wire/Presentation";
import type { Proposal } from "../wire/Proposal";
import type { Size } from "../wire/Size";
import type { Slide } from "../wire/Slide";
import type { SlideComment } from "../wire/SlideComment";
import type { SlideId } from "../wire/SlideId";
import type { SlideSelection } from "../wire/SlideSelection";
import { say } from "../words/words";
import { labelOf } from "./arrange";
import { centerOf, rotated } from "./geometry";
import { findElement } from "./model";
import { chosenElements, onSlide } from "./selection";

/** The slide a proposal is about: one of the presentation, or the one it would add; `null` for a layout, a theme or the title block. */
export function slideOf(proposal: Proposal): SlideId | null {
  const { what } = proposal;
  if (what.type === "Design" || what.type === "Head") return null;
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
    case "Design": {
      const { name } = proposal.what.value;
      const theme = model.themes.some((one) => one.name === name);
      return say(theme ? "review.themeChanged" : "review.layoutChanged", { name });
    }
    case "Head":
      return say("review.headChanged");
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
  if (on.element === null) return say("review.onSlide", { number });
  const element = findElement(model, on.element);
  return element ? say("review.onNamed", { name: labelOf(element), number }) : say("review.onElement", { number });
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

/** A mark on the canvas: what it is about, its comments, and where its top left corner is, in pixels of the slide. */
export type CommentMark = { element: ElementId | null; comments: SlideComment[]; x: number; y: number };

/** The room of a mark, in pixels, with a little space around it. */
const MARK = 26;

/**
 * The marks of the comments of a slide that are not resolved, one for each thing commented. One about
 * an element that is gone is beside the slide, as one about the slide itself.
 */
export function commentMarks(
  comments: SlideComment[],
  slide: Slide,
  frames: ElementFrame[],
  size: Size,
  scale: number,
): CommentMark[] {
  const marks: CommentMark[] = [];
  for (const one of comments) {
    if (one.on.slide !== slide.id || one.comment.resolved) continue;
    const frame = frames.find((other) => other.element === one.on.element);
    const element = frame?.element ?? null;
    const known = marks.find((mark) => mark.element === element);
    if (known) {
      known.comments.push(one);
      continue;
    }
    // Above the corner, clear of the handle that resizes the element.
    const { x, y } = frame ? topRight(frame) : { x: size.width, y: 0 };
    const place = frame ? { x: Math.min(x * scale, size.width * scale) - MARK, y: y * scale - MARK - 4 } : { x: size.width * scale + 6, y: 0 };
    // Two things whose corners are together have their marks side by side.
    while (marks.some((mark) => Math.abs(mark.x - place.x) < MARK && Math.abs(mark.y - place.y) < MARK)) place.x -= MARK;
    marks.push({ element, comments: [one], ...place });
  }
  return marks;
}

/** The top right corner of an element on its slide, rotated with it. */
function topRight({ rect, rotation }: ElementFrame): Point {
  return rotated({ x: rect.x + rect.width, y: rect.y }, centerOf(rect), rotation);
}

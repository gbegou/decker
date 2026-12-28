// Visibility: whether a slide is in the talk, the handout, both, or neither (a draft).
// The model is in Rust (`decker_slides::Visibility`); these are the few things the
// windows need of it: which slides are presented, which number the editor shows (in the
// sorter and in the status bar) and the mark of a thumbnail.

import type { Slide } from "../wire/Slide";
import type { SlideId } from "../wire/SlideId";
import type { SlideNumbers } from "../wire/SlideNumbers";
import type { Visibility } from "../wire/Visibility";
import type { Words } from "../words/en";

/** What a presentation is made into: the talk (presented) or the handout (printed). */
export type Output = "Talk" | "Handout";

/** Whether a slide of a visibility is in an output. */
export function isIn(visibility: Visibility, output: Output): boolean {
  if (visibility === "Everywhere") return true;
  return output === "Talk"
    ? visibility === "TalkOnly"
    : visibility === "HandoutOnly";
}

/** The four visibilities, in the order they are offered, with their words. */
export const VISIBILITIES: { value: Visibility; words: keyof Words }[] = [
  { value: "Everywhere", words: "visibilityEverywhere" },
  { value: "TalkOnly", words: "visibilityTalkOnly" },
  { value: "HandoutOnly", words: "visibilityHandoutOnly" },
  { value: "Draft", words: "visibilityDraft" },
];

/** The numbers of one slide: in the talk and in the handout; `null` where it is not shown. */
export interface NumbersOfSlide {
  /** Its number in the talk. */
  talk: string | null;
  /** Its number in the handout: that of the talk, or one between two of them ("12.1"), or its own. */
  handout: string | null;
}

/**
 * The numbers of each slide in the talk and in the handout, as Rust counts them
 * (`decker_slides::slide_label`). The sorter shows the talk's number beside a thumbnail, and
 * the handout's inside the mark of a slide that is only in the handout, so two slides never
 * show the same number side by side.
 */
export function slideNumbers(slides: readonly Slide[], way: SlideNumbers): Map<SlideId, NumbersOfSlide> {
  const numbers = new Map<SlideId, NumbersOfSlide>();
  const own = way === "each" || !slides.some((slide) => isIn(slide.attrs.visibility, "Talk"));
  let talk = 0;
  let handout = 0;
  let between = 0;
  for (const slide of slides) {
    const inTalk = isIn(slide.attrs.visibility, "Talk");
    const inHandout = isIn(slide.attrs.visibility, "Handout");
    if (inTalk) {
      talk += 1;
      between = 0;
    } else if (inHandout) between += 1;
    if (inHandout) handout += 1;
    const onPaper = own ? `${handout}` : inTalk ? `${talk}` : `${talk}.${between}`;
    numbers.set(slide.id, { talk: inTalk ? `${talk}` : null, handout: inHandout ? onPaper : null });
  }
  return numbers;
}

/** The words of the status bar for the slide shown, before they are filled: a name and its holes. */
export interface ShownWords {
  words: keyof Words;
  values: Record<string, number | string>;
}

/**
 * What the status bar says of the slide shown, the editor's rule: its number in the talk
 * and how many slides the talk has, with its number in the handout beside when that is another
 * one ("Slide 7 (handout 9) of 12", when each counts its own); a slide of the handout only by
 * its handout number; a draft by no number. `null` for a slide not in the list.
 */
export function shownNumber(slides: readonly Slide[], way: SlideNumbers, id: SlideId): ShownWords | null {
  const numbers = slideNumbers(slides, way).get(id);
  if (!numbers) return null;
  const count = (output: Output) => slides.filter((slide) => isIn(slide.attrs.visibility, output)).length;
  const { talk, handout } = numbers;
  if (talk !== null && handout !== null && handout !== talk) {
    return { words: "slideStatus.shownBoth", values: { number: talk, handout, count: count("Talk") } };
  }
  if (talk !== null) return { words: "slideStatus.shown", values: { number: talk, count: count("Talk") } };
  // "12.1 of 50" would say that it is one of the 50.
  if (handout?.includes(".")) return { words: "slideStatus.shownBetween", values: { number: handout } };
  if (handout !== null) return { words: "slideStatus.shownHandout", values: { number: handout, count: count("Handout") } };
  return { words: "slideStatus.shownDraft", values: {} };
}

/** The mark a thumbnail shows for a visibility: a sign and the words of its tooltip; none when everywhere. */
export function markOf(
  visibility: Visibility,
): { sign: string; words: keyof Words } | null {
  switch (visibility) {
    case "TalkOnly":
      return { sign: "T", words: "visibility.talkOnly.mark" };
    case "HandoutOnly":
      return { sign: "H", words: "visibility.handoutOnly.mark" };
    case "Draft":
      return { sign: "D", words: "visibility.draft.mark" };
    default:
      return null;
  }
}

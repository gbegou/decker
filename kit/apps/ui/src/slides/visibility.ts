// Visibility: whether a slide is in the talk, the handout, both, or neither (a draft).
// The model is in Rust (`decker_slides::Visibility`); these are the few things the
// windows need of it: which slides are presented, which number the editor shows (in the
// sorter and in the status bar), the mark of a thumbnail, and the toggle of a draft.

import type { Slide } from "../wire/Slide";
import type { SlideId } from "../wire/SlideId";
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
  { value: "Everywhere", words: "visibility.everywhere" },
  { value: "TalkOnly", words: "visibility.talkOnly" },
  { value: "HandoutOnly", words: "visibility.handoutOnly" },
  { value: "Draft", words: "visibility.draft" },
];

/** The numbers of one slide: in the talk and in the handout; `null` where it is not shown. */
export interface SlideNumbers {
  /** Its number among the slides of the talk. */
  talk: number | null;
  /** Its number among the slides of the handout. */
  handout: number | null;
}

/**
 * The numbers of each slide in the talk and in the handout. The sorter shows the talk's
 * number beside a thumbnail, and the handout's inside the mark of a slide that is only
 * in the handout, so two slides never show the same number side by side.
 */
export function slideNumbers(
  slides: readonly Slide[],
): Map<SlideId, SlideNumbers> {
  const numbers = new Map<SlideId, SlideNumbers>();
  let talk = 0;
  let handout = 0;
  for (const slide of slides) {
    const inTalk = isIn(slide.attrs.visibility, "Talk");
    const inHandout = isIn(slide.attrs.visibility, "Handout");
    if (inTalk) talk += 1;
    if (inHandout) handout += 1;
    numbers.set(slide.id, {
      talk: inTalk ? talk : null,
      handout: inHandout ? handout : null,
    });
  }
  return numbers;
}

/** The words of the status bar for the slide shown, before they are filled: a name and its holes. */
export interface ShownWords {
  words: keyof Words;
  values: Record<string, number>;
}

/**
 * What the status bar says of the slide shown, the editor's rule: its number in the talk
 * and how many slides the talk has, with its number in the handout beside when that differs
 * ("Slide 7 (handout 9) of 12": slides of the talk only come before it); a slide of the
 * handout only by its handout number; a draft by no number. With every slide in both, the
 * number is the slide's rank, as before visibilities. `null` for a slide not in the list.
 */
export function shownNumber(slides: readonly Slide[], id: SlideId): ShownWords | null {
  const numbers = slideNumbers(slides).get(id);
  if (!numbers) return null;
  const count = (output: Output) => slides.filter((slide) => isIn(slide.attrs.visibility, output)).length;
  const { talk, handout } = numbers;
  if (talk !== null && handout !== null && handout !== talk) {
    return { words: "slideStatus.shownBoth", values: { number: talk, handout, count: count("Talk") } };
  }
  if (talk !== null) return { words: "slideStatus.shown", values: { number: talk, count: count("Talk") } };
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

/** The visibility the "Draft" command gives: a draft goes back to everywhere, any other becomes a draft. */
export function toggledDraft(visibility: Visibility): Visibility {
  return visibility === "Draft" ? "Everywhere" : "Draft";
}

// Visibility: whether a slide is in the talk, the handout, both, or neither (a draft).
// The model is in Rust (`decker_slides::Visibility`); these are the few things the
// windows need of it: which slides are presented, which number the editor shows, the
// mark of a thumbnail, and the toggle of a draft.

import type { Slide } from "../wire/Slide";
import type { SlideId } from "../wire/SlideId";
import type { Visibility } from "../wire/Visibility";
import type { Words } from "../words/en";

/** What a presentation is made into: the talk (presented) or the handout (printed). */
export type Output = "Talk" | "Handout";

/** Whether a slide of a visibility is in an output. */
export function isIn(visibility: Visibility, output: Output): boolean {
  if (visibility === "Everywhere") return true;
  return output === "Talk" ? visibility === "TalkOnly" : visibility === "HandoutOnly";
}

/** The four visibilities, in the order they are offered, with their words. */
export const VISIBILITIES: { value: Visibility; words: keyof Words }[] = [
  { value: "Everywhere", words: "visibility.everywhere" },
  { value: "TalkOnly", words: "visibility.talkOnly" },
  { value: "HandoutOnly", words: "visibility.handoutOnly" },
  { value: "Draft", words: "visibility.draft" },
];

/**
 * The number the editor shows for each slide: its number in the talk when it is in the
 * talk, else in the handout; `null` for a draft. The same rule as the editor's pages.
 */
export function editorNumbers(slides: readonly Slide[]): Map<SlideId, number | null> {
  const numbers = new Map<SlideId, number | null>();
  let talk = 0;
  let handout = 0;
  for (const slide of slides) {
    const visibility = slide.attrs.visibility;
    if (isIn(visibility, "Talk")) talk += 1;
    if (isIn(visibility, "Handout")) handout += 1;
    if (isIn(visibility, "Talk")) numbers.set(slide.id, talk);
    else if (isIn(visibility, "Handout")) numbers.set(slide.id, handout);
    else numbers.set(slide.id, null);
  }
  return numbers;
}

/** The mark a thumbnail shows for a visibility: a sign and the words of its tooltip; none when everywhere. */
export function markOf(visibility: Visibility): { sign: string; words: keyof Words } | null {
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

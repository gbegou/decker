// Show in: the tags of one slide as a place, and the mark of its thumbnail. Which slides an edition has is not
// worked out here: the session says it (`editions.ts`).

import type { Words } from "../words/en";
import { say } from "../words/words";

/** The tag of the slides that stay in the editor. */
const DRAFT = "draft";

/** The tags decker gives a meaning to. */
const BUILT_IN: readonly string[] = ["talk", "handout", DRAFT];

/** Where a slide is shown: in the talk and the handout, in one of them, in editions of one's own only, or nowhere. */
export type Place = "both" | "talk" | "handout" | "own" | "draft";

/** The tags of a slide that are for editions of one's own. */
export const ownTags = (only: readonly string[]): string[] => only.filter((tag) => !BUILT_IN.includes(tag));

/** Where a slide with these tags is shown. */
export function placeOf(only: readonly string[]): Place {
  const [talk, handout] = ["talk", "handout"].map((tag) => only.length === 0 || only.includes(tag));
  if (talk || handout) return talk && handout ? "both" : talk ? "talk" : "handout";
  return ownTags(only).length > 0 ? "own" : "draft";
}

/** The tags that show a slide at a place. Those for editions of one's own stay, except on a draft. */
export function tagsAt(only: readonly string[], place: Place): string[] {
  const own = ownTags(only);
  switch (place) {
    case "both":
      return own.length > 0 ? ["talk", "handout", ...own] : [];
    case "own":
      return own;
    case "draft":
      return [DRAFT];
    default:
      return [place, ...own];
  }
}

/** The places to choose from, in the order they are offered, with their words. */
export const PLACES: { value: Place; words: keyof Words }[] = [
  { value: "both", words: "showInBoth" },
  { value: "talk", words: "showInTalk" },
  { value: "handout", words: "showInHandout" },
  { value: "draft", words: "slideDraft" },
];

/** The mark a thumbnail shows for the tags of its slide: a sign and its tooltip; none when it is in both outputs. */
export function markOf(only: readonly string[]): { place: Place; sign: string; tip: string } | null {
  const place = placeOf(only);
  switch (place) {
    case "talk":
      return { place, sign: "T", tip: say("showIn.talk.mark") };
    case "handout":
      return { place, sign: "H", tip: say("showIn.handout.mark") };
    case "draft":
      return { place, sign: "D", tip: say("showIn.draft.mark") };
    case "own": {
      const tags = ownTags(only).join(", ");
      return { place, sign: tags, tip: say("showIn.own.mark", { tags }) };
    }
    default:
      return null;
  }
}

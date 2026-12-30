// The editions of a presentation: the talk, the handout, and its own.
// The session works out which slides each has and their numbers (`decker_slides::Presentation::shown`), and sends them
// with the presentation. Here is only how the windows find their way in that.

import { EVERYTHING, TALK, HANDOUT } from "../document/editions.svelte";
import type { Edition } from "../wire/Edition";
import type { SlideId } from "../wire/SlideId";
import type { SlideNumber } from "../wire/SlideNumber";
import type { SlidesModel } from "../wire/SlidesModel";
import type { Words } from "../words/en";
import { ownTags } from "./showIn";

/** The ids an edition of one's own cannot have. */
export const TAKEN: readonly string[] = [TALK, HANDOUT];

/** The editions a presentation can be seen or presented in: the talk, the handout, its own, and every slide. */
export const editionsOf = (model: SlidesModel | null): Edition[] => (model?.shown.editions ?? []).map((one) => one.edition);

/** The editions a presentation has of its own. */
export const ownEditions = (model: SlidesModel | null): Edition[] =>
  editionsOf(model).filter((one) => !TAKEN.includes(one.id) && one.id !== EVERYTHING);

/** The slides of an edition; those of the talk for `null`, and for one that is gone. */
export function slidesIn(model: SlidesModel, edition: string | null): SlideId[] {
  const of = (id: string | null) => model.shown.editions.find((one) => one.edition.id === id);
  return (of(edition) ?? of(TALK))?.slides ?? [];
}

/** The numbers of each slide in the talk and in the handout. */
export const numbersOf = (model: SlidesModel | null): Map<SlideId, SlideNumber> =>
  new Map((model?.shown.numbers ?? []).map((one) => [one.slide, one]));

/** The words of the status bar for the slide shown, before they are filled: a name and its holes. */
export interface ShownWords {
  words: keyof Words;
  values: Record<string, number | string>;
}

/**
 * What the status bar says of the slide shown, the editor's rule: its number in the talk
 * and how many slides the talk has, with its number in the handout beside when that is another
 * one ("Slide 7 (handout 9) of 12", when each counts its own); a slide of the handout only by
 * its handout number; any other by no number. `null` for a slide not in the list.
 */
export function shownNumber(model: SlidesModel, id: SlideId): ShownWords | null {
  const numbers = numbersOf(model).get(id);
  if (!numbers) return null;
  const count = (edition: string) => slidesIn(model, edition).length;
  const { talk, handout } = numbers;
  if (talk !== null && handout !== null && handout !== talk) {
    return { words: "slideStatus.shownBoth", values: { number: talk, handout, count: count("talk") } };
  }
  if (talk !== null) return { words: "slideStatus.shown", values: { number: talk, count: count("talk") } };
  // "12.1 of 50" would say that it is one of the 50.
  if (handout?.includes(".")) return { words: "slideStatus.shownBetween", values: { number: handout } };
  if (handout !== null) return { words: "slideStatus.shownHandout", values: { number: handout, count: count("handout") } };
  const own = ownTags(model.slides.find((slide) => slide.id === id)?.attrs.only ?? []);
  if (own.length > 0) return { words: "slideStatus.shownOwn", values: { tags: own.join(", ") } };
  return { words: "slideStatus.shownDraft", values: {} };
}

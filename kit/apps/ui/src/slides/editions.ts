// The editions of a presentation: the talk, the handout, and its own.
// The session works out which slides each has and their numbers (`decker_slides::Presentation::shown`), and sends them
// with the presentation. Here is only how the windows find their way in that.

import { DRAFT, editionName, EVERYTHING, HANDOUT, TALK } from "../document/editions.svelte";
import type { Place } from "../commands/search";
import type { Edition } from "../wire/Edition";
import type { ExportFormat } from "../wire/ExportFormat";
import type { SlideId } from "../wire/SlideId";
import type { SlideNumber } from "../wire/SlideNumber";
import type { SlidesModel } from "../wire/SlidesModel";
import type { SlidesPages } from "../wire/SlidesPages";
import type { Words } from "../words/en";
import { say } from "../words/words";

/** The ids an edition of one's own cannot have. */
export const TAKEN: readonly string[] = [TALK, HANDOUT];

/** The tags decker gives a meaning to, in the order they are offered. */
export const BUILT_IN: readonly string[] = [TALK, HANDOUT, DRAFT];

/** The tags of a slide that are for editions of one's own. */
export const ownTags = (only: readonly string[]): string[] => only.filter((tag) => !BUILT_IN.includes(tag));

/** The tags of one's own in a presentation: on its slides, then in its editions. */
export const tagsInUse = (model: SlidesModel | null): string[] =>
  ownTags([...new Set([...(model?.slides ?? []).flatMap((slide) => slide.attrs.only), ...ownEditions(model).flatMap((edition) => edition.shows)])]);

/** What a tag decker gives a meaning to is called; any other is called what it is. */
export const tagName = (tag: string): string => (BUILT_IN.includes(tag) ? say(`only.${tag}` as keyof Words) : tag);

/** The mark a thumbnail shows for the tags of its slide: a letter for the built-in ones, and its tooltip; `null` without tags. */
export function markOf(only: readonly string[]): { sign: string; tip: string } | null {
  if (only.length === 0) return null;
  const letters = BUILT_IN.filter((tag) => only.includes(tag)).map((tag) => tag.charAt(0).toUpperCase());
  const tip = only.join() === DRAFT ? tagName(DRAFT) : say("only.mark", { tags: only.map(tagName).join(", ") });
  return { sign: [...letters, ownTags(only).join(", ")].filter(Boolean).join(" "), tip };
}

/**
 * The edition a file has when nobody chooses: the talk for what is presented, else the handout. It is the rule of
 * `usual_of_slides` in `decker-doc`, for the windows to show what the export will do.
 */
export const usualEdition = (of: SlidesPages | ExportFormat): string =>
  of === "Clicks" || of === "Notes" || of === "PowerPoint" ? TALK : HANDOUT;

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

/** The slides, for the command palette: found by their number or their title. Those the edition `seen` leaves out say so. */
export function slidePlaces(model: SlidesModel | null, seen: string | null, go: (slide: SlideId) => void): Place[] {
  if (!model) return [];
  const kept = seen === null ? null : new Set(slidesIn(model, seen));
  const edition = editionsOf(model).find((one) => one.id === seen);
  return model.shown.numbers.map(({ slide, talk, handout, title }) => {
    const number = talk ?? handout;
    const words = number === null && title === "" ? "palette.slideUntitled" : number === null ? "palette.slideTitle" : title === "" ? "palette.slideNumber" : "palette.slide";
    const place = { key: `slide-${slide}`, name: say(words, { number: number ?? "", title }), go: () => go(slide) };
    return kept === null || kept.has(slide) || !edition ? place : { ...place, aside: say("palette.leftOut", { edition: editionName(edition, true) }) };
  });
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

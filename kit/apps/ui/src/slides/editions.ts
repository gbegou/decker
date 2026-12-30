// The editions of a presentation: the talk, the handout, and its own.
// The model is in Rust (`decker_slides::Presentation::editions`): a slide with tags is only in the editions that show
// one of them. These are the few things the windows need of it: which slides are presented, which the editor dims,
// which number it shows (in the sorter and in the status bar) and the mark of a thumbnail.

import { EVERYTHING, newEdition } from "../document/editions.svelte";
import type { Edition } from "../wire/Edition";
import type { Presentation } from "../wire/Presentation";
import type { Slide } from "../wire/Slide";
import type { SlideId } from "../wire/SlideId";
import type { SlideNumbers } from "../wire/SlideNumbers";
import type { Words } from "../words/en";
import { say } from "../words/words";

/** What every presentation is made into: the talk (presented) or the handout (printed). Also the tag each shows. */
export type Output = "talk" | "handout";

/** The tag of the slides that stay in the editor. */
const DRAFT = "draft";

/** The tags decker gives a meaning to. */
const BUILT_IN: readonly string[] = ["talk", "handout", DRAFT];

/** The ids an edition of one's own cannot have. */
export const TAKEN: readonly string[] = ["talk", "handout"];

/** Whether a slide with these tags is in an edition that shows some. */
export function isShown(only: readonly string[], shows: readonly string[]): boolean {
  return only.length === 0 || only.some((tag) => shows.includes(tag));
}

/** Whether a slide with these tags is in the talk, or in the handout. */
export const isIn = (only: readonly string[], output: Output): boolean => isShown(only, [output]);

/** The editions a presentation has of its own. */
export function ownEditions(presentation: Presentation | null): Edition[] {
  return (presentation?.meta.editions ?? []).filter((one) => !TAKEN.includes(one.id) && one.id !== EVERYTHING);
}

/** The editions a presentation can be seen or presented in: the talk, the handout, its own, and every slide. */
export function editionsOf(presentation: Presentation | null): Edition[] {
  const builtIn = (id: string, name: string, shows: string[]): Edition => ({ ...newEdition(id), name, shows });
  return [
    builtIn("talk", say("edition.talk"), ["talk"]),
    builtIn("handout", say("edition.handout"), ["handout"]),
    ...ownEditions(presentation),
    builtIn(EVERYTHING, say("edition.everySlide"), []),
  ];
}

/** The slides of an edition; those of the talk for `null`, and for one that is gone. */
export function slidesIn(presentation: Presentation, edition: string | null): Slide[] {
  if (edition === EVERYTHING) return presentation.slides;
  const shows = editionsOf(presentation).find((one) => one.id === edition)?.shows ?? ["talk"];
  return presentation.slides.filter((slide) => isShown(slide.attrs.only, shows));
}

/** Where a slide is shown: in the talk and the handout, in one of them, in editions of one's own only, or nowhere. */
export type Place = "both" | "talk" | "handout" | "own" | "draft";

/** The tags of a slide that are for editions of one's own. */
export const ownTags = (only: readonly string[]): string[] => only.filter((tag) => !BUILT_IN.includes(tag));

/** Where a slide with these tags is shown. */
export function placeOf(only: readonly string[]): Place {
  const [talk, handout] = [isIn(only, "talk"), isIn(only, "handout")];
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
  const own = way === "each" || !slides.some((slide) => isIn(slide.attrs.only, "talk"));
  let talk = 0;
  let handout = 0;
  let between = 0;
  for (const slide of slides) {
    const inTalk = isIn(slide.attrs.only, "talk");
    const inHandout = isIn(slide.attrs.only, "handout");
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
 * its handout number; any other by no number. `null` for a slide not in the list.
 */
export function shownNumber(slides: readonly Slide[], way: SlideNumbers, id: SlideId): ShownWords | null {
  const numbers = slideNumbers(slides, way).get(id);
  if (!numbers) return null;
  const count = (output: Output) => slides.filter((slide) => isIn(slide.attrs.only, output)).length;
  const { talk, handout } = numbers;
  if (talk !== null && handout !== null && handout !== talk) {
    return { words: "slideStatus.shownBoth", values: { number: talk, handout, count: count("talk") } };
  }
  if (talk !== null) return { words: "slideStatus.shown", values: { number: talk, count: count("talk") } };
  // "12.1 of 50" would say that it is one of the 50.
  if (handout?.includes(".")) return { words: "slideStatus.shownBetween", values: { number: handout } };
  if (handout !== null) return { words: "slideStatus.shownHandout", values: { number: handout, count: count("handout") } };
  const own = ownTags(slides.find((slide) => slide.id === id)?.attrs.only ?? []);
  if (own.length > 0) return { words: "slideStatus.shownOwn", values: { tags: own.join(", ") } };
  return { words: "slideStatus.shownDraft", values: {} };
}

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

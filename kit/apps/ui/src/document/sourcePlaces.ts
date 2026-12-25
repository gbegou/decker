// Where the blocks of a document, and the slides and elements of a presentation, are in its
// source: what lets the Source panel show the text of what is selected, and the page go to
// what is clicked in the text. The session says the places with the text (`SourceView`).

import type { SlideSelection } from "../wire/SlideSelection";
import type { Selection } from "../wire/Selection";
import type { SourcePlace } from "../wire/SourcePlace";
import type { SourceView } from "../wire/SourceView";
import { chosenElements } from "../slides/selection";

/** What a stretch of a source is about. */
export type SourceThing = Pick<SourcePlace, "block" | "slide" | "element">;

/** Whether two things are the same. */
export function sameThing(one: SourceThing | null, other: SourceThing | null): boolean {
  if (one === null || other === null) return one === other;
  return one.block === other.block && one.slide === other.slide && one.element === other.element;
}

/** What the cursor of a document is in: its block. */
export function thingOfDocument(selection: Selection | null | undefined): SourceThing | null {
  if (!selection || selection.type === "Nothing") return null;
  const block = selection.type === "Block" ? selection.value : selection.value.focus.block;
  return { block, slide: null, element: null };
}

/** What is selected of a presentation: the element, or the slide shown. */
export function thingOfSlides(selection: SlideSelection | null | undefined, slide: SourcePlace["slide"]): SourceThing | null {
  if (slide === null) return null;
  return { block: null, slide, element: chosenElements(selection)[0] ?? null };
}

/** Where a thing is; the slide of an element that is not in the text (one of a layout). */
export function placeOf(places: readonly SourcePlace[], thing: SourceThing | null): SourcePlace | null {
  if (!thing) return null;
  const found = places.find((place) => sameThing(place, thing));
  return found ?? (thing.element === null ? null : placeOf(places, { ...thing, element: null }));
}

/** What the text at an offset is about: the innermost thing around it, `null` beside them all. */
export function placeAt(places: readonly SourcePlace[], offset: number): SourcePlace | null {
  let best: SourcePlace | null = null;
  for (const place of places) {
    if (place.start > offset || offset > place.end) continue;
    if (!best || place.end - place.start < best.end - best.start) best = place;
  }
  return best;
}

/**
 * The file that a thing of a document is kept in, by its name; the main one for what is nowhere
 * in the text. `null` when the document is one file: there is nothing to say.
 */
export function fileOf(view: Pick<SourceView, "files" | "places">, thing: SourceThing | null): string | null {
  const at = placeOf(view.places, thing)?.start ?? 0;
  // The main file is the first, around all the others.
  const inside = view.files.slice(1).find((file) => file.start <= at && at < file.end);
  return (inside ?? view.files[0])?.file ?? null;
}

/**
 * What to replace in a text to make it another: the stretch between what both start with and
 * what both end with. The editor keeps its place in the rest.
 */
export function difference(before: string, after: string): { from: number; to: number; insert: string } | null {
  if (before === after) return null;
  const most = Math.min(before.length, after.length);
  let start = 0;
  while (start < most && before[start] === after[start]) start++;
  let end = 0;
  while (end < most - start && before[before.length - 1 - end] === after[after.length - 1 - end]) end++;
  return { from: start, to: before.length - end, insert: after.slice(start, after.length - end) };
}

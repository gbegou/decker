// Misspelled words as the window of a presentation keeps them: the list the session reports
// with its deltas, what is drawn from it, and the next word for F7.
//
// The session says which words are misspelled (ranges of a text, by slide); the host says
// where they are on the slide shown (boxes). This file holds the plain logic between the two
// and the notes field, with no window in it, so that it can be tested.

import type { ElementFrame } from "../wire/ElementFrame";
import type { ElementId } from "../wire/ElementId";
import type { Element } from "../wire/Element";
import type { Presentation } from "../wire/Presentation";
import type { SlideId } from "../wire/SlideId";
import type { SlideMisspelt } from "../wire/SlideMisspelt";
import type { SlideMisspellings } from "../wire/SlideMisspellings";
import type { SlidePart } from "../wire/SlidePart";
import type { SlidePosition } from "../wire/SlidePosition";
import type { SlideSelection } from "../wire/SlideSelection";
import type { SlideSite } from "../wire/SlideSite";
import type { SlideSquiggle } from "../wire/SlideSquiggle";
import type { Spot } from "../wire/Spot";

/** The misspelled words of the slides that have some, by slide. */
export type SlideWords = ReadonlyMap<SlideId, SlideMisspelt[]>;

/**
 * The list after a delta said `reported` (`null` when it said nothing about spelling). A
 * whole report replaces the list; otherwise each slide it names replaces that slide's
 * words, and a slide with no words is removed. The old list is not changed.
 */
export function applySlideMisspellings(current: SlideWords, reported: SlideMisspellings | null): SlideWords {
  if (reported === null) return current;
  const next = new Map(reported.whole ? [] : current);
  for (const { slide, words } of reported.slides) {
    if (words.length === 0) next.delete(slide);
    else next.set(slide, words);
  }
  return next;
}

/** How many misspelled words the list holds. */
export function countSlideWords(words: SlideWords): number {
  let count = 0;
  for (const list of words.values()) count += list.length;
  return count;
}

/** Whether two sites are the same text. */
export function sameSite(a: SlideSite, b: SlideSite): boolean {
  if (a.type === "Notes" && b.type === "Notes") return a.value.slide === b.value.slide;
  if (a.type === "Element" && b.type === "Element") {
    return a.value.element === b.value.element && JSON.stringify(a.value.part) === JSON.stringify(b.value.part);
  }
  return false;
}

/** The place of the caret when the selection is a bare caret in a text; `null` otherwise. */
export function caretOf(selection: SlideSelection | null): SlidePosition | null {
  if (selection?.type !== "Text") return null;
  const { from, to } = selection.value;
  const same = from.element === to.element && from.offset === to.offset && JSON.stringify(from.part) === JSON.stringify(to.part);
  return same ? to : null;
}

/** Whether the caret is in the word, or touching its first or last letter. */
export function holdsCaret(word: { site: SlideSite; start: number; end: number }, caret: SlidePosition | null): boolean {
  if (!caret || word.site.type !== "Element") return false;
  const { element, part } = word.site.value;
  if (caret.element !== element || JSON.stringify(caret.part) !== JSON.stringify(part)) return false;
  return word.start <= caret.offset && caret.offset <= word.end;
}

/** One line of a wavy underline on the slide: a box, the element it is in (to be rotated with it). */
export interface Underline {
  /** The element whose frame rotates the box. */
  element: ElementId;
  /** The box, in points of the page as if the element were not rotated. */
  box: Spot;
  /** Names the word and its line, to key the drawing by. */
  key: string;
}

/**
 * The lines to draw under the misspelled words of the elements of the slide, one for each line
 * a word runs over. The word the caret is in is left out: it is being typed. Words of the
 * notes have no boxes (the notes field draws its own).
 */
export function underlines(squiggles: SlideSquiggle[], caret: SlidePosition | null): Underline[] {
  const lines: Underline[] = [];
  for (const squiggle of squiggles) {
    if (squiggle.site.type !== "Element" || holdsCaret(squiggle, caret)) continue;
    const element = squiggle.site.value.element;
    squiggle.boxes.forEach((box, rank) => {
      lines.push({ element, box, key: `${element}:${JSON.stringify(squiggle.site.value)}:${squiggle.start}:${rank}` });
    });
  }
  return lines;
}

/** The frame of an element, to rotate what is drawn with it. */
export function frameOf(frames: ElementFrame[], element: ElementId): ElementFrame | undefined {
  return frames.find((frame) => frame.element === element);
}

/** The places of a text as indexes of a JavaScript string: a character outside the first plane takes two. */
export function indexOfPlace(value: string, place: number): number {
  return Array.from(value).slice(0, place).join("").length;
}

/** The place (a number of characters from the start) of an index of a JavaScript string. */
export function placeOfIndex(value: string, index: number): number {
  return Array.from(value.slice(0, index)).length;
}

/** A stretch of the notes, wrong or not, to draw. */
export interface Segment {
  text: string;
  wrong: boolean;
  /** For a misspelled word, the place it starts at (a number of characters from the start of the notes). */
  place?: number;
}

/**
 * The notes cut into stretches, the misspelled words marked, for the field that draws them
 * behind the text; `place` is where the word is in the notes, when the field counts otherwise
 * (a formula is one place there). `caret` is an index in `value`: the word it is in or touches is not marked.
 */
export function segments(value: string, words: { start: number; end: number; place?: number }[], caret: number | null): Segment[] {
  const found: Segment[] = [];
  let at = 0;
  const sorted = [...words].sort((a, b) => a.start - b.start);
  for (const word of sorted) {
    const start = indexOfPlace(value, word.start);
    const end = indexOfPlace(value, word.end);
    if (start < at || end > value.length) continue;
    if (caret !== null && start <= caret && caret <= end) continue;
    if (start > at) found.push({ text: value.slice(at, start), wrong: false });
    found.push({ text: value.slice(start, end), wrong: true, place: word.place ?? word.start });
    at = end;
  }
  if (at < value.length) found.push({ text: value.slice(at), wrong: false });
  return found;
}

/** The notes' words of a slide, as ranges. */
export function notesWords(words: SlideMisspelt[] | undefined): { start: number; end: number }[] {
  return (words ?? []).filter((word) => word.site.type === "Notes").map(({ start, end }) => ({ start, end }));
}

/** The order of an element's texts: paragraphs, then cells row by row, then the caption. */
function partRank(part: SlidePart): number {
  if (part.type === "Paragraph") return part.value;
  if (part.type === "Cell") return 1000 + part.value.row * 1000 + part.value.column;
  return 1e9;
}

/** The elements in reading order, groups opened. */
function flatten(elements: readonly Element[]): ElementId[] {
  return elements.flatMap((element) =>
    element.kind.type === "Group" ? [element.id, ...flatten(element.kind.value.elements)] : [element.id],
  );
}

/** Where a misspelled word is in the presentation, for finding the next. */
export interface Found {
  slide: SlideId;
  site: SlideSite;
  start: number;
}

/**
 * Every misspelled word in reading order: slide by slide, the elements as they are listed,
 * each element's texts in order, the notes last.
 */
export function inOrder(words: SlideWords, model: Presentation | null): Found[] {
  const list: { found: Found; key: number[] }[] = [];
  model?.slides.forEach((slide, rank) => {
    const elements = flatten(slide.elements);
    for (const word of words.get(slide.id) ?? []) {
      const where = word.site.type === "Element" ? elements.indexOf(word.site.value.element) : Infinity;
      const part = word.site.type === "Element" ? partRank(word.site.value.part) : 0;
      list.push({ found: { slide: slide.id, site: word.site, start: word.start }, key: [rank, where, part, word.start] });
    }
  });
  const before = (a: number[], b: number[]) => {
    for (let at = 0; at < a.length; at++) if (a[at] !== b[at]) return (a[at] ?? 0) < (b[at] ?? 0) ? -1 : 1;
    return 0;
  };
  return list.sort((a, b) => before(a.key, b.key)).map((entry) => entry.found);
}

/**
 * The next (or previous) misspelled word after the caret, going round at the ends; the caret
 * is in the text of an element of a slide. With no caret the first (or last) word of the slide
 * shown is the next. `null` when nothing is misspelled.
 */
export function stepFrom(
  list: Found[],
  caret: { slide: SlideId; position: SlidePosition | null } | null,
  forward: boolean,
  model: Presentation | null,
): Found | null {
  if (list.length === 0) return null;
  const rankOf = (slide: SlideId) => model?.slides.findIndex((one) => one.id === slide) ?? 0;
  const here = caret?.position ?? null;
  const index = (found: Found) => {
    const elements = model?.slides[rankOf(found.slide)] ? flatten(model.slides[rankOf(found.slide)]!.elements) : [];
    return found.site.type === "Element" ? elements.indexOf(found.site.value.element) : Infinity;
  };
  const key = (found: Found): number[] => [
    rankOf(found.slide),
    index(found),
    found.site.type === "Element" ? partRank(found.site.value.part) : 0,
    found.start,
  ];
  const mine = caret && here
    ? [rankOf(caret.slide), index({ slide: caret.slide, site: { type: "Element", value: { element: here.element, part: here.part } }, start: 0 }), partRank(here.part), here.offset]
    : caret
      ? [rankOf(caret.slide), forward ? -1 : Infinity, 0, 0]
      : [-1, 0, 0, 0];
  const compare = (a: number[], b: number[]) => {
    for (let at = 0; at < a.length; at++) if (a[at] !== b[at]) return (a[at] ?? 0) < (b[at] ?? 0) ? -1 : 1;
    return 0;
  };
  const ahead = forward ? list.filter((one) => compare(key(one), mine) > 0) : list.filter((one) => compare(key(one), mine) < 0);
  if (ahead.length > 0) return forward ? ahead[0]! : ahead[ahead.length - 1]!;
  return forward ? list[0]! : list[list.length - 1]!;
}

/**
 * The points of a wavy line from `left` to `right` at height `y`: up and down by `amplitude`
 * every `step`, as a string for an SVG polyline. Both sizes are in the units of the drawing.
 */
export function wave(left: number, right: number, y: number, step: number, amplitude: number): string {
  const points: string[] = [];
  let up = false;
  for (let x = left; x < right + step; x += step) {
    points.push(`${Math.min(x, right)},${up ? y - amplitude : y}`);
    up = !up;
  }
  return points.join(" ");
}

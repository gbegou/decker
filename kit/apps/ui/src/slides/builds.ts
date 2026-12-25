// The builds of a slide as the builds panel shows and makes them: the steps a button
// adds (appear, disappear, a color, a move), the word that names a step, and the
// timeline of the slide: one row a click, each listing what changes then; and the ways an
// element can come part by part.

import type { Paint } from "../wire/Paint";
import type { Element } from "../wire/Element";
import type { ElementId } from "../wire/ElementId";
import type { Rect } from "../wire/Rect";
import type { Slide } from "../wire/Slide";
import type { Step } from "../wire/Step";
import type { Words } from "../words/en";
import type { RevealBy } from "../wire/RevealBy";
import { labelOf } from "./arrange";
import { revealParts } from "./timeline";

/** A step at a click that changes what is given, over 0.4 s with the step before. */
export function stepAt(at: number, changes: Partial<Step["changes"]>): Step {
  return {
    at,
    changes: { rect: null, rotation: null, opacity: null, fill: null, color: null, ...changes },
    duration: 0.4,
    delay: 0,
    easing: "EaseInOut",
    trigger: "With",
    order: 0,
  };
}

/** The steps a button of the builds panel adds to an element, at a click. */
export const made = {
  /** Fades out. */
  disappear: (at: number): Step => stepAt(at, { opacity: 0 }),
  /** Its text takes a color: the emphasis of a scientist's slide (`color_at`). */
  emphasis: (at: number, color: Paint): Step => stepAt(at, { color }),
  /** Goes to a place: its own, moved right by a fifth of it, to be changed in the step's fields. */
  move: (at: number, rect: Rect): Step => stepAt(at, { rect: { ...rect, x: rect.x + Math.max(rect.width / 5, 20) } }),
  /** Rotates a quarter. */
  spin: (at: number, rotation: number): Step => stepAt(at, { rotation: rotation + 90 }),
};

/** The word of what a step does, for a list: appears, disappears, moves, changes color. */
export function stepWord(step: Step): keyof Words {
  const changes = step.changes;
  if (changes.opacity === 1 && !changes.rect && changes.rotation === null) return "builds.appears";
  if (changes.opacity === 0) return "builds.disappears";
  if (changes.rect) return "builds.moves";
  if (changes.rotation !== null) return "builds.rotates";
  if (changes.fill || changes.color) return "builds.colors";
  return "builds.changes";
}

/** Whether a step only hides its element as the slide comes in (the first half of "appear"). */
export function isStartHide(step: Step): boolean {
  return step.at === 0 && step.changes.opacity === 0;
}

/** The ways an element can come part by part: a list by paragraph, a table by row… None for a picture. */
export function revealWays(element: Element): RevealBy["type"][] {
  const kind = element.kind.type;
  if (kind === "Text" || kind === "Shape") return ["Paragraphs"];
  if (kind === "Table") return ["Rows", "Columns"];
  return kind === "Typst" ? ["Steps"] : [];
}

/** One build of a slide in its timeline: which element, and what happens to it. */
export interface Entry {
  element: ElementId;
  label: string;
  /** The rank of the step among the element's; `null` for a part that comes. */
  index: number | null;
  /** What it does, in a word ("moves", "row 2"), with the holes of the word. */
  what: keyof Words;
  part: number;
  /** Whether it waits for the build before it. */
  after: boolean;
}

/** The parts of an element that come at clicks (from 1), as entries, each with its click. */
function partEntries(element: Element): (Entry & { click: number })[] {
  const reveal = element.attrs.reveal;
  if (!reveal) return [];
  const what = `reveal.${reveal.by.type}Part` as const;
  return Array.from({ length: revealParts(element) }, (_, part) => ({
    element: element.id, label: labelOf(element), index: null, what, part: part + 1, after: false, click: reveal.from + part,
  })).filter((entry) => entry.click > 0);
}

/** The timeline of a slide: one row a click, from 1, each with its builds in the order they play. */
export function timelineRows(slide: Slide): { click: number; entries: Entry[] }[] {
  const all = slide.elements.flatMap((element) => [
    ...element.attrs.steps.flatMap((step, index) =>
      step.at > 0
        ? [{ element: element.id, label: labelOf(element), index, what: stepWord(step), part: 0, after: step.trigger === "After", click: step.at, order: step.order }]
        : [],
    ),
    ...partEntries(element).map((entry) => ({ ...entry, order: 0 })),
  ]);
  const last = Math.max(0, ...all.map((entry) => entry.click));
  return Array.from({ length: last }, (_, rank) => {
    // `sort` keeps the order of the elements, back to front, among those of one rank.
    const here = all.filter((entry) => entry.click === rank + 1).sort((a, b) => a.order - b.order);
    return { click: rank + 1, entries: here.map(({ click: _click, order: _order, ...entry }) => entry) };
  });
}

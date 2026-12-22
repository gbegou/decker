// The builds of a slide as the builds panel shows and makes them: the steps a button
// adds (appear, disappear, a colour, a move), the word that names a step, and the
// timeline of the slide: one row a click, each listing what changes then.

import type { Color } from "../wire/Color";
import type { Element } from "../wire/Element";
import type { ElementId } from "../wire/ElementId";
import type { Rect } from "../wire/Rect";
import type { Slide } from "../wire/Slide";
import type { Step } from "../wire/Step";
import type { Words } from "../words/en";
import { labelOf } from "./arrange";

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
  /** Its text takes a colour: the emphasis of a scientist's slide (`color_at`). */
  emphasis: (at: number, color: Color): Step => stepAt(at, { color }),
  /** Goes to a place: its own, moved right by a fifth of it, to be changed in the step's fields. */
  move: (at: number, rect: Rect): Step => stepAt(at, { rect: { ...rect, x: rect.x + Math.max(rect.width / 5, 20) } }),
  /** Turns a quarter. */
  spin: (at: number, rotation: number): Step => stepAt(at, { rotation: rotation + 90 }),
};

/** The word of what a step does, for a list: appears, disappears, moves, changes colour. */
export function stepWord(step: Step): keyof Words {
  const changes = step.changes;
  if (changes.opacity === 1 && !changes.rect && changes.rotation === null) return "builds.appears";
  if (changes.opacity === 0) return "builds.disappears";
  if (changes.rect) return "builds.moves";
  if (changes.rotation !== null) return "builds.turns";
  if (changes.fill || changes.color) return "builds.colours";
  return "builds.changes";
}

/** Whether a step only hides its element as the slide comes in (the first half of "appear"). */
export function isStartHide(step: Step): boolean {
  return step.at === 0 && step.changes.opacity === 0;
}

/** One build of a slide in its timeline: which element, its step and the step's rank among the element's. */
export interface Entry {
  element: ElementId;
  label: string;
  index: number;
  step: Step;
}

/** The timeline of a slide: one row a click, from 1, each with its builds in the order they play. */
export function timelineRows(slide: Slide): { click: number; entries: Entry[] }[] {
  const entries: (Entry & { rank: number })[] = [];
  slide.elements.forEach((element: Element, rank: number) => {
    element.attrs.steps.forEach((step, index) => {
      if (step.at > 0) entries.push({ element: element.id, label: labelOf(element), index, step, rank });
    });
  });
  const last = Math.max(0, ...entries.map((entry) => entry.step.at));
  const rows = [];
  for (let click = 1; click <= last; click += 1) {
    const here = entries.filter((entry) => entry.step.at === click);
    here.sort((a, b) => a.step.order - b.step.order || a.rank - b.rank);
    rows.push({ click, entries: here.map(({ rank: _rank, ...entry }) => entry) });
  }
  return rows;
}

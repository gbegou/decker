// The timing of the builds of a click: which element changes, from what look to what
// look, when it starts and how long it takes. The windows that play a slide (decker
// Talk, Stage's present mode and builds preview) all read it from here, so a build plays
// the same everywhere.
//
// A look is what `Look::at` gives in decker-slides (animation.rs): the steps of an
// element up to a click, made in order. The start of a step among those of its click:
// the steps are taken in their order (`order`, then the order of the elements, back to
// front); the first starts on the click; a step "with" the one before starts with it, a
// step "after" it starts when it ends; each then waits its own delay.

import type { Easing } from "../wire/Easing";
import type { Element } from "../wire/Element";
import type { ElementId } from "../wire/ElementId";
import type { Rect } from "../wire/Rect";
import type { Rgb } from "../document/fields";
import type { Slide } from "../wire/Slide";
import type { Step } from "../wire/Step";

/** How an element looks at a click (as `Look` in decker-slides). */
export interface Look {
  rect: Rect;
  rotation: number;
  opacity: number;
  fill: Rgb | null;
  color: Rgb | null;
}

/** How an element looks at a click: its own place, with the changes of its steps up to the click. */
export function lookAt(element: Element, click: number): Look {
  const look: Look = { rect: element.attrs.rect, rotation: element.attrs.rotation, opacity: 1, fill: null, color: null };
  for (const step of element.attrs.steps) {
    if (step.at > click) continue;
    const changes = step.changes;
    if (changes.rect) look.rect = changes.rect;
    if (changes.rotation !== null) look.rotation = changes.rotation;
    if (changes.opacity !== null) look.opacity = changes.opacity;
    if (changes.fill) look.fill = changes.fill;
    if (changes.color) look.color = changes.color;
  }
  return look;
}

/** One element changing at a click: from a look to another, over a time. */
export interface Motion {
  element: ElementId;
  from: Look;
  to: Look;
  /** When it starts after the click, in seconds. */
  start: number;
  /** How long it takes, in seconds. */
  duration: number;
  /** How it goes (the first step's, when several). */
  easing: Easing;
}

/** The steps of a click, each with its element, in the order they play. */
function stepsAt(slide: Slide, click: number): { element: Element; step: Step; rank: number }[] {
  const all = slide.elements.flatMap((element, rank) =>
    element.attrs.steps.filter((step) => step.at === click).map((step) => ({ element, step, rank })),
  );
  return all.sort((a, b) => a.step.order - b.step.order || a.rank - b.rank);
}

/**
 * What changes at a click of a slide (its elements at the top: a group changes whole),
 * one motion an element, in the order they start. Click 0 has none: the slide comes in
 * as it is.
 */
export function timelineOf(slide: Slide, click: number): Motion[] {
  if (click <= 0) return [];
  const motions = new Map<ElementId, Motion>();
  // `begin` is when the step before started, `end` when it ended.
  let [begin, end] = [0, 0];
  for (const [index, { element, step }] of stepsAt(slide, click).entries()) {
    const after = index > 0 && step.trigger === "After";
    const at = (after ? end : index === 0 ? 0 : begin) + step.delay;
    [begin, end] = [at, Math.max(end, at + step.duration)];
    const known = motions.get(element.id);
    if (known) {
      const finish = Math.max(known.start + known.duration, at + step.duration);
      known.start = Math.min(known.start, at);
      known.duration = finish - known.start;
    } else {
      const motion = { element: element.id, from: lookAt(element, click - 1), to: lookAt(element, click), start: at, duration: step.duration, easing: step.easing };
      motions.set(element.id, motion);
    }
  }
  return [...motions.values()].sort((a, b) => a.start - b.start);
}

/** How long the builds of a click take, in seconds. */
export function lengthOf(motions: readonly Motion[]): number {
  return Math.max(0, ...motions.map((motion) => motion.start + motion.duration));
}

/** The CSS name of an easing. */
export function cssEasing(easing: Easing): string {
  switch (easing) {
    case "Linear":
      return "linear";
    case "EaseIn":
      return "ease-in";
    case "EaseOut":
      return "ease-out";
    default:
      return "ease-in-out";
  }
}

/** Where a look puts an element on a slide of a size, as CSS keyframe values in percents of the slide. */
export interface Placed {
  left: string;
  top: string;
  width: string;
  height: string;
  transform: string;
  opacity: number;
}

/**
 * Where a look puts the picture of an element (drawn unturned at its own size) on a
 * slide of `size` points: its rectangle in percents of the slide, turned about its centre.
 */
export function placedAt(look: Look, size: { width: number; height: number }): Placed {
  const percent = (value: number, of: number) => `${of > 0 ? (value / of) * 100 : 0}%`;
  return {
    left: percent(look.rect.x, size.width),
    top: percent(look.rect.y, size.height),
    width: percent(look.rect.width, size.width),
    height: percent(look.rect.height, size.height),
    transform: `rotate(${look.rotation}deg)`,
    opacity: look.opacity,
  };
}

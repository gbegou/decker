// Tests of the timing of builds: looks at a click, start times by trigger, order and delay.

import { describe, expect, it } from "vitest";
import type { Element } from "../wire/Element";
import type { Slide } from "../wire/Slide";
import type { Step } from "../wire/Step";
import { lengthOf, lookAt, placedAt, timelineOf } from "./timeline";

/** A step at a click, with what it changes and its timing. */
const step = (at: number, changes: Partial<Step["changes"]>, timing: Partial<Step> = {}): Step => ({
  at,
  changes: { rect: null, rotation: null, opacity: null, fill: null, color: null, ...changes },
  duration: 1,
  delay: 0,
  easing: "EaseInOut",
  trigger: "With",
  order: 0,
  ...timing,
});

/** An element at a place with steps. */
const element = (id: number, steps: Step[]): Element =>
  ({
    id,
    attrs: { name: "", rect: { x: 0, y: 0, width: 10, height: 10 }, rotation: 0, steps, language: null, locked: false, hidden: false },
    kind: { type: "Formula", value: { source: "x", size: null, color: null } },
  }) as Element;

const slide = (elements: Element[]): Slide => ({ elements }) as unknown as Slide;

describe("the timeline of a click", () => {
  it("gives the look of an element at each click", () => {
    const moving = element(1, [step(0, { opacity: 0 }), step(1, { opacity: 1 }), step(2, { rect: { x: 50, y: 0, width: 10, height: 10 } })]);
    expect(lookAt(moving, 0).opacity).toBe(0);
    expect(lookAt(moving, 1).opacity).toBe(1);
    expect(lookAt(moving, 2).rect.x).toBe(50);
    expect(lookAt(moving, 2).opacity).toBe(1);
  });

  it("starts a step with the one before, or after it, each after its delay", () => {
    const a = element(1, [step(1, { opacity: 1 }, { duration: 2 })]);
    const b = element(2, [step(1, { rotation: 90 }, { trigger: "After", delay: 0.5 })]);
    const c = element(3, [step(1, { opacity: 0 }, { trigger: "With" })]);
    const motions = timelineOf(slide([a, b, c]), 1);
    expect(motions.map((motion) => [motion.element, motion.start])).toEqual([[1, 0], [2, 2.5], [3, 2.5]]);
    expect(lengthOf(motions)).toBe(3.5);
    expect(motions[1]!.from.rotation).toBe(0);
    expect(motions[1]!.to.rotation).toBe(90);
    expect(timelineOf(slide([a, b, c]), 0)).toEqual([]);
  });

  it("orders the steps of a click by their rank first", () => {
    const a = element(1, [step(1, { opacity: 1 }, { order: 1, trigger: "After" })]);
    const b = element(2, [step(1, { opacity: 1 }, { order: 0 })]);
    expect(timelineOf(slide([a, b]), 1).map((motion) => [motion.element, motion.start])).toEqual([[2, 0], [1, 1]]);
  });

  it("places a look in percents of the slide, turned", () => {
    const look = { rect: { x: 96, y: 54, width: 192, height: 108 }, rotation: 30, opacity: 0.5, fill: null, color: null };
    expect(placedAt(look, { width: 960, height: 540 })).toEqual({
      left: "10%", top: "10%", width: "20%", height: "20%", transform: "rotate(30deg)", opacity: 0.5,
    });
  });
});

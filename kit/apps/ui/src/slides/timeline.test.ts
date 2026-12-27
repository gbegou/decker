// Tests of how a click plays: looks at a click, start times by trigger, order and delay,
// and where an element is at an instant.

import { describe, expect, it } from "vitest";
import type { Element } from "../wire/Element";
import type { Slide } from "../wire/Slide";
import type { Step } from "../wire/Step";
import { frameAt, lastClickOf, lengthOf, appearanceAt, placedAt, playingOf, playsOf, transformTo, revealClicks } from "./timeline";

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
    attrs: { name: "", rect: { x: 0, y: 0, width: 10, height: 10 }, rotation: 0, steps, reveal: null, language: null, locked: false, hidden: false },
    kind: { type: "Formula", value: { source: "x", size: null, color: null } },
  }) as Element;

const slide = (elements: Element[]): Slide => ({ elements }) as unknown as Slide;

/** A rectangle to go to. */
const there = { x: 100, y: 40, width: 10, height: 10 };

describe("the builds of a click", () => {
  it("gives the appearance of an element at each click, whatever the order of its steps", () => {
    const moving = element(1, [step(2, { rect: there }), step(0, { opacity: 0 }), step(1, { opacity: 1, rect: { ...there, x: 5 } })]);
    expect(appearanceAt(moving, 0).opacity).toBe(0);
    expect(appearanceAt(moving, 1).rect.x).toBe(5);
    expect(appearanceAt(moving, 2).rect).toEqual(there);
    expect(appearanceAt(moving, 2).opacity).toBe(1);
  });

  it("starts a step with the one before, or after it, each after its delay", () => {
    const a = element(1, [step(1, { opacity: 1 }, { duration: 2 })]);
    const b = element(2, [step(1, { rotation: 90 }, { trigger: "After", delay: 0.5 })]);
    const c = element(3, [step(1, { opacity: 0 }, { trigger: "With" })]);
    const plays = playsOf(slide([a, b, c]), 1);
    expect(plays.map((play) => [play.element, play.start])).toEqual([[1, 0], [2, 2.5], [3, 2.5]]);
    expect(lengthOf(plays)).toBe(3.5);
    expect(playsOf(slide([a, b, c]), 0)).toEqual([]);
  });

  it("orders the steps of a click by their rank first", () => {
    const a = element(1, [step(1, { opacity: 1 }, { order: 1, trigger: "After" })]);
    const b = element(2, [step(1, { opacity: 1 }, { order: 0 })]);
    expect(playsOf(slide([a, b]), 1).map((play) => [play.element, play.start])).toEqual([[2, 0], [1, 1]]);
  });

  it("glides an element from where it was to where it goes", () => {
    const moving = element(1, [step(1, { rect: there }, { delay: 1 })]);
    const plays = playsOf(slide([moving]), 1);
    const at = (seconds: number) => frameAt(moving, 1, plays, seconds).appearance.rect.x;
    // Still during the delay, half way at half time (slow, fast, slow), then there.
    expect([at(0), at(1), at(1.5), at(2)]).toEqual([0, 0, 50, 100]);
    expect(at(1.25)).toBeLessThan(25);
  });

  it("adds up steps that overlap: a move and a rotation, each at its own pace", () => {
    const moving = element(1, [
      step(1, { rect: there }, { duration: 2, easing: "Linear" }),
      step(1, { rotation: 90 }, { duration: 1, easing: "Linear" }),
    ]);
    const { appearance } = frameAt(moving, 1, playsOf(slide([moving]), 1), 1);
    expect([appearance.rect.x, appearance.rotation]).toEqual([50, 90]);
  });

  it("fades one picture into the other only when what the element draws changes", () => {
    const moving = element(1, [step(1, { rect: there }), step(2, { color: { red: 1, green: 2, blue: 3 } }, { easing: "Linear" })]);
    const at = (click: number) => frameAt(moving, click, playsOf(slide([moving]), click), 0.25).mixed;
    expect([at(1), at(2)]).toEqual([1, 0.25]);
    expect(frameAt(moving, 2, [], 0).appearance.rect).toEqual(there);
  });

  it("works out a click from its first instant to its last", () => {
    const { seconds, frames } = playingOf(slide([element(1, [step(1, { rect: there })]), element(2, [])]), 1);
    expect([seconds, [...frames.keys()]]).toEqual([1, [1]]);
    const own = frames.get(1)!;
    expect([own[0]!.appearance.rect.x, own.at(-1)!.appearance.rect.x, own.length]).toEqual([0, 100, 61]);
    expect(playingOf(slide([element(1, [step(1, { opacity: 1 }, { duration: 0 })])]), 1).seconds).toBe(0);
  });

  it("reveals a list one paragraph a click", () => {
    const list = element(1, []);
    list.attrs.reveal = { by: { type: "Paragraphs" }, from: 2 };
    list.kind = { type: "Text", value: { body: { paragraphs: [1, 2, 3] } } } as never;
    expect(lastClickOf(list)).toBe(4);
    expect(playsOf(slide([list]), 1)).toEqual([]);
    expect(playsOf(slide([list]), 2)).toHaveLength(1);
    expect(playsOf(slide([list]), 5)).toEqual([]);
  });

  it("reveals paragraphs at the clicks they say", () => {
    const list = element(1, []);
    list.attrs.reveal = { by: { type: "Paragraphs" }, from: 0 };
    const paragraphs = [null, 1, 1, null, 3].map((click) => ({ click }));
    list.kind = { type: "Text", value: { body: { paragraphs } } } as never;
    expect(revealClicks(list)).toEqual([0, 1, 1, 2, 3]);
    expect(playsOf(slide([list]), 1)).toHaveLength(1);
  });

  it("puts a picture at an appearance, moved, rotated and stretched", () => {
    const appearance = { rect: { x: 100, y: 50, width: 200, height: 100 }, rotation: 30, opacity: 1, fill: null, color: null };
    expect(transformTo(appearance, { width: 100, height: 100 }, 2)).toBe("translate(400px, 200px) rotate(30deg) scale(2, 1)");
    // A horizontal line has no height to stretch.
    expect(transformTo(appearance, { width: 200, height: 0 }, 1)).toContain("scale(1, 1)");
  });

  it("places an appearance in percents of the slide, rotated", () => {
    const appearance = { rect: { x: 96, y: 54, width: 192, height: 108 }, rotation: 30, opacity: 0.5, fill: null, color: null };
    expect(placedAt(appearance, { width: 960, height: 540 })).toEqual({
      left: "10%", top: "10%", width: "20%", height: "20%", transform: "rotate(30deg)", opacity: 0.5,
    });
  });
});

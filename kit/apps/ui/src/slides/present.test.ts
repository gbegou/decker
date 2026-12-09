import { expect, test } from "vitest";
import type { Element } from "../wire/Element";
import type { Presentation } from "../wire/Presentation";
import type { Slide } from "../wire/Slide";
import { appearSteps, clicksOf, momentsOf, presentKey, startAt, stepped } from "./present";

/** An element with builds at some clicks. */
const element = (id: number, clicks: number[]): Element => ({
  id,
  attrs: { name: "", rect: { x: 0, y: 0, width: 1, height: 1 }, rotation: 0, steps: clicks.map((at) => appearSteps(at)[1]) },
  kind: { type: "Formula", value: { source: "x" } } as never,
});

const slide = (id: number, elements: Element[], hidden = false): Slide => ({
  id,
  attrs: { name: "", layout: null, section: null, subsection: null, background: null, transition: { effect: "Cut", duration: 0 }, hidden },
  elements,
  notes: [],
});

test("a slide has as many clicks as its last build, those inside groups too", () => {
  expect(clicksOf(slide(1, []))).toBe(0);
  expect(clicksOf(slide(1, [element(1, [1]), element(2, [2])]))).toBe(2);
  const group: Element = { ...element(3, []), kind: { type: "Group", value: { elements: [element(4, [3])] } } };
  expect(clicksOf(slide(1, [group]))).toBe(3);
});

test("presenting goes through every click of every slide that is not hidden", () => {
  const presentation = { slides: [slide(1, [element(1, [1])]), slide(2, [], true), slide(3, [])] } as unknown as Presentation;
  const moments = momentsOf(presentation);
  expect(moments).toEqual([
    { slide: 1, click: 0 },
    { slide: 1, click: 1 },
    { slide: 3, click: 0 },
  ]);
  expect(startAt(moments, 3)).toBe(2);
  expect(startAt(moments, 2)).toBe(0);
});

test("keys go on, back, to the ends, and stay within the presentation", () => {
  expect(presentKey(" ")).toBe("next");
  expect(presentKey("PageUp")).toBe("previous");
  expect(presentKey("Escape")).toBe("leave");
  expect(presentKey("x")).toBeNull();
  expect(stepped(0, "previous", 3)).toBe(0);
  expect(stepped(2, "next", 3)).toBe(2);
  expect(stepped(1, "last", 3)).toBe(2);
});

test("appearing at a click is hidden at first, then shown at that click", () => {
  const [hide, show] = appearSteps(2);
  expect([hide.at, hide.changes.opacity, show.at, show.changes.opacity]).toEqual([0, 0, 2, 1]);
});

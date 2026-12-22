import { expect, test } from "vitest";
import type { SlideAttrs } from "../wire/SlideAttrs";
import { gapAt, menuAt, moveTarget, movesAnything, sectionsOf } from "./sorter";

test("the gap of a drop is before the first thumbnail whose middle is below the pointer", () => {
  const middles = [50, 150, 250];
  expect(gapAt(middles, 10)).toBe(0);
  expect(gapAt(middles, 160)).toBe(2);
  expect(gapAt(middles, 900)).toBe(3);
});

test("the rank sent counts the slides left once those moved are out", () => {
  const order = [1, 2, 3, 4];
  // Slide 1 dropped after slide 3 (in gap 3): it takes rank 2 among 2, 3, 4.
  expect(moveTarget(order, [1], 3)).toBe(2);
  // Slide 4 dropped first.
  expect(moveTarget(order, [4], 0)).toBe(0);
});

test("dropping slides where they are moves nothing", () => {
  const order = [1, 2, 3, 4];
  expect(movesAnything(order, [2], moveTarget(order, [2], 1))).toBe(false);
  expect(movesAnything(order, [2], moveTarget(order, [2], 2))).toBe(false);
  expect(movesAnything(order, [2], moveTarget(order, [2], 4))).toBe(true);
});

test("a menu opens where it is asked, moved back inside the window when it would leave it", () => {
  const menu = { width: 200, height: 300 };
  const room = { width: 1000, height: 800 };
  expect(menuAt(100, 100, menu, room)).toEqual({ x: 100, y: 100 });
  expect(menuAt(900, 700, menu, room)).toEqual({ x: 800, y: 500 });
  expect(menuAt(50, 50, menu, { width: 100, height: 100 })).toEqual({ x: 0, y: 0 });
});

test("a section goes from the slide that starts it to the next one that does", () => {
  const slide = (id: number, section: string | null) => ({ id, attrs: { section } as SlideAttrs });
  const sections = sectionsOf([slide(1, null), slide(2, "Theory"), slide(3, null), slide(4, "Results")]);
  expect(sections).toEqual([
    { name: "Theory", first: 2, slides: [2, 3] },
    { name: "Results", first: 4, slides: [4] },
  ]);
});

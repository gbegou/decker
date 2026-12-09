import { expect, test } from "vitest";
import { gapAt, moveTarget, movesAnything } from "./sorter";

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

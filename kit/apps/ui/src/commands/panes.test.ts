import { expect, test } from "vitest";
import { nextRank } from "./panes";

test("the next pane goes round, and starts at an end when the keyboard is in none", () => {
  expect([0, 1, 2].map((now) => nextRank(now, 3, true))).toEqual([1, 2, 0]);
  expect(nextRank(0, 3, false)).toBe(2);
  expect(nextRank(-1, 3, true)).toBe(0);
  expect(nextRank(-1, 3, false)).toBe(2);
});

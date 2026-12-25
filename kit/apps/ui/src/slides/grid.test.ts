import { expect, test } from "vitest";
import { gridStep } from "./grid";

test("the arrows go through a grid by tile and by row, and leave it at its edges", () => {
  // Seven tiles in rows of three.
  const step = (key: string, at: number) => gridStep(key, at, 7, 3);
  expect(["ArrowRight", "ArrowLeft", "ArrowDown", "ArrowUp"].map((key) => step(key, 4))).toEqual([5, 3, 6, 1]);
  expect(step("ArrowDown", 5)).toBe(6);
  expect(step("ArrowDown", 6)).toBe(null);
  expect(step("ArrowUp", 2)).toBe(null);
  expect(step("Enter", 2)).toBe(null);
});

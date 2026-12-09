// Tests of the speaker's pointer: where it is on the slide, and when the audience sees it.

import { expect, test } from "vitest";
import { isPointerKey, pointerOn, shownPointer } from "./pointer";

const box = { left: 100, top: 50, width: 800, height: 450 };

test("a place on the slide is given in thousandths of its width and height", () => {
  expect(pointerOn(500, 275, box)).toEqual({ x: 500, y: 500 });
  expect(pointerOn(100, 50, box)).toEqual({ x: 0, y: 0 });
  expect(pointerOn(900, 500, box)).toEqual({ x: 1000, y: 1000 });
});

test("a place off the slide, or a slide not drawn, is no pointer", () => {
  expect(pointerOn(99, 275, box)).toBeNull();
  expect(pointerOn(500, 501, box)).toBeNull();
  expect(pointerOn(0, 0, { left: 0, top: 0, width: 0, height: 0 })).toBeNull();
});

test("the audience sees the pointer only while it is on", () => {
  const at = { x: 1, y: 2 };
  expect(shownPointer(at, true)).toEqual(at);
  expect(shownPointer(at, false)).toBeNull();
  expect(shownPointer(null, true)).toBeNull();
});

test("L is the pointer's key", () => {
  expect(isPointerKey("l")).toBe(true);
  expect(isPointerKey("L")).toBe(true);
  expect(isPointerKey("b")).toBe(false);
});

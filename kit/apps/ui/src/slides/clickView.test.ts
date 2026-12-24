// Tests of the slide viewed at a click: where its elements are taken to be then, and what
// the commands of the canvas become.

import { expect, test } from "vitest";
import type { ElementFrame } from "../wire/ElementFrame";
import type { Slide } from "../wire/Slide";
import { stepAt } from "./builds";
import { atClick, framesAt } from "./clickView";

const rect = { x: 0, y: 0, width: 10, height: 10 };
const frame = (element: number, group: number | null = null) => ({ element, group, rect, rotation: 0 }) as ElementFrame;
const slide = {
  id: 1,
  elements: [
    { id: 1, attrs: { rect, rotation: 0, reveal: null, steps: [stepAt(2, { rect: { ...rect, x: 90 }, rotation: 45 })] } },
    { id: 2, attrs: { rect, rotation: 0, reveal: null, steps: [stepAt(0, { opacity: 0 }), stepAt(2, { opacity: 1 })] } },
  ],
} as unknown as Slide;

test("the frames are where the elements are at the click, those not there left out", () => {
  const frames = [frame(1), frame(2), frame(3, 1)];
  expect(framesAt(slide, frames, 1).map((one) => [one.element, one.rect.x])).toEqual([[1, 0]]);
  expect(framesAt(slide, frames, 2).map((one) => [one.element, one.rect.x, one.rotation])).toEqual([[1, 90, 45], [2, 0, 0]]);
});

test("a drag, a rotation and the arrows say where things go as of the click", () => {
  expect(atClick({ type: "Place", value: [[1, rect]] }, 2, [])).toEqual({ type: "PlaceAt", value: { click: 2, rects: [[1, rect]] } });
  expect(atClick({ type: "Rotate", value: 30 }, 2, [])).toEqual({ type: "RotateAt", value: { click: 2, degrees: 30 } });
  expect(atClick({ type: "Nudge", value: { x: 1, y: 0 } }, 2, [frame(1)])).toEqual({
    type: "PlaceAt",
    value: { click: 2, rects: [[1, { ...rect, x: 1 }]] },
  });
  expect(atClick({ type: "Delete" }, 2, [])).toEqual({ type: "Delete" });
});

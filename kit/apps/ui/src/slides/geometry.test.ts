import { expect, test } from "vitest";
import type { ElementFrame } from "../wire/ElementFrame";
import {
  hitInside, inGroup, onPage,
  angleAt,
  boundsOf,
  contains,
  handleAt,
  hitAt,
  onKnob,
  resized,
  resizedRotated,
  scaledInto,
  rotated,
  outerBox,
  rectBetween,
  touchedBy,
} from "./geometry";

const frame = (element: number, x: number, y: number, width: number, height: number, rotation = 0, group: number | null = null): ElementFrame => ({
  element,
  group,
  rect: { x, y, width, height },
  rotation,
});

/** Rounds the numbers of a rectangle, so that tests do not depend on the last bit. */
const round = (rect: { x: number; y: number; width: number; height: number }) => ({
  x: Math.round(rect.x * 1000) / 1000,
  y: Math.round(rect.y * 1000) / 1000,
  width: Math.round(rect.width * 1000) / 1000,
  height: Math.round(rect.height * 1000) / 1000,
});

test("a point rotated a quarter clockwise on screen goes from the right to below", () => {
  const point = rotated({ x: 10, y: 0 }, { x: 0, y: 0 }, 90);
  expect(Math.round(point.x)).toBe(0);
  expect(Math.round(point.y)).toBe(10);
});

test("a rotated frame holds the points of its rotated shape, not those of its straight rectangle", () => {
  // A long thin bar rotated upright: its ends are above and below its center.
  const bar = { rect: { x: 0, y: 45, width: 100, height: 10 }, rotation: 90 };
  expect(contains(bar, { x: 50, y: 5 })).toBe(true);
  expect(contains(bar, { x: 5, y: 50 })).toBe(false);
});

test("a click selects the frontmost element under it, and a group rather than what is in it", () => {
  const frames = [frame(1, 0, 0, 100, 100), frame(2, 50, 50, 100, 100), frame(3, 60, 60, 10, 10, 0, 2)];
  expect(hitAt(frames, { x: 10, y: 10 })?.element).toBe(1);
  expect(hitAt(frames, { x: 65, y: 65 })?.element).toBe(2);
  expect(hitAt(frames, { x: 500, y: 500 })).toBeNull();
});

test("the bounds of rectangles hold them all", () => {
  expect(boundsOf([{ x: 10, y: 20, width: 5, height: 5 }, { x: 0, y: 30, width: 50, height: 10 }])).toEqual({
    x: 0,
    y: 20,
    width: 50,
    height: 20,
  });
});

test("a handle is found near its place, rotated with its element, and the knob above", () => {
  const box = { rect: { x: 0, y: 0, width: 100, height: 50 }, rotation: 0 };
  expect(handleAt(box, { x: 101, y: 49 }, 4)).toBe("se");
  expect(handleAt(box, { x: 50, y: 1 }, 4)).toBe("n");
  expect(handleAt(box, { x: 50, y: 25 }, 4)).toBeNull();
  expect(onKnob(box, { x: 50, y: -20 }, 4, 20)).toBe(true);
  // Rotated half round, its bottom right corner is at the top left.
  expect(handleAt({ ...box, rotation: 180 }, { x: 0, y: 0 }, 4)).toBe("se");
});

test("dragging a corner moves its two sides; the others stay; shift keeps the proportions", () => {
  const rect = { x: 0, y: 0, width: 100, height: 50 };
  const how = { keepRatio: false, minimum: 10 };
  expect(resized(rect, "se", 20, 10, how)).toEqual({ x: 0, y: 0, width: 120, height: 60 });
  expect(resized(rect, "w", 20, 99, how)).toEqual({ x: 20, y: 0, width: 80, height: 50 });
  expect(resized(rect, "se", 100, 0, { keepRatio: true, minimum: 10 })).toEqual({ x: 0, y: 0, width: 200, height: 100 });
});

test("a side cannot cross the one opposite, but a flat line stays flat", () => {
  const how = { keepRatio: false, minimum: 10 };
  expect(resized({ x: 0, y: 0, width: 100, height: 50 }, "e", -200, 0, how)).toEqual({ x: 0, y: 0, width: 10, height: 50 });
  expect(resized({ x: 0, y: 0, width: 100, height: 0 }, "e", 10, 0, how)).toEqual({ x: 0, y: 0, width: 110, height: 0 });
});

test("a rotated element resized keeps the opposite side where it was on the page", () => {
  const how = { keepRatio: false, minimum: 10 };
  const rect = { x: 0, y: 0, width: 100, height: 20 };
  // Rotated a quarter: its right side ("e") is at the bottom; pulling down lengthens it.
  const after = resizedRotated({ rect, rotation: 90 }, "e", 0, 30, how);
  expect(round(after)).toMatchObject({ width: 130, height: 20 });
  // Its left side ("w"), at the top of the page, has not moved.
  const top = (r: typeof rect) => rotated({ x: r.x, y: r.y + r.height / 2 }, { x: r.x + r.width / 2, y: r.y + r.height / 2 }, 90);
  expect(Math.round(top(after).y * 1000) / 1000).toBe(Math.round(top(rect).y * 1000) / 1000);
  // Not rotated, it is the same as a straight resize.
  expect(resizedRotated({ rect, rotation: 0 }, "e", 30, 0, how)).toEqual(resized(rect, "e", 30, 0, how));
});

test("elements resized together keep their places within the box", () => {
  const rects = [{ x: 0, y: 0, width: 10, height: 10 }, { x: 90, y: 40, width: 10, height: 10 }];
  const scaled = scaledInto(rects, { x: 0, y: 0, width: 100, height: 50 }, { x: 0, y: 0, width: 200, height: 50 });
  expect(scaled[1]).toEqual({ x: 180, y: 40, width: 20, height: 10 });
});

test("the angle of the knob is 0 straight up, clockwise, and snaps to quarters or to steps", () => {
  const center = { x: 0, y: 0 };
  expect(angleAt(center, { x: 0, y: -10 }, false)).toBe(0);
  expect(angleAt(center, { x: 10, y: 0 }, false)).toBe(90);
  expect(angleAt(center, { x: -10, y: 0.3 }, false)).toBe(270);
  expect(angleAt(center, { x: 10, y: -9 }, true)).toBe(45);
});

test("a rubber band is the rectangle between where it started and where it is, either way", () => {
  expect(rectBetween({ x: 50, y: 10 }, { x: 20, y: 40 })).toEqual({ x: 20, y: 10, width: 30, height: 30 });
});

test("the box around a quarter-rotated rectangle is its rotated shape", () => {
  expect(round(outerBox({ rect: { x: 0, y: 0, width: 40, height: 20 }, rotation: 90 }))).toEqual({ x: 10, y: -10, width: 20, height: 40 });
});

test("a rubber band selects the elements of the slide it touches, not those inside groups", () => {
  const frames = [frame(1, 0, 0, 10, 10), frame(2, 100, 100, 10, 10), frame(3, 5, 5, 10, 10, 0, 9), frame(4, 50, 0, 10, 10)];
  const touched = touchedBy(frames, { x: 8, y: 8, width: 45, height: 2 });
  expect(touched.map((one) => one.element)).toEqual([1, 4]);
  expect(touchedBy(frames, { x: 200, y: 200, width: 5, height: 5 })).toEqual([]);
});

test("an element of a group is shown in points of the page, and only what was changed is written back", () => {
  const group = { x: 100, y: 50, width: 300, height: 0 };
  const own = { x: 0.1, y: 0, width: 0.7, height: 1 };
  const shown = onPage(own, group);
  expect(round(shown)).toEqual({ x: 130, y: 50, width: 210, height: 0 });
  const wider = inGroup(own, { ...shown, width: 150, height: 9 }, group);
  expect(wider).toEqual({ x: 0.1, y: 0, width: 0.5, height: 1 });
});

test("inside a group, a click finds the element in front, also in a group of the group", () => {
  const all = [frame(9, 0, 0, 100, 100), frame(1, 0, 0, 50, 50, 0, 9), frame(8, 40, 40, 60, 60, 0, 9), frame(2, 40, 40, 10, 10, 0, 8)];
  expect(hitInside(all, all[0]!, { x: 45, y: 45 })?.element).toBe(2);
  expect(hitInside(all, all[0]!, { x: 20, y: 20 })?.element).toBe(1);
  expect(hitInside(all, all[0]!, { x: 90, y: 90 })).toBeNull();
});

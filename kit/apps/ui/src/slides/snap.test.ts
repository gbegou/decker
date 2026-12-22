import { expect, test } from "vitest";
import { gridLines, snapLines, snapMove, snapResize, targetsOf } from "./snap";

const size = { width: 960, height: 540 };

test("the targets are the slide's sides and middle, and those of the straight elements that stay", () => {
  const frames = [
    { element: 1, group: null, rect: { x: 100, y: 100, width: 50, height: 20 }, rotation: 0 },
    { element: 2, group: null, rect: { x: 300, y: 300, width: 50, height: 20 }, rotation: 0 },
    { element: 3, group: null, rect: { x: 600, y: 300, width: 50, height: 20 }, rotation: 30 },
  ];
  const targets = targetsOf(frames, [2], size);
  expect(targets.xs).toEqual([0, 480, 960, 100, 125, 150]);
  expect(targets.ys).toEqual([0, 270, 540, 100, 110, 120]);
});

test("a line snaps to the nearest target within reach, and to none farther", () => {
  expect(snapLines([97], [0, 100, 200], 5)).toEqual({ by: 3, at: 100 });
  expect(snapLines([90], [0, 100, 200], 5)).toEqual({ by: 0, at: null });
});

test("a move snaps the middle of the box to the middle of the slide, and shows a guide there", () => {
  const box = { x: 0, y: 0, width: 100, height: 40 };
  const targets = { xs: [0, 480, 960], ys: [0, 270, 540] };
  const snapped = snapMove(box, 428, 10, targets, 6);
  expect(snapped.dx).toBe(430);
  expect(snapped.dy).toBe(10);
  expect(snapped.guides).toEqual({ xs: [480], ys: [] });
  // Without reach (Alt held), nothing snaps.
  expect(snapMove(box, 428, 10, targets, 0).dx).toBe(428);
});

test("a resize snaps the side it moves", () => {
  const targets = { xs: [0, 480, 960], ys: [0, 270, 540] };
  const snapped = snapResize({ x: 10, y: 10, width: 465, height: 50 }, "e", targets, 6);
  expect(snapped.rect).toEqual({ x: 10, y: 10, width: 470, height: 50 });
  expect(snapped.guides).toEqual({ xs: [480], ys: [] });
});

test("a grid adds its lines to what a drag snaps to", () => {
  expect(gridLines(100, 30)).toEqual([30, 60, 90]);
  expect(gridLines(100, 0)).toEqual([]);
  const targets = targetsOf([], [], { width: 100, height: 50 }, 20);
  expect(targets.xs).toEqual([0, 50, 100, 20, 40, 60, 80]);
  expect(targets.ys).toEqual([0, 25, 50, 20, 40]);
});

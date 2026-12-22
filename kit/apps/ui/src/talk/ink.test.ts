import { expect, test } from "vitest";
import type { InkStroke } from "../wire/InkStroke";
import { applied, edited, inkLines, inkPoint, placeKey, pressureFactor, smoothPath, strokeAt, type InkBook } from "./ink";

const pen = (points: [number, number, number][]): InkStroke => ({ tool: "Pen", color: "#d81b60", width: 30, points });

test("edits change the strokes of a place as the host does", () => {
  const one = pen([[0, 0, 50]]);
  let strokes = edited([], { type: "Start", value: one });
  strokes = edited(strokes, { type: "Extend", value: [[10, 10, 50]] });
  expect(strokes[0]!.points).toHaveLength(2);
  strokes = edited(strokes, { type: "Start", value: pen([[5, 5, 50]]) });
  expect(edited(strokes, { type: "Erase", value: 0 })).toHaveLength(1);
  expect(edited(strokes, { type: "Undo" })).toEqual([strokes[0]]);
  expect(edited(strokes, { type: "Clear" })).toEqual([]);
  // Extending where nothing is drawn does nothing.
  expect(edited([], { type: "Extend", value: [[1, 1, 50]] })).toEqual([]);
});

test("a book keeps the strokes by place and forgets a place left with none", () => {
  const place = { type: "Slide", value: 3 } as const;
  let book: InkBook = new Map();
  book = applied(book, { place, edit: { type: "Start", value: pen([[0, 0, 50]]) } });
  expect(book.get(placeKey(place))).toHaveLength(1);
  book = applied(book, { place, edit: { type: "Undo" } });
  expect(book.size).toBe(0);
});

test("a point of the screen becomes a point of the slide, kept on it", () => {
  const box = { left: 100, top: 50, width: 400, height: 200 };
  expect(inkPoint(300, 150, box, 0)).toEqual([5000, 5000, 50]);
  expect(inkPoint(0, 400, box, 0.8)).toEqual([0, 10000, 80]);
});

test("a stroke at one pressure is one line; a pressed one is cut where the pressure changes", () => {
  expect(inkLines(pen([[0, 0, 50], [100, 0, 50], [200, 0, 50]]), 0.5)).toHaveLength(1);
  const pressed = inkLines(pen([[0, 0, 20], [100, 0, 20], [200, 0, 90], [300, 0, 90]]), 0.5);
  expect(pressed.length).toBe(2);
  expect(pressed[1]!.width).toBeGreaterThan(pressed[0]!.width);
  expect(pressureFactor(50)).toBeCloseTo(1);
  // Down is scaled by the shape of the slide.
  expect(inkLines(pen([[0, 10000, 50]]), 0.5)[0]!.d).toContain("M0 5000");
  const highlight = inkLines({ ...pen([[0, 0, 10], [9, 9, 90]]), tool: "Highlighter" }, 1);
  expect(highlight).toHaveLength(1);
  expect(highlight[0]!.opacity).toBeLessThan(1);
});

test("a path goes through the middles between the points", () => {
  expect(smoothPath([[0, 0], [10, 0], [20, 10]])).toBe("M0 0Q10 0 15 5L20 10");
  expect(smoothPath([])).toBe("");
});

test("the eraser finds the last stroke it touches", () => {
  const strokes = [pen([[0, 0, 50], [1000, 0, 50]]), pen([[0, 100, 50], [1000, 100, 50]])];
  expect(strokeAt(strokes, [500, 120, 50], 40, 1)).toBe(1);
  expect(strokeAt(strokes, [500, 10, 50], 40, 1)).toBe(0);
  expect(strokeAt(strokes, [500, 3000, 50], 40, 1)).toBeNull();
});

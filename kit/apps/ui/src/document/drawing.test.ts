import { expect, test } from "vitest";
import type { Block } from "../wire/Block";
import type { Settings } from "../wire/Settings";
import { drawingFigure, drawingOf, figureCandidate, isDrawing, MAX_SIDE, MIN_SIDE, resized } from "./drawing";

/** A block of a kind, with usual attributes. */
const block = (kind: Block["kind"]): Block => ({
  id: 4,
  attrs: { label: null, continues: false, landscape: false, wide: false, revision: null, language: null },
  kind,
});

/** The settings of a drawing of 360 by 216 points. */
const settings: Settings = { size: { width: 360, height: 216 }, preamble: "", citation_style: "", pdf_standard: "", pdf_slides: "Handout" };

test("only a folder whose name ends in .drawing is a drawing", () => {
  expect(isDrawing("figures/pump.drawing")).toBe(true);
  expect(isDrawing("figures/pump.drawing/")).toBe(true);
  expect(isDrawing("figures/.drawing")).toBe(false);
  expect(isDrawing("figures/pump.drawing.svg")).toBe(false);
  expect(isDrawing("figures/pump.png")).toBe(false);
});

test("the drawing of a block is that of a figure that has one", () => {
  const figure = drawingFigure("figures/drawing-1.drawing");
  expect(drawingOf(block(figure))).toBe("figures/drawing-1.drawing");
  const picture = { source: "tank.png", caption: [], label: null, alt: "", crop: null };
  expect(drawingOf(block({ type: "Figure", value: { pictures: [picture], caption: [], width: null } }))).toBeNull();
  expect(drawingOf(block({ type: "PageBreak" }))).toBeNull();
  expect(drawingOf(null)).toBeNull();
});

test("a figure is looked for in a block selected whole, or where the caret is in a caption", () => {
  const at = (part: "Body" | "Caption") => ({ block: 9, part: { type: part }, offset: 0 }) as const;
  expect(figureCandidate({ type: "Block", value: 9 })).toBe(9);
  expect(figureCandidate({ type: "Text", value: { anchor: at("Caption"), focus: at("Caption") } })).toBe(9);
  expect(figureCandidate({ type: "Text", value: { anchor: at("Body"), focus: at("Body") } })).toBeNull();
  expect(figureCandidate({ type: "Nothing" })).toBeNull();
  expect(figureCandidate(undefined)).toBeNull();
});

test("the area of a drawing is resized to whole points, within bounds, the rest of its settings kept", () => {
  expect(resized(settings, 400.4, 200)).toEqual({
    type: "SetSettings",
    value: { size: { width: 400, height: 200 }, preamble: "", citation_style: "", pdf_standard: "", pdf_slides: "Handout" },
  });
  expect(resized(settings, 1, 1e6)).toMatchObject({ value: { size: { width: MIN_SIDE, height: MAX_SIDE } } });
});

test("a side that is not a number, or the same size, changes nothing", () => {
  expect(resized(settings, Number.NaN, 200)).toBeNull();
  expect(resized(settings, 360, 216)).toBeNull();
});

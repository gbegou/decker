import { describe, expect, it, test } from "vitest";
import type { Presentation } from "../wire/Presentation";
import { designToEdit, findDesign, findElement, freeName, groupRect, layoutAfter } from "./model";

/** A presentation with a theme and a layout, each holding one element, and no slide. */
const model = {
  slides: [],
  themes: [{ name: "Ocean", elements: [{ id: 5, kind: { type: "Text" } }] }],
  layouts: [{ name: "Title", theme: "Ocean", elements: [{ id: 6, kind: { type: "Shape" } }] }],
} as unknown as Presentation;

test("the elements of layouts and themes are found as those of slides", () => {
  expect(findElement(model, 5)?.id).toBe(5);
  expect(findElement(model, 6)?.id).toBe(6);
  expect(findElement(model, 7)).toBeNull();
});

test("a layout or a theme is found by its container", () => {
  expect(findDesign(model, { type: "Layout", value: "Title" })?.name).toBe("Title");
  expect(findDesign(model, { type: "Theme", value: "Ocean" })?.name).toBe("Ocean");
  expect(findDesign(model, { type: "Slide", value: 1 })).toBeNull();
});

test("editing layouts starts at the one the slide uses, else the first layout", () => {
  expect(designToEdit(model, "Title")).toEqual({ type: "Layout", value: "Title" });
  expect(designToEdit(model, "Ocean")).toEqual({ type: "Theme", value: "Ocean" });
  expect(designToEdit(model, null)).toEqual({ type: "Layout", value: "Title" });
  expect(designToEdit(null, "Title")).toBeNull();
});

test("a new layout or theme gets a name neither has", () => {
  expect(freeName(model, "Results")).toBe("Results");
  expect(freeName(model, "Title")).toBe("Title 2");
  expect(freeName(model, "Ocean")).toBe("Ocean 2");
  expect(freeName(null, "Ocean")).toBe("Ocean");
});

describe("the layout of a slide added after another", () => {
  const layout = (name: string, ...places: string[]) => ({ name, placeholders: places.map((place) => ({ name: place })) });
  const slide = (id: number, used: string | null) => ({ id, attrs: { layout: used }, elements: [] });
  const model = {
    slides: [slide(1, "Title slide"), slide(2, "Two texts"), slide(3, null), slide(4, "Empty")],
    layouts: [layout("Title slide", "title", "subtitle"), layout("Empty"), layout("Text", "title", "body1"), layout("Two texts", "title", "body1", "body2")],
  } as unknown as Presentation;

  it("is the same, but after a title slide that of an ordinary slide", () => {
    expect([1, 2, 3, 4].map((id) => layoutAfter(model, id))).toEqual(["Text", "Two texts", null, "Empty"]);
    expect(layoutAfter(null, 1)).toBe(null);
  });
});

test("the group of an element is found with its place on the page, a group in a group too", () => {
  const box = (id: number, x: number, width: number, elements?: unknown[]) => ({
    id,
    attrs: { rect: { x, y: 0, width, height: 1 } },
    kind: elements ? { type: "Group", value: { elements } } : { type: "Shape", value: {} },
  });
  const slides = [{ elements: [box(1, 0, 5), box(2, 100, 200, [box(3, 0.5, 0.5, [box(4, 0, 1)])])] }];
  const grouped = { slides, layouts: [], themes: [] } as unknown as Presentation;
  expect(groupRect(grouped, 1)).toBeNull();
  expect(groupRect(grouped, 3)).toEqual({ x: 100, y: 0, width: 200, height: 1 });
  expect(groupRect(grouped, 4)).toEqual({ x: 200, y: 0, width: 100, height: 1 });
  expect(groupRect(grouped, 9)).toBeNull();
});

import { expect, test } from "vitest";
import type { Presentation } from "../wire/Presentation";
import { designToEdit, findDesign, findElement, freeName } from "./model";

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

import { expect, test } from "vitest";
import type { Presentation } from "../wire/Presentation";
import type { SlideLayout } from "../wire/SlideLayout";
import { kindOf, placesOf, withPlace } from "./places";

const rect = (x: number) => ({ x, y: 0, width: 10, height: 10 });
const model = {
  slides: [],
  themes: [{ name: "Ocean", placeholders: [{ name: "title", rect: rect(1) }, { name: "body", rect: null }] }],
  layouts: [{ name: "Two", theme: "Ocean", placeholders: [{ name: "title", rect: null }, { name: "body2", rect: rect(5) }] }],
} as unknown as Presentation;

test("a place without a rectangle stands where the theme's of its kind does", () => {
  const places = placesOf(model, { type: "Layout", value: "Two" });
  expect(places).toEqual([{ name: "title", rect: rect(1) }, { name: "body2", rect: rect(5) }]);
  expect(placesOf(model, { type: "Theme", value: "Ocean" })).toEqual([{ name: "title", rect: rect(1) }]);
  expect(placesOf(model, null)).toEqual([]);
});

test("a place added has a name of its own", () => {
  const layout = model.layouts[0] as SlideLayout;
  const more = withPlace(withPlace(layout, "body", { width: 960, height: 540 }), "title", { width: 960, height: 540 });
  expect(more.placeholders.map((place) => place.name)).toEqual(["title", "body2", "body", "title2"]);
  expect(layout.placeholders).toHaveLength(2);
  expect(kindOf("body12")).toBe("body");
});

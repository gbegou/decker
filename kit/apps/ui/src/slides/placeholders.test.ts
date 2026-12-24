import { expect, test } from "vitest";
import type { Presentation } from "../wire/Presentation";
import type { SlideLayout } from "../wire/SlideLayout";
import { kindOf, placeholdersOf, withPlaceholder } from "./placeholders";

const rect = (x: number) => ({ x, y: 0, width: 10, height: 10 });
const model = {
  slides: [],
  themes: [{ name: "Ocean", placeholders: [{ name: "title", rect: rect(1) }, { name: "body", rect: null }] }],
  layouts: [{ name: "Two", theme: "Ocean", placeholders: [{ name: "title", rect: null }, { name: "body2", rect: rect(5) }] }],
} as unknown as Presentation;

test("a placeholder without a rectangle stands where the theme's of its kind does", () => {
  const placeholders = placeholdersOf(model, { type: "Layout", value: "Two" });
  expect(placeholders).toEqual([{ name: "title", rect: rect(1) }, { name: "body2", rect: rect(5) }]);
  expect(placeholdersOf(model, { type: "Theme", value: "Ocean" })).toEqual([{ name: "title", rect: rect(1) }]);
  expect(placeholdersOf(model, null)).toEqual([]);
});

test("a placeholder added has a name of its own", () => {
  const layout = model.layouts[0] as SlideLayout;
  const more = withPlaceholder(withPlaceholder(layout, "body", { width: 960, height: 540 }), "title", { width: 960, height: 540 });
  expect(more.placeholders.map((placeholder) => placeholder.name)).toEqual(["title", "body2", "body", "title2"]);
  expect(layout.placeholders).toHaveLength(2);
  expect(kindOf("body12")).toBe("body");
});

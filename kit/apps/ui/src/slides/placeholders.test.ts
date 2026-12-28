import { expect, test } from "vitest";
import type { Presentation } from "../wire/Presentation";
import type { Slide } from "../wire/Slide";
import type { SlideLayout } from "../wire/SlideLayout";
import { asTheme, baseOf, changedFrom, hasOwn, isOffLayout, kindOf, placeholdersOf, shownOver, withPlaceholder } from "./placeholders";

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

test("the fields of a placeholder show what its theme gives, and only what is changed becomes its own", () => {
  const none = { size: null, bold: null, color: null, font: null, align: null, bullets: null, vertical: null, space_before: null, space_after: null, line_spacing: null, mark: null, levels: [] };
  const base = { name: "title", rect: rect(1), style: { ...none, bold: true, size: 34 }, prefix: "" };
  const own = { name: "title", rect: null, style: none, prefix: "" };
  const shown = shownOver(own, base);
  expect([shown.rect, shown.style.bold, shown.style.size]).toEqual([rect(1), true, null]);
  expect(hasOwn(own, base)).toBe(false);
  const larger = changedFrom(own, shown, { ...shown, style: { ...shown.style, size: 40 } });
  expect(larger).toEqual({ ...own, style: { ...none, size: 40 } });
  const moved = changedFrom(own, shown, { ...shown, rect: rect(3) });
  expect(moved).toEqual({ ...own, rect: rect(3) });
  expect(hasOwn(moved, base)).toBe(true);
  expect(hasOwn({ ...own, style: { ...none, levels: [{ size: 18, color: null, mark: null }] } }, base)).toBe(true);
  expect(asTheme(moved)).toEqual(own);
  // A heading is of no kind the theme has: it cannot be the theme's.
  expect(baseOf(model.themes[0], "heading1")).toBe(null);
  expect(hasOwn({ ...own, name: "heading1" }, null)).toBe(false);
});

test("a slide says whether a text of it was moved from the place its layout gives", () => {
  const slide = (x: number, layout: string | null = "Two") =>
    ({ attrs: { layout }, elements: [{ attrs: { rect: rect(x) }, kind: { type: "Text", value: { placeholder: "title" } } }] }) as unknown as Slide;
  expect(isOffLayout(model, slide(1.04))).toBe(false);
  expect(isOffLayout(model, slide(3))).toBe(true);
  expect(isOffLayout(model, slide(3, null))).toBe(false);
});

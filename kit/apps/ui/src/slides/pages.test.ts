import { expect, test } from "vitest";
import type { PageView } from "../wire/PageView";
import type { SlideDelta } from "../wire/SlideDelta";
import { mergeSlidePages } from "./pages";
import { findElement, findSlide, layoutChoices, layoutNames } from "./model";
import type { Presentation } from "../wire/Presentation";

const page = (index: number, svg: string): PageView => ({ index, width: 960, height: 540, label: null, svg });

const delta = (slides: number[], pages: { slide: number; page: PageView }[]): SlideDelta =>
  ({ revision: 1, slides, pages, shown: null, diagnostics: [], modified: false, undo: null, redo: null }) as unknown as SlideDelta;

test("pages are kept by slide: a slide moved keeps its page, a slide gone loses it", () => {
  const before = new Map([
    [1, page(0, "one")],
    [2, page(1, "two")],
    [3, page(2, "three")],
  ]);
  const after = mergeSlidePages(before, delta([3, 1], [{ slide: 4, page: page(2, "four") }, { slide: 1, page: page(1, "new") }]));
  expect([...after.keys()]).toEqual([3, 1]);
  expect(after.get(1)?.svg).toBe("new");
  expect(after.get(3)?.svg).toBe("three");
});

test("an element is found on its slide, inside a group too", () => {
  const inner = { id: 9, attrs: {}, kind: { type: "Formula", value: {} } };
  const group = { id: 8, attrs: {}, kind: { type: "Group", value: { elements: [inner] } } };
  const presentation = {
    slides: [{ id: 1, elements: [group] }],
    layouts: [{ name: "Title", elements: [] }],
    themes: [{ name: "Ocean", elements: [] }],
  } as unknown as Presentation;
  expect(findElement(presentation, 9)?.id).toBe(9);
  expect(findElement(presentation, 99)).toBeNull();
  expect(findSlide(presentation, 1)?.id).toBe(1);
  expect(layoutNames(presentation)).toEqual(["Title", "Ocean"]);
});

test("a theme is offered as a layout only to a slide that has it, or when it has no layout", () => {
  const themes = [{ name: "Ocean" }, { name: "Sand" }];
  const presentation = { layouts: [{ name: "Title", theme: "Ocean" }], themes } as unknown as Presentation;
  expect(layoutChoices(presentation, "Title")).toEqual(["Title", "Sand"]);
  expect(layoutChoices(presentation, "Ocean")).toEqual(["Title", "Ocean", "Sand"]);
  expect(layoutChoices(null, null)).toEqual([]);
});

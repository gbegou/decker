import { expect, test } from "vitest";
import type { Delta } from "../wire/Delta";
import type { PageView } from "../wire/PageView";
import { mergePages, zoomThatFits } from "./pages";

const page = (index: number, svg: string): PageView => ({ index, width: 595, height: 842, label: null, svg });

const delta = (page_count: number, pages: PageView[]): Delta => ({
  revision: 1,
  page_count,
  pages,
  blank: [],
  diagnostics: [],
  counts: { words: 0, characters: 0 },
  modified: false,
  numbers_on_demand: false,
  chapters: { all: 0, in_files: 0 },
  old_numbers: false,
  undo: null,
  redo: null,
  misspelt: null,
});

test("the first delta fills the list", () => {
  expect(mergePages([], delta(2, [page(0, "a"), page(1, "b")]))).toEqual([page(0, "a"), page(1, "b")]);
});

test("a changed page replaces the old one and the others stay", () => {
  const before = [page(0, "a"), page(1, "b")];
  const after = mergePages(before, delta(2, [page(1, "B")]));
  expect(after).toEqual([page(0, "a"), page(1, "B")]);
  // The page that did not change is the very same object: it is not drawn again.
  expect(after[0]).toBe(before[0]);
});

test("the list is cut when the document gets shorter", () => {
  expect(mergePages([page(0, "a"), page(1, "b")], delta(1, []))).toEqual([page(0, "a")]);
});

test("a page that has not arrived leaves a hole", () => {
  expect(mergePages([page(0, "a")], delta(3, [page(2, "c")]))).toEqual([page(0, "a"), undefined, page(2, "c")]);
});

test("a page nobody looks at keeps the picture it had until the new one comes", () => {
  const blank = (index: number) => ({ index, width: 595, height: 842, label: null });
  const after = mergePages([page(0, "a")], { page_count: 2, pages: [], blank: [blank(0), blank(1)] });
  expect(after.map((one) => one?.svg)).toEqual(["a", null]);
  expect(mergePages(after, { page_count: 2, pages: [page(1, "b")], blank: [] })[1]?.svg).toBe("b");
});

test("a page is made smaller only when its width does not show, and never too small to read", () => {
  expect(zoomThatFits(1200, 595)).toBe(1);
  expect(zoomThatFits(0, 595)).toBe(1);
  const zoom = zoomThatFits(500, 595);
  expect(zoom).toBeLessThan(1);
  expect((595 * zoom * 96) / 72).toBeLessThan(500);
  expect(zoomThatFits(100, 595)).toBe(0.5);
});

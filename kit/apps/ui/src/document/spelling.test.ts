import { expect, test } from "vitest";
import type { Misspellings } from "../wire/Misspellings";
import type { Squiggle } from "../wire/Squiggle";
import { applyMisspellings, afterReport, caretOf, countWords, holdsCaret, underlines, visiblePages } from "./spelling";

const body = { type: "Body" } as const;
const word = (start: number, end: number) => ({ part: body, start, end });
const report = (whole: boolean, ...blocks: [number, [number, number][]][]): Misspellings => ({
  whole,
  blocks: blocks.map(([block, words]) => ({ block, words: words.map(([start, end]) => word(start, end)) })),
  no_dictionary: [],
});
const squiggle = (block: number, start: number, end: number, ...lines: number[]): Squiggle => ({
  block,
  part: body,
  start,
  end,
  boxes: lines.map((top) => ({ page: 0, left: 10, right: 40, top, bottom: top + 12 })),
});

test("a whole report replaces everything", () => {
  const first = applyMisspellings(new Map(), report(true, [1, [[0, 3]]], [2, [[4, 8]]]));
  expect(countWords(first)).toBe(2);
  const second = applyMisspellings(first, report(true, [3, [[1, 2]]]));
  expect([...second.keys()]).toEqual([3]);
});

test("a partial report replaces only the blocks it names", () => {
  const first = applyMisspellings(new Map(), report(true, [1, [[0, 3]]], [2, [[4, 8]]]));
  const second = applyMisspellings(first, report(false, [2, [[0, 2], [5, 9]]]));
  expect(second.get(1)).toEqual([word(0, 3)]);
  expect(second.get(2)).toEqual([word(0, 2), word(5, 9)]);
  // The old list is untouched.
  expect(first.get(2)).toEqual([word(4, 8)]);
});

test("a block with no words is removed", () => {
  const first = applyMisspellings(new Map(), report(true, [1, [[0, 3]]], [2, [[4, 8]]]));
  const second = applyMisspellings(first, report(false, [1, []]));
  expect([...second.keys()]).toEqual([2]);
});

test("a delta that says nothing about spelling changes nothing", () => {
  const first = applyMisspellings(new Map(), report(true, [1, [[0, 3]]]));
  expect(applyMisspellings(first, null)).toBe(first);
});

test("squiggles of a block that is clean now are dropped at once", () => {
  const squiggles = [squiggle(1, 0, 3, 5), squiggle(2, 4, 8, 20)];
  const said = report(false, [1, []]);
  const words = applyMisspellings(new Map([[2, [word(4, 8)]]]), said);
  expect(afterReport(squiggles, said, words)).toEqual([squiggles[1]]);
  const none = report(true);
  expect(afterReport(squiggles, none, applyMisspellings(words, none))).toEqual([]);
  expect(afterReport(squiggles, null, words)).toBe(squiggles);
});

test("the caret is found only when nothing is selected", () => {
  const at = (offset: number) => ({ block: 1, part: body, offset });
  expect(caretOf({ type: "Text", value: { anchor: at(3), focus: at(3) } })).toEqual(at(3));
  expect(caretOf({ type: "Text", value: { anchor: at(1), focus: at(3) } })).toBeNull();
  expect(caretOf({ type: "Block", value: 1 })).toBeNull();
  expect(caretOf(undefined)).toBeNull();
});

test("a word holds the caret inside it and at both its ends", () => {
  const w = { block: 1, part: body, start: 4, end: 8 };
  const at = (offset: number, block = 1) => ({ block, part: body, offset });
  expect(holdsCaret(w, at(4))).toBe(true);
  expect(holdsCaret(w, at(8))).toBe(true);
  expect(holdsCaret(w, at(9))).toBe(false);
  expect(holdsCaret(w, at(3))).toBe(false);
  expect(holdsCaret(w, at(5, 2))).toBe(false);
  expect(holdsCaret(w, null)).toBe(false);
});

test("a word that wraps has a line for each box, and the caret's word has none", () => {
  const squiggles = [squiggle(1, 4, 8, 5, 20), squiggle(1, 10, 14, 5)];
  expect(underlines(squiggles, null)).toHaveLength(3);
  const lines = underlines(squiggles, { block: 1, part: body, offset: 6 });
  expect(lines).toHaveLength(1);
  expect(lines[0]?.key).toContain(":10:");
});

test("the pages on screen, with a margin", () => {
  const sheets = [0, 1, 2, 3].map((rank) => ({ top: rank * 1000, height: 900 }));
  expect(visiblePages(sheets, 0, 800, 0)).toEqual([0, 0]);
  expect(visiblePages(sheets, 800, 800, 0)).toEqual([0, 1]);
  expect(visiblePages(sheets, 1200, 500, 600)).toEqual([0, 2]);
  expect(visiblePages([], 0, 800, 0)).toBeNull();
});
